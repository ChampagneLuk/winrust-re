//! Wallpaper Engine (Steam app 431960), when it is installed: it plays everything then, its own scenes, pages and videos and the user's videos
//! too, on the display picked (upstream #1200). It is asked through its own command line (`-control openWallpaper -file … -monitor n`), and what
//! it shows is read from its config.json.
//!
//! Nearly all of this is somebody else's data. The list of Steam libraries is a file any user of the PC may write, and a subscription is a
//! folder a stranger uploaded: every file is read to a limit, a library counts only on a drive of this PC, a picture only when it is a plain
//! file name inside its own folder, and the program that is started is only `steamapps\common\wallpaper_engine\wallpaper64.exe` (or 32) of a library.
use std::{
    io::Read,
    path::{Component, Path, PathBuf, Prefix},
    sync::Mutex,
    time::{Duration, Instant},
};

use windows::Data::Json::JsonObject;
use windows_core::HSTRING;
use winrust_common::{proc, steam};

use super::Video;

const APP: &str = "431960";
const EXES: [&str; 2] = ["wallpaper64.exe", "wallpaper32.exe"];
/// More subscriptions than this are not listed.
const MOST: usize = 3000;

/// `X:\…` without `..`: a library on a server would be asked over the network, with the user's name and password hash.
fn on_a_drive(p: &Path) -> bool {
    let mut c = p.components();
    matches!(c.next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_))) && matches!(c.next(), Some(Component::RootDir)) && c.all(|c| matches!(c, Component::Normal(_)))
}

/// The Steam libraries of this PC, the folder of Steam itself first.
pub fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![root.to_path_buf()];
    v.extend(steam::listed(root).into_iter().take(64));
    v.retain(|p| on_a_drive(p));
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.to_string_lossy().trim_end_matches('\\').to_lowercase()) && p.is_dir());
    v
}

/// The program, in the first library that has it.
pub fn find(libs: &[PathBuf]) -> Option<PathBuf> {
    libs.iter().map(|l| l.join(r"steamapps\common\wallpaper_engine")).find_map(|d| EXES.iter().map(|e| d.join(e)).find(|p| p.is_file()))
}

/// The JSON object in the file, read up to `most` bytes.
fn json(path: &Path, most: u64) -> Option<JsonObject> {
    let f = std::fs::File::open(path).ok()?;
    if f.metadata().ok()?.len() > most {
        return None;
    }
    let mut b = Vec::new();
    f.take(most).read_to_end(&mut b).ok()?;
    JsonObject::Parse(&HSTRING::from(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}'))).ok()
}

fn text(o: &JsonObject, k: &str) -> Option<String> {
    o.GetNamedString(&HSTRING::from(k)).ok().map(|s| s.to_string())
}

/// The wallpaper in the folder `dir`, from its project.json. None for a folder without a type (a preset, a pack of parts).
pub fn project(dir: &Path) -> Option<Video> {
    let file = dir.join("project.json");
    let j = json(&file, 1 << 20)?;
    let kind = text(&j, "type").map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty())?;
    let title: String = text(&j, "title").unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
    let name = if title.trim().is_empty() { dir.file_name()?.to_string_lossy().into_owned() } else { title.trim().to_string() };
    // a file name only, also as Windows understands it (no "..", no drive, no stream)
    let pic = text(&j, "preview").filter(|n| !n.contains(['\\', '/', ':']) && Path::new(n).components().count() == 1 && n != "..").map(|n| dir.join(n)).filter(|p| p.is_file());
    let kind = match kind.as_str() {
        "scene" => t!("Сцена", "Scene", ja: "シーン", pt: "Cena", zh: "场景"),
        "video" => t!("Видео", "Video", ja: "動画", pt: "Vídeo", zh: "视频"),
        "web" => t!("Веб", "Web"),
        "application" => t!("Приложение", "Application", ja: "アプリ", pt: "Aplicativo", zh: "应用"),
        _ => "Wallpaper Engine",
    };
    Some(Video { id: file.to_string_lossy().into_owned(), name, kind: kind.into(), pic })
}

/// The Workshop subscriptions and the wallpapers the user made in the program, by name.
pub fn subscriptions(libs: &[PathBuf], exe: &Path) -> Vec<Video> {
    let mut dirs: Vec<PathBuf> = libs.iter().map(|l| l.join(r"steamapps\workshop\content").join(APP)).collect();
    dirs.extend(exe.parent().map(|d| d.join(r"projects\myprojects")));
    let mut v: Vec<Video> = dirs.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).take(MOST).filter_map(|e| project(&e.path())).collect();
    v.sort_by_key(|v| v.name.to_lowercase());
    v
}

fn running() -> bool {
    EXES.iter().any(|n| !proc::pids(n).is_empty())
}

