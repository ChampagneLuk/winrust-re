//! The parts that used to be links to Windows' Settings: proxy, VPN (Remote Access API), disk cleanup (temp files, recycle bin),
//! night light and the list of installed programs. Only documented Win32 calls; nothing here runs a shell.
use crate::sys::{self, wide};
use std::{
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, SystemTime},
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::Rras::*,
    Networking::WinInet::{INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED, InternetSetOptionW},
    System::Registry::HKEY_CURRENT_USER,
};

use winrust_common::from_wide as utf16;

// ---- proxy (the per-user WinINet settings every browser and the system read) ----

pub const INET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

pub fn proxy_text() -> String {
    sys::string_long(HKEY_CURRENT_USER, INET, "ProxyServer").filter(|s| !s.is_empty()).unwrap_or_else(|| t!("не задан", "not set", ja: "未設定", pt: "não definido", zh: "未设置").into())
}

pub fn pac_text() -> String {
    sys::string_long(HKEY_CURRENT_USER, INET, "AutoConfigURL").filter(|s| !s.is_empty()).unwrap_or_else(|| t!("не задан", "not set", ja: "未設定", pt: "não definido", zh: "未设置").into())
}

/// A proxy address as WinINet takes it: `host:port` or `http=h:p;https=h:p`. Empty clears it.
pub fn valid_proxy(s: &str) -> bool {
    s.len() <= 200 && !s.chars().any(|c| c.is_control() || c == ' ' || c == '"' || c == '<' || c == '>')
}

/// A script address for automatic configuration: http(s) or file URL.
pub fn valid_pac(s: &str) -> bool {
    s.is_empty() || (s.len() <= 400 && ["http://", "https://", "file://"].iter().any(|p| s.to_ascii_lowercase().starts_with(p)) && !s.chars().any(|c| c.is_control() || c == ' '))
}

/// Saves the proxy address (or the script address) and tells running programs to read the settings again.
pub fn set_proxy(pac: bool, v: &str) -> bool {
    let ok = sys::set_hkcu_string(INET, if pac { "AutoConfigURL" } else { "ProxyServer" }, v);
    if ok && !pac && !v.is_empty() {
        sys::set_hkcu_dword(INET, "ProxyEnable", 1);
    }
    proxy_changed();
    ok
}

pub fn proxy_changed() {
    unsafe {
        InternetSetOptionW(null(), INTERNET_OPTION_SETTINGS_CHANGED, null(), 0);
        InternetSetOptionW(null(), INTERNET_OPTION_REFRESH, null(), 0);
    }
}

// ---- VPN ----

#[derive(Clone, Debug)]
pub struct Vpn {
    pub name: String,
    pub pbk: Option<String>, // the phone book that holds it (None: the default one)
    pub on: bool,
}

