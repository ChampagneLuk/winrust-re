//! The quick-settings tiles that have a state of their own: Bluetooth and airplane mode (Windows.Devices.Radios), energy saver
//! (the "best power efficiency" power mode), accessibility (sticky keys, filter keys, and whether Narrator / Magnifier run).
//! Radio calls wait, so they run in a thread; the flyout reads the cached answer when it repaints.
use std::sync::atomic::{AtomicBool, AtomicI8, Ordering::Relaxed};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows_sys::{
    Win32::{
        System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::GUID,
};

// -1: no such radio, 0 off, 1 on, -2 not read yet
static BT: AtomicI8 = AtomicI8::new(-2);
static AIR: AtomicI8 = AtomicI8::new(-2);
static WIFI_RADIO: AtomicI8 = AtomicI8::new(-2);
/// Radio work goes one job at a time (a click's change and a refresh would otherwise read and write the radios over each
/// other), and a switch applies what was asked last by the time its turn comes: clicks in a row end where the last one did.
static RADIO: std::sync::Mutex<()> = std::sync::Mutex::new(());
static PENDING: AtomicBool = AtomicBool::new(false); // a refresh is queued for its turn
static WANT_BT: AtomicI8 = AtomicI8::new(-1); // what the last click asked for (-1: nothing yet)
static WANT_AIR: AtomicI8 = AtomicI8::new(-1);

fn radios() -> Vec<Radio> {
    // the worker threads run WinRT calls: without COM on the thread they fail at once and no radio is ever found
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    Radio::GetRadiosAsync().and_then(|a| a.join()).map(|v| v.into_iter().collect()).unwrap_or_default()
}

/// Reads the radios again (one thread at a time).
pub fn refresh() {
    if PENDING.swap(true, Relaxed) {
        return; // one is queued and has not started: it will read what this one would
    }
    std::thread::spawn(|| {
        let _turn = RADIO.lock().unwrap_or_else(|e| e.into_inner());
        PENDING.store(false, Relaxed); // from here a new request must read again
        let rs = radios();
        let on = |r: &Radio| r.State().is_ok_and(|s| s == RadioState::On);
        let bt: Vec<_> = rs.iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth)).collect();
        BT.store(if bt.is_empty() { -1 } else { bt.iter().any(|r| on(r)) as i8 }, Relaxed);
        AIR.store(if rs.is_empty() { -1 } else { rs.iter().all(|r| !on(r)) as i8 }, Relaxed);
        let wifi: Vec<_> = rs.iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::WiFi)).collect();
        WIFI_RADIO.store(if wifi.is_empty() { -1 } else { wifi.iter().any(|r| on(r)) as i8 }, Relaxed);
        read_hotspot();
        read_media();
        if !VPN_BUSY.load(Relaxed) {
            read_vpn();
        }
    });
}

