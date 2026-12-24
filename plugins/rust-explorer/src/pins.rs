//! The folders of Quick access (the file manager's sidebar, the menus' Pin / Unpin): the six standard folders to begin with, and what
//! the user pinned. A standard folder is a pin like any other: it can be unpinned and pinned again (after upstream #397).
//!
//! %APPDATA%\WinRust\rust-explorer-pins.txt, upstream's format: the line `# WinRust Quick access v1`, then the whole list in the
//! sidebar's order, one path per line. A file without that line is the old one (only what the user pinned): it means the six standard
//! folders and then its lines, and becomes a v1 file the first time it is written. A newer version is left alone: the standard
//! folders are shown and nothing is written over it.

use std::{env, fs, io, path::{Path, PathBuf}};

const HEADER: &str = "# WinRust Quick access v1";
/// What the first line of any version starts with.
const HEADER_ANY: &str = "# WinRust Quick access v";

fn pins_file() -> Option<PathBuf> { env::var_os("APPDATA").map(|a| PathBuf::from(a).join("WinRust").join("rust-explorer-pins.txt")) }

/// The same folder: the case of a path does not matter.
pub fn same(a: &Path, b: &Path) -> bool { a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) }

/// The list a pins file means (`defaults`: the standard folders, for the old format); None for a version this build does not know.
fn decode(text: &str, defaults: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
    let first = lines.peek().copied();
    let mut v = if first == Some(HEADER) {
        Vec::new()
    } else if first.is_some_and(|l| l.starts_with(HEADER_ANY)) {
        return None;
    } else {
        defaults.to_vec()
    };
    for p in lines.filter(|l| !l.starts_with('#')).map(PathBuf::from) {
        if !v.iter().any(|x| same(x, &p)) { v.push(p); }
    }
    Some(v)
}

fn encode(list: &[PathBuf]) -> String {
    let mut s = format!("{HEADER}\n");
    for p in list { s.push_str(&p.to_string_lossy()); s.push('\n'); }
    s
}

/// Pins `p` in `file` (or unpins it when it is pinned). The new list goes into a file beside it that then takes its name, so a reader
/// sees the whole old list or the whole new one. A file that cannot be read, or is of a newer version, is not written over.
/// True when it is pinned now.
fn toggle_in(file: &Path, defaults: &[PathBuf], p: &Path) -> io::Result<bool> {
    let mut pinned = false;
    update_in(file, defaults, |v| {
        pinned = toggle(v, p);
        true
    })?;
    Ok(pinned)
}

/// Pins `p` at the end of the list, or takes it out when it is there. True when it is pinned now.
pub fn toggle(v: &mut Vec<PathBuf>, p: &Path) -> bool {
    match v.iter().position(|x| same(x, p)) {
        Some(i) => { v.remove(i); false }
        None => { v.push(p.to_path_buf()); true }
    }
}

/// Where the pin at `from` stands after a drop into the gap before the pin at `gap` (`len` is the gap after the last): the pin takes
/// itself out of the list first, so a gap below it is one place less.
fn drop_place(from: usize, gap: usize) -> usize { if gap > from { gap - 1 } else { gap } }

/// Moves the pin at `from` to the place `to` (last when `to` is past the end). False when it was not there or nothing moved.
fn reorder(v: &mut Vec<PathBuf>, from: usize, to: usize) -> bool {
    if from >= v.len() { return false; }
    let to = to.min(v.len() - 1);
    if to == from { return false; }
    let p = v.remove(from);
    v.insert(to, p);
    true
}

/// Moves `p` into the gap before `before` (the end of the list when `before` is None or not a pin). False when nothing moved.
/// The sidebar shows the one list as two groups (the standard folders, the user's own) and `before` is a pin of the same group as `p`:
/// so the others keep their order, and the end of the list is the end of either group.
pub fn move_before(v: &mut Vec<PathBuf>, p: &Path, before: Option<&Path>) -> bool {
    let Some(from) = v.iter().position(|x| same(x, p)) else { return false };
    let gap = before.and_then(|b| v.iter().position(|x| same(x, b))).unwrap_or(v.len());
    reorder(v, from, drop_place(from, gap))
}