fn user_pbk() -> Option<String> {
    let p = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk");
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

fn entries(pbk: Option<&str>) -> Vec<String> {
    let w = pbk.map(wide);
    let (mut cb, mut n) = (size_of::<RASENTRYNAMEW>() as u32, 0u32);
    let mut v: Vec<RASENTRYNAMEW> = vec![unsafe { std::mem::zeroed() }; 1];
    v[0].dwSize = cb;
    let ptr = |w: &Option<Vec<u16>>| w.as_ref().map_or(null(), |w| w.as_ptr());
    let mut rc = unsafe { RasEnumEntriesW(null(), ptr(&w), v.as_mut_ptr(), &mut cb, &mut n) };
    if rc == ERROR_BUFFER_TOO_SMALL {
        v = vec![unsafe { std::mem::zeroed() }; cb as usize / size_of::<RASENTRYNAMEW>() + 1];
        v.iter_mut().for_each(|e| e.dwSize = size_of::<RASENTRYNAMEW>() as u32);
        rc = unsafe { RasEnumEntriesW(null(), ptr(&w), v.as_mut_ptr(), &mut cb, &mut n) };
    }
    if rc != 0 {
        return vec![];
    }
    v.iter().take(n as usize).map(|e| utf16(&e.szEntryName)).collect()
}

fn active() -> Vec<(String, HRASCONN)> {
    let (mut cb, mut n) = (size_of::<RASCONNW>() as u32, 0u32);
    let mut v: Vec<RASCONNW> = vec![unsafe { std::mem::zeroed() }; 1];
    v[0].dwSize = cb;
    let mut rc = unsafe { RasEnumConnectionsW(v.as_mut_ptr(), &mut cb, &mut n) };
    if rc == ERROR_BUFFER_TOO_SMALL {
        v = vec![unsafe { std::mem::zeroed() }; cb as usize / size_of::<RASCONNW>() + 1];
        v.iter_mut().for_each(|e| e.dwSize = size_of::<RASCONNW>() as u32);
        rc = unsafe { RasEnumConnectionsW(v.as_mut_ptr(), &mut cb, &mut n) };
    }
    if rc != 0 {
        return vec![];
    }
    v.iter().take(n as usize).map(|c| (utf16(&c.szEntryName), c.hrasconn)).collect()
}

/// The VPN profiles of this PC (Settings' VPN list and the classic ones) and whether each is connected.
pub fn vpns() -> Vec<Vpn> {
    let on = active();
    let mut out: Vec<Vpn> = vec![];
    for (pbk, names) in [(None, entries(None)), (user_pbk(), user_pbk().map_or(vec![], |p| entries(Some(&p))))] {
        for name in names {
            if !out.iter().any(|v| v.name == name) {
                out.push(Vpn { on: on.iter().any(|c| c.0 == name), name, pbk: pbk.clone() });
            }
        }
    }
    out
}

pub fn ras_error(code: u32) -> String {
    let mut buf = [0u16; 256];
    if unsafe { RasGetErrorStringW(code, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
        let s = utf16(&buf);
        if !s.is_empty() {
            return s;
        }
    }
    tf!("код {}", "code {}", ja: "コード {}", pt: "código {}", zh: "代码 {}", code)
}

/// Dials a profile with the credentials Windows saved for it. Blocks until it is up or has failed: call from a thread.
pub fn dial(name: &str, pbk: Option<&str>) -> Result<(), String> {
    unsafe {
        let mut p: RASDIALPARAMSW = std::mem::zeroed();
        p.dwSize = size_of::<RASDIALPARAMSW>() as u32;
        for (d, s) in p.szEntryName.iter_mut().zip(name.encode_utf16().take(256)) {
            *d = s;
        }
        let w = pbk.map(wide);
        let wp = w.as_ref().map_or(null(), |w| w.as_ptr());
        let mut saved = 0;
        let rc = RasGetEntryDialParamsW(wp, &mut p, &mut saved);
        if rc != 0 {
            return Err(ras_error(rc));
        }
        let mut h: HRASCONN = null_mut();
        let rc = RasDialW(null(), wp, &p, 0, null(), &mut h);
        p.szPassword.fill(0);
        if rc != 0 {
            if !h.is_null() {
                RasHangUpW(h);
            }
            return Err(if rc == ERROR_AUTHENTICATION_FAILURE || saved == 0 { t!("Нет сохранённого пароля: введите его один раз в параметрах VPN Windows", "No saved password: enter it once in Windows' VPN settings", ja: "保存されたパスワードがありません。Windows の VPN 設定で一度入力してください", pt: "Nenhuma senha salva: digite-a uma vez nas configurações de VPN do Windows", zh: "没有保存的密码：请先在 Windows 的 VPN 设置中输入一次").into() } else { ras_error(rc) });
        }
        Ok(())
    }
}

/// Hangs up the connection of that profile.
pub fn hang_up(name: &str) -> bool {
    let Some((_, h)) = active().into_iter().find(|c| c.0 == name) else { return false };
    unsafe { RasHangUpW(h) == 0 }
}

// ---- disk cleanup ----

/// u64::MAX: not measured yet.
pub static TEMP_BYTES: AtomicU64 = AtomicU64::new(u64::MAX);

const BIN_UNSET: u64 = u64::MAX;
const BIN_BUSY: u64 = u64::MAX - 1;
/// The recycle bin's size; BIN_UNSET: not measured yet, BIN_BUSY: a query is running off the window's thread (#720).
pub static BIN_BYTES: AtomicU64 = AtomicU64::new(BIN_UNSET);

fn old_enough(m: &std::fs::Metadata, min_age: Duration) -> bool {
    m.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|a| a >= min_age)
}

fn reparse(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}

/// Deletes the files under `dir` that are at least `min_age` old (empty folders go too); files in use, links and junctions are
/// left alone. Returns (bytes freed, files deleted).
pub fn clean_dir(dir: &Path, min_age: Duration) -> (u64, u32) {
    let (mut bytes, mut files) = (0u64, 0u32);
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, 0) };
    for e in rd.flatten() {
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        if reparse(&m) {
            continue;
        }
        if m.is_dir() {
            let (b, f) = clean_dir(&e.path(), min_age);
            (bytes, files) = (bytes + b, files + f);
            let _ = std::fs::remove_dir(e.path()); // only succeeds when empty
        } else if old_enough(&m, min_age) && std::fs::remove_file(e.path()).is_ok() {
            (bytes, files) = (bytes + m.len(), files + 1);
        }
    }
    (bytes, files)
}