pub fn bluetooth() -> Option<bool> {
    match BT.load(Relaxed) {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// The Wi-Fi radio itself, on or off, whatever it is connected to; `None`: there is none, or it has not been read yet.
pub fn wifi_radio_on() -> Option<bool> {
    match WIFI_RADIO.load(Relaxed) {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

pub fn airplane() -> Option<bool> {
    match AIR.load(Relaxed) {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Switches Bluetooth, or airplane mode (everything off; back from it Wi-Fi and Bluetooth come on).
pub fn set(air: bool, on: bool) {
    if air {
        AIR.store(on as i8, Relaxed); // the tile follows the click at once; refresh() corrects it
        WANT_AIR.store(on as i8, Relaxed);
    } else {
        BT.store(on as i8, Relaxed);
        WANT_BT.store(on as i8, Relaxed);
    }
    std::thread::spawn(move || {
        let _turn = RADIO.lock().unwrap_or_else(|e| e.into_inner());
        let on = (if air { &WANT_AIR } else { &WANT_BT }).load(Relaxed) == 1; // the latest click, not this one's
        for r in radios() {
            let kind = r.Kind().ok();
            let (hit, state) = if air { (on || matches!(kind, Some(RadioKind::WiFi | RadioKind::Bluetooth)), if on { RadioState::Off } else { RadioState::On }) } else { (kind == Some(RadioKind::Bluetooth), if on { RadioState::On } else { RadioState::Off }) };
            if hit {
                let _ = r.SetStateAsync(state).and_then(|a| a.join());
            }
        }
        drop(_turn);
        refresh();
    });
}

/// Switches Wi-Fi through Windows' radio manager, like Settings does: the WLAN API alone cannot turn on a radio that airplane
/// mode or Settings switched off ("Wi-Fi is locked"). `fallback` runs when there is no Wi-Fi radio to ask or it refuses.
pub fn set_wifi(on: bool, fallback: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let _turn = RADIO.lock().unwrap_or_else(|e| e.into_inner());
        let state = if on { RadioState::On } else { RadioState::Off };
        let done = radios().iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::WiFi)).fold(None, |acc: Option<bool>, r| {
            let ok = r.SetStateAsync(state).and_then(|a| a.join()).is_ok_and(|s| s == windows::Devices::Radios::RadioAccessStatus::Allowed);
            Some(acc.unwrap_or(true) && ok)
        });
        if done != Some(true) {
            fallback();
        }
        drop(_turn);
        refresh();
    });
}
// ---- energy saver ----

const EFFICIENCY: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const BALANCED: GUID = GUID::from_u128(0);

/// An export of powrprof.dll that its import library does not list, so it is looked up at run time.
fn powrprof(name: &[u8]) -> Option<usize> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    // loaded once: every LoadLibraryW counts a reference, and this is asked for on each frame of the quick settings
    static DLL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let dll = *DLL.get_or_init(|| {
        let w: Vec<u16> = "powrprof.dll".encode_utf16().chain([0]).collect();
        unsafe { LoadLibraryW(w.as_ptr()) as usize }
    });
    if dll == 0 {
        return None;
    }
    unsafe { GetProcAddress(dll as _, name.as_ptr()).map(|f| f as usize) }
}

/// The power mode in force (None where Windows has no such setting).
fn overlay() -> Option<GUID> {
    let f = powrprof(b"PowerGetActualOverlayScheme\0")?;
    let mut g = BALANCED;
    (unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut GUID) -> u32>(f)(&mut g) } == 0).then_some(g)
}

/// On while the power mode is "best power efficiency" or Windows' battery saver is on.
pub fn energy_saver() -> bool {
    let eco = overlay().is_some_and(|g| (g.data1, g.data2, g.data3, g.data4) == (EFFICIENCY.data1, EFFICIENCY.data2, EFFICIENCY.data3, EFFICIENCY.data4));
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    eco || (unsafe { GetSystemPowerStatus(&mut s) } != 0 && s.SystemStatusFlag == 1)
}

pub fn set_energy_saver(on: bool) {
    if let Some(f) = powrprof(b"PowerSetActiveOverlayScheme\0") {
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(GUID) -> u32>(f)(if on { EFFICIENCY } else { BALANCED }) };
    }
}

// ---- accessibility ----

const SKF_ON: u32 = 1; // STICKYKEYS / FILTERKEYS: the feature is on

pub fn sticky_keys() -> bool {
    let mut k = STICKYKEYS { cbSize: size_of::<STICKYKEYS>() as u32, dwFlags: 0 };
    unsafe { SystemParametersInfoW(SPI_GETSTICKYKEYS, k.cbSize, &mut k as *mut _ as _, 0) != 0 && k.dwFlags & SKF_ON != 0 }
}

pub fn filter_keys() -> bool {
    let mut k = FILTERKEYS { cbSize: size_of::<FILTERKEYS>() as u32, dwFlags: 0, iWaitMSec: 0, iDelayMSec: 0, iRepeatMSec: 0, iBounceMSec: 0 };
    unsafe { SystemParametersInfoW(SPI_GETFILTERKEYS, k.cbSize, &mut k as *mut _ as _, 0) != 0 && k.dwFlags & SKF_ON != 0 }
}

