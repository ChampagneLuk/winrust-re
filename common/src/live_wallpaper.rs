//! Live wallpapers: what WinRust Settings chose to play behind the desktop icons, and what rs-wallpaper.exe (the player, next to
//! rust-settings.exe) says it is doing. Settings writes `%APPDATA%\WinRust\wallpaper.txt`, the player reads it twice a second and ends by
//! itself once nothing is chosen. What it is doing now stands in the title of its hidden window ([`status`]).
//!
//! The file is the user's own, so any program of theirs can write it, and what it names is handed to a decoder: [`parse`](Live::parse) keeps
//! only a plain path on a drive of this PC that ends like a video ([`allowed`]): no network path, no address, no `..`.
use crate::{from_wide, wide};
use std::path::{Path, PathBuf};
use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
    UI::WindowsAndMessaging::{FindWindowW, InternalGetWindowText, PostMessageW, WM_CLOSE},
};

/// The player, and its autostart value under `HKCU\...\CurrentVersion\Run`.
pub const PLAYER: &str = "rs-wallpaper.exe";
pub const RUN_NAME: &str = "WinRustWallpaper";
/// The class of the player's hidden window.
pub const CLASS: &str = "WinRustWallpaperPlayer";
/// What Media Foundation plays without extra codecs.
pub const EXTS: [&str; 4] = ["mp4", "m4v", "mov", "wmv"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Live {
    /// 0..=100
    pub volume: u32,
    /// Percent, 25..=200.
    pub speed: u32,
    /// The whole picture with black bars; else it fills the screen and what does not fit is cut off.
    pub fit: bool,
    /// Stops under a maximized or full-screen window and in the game profile.
    pub pause: bool,
    /// The video of every display without one of its own ("": none).
    pub video: String,
    /// (display key, video) of the displays with their own; "" for one that shows the picture.
    pub per: Vec<(String, String)>,
}

impl Default for Live {
    fn default() -> Self {
        Live { volume: 0, speed: 100, fit: false, pause: true, video: String::new(), per: vec![] }
    }
}

/// The file name ends like a video the player plays.
#[must_use]
pub fn is_video(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// `path` may be handed to the player: `X:\...\name.mp4`. A server's path would send the user's name and password hash there, an address
/// would be fetched, a `:` after the drive is an alternate stream or a device.
#[must_use]
pub fn allowed(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3
        && path.chars().count() < 1024
        && b[0].is_ascii_alphabetic()
        && b[1..3] == *b":\\"
        && !path[3..].contains([':', '/', '"', '*', '?', '<', '>', '|'])
        && !path.chars().any(char::is_control)
        && !path[3..].split('\\').any(|p| p == ".." || p == ".")
        && is_video(Path::new(path))
}

impl Live {
    #[must_use]
    pub fn parse(s: &str) -> Live {
        let mut l = Live::default();
        let video = |v: &str| if allowed(v) { v.to_string() } else { String::new() };
        for (k, v) in s.lines().filter_map(|line| line.split_once('=')) {
            match k {
                "volume" => l.volume = v.parse().map_or(l.volume, |n: u32| n.min(100)),
                "speed" => l.speed = v.parse().map_or(l.speed, |n: u32| n.clamp(25, 200)),
                "fit" => l.fit = v == "1",
                "pause" => l.pause = v == "1",
                "video" => l.video = video(v),
                // a device path holds no tab; more displays than this no PC has
                "monitor" if l.per.len() < 32 => l.per.extend(v.split_once('\t').map(|(m, p)| (m.into(), video(p)))),
                _ => {}
            }
        }
        l
    }

    #[must_use]
    pub fn text(&self) -> String {
        let per: String = self.per.iter().map(|(m, v)| format!("monitor={m}\t{v}\n")).collect();
        format!("volume={}\nspeed={}\nfit={}\npause={}\nvideo={}\n{per}", self.volume, self.speed, u8::from(self.fit), u8::from(self.pause), self.video)
    }

    /// The video for the display `key`, if it has one.
    #[must_use]
    pub fn video_for(&self, key: &str) -> Option<&str> {
        let own = self.per.iter().find(|(m, _)| m.eq_ignore_ascii_case(key)).map(|(_, v)| v);
        Some(own.unwrap_or(&self.video).as_str()).filter(|v| !v.is_empty())
    }

    /// `key`: None for every display (their own choices go). An empty `video` takes the video away.
    pub fn set_video(&mut self, key: Option<&str>, video: &str) {
        match key {
            None => {
                self.video = video.into();
                self.per.clear();
            }
            Some(m) => {
                self.per.retain(|(k, _)| !k.eq_ignore_ascii_case(m));
                self.per.push((m.into(), video.into()));
            }
        }
    }

    #[must_use]
    pub fn active(&self) -> bool {
        !self.video.is_empty() || self.per.iter().any(|(_, v)| !v.is_empty())
    }

    /// What the file says; the defaults (nothing plays) when there is none or it is not one of ours.
    #[must_use]
    pub fn load() -> Live {
        use std::io::Read;
        let mut b = Vec::new();
        // a few lines; a file that is anything else is cut, not read whole
        let read = file().and_then(|f| std::fs::File::open(f).ok()).and_then(|f| f.take(64 << 10).read_to_end(&mut b).ok());
        read.map_or_else(Live::default, |_| Live::parse(&String::from_utf8_lossy(&b)))
    }

    fn save_to(&self, f: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(f.parent().unwrap_or(f))?;
        // the player reads it twice a second: never a half-written one; two windows of Settings each write their own
        let tmp = f.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, self.text()).and_then(|()| std::fs::rename(&tmp, f)).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&file().ok_or(std::io::ErrorKind::NotFound)?)
    }
}