/// Bytes of the files under `dir` that `clean_dir` could delete.
pub fn dir_bytes(dir: &Path, min_age: Duration) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .filter_map(|e| Some((e.path(), std::fs::symlink_metadata(e.path()).ok()?)))
        .filter(|(_, m)| !reparse(m))
        .map(|(p, m)| if m.is_dir() { dir_bytes(&p, min_age) } else if old_enough(&m, min_age) { m.len() } else { 0 })
        .sum()
}

const TEMP_AGE: Duration = Duration::from_secs(24 * 3600);

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

/// Measures the temp folder in a thread (it can be large); `done` runs afterwards.
pub fn measure_temp(done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        TEMP_BYTES.store(dir_bytes(&temp_dir(), TEMP_AGE), Relaxed);
        done();
    });
}

/// Deletes the user's temp files older than a day, in a thread; `done` gets the message to show.
pub fn clean_temp(done: impl FnOnce(String) + Send + 'static) {
    std::thread::spawn(move || {
        let (b, n) = clean_dir(&temp_dir(), TEMP_AGE);
        TEMP_BYTES.store(dir_bytes(&temp_dir(), TEMP_AGE), Relaxed);
        done(tf!("Удалено файлов: {} ({})", "Files deleted: {} ({})", ja: "削除したファイル: {} ({})", pt: "Arquivos excluídos: {} ({})", zh: "已删除文件：{}（{}）", n, crate::power::size(b)));
    });
}

pub fn temp_text() -> String {
    match TEMP_BYTES.load(Relaxed) {
        u64::MAX => t!("считаю…", "measuring…", ja: "測定中…", pt: "medindo…", zh: "正在计算…").into(),
        b => crate::power::size(b),
    }
}

/// Size of the recycle bin (all drives).
pub fn bin_bytes() -> u64 {
    use windows_sys::Win32::UI::Shell::*;
    let mut i: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    if unsafe { SHQueryRecycleBinW(null(), &mut i) } == 0 { i.i64Size.max(0) as u64 } else { 0 }
}

/// Takes the slot for a query: false while one is running already.
fn begin_bin(slot: &AtomicU64) -> bool {
    slot.swap(BIN_BUSY, Relaxed) != BIN_BUSY
}

/// Stores the answer of the query; false when the bin was emptied meanwhile (the slot is no longer BUSY: the stale size is dropped).
fn finish_bin(slot: &AtomicU64, bytes: u64) -> bool {
    slot.compare_exchange(BIN_BUSY, bytes.min(BIN_BUSY - 1), Relaxed, Relaxed).is_ok()
}

/// Measures the recycle bin in a thread: SHQueryRecycleBinW walks every drive and can stall on an empty card reader, so it must not
/// run on the window's thread (#720). One query at a time; `done` runs once the size is known.
pub fn measure_bin(done: impl FnOnce() + Send + 'static) {
    if !begin_bin(&BIN_BYTES) {
        return;
    }
    std::thread::spawn(move || {
        if finish_bin(&BIN_BYTES, bin_bytes()) {
            done();
        }
    });
}

/// The size measured by `measure_bin`; None while it is not known.
pub fn bin_known() -> Option<u64> {
    match BIN_BYTES.load(Relaxed) {
        BIN_UNSET | BIN_BUSY => None,
        b => Some(b),
    }
}

/// Empties the recycle bin; Windows asks for the confirmation itself. Returns false when it was refused or cancelled.
pub fn empty_bin(hwnd: HWND) -> bool {
    use windows_sys::Win32::UI::Shell::*;
    let ok = unsafe { SHEmptyRecycleBinW(hwnd, null(), SHERB_NOSOUND) == 0 };
    if ok {
        BIN_BYTES.store(0, Relaxed);
    }
    ok
}

