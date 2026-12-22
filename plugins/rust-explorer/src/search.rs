//! Search: the rust-search service of every drive, or a walk of the folder when there is none.

use super::*;

/// The number of the search the window waits for: the walk of an older one stops at its next step.
pub(crate) static LATEST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Where a search looks. A chip of the line over the results picks it, and it is kept for next time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The folder shown and below: walked (the services know whole drives only).
    Folder,
    /// The drive the folder is on: its service, or a walk of it.
    Drive,
    /// Every drive: their services, or a walk of the disks of this machine.
    Pc,
}

impl Scope {
    pub(crate) fn name(self) -> &'static str {
        match self { Scope::Folder => "folder", Scope::Drive => "drive", Scope::Pc => "pc" }
    }

    pub(crate) fn from_name(s: &str) -> Option<Self> {
        [Scope::Folder, Scope::Drive, Scope::Pc].into_iter().find(|x| x.name() == s.trim())
    }
}

/// The letter of the drive `dir` is on; None for a share or what is no path with a letter.
pub(crate) fn drive_of(dir: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match dir.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(char::from(d).to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

/// Pages of a drive's answer that are taken: 500 names, where the walk of a folder stops too (`LOCAL_MAX`).
const PAGES: usize = 5;

/// Asks the rust-search service of drive `d` (see plugins/rust-search): terms in, one path per line out, nothing of the Recycle Bin
/// (deleted files are no hits). `each` gets the service's answer page by page, up to `PAGES` of them (a service from before
/// pages gives the first only). False = no service for that drive, no access (its pipe is admin-only unless started with
/// --allow) or the call failed. Returns the "... N more" line of what was left.
fn ask(d: char, q: &str, stale: &dyn Fn() -> bool, mut each: impl FnMut(&str)) -> Option<Option<String>> {
    use winrust_common::search::{ask_excluding, ask_next, cursor, parse_excludes};
    let skip = parse_excludes(r"\$Recycle.Bin");
    let mut reply = ask_excluding(d, q, &skip)?.ok()?;
    let mut page = 1;
    loop {
        reply.lines().filter(|l| !l.starts_with("... ")).for_each(&mut each);
        let left = reply.lines().find(|l| l.starts_with("... ")).map(String::from);
        let next = cursor(&reply).filter(|_| page < PAGES && !stale()).and_then(|last| ask_next(d, q, last, &skip)?.ok());
        let Some(next) = next.filter(|n| !n.is_empty()) else { return Some(left) };
        (reply, page) = (next, page + 1);
    }
}

/// Whether a search is a mask: `*` stands for any run of characters, `?` for one.
fn is_mask(q: &str) -> bool {
    q.contains(['*', '?'])
}

/// Whether the whole of `name` fits the mask (both in lower case).
pub(crate) fn mask_matches(name: &str, mask: &str) -> bool {
    let (n, m): (Vec<char>, Vec<char>) = (name.chars().collect(), mask.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while i < n.len() {
        if j < m.len() && (m[j] == '?' || m[j] == n[i]) && m[j] != '*' {
            (i, j) = (i + 1, j + 1);
        } else if j < m.len() && m[j] == '*' {
            star = Some((j, i));
            j += 1;
        } else if let Some((s, from)) = star {
            // the last star takes one character more
            (i, j, star) = (from + 1, s + 1, Some((s, from + 1)));
        } else {
            return false;
        }
    }
    m[j..].iter().all(|&c| c == '*')
}

/// Search hits for `q` in `scope` (None: the services of every drive, or else the folder, as before there were chips). Rows hold
/// absolute paths, so joining them onto the current dir still yields the right file. Takes as long as the disks do: call it on a
/// worker; `stale` ends it early.
pub(crate) fn search_rows(dir: &Path, q: &str, scope: Option<Scope>, stale: &dyn Fn() -> bool) -> fm::backend::Found {
    let mut rows = vec![];
    let mut more = String::new();
    let mut indexed = false; // some drive had a rust-search service
    // the service looks for names that contain every word: a mask is asked by its plain pieces and fitted here
    let mask = is_mask(q).then(|| q.to_lowercase());
    let words = mask.as_deref().map_or_else(|| q.to_string(), |m| m.split(['*', '?']).filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(" "));
    let drive = drive_of(dir);
    let drives: Vec<char> = match scope {
        Some(Scope::Folder) => Vec::new(),
        Some(Scope::Drive) => drive.into_iter().collect(),
        Some(Scope::Pc) | None => ('A'..='Z').collect(),
    };
    for d in drives {
        if stale() || words.is_empty() { break; }
        let left = ask(d, &words, stale, |line| {
            if mask.as_deref().is_some_and(|m| !mask_matches(&line.rsplit('\\').next().unwrap_or(line).to_lowercase(), m)) { return; }
            let m = fs::metadata(line).ok();
            rows.push(row(line.to_string(), m.as_ref()));
        });
        let Some(left) = left else { continue };
        indexed = true;
        if let Some(left) = left {
            more = if mask.is_some() { t!(", остановлено: уточните запрос", ", stopped early: narrow the search", ja: "、中断: 検索範囲を狭めてください", pt: ", interrompido: refine a pesquisa", zh: "，已提前停止：请缩小搜索范围").into() } else { format!(", {}", left.trim_start_matches("... ")) };
        }
    }
    let looked = scope.unwrap_or(if indexed { Scope::Pc } else { Scope::Folder });
    if !indexed {
        // no rust-search installed (or the folder alone is asked about): walk
        let roots: Vec<PathBuf> = match looked {
            Scope::Folder => vec![dir.to_path_buf()],
            Scope::Drive => drive.map(|d| PathBuf::from(format!("{d}:\\"))).into_iter().collect(),
            Scope::Pc => local_disks(),
        };
        let (local, cut, flipped) = local_search(&roots, q, stale);
        if flipped { more = tf!(" для «{}»", " for \u{201C}{}\u{201D}", ja: "「{}」として", pt: " para \u{201C}{}\u{201D}", zh: "（按「{}」）", flip_layout(q)); } // typed in the wrong layout: shown what was meant
        rows = local;
        if cut { more += t!(", остановлено: уточните запрос", ", stopped early: narrow the search", ja: "、中断: 検索範囲を狭めてください", pt: ", interrompido: refine a pesquisa", zh: "，已提前停止：请缩小搜索范围"); }
    }
    fm::backend::Found { rows, more, indexed, scope: looked }
}

/// The roots of this machine's own disks (no sticks, no shares, no discs).
fn local_disks() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    // SAFETY: plain queries with NUL-terminated names.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:\\", char::from(b'A' + i))).filter(|d| unsafe { GetDriveTypeW(w(d).as_ptr()) } == 3).map(PathBuf::from).collect()
}

/// The same keys typed in the other layout (QWERTY <-> ЙЦУКЕН): "сфкпщ" -> "cargo", "ljrevtyns" -> "документы".
pub(crate) fn flip_layout(q: &str) -> String {
    let en: Vec<char> = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>~".chars().collect();
    let ru: Vec<char> = "йцукенгшщзхъфывапролджэячсмитьбюёЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮЁ".chars().collect();
    q.chars().map(|c| en.iter().position(|&x| x == c).map(|i| ru[i]).or_else(|| ru.iter().position(|&x| x == c).map(|i| en[i])).unwrap_or(c)).collect()
}

/// Files and folders under `dir` whose name contains `q` (any case), or fits it when it is a mask, as rows with absolute names. Walks
/// breadth-first and stops after LOCAL_MAX hits, after LOCAL_MS, or when `stale`. The same walk also matches `q` typed in the other
/// keyboard layout; those hits are used only when `q` itself found nothing (a mask has no layout). The Recycle Bins are not looked into.
/// Returns (rows, stopped early, rows are for the other layout).
pub(crate) fn local_search(dirs: &[PathBuf], q: &str, stale: &dyn Fn() -> bool) -> (Vec<Row>, bool, bool) {
    const LOCAL_MAX: usize = 500;
    const LOCAL_MS: u128 = 5000;
    let (q, t0) = (q.to_lowercase(), std::time::Instant::now());
    let mask = is_mask(&q);
    let alt = if mask { q.clone() } else { flip_layout(&q) };
    let (mut out, mut other, mut queue) = (vec![], vec![], std::collections::VecDeque::from_iter(dirs.iter().cloned()));
    let mut cut = false;
    'walk: while let Some(d) = queue.pop_front() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            if out.len() >= LOCAL_MAX || t0.elapsed().as_millis() > LOCAL_MS || stale() { cut = true; break 'walk; }
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_lowercase();
            if ft.is_dir() && name == "$recycle.bin" { continue; }
            if ft.is_dir() && !ft.is_symlink() { queue.push_back(e.path()); } // no junction loops
            let hit = |v: &mut Vec<Row>| v.push(row(e.path().to_string_lossy().into_owned(), e.metadata().ok().as_ref()));
            if if mask { mask_matches(&name, &q) } else { name.contains(&q) } { hit(&mut out); } else if alt != q && other.len() < LOCAL_MAX && name.contains(&alt) { hit(&mut other); }
        }
    }
    if out.is_empty() && !other.is_empty() { (other, cut, true) } else { (out, cut, false) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn local_search_finds_names_below_the_folder() {
        let d = std::env::temp_dir().join(format!("rx-search-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join(r"sub\deep")).unwrap();
        for f in [r"Report.txt", r"sub\notes.md", r"sub\deep\REPORT-2.pdf"] { std::fs::write(d.join(f), "x").unwrap(); }
        let (rows, cut, flipped) = super::local_search(std::slice::from_ref(&d), "report", &|| false);
        let (wrong, _, was_flipped) = super::local_search(std::slice::from_ref(&d), "кузщке", &|| false); // "report" typed in the Russian layout
        let mut names: Vec<String> = rows.iter().map(|r| std::path::Path::new(&r.name).file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(names, ["REPORT-2.pdf", "Report.txt"]); // any case, any depth, absolute paths
        assert!(!cut && !flipped);
        assert!(was_flipped && wrong.len() == 2);
    }

    #[test]
    fn a_mask_fits_the_whole_name_and_the_recycle_bin_is_no_place_to_look() {
        let m = |name: &str, mask: &str| super::mask_matches(name, mask);
        assert!(m("photo.png", "*.png") && !m("photo.png.bak", "*.png"));
        assert!(m("report_2026.pdf", "report_????.pdf") && !m("report_26.pdf", "report_????.pdf"));
        assert!(m("a.b.c.txt", "*.*.txt") && m("readme", "*") && m("readme", "readme*") && !m("readme", "read?"));
        assert!(m("фото 1.png", "фото*.png") && m("name (1).jpg", "name (*).jpg") && !m("name 1.jpg", "name (*).jpg"));
        assert!(m("a*b", "a?b"), "a star in a name is a character like any other");
        let d = std::env::temp_dir().join(format!("rx-mask-test-{}", std::process::id()));
        for f in [r"a.png", r"sub\b.PNG", r"c.jpg", r"$Recycle.Bin\S-1\$R1.png"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), "x").unwrap();
        }
        let names = |q: &str, stale: bool| {
            let mut v: Vec<String> = super::local_search(std::slice::from_ref(&d), q, &move || stale).0.iter().map(|r| r.name.rsplit('\\').next().unwrap().to_lowercase()).collect();
            v.sort();
            v
        };
        assert_eq!(names("*.PNG", false), ["a.png", "b.png"]);
        assert_eq!(names("$r1", false), Vec::<String>::new());
        assert_eq!(names("png", true), Vec::<String>::new(), "a search nobody waits for stops");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_folder_chip_looks_in_the_folder_alone() {
        let d = std::env::temp_dir().join(format!("rx-scope-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub").join("zz-scope-hit.txt"), "x").unwrap();
        let found = super::search_rows(&d, "zz-scope-hit", Some(super::Scope::Folder), &|| false);
        assert_eq!((found.rows.len(), found.indexed, found.scope), (1, false, super::Scope::Folder));
        assert_eq!(super::drive_of(&d), d.to_string_lossy().chars().next().map(|c| c.to_ascii_uppercase()));
        assert_eq!(super::drive_of(std::path::Path::new(r"\\nas\share\x")), None);
        for s in [super::Scope::Folder, super::Scope::Drive, super::Scope::Pc] {
            assert_eq!(super::Scope::from_name(s.name()), Some(s));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn layout_flip_both_ways() {
        assert_eq!(super::flip_layout("сфкпщ"), "cargo");
        assert_eq!(super::flip_layout("ljrevtyns"), "документы");
        assert_eq!(super::flip_layout("Ыфму"), "Save");
    }
}