/// `%APPDATA%\WinRust\wallpaper.txt`: each user's own choice (the videos are the user's files, and nothing elevated reads it).
#[must_use]
pub fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\wallpaper.txt"))
}

// ---------------------------------------------------------------------------------------------------------------------
// the displays

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Display {
    /// The monitor's device path, which stays the same when displays are rearranged (`bar_displays::monitor_key`).
    pub key: String,
    /// Screen pixels: left, top, right, bottom.
    pub rect: (i32, i32, i32, i32),
    pub primary: bool,
    /// Its place in the order `EnumDisplayMonitors` gives, which is taken for Wallpaper Engine's own number.
    pub nth: usize,
}

/// The displays in the order Settings numbers them everywhere (by the number in the GDI name).
#[must_use]
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> i32 {
        // SAFETY: `out` is the vector below, alive for the whole enumeration on this thread.
        unsafe {
            let v = &mut *(out as *mut Vec<(u32, Display)>);
            let mut mi: MONITORINFOEXW = std::mem::zeroed();
            mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut mi.monitorInfo) != 0 {
                let r = mi.monitorInfo.rcMonitor;
                let key = crate::bar_displays::monitor_key(&mi.szDevice).unwrap_or_else(|| from_wide(&mi.szDevice));
                let no = crate::bar_displays::display_number(&mi.szDevice).unwrap_or(u32::MAX);
                v.push((no, Display { key, rect: (r.left, r.top, r.right, r.bottom), primary: mi.monitorInfo.dwFlags & 1 != 0, nth: v.len() }));
            }
            1
        }
    }
    let mut v: Vec<(u32, Display)> = vec![];
    // SAFETY: a synchronous enumeration into a local.
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add), &raw mut v as LPARAM) };
    v.sort_by_key(|d| d.0);
    v.into_iter().map(|d| d.1).collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// what the player is doing

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Now {
    Playing,
    /// A maximized or full-screen window covers it.
    Window,
    /// The task manager's Game profile is on.
    Game,
    /// Windows saves the battery.
    Saver,
    /// Media Foundation does not play the file: the display shows its picture.
    Failed,
}

const NOW: [(Now, &str); 5] = [(Now::Playing, "playing"), (Now::Window, "window"), (Now::Game, "game"), (Now::Saver, "saver"), (Now::Failed, "failed")];

/// The title of the player's hidden window: a line for each display that has a video.
#[must_use]
pub fn status_text(v: &[(String, Now)]) -> String {
    v.iter().map(|(k, n)| format!("{}\t{k}\n", NOW.iter().find(|x| x.0 == *n).map_or("", |x| x.1))).collect()
}

#[must_use]
pub fn parse_status(s: &str) -> Vec<(String, Now)> {
    s.lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, k)| Some((k.to_string(), NOW.iter().find(|x| x.1 == n)?.0))).collect()
}

/// What the player of this session is doing on each display; None when it does not run.
#[must_use]
pub fn status() -> Option<Vec<(String, Now)>> {
    let mut buf = [0u16; 8192];
    // SAFETY: a window looked up by its class; its title is copied into a buffer of the size given, without asking its thread.
    unsafe {
        let h = FindWindowW(wide(CLASS).as_ptr(), std::ptr::null());
        (!h.is_null()).then(|| InternalGetWindowText(h, buf.as_mut_ptr(), buf.len() as i32))?;
    }
    Some(parse_status(&from_wide(&buf)))
}