// ---- night light ----
// Windows' own night light is an undocumented per-build registry blob, so this is a colour-temperature filter of its own:
// a gamma ramp on every display, kept by a small background process of this exe (`--nightlight`) that follows the setting.

const NIGHT: &str = r"Software\WinRust\NightLight";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The strengths on offer: Kelvin (0 = off).
pub const NIGHT_STEPS: [u32; 6] = [0, 5500, 4800, 4200, 3600, 2500];
/// Steps between the weakest strength and the strongest: what a slider over the strengths spans.
pub const NIGHT_SPAN: usize = NIGHT_STEPS.len() - 2;

pub fn night_kelvin() -> u32 {
    sys::dword(HKEY_CURRENT_USER, NIGHT, "Kelvin").unwrap_or(0)
}

pub fn night_text() -> String {
    match night_limit().unwrap_or_else(night_kelvin) {
        0 => t!("Выкл.", "Off", ja: "オフ", pt: "Desligado", zh: "关").into(),
        k => format!("{k} K"),
    }
}

/// The strength the screens really took, when Windows refused the one asked for: `shown_for` and `shown` are what the filter's
/// helper wrote last. None: the asked one is on (or nothing is known yet).
#[must_use]
pub fn limited(asked: u32, shown_for: u32, shown: u32) -> Option<u32> {
    (asked > 0 && shown_for == asked && shown >= asked + 200).then_some(shown)
}

pub fn night_limit() -> Option<u32> {
    let get = |name| sys::dword(HKEY_CURRENT_USER, NIGHT, name).unwrap_or(0);
    limited(night_kelvin(), get("ShownFor"), get("Shown"))
}

/// The temperature, to 100 K, of a ramp the display took instead of its own (`base`): read off the blue channel, the one the
/// filter cuts most.
#[must_use]
fn shown_kelvin(base: &Ramp, taken: &Ramp) -> u32 {
    let blue = f32::from(taken[2][255]) / f32::from(base[2][255].max(1));
    (19..=65u32).map(|h| h * 100).min_by_key(|&k| ((gains(k)[2] - blue).abs() * 1e5) as u32).unwrap_or(6500)
}

/// The strength last switched on (kept while the filter is off, so the bar's tile can switch it back on as it was), else the
/// middle step.
pub fn night_strength() -> u32 {
    sys::dword(HKEY_CURRENT_USER, NIGHT, "Strength").map(night_step).filter(|&k| k > 0).unwrap_or(NIGHT_STEPS[2])
}

/// `k` as one of the strengths on offer: 0 stays off, anything else is the nearest step.
pub fn night_step(k: u32) -> u32 {
    if k == 0 {
        return 0;
    }
    NIGHT_STEPS[1..].iter().copied().min_by_key(|&s| s.abs_diff(k)).unwrap_or(NIGHT_STEPS[2])
}

/// `rust-settings --nightset <k|on>`: the bar's night light tile switches this filter while Explorer (and with it Windows' own
/// night light) is not running (#225). `on` is the saved strength; a number goes to the nearest step, 0 (or nonsense) is off.
pub fn night_arg(arg: &str) -> u32 {
    if arg.eq_ignore_ascii_case("on") { night_strength() } else { night_step(arg.trim().parse().unwrap_or(0)) }
}

/// The process started as `rust-settings --nightset <arg>`: switches the filter and leaves (like `night_helper`, an entry of its own).
pub fn night_cli(arg: &str) {
    set_night(night_arg(arg));
}

/// Switches the filter: the helper starts (and starts with Windows) while it is on, and puts the colours back when it is off.
pub fn set_night(k: u32) {
    let was = night_kelvin();
    if k == 0 && was > 0 {
        sys::set_hkcu_dword(NIGHT, "Strength", was); // also when it was switched on before Strength was kept
    }
    sys::set_hkcu_dword(NIGHT, "Kelvin", k);
    if k > 0 {
        sys::set_hkcu_dword(NIGHT, "Strength", k);
        if let Ok(exe) = std::env::current_exe() {
            sys::set_hkcu_string(RUN, "WinRustNightLight", &format!("\"{}\" --nightlight", exe.display()));
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new(exe).arg("--nightlight").creation_flags(0x0800_0000).spawn();
        }
    } else {
        sys::set_hkcu_string(RUN, "WinRustNightLight", "");
    }
}