/// Reads the list in `file`, lets `change` have it (true: it was changed), and writes it back through a file beside it. Nothing is
/// written when `change` says nothing changed.
fn update_in(file: &Path, defaults: &[PathBuf], change: impl FnOnce(&mut Vec<PathBuf>) -> bool) -> io::Result<()> {
    let text = match fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut v = decode(&text, defaults).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a newer Quick access file"))?;
    if !change(&mut v) { return Ok(()); }
    if let Some(d) = file.parent() { fs::create_dir_all(d)?; }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, encode(&v)).and_then(|()| fs::rename(&tmp, file)).inspect_err(|_| { let _ = fs::remove_file(&tmp); })
}

/// The standard folders where Windows says they are, in the sidebar's order: Desktop, Downloads, Documents, Pictures, Music, Videos.
pub fn known_dirs() -> Vec<Option<PathBuf>> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};
    [&FOLDERID_Desktop, &FOLDERID_Downloads, &FOLDERID_Documents, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos].iter().map(|id| crate::sh::known_dir(id)).collect()
}

/// The folders Windows Explorer has pinned to its Quick access, in its order: asked of the shell's Home folder, which answers without
/// explorer.exe running. Empty when it does not answer. Takes a moment: not for the window's thread.
fn explorer_pins() -> Vec<PathBuf> {
    use windows::{
        Win32::{
            System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree}, SystemServices::SFGAO_FOLDER},
            UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2, PropertiesSystem::PSGetPropertyKeyFromName, SHCreateItemFromParsingName, SIGDN_FILESYSPATH},
        },
        core::{Interface, w},
    };
    let ask = || -> windows::core::Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        // SAFETY: plain shell calls on this thread's own apartment; the name the shell allocates is copied and freed.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut pinned = Default::default();
            PSGetPropertyKeyFromName(w!("System.Home.IsPinned"), &mut pinned)?;
            let home: IShellItem = SHCreateItemFromParsingName(w!("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}"), None)?;
            let all: IEnumShellItems = home.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut one = [None];
                all.Next(&mut one, None)?;
                let Some(item) = one[0].take() else { break };
                if !item.cast::<IShellItem2>()?.GetBool(&pinned).is_ok_and(|b| b.as_bool()) || item.GetAttributes(SFGAO_FOLDER).map_or(true, |a| a.0 == 0) {
                    continue;
                }
                let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue }; // a library, a phone: no folder of the disk
                if let Ok(s) = name.to_string() {
                    out.push(PathBuf::from(s));
                }
                CoTaskMemFree(Some(name.0 as *const _));
            }
        }
        Ok(out)
    };
    ask().unwrap_or_default()
}

/// Makes the first list of Quick access in `file` out of `theirs` (Explorer's pins) and after them the standard folders not among
/// them. Nothing when Explorer has none, or when there is a list already: what the user has is never written over. True when written.
fn import_in(file: &Path, theirs: &[PathBuf], defaults: &[PathBuf]) -> io::Result<bool> {
    if theirs.is_empty() || file.exists() {
        return Ok(false);
    }
    update_in(file, defaults, |v| {
        v.clear();
        for p in theirs.iter().chain(defaults) {
            if !v.iter().any(|x| same(x, p)) { v.push(p.clone()); }
        }
        true
    })?;
    Ok(true)
}

/// On the first run (no list of our own yet) Quick access starts with what was pinned in Explorer; the open windows are told.
/// On a thread of its own: the shell is asked.
pub fn import_explorer_once() {
    let Some(file) = pins_file() else { return };
    if file.exists() {
        return;
    }
    std::thread::spawn(move || {
        let defaults: Vec<PathBuf> = known_dirs().into_iter().flatten().collect();
        if import_in(&file, &explorer_pins(), &defaults).unwrap_or(false) {
            tell();
        }
    });
}

/// Tells every window that the list of Quick access changed.
fn tell() {
    // SAFETY: a post to every top-level window; only ours know the message.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(windows_sys::Win32::UI::WindowsAndMessaging::HWND_BROADCAST, changed_msg(), 0, 0) };
}

/// The folders of Quick access, in order.
pub fn pins() -> Vec<PathBuf> {
    let defaults: Vec<PathBuf> = known_dirs().into_iter().flatten().collect();
    pins_file().and_then(|f| fs::read_to_string(f).ok()).and_then(|s| decode(&s, &defaults)).unwrap_or(defaults)
}