/// Switches sticky keys (`filter` false) or filter keys; the setting is kept for the user.
pub fn set_keys(filter: bool, on: bool) {
    unsafe {
        if filter {
            let mut k = FILTERKEYS { cbSize: size_of::<FILTERKEYS>() as u32, dwFlags: 0, iWaitMSec: 0, iDelayMSec: 0, iRepeatMSec: 0, iBounceMSec: 0 };
            SystemParametersInfoW(SPI_GETFILTERKEYS, k.cbSize, &mut k as *mut _ as _, 0);
            k.dwFlags = if on { k.dwFlags | SKF_ON } else { k.dwFlags & !SKF_ON };
            SystemParametersInfoW(SPI_SETFILTERKEYS, k.cbSize, &mut k as *mut _ as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        } else {
            let mut k = STICKYKEYS { cbSize: size_of::<STICKYKEYS>() as u32, dwFlags: 0 };
            SystemParametersInfoW(SPI_GETSTICKYKEYS, k.cbSize, &mut k as *mut _ as _, 0);
            k.dwFlags = if on { k.dwFlags | SKF_ON } else { k.dwFlags & !SKF_ON };
            SystemParametersInfoW(SPI_SETSTICKYKEYS, k.cbSize, &mut k as *mut _ as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    }
}

/// Whether a program of that exe name is running (Narrator.exe, Magnify.exe).
pub fn running(exe: &str) -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok && !found {
            let n = &e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len())];
            found = String::from_utf16_lossy(n).eq_ignore_ascii_case(exe);
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        found
    }
}

/// Anything of the accessibility group is on (lights the tile).
pub fn accessibility_on() -> bool {
    sticky_keys() || filter_keys() || running("Narrator.exe") || running("Magnify.exe")
}

// ---- mobile hotspot (#176) ----

// -1: no internet connection to share (or no hotspot), 0 off, 1 on, -2 not read yet
static HOT: AtomicI8 = AtomicI8::new(-2);

fn tethering() -> Option<windows::Networking::NetworkOperators::NetworkOperatorTetheringManager> {
    use windows::Networking::{Connectivity::NetworkInformation, NetworkOperators::NetworkOperatorTetheringManager};
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let p = NetworkInformation::GetInternetConnectionProfile().ok()?;
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&p).ok()
}

fn read_hotspot() {
    use windows::Networking::NetworkOperators::TetheringOperationalState;
    let s = tethering().and_then(|m| m.TetheringOperationalState().ok());
    HOT.store(match s { Some(TetheringOperationalState::On | TetheringOperationalState::InTransition) => 1, Some(TetheringOperationalState::Off) => 0, _ => -1 }, Relaxed);
}

pub fn hotspot() -> Option<bool> {
    match HOT.load(Relaxed) {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Starts or stops sharing the internet connection over Wi-Fi (the network name and password are the ones set in Windows).
pub fn set_hotspot(on: bool) {
    HOT.store(on as i8, Relaxed);
    std::thread::spawn(move || {
        if let Some(m) = tethering() {
            let _ = if on { m.StartTetheringAsync().and_then(|a| a.join()).map(|_| ()) } else { m.StopTetheringAsync().and_then(|a| a.join()).map(|_| ()) };
        }
        read_hotspot();
    });
}

// ---- night light (#166) ----
// Windows keeps it in a CloudStore blob; byte 18 is 0x15 when on, 0x13 when off, and "on" carries two more bytes (10 00) at 23.
// shortcut: the blob layout is undocumented (the same as the community toggles use); if Windows changes it the tile shows None.

const NL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

fn nl_read() -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Registry::*;
    let (key, val): (Vec<u16>, Vec<u16>) = (NL_KEY.encode_utf16().chain([0]).collect(), "Data".encode_utf16().chain([0]).collect());
    let mut buf = vec![0u8; 256];
    let mut len = buf.len() as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut len) };
    (r == 0).then(|| {
        buf.truncate(len as usize);
        buf
    })
}

/// The night-light state the blob says (None: no blob or a layout we do not know).
pub fn night_light_of(d: &[u8]) -> Option<bool> {
    match d.get(18)? {
        0x15 => Some(true),
        0x13 => Some(false),
        _ => None,
    }
}