/// Red, green and blue gains (0..=1) of a colour temperature (Tanner Helland's approximation, relative to a 6500 K screen).
pub fn gains(kelvin: u32) -> [f32; 3] {
    let t = kelvin.clamp(1000, 6500) as f32 / 100.0;
    let r = if t <= 66.0 { 255.0 } else { 329.698_73 * (t - 60.0).powf(-0.133_204_76) };
    let g = if t <= 66.0 { 99.470_8 * t.ln() - 161.119_57 } else { 288.122_17 * (t - 60.0).powf(-0.075_514_85) };
    let b = if t >= 66.0 { 255.0 } else if t <= 19.0 { 0.0 } else { 138.517_73 * (t - 10.0).ln() - 305.044_8 };
    [r, g, b].map(|c| (c / 255.0).clamp(0.0, 1.0))
}

type Ramp = [[u16; 256]; 3];
/// A display's GDI name.
type ScreenName = [u16; 32];

fn neutral() -> Ramp {
    std::array::from_fn(|_| std::array::from_fn(|i| i as u16 * 257))
}

/// The display's own ramp `base` (its calibration) with `k`'s colour gains, taken `share` (0..=1) of the way from none.
fn ramp_toward(base: &Ramp, k: u32, share: f32) -> Ramp {
    let g = if k == 0 { [1.0; 3] } else { gains(k).map(|c| 1.0 - share * (1.0 - c)) };
    std::array::from_fn(|c| std::array::from_fn(|i| (f32::from(base[c][i]) * g[c]).round() as u16))
}

/// What this filter writes over an uncalibrated display (a driver may round it): a helper that was killed leaves that on
/// the screen, and it is not to be taken for the display's own.
fn left_by_the_filter(r: &Ramp) -> bool {
    NIGHT_STEPS[1..].iter().any(|&k| {
        let ours = ramp_toward(&neutral(), k, 1.0);
        r.iter().flatten().zip(ours.iter().flatten()).all(|(a, b)| a.abs_diff(*b) <= 512)
    })
}

/// The ramps the displays had before the filter, by device name. Kept in a file while the filter is on: a helper that was
/// killed (or a shutdown) leaves it, and the next one must not take a filtered ramp for the calibration.
#[derive(Default)]
struct Calibrations(Vec<(ScreenName, Ramp)>);

/// u16s of one display in the file: the name, then the three channels.
const CALIBRATION: usize = 32 + 3 * 256;

impl Calibrations {
    fn file() -> Option<std::path::PathBuf> {
        Some(crate::folders::local_app_data()?.join(r"WinRust\gamma-base.bin"))
    }

    fn parse(bytes: &[u8]) -> Calibrations {
        let words: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        Calibrations(words.as_chunks::<CALIBRATION>().0.iter().map(|e| (std::array::from_fn(|i| e[i]), std::array::from_fn(|c| std::array::from_fn(|i| e[32 + c * 256 + i])))).collect())
    }

    fn bytes(&self) -> Vec<u8> {
        self.0.iter().flat_map(|(name, r)| name.iter().chain(r.iter().flatten())).flat_map(|w| w.to_le_bytes()).collect()
    }

    /// The calibration of a display, and whether it was just read off the screen (before the filter touches it) and so is
    /// new to the list. A display that cannot be read is taken as uncalibrated.
    fn of(&mut self, name: &ScreenName, read: impl FnOnce() -> Option<Ramp>) -> (Ramp, bool) {
        if let Some(e) = self.0.iter().find(|e| e.0 == *name) {
            return (e.1, false);
        }
        let r = read().filter(|r| r[0][255] != 0 && !left_by_the_filter(r)).unwrap_or_else(neutral);
        self.0.push((*name, r));
        (r, true)
    }
}

/// What the helper did to one display, so that it writes again only when something changed.
#[derive(Default)]
struct Screen {
    k: Option<u32>,
    /// The strongest ramp the display took for `k`: found once, not probed for again.
    written: Option<Ramp>,
    /// What it showed after that (a driver may round it).
    shown: Option<Ramp>,
    at: Duration,
}