/// The message every window gets when the list was changed: a file manager window lists its sidebar again.
pub fn changed_msg() -> u32 {
    static MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    // SAFETY: a NUL-terminated name.
    *MSG.get_or_init(|| unsafe { windows_sys::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(crate::w("WinRustQuickAccessChanged").as_ptr()) })
}

/// Pins `p` (or unpins it when already pinned) and tells the open windows. True when it is pinned now; the error is what to tell the
/// user when it was not saved.
pub fn toggle_pin(p: &Path) -> Result<bool, String> {
    save_and_tell(|f, defaults| toggle_in(f, defaults, p))
}

/// Drags the pin `p` into the gap before the pin `before` (the end of the list when None) and tells the open windows (#692).
pub fn move_pin(p: &Path, before: Option<&Path>) -> Result<(), String> {
    save_and_tell(|f, defaults| update_in(f, defaults, |v| move_before(v, p, before)))
}

fn save_and_tell<T>(write: impl FnOnce(&Path, &[PathBuf]) -> io::Result<T>) -> Result<T, String> {
    let defaults: Vec<PathBuf> = known_dirs().into_iter().flatten().collect();
    let saved = pins_file().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound)).and_then(|f| write(&f, &defaults));
    let Ok(done) = saved else {
        return Err(winrust_common::t!("Не удалось сохранить быстрый доступ", "Couldn\u{2019}t save Quick access", ja: "クイック アクセスを保存できませんでした", pt: "Não foi possível salvar o Acesso rápido", zh: "无法保存快速访问").to_string());
    };
    tell();
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf { PathBuf::from(s) }

    #[test]
    fn the_old_file_keeps_the_standard_folders_a_v1_file_is_the_whole_list_and_a_newer_one_is_left_alone() {
        let defaults = [p(r"C:\Users\A\Desktop"), p(r"C:\Users\A\Documents")];
        // the old format: the standard folders, then its lines (one that repeats a standard folder is not there twice)
        assert_eq!(decode("D:\\Work\r\nc:\\users\\a\\documents\r\n\r\nE:\\Музыка\r\n", &defaults).unwrap(), [p(r"C:\Users\A\Desktop"), p(r"C:\Users\A\Documents"), p(r"D:\Work"), p(r"E:\Музыка")]);
        assert_eq!(decode("", &defaults).unwrap(), defaults, "no file yet, or an empty one");
        // v1: the list as it stands, in its order, and it may hold no standard folder at all
        assert_eq!(decode(&format!("\u{feff}{HEADER}\r\nD:\\Work\r\nC:\\Users\\A\\Desktop\r\n"), &defaults).unwrap(), [p(r"D:\Work"), p(r"C:\Users\A\Desktop")]);
        assert!(decode(&format!("{HEADER}\n"), &defaults).unwrap().is_empty());
        assert_eq!(decode(&encode(&[p(r"D:\Work"), p(r"\\nas\share\Фото")]), &defaults).unwrap(), [p(r"D:\Work"), p(r"\\nas\share\Фото")]);
        // a version this build does not know
        assert!(decode("# WinRust Quick access v2\nD:\\Work\n", &defaults).is_none());

        // on disk, in a folder of the test's own
        let d = std::env::temp_dir().join(format!("rx-pins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let f = d.join("sub").join("pins.txt");
        let list = |f: &Path| decode(&fs::read_to_string(f).unwrap(), &defaults).unwrap();
        // the first write turns an old file into v1 and loses nothing: unpinning a standard folder keeps the user's pin and the other one
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, "D:\\Work\n").unwrap();
        toggle_in(&f, &defaults, &p(r"C:\Users\A\Documents")).unwrap();
        assert!(fs::read_to_string(&f).unwrap().starts_with(HEADER));
        assert_eq!(list(&f), [p(r"C:\Users\A\Desktop"), p(r"D:\Work")], "it stays gone: the file says so");
        // pinned again, it is back (at the end, as any new pin)
        toggle_in(&f, &defaults, &p(r"C:\Users\A\Documents")).unwrap();
        assert_eq!(list(&f), [p(r"C:\Users\A\Desktop"), p(r"D:\Work"), p(r"C:\Users\A\Documents")]);
        assert_eq!(fs::read_dir(f.parent().unwrap()).unwrap().count(), 1, "the file it was written through is gone");
        // no file and no folder yet: both are made
        let g = d.join("new").join("pins.txt");
        toggle_in(&g, &defaults, &p(r"C:\Users\A\Desktop")).unwrap();
        assert_eq!(list(&g), [p(r"C:\Users\A\Documents")]);
        // a newer file is not written over
        fs::write(&g, "# WinRust Quick access v2\nD:\\Work\n").unwrap();
        assert!(toggle_in(&g, &defaults, &p(r"D:\Other")).is_err());
        assert_eq!(fs::read_to_string(&g).unwrap(), "# WinRust Quick access v2\nD:\\Work\n");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_first_list_is_explorers_pins_then_the_standard_folders_and_an_own_list_is_never_replaced() {
        let d = std::env::temp_dir().join(format!("rx-pins-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let f = d.join("pins.txt");
        let defaults = [p(r"C:\Users\A\Desktop"), p(r"C:\Users\A\Documents")];
        assert!(!import_in(&f, &[], &defaults).unwrap() && !f.exists(), "nothing pinned there: the usual list, and it may come later");
        let theirs = [p(r"D:\Work"), p(r"c:\users\a\documents")];
        assert!(import_in(&f, &theirs, &defaults).unwrap());
        assert_eq!(decode(&fs::read_to_string(&f).unwrap(), &defaults).unwrap(), [p(r"D:\Work"), p(r"c:\users\a\documents"), p(r"C:\Users\A\Desktop")]);
        assert!(!import_in(&f, &[p(r"E:\New")], &defaults).unwrap(), "there is a list: it is the user's");
        assert!(!fs::read_to_string(&f).unwrap().contains("New"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_pin_dropped_in_a_gap_takes_that_place_and_a_drop_where_it_is_changes_nothing() {
        let list = || "abcd".chars().map(|c| p(&c.to_string())).collect::<Vec<_>>();
        let word = |v: &[PathBuf]| v.iter().map(|x| x.to_string_lossy().into_owned()).collect::<String>();
        // (from, gap) -> the list after it: the gap is the one before the pin at that place, 4 the one after the last
        for (from, gap, want) in [(0, 4, "bcda"), (3, 0, "dabc"), (1, 3, "acbd"), (2, 1, "acbd"), (0, 2, "bacd"), (1, 1, "abcd"), (1, 2, "abcd"), (3, 4, "abcd")] {
            let mut v = list();
            assert_eq!(reorder(&mut v, from, drop_place(from, gap)), want != "abcd", "{from} into {gap}");
            assert_eq!(word(&v), want, "{from} into {gap}");
        }
        let mut v = list();
        assert!(!reorder(&mut v, 9, 0), "no such pin");
        assert!(reorder(&mut v, 0, 99) && word(&v) == "bcda", "past the end is last");
        // by name, as the sidebar drops it (the case of a path does not matter; what is no pin is no drop)
        let mut v = list();
        assert!(move_before(&mut v, &p("D"), Some(&p("b"))) && word(&v) == "adbc");
        assert!(move_before(&mut v, &p("a"), None) && word(&v) == "dbca");
        assert!(!move_before(&mut v, &p("a"), None), "already last");
        assert!(!move_before(&mut v, &p("zz"), Some(&p("b"))));
        assert!(move_before(&mut v, &p("c"), Some(&p("not-a-pin"))) && word(&v) == "dbac", "a gap that is no pin is the end");
        // on disk: written through the file, and an unchanged list is not written at all
        let d = std::env::temp_dir().join(format!("rx-pins-move-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let f = d.join("pins.txt");
        fs::create_dir_all(&d).unwrap();
        fs::write(&f, encode(&list())).unwrap();
        update_in(&f, &[], |v| move_before(v, &p("d"), Some(&p("a")))).unwrap();
        assert_eq!(decode(&fs::read_to_string(&f).unwrap(), &[]).unwrap(), "dabc".chars().map(|c| p(&c.to_string())).collect::<Vec<_>>());
        let before = fs::metadata(&f).unwrap().modified().unwrap();
        update_in(&f, &[], |v| move_before(v, &p("d"), Some(&p("a")))).unwrap();
        assert_eq!(fs::metadata(&f).unwrap().modified().unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }
}