/// The blob switched to `on`, with its change counter bumped so Windows applies it; None when it is already so or unknown.
pub fn night_light_blob(d: &[u8], on: bool) -> Option<Vec<u8>> {
    if night_light_of(d)? == on || d.len() < 25 {
        return None;
    }
    let mut v = d.to_vec();
    v[18] = if on { 0x15 } else { 0x13 };
    if on {
        v.splice(23..23, [0x10, 0x00]);
    } else {
        v.drain(23..25);
    }
    if let Some(b) = v[10..15].iter_mut().find(|b| **b != 0xff) {
        *b += 1;
    }
    Some(v)
}

/// WinRust Settings' own colour filter (its Display page), the same registry key it keeps it in.
const OWN_NIGHT: &str = r"HKCU\Software\WinRust\NightLight";

/// What the tile was last switched to while `rust-settings --nightset` still runs: -1 none, else 0 / 1.
static NIGHT_PENDING: AtomicI8 = AtomicI8::new(-1);

/// Without Explorer Windows' own night light stops working (after sleep it does not come back, #225): then the tile switches WinRust
/// Settings' filter instead, when it is installed.
fn own_filter() -> Option<std::path::PathBuf> {
    if super::EXPLORER_UP.load(Relaxed) {
        return None;
    }
    winrust_common::installed(r"rust-settings\rust-settings.exe")
}

pub fn night_light() -> Option<bool> {
    let windows = nl_read().as_deref().and_then(night_light_of);
    if own_filter().is_none() {
        return windows;
    }
    match NIGHT_PENDING.load(Relaxed) {
        -1 => Some(winrust_common::reg::get_dword(OWN_NIGHT, "Kelvin").unwrap_or(0) > 0 || windows == Some(true)),
        p => Some(p == 1),
    }
}

/// The `--nightset` argument that switches WinRust Settings' filter: the strength the user last chose there (`Strength`, kept while
/// it is off) or, never chosen, `on` (WinRust Settings' own default); 0 = off.
pub fn night_arg(on: bool, saved: Option<u32>) -> String {
    match (on, saved.filter(|&k| k > 0)) {
        (false, _) => "0".into(),
        (true, Some(k)) => k.to_string(),
        (true, None) => "on".into(),
    }
}

pub fn set_night_light(on: bool) -> bool {
    let Some(exe) = own_filter() else { return set_windows_night_light(on) };
    if !on {
        set_windows_night_light(false); // whichever of the two was on
    }
    let saved = winrust_common::reg::get_dword(OWN_NIGHT, "Strength");
    NIGHT_PENDING.store(on as i8, Relaxed);
    // off the UI thread: the tile shows the new state at once (NIGHT_PENDING) and the filter follows when the process is done
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(exe).args(["--nightset", &night_arg(on, saved)]).creation_flags(0x0800_0000).status();
        NIGHT_PENDING.store(-1, Relaxed);
    });
    true
}

/// The filter's strengths, light to strong: the steps of WinRust Settings' Display page (its 2500 K one is the strongest).
pub const NIGHT_STEPS: [u32; crate::ui::quick_popup::NIGHT_N] = [5500, 4800, 4200, 3600, 2500];

/// Whether the tile can pick a strength: only WinRust Settings' own filter has them, Windows' night light has one.
pub fn night_strengths() -> bool {
    own_filter().is_some()
}

/// The own filter's strength in Kelvin, 0 when it is off.
pub fn night_kelvin() -> u32 {
    winrust_common::reg::get_dword(OWN_NIGHT, "Kelvin").unwrap_or(0)
}

/// The strength it has, or comes back to when it is off (0: never chosen).
pub fn night_strength() -> u32 {
    match night_kelvin() {
        0 => winrust_common::reg::get_dword(OWN_NIGHT, "Strength").unwrap_or(0),
        k => k,
    }
}

/// Turns the own filter on at `k` Kelvin, or off with 0 (WinRust Settings keeps the strength to come back to). The tile shows
/// the new state at once, and the filter follows when `rust-settings --nightset` is done: call it off the UI thread.
pub fn set_night_kelvin(k: u32) -> bool {
    if k == 0 {
        return set_night_light(false);
    }
    let Some(exe) = own_filter() else { return false };
    set_windows_night_light(false); // only one filter at a time
    NIGHT_PENDING.store(1, Relaxed);
    let ok = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new(exe).args(["--nightset", &k.to_string()]).creation_flags(0x0800_0000).status().is_ok()
    };
    NIGHT_PENDING.store(-1, Relaxed);
    ok
}

