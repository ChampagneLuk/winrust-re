//! The made-up machine of the design (Explorer.v2.html): its folders, drives and pictures, a [`Fake`] backend that reads and changes nothing
//! and records every call, and the states of the mockup's "Preview states" as windows for `--render`, the benchmark and the tests.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
};

use winrust_ui::core::App;

use super::{
    backend::{Backend, BinItem, Clock, DriveInfo, Do, Facts, Flag, Found, JobEnd, JobView, How, NewType, Opts, Place, Places, Scope, Wait},
    look::{DriveKind, IconKind, Special},
    model::{Fm, Hook, Ren, View, bin_dir, pc_dir},
    text,
};
use crate::Row;

/// The states of the mockup, as `--render-all` goes through them.
pub const STATES: [&str; 57] = [
    "folder", "this-pc", "images", "empty", "search", "nothing-found", "large-icons", "grouped", "no-preview", "file-menu", "folder-menu", "renaming", "copy", "usb-ejected", "pictures-list", "deep", "many", "recycle-bin", "recycle-bin-empty",
    "recycle-bin-menu", "recycle-bin-search", "recycle-bin-ask", "delete-ask", "place-menu", "open-with-failed", "searching", "recycle-bin-loading", "net-share", "shortcuts", "new-menu", "view-menu", "tab-tear",
    "search-pc", "icons-xl", "icons-m", "icons-s", "icons-s-pictures", "close-ask", "copy-details", "copy-paused", "copy-paused-row", "copy-calc", "copy-queue", "copy-queue-row", "copy-failed", "copy-done", "copy-cancelled",
    "pins-open", "pins-folded", "pins-folded-open", "pins-none", "pins-long", "pins-only", "pins-scrolled", "pins-drag", "pins-drag-standard", "pins-drop",
];

const GIB: f64 = 1_073_741_824.0;

fn now() -> Clock {
    Clock { now: text::ticks(2026, 11, 26, 17, 30) as i64, off: 0 }
}

fn when(s: &str) -> u64 {
    let (d, t) = s.split_once(' ').unwrap_or((s, "00:00"));
    let n = |x: &str| x.parse::<u32>().unwrap_or(0);
    let mut dp = d.split('-');
    let (y, m, day) = (dp.next().unwrap_or("2026").parse::<i32>().unwrap_or(2026), n(dp.next().unwrap_or("1")), n(dp.next().unwrap_or("1")));
    let mut tp = t.split(':');
    text::ticks(y, m, day, n(tp.next().unwrap_or("0")), n(tp.next().unwrap_or("0")))
}

fn dir_row(name: &str, m: &str) -> Row {
    Row { name: name.into(), dir: true, size: 0, time: when(m), icon: -1, hdr: false }
}

fn file_row(name: &str, m: &str, size: u64) -> Row {
    Row { name: name.into(), dir: false, size, time: when(m), icon: -1, hdr: false }
}

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

const HOME: &str = r"C:\Users\Alex";