/// Asks the player of this session to end (it puts the ordinary wallpaper back) and waits up to `ms` for it. True when none runs any more.
pub fn stop_player(ms: u64) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        // SAFETY: a window looked up by its class, a posted message without pointers.
        unsafe {
            let h = FindWindowW(wide(CLASS).as_ptr(), std::ptr::null());
            if h.is_null() {
                return true;
            }
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        if std::time::Instant::now() >= end {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_file() {
        let mut l = Live { volume: 50, fit: true, ..Live::default() };
        l.set_video(None, r"C:\a = b.mp4");
        l.set_video(Some(r"\\?\DISPLAY#A"), r"C:\c.mp4");
        l.set_video(Some(r"\\?\DISPLAY#B"), "");
        assert_eq!(Live::parse(&l.text()), l);
        assert_eq!(l.video_for(r"\\?\display#a"), Some(r"C:\c.mp4"));
        assert_eq!(l.video_for(r"\\?\DISPLAY#B"), None, "turned off on this one only");
        assert_eq!(l.video_for("other"), Some(r"C:\a = b.mp4"));
        l.set_video(None, "");
        assert!(!l.active() && l.video_for(r"\\?\DISPLAY#A").is_none());
        assert_eq!(Live::parse("volume=900\nspeed=x\n"), Live { volume: 100, ..Live::default() });
        assert_eq!(Live::parse("\u{0}\u{ff}garbage"), Live::default());
    }

    #[test]
    fn only_a_plain_video_path_on_a_drive_is_played() {
        for ok in [r"C:\v\Rain.MP4", r"d:\Видео\Северное сияние (2).wmv", r"C:\a..b\x.mov"] {
            assert!(allowed(ok), "{ok}");
        }
        for bad in [
            "", "x.mp4", r"\\server\share\x.mp4", r"\\?\C:\x.mp4", r"\\.\pipe\x.mp4", "http://a/x.mp4", "file:///C:/x.mp4", r"C:x.mp4", r"C:\..\x.mp4", r"C:\v\..\..\x.mp4", r"C:\x.mp4:s.mp4", r"C:\x.exe", r"C:\x.mp4.lnk", "C:\\a\tb.mp4", "C:/x.mp4", r"C:\",
        ] {
            assert!(!allowed(bad), "{bad:?}");
        }
        assert!(!allowed(&format!(r"C:\{}.mp4", "x".repeat(2000))));
        // the file is where it is decided: what it names otherwise is as good as nothing
        let l = Live::parse("video=\\\\server\\s\\x.mp4\nmonitor=A\thttp://a/x.mp4\nmonitor=B\tC:\\x.mp4\n");
        assert_eq!((l.video.as_str(), l.video_for("A"), l.video_for("B")), ("", None, Some(r"C:\x.mp4")));
        assert_eq!(Live::parse(&"monitor=A\tC:\\x.mp4\n".repeat(500)).per.len(), 32);
    }

    #[test]
    fn a_save_leaves_the_old_file_or_the_new_one_and_no_scraps() {
        let dir = std::env::temp_dir().join(format!("winrust-live-{}", std::process::id()));
        let f = dir.join("wallpaper.txt");
        let l = Live { video: r"C:\a.mp4".into(), ..Live::default() };
        l.save_to(&f).unwrap();
        assert_eq!(Live::parse(&std::fs::read_to_string(&f).unwrap()), l);
        // a folder in the file's place: the save fails and cleans up
        std::fs::remove_file(&f).unwrap();
        std::fs::create_dir_all(f.join("x")).unwrap();
        assert!(l.save_to(&f).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_player_says_what_it_does_on_each_display() {
        let v = vec![(r"\\?\DISPLAY#A".to_string(), Now::Playing), ("B".to_string(), Now::Window), ("C".to_string(), Now::Failed)];
        assert_eq!(parse_status(&status_text(&v)), v);
        assert!(parse_status("nonsense\nx\ty\n").is_empty());
    }

    #[test]
    fn the_displays_have_keys_and_places() {
        let d = displays();
        assert!(d.iter().all(|d| !d.key.is_empty() && d.rect.2 > d.rect.0), "{d:?}");
        assert!(d.is_empty() || d.iter().filter(|d| d.primary).count() == 1);
    }
}