fn set_windows_night_light(on: bool) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let Some(v) = nl_read().and_then(|d| night_light_blob(&d, on)) else { return false };
    let (key, val): (Vec<u16>, Vec<u16>) = (NL_KEY.encode_utf16().chain([0]).collect(), "Data".encode_utf16().chain([0]).collect());
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), REG_BINARY, v.as_ptr() as _, v.len() as u32) == 0 }
}

// ---- media (#166): what plays now, through Windows' media sessions (the same source as the volume flyout's player) ----

#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// The player's app id (`Spotify.exe`, `MSEdge`): the previews show the track on its window.
    pub app: String,
}

pub static MEDIA: std::sync::Mutex<Option<Media>> = std::sync::Mutex::new(None);

fn session() -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    // one manager kept for the process: every new one leaves about 5 KB behind (#630); a dead one is replaced
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as M;
    static KEPT: std::sync::Mutex<Option<M>> = std::sync::Mutex::new(None);
    static MTA: std::sync::Once = std::sync::Once::new();
    // SAFETY: keeps the MTA alive for the process; the threads that use the manager come and go
    MTA.call_once(|| unsafe { let _ = windows::Win32::System::Com::CoIncrementMTAUsage(); });
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|m| m.GetSessions().is_err()) {
        *kept = M::RequestAsync().and_then(|a| a.join()).ok();
    }
    crate::now_playing::preferred(kept.as_ref()?, None) // the one that plays first (#532)
}

fn read_media() {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as S;
    let m = session().and_then(|s| {
        let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|st| st == S::Playing);
        let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        Some(Media { title: p.Title().map(|t| t.to_string()).unwrap_or_default(), artist: p.Artist().map(|t| t.to_string()).unwrap_or_default(), playing, app })
    });
    *MEDIA.lock().unwrap() = m;
}

/// 0 previous, 1 play / pause, 2 next, 3 stop, 4 play, 5 pause.
pub fn media(cmd: u8) {
    if let Some(m) = MEDIA.lock().unwrap().as_mut().filter(|_| cmd == 1) {
        m.playing = !m.playing; // the button follows the click at once
    }
    std::thread::spawn(move || {
        if let Some(s) = session() {
            let _ = match cmd {
                0 => s.TrySkipPreviousAsync().and_then(|a| a.join()),
                2 => s.TrySkipNextAsync().and_then(|a| a.join()),
                3 => s.TryStopAsync().and_then(|a| a.join()),
                4 => s.TryPlayAsync().and_then(|a| a.join()),
                5 => s.TryPauseAsync().and_then(|a| a.join()),
                _ => s.TryTogglePlayPauseAsync().and_then(|a| a.join()),
            };
            std::thread::sleep(std::time::Duration::from_millis(300)); // the player needs a moment to report the new track
        }
        read_media();
        crate::now_playing::refresh(); // the island's button has followed the click already: this is what the player made of it
    });
}

// ---- VPN (#848, after upstream) ----
// The tile is shown only where there is a VPN to switch: Mullvad installed (its own command line client), else the VPN
// connections set up in Windows (rasdial). Mullvad's window and service are left as they are: only the tunnel is switched.
// -2 not read yet, -1 no VPN to switch, 0 off, 1 on, 2 connecting
static VPN: AtomicI8 = AtomicI8::new(-2);
static VPN_BUSY: AtomicBool = AtomicBool::new(false);
/// The last attempt did not connect.
static VPN_FAILED: AtomicBool = AtomicBool::new(false);
/// What the row calls it: the client, or the connection as Windows names it.
static VPN_NAME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// When it was seen to come up; `None`: it was up before the bar looked, and since when is not known.
static VPN_SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn program_files(rel: &str) -> Option<std::path::PathBuf> {
    let p = winrust_common::system::program_files().join(rel);
    p.is_file().then_some(p)
}

