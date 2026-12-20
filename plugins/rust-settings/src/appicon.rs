//! The icons of the Apps page (after upstream #755): where a program keeps its icon, and loading them off the window's thread.
//!
//! The icon of an entry is what Windows' own list shows: `DisplayIcon`, else the icon of the program's uninstaller. A file on a
//! network share is never touched (drawing the list must not wait for a share that is offline). The icons are loaded by a worker a
//! batch at a time, kept for the life of the process, and handed to the window as `HICON` values.

use crate::os::Ping;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Mutex,
};

/// A file and the index of the icon in it (negative: a resource id).
pub type Src = (String, i32);

/// How many icons one worker run loads before it tells the window (so that the list fills in, not all at once at the end).
const BATCH: usize = 24;
/// The size asked of Windows, device pixels: enough for a 200 % screen.
const PX: u32 = 48;

/// "path,index" split at a trailing integer; a comma inside a folder name is no index.
fn split_index(s: &str) -> (&str, &str) {
    match s.rsplit_once(',') {
        Some((p, i)) if i.trim().parse::<i32>().is_ok() => (p, i),
        _ => (s, ""),
    }
}

/// A DisplayIcon value: a path, quoted or not, optionally followed by ",index" (negative: a resource id), also written with the
/// index inside the quotes. The environment variables in it are already expanded.
pub fn icon_spec(s: &str) -> Option<Src> {
    let s = s.trim();
    let (path, rest) = if let Some(q) = s.strip_prefix('"') {
        let end = q.find('"')?;
        let after = q[end + 1..].trim().trim_start_matches(',');
        if after.trim().is_empty() { split_index(&q[..end]) } else { (&q[..end], after) }
    } else {
        split_index(s)
    };
    let path = path.trim();
    (!path.is_empty()).then(|| (path.to_string(), rest.trim().parse().unwrap_or(0)))
}

/// The exe an uninstall command starts, unless it is a generic host (msiexec, rundll32 ...) whose icon says nothing.
pub fn uninstaller_exe(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    let exe = if let Some(q) = c.strip_prefix('"') { &q[..q.find('"')?] } else { &c[..c.to_ascii_lowercase().find(".exe")? + 4] };
    let name = Path::new(exe).file_name()?.to_string_lossy().to_ascii_lowercase();
    if ["msiexec.exe", "rundll32.exe", "cmd.exe", "powershell.exe", "wscript.exe", "cscript.exe"].contains(&name.as_str()) {
        return None;
    }
    Some(exe.to_string())
}

/// Where a program's icon may be, best first: its DisplayIcon, then its uninstaller.
#[must_use]
pub fn sources(icon: &str, uninstall: &str) -> Vec<Src> {
    icon_spec(icon).into_iter().chain(uninstaller_exe(uninstall).map(|e| (e, 0))).collect()
}

fn key(s: &Src) -> String {
    format!("{}|{}", s.0.to_lowercase(), s.1)
}

/// Loaded icons by the key of the first source (0: it has none), and the keys a worker has taken.
struct Store {
    done: HashMap<String, isize>,
    taken: HashSet<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = STORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(g.get_or_insert_with(|| Store { done: HashMap::new(), taken: HashSet::new() }))
}

/// The icon of a program as an `HICON`, once a worker has loaded it; None while it has not (or when it has none).
#[must_use]
pub fn get(src: &[Src]) -> Option<isize> {
    let k = key(src.first()?);
    with(|s| s.done.get(&k).copied()).filter(|&h| h != 0)
}

/// Takes up to `BATCH` of the programs whose icons are not loaded and not being loaded.
fn claim(want: &[Vec<Src>], store: &mut Store) -> Vec<Vec<Src>> {
    let mut out: Vec<Vec<Src>> = vec![];
    for src in want {
        let Some(first) = src.first() else { continue };
        let k = key(first);
        if out.len() < BATCH && !store.done.contains_key(&k) && store.taken.insert(k) {
            out.push(src.clone());
        }
    }
    out
}

/// Loads the icons of `want` that are not loaded yet in a thread, a batch at a time: `done` runs after the batch, and the window
/// asks again for the rest when it has read its page.
pub fn load(want: Vec<Vec<Src>>, done: Ping) {
    let batch = with(|s| claim(&want, s));
    if batch.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for src in batch {
            let h = src.iter().find_map(extract).unwrap_or(0);
            with(|s| {
                s.taken.remove(&key(&src[0]));
                s.done.insert(key(&src[0]), h);
            });
        }
        done();
    });
}