/// The file it shows on each of its displays (`Monitor0`, `Monitor1`, …), for this Windows user.
fn selected(config: &Path, user: &str) -> Vec<Option<String>> {
    let read = || {
        let mut o = json(config, 16 << 20)?;
        for k in [user, "general", "wallpaperconfig", "selectedwallpapers"] {
            o = o.GetNamedObject(&HSTRING::from(k)).ok()?;
        }
        Some((0..16).map(|i| o.GetNamedObject(&HSTRING::from(format!("Monitor{i}"))).ok().and_then(|m| text(&m, "file")).filter(|f| !f.trim().is_empty())).collect())
    };
    read().unwrap_or_default()
}

/// Which wallpaper the file it names is: a project is its whole folder (it names the scene.pkg or the index.html in it), a video of the user's
/// own the file itself.
fn wallpaper(file: &str) -> Option<Video> {
    let p = PathBuf::from(file.replace('/', r"\"));
    if !on_a_drive(&p) {
        return None;
    }
    p.parent().and_then(project).or_else(|| Some(super::video(&p)))
}

/// What it was asked to show from this window, and when: its config.json may be behind, or not say.
static ASKED: Mutex<Vec<(usize, Option<Video>, Instant)>> = Mutex::new(Vec::new());

/// The config against what was asked for on the display: the latest word for ten seconds, and where the config is silent.
fn settle(config: Option<Video>, asked: Option<(Option<Video>, Duration)>) -> Option<Video> {
    match asked {
        Some((v, ago)) if ago < Duration::from_secs(10) || config.is_none() => v,
        _ => config,
    }
}

/// What it shows now on each of its displays; nothing when it does not run.
pub fn shows(exe: &Path) -> Vec<Option<Video>> {
    if !running() {
        return vec![];
    }
    let config = exe.parent().map(|d| selected(&d.join("config.json"), &std::env::var("USERNAME").unwrap_or_default())).unwrap_or_default();
    let asked = ASKED.lock().map(|a| a.clone()).unwrap_or_default();
    (0..config.len().max(asked.iter().map(|a| a.0 + 1).max().unwrap_or(0)))
        .map(|m| settle(config.get(m).cloned().flatten().and_then(|f| wallpaper(&f)), asked.iter().find(|a| a.0 == m).map(|a| (a.1.clone(), a.2.elapsed()))))
        .collect()
}

/// The arguments that put `file` on its display `m`, or take away what is there.
fn command(m: usize, file: Option<&str>) -> Vec<String> {
    let mut v = vec!["-control".to_string()];
    match file {
        Some(f) => v.extend(["openWallpaper".into(), "-file".into(), f.into()]),
        None => v.push("closeWallpaper".into()),
    }
    v.extend(["-monitor".into(), m.to_string()]);
    v
}

/// Has it show `v` on the displays `on` (its own numbers), or take away what is there. Takes seconds when it has to be started: on a worker thread
/// only. False: it did not start, or does not answer.
pub fn play(exe: &Path, on: &[usize], v: Option<&Video>) -> bool {
    if !running() {
        if v.is_none() {
            return true; // it shows nothing
        }
        // with the user's own rights, also from an elevated window
        if proc::spawn_as_user(exe, &[]).is_err() {
            return false;
        }
        let up = (0..40).any(|_| {
            std::thread::sleep(Duration::from_millis(500));
            running()
        });
        if !up {
            return false;
        }
        std::thread::sleep(Duration::from_secs(3)); // it takes commands once its window is there
    }
    for &m in on {
        // this process hands the command to the one that runs, and ends
        let Ok(c) = proc::spawn_as_user(exe, &command(m, v.map(|v| v.id.as_str()))) else { return false };
        if !c.wait_for(10_000) {
            c.kill();
            return false;
        }
        if let Ok(mut a) = ASKED.lock() {
            a.retain(|a| a.0 != m);
            a.push((m, v.cloned(), Instant::now()));
        }
    }
    true
}

/// Its own window: the Workshop, and the settings of each wallpaper.
pub fn open(exe: &Path) -> bool {
    proc::spawn_as_user(exe, &[]).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn new(n: &str) -> Self {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            // SAFETY: COM for the JSON parser on the test's thread.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let d = std::env::temp_dir().join(format!("winrust-we-{n}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn put(&self, p: &str, text: &str) -> PathBuf {
            let f = self.0.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, text).unwrap();
            f
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_a_library_on_a_drive_of_this_pc_counts() {
        assert!(on_a_drive(Path::new(r"D:\SteamLibrary")));
        for bad in [r"\\server\games", r"\\?\C:\x", r"\\.\C:\x", r"D:games", r"D:\x\..\..\y", "steam", ""] {
            assert!(!on_a_drive(Path::new(bad)), "{bad}");
        }
        let d = Dir::new("libs");
        let more = d.0.join("more");
        std::fs::create_dir_all(&more).unwrap();
        let esc = |p: &Path| p.display().to_string().replace('\\', r"\\");
        d.put(r"steamapps\libraryfolders.vdf", &format!("\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\"\t\"{}\"\n}}\n\"1\"\n{{\n\"path\"\t\"{}\"\n}}\n\"2\"\n{{\n\"path\"\t\"\\\\\\\\server\\\\share\"\n}}\n\"3\"\n{{\n\"path\"\t\"Z:\\\\gone\"\n}}\n}}\n", esc(&d.0).to_uppercase(), esc(&more)));
        assert_eq!(libraries(&d.0), [d.0.clone(), more.clone()], "each once, the share and the missing one left out");
        assert_eq!(find(&libraries(&d.0)), None);
        let exe = d.put(r"more\steamapps\common\wallpaper_engine\wallpaper32.exe", "x");
        assert_eq!(find(&libraries(&d.0)), Some(exe));
    }

    #[test]
    fn a_subscription_is_read_with_a_picture_only_from_its_own_folder() {
        let d = Dir::new("projects");
        d.put("p.jpg", "x");
        let make = |id: &str, body: &str| {
            d.put(&format!(r"steamapps\workshop\content\431960\{id}\project.json"), body);
            d.put(&format!(r"steamapps\workshop\content\431960\{id}\preview.jpg"), "x");
        };
        make("1", r#"{"general":{"properties":{"type":"color"}},"type":"scene","file":"scene.json","preview":"preview.jpg","title":"Rain"}"#);
        make("2", "\u{feff}{\"type\":\"Video\",\"file\":\"a.mp4\",\"preview\":\"..\\\\..\\\\..\\\\..\\\\..\\\\p.jpg\",\"title\":\"\"}");
        make("3", r#"{"type":"web","preview":"C:/Windows/win.ini","title":"A\u0007 b"}"#);
        make("4", r#"{"preview":"preview.jpg","title":"a preset"}"#);
        make("5", "not json");
        make("6", &format!(r#"{{"type":"scene","title":"big","x":"{}"}}"#, "y".repeat(2 << 20)));
        let own = d.put(r"we\projects\myprojects\mine\project.json", r#"{"type":"scene","title":"Mine"}"#);
        let v = subscriptions(std::slice::from_ref(&d.0), &d.0.join(r"we\wallpaper64.exe"));
        assert_eq!(v.iter().map(|v| (v.name.as_str(), v.pic.is_some())).collect::<Vec<_>>(), [("2", false), ("A b", false), ("Mine", false), ("Rain", true)]);
        assert_eq!(v[2].id, own.to_string_lossy());
    }

    #[test]
    fn what_it_shows_is_a_wallpaper_of_the_list() {
        let d = Dir::new("config");
        let p = d.put(r"431960\77\project.json", r#"{"type":"scene","title":"Koi"}"#);
        let fwd = p.with_file_name("scene.pkg").display().to_string().replace('\\', "/");
        let c = d.put("config.json", &format!(r#"{{"me":{{"general":{{"wallpaperconfig":{{"selectedwallpapers":{{"Monitor1":{{"file":"{fwd}"}},"Monitor2":{{"file":""}}}}}}}}}}}}"#));
        let s = selected(&c, "me");
        assert_eq!((s.len(), s[0].is_none(), s[2].is_none()), (16, true, true));
        let v = wallpaper(s[1].as_deref().unwrap()).unwrap();
        assert_eq!((v.name.as_str(), v.id.as_str()), ("Koi", p.to_str().unwrap()), "the project, whichever of its files is named");
        assert!(selected(&c, "other").is_empty() && selected(&d.0.join("none"), "me").is_empty());
        assert_eq!(wallpaper(r"C:/Users/a/Videos/WinRust Wallpapers/Rain.mp4").unwrap().id, r"C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4");
        assert!(wallpaper("//server/x/scene.pkg").is_none());
    }

    #[test]
    fn the_last_wish_holds_until_the_config_has_caught_up() {
        let v = |n: &str| Some(super::super::video(Path::new(&format!(r"C:\{n}.mp4"))));
        let s = Duration::from_secs;
        assert_eq!(settle(v("old"), Some((v("new"), s(1)))), v("new"));
        assert_eq!(settle(v("old"), Some((None, s(1)))), None, "just turned off");
        assert_eq!(settle(v("other"), Some((v("new"), s(60)))), v("other"), "changed in the program itself");
        assert_eq!(settle(None, Some((v("new"), s(60)))), v("new"), "the config does not say");
        assert_eq!(settle(v("a"), None), v("a"));
    }

    #[test]
    fn a_command_names_the_file_and_the_display() {
        assert_eq!(command(1, Some(r"C:\a b\project.json")), ["-control", "openWallpaper", "-file", r"C:\a b\project.json", "-monitor", "1"]);
        assert_eq!(command(0, None), ["-control", "closeWallpaper", "-monitor", "0"]);
    }
}