/// Mullvad's command line client, there whenever the app is installed.
fn mullvad() -> Option<std::path::PathBuf> {
    program_files(r"Mullvad VPN\resources\mullvad.exe")
}

const MULLVAD_SERVICE: &str = "MullvadVPN";
const MULLVAD_DAEMON: &str = "mullvad-daemon.exe";

fn system32(exe: &str) -> std::path::PathBuf {
    winrust_common::system::system32().join(exe)
}

/// Mullvad's window, for the tile's corner button (its service is started first when it is not up: the window waits for it).
/// None without Mullvad: the corner button opens Windows' VPN page instead.
pub fn vpn_app() -> Option<std::path::PathBuf> {
    let p = program_files(r"Mullvad VPN\Mullvad VPN.exe")?;
    if !running(MULLVAD_DAEMON) {
        std::thread::spawn(|| quiet(&system32("net.exe"), &["start", MULLVAD_SERVICE]));
    }
    Some(p)
}

/// Runs a console program without a window and returns what it printed.
fn quiet(exe: &std::path::Path, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let o = std::process::Command::new(exe).args(args).creation_flags(0x0800_0000).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Windows' own dialer, without a window; whether it says it did it.
fn rasdial(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(system32("rasdial.exe")).args(args).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success())
}

/// `mullvad status`: "Connected to se-got-wg-001…", "Connecting…", "Disconnected", "Blocked…".
pub fn mullvad_state(out: &str) -> i8 {
    let s = out.trim_start().to_lowercase();
    if s.starts_with("connected") {
        1
    } else if s.starts_with("connecting") || s.starts_with("reconnecting") {
        2
    } else {
        0
    }
}