impl Screen {
    fn update(&mut self, k: u32, now: Duration, base: &Ramp, mut read: impl FnMut() -> Option<Ramp>, mut write: impl FnMut(&Ramp) -> bool) {
        let late = now.saturating_sub(self.at) >= NIGHT_FORCE;
        if self.k == Some(k) {
            match &self.written {
                Some(r) => {
                    if !late && read() == self.shown {
                        return;
                    }
                    if write(r) {
                        (self.shown, self.at) = (read(), now);
                        return;
                    }
                }
                None if !late => return,
                None => {}
            }
        }
        self.written = strongest(base, k, &mut write);
        (self.k, self.shown, self.at) = (Some(k), read(), now);
    }
}

/// Writes `k`'s filter. Windows refuses a ramp far from neutral (warmer than about 3600 K) unless
/// `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM` `GdiIcmGammaRange` is 256: the warmest ramp it does take is then
/// found in 7 halvings, rather than none at all. Gives the ramp that was taken.
fn strongest(base: &Ramp, k: u32, write: &mut impl FnMut(&Ramp) -> bool) -> Option<Ramp> {
    let full = ramp_toward(base, k, 1.0);
    if write(&full) {
        return Some(full);
    }
    if k == 0 {
        return None;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..7 {
        let mid = (lo + hi) / 2.0;
        if write(&ramp_toward(base, k, mid)) { lo = mid } else { hi = mid }
    }
    let taken = ramp_toward(base, k, lo);
    write(&taken).then_some(taken)
}

/// Calls `f` with the device name and a device context of each display on the desktop.
fn each_display(mut f: impl FnMut(&ScreenName, windows_sys::Win32::Graphics::Gdi::HDC)) {
    use windows_sys::Win32::Graphics::Gdi::*;
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        unsafe {
            let dc = CreateDCW(wide("DISPLAY").as_ptr(), dd.DeviceName.as_ptr(), null(), null());
            if !dc.is_null() {
                f(&dd.DeviceName, dc);
                DeleteDC(dc);
            }
        }
    }
}

/// How often the helper looks at the displays.
const NIGHT_LOOK: Duration = Duration::from_millis(250);
/// The filter is put back at least this often even when the ramps look right (a display whose ramp cannot be read).
const NIGHT_FORCE: Duration = Duration::from_secs(3);

/// The helper process: keeps the filter on over each display's own ramp and leaves, with that ramp back, once the setting is
/// off. A game going fullscreen or back (Alt+Tab), a mode change or sleep resets the ramps, so they are looked at 4 times a
/// second and put back at once when they changed (#793). A second copy exits at once.
pub fn night_helper() {
    use windows_sys::Win32::{System::Threading::CreateMutexW, UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp}};
    unsafe {
        let m = CreateMutexW(null(), 0, wide("WinRustNightLight").as_ptr());
        if m.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    let file = Calibrations::file();
    let mut calibrations = Calibrations::parse(&file.as_ref().and_then(|f| std::fs::read(f).ok()).unwrap_or_default());
    let mut screens: Vec<(ScreenName, Screen)> = Vec::new();
    let start = std::time::Instant::now();
    let mut said = (0, 0);
    loop {
        let k = night_kelvin();
        let mut new = false;
        let mut shown = 0; // the weakest filter any display took
        each_display(|name, dc| {
            let read = || unsafe {
                let mut r = neutral();
                (GetDeviceGammaRamp(dc, r.as_mut_ptr().cast()) != 0).then_some(r)
            };
            let (base, first) = calibrations.of(name, read);
            new |= first;
            let i = screens.iter().position(|s| s.0 == *name).unwrap_or_else(|| {
                screens.push((*name, Screen::default()));
                screens.len() - 1
            });
            screens[i].1.update(k, start.elapsed(), &base, read, |r| unsafe { SetDeviceGammaRamp(dc, r.as_ptr().cast()) != 0 });
            shown = screens[i].1.written.as_ref().map_or(shown, |r| shown.max(shown_kelvin(&base, r)));
        });
        // for the window: what Windows really accepted
        if k > 0 && shown > 0 && said != (k, shown) {
            said = (k, shown);
            sys::set_hkcu_dword(NIGHT, "Shown", shown);
            sys::set_hkcu_dword(NIGHT, "ShownFor", k);
        }
        if k == 0 {
            // the calibration is on the screen again: the next start reads it from there
            let _ = file.as_ref().map(std::fs::remove_file);
            return;
        }
        if new && let Some(f) = &file {
            let _ = f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, calibrations.bytes());
        }
        std::thread::sleep(NIGHT_LOOK);
    }
}

