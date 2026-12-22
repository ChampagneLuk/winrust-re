//! How often each thing was opened from search: `%APPDATA%\topbar-usage.txt`, one "name<TAB>count" line per entry. An app is
//! counted by its lower-case name (a shortcut's file name, an Apps folder entry's display name), a file by its lower-case full
//! path. Start and the search panel (topbar) and the search card (rs-launcher) all rank by it and all count into it, so each
//! process rereads the file when another one changed it, counts on top of what is on disk, and replaces the file in one step.
//! Frequency only breaks ties between equally good name matches (see `search::sort_paths_by`): it never lifts a result over a
//! better match of the name.
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

const FILE: &str = "topbar-usage.txt";
/// How long a read is trusted before the file's time is checked again: sorting asks for hundreds of counts in a row.
const RECHECK: Duration = Duration::from_secs(1);
// ponytail: past this many lines the once-opened files are dropped; a ranking by count needs no more than the often-used.
const KEEP: usize = 2000;

pub fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(FILE)
}

/// The counts in the file's text; lines that do not parse are skipped.
pub fn parse(text: &str) -> HashMap<String, u32> {
    text.lines().filter_map(|l| l.rsplit_once('\t')).filter_map(|(k, n)| Some((k.to_string(), n.trim().parse().ok()?))).collect()
}

/// The file's text for `counts`, sorted by name so it does not change order on every write.
pub fn format(counts: &HashMap<String, u32>) -> String {
    let mut v: Vec<_> = counts.iter().collect();
    v.sort();
    v.into_iter().map(|(k, n)| format!("{k}\t{n}\n")).collect()
}

/// What a search result is counted under: a shortcut by its name (the Start menu and the bar count the app the same way),
/// anything else by its lower-case path.
pub fn key(path: &str) -> String {
    let low = path.to_lowercase();
    if low.ends_with(".lnk") || low.ends_with(".appref-ms") {
        let file = low.rsplit('\\').next().unwrap_or(&low);
        return file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_string();
    }
    low
}

/// Drops the entries a ranking can do without once the file is long: files opened once, then (if still long) all files.
fn prune(counts: &mut HashMap<String, u32>) {
    if counts.len() > KEEP {
        counts.retain(|k, n| *n > 1 || !k.contains('\\'));
    }
    if counts.len() > KEEP {
        counts.retain(|k, _| !k.contains('\\'));
    }
}

#[derive(Default)]
struct Cache {
    counts: HashMap<String, u32>,
    modified: Option<SystemTime>, // of the file when it was read
    checked: Option<Instant>,
}

impl Cache {
    fn modified() -> Option<SystemTime> {
        std::fs::metadata(file()).and_then(|m| m.modified()).ok()
    }

    fn reload(&mut self) {
        self.modified = Self::modified();
        self.counts = parse(&std::fs::read_to_string(file()).unwrap_or_default());
        self.checked = Some(Instant::now());
    }

    fn fresh(&mut self) -> &HashMap<String, u32> {
        if self.checked.is_none_or(|t| t.elapsed() >= RECHECK) {
            if self.checked.is_none() || Self::modified() != self.modified {
                self.reload();
            }
            self.checked = Some(Instant::now());
        }
        &self.counts
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// Runs `f` on the counts (read again if the file changed since).
pub fn with<R>(f: impl FnOnce(&HashMap<String, u32>) -> R) -> R {
    f(CACHE.lock().unwrap().get_or_insert_with(Cache::default).fresh())
}

/// Opens of what is called `name` (lower case, see [`key`]).
pub fn count(name: &str) -> u32 {
    with(|m| m.get(name).copied().unwrap_or(0))
}

/// Counts one open of what is called `name`: on top of the file as it is now (another program may have counted since),
/// written to a side file and moved over the old one, so a reader never sees half a file.
pub fn bump(name: &str) {
    let name = name.to_lowercase();
    let mut g = CACHE.lock().unwrap();
    let c = g.get_or_insert_with(Cache::default);
    c.reload();
    let n = c.counts.entry(name).or_insert(0);
    *n = n.saturating_add(1);
    prune(&mut c.counts);
    if write_at(&file(), &c.counts) {
        c.modified = Cache::modified();
    }
}

/// The side file is this process's own: two programs counting at once wrote into one and moved half a file into place.
fn write_at(path: &std::path::Path, counts: &HashMap<String, u32>) -> bool {
    let tmp = path.with_extension(std::format!("txt.{}.tmp", std::process::id()));
    let ok = std::fs::write(&tmp, format(counts)).is_ok() && std::fs::rename(&tmp, path).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_round_trip() {
        let m = parse("visual studio code\t12\nbroken line\noutlook\t3\nbad\tx\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m["visual studio code"], 12);
        assert_eq!(format(&m), "outlook\t3\nvisual studio code\t12\n");
        assert_eq!(parse(&format(&m)), m);
    }

    #[test]
    fn writing_leaves_no_side_file_and_none_of_another_program_is_touched() {
        let dir = std::env::temp_dir().join(std::format!("winrust-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("topbar-usage.txt");
        std::fs::write(dir.join("topbar-usage.txt.new"), "another program's, half written").unwrap();
        let counts = HashMap::from([("app".to_string(), 3)]);
        assert!(write_at(&path, &counts));
        assert_eq!(parse(&std::fs::read_to_string(&path).unwrap()), counts);
        assert!(dir.join("topbar-usage.txt.new").exists());
        std::fs::create_dir(dir.join("taken")).unwrap(); // the rename fails: nothing stays behind
        assert!(!write_at(&dir.join("taken"), &counts));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_name_may_contain_tabs_the_count_is_after_the_last() {
        assert_eq!(parse("odd\tname\t4\n")["odd\tname"], 4);
    }

    #[test]
    fn a_shortcut_is_counted_by_its_name_and_a_file_by_its_path() {
        assert_eq!(key(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Visual Studio Code.lnk"), "visual studio code");
        assert_eq!(key(r"C:\Users\Me\Start Menu\Tool.APPREF-MS"), "tool");
        assert_eq!(key(r"C:\Docs\Report.DOCX"), r"c:\docs\report.docx");
    }

    #[test]
    fn a_long_file_forgets_files_opened_once_and_never_an_app() {
        let mut m: HashMap<String, u32> = (0..KEEP + 5).map(|i| (format!(r"c:\f\{i}.txt"), 1)).collect();
        m.insert(r"c:\f\often.txt".into(), 5);
        m.insert("chrome".into(), 1);
        prune(&mut m);
        assert_eq!(m.len(), 2);
        assert!(m.contains_key("chrome") && m.contains_key(r"c:\f\often.txt"));
    }
}