/// The names of the connections a phone book (`rasphone.pbk`) holds: its [sections].
fn ras_sections(book: &str) -> Vec<String> {
    book.lines().filter_map(|l| l.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')).filter(|n| !n.is_empty())).map(str::to_string).collect()
}

/// The VPN connections set up in Windows: the user's and the machine's phone books.
fn ras_entries() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for b in [std::env::var_os("APPDATA"), std::env::var_os("ProgramData")].into_iter().flatten() {
        let p = std::path::PathBuf::from(b).join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk");
        for n in ras_sections(&std::fs::read_to_string(p).unwrap_or_default()) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// The names of Windows' VPN connections that are up. Asked of rasapi32, not read from `rasdial`'s text (that comes in the
/// console's code page, so a name with an accent never matched the phone book's). The DLL is loaded on first use only: a PC
/// with Mullvad or no VPN set up never loads it.
fn ras_up() -> Vec<String> {
    use windows_sys::Win32::NetworkManagement::Rras::RASCONNW;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    type EnumConnections = unsafe extern "system" fn(*mut RASCONNW, *mut u32, *mut u32) -> u32;
    static ENUM: std::sync::OnceLock<Option<EnumConnections>> = std::sync::OnceLock::new();
    let found = ENUM.get_or_init(|| {
        let dll: Vec<u16> = "rasapi32.dll".encode_utf16().chain([0]).collect();
        // SAFETY: a system DLL by name, from System32 only; the pointer is RasEnumConnectionsW's, whose signature this is.
        unsafe {
            let m = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if m.is_null() {
                return None;
            }
            GetProcAddress(m, c"RasEnumConnectionsW".as_ptr().cast()).map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, EnumConnections>(p))
        }
    });
    let Some(enum_connections) = *found else { return vec![] };
    let size = std::mem::size_of::<RASCONNW>() as u32;
    let mut v = vec![RASCONNW::default(); 2];
    loop {
        v[0].dwSize = size; // the API reads the size from the first entry only
        let (mut bytes, mut n) = (size * v.len() as u32, 0u32);
        // SAFETY: `bytes` is the size of `v` in bytes; the call writes at most that many and `n` entries.
        let r = unsafe { enum_connections(v.as_mut_ptr(), &mut bytes, &mut n) };
        const ERROR_BUFFER_TOO_SMALL: u32 = 603;
        if r == ERROR_BUFFER_TOO_SMALL && (bytes / size) as usize > v.len() {
            v.resize((bytes / size) as usize, RASCONNW::default());
            continue;
        }
        if r != 0 {
            return vec![];
        }
        return v[..(n as usize).min(v.len())].iter().map(|c| String::from_utf16_lossy(&c.szEntryName[..c.szEntryName.iter().position(|&ch| ch == 0).unwrap_or(c.szEntryName.len())])).collect();
    }
}

fn read_vpn() {
    let mut name = String::from("Mullvad VPN");
    let v = match mullvad() {
        // without its service the client has nothing to ask: off
        Some(m) => if running(MULLVAD_DAEMON) { quiet(&m, &["status"]).map_or(-1, |o| mullvad_state(&o)) } else { 0 },
        None => {
            let e = ras_entries();
            let up = ras_up().into_iter().find(|n| e.contains(n));
            let v = if e.is_empty() { -1 } else { up.is_some() as i8 };
            // (with several set up and none connected no one of them is meant)
            name = up.unwrap_or_else(|| if let [one] = &e[..] { one.clone() } else { "VPN".into() });
            v
        }
    };
    let was = VPN.swap(v, Relaxed);
    *VPN_NAME.lock().unwrap_or_else(|e| e.into_inner()) = name;
    let mut since = VPN_SINCE.lock().unwrap_or_else(|e| e.into_inner());
    match (v, was) {
        (1, 0 | 2) => *since = Some(std::time::Instant::now()),
        (1, _) => {}
        _ => *since = None,
    }
    if v == 1 {
        VPN_FAILED.store(false, Relaxed);
    }
}

/// The VPN is on (or connecting); None when there is none to switch.
pub fn vpn() -> Option<bool> {
    match VPN.load(Relaxed) {
        0 => Some(false),
        1 | 2 => Some(true),
        _ => None,
    }
}

/// A VPN the tile can switch is there (read by `refresh`; the tile is hidden until then).
pub fn has_vpn() -> bool {
    VPN.load(Relaxed) >= 0
}

pub fn vpn_connecting() -> bool {
    VPN.load(Relaxed) == 2
}

pub fn vpn_failed() -> bool {
    VPN_FAILED.load(Relaxed) && VPN.load(Relaxed) == 0
}

pub fn vpn_name() -> String {
    VPN_NAME.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// How long it has been up, "12:40" or "3:05:10"; `None` when that is not known.
pub fn vpn_time() -> Option<String> {
    let s = (*VPN_SINCE.lock().unwrap_or_else(|e| e.into_inner()))?.elapsed().as_secs();
    Some(duration(s))
}

fn duration(s: u64) -> String {
    if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

/// Several connections set up in Windows and none up: which one is meant, only the user knows.
fn which_unknown(mullvad: bool, on: bool, connections: usize) -> bool {
    !mullvad && !on && connections > 1
}

/// Connects or disconnects in a thread, then follows the state for a while. False: no VPN to switch, or several to choose from
/// (open Settings). One that could not be made is said on the row (`vpn_failed`).
pub fn toggle_vpn() -> bool {
    let on = VPN.load(Relaxed) > 0;
    let m = mullvad();
    let entries = ras_entries();
    if m.is_none() && entries.is_empty() || which_unknown(m.is_some(), on, entries.len()) {
        return false;
    }
    if VPN_BUSY.swap(true, Relaxed) {
        return true;
    }
    VPN.store(if on { 0 } else { 2 }, Relaxed); // the row answers at once
    VPN_FAILED.store(false, Relaxed);
    std::thread::spawn(move || {
        match &m {
            Some(m) if on => _ = quiet(m, &["disconnect"]),
            Some(m) => {
                if !running(MULLVAD_DAEMON) {
                    quiet(&system32("net.exe"), &["start", MULLVAD_SERVICE]);
                    // started is not ready yet: the client fails until the service answers
                    for _ in 0..40 {
                        if quiet(m, &["status"]).is_some_and(|o| !o.trim().is_empty()) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                }
                quiet(m, &["connect"]);
            }
            None => {
                match ras_up().iter().find(|n| entries.contains(n)) {
                    Some(name) => rasdial(&[name, "/disconnect"]),
                    None => rasdial(&[&entries[0]]), // with the credentials Windows saved for it
                };
            }
        }
        // Mullvad answers before the tunnel is up: watch it settle
        for _ in 0..15 {
            read_vpn();
            if VPN.load(Relaxed) != 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if !on && VPN.load(Relaxed) != 1 {
            VPN_FAILED.store(true, Relaxed);
        }
        VPN_BUSY.store(false, Relaxed);
    });
    true
}
#[cfg(test)]
mod tests {
    #[test]
    fn the_tile_switches_winrust_settings_filter_on_at_the_saved_strength() {
        assert_eq!(super::night_arg(true, Some(4200)), "4200");
        assert_eq!(super::night_arg(true, None), "on", "never chosen: WinRust Settings' own default, not a number of ours");
        assert_eq!(super::night_arg(true, Some(0)), "on");
        assert_eq!(super::night_arg(false, Some(4200)), "0");
    }

    #[test]
    fn vpn_states_are_read_from_the_clients() {
        use super::mullvad_state;
        assert_eq!(mullvad_state("Connected to se-got-wg-001 in Gothenburg, Sweden\n"), 1);
        assert_eq!(mullvad_state("Connecting to se-got-wg-001...\n"), 2);
        assert_eq!(mullvad_state("Reconnecting to se-got-wg-001...\n"), 2);
        assert_eq!(mullvad_state("Disconnected\n"), 0);
        assert_eq!(mullvad_state("Blocked: no relays\n"), 0);
    }

    #[test]
    fn the_time_a_vpn_is_up_reads_as_a_clock() {
        assert_eq!([0, 760, 3599, 11_110].map(super::duration), ["0:00", "12:40", "59:59", "3:05:10"]);
    }

    #[test]
    fn with_several_windows_connections_and_none_up_the_tile_asks_which() {
        use super::which_unknown;
        assert!(which_unknown(false, false, 2), "the page, not the first one");
        assert!(!which_unknown(false, false, 1), "one: it is connected");
        assert!(!which_unknown(false, true, 2), "one is up: it is disconnected");
        assert!(!which_unknown(true, false, 2), "Mullvad knows");
    }

    #[test]
    fn windows_vpn_connections_are_the_sections_of_the_phone_book() {
        let book = "[Work VPN]\r\nEncoding=1\r\nPhoneNumber=vpn.example.com\r\n\r\n  [Zürich]  \r\nType=2\r\n[]\r\nnot [a section]\r\n";
        assert_eq!(super::ras_sections(book), ["Work VPN", "Zürich"]);
        assert!(super::ras_sections("").is_empty());
    }

    #[test]
    fn the_night_strengths_go_from_light_to_strong() {
        use super::NIGHT_STEPS;
        assert!(NIGHT_STEPS.windows(2).all(|w| w[0] > w[1]), "warmer down the list");
        assert_eq!(NIGHT_STEPS[4], 2500);
    }

    #[test]
    fn night_light_blob_round_trip() {
        let mut off = vec![0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06, 0x10, 0x20, 0x30, 0x40, 0x50, 0x00, 0x2A, 0x2B, 0x0E, 0x10, 0x43, 0x42, 0x01, 0x00, 0xD0, 0x0A, 0x02, 0xC6, 0x14, 0x00, 0x00];
        off[18] = 0x13;
        assert_eq!(super::night_light_of(&off), Some(false));
        let on = super::night_light_blob(&off, true).unwrap();
        assert_eq!((super::night_light_of(&on), on.len(), &on[23..25], on[10]), (Some(true), off.len() + 2, &[0x10u8, 0x00][..], 0x11));
        assert!(super::night_light_blob(&on, true).is_none()); // already on
        let back = super::night_light_blob(&on, false).unwrap();
        assert_eq!((super::night_light_of(&back), back.len(), back[11]), (Some(false), off.len(), 0x20)); // the counter moved on: [10] is 0x12
        assert_eq!(back[10], 0x12);
        assert_eq!(super::night_light_of(&[0u8; 5]), None);
    }
}