// ---- installed programs (read and started by winrust_common::uninstall, which the bar's Start menu uses as well) ----

pub use winrust_common::uninstall::{Program as App, run as uninstall};

/// The programs, a name once (the machine-wide entry first).
pub fn programs() -> Vec<App> {
    winrust_common::uninstall::by_name(winrust_common::uninstall::programs())
}
#[cfg(test)]
pub use winrust_common::uninstall::install_date;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_and_pac_addresses_are_checked() {
        assert!(valid_proxy("") && valid_proxy("proxy.corp:8080") && valid_proxy("http=a:1;https=b:2"));
        assert!(!valid_proxy("a b") && !valid_proxy("a\"b"));
        assert!(valid_pac("") && valid_pac("http://x/proxy.pac") && valid_pac("FILE://C:/p.pac"));
        assert!(!valid_pac("ftp://x") && !valid_pac("proxy.pac"));
    }

    #[test]
    fn warmer_light_cuts_blue_first() {
        let ramp = |k| ramp_toward(&neutral(), k, 1.0);
        let (w, n) = (gains(6500), gains(3600));
        assert!(w.iter().all(|&g| g > 0.95));
        assert!(n[0] > 0.99 && n[2] < n[1] && n[1] < n[0] && n[2] > 0.4); // never so dark that Windows refuses the ramp
        let r = ramp(3600);
        assert_eq!(r[0][0], 0);
        assert_eq!(r[0][255], 65535);
        assert!(r[2][255] < r[0][255]);
        assert_eq!(ramp(0)[2][255], 65535);
        // part of the way: between neutral and the full filter
        let (full, half) = (ramp(2500)[2][255], ramp_toward(&neutral(), 2500, 0.5)[2][255]);
        assert!(full < half && half < 65535);
        assert_eq!(ramp_toward(&neutral(), 2500, 0.0)[2][255], 65535);
    }

    #[test]
    fn a_refused_strength_is_told_as_the_one_windows_took() {
        // the driver takes nothing warmer than about 3600 K
        let mut s = Screen::default();
        let floor = ramp_toward(&neutral(), 3600, 1.0)[2][255];
        s.update(2500, Duration::ZERO, &neutral(), || None, |r| r[2][255] >= floor);
        let k = shown_kelvin(&neutral(), &s.written.expect("the warmest one it takes"));
        assert!((3500..=3800).contains(&k), "{k}");
        // taken as asked: the same number (and on a calibrated display too)
        let mut own = neutral();
        own[2][255] = 60000;
        for step in &NIGHT_STEPS[1..] {
            assert_eq!(shown_kelvin(&neutral(), &ramp_toward(&neutral(), *step, 1.0)), *step);
            assert_eq!(shown_kelvin(&own, &ramp_toward(&own, *step, 1.0)), *step);
        }
        assert_eq!(limited(2500, 2500, k), Some(k));
        assert_eq!(limited(2500, 2500, 2500), None, "taken as asked");
        assert_eq!(limited(2500, 3600, 3600), None, "written for another strength");
        assert_eq!(limited(0, 0, 0), None);
    }

    #[test]
    fn the_filter_sits_on_the_displays_own_calibration_and_gives_it_back() {
        let mut own = neutral();
        own[2][255] = 60000;
        assert_eq!(ramp_toward(&own, 0, 1.0), own, "off: the calibration, not a straight line");
        assert!(ramp_toward(&own, 2500, 1.0)[2][255] < 60000);
        // kept over a restart of the helper, per display
        let mut list = Calibrations::default();
        assert_eq!(list.of(&[7; 32], || Some(own)), (own, true));
        assert_eq!(list.of(&[7; 32], || Some(neutral())), (own, false), "read once, before the filter");
        assert_eq!(Calibrations::parse(&list.bytes()).of(&[7; 32], || None), (own, false));
        // what a killed helper left on the screen is not a calibration, nor is a display that cannot be read
        let mut filtered = ramp_toward(&neutral(), 4800, 1.0);
        filtered[2][200] += 1; // a driver rounds
        assert_eq!(Calibrations::default().of(&[1; 32], || Some(filtered)).0, neutral());
        assert_eq!(Calibrations::default().of(&[1; 32], || None).0, neutral());
    }

    /// A driver that refuses ramps with less blue than `floor`; what was written and what it shows.
    struct Driver {
        shown: std::cell::Cell<Ramp>,
        floor: u16,
        writes: std::cell::Cell<usize>,
    }

    impl Driver {
        fn tick(&self, s: &mut Screen, k: u32, ms: u64) {
            s.update(k, Duration::from_millis(ms), &neutral(), || Some(self.shown.get()), |r| {
                self.writes.set(self.writes.get() + 1);
                let takes = r[2][255] >= self.floor;
                if takes {
                    self.shown.set(*r);
                }
                takes
            });
        }
    }

    #[test]
    fn a_refused_strength_is_probed_once_and_a_reset_is_put_back_with_one_write() {
        let d = Driver { shown: neutral().into(), floor: 32859, writes: 0.into() };
        let mut s = Screen::default();
        d.tick(&mut s, 2500, 0);
        assert_eq!(d.writes.get(), 9, "the full one, seven halvings, the one that was taken");
        d.writes.set(0);
        for ms in (250..3000).step_by(250) {
            d.tick(&mut s, 2500, ms);
        }
        assert_eq!(d.writes.get(), 0, "nothing moved: nothing is written");
        d.shown.set(neutral()); // a game reset the ramps
        d.tick(&mut s, 2500, 3000);
        assert_eq!(d.writes.get(), 1, "the ramp found before, no probing");
        for ms in (3250..=30_000).step_by(250) {
            d.tick(&mut s, 2500, ms);
        }
        assert_eq!(d.writes.get(), 1 + 9, "and one write every few seconds anyway");
        d.writes.set(0);
        d.tick(&mut s, 0, 30_250);
        assert_eq!((d.writes.get(), d.shown.get()), (1, neutral()), "off: the calibration goes back");
        assert!(NIGHT_LOOK <= Duration::from_millis(250), "4 looks a second");
    }
    #[test]
    fn the_bin_is_measured_one_query_at_a_time_and_a_stale_answer_does_not_beat_an_emptied_bin() {
        let slot = AtomicU64::new(BIN_UNSET);
        assert!(begin_bin(&slot));
        assert!(!begin_bin(&slot), "a query is running");
        assert!(finish_bin(&slot, 4096));
        assert_eq!(slot.load(Relaxed), 4096);
        assert!(begin_bin(&slot), "measured again when the page is opened again");
        // emptied while the slow query is out: the old size is dropped
        slot.store(0, Relaxed);
        assert!(!finish_bin(&slot, 999_999));
        assert_eq!(slot.load(Relaxed), 0);
    }

    #[test]
    fn cleaning_removes_old_files_and_empty_folders_and_counts_them() {
        let d = std::env::temp_dir().join(format!("rs-clean-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub/deeper")).unwrap();
        std::fs::write(d.join("a.tmp"), [0u8; 10]).unwrap();
        std::fs::write(d.join("sub/deeper/b.tmp"), [0u8; 5]).unwrap();
        assert_eq!(dir_bytes(&d, Duration::from_secs(3600)), 0); // too new for a real clean
        assert_eq!(dir_bytes(&d, Duration::ZERO), 15);
        assert_eq!(clean_dir(&d, Duration::ZERO), (15, 2));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir(&d).unwrap();
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[test]
    fn the_bars_night_light_strength_is_one_of_the_steps() {
        assert_eq!(night_step(0), 0);
        assert_eq!(night_step(4800), 4800);
        assert_eq!(night_step(4700), 4800);
        assert_eq!(night_step(1), 2500, "too strong: the strongest step");
        assert_eq!(night_step(3000), 2500);
        assert_eq!(night_arg("2500"), 2500);
        assert_eq!(night_step(99_999), 5500, "too weak: the weakest step");
        assert_eq!(night_arg("4200"), 4200);
        assert_eq!(night_arg("0"), 0);
        assert_eq!(night_arg("warm"), 0, "nonsense switches it off rather than on");
        assert!(NIGHT_STEPS[1..].contains(&night_arg("on")));
    }
}