/// The folders of the mockup.
fn tree() -> HashMap<PathBuf, Vec<Row>> {
    let (d, f) = (dir_row, file_row);
    let mut t: HashMap<PathBuf, Vec<Row>> = HashMap::new();
    let mut put = |k: &str, v: Vec<Row>| {
        t.insert(p(k), v);
    };
    put(r"C:\", vec![d("PerfLogs", "2024-04-01 00:26"), d("Program Files", "2026-11-26 07:59"), d("Program Files (x86)", "2026-11-13 00:05"), d("Projects", "2026-11-26 08:12"), d("Temp", "2026-11-26 16:40"), d("Users", "2026-10-31 05:11"), d("Windows", "2026-11-25 21:36"), f("appverifUI.dll", "2026-01-27 05:18", 112_640), f("config.toml", "2026-11-20 09:42", 2150), f("install.log", "2026-11-25 22:07", 18_400)]);
    put(r"C:\PerfLogs", vec![]);
    put(r"C:\Program Files", vec![d("WinRust", "2026-11-26 07:59"), d("NVIDIA Corporation", "2026-11-02 13:20"), d("Windows Defender", "2026-11-12 03:00"), d("Common Files", "2026-10-30 18:11")]);
    put(r"C:\Program Files\WinRust", vec![f("topbar.exe", "2026-11-26 07:59", 4_718_592), f("rust-explorer.exe", "2026-11-26 07:59", 3_355_443), f("rtaskmgr-win32.exe", "2026-11-26 07:59", 2_936_012), f("rust-search.exe", "2026-11-26 07:59", 1_887_436), f("plugins.toml", "2026-11-26 07:59", 1200)]);
    put(r"C:\Program Files (x86)", vec![d("Microsoft", "2026-11-13 00:05"), d("Steam", "2026-10-21 22:40")]);
    put(r"C:\Projects", vec![d("WinRust", "2026-11-26 08:12"), d("atlas", "2026-11-25 23:40"), d("duet", "2026-11-20 14:03"), d("dead-shelter", "2026-11-11 19:27"), f("notes.md", "2026-11-26 07:31", 6100)]);
    put(r"C:\Projects\WinRust", vec![d("plugins", "2026-11-26 08:12"), d("src", "2026-11-26 08:10"), d("common", "2026-11-25 22:01"), d("scripts", "2026-11-24 12:44"), f("Cargo.toml", "2026-11-26 08:02", 3100), f("README.md", "2026-11-25 18:20", 14_300), f("WinRust.exe", "2026-11-26 08:12", 8_178_892)]);
    put(r"C:\Projects\WinRust\plugins", vec![d("topbar", "2026-11-26 08:12"), d("rust-explorer", "2026-11-26 07:40"), d("rtaskmgr-win32", "2026-11-25 19:02"), d("rust-search", "2026-11-22 11:15"), d("rs-shell", "2026-11-20 16:48"), d("photoview", "2026-11-18 10:30")]);
    put(r"C:\Projects\atlas", vec![d("src", "2026-11-25 23:40"), f("package.json", "2026-11-25 23:12", 1800), f("README.md", "2026-11-24 10:05", 5200)]);
    put(r"C:\Projects\duet", vec![d("app", "2026-11-20 14:03"), f("design.fig", "2026-11-19 18:30", 24_117_248)]);
    put(r"C:\Projects\dead-shelter", vec![d("assets", "2026-11-11 19:27"), f("index.html", "2026-11-11 19:20", 4300), f("game.js", "2026-11-11 19:27", 88_000)]);
    put(r"C:\Temp", vec![f("winhelper.exe", "2026-11-26 16:40", 412_000), f("~setup.tmp", "2026-11-24 09:12", 2_400_000)]);
    put(r"C:\Users", vec![d("Alex", "2026-11-26 08:13"), d("Public", "2026-06-02 11:00")]);
    put(r"C:\Windows", vec![d("System32", "2026-11-25 21:36"), d("Fonts", "2026-11-03 08:00"), d("Temp", "2026-11-26 09:44"), f("explorer.exe", "2026-11-12 03:01", 5_452_595), f("notepad.exe", "2026-11-12 03:01", 360_448)]);
    put(r"D:\", vec![d("Games", "2026-11-21 20:10"), d("Backups", "2026-11-01 03:00"), d("Photos", "2026-10-18 12:30"), d("Videos", "2026-09-30 22:00"), f("Windows 11 24H2.iso", "2026-08-12 10:00", 6_657_199_308)]);
    put(r"D:\Games", vec![d("Steam Library", "2026-11-21 20:10")]);
    put(r"D:\Games\Steam Library", vec![]);
    put(r"D:\Backups", vec![f("system-2026-11-01.vhdx", "2026-11-01 03:00", 120_259_084_288), f("system-2026-10-01.vhdx", "2026-10-01 03:00", 118_111_600_640)]);
    put(r"D:\Photos", vec![f("IMG_2031.jpg", "2026-10-18 12:30", 5_033_164), f("IMG_2040.png", "2026-10-19 09:02", 3_145_728), f("IMG_2041.heic", "2026-10-19 09:05", 2_936_012)]);
    put(r"D:\Videos", vec![]);
    put(r"E:\", vec![d("Installers", "2026-11-18 14:00"), f("WinRust-0.5.9.zip", "2026-11-26 08:20", 9_017_753), f("slides.pdf", "2026-11-10 11:45", 2_936_012)]);
    put(r"E:\Installers", vec![f("rustup-init.exe", "2026-11-18 14:00", 9_437_184), f("Git-2.47.0-64-bit.exe", "2026-11-18 14:01", 66_060_288)]);
    put(r"Z:\", vec![d("Shared", "2026-11-25 10:00"), d("Design", "2026-11-26 09:30"), f("team-notes.md", "2026-11-26 09:12", 4200)]);
    put(r"Z:\Shared", vec![]);
    put(r"Z:\Design", vec![f("winrust-redesign.fig", "2026-11-26 09:30", 38_797_312)]);
    put(HOME, vec![d("Desktop", "2026-11-26 08:13"), d("Documents", "2026-11-25 18:44"), d("Downloads", "2026-11-26 08:15"), d("Music", "2026-10-02 12:00"), d("Pictures", "2026-11-26 07:44"), d("Videos", "2026-09-28 21:15")]);
    put(&format!(r"{HOME}\Desktop"), vec![f("WinRust.lnk", "2026-11-26 08:13", 1100), f("todo.txt", "2026-11-24 22:15", 640)]);

    put(&format!(r"{HOME}\Documents"), vec![d("Contracts", "2026-10-12 11:20"), f("Plan 2027.docx", "2026-11-25 18:44", 49_152), f("budget.xlsx", "2026-11-19 09:05", 31_744), f("Client brief.pdf", "2026-11-03 15:40", 812_000)]);
    put(&format!(r"{HOME}\Documents\Contracts"), vec![f("lease.pdf", "2026-09-14 12:00", 420_000)]);
    put(&format!(r"{HOME}\Downloads"), vec![f("WinRust.exe", "2026-11-26 08:15", 8_178_892), f("wallpaper.jpg", "2026-11-26 07:58", 4_299_161), f("invoice-november.pdf", "2026-11-25 16:02", 225_280), f("setup-logs.zip", "2026-11-22 10:41", 1_363_148), f("Inter-4.0.zip", "2026-11-04 09:12", 5_872_025), f("screenshot-2026-10-29.png", "2026-10-29 14:20", 812_000)]);
    put(&format!(r"{HOME}\Music"), vec![]);
    put(&format!(r"{HOME}\Pictures"), vec![d("Screenshots", "2026-11-26 07:44"), f("aurora.jpg", "2026-11-12 23:41", 3_891_200), f("bloom.jpg", "2026-11-20 18:05", 1_820_160), f("mountains.jpg", "2026-11-14 20:10", 3_774_873), f("wallpaper.jpg", "2026-11-26 07:58", 4_299_161), f("waves.jpg", "2026-10-30 11:22", 2_457_600)]);
    put(&format!(r"{HOME}\Pictures\Screenshots"), vec![f("desktop.png", "2026-11-26 07:44", 1_520_640), f("file-manager.png", "2026-11-26 07:42", 1_118_208), f("settings.png", "2026-11-26 07:41", 1_187_840), f("task-manager.png", "2026-11-26 07:40", 1_443_840), f("terminal.png", "2026-11-26 07:39", 1_140_736)]);
    put(&format!(r"{HOME}\Videos"), vec![]);
    t
}

/// An item of the made-up Recycle Bin: the id of its `$I` file, where it was, how big, when it went.
pub fn bin_item(id: &str, orig: &str, size: u64, deleted: &str, dir: bool) -> BinItem {
    let base = r"C:\$Recycle.Bin\S-1-5-21-1004336348-1177238915-682003330-1001";
    BinItem { info: p(&format!(r"{base}\$I{id}")), data: p(&format!(r"{base}\$R{id}")), orig: p(orig), size, deleted: when(deleted), dir }
}

/// What the made-up Recycle Bin holds (in no order: the window sorts).
pub fn bin_list() -> Vec<BinItem> {
    let b = bin_item;
    vec![
        b("3F9A2B.zip", &format!(r"{HOME}\Downloads\setup-logs.zip"), 1_363_148, "2026-11-26 16:05", false),
        b("A12C88.png", &format!(r"{HOME}\Pictures\Screenshots\old-settings.png"), 1_187_840, "2026-11-26 09:12", false),
        b("B7710E", r"C:\Projects\dead-shelter\node_modules", 88_080_384, "2026-11-25 22:40", true),
        b("C0DE41.docx", &format!(r"{HOME}\Documents\Plan 2026 (draft).docx"), 49_152, "2026-11-24 18:20", false),
        b("D9150A.log", r"C:\Temp\install.log", 18_400, "2026-11-24 09:12", false),
        b("E44B17.fig", r"D:\Projects\duet\design-v1.fig", 24_117_248, "2026-11-20 14:03", false),
        b("F2029C.tmp", r"C:\Windows\Temp\~setup.tmp", 2_400_000, "2026-11-19 07:58", false),
        b("G7E31D.jpg", &format!(r"{HOME}\Pictures\IMG_2031 copy.jpg"), 5_033_164, "2026-11-12 23:41", false),
        b("H0B6F2.pdf", &format!(r"{HOME}\Downloads\invoice-october.pdf"), 225_280, "2026-10-30 11:22", false),
        b("I5C09A.toml", r"C:\Projects\WinRust\config-old.toml", 3100, "2026-10-28 10:00", false),
        b("J81D47.vhdx", r"D:\Backups\system-2026-09-01.vhdx", 118_111_600_640, "2026-10-01 03:10", false),
        b("K2A9E5.md", r"C:\Projects\notes-2025.md", 6100, "2025-12-31 21:00", false),
    ]
}

fn drive_list() -> Vec<DriveInfo> {
    let g = |x: f64| (x * GIB) as u64;
    vec![
        DriveInfo { root: p(r"C:\"), label: "Local Disk (C:)".into(), kind: DriveKind::Ssd, fs: "NTFS".into(), total: g(953.0), free: g(349.0), removable: false },
        DriveInfo { root: p(r"D:\"), label: "Data (D:)".into(), kind: DriveKind::Hdd, fs: "NTFS".into(), total: g(1863.0), free: g(1142.0), removable: false },
        DriveInfo { root: p(r"E:\"), label: "USB Drive (E:)".into(), kind: DriveKind::Usb, fs: "exFAT".into(), total: g(58.0), free: g(41.0), removable: true },
        DriveInfo { root: p(r"Z:\"), label: "Network Drive (Z:)".into(), kind: DriveKind::Net, fs: "SMB share".into(), total: g(2048.0), free: g(61.0), removable: false },
    ]
}

/// The standard folders of the profile, in the order of `pins::known_dirs`.
const STANDARD: [(&str, Special); 6] = [("Desktop", Special::Desktop), ("Downloads", Special::Downloads), ("Documents", Special::Documents), ("Pictures", Special::Pictures), ("Music", Special::Music), ("Videos", Special::Videos)];

/// The list of pins the made-up machine starts with: the standard folders and three of the user's own.
fn pin_list() -> Vec<PathBuf> {
    STANDARD.iter().map(|(n, _)| p(&format!(r"{HOME}\{n}"))).chain([r"C:\Projects", r"C:\Projects\atlas", r"C:\Projects\duet"].map(p)).collect()
}

fn places(drives: Vec<DriveInfo>, pins: &[PathBuf]) -> Places {
    let home = Place { title: "Home".into(), path: p(HOME), icon: IconKind::Home, pinned: false };
    let pin = |q: &PathBuf| {
        let title = q.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let special = STANDARD.iter().find(|(n, _)| *q == p(&format!(r"{HOME}\{n}"))).map(|s| s.1);
        Place { title, path: q.clone(), icon: IconKind::Folder(special), pinned: true }
    };
    Places::new([home].into_iter().chain(pins.iter().map(pin)).collect(), drives)
}

/// A made-up photograph: a soft gradient, so that the thumbnails of a state have something to show. `seed` picks the colours.
fn picture(seed: u32, w: i32, h: i32) -> Vec<u32> {
    const SKY: [(u32, u32); 5] = [(0x2b3a67, 0xe8a87c), (0x1b4d3e, 0xa3d9a5), (0x3a2f5b, 0xf2b5d4), (0x14213d, 0x6ab0de), (0x5c2a2a, 0xf0c27b)];
    let (a, b) = SKY[seed as usize % SKY.len()];
    let mix = |x: u32, y: u32, t: f32| {
        let k = |s: u32| (((x >> s & 255) as f32) * (1.0 - t) + ((y >> s & 255) as f32) * t) as u32;
        k(16) << 16 | k(8) << 8 | k(0)
    };
    let mut px = vec![0u32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let t = y as f32 / h as f32;
            let ridge = (((x as f32 / w as f32) * 7.0 + seed as f32).sin() * 0.12 + 0.62).clamp(0.0, 1.0);
            let base = if t > ridge { mix(0x0e1118, 0x2a3140, (t - ridge) * 2.0) } else { mix(a, b, t / ridge.max(0.01)) };
            px[(y * w + x) as usize] = 0xff00_0000 | base;
        }
    }
    px
}

// ---------------------------------------------------------------------------------------------------------------------
// the machine that touches nothing

pub struct Fake {
    pub fs: Mutex<HashMap<PathBuf, Vec<Row>>>,
    pub drives: Mutex<Vec<DriveInfo>>,
    /// The Recycle Bin: what the window asks to restore or delete is gone from it here, so that the next listing shows it.
    pub bin: Mutex<Vec<BinItem>>,
    /// The list of Quick access as the pins file has it: the standard folders and the user's own in one.
    pub pins: Mutex<Vec<PathBuf>>,
    flags: Mutex<(bool, bool)>,
    pub job: Mutex<Option<JobView>>,
    /// The pastes that wait for the job.
    pub queue: Mutex<Vec<Wait>>,
    /// Every call the window made on the machine, in order, as a line of text.
    pub calls: Mutex<Vec<String>>,
    era: AtomicU32,
    /// Windows' single-click option, as a test sets it.
    pub single: AtomicBool,
    /// Searches and the bin are not answered at once, as a test or a state sets it: the answer is the test's to bring.
    pub slow: AtomicBool,
    /// The clipboard holds nothing Paste can take, as a test sets it.
    pub clip_empty: AtomicBool,
    /// What the window kept for next time (never a file: a test must not touch the real settings).
    pub settings: Mutex<HashMap<String, String>>,
    /// The files on the made-up clipboard (what a test or a state of the design put there; Copy and Cut do not change it).
    pub clip: Mutex<Option<(Vec<PathBuf>, bool)>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self { fs: Mutex::new(tree()), drives: Mutex::new(drive_list()), bin: Mutex::new(bin_list()), pins: Mutex::new(pin_list()), flags: Mutex::new((false, true)), job: Mutex::new(None), queue: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()), era: AtomicU32::new(1), single: AtomicBool::new(false), slow: AtomicBool::new(false), clip_empty: AtomicBool::new(false), settings: Mutex::new(HashMap::new()), clip: Mutex::new(None) }
    }
}

impl Fake {
    fn note(&self, s: impl Into<String>) {
        self.calls.lock().unwrap().push(s.into());
    }

    /// The calls so far, and forgets them.
    pub fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    fn size_of(&self, dir: &Path) -> u64 {
        let fs = self.fs.lock().unwrap();
        fn walk(fs: &HashMap<PathBuf, Vec<Row>>, d: &Path) -> u64 {
            fs.get(d).map_or(0, |v| v.iter().map(|r| if r.dir { walk(fs, &d.join(&r.name)) } else { r.size }).sum())
        }
        walk(&fs, dir)
    }
}

impl Backend for Fake {
    fn clock(&self) -> Clock {
        now()
    }

    fn list(&self, dir: &Path, o: &Opts) -> Option<Vec<Row>> {
        let rows = self.peek(dir, o)?;
        self.era.fetch_add(1, Relaxed);
        Some(rows)
    }

    fn peek(&self, dir: &Path, o: &Opts) -> Option<Vec<Row>> {
        let mut rows = self.fs.lock().unwrap().get(dir)?.clone();
        self.sort(&mut rows, o);
        Some(rows)
    }

    fn sort(&self, rows: &mut Vec<Row>, o: &Opts) {
        let c = now();
        crate::bucket_set(c.now, c.off);
        crate::sort_rows_with(rows, o.col, o.asc, !o.folders_first, o.group);
        crate::add_headers_with(rows, o.group);
    }

    fn is_target(&self, p: &Path) -> bool {
        self.fs.lock().unwrap().contains_key(p)
    }

    fn bar(&self) -> bool {
        false
    }

    fn places(&self) -> Places {
        places(self.drives.lock().unwrap().clone(), &self.pins.lock().unwrap())
    }

    fn search(&self, _owner: isize, _seq: u32, dir: &Path, q: &str, scope: Option<Scope>) -> Option<Found> {
        self.note(scope.map_or_else(|| format!("search {q}"), |s| format!("search {q} {}", s.name())));
        if self.slow.load(Relaxed) {
            return None;
        }
        let q = q.to_lowercase();
        let fs = self.fs.lock().unwrap();
        let mut rows = Vec::new();
        fn walk(fs: &HashMap<PathBuf, Vec<Row>>, d: &Path, q: &str, depth: u32, out: &mut Vec<Row>) {
            let Some(v) = fs.get(d) else { return };
            for r in v {
                let at = d.join(&r.name);
                if r.name.to_lowercase().contains(q) {
                    out.push(Row { name: at.to_string_lossy().into_owned(), ..r.clone() });
                }
                if r.dir && depth < 6 {
                    walk(fs, &at, q, depth + 1, out);
                }
            }
        }
        let drive: PathBuf = dir.components().take(2).collect();
        match scope {
            Some(Scope::Pc) => self.drives.lock().unwrap().iter().for_each(|d| walk(&fs, &d.root, &q, 0, &mut rows)),
            Some(Scope::Drive) => walk(&fs, &drive, &q, 0, &mut rows),
            _ => walk(&fs, dir, &q, 0, &mut rows),
        }
        Some(Found { rows, more: String::new(), scope: scope.unwrap_or(Scope::Folder) })
    }

    fn flag(&self, f: Flag) -> bool {
        let g = self.flags.lock().unwrap();
        match f {
            Flag::Group => g.0,
            Flag::FoldersFirst => g.1,
        }
    }

    fn set_flag(&self, f: Flag, on: bool) {
        let mut g = self.flags.lock().unwrap();
        match f {
            Flag::Group => g.0 = on,
            Flag::FoldersFirst => g.1 = on,
        }
    }

    fn setting(&self, name: &str) -> Option<String> {
        self.settings.lock().unwrap().get(name).cloned()
    }

    fn set_setting(&self, name: &str, value: &str) {
        self.settings.lock().unwrap().insert(name.to_string(), value.to_string());
    }

    fn new_typed(&self, dir: &Path, t: &NewType) -> Result<String, String> {
        let name = format!("New {}{}", t.name, t.ext);
        self.fs.lock().unwrap().get_mut(dir).ok_or("no such folder")?.push(file_row(&name, "2026-11-26 17:30", 0));
        self.note(format!("new_typed {name}"));
        Ok(name)
    }

    fn new_entry(&self, dir: &Path, folder: bool) -> Option<String> {
        let mut fs = self.fs.lock().unwrap();
        let base = if folder { "New folder" } else { "New text document.txt" };
        let list = fs.get_mut(dir)?;
        let mut name = base.to_string();
        let mut n = 2;
        while list.iter().any(|r| r.name.eq_ignore_ascii_case(&name)) {
            name = match base.rsplit_once('.') {
                Some((s, e)) if !folder => format!("{s} ({n}).{e}"),
                _ => format!("{base} ({n})"),
            };
            n += 1;
        }
        list.push(if folder { dir_row(&name, "2026-11-26 17:30") } else { file_row(&name, "2026-11-26 17:30", 0) });
        if folder {
            fs.insert(dir.join(&name), vec![]);
        }
        drop(fs);
        self.note(format!("new_entry {name}"));
        Some(name)
    }

    fn rename(&self, dir: &Path, old: &str, new: &str) -> Result<(), String> {
        self.note(format!("rename {old} -> {new}"));
        let mut fs = self.fs.lock().unwrap();
        let list = fs.get_mut(dir).ok_or("no such folder")?;
        let r = list.iter_mut().find(|r| r.name == old).ok_or("no such item")?;
        r.name = new.to_string();
        Ok(())
    }

    fn real_paths(&self, paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
        Ok(paths.to_vec())
    }

    fn facts(&self, path: &Path) -> Facts {
        let mut f = Facts::default();
        let fs = self.fs.lock().unwrap();
        if let Some(v) = fs.get(path) {
            let d = v.iter().filter(|r| r.dir).count();
            f.contains = Some((d, v.len() - d, false));
        }
        drop(fs);
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        f.dims = match name.as_str() {
            "aurora.jpg" | "mountains.jpg" | "waves.jpg" | "img_2031.jpg" => Some((2400, 1600)),
            "bloom.jpg" | "img_2040.png" => Some((1200, 1800)),
            "wallpaper.jpg" => Some((2560, 1440)),
            "desktop.png" | "screenshot-2026-10-29.png" => Some((1440, 900)),
            "task-manager.png" => Some((1360, 860)),
            _ => None,
        };
        if path.is_dir() || name.is_empty() || self.fs.lock().unwrap().contains_key(path) {
            f.size = Some(self.size_of(path));
        }
        f
    }

    fn job(&self) -> Option<JobView> {
        self.job.lock().unwrap().clone()
    }

    fn busy(&self) -> bool {
        self.job.lock().unwrap().is_some()
    }

    fn queue(&self) -> Vec<Wait> {
        self.queue.lock().unwrap().clone()
    }

    fn stop_jobs(&self) -> bool {
        self.note("stop_jobs");
        self.queue.lock().unwrap().clear();
        self.busy()
    }

    fn tool(&self, _name: &str) -> bool {
        true
    }

    fn era(&self) -> u32 {
        self.era.load(Relaxed)
    }

    fn single_click(&self) -> bool {
        self.single.load(Relaxed)
    }

    fn can_paste(&self) -> bool {
        !self.clip_empty.load(Relaxed)
    }

    fn clip_files(&self) -> Option<(Vec<PathBuf>, bool)> {
        self.clip.lock().unwrap().clone()
    }

    fn bin_items(&self, _owner: isize, _seq: u32) -> Option<Vec<BinItem>> {
        (!self.slow.load(Relaxed)).then(|| self.bin.lock().unwrap().clone())
    }

    fn program(&self, name: &str) -> Option<PathBuf> {
        ["cmd", "code"].contains(&name).then(|| p(&format!(r"C:\Windows\System32\{name}.exe")))
    }

    fn run(&self, _owner: isize, d: Do) {
        self.note(format!("{d:?}"));
        match &d {
            Do::JobPause(on) => {
                if let Some(j) = self.job.lock().unwrap().as_mut() {
                    j.paused = *on;
                }
            }
            Do::Pin(q) => _ = crate::pins::toggle(&mut self.pins.lock().unwrap(), q),
            Do::MovePin { path, before } => _ = crate::pins::move_before(&mut self.pins.lock().unwrap(), path, before.as_deref()),
            Do::JobDrop(id) => self.queue.lock().unwrap().retain(|q| q.id != *id),
            Do::BinRestore(ids) | Do::BinPurge(ids) | Do::BinEmpty(ids) | Do::BinTake { ids, .. } => self.bin.lock().unwrap().retain(|i| !ids.contains(&i.info)),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the states

/// The board's copy: 46 % of 684 files and 2.6 GB at 112 MB a second.
fn demo_job(label: String) -> JobView {
    let all = (2.6 * GIB) as u64;
    JobView {
        label,
        frac: Some(0.46),
        can_pause: true,
        keeps: true,
        rate: 112 << 20,
        left: Some(13),
        files: (315, 684),
        bytes: ((1.2 * GIB) as u64, all),
        file: r"node_modules\@babel\runtime\helpers\esm\asyncToGenerator.js".into(),
        ..JobView::default()
    }
}

/// A window in a state of the design, and the machine it runs on.
#[must_use]
pub fn build(state: &str) -> (Fm, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let mut fm = Fm::new(fake.clone(), p(r"C:\"));
    fm.flags_from_backend();
    fm.places = fake.places();
    fm.tabs = vec![p(r"C:\"), p(&format!(r"{HOME}\Downloads"))];
    let mut cx = winrust_ui::frame::Cx::default();
    let go = |fm: &mut Fm, d: &str, cx: &mut winrust_ui::frame::Cx| {
        fm.load(match d { "pc" => pc_dir(), "bin" => bin_dir(), _ => p(d) }, true, false, cx);
        fm.tabs[0] = fm.dir.clone();
    };
    let pics = format!(r"{HOME}\Pictures");
    match state {
        "this-pc" | "net-share" => {
            // the mapped drive under the name of its share
            if state == "net-share" {
                for d in fake.drives.lock().unwrap().iter_mut().filter(|d| d.kind == DriveKind::Net) {
                    d.label = format!("{} (Z:)", super::live::share_title(r"\\atlas\design").unwrap_or_default());
                }
                fm.places = fake.places();
            }
            fm.tabs = vec![pc_dir()];
            go(&mut fm, "pc", &mut cx);
        }
        "images" | "pictures-list" => {
            fm.tabs = vec![p(&pics)];
            go(&mut fm, &pics, &mut cx);
            fm.select_names(&["mountains.jpg".to_string()]);
        }
        "recycle-bin" | "recycle-bin-menu" | "recycle-bin-search" | "recycle-bin-ask" | "recycle-bin-empty" => {
            if state == "recycle-bin-empty" {
                fake.bin.lock().unwrap().clear();
            }
            fm.tabs = vec![bin_dir()];
            go(&mut fm, "bin", &mut cx);
            if state == "recycle-bin-search" {
                fm.srch.set_text("downloads");
                fm.bin_set_filter("downloads", &mut cx);
            }
            let pick = fm.bin.iter().find(|i| i.name().starts_with("Plan 2026")).map(|i| i.info.to_string_lossy().into_owned());
            if let Some(n) = pick.filter(|_| state != "recycle-bin-search") {
                fm.select_names(&[n]);
            }
        }
        "empty" => {
            fm.tabs = vec![p(&format!(r"{HOME}\Music"))];
            go(&mut fm, &format!(r"{HOME}\Music"), &mut cx);
        }
        "search" | "search-pc" | "nothing-found" => {
            if state != "nothing-found" {
                fm.tabs[0] = p(r"C:\Projects\WinRust");
            }
            go(&mut fm, if state == "nothing-found" { r"C:\" } else { r"C:\Projects\WinRust" }, &mut cx);
            fm.scope = Some(if state == "search-pc" { Scope::Pc } else { Scope::Folder });
            fm.srch.set_text(if state == "nothing-found" { "zzzz" } else { "read" });
            fm.run_search(if state == "nothing-found" { "zzzz" } else { "read" }, &mut cx);
        }
        "large-icons" => {
            fm.tabs = vec![p(&pics)];
            fm.view = View::Icons;
            go(&mut fm, &pics, &mut cx);
            fm.select_names(&["mountains.jpg".to_string()]);
        }
        "icons-xl" | "icons-m" | "icons-s" | "icons-s-pictures" => {
            fm.view = View::Icons;
            fm.tile = match state { "icons-xl" => 3, "icons-m" => 1, _ => 0 };
            let at = if state == "icons-s-pictures" { pics.as_str() } else { r"C:\" };
            fm.tabs[0] = p(at);
            go(&mut fm, at, &mut cx);
            fm.select_names(&[if state == "icons-s-pictures" { "mountains.jpg" } else { "Projects" }.to_string()]);
        }
        "grouped" | "grouped-icons" => {
            fm.view = if state == "grouped" { View::List } else { View::Icons };
            fm.group = true;
            fm.sort = (1, false);
            go(&mut fm, r"C:\", &mut cx);
            fm.select_names(&["Projects".to_string()]);
        }
        "deep" => {
            fm.tabs = vec![p(r"C:\Projects\WinRust\plugins")];
            go(&mut fm, r"C:\Projects\WinRust\plugins", &mut cx);
        }
        "many" => {
            // a folder of 10,000 items for the benchmark
            let rows: Vec<Row> = (0..10_000u32).map(|i| if i % 9 == 0 { dir_row(&format!("folder {i:05}"), "2026-11-20 10:00") } else { file_row(&format!("file {i:05}.txt"), "2026-11-21 11:30", 1000 + u64::from(i) * 37) }).collect();
            fake.fs.lock().unwrap().insert(p(r"C:\Many"), rows);
            go(&mut fm, r"C:\Many", &mut cx);
        }
        _ => {
            go(&mut fm, r"C:\", &mut cx);
            fm.select_names(&["Projects".to_string()]);
        }
    }
    match state {
        "shortcuts" => {
            // the desktop's shortcut, shown as Explorer shows it
            let desktop = format!(r"{HOME}\Desktop");
            fm.tabs = vec![p(&desktop)];
            go(&mut fm, &desktop, &mut cx);
            fm.select_names(&["WinRust.lnk".to_string()]);
        }
        "recycle-bin-loading" => {
            fake.slow.store(true, Relaxed);
            go(&mut fm, "bin", &mut cx);
            fm.tabs = vec![bin_dir()];
        }
        "searching" => {
            fake.slow.store(true, Relaxed);
            fm.scope = Some(Scope::Pc);
            fm.srch.set_text("report");
            fm.run_search("report", &mut cx);
        }
        "clip-cut" | "clip-copy" => {
            // two files of the folder are on the clipboard: dimmed when they were cut, outlined when they were copied (#681)
            *fake.clip.lock().unwrap() = Some((vec![p(r"C:\Projects"), p(r"C:\config.toml")], state == "clip-cut"));
            fm.clip_refresh();
        }
        "no-preview" => {
            fm.pv = false;
            fm.select_names(&["Projects".to_string()]);
        }
        "file-menu" => {
            fm.select_names(&["Projects".to_string()]);
            fm.hook = Hook::ItemMenu;
        }
        "recycle-bin-menu" => fm.hook = Hook::ItemMenu,
        "recycle-bin-ask" => fm.hook = Hook::EmptyAsk,
        "delete-ask" => fm.hook = Hook::PurgeAsk, // Shift+Del on the picked folder (Projects)
        "place-menu" => fm.hook = Hook::PlaceMenu,
        // the board's "Could not start · toast": notes.txt is picked, the app chosen for it did not start
        "open-with-failed" => {
            fm.select_names(&["install.log".to_string()]);
            fm.hook = Hook::StartFailed;
        }
        "folder-menu" => {
            fm.list.sel.clear();
            fm.hook = Hook::FolderMenu;
        }
        "view-menu" => fm.hook = Hook::ViewMenu,
        // the second tab in the hand, pulled off the strip
        "tab-tear" => (fm.tab_drag, fm.tab_out, fm.tab_at) = (Some(1), true, (560.0, 190.0)),
        "new-menu" => {
            let t = |ext: &str, name: &str| super::newtypes::NewType { ext: ext.into(), name: name.into(), make: super::newtypes::Make::Empty };
            fm.new_types = vec![t(".zip", "Compressed (zipped) folder"), t(".xlsx", "Microsoft Excel Worksheet"), t(".docx", "Microsoft Word Document"), t(".rtf", "Rich Text Document")];
            fm.hook = Hook::NewMenu;
        }
        "renaming" => {
            fm.select_names(&["Projects".to_string()]);
            if let Some(i) = fm.one() {
                fm.rename_begin(i, &mut cx);
            }
        }
        s if s.starts_with("copy") || s == "close-ask" => {
            // the names of the board; the verbs are the program's own, in the language of the render
            let name = |n: &str, cut: bool| crate::jobs::named(&[p(n)], cut).0;
            let mut job = demo_job(name("Temp", false));
            job.paused = s.starts_with("copy-paused");
            if s == "copy-calc" {
                (job.frac, job.rate, job.left, job.files, job.bytes, job.file) = (None, 0, None, (0, 0), (0, 0), String::new());
            }
            if s.contains("queue") || s == "close-ask" {
                let w = |id: u64, n: &str, cut: bool, to: &str| Wait { id, label: name(n, cut), to: p(to) };
                *fake.queue.lock().unwrap() = vec![w(1, "Screenshots", true, r"D:\"), w(2, "design-assets", false, r"E:\"), w(3, "Plan 2027.docx", false, &format!(r"{HOME}\Documents"))];
            }
            let end = |how: How| JobEnd { id: 7, noun: "Temp".into(), how, frac: 0.92, ..JobEnd::default() };
            match s {
                "copy-done" => fm.ended = Some((end(How::Done), u64::MAX)),
                "copy-cancelled" => fm.ended = Some((end(How::Cancelled), u64::MAX)),
                "copy-failed" => {
                    let by = |who: &str| winrust_common::tf!("занят: {}", "in use by {}", ja: "{} が使用中", pt: "em uso por {}", zh: "正被 {} 使用", who);
                    let denied = winrust_common::t!("нет доступа", "access denied", ja: "アクセスが拒否されました", pt: "acesso negado", zh: "拒绝访问");
                    let files = [("session.lock", by("Telegram")), (r"cache\index.db", denied.to_string()), ("setup-2026-11.log", by("Installer"))];
                    fm.fails.push(JobEnd { files: files.into_iter().map(|(n, w)| (format!(r"Temp\{n}"), w)).collect(), retry: true, ..end(How::Failed) });
                }
                _ => *fake.job.lock().unwrap() = Some(job),
            }
            fm.job = fake.job.lock().unwrap().clone();
            fm.job_open = matches!(s, "copy-details" | "copy-paused" | "copy-calc" | "copy-queue");
            if s == "close-ask" {
                fm.hook = Hook::CloseAsk;
            }
            fm.select_names(&["Projects".to_string()]);
        }
        s if s.starts_with("pins-") => {
            // the mockup's "Pinned folders", and what it has no state for: a long name, only own pins, a row in the hand, files over one
            match s {
                "pins-none" => fake.pins.lock().unwrap().truncate(STANDARD.len()),
                "pins-only" => _ = fake.pins.lock().unwrap().drain(..STANDARD.len()),
                "pins-long" => *fake.pins.lock().unwrap() = [r"C:\Projects\Contracts and invoices 2026 (signed)", r"\\atlas\design\Фото", r"C:\Projects"].map(p).to_vec(),
                _ => {}
            }
            fm.places = fake.places();
            fm.pins_folded = s.starts_with("pins-folded");
            if s.ends_with("open") {
                go(&mut fm, r"C:\Projects\atlas", &mut cx);
            }
            match s {
                "pins-scrolled" => {
                    fm.side.set_extent(4000.0, 100.0);
                    fm.side.follow(220.0, 0);
                }
                "pins-drag" => (fm.pin_press, fm.pin_moved, fm.pin_gap) = (Some((9, 0.0, 0.0)), true, Some(7)),
                "pins-drag-standard" => (fm.pin_press, fm.pin_moved, fm.pin_gap) = (Some((2, 0.0, 0.0)), true, Some(7)),
                "pins-drop" => fm.drop_hl = Some(super::model::DropAt::Place(p(r"C:\Projects\duet"))),
                _ => {}
            }
        }
        "usb-ejected" => {
            fake.drives.lock().unwrap().retain(|d| d.root != p(r"E:\"));
            fm.places = fake.places();
            fm.select_names(&["Projects".to_string()]);
        }
        _ => {}
    }
    // the pictures of the state: a made-up photograph for every image in view
    let era = fm.era;
    let paths: Vec<(usize, PathBuf)> = (0..fm.rows.len()).filter(|&i| !fm.at_bin() && !fm.rows[i].dir && crate::is_pic(&fm.row_path(i))).map(|i| (i, fm.row_path(i))).collect();
    for (k, (_, path)) in paths.into_iter().enumerate() {
        fm.got_picture(era, path, false, (96, 72), picture(k as u32, 96, 72));
    }
    fm.title_sent.clone_from(&fm.title);
    let _ = Ren { name: String::new(), field: winrust_ui::widgets::field_model::TextField::new(), bad: 0 };
    (fm, fake)
}

/// What `--render`, `--bench` and `--selftest` run: the window in the state `state` ("" is the first one).
#[must_use]
pub fn demo(state: &str) -> Box<dyn App> {
    // the "Choose an app" window is a window of its own (`open-with`, `open-with-loading`..)
    if let Some(c) = crate::openwith::demo(state) {
        return Box::new(c);
    }
    Box::new(build(state).0)
}