/// The icon of one source as an `HICON`; None when the file is not there, is on a share, or has no such icon.
fn extract((file, index): &Src) -> Option<isize> {
    use windows_sys::Win32::UI::{Shell::SHDefExtractIconW, WindowsAndMessaging::HICON};
    if file.starts_with(r"\\") || !Path::new(file).is_file() {
        return None;
    }
    let w: Vec<u16> = file.encode_utf16().chain(Some(0)).collect();
    let mut ic: HICON = std::ptr::null_mut();
    // SAFETY: `w` is a NUL-terminated path; the large icon comes back in `ic` and is kept for the process (the window draws it).
    let ok = unsafe { SHDefExtractIconW(w.as_ptr(), *index, 0, &mut ic, std::ptr::null_mut(), PX & 0xFFFF) } == 0;
    (ok && !ic.is_null()).then_some(ic as isize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_icons_are_read_like_windows_list() {
        let s = |p: &str, i| Some((p.to_string(), i));
        assert_eq!(icon_spec(r"C:\Apps\a.exe"), s(r"C:\Apps\a.exe", 0));
        assert_eq!(icon_spec(r"C:\Apps\a.exe,3"), s(r"C:\Apps\a.exe", 3));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.exe",-101"#), s(r"C:\Program Files\b\b.exe", -101));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.ico""#), s(r"C:\Program Files\b\b.ico", 0));
        assert_eq!(icon_spec(r"C:\a,b\c.ico"), s(r"C:\a,b\c.ico", 0)); // a comma in a folder name is no index
        assert_eq!(icon_spec(r#""C:\Apps\a.exe,2""#), s(r"C:\Apps\a.exe", 2)); // the index inside the quotes
        assert_eq!(icon_spec("  "), None);
        assert_eq!(icon_spec(""), None);
    }

    #[test]
    fn the_uninstaller_icon_is_used_only_for_its_own_exe() {
        assert_eq!(uninstaller_exe(r#""C:\Program Files\EqualizerAPO\Uninstall.exe""#).as_deref(), Some(r"C:\Program Files\EqualizerAPO\Uninstall.exe"));
        assert_eq!(uninstaller_exe(r"C:\Apps\x\unins000.EXE /SILENT").as_deref(), Some(r"C:\Apps\x\unins000.EXE"));
        assert_eq!(uninstaller_exe("MsiExec.exe /X{1D8E6291-B0D5-35EC-8441-6616F567A0F7}"), None);
        assert_eq!(uninstaller_exe(r"rundll32.exe C:\x.dll,Uninstall"), None);
        assert_eq!(uninstaller_exe("uninstall"), None);
    }

    #[test]
    fn the_display_icon_comes_before_the_uninstaller_and_a_program_with_neither_has_no_source() {
        let both = sources(r#""C:\A\a.exe",1"#, r"C:\A\unins000.exe /S");
        assert_eq!(both, vec![(r"C:\A\a.exe".to_string(), 1), (r"C:\A\unins000.exe".to_string(), 0)]);
        assert_eq!(sources("", r"C:\A\unins000.exe /S"), vec![(r"C:\A\unins000.exe".to_string(), 0)]);
        assert!(sources("", "MsiExec.exe /X{1}").is_empty());
    }

    #[test]
    fn a_batch_takes_each_icon_once_and_no_more_than_a_batch() {
        let mut store = Store { done: HashMap::new(), taken: HashSet::new() };
        let one = |n: usize| vec![(format!(r"C:\Apps\{n}.exe"), 0)];
        let want: Vec<Vec<Src>> = (0..40).map(one).collect();
        let first = claim(&want, &mut store);
        assert_eq!(first.len(), BATCH);
        // what a worker holds is not taken again, nor what is loaded (even when it has no icon: 0)
        for f in &first[..4] {
            store.taken.remove(&key(&f[0]));
            store.done.insert(key(&f[0]), 0);
        }
        let second = claim(&want, &mut store);
        assert_eq!(second.len(), 40 - BATCH, "the rest, not the ones in flight or done");
        assert!(second.iter().all(|s| !first.contains(s)));
        assert!(claim(&[vec![]], &mut store).is_empty(), "a program without a source asks for nothing");
    }
}
