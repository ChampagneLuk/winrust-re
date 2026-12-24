//! The demo source: the mockup's data (two displays, a laptop battery, paired and nearby devices, six Wi-Fi networks, twelve programs,
//! the update states, twelve extensions of the right-click menu), changes kept in memory, every call that would change the machine written to a log. `--render`, `--bench`,
//! `--selftest` and the tests run on it: nothing here reads or writes anything of the system (the registry, the displays, the audio
//! devices, the radios, the network, the files), and no window is made.
//!
//! `cli` is the command line of those modes; `app(state)` is the window in a state of the design's "Preview states" list.
use std::{cell::RefCell, net::Ipv4Addr, rc::Rc};

use winrust_ui::core::App;

use crate::{
    Fill, Wall, audio, bt,
    display::{Mode, Mon, Topo},
    ext, menu,
    more::{Assoc, CApp, Cap, Consent, DATE_PATS, DefApp, DefKind, Flag, Gauge, Layout, NotifyApp, Opt, RawDesk, When, Who, fmt_date, group_desktop},
    net,
    os::{Battery, Note, Os, Ping, WuExtra, set_os},
    power, wifi, wu,
};
use crate::{
    bt::{PairKind, PairOutcome},
    pair::{Dialog, Fail, Left},
};
use windows_sys::core::GUID;
use winrust_common::{barmenu::{Item as BarItem, Menu as BarMenu, Row as BarRow}, keys::{self, Act}, live_wallpaper::Now};

mod answers; // impl Os for Demo

/// What `--render-all` goes through: the states of the design's "Preview states" list, the pages, and a few more.
pub const STATES: [&str; 163] = [
    "display", "sound", "power", "network", "bluetooth", "apps", "update", "personal", "about", "battery-charging", "battery-on-battery", "battery-low", "battery-none", "net-wifi", "net-ethernet", "net-no-wifi-adapter",
    "net-offline", "net-airplane", "identify", "bt-paired", "bt-searching", "bt-needs-pin", "bt-off", "wu-up-to-date", "wu-available", "wu-installing", "wu-restart", "dialog-none", "dialog-keep-display", "appearance-dark",
    "appearance-light", "appearance-night-light", "wifi-password", "wifi-connected-open", "adapter-open", "dropdown", "search", "search-page", "search-none", "display-single", "sound-muted", "power-plans-many", "update-checking",
    "bt-pairing", "network-hidden", "proxy-on", "personal-light", "apps-many", "apps-search", "apps-none", "notify", "notify-open", "notify-off", "keyboard", "time", "privacy", "privacy-camera-off",
    "privacy-location", "defaults", "defaults-lookup", "defaults-none", "wu-stale", "wu-available-optional", "wu-downloading", "wu-restart-schedule", "wu-scheduled", "wu-failed", "wu-history", "wu-restart-dialog",
    "bt-pair-compare", "bt-pair-compare-late", "bt-pair-display", "bt-pair-pin", "bt-pair-pin-wrong", "bt-pair-connecting", "bt-pair-connected",
    "bt-pair-failed", "bt-pair-timeout", "bt-pair-other", "bt-pair-long-name", "bt-pair-cancelled", "bt-pair-unsupported", "bt-pair-row-failed",
    "menu", "menu-saved", "menu-search", "menu-loading", "menu-empty", "about-update",
    "barmenu", "barmenu-drag", "barmenu-all", "barmenu-missing", "barmenu-only", "barmenu-nokeys", "barmenu-win10",
    "excl", "excl-dup", "excl-empty-name", "excl-old", "excl-none", "excl-many",
    "security", "security-attention", "security-off", "security-scanning", "security-restore-confirm", "security-restoring", "security-restored", "security-log-loading", "security-log-empty", "security-log-error",
    "keys", "keys-rows", "keys-rows-end", "keys-record", "keys-refused", "keys-taken", "keys-reset-all", "keys-reset-taken", "keys-win-i", "keys-search", "keys-none",
    "security-other-av", "security-no-defender", "security-found", "network-hidden-saved", "network-hidden-new", "wu-license", "bt-device-open", "time-manual", "time-wrong", "time-zone-auto", "display-night-limited",
    "live-none", "live-videos", "live-plays", "live-second", "live-paused", "live-saver", "live-failed", "live-adding", "live-volume-list",
    "live-we", "live-we-displays", "live-we-plays", "live-we-all", "live-we-starting", "live-we-silent", "live-we-reading", "live-we-empty", "live-we-long",
    "storage", "mouse", "region", "bt-none", "sound-none", "sound-many", "notify-quiet", "theme-mixed", "theme-undo", "changed", "undo",
];

/// The board's videos ("Your videos"), and what plays on its two displays.
const MINE: [&str; 3] = ["Northern lights over the bay", "Slow waves", "Bloom macro 4K"];

fn demo_live(names: &[&str], on: [Option<&str>; 2]) -> crate::live::State {
    use crate::live::{Disp, State, Video};
    let path = |n: &str| format!(r"C:\Users\Lime\Videos\WinRust Wallpapers\{n}.mp4");
    State {
        displays: vec![Disp { w: 2560, h: 1440, main: true }, Disp { w: 1920, h: 1080, main: false }],
        own: names.iter().map(|n| Video { id: path(n), name: (*n).into(), kind: format!("{} \u{b7} mp4", t!("Видео", "Video", ja: "動画", pt: "Vídeo", zh: "视频")), pic: Some(path(n).into()) }).collect(),
        now: on.iter().map(|o| o.map(|_| Now::Playing)).collect(),
        on: on.iter().map(|o| o.map(path)).collect(),
        ..State::default()
    }
}

/// The same with Wallpaper Engine on the PC: the board's subscriptions (`long`: 28 more), by whose names `on` may say what plays.
fn demo_engine(on: [Option<&str>; 2], long: bool) -> crate::live::State {
    use crate::live::{Subs, Video};
    let (scene, video, web) = (t!("Сцена", "Scene", ja: "シーン", pt: "Cena", zh: "场景"), t!("Видео", "Video", ja: "動画", pt: "Vídeo", zh: "视频"), t!("Веб", "Web"));
    let id = |n: &str| format!(r"D:\SteamLibrary\steamapps\workshop\content\431960\{n}\project.json");
    let one = |n: &str, kind: &str| Video { id: id(n), name: n.into(), kind: kind.into(), pic: Some(id(n).into()) };
    let mut subs = vec![one("Rainy window, Kadıköy", scene), one("Mountain hut at dusk", video), one("Audio visualizer \u{b7} minimal bars", web), one("Koi pond with ripples that follow the pointer and change with the time of day", scene), one("Neon alley loop", video)];
    if long {
        let names = ["Forest path", "Night train", "Desert wind", "City from above", "Paper boats", "Deep field", "Tea steam"];
        subs.extend((0..28).map(|i| one(&format!("{} {}", names[i % 7], i / 7 + 1), [scene, video, web][i % 3])));
    }
    let mut s = demo_live(&MINE, on);
    for o in s.on.iter_mut().flatten() {
        if let Some(v) = subs.iter().find(|v| o.ends_with(&format!(r"\{}.mp4", v.name))) {
            o.clone_from(&v.id);
        }
    }
    (s.engine, s.by_engine) = (Some(Subs::List(subs)), true);
    s
}

/// A picture for a file of the demo: a gradient of its own, by its name.
fn demo_picture((file, card): &crate::live::Want) -> Option<std::sync::Arc<crate::wall::Thumb>> {
    const STOPS: [[(f32, u32); 3]; 4] = [[(0.0, 0x12263f), (0.6, 0x2f6f8f), (1.0, 0xb7e0d8)], [(0.0, 0x2b1531), (0.6, 0x8a3b62), (1.0, 0xf0b27a)], [(0.0, 0x0e1f17), (0.6, 0x2c6b4a), (1.0, 0xc9e6a1)], [(0.0, 0x1a1a22), (0.6, 0x4b4f63), (1.0, 0xc8cfe0)]];
    let (w, h) = if *card { (464, 290) } else { (128, 72) };
    let n = file.to_string_lossy().bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b.into()));
    Some(std::sync::Arc::new(crate::wall::Thumb { w, h, px: crate::wall::gradient_pixels(w, h, &STOPS[n % 4]) }))
}

/// The mockup's Security page: everything on, five detections of eight shown, two of them in quarantine.
fn demo_sec() -> crate::security::Sec {
    use crate::security::{Health, Log, Sec, Threat};
    let t = |id: &str, name: &str, date: &str, act: u32, action: &str, path: &str| Threat { id: id.into(), name: name.into(), date: date.into(), act, action: action.into(), path: path.into() };
    let log = vec![
        t("t1", "Trojan:Win32/Wacatac.B!ml", "2026-12-18", 2, "Quarantine", r"C:\Users\Lime\Downloads\winrust-themes-pack\setup_helper.exe"),
        t("t2", "PUA:Win32/Presenoker", "2026-12-11", 3, "Remove", r"C:\Users\Lime\AppData\Local\Temp\bundle_7f3a\offer.exe"),
        t("t3", "HackTool:Win32/AutoKMS", "2026-11-30", 6, "Allow", r"D:\Tools\activators\kms.exe"),
        t("t4", "Trojan:Script/Phonzy.A!ml", "2026-11-21", 2, "Quarantine", r"C:\Users\Lime\Documents\invoices\december\scan-2026-11-21.pdf.js"),
        t("t5", "Behavior:Win32/Persistence.A", "2026-11-02", 3, "Remove", r"C:\ProgramData\Updater\svc.exe"),
    ];
    Sec { loaded: true, av: Health::Good, fw: Health::Good, defender: true, realtime: Some(true), sig: "1.421.316.0".into(), sig_when: Some(when(0, 15, 12)), smart: true, hvci: true, secure_boot: true, tpm: Some("2.0"), log: Log::List(log, 8), ..Sec::default() }
}

fn guid() -> GUID {
    GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] }
}

fn mode(w: u32, h: u32, hz: u32) -> Mode {
    Mode { w, h, hz }
}

const GB: u64 = 1 << 30;

/// Everything the demo keeps.
struct State {
    mons: Vec<Mon>,
    sel: usize,
    names: Vec<String>,
    modes: Vec<Vec<Mode>>,
    cur: Vec<Mode>,
    scales: Vec<usize>,
    orient: Vec<u32>,
    prev: Option<(Vec<Mode>, Vec<u32>, Topo)>,
    prev_scale: Option<Vec<usize>>,
    topo: Topo,
    hdr: Vec<Option<bool>>,
    night: u32,
    night_limit: Option<u32>,
    out: Vec<(String, String)>,
    inp: Vec<(String, String)>,
    out_def: usize,
    in_def: usize,
    vol: [f32; 2],
    mute: [bool; 2],
    apps: Vec<(u32, String, f32)>,
    muted_apps: Vec<u32>,
    /// What the level bars show.
    levels: Vec<(audio::Src, f32)>,
    bt: bt::State,
    battery: Option<Battery>,
    plans: Vec<String>,
    plan: usize,
    screen: usize,
    sleep: usize,
    temp_ready: bool,
    bin: u64,
    adapters: Vec<net::Adapter>,
    radio: Option<(bool, bool)>,
    nets: Vec<wifi::Net>,
    vpns: Vec<ext::Vpn>,
    reg: std::collections::HashMap<(String, String), u32>,
    proxy: String,
    pac: String,
    programs: Vec<ext::App>,
    wu: wu::State,
    wu_extra: WuExtra,
    walls: Vec<(String, Fill)>,
    wall: usize,
    lw: crate::live::State,
    /// Wallpaper Engine does not start.
    lw_silent: bool,
    lang: winrust_common::Lang,
    /// The new pages: the entry each list is on, the gauges, the flags that are not one registry value, the apps.
    opts: std::collections::HashMap<String, usize>,
    gauges: [f32; 4],
    flags: std::collections::HashMap<String, bool>,
    notify: Vec<NotifyApp>,
    consent: Vec<(Cap, Vec<CApp>)>,
    sec: crate::security::Sec,
    /// Changes that need administrator rights are refused.
    deny_admin: bool,
    /// Windows takes no value into the registry (a policy holds them).
    deny_reg: bool,
    /// Windows does not take a connection to a Wi-Fi network.
    refuse_wifi: bool,
    /// The WinRust accent (an index of `style::Accent::ALL`).
    accent: usize,
    /// A rename waits for a restart.
    pc_pending: Option<String>,
    /// The default app of each group of types (by `demo_assoc`'s group name): the index in its list.
    assoc: std::collections::HashMap<&'static str, usize>,
    /// The bar's menu, and what this bar does not have of it.
    bar: BarMenu,
    bar_without: Vec<BarItem>,
    /// The extensions of the right-click menu; None: still being read.
    menu: Option<Vec<menu::Entry>>,
    /// The text of search-exclude.txt, and whether the search service is an old one.
    keys: String,
    /// The Shortcuts page's file can be written.
    keys_ok: bool,
    keys_env: crate::keyspage::Env,
    excl: String,
    excl_old: bool,
}

/// The demo source. `log` says what a test or a render asked it to change.
pub struct Demo {
    s: RefCell<State>,
    log: RefCell<Vec<String>>,
    /// What the Bluetooth pairing "said" and the window has not read yet (a test or a state of the design puts it there).
    said: RefCell<Vec<bt::PairEvent>>,
}

fn ipv4(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
    Ipv4Addr::new(a, b, c, d)
}

fn adapter(name: &str, desc: &str, wifi: bool, up: bool, speed: u64, ip: Option<Ipv4Addr>) -> net::Adapter {
    net::Adapter {
        name: name.into(),
        desc: desc.into(),
        wifi,
        up,
        speed,
        ipv4: ip.map(|i| vec![(i, 24)]).unwrap_or_default(),
        ipv6: Vec::new(),
        gateway: ip.map(|_| vec!["192.168.1.1".into()]).unwrap_or_default(),
        dns: if ip.is_some() { vec!["1.1.1.1".into(), "8.8.8.8".into()] } else { Vec::new() },
        mac: if wifi { "A4:C3:F0:5B:19:7E".into() } else { "00:E0:4C:68:02:11".into() },
        traffic: if up { (3_400_000_000, 210_000_000) } else { (0, 0) },
        dhcp: true,
        internet: ip.map(|_| true),
    }
}

fn net(ssid: &str, quality: u32, sec: Option<wifi::Sec>, eap: Option<&'static str>, saved: bool, connected: bool) -> wifi::Net {
    wifi::Net { ssid: ssid.into(), raw: ssid.as_bytes().to_vec(), quality, connected, profile: saved.then(|| ssid.to_string()), sec, eap, iface: guid() }
}

/// A moment of the demo's day: Friday 27 November, `ago` days back, at `h:m`.
fn when(ago: u32, h: u8, m: u8) -> When {
    let day = 27 - ago.min(26) as u8;
    When { days_ago: ago, hour: h, min: m, day, month: 11 }
}

/// What the design's Privacy page lists: Store apps and desktop apps for each of camera, microphone and location.
/// The desktop apps of the microphone as the registry has them: Discord and Edge WebView2 keep one key for every version they ever installed
/// (two of Discord's were left open by a crash); they must come out as one row each, and Discord is the one in use now.
fn demo_desktop_mic() -> Vec<CApp> {
    let key = |k: &str, start: u64, stop: u64, ws: When, we: Option<When>| RawDesk { key: k.into(), start, stop, start_when: Some(ws), stop_when: we };
    let raw = vec![
        key("C:#Users#me#AppData#Local#Discord#app-1.0.9248#Discord.exe", 100, 0, when(130, 10, 0), None),
        key("C:#Users#me#AppData#Local#Discord#app-1.0.9251#Discord.exe", 200, 0, when(108, 21, 30), None),
        key("C:#Users#me#AppData#Local#Discord#app-1.0.9260#Discord.exe", 300, 0, when(0, 9, 14), None),
        key("C:#Program Files (x86)#Microsoft#EdgeWebView#Application#131.0.2903#msedgewebview2.exe", 50, 60, when(9, 18, 0), Some(when(9, 18, 2))),
        key("C:#Program Files (x86)#Microsoft#EdgeWebView#Application#132.0.1#MSEDGEWEBVIEW2.EXE", 70, 80, when(7, 18, 0), Some(when(7, 18, 2))),
    ];
    group_desktop(raw, &|exe| exe == "discord.exe", &|path| {
        let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
        match exe.as_str() {
            "discord.exe" => Some("Discord".into()),
            "msedgewebview2.exe" => Some("Microsoft Edge WebView2".into()),
            _ => None,
        }
    })
}

fn demo_consent() -> Vec<(Cap, Vec<CApp>)> {
    let app = |id: &str, name: &str, desktop: bool, last: Option<When>, live: bool| CApp { id: id.into(), name: name.into(), desktop, last, live };
    vec![
        (Cap::Cam, vec![app("wcam", "Camera", false, Some(when(0, 8, 31)), false), app("plink", "Phone Link", false, None, false), app("telegram", "Telegram", true, Some(when(1, 21, 40)), false), app("discord", "Discord", true, Some(when(3, 12, 5)), false), app("edge", "Microsoft Edge", true, None, false)]),
        (
            Cap::Mic,
            vec![
                app("vrec", "Voice Recorder", false, Some(when(15, 9, 0)), false),
                app("plink", "Phone Link", false, None, false),
                app("telegram", "Telegram", true, Some(when(1, 21, 40)), false),
                                app("winrust", "WinRust screen recorder", true, Some(when(0, 12, 40)), false),
            ]
            .into_iter()
            .chain(demo_desktop_mic())
            .collect(),
        ),
        (Cap::Loc, vec![app("weather", "Weather", false, Some(when(0, 9, 11)), false), app("maps", "Maps", false, Some(when(9, 14, 20)), false), app("edge", "Microsoft Edge", true, None, false), app("telegram", "Telegram", true, None, false)]),
    ]
}

/// The demo's handlers for a type: the group it belongs to and the apps (the design's lists); an unknown type has none.
fn demo_assoc(a: &Assoc) -> Option<(&'static str, &'static [&'static str])> {
    let n = a.name.trim_start_matches('.');
    Some(match n {
        "http" | "html" | "htm" | "url" => ("web", &["Microsoft Edge", "Google Chrome", "Firefox"]),
        "mailto" => ("mail", &["Microsoft Outlook", "Microsoft Edge"]),
        "jpg" | "jpeg" | "png" | "webp" | "heic" | "gif" | "bmp" => ("photos", &["WinRust Photos", "Windows Photos", "Paint"]),
        "mp4" | "mkv" | "mov" | "avi" => ("video", &["Media Player", "WinRust Video Player", "VLC media player"]),
        "pdf" => ("pdf", &["Microsoft Edge", "Adobe Acrobat", "Google Chrome"]),
        "txt" | "md" | "toml" | "json" | "log" | "rs" => ("text", &["Visual Studio Code", "Notepad"]),
        _ => return None,
    })
}

/// A paragraph of licence terms (the demo's driver has six: the dialog scrolls).
const DEMO_TERMS: &str = "LICENSE FOR CUSTOMER USE OF THE DISPLAY DRIVER. This licence is a legal agreement between you and the maker of the driver. By installing or using the software you agree to be bound by its terms; if you do not agree, do not install it. You may install and use one copy of the software on a computer you own.\r\n\r\n";

/// The design's updates: three required and three optional.
fn demo_updates() -> Vec<wu::Upd> {
    let u = |id: &str, title: &str, kb: &str, cat, mb, restart, optional| wu::Upd { id: id.into(), title: title.into(), kb: kb.into(), cat, mb, restart, optional, eula: if id == "nv" { DEMO_TERMS.repeat(6) } else { String::new() } };
    use wu::Cat::*;
    vec![
        u("cu", "2026-11 Cumulative Update for Windows 11 Version 24H2 for x64-based Systems", "KB5046617", Security, 612, true, false),
        u("net", "2026-11 Cumulative Update for .NET Framework 3.5 and 4.8.1 for Windows 11, version 24H2", "KB5045934", Net, 74, true, false),
        u("def", "Security Intelligence Update for Microsoft Defender Antivirus \u{2013} 1.421.411.0", "KB2267602", Definitions, 18, false, false),
        u("nv", "NVIDIA \u{2013} Display \u{2013} 32.0.15.6614", "", Driver, 712, true, true),
        u("rt", "Realtek Semiconductor Corp. \u{2013} Extension \u{2013} 10.0.26100.31337", "", Driver, 2, false, true),
        u("pv", "2026-11 Cumulative Update Preview for Windows 11 Version 24H2 (KB5046740)", "KB5046740", Preview, 640, true, true),
    ]
}

/// The design's update history, the latest first.
fn demo_history() -> Vec<wu::Hist> {
    use wu::HGroup::*;
    let h = |group, title: &str, kb: &str, when: &str, ok: bool| wu::Hist { group, title: title.into(), kb: kb.into(), when: when.into(), ok, code: if ok { String::new() } else { "0x80070643".into() } };
    vec![
        h(Definition, "Security Intelligence Update for Microsoft Defender \u{2013} 1.421.316.0", "KB2267602", "Today, 15:12", true),
        h(Driver, "Intel \u{2013} System \u{2013} 10.1.48.6", "", "20 Nov", true),
        h(Quality, "2026-10 Cumulative Update for Windows 11 Version 24H2", "KB5044284", "16 Oct", true),
        h(Quality, "2026-10 Cumulative Update for .NET Framework 3.5 and 4.8.1", "KB5044035", "9 Oct", true),
        h(Quality, "2026-09 Cumulative Update for Windows 11 Version 24H2", "KB5043080", "11 Sep", false),
        h(Driver, "NVIDIA \u{2013} Display \u{2013} 32.0.15.6094", "", "2 Oct", true),
        h(Definition, "Security Intelligence Update for Microsoft Defender \u{2013} 1.421.288.0", "KB2267602", "Yesterday, 09:40", true),
        h(Other, "Windows Malicious Software Removal Tool x64 \u{2013} v5.131", "KB890830", "16 Oct", true),
    ]
}

/// The mockup's search-exclude.txt: a folder, a drive, two names and a long path, under a comment.
const DEMO_EXCL: &str = "# Left out of search\nD:\\Builds\nW:\nnode_modules\nC:\\Users\\Alex\\AppData\\Local\\Packages\\Microsoft.WindowsTerminal_8wekyb3d8bbwe\\LocalState\n.git\n";

/// The mockup's extensions of the right-click menu: two hidden, two the organization manages, one the registry has no name for.
fn demo_menu() -> Vec<menu::Entry> {
    use menu::{Lock, Target::*};
    const BOX: &str = "M4 7h16v13H4zM4 7l2-3h12l2 3M10 11h4";
    const CLOUD: &str = "M7 18a4 4 0 0 1-.5-8 6 6 0 0 1 11.5 1.5A3.5 3.5 0 0 1 17.5 18z";
    [
        ("7-Zip", "7-Zip", 0x2b8a3e, BOX, &[File, Folder, Drive][..], true, Lock::Free),
        ("Visual Studio Code", "Open with Code", 0x1f7ad1, "M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16", &[File, Folder, Bg], true, Lock::Free),
        ("Git", "Open Git Bash here", 0xe8590c, "M6 3v12M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 9a9 9 0 0 1-9 9", &[Folder, Bg], true, Lock::Free),
        ("Microsoft Defender", "Scan with Microsoft Defender", 0x1971c2, "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z", &[File, Folder, Drive], true, Lock::Admin),
        ("OneDrive", "Always keep on this device", 0x1c7ed6, CLOUD, &[File, Folder], true, Lock::Free),
        ("Dropbox", "Share with Dropbox", 0x3b5bdb, "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9", &[File, Folder], true, Lock::Free),
        ("Notepad++", "Edit with Notepad++", 0x5c940d, "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4", &[File], true, Lock::Free),
        ("VLC media player", "Add to VLC playlist", 0xf08c00, "M7 5l12 7-12 7z", &[File, Folder], true, Lock::Free),
        ("WinRAR", "WinRAR", 0x862e9c, BOX, &[File, Folder], false, Lock::Free),
        ("NVIDIA Control Panel", "NVIDIA Control Panel", 0x5c940d, "M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4", &[Bg], false, Lock::Free),
        ("BitLocker", "Turn on BitLocker", 0x495057, "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3", &[Drive], true, Lock::Admin),
        ("", "Shell extension", 0x6b7187, menu::GLYPH, &[File], true, Lock::Free),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, item, color, glyph, targets, on, lock))| menu::Entry {
        clsid: if name.is_empty() { "{B41DB860-64E4-11D2-9906-E49FADC173CA}".into() } else { format!("{{D3700000-0000-4000-8000-{:012}}}", i + 1) },
        name: name.into(),
        item: item.into(),
        on,
        lock,
        targets: targets.to_vec(),
        glyph,
        color,
    })
    .collect()
}

fn app_entry(name: &str, version: &str, publisher: &str) -> ext::App {
    // a size and a day of the demo's own, the same for the same name
    let h: u64 = name.bytes().map(u64::from).sum();
    ext::App { name: name.into(), version: version.into(), publisher: publisher.into(), uninstall: format!("demo-uninstall {name}"), size_kb: 20_000 + (h % 90) * 13_000, date: Some((2026, 1 + (h % 11) as u32, 1 + (h % 27) as u32)), ..ext::App::default() }
}

impl Demo {
    /// The mockup's first state: two displays, Wi-Fi connected to Home-5G, a charging laptop, an up-to-date Windows.
    #[must_use]
    pub fn new() -> Self {
        let light = winrust_common::style::light();
        let mut reg = std::collections::HashMap::new();
        for (k, n, v) in [(crate::PERSONALIZE, "AppsUseLightTheme", u32::from(light)), (crate::PERSONALIZE, "SystemUsesLightTheme", 0), (crate::PERSONALIZE, "EnableTransparency", 1), (r"Software\Microsoft\Windows\DWM", "ColorPrevalence", 0), (crate::STORAGE_SENSE, "01", 1), (ext::INET, "ProxyEnable", 0)] {
            reg.insert((k.to_string(), n.to_string()), v);
        }
        let dev = |id: &str, name: &str| (id.to_string(), name.to_string());
        let s = State {
            mons: vec![Mon { x: 0, y: 0, w: 2560, h: 1600, primary: true }, Mon { x: 2560, y: 0, w: 3840, h: 2160, primary: false }],
            sel: 0,
            names: vec!["Built-in display".into(), "DELL U2723QE".into()],
            modes: vec![
                vec![mode(2560, 1600, 60), mode(2560, 1600, 120), mode(2560, 1600, 165), mode(1920, 1200, 60), mode(1920, 1200, 120), mode(1680, 1050, 60), mode(1280, 800, 60)],
                vec![mode(3840, 2160, 30), mode(3840, 2160, 60), mode(2560, 1440, 60), mode(1920, 1080, 60)],
            ],
            cur: vec![mode(2560, 1600, 165), mode(3840, 2160, 60)],
            scales: vec![2, 2],
            orient: vec![0, 0],
            prev: None,
            prev_scale: None,
            topo: Topo::Extend,
            hdr: vec![None, Some(true)],
            night: 0,
            night_limit: None,
            out: vec![dev("spk", "Speakers \u{b7} Realtek Audio"), dev("bt", "WH-1000XM5 \u{b7} Bluetooth"), dev("hdmi", "DELL U2723QE \u{b7} HDMI")],
            inp: vec![dev("mic", "Microphone Array \u{b7} Realtek"), dev("btmic", "WH-1000XM5 \u{b7} Bluetooth")],
            out_def: 0,
            in_def: 0,
            vol: [0.62, 0.70],
            mute: [false, false],
            apps: vec![(101, "Spotify".into(), 0.70), (102, "Discord".into(), 0.55), (103, "Microsoft Edge".into(), 0.40), (104, "System sounds".into(), 0.80)],
            muted_apps: Vec::new(),
            // the mockup's: the output, Spotify and Discord move
            levels: vec![(audio::Src::Out, 0.72), (audio::Src::App(101), 0.66), (audio::Src::App(102), 0.34), (audio::Src::App(103), 0.0), (audio::Src::App(104), 0.0)],
            bt: bt::State {
                bt: Some(true),
                air: Some(false),
                paired: vec![bt::Dev { id: "xm5".into(), name: "WH-1000XM5".into(), connected: true, battery: Some(80), audio: true, container: None }, bt::Dev { id: "mx".into(), name: "MX Master 3S".into(), connected: true, battery: Some(55), audio: false, container: None }, bt::Dev { id: "k3".into(), name: "Keychron K3".into(), ..bt::Dev::default() }],
                nearby: Vec::new(),
                scanning: false,
                note: String::new(),
            },
            battery: Some(Battery { pct: 78, ac: true, charging: true, left: None }),
            plans: vec!["Battery saver".into(), "Balanced".into(), "Best performance".into()],
            plan: 1,
            screen: 2,
            sleep: 2,
            temp_ready: true,
            bin: 860 << 20,
            adapters: vec![adapter("Wi-Fi", "Intel Wi-Fi 6E AX211", true, true, 866_000_000, Some(ipv4(192, 168, 1, 24))), adapter("Ethernet", "Realtek USB GbE Family Controller", false, false, 0, None)],
            radio: Some((true, true)),
            nets: vec![
                net("Home-5G", 90, Some(wifi::Sec::Wpa3), None, true, true),
                net("Home-2.4G", 60, Some(wifi::Sec::Wpa2 { tkip: false }), None, true, false),
                net("TurkTelekom_ZT4F2", 35, Some(wifi::Sec::Wpa2 { tkip: false }), None, false, false),
                net("Office-Corp", 35, None, Some("WPA2"), false, false),
                net("Kepez_Free", 35, Some(wifi::Sec::Open), None, false, false),
                net("DIRECT-HP-LaserJet", 10, Some(wifi::Sec::Wpa2 { tkip: false }), None, false, false),
            ],
            vpns: vec![ext::Vpn { name: "Work VPN".into(), pbk: None, on: false }],
            reg,
            proxy: String::new(),
            pac: String::new(),
            programs: vec![
                app_entry("7-Zip", "24.08", "Igor Pavlov"),
                app_entry("Claude", "1.0.1890", "Anthropic"),
                app_entry("Discord", "1.0.9172", "Discord Inc."),
                app_entry("Figma", "124.5.4", "Figma, Inc."),
                app_entry("Git", "2.47.0", "The Git Development Community"),
                app_entry("Microsoft Edge", "131.0.2903", "Microsoft Corporation"),
                app_entry("Microsoft Outlook", "1.2024.1120", "Microsoft Corporation"),
                app_entry("NVIDIA Broadcast", "1.4.0", "NVIDIA Corporation"),
                app_entry("Spotify", "1.2.52", "Spotify AB"),
                app_entry("Steam", "2.10.91", "Valve Corporation"),
                app_entry("Telegram Desktop", "5.8.3", "Telegram FZ-LLC"),
                app_entry("Visual Studio Code", "1.95.3", "Microsoft Corporation"),
            ],
            wu: wu::State { found: Some(Vec::new()), ..wu::State::default() },
            wu_extra: WuExtra { last_check: Some(when(0, 17, 2)), last_install: Some(when(7, 8, 40)), history: demo_history(), active: Some((8, 17)), ..WuExtra::default() },
            walls: vec![
                ("Obsidian (current)".into(), Fill::Gradient(0x1a2a46, 0x14203a, 0x0a0f1a, 0.6)),
                ("Dusk".into(), Fill::Gradient(0x1e2a4a, 0x4a2a5e, 0xc2546a, 0.6)),
                ("Sea".into(), Fill::Gradient(0x0b3d4f, 0x1f7a8c, 0x9fd3c7, 0.55)),
                ("Sand".into(), Fill::Gradient(0x3b2f2a, 0x8c6a4f, 0xe7c9a0, 0.55)),
                ("Graphite".into(), Fill::Solid(0x2a2c33)),
            ],
            wall: 0,
            lw: demo_live(&[], [None, None]),
            lw_silent: false,
            lang: winrust_common::Lang::En,
            opts: [("Wheel", 1), ("Zone", 0)].into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            gauges: [0.33, 0.70, 9.0 / 19.0, 0.80], // the pointer as Windows starts with it: the tenth speed of twenty
            flags: [(Flag::MouseAccel, true), (Flag::AutoTime, true), (Flag::AutoZone, false)].into_iter().chain([("vrec", Cap::Mic, true), ("plink", Cap::Mic, false), ("wcam", Cap::Cam, true), ("plink", Cap::Cam, false), ("weather", Cap::Loc, true), ("maps", Cap::Loc, true)].map(|(id, c, on)| (Flag::Access(c, Who::App(id.into())), on))).map(|(f, on)| (format!("{f:?}"), on)).collect(),
            notify: [("telegram", "Telegram", 0), ("discord", "Discord", 0), ("outlook", "Microsoft Outlook", 0), ("taskmgr", "Task Manager", 0), ("update", "Windows Update", 1), ("edge", "Microsoft Edge", 1), ("spotify", "Spotify", 2)].map(|(id, name, mode)| NotifyApp { id: id.into(), name: name.into(), mode, waiting: match id { "telegram" => 4, "discord" => 12, "outlook" => 2, _ => 0 } }).to_vec(),
            consent: demo_consent(),
            sec: demo_sec(),
            deny_admin: false,
            deny_reg: false,
            refuse_wifi: false,
            accent: 0,
            pc_pending: None,
            assoc: std::collections::HashMap::new(),
            bar: BarMenu::default(),
            bar_without: Vec::new(),
            menu: Some(demo_menu()),
            keys: String::new(),
            keys_ok: true,
            keys_env: crate::keyspage::Env::OURS,
            excl: DEMO_EXCL.replace('\n', "\r\n"),
            excl_old: false,
        };
        Self { s: RefCell::new(s), log: RefCell::new(Vec::new()), said: RefCell::new(Vec::new()) }
    }

    /// What was asked of the "system" so far (only what would change something).
    #[cfg(test)]
    #[must_use]
    pub fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    /// The level bars now read `levels`.
    #[cfg(test)]
    pub fn set_levels(&self, levels: Vec<(audio::Src, f32)>) {
        self.with(|s| s.levels = levels);
    }

    /// The second display is gone.
    #[cfg(test)]
    pub fn unplug_second(&self) {
        self.with(|s| {
            s.lw.displays.truncate(1);
            s.lw.on.truncate(1);
            s.lw.now.truncate(1);
        });
    }

    /// The person chose app `i` for a group of types on Windows' own page.
    #[cfg(test)]
    pub fn set_default(&self, group: &'static str, i: usize) {
        self.with(|s| s.assoc.insert(group, i));
    }

    /// From now on the changes that need administrator rights are refused.
    #[cfg(test)]
    pub fn deny_admin(&self) {
        self.with(|s| s.deny_admin = true);
    }

    /// From now on the registry takes no value.
    #[cfg(test)]
    pub fn deny_reg(&self) {
        self.with(|s| s.deny_reg = true);
    }

    /// Defender is at work on `what`.
    #[cfg(test)]
    pub fn busy(&self, what: crate::security::Run) {
        self.with(|s| s.sec.busy = Some(what));
    }

    /// From now on no connection to a Wi-Fi network is taken.
    #[cfg(test)]
    pub fn refuse_wifi(&self) {
        self.with(|s| s.refuse_wifi = true);
    }

    #[cfg(test)]
    pub fn clear_log(&self) {
        self.log.borrow_mut().clear();
    }

    /// Makes the pairing of `session` say `what` (the window reads it on its next `bt_pair_poll`).
    #[cfg(test)]
    pub fn set_keys_env(&self, e: crate::keyspage::Env) {
        self.with(|s| s.keys_env = e);
    }

    #[cfg(test)]
    pub fn set_keys_ok(&self, ok: bool) {
        self.with(|s| s.keys_ok = ok);
    }

    #[cfg(test)]
    pub fn say(&self, session: u32, what: bt::PairWhat) {
        self.said.borrow_mut().push(bt::PairEvent { session, what });
    }

    fn note(&self, s: impl Into<String>) {
        self.log.borrow_mut().push(s.into());
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.s.borrow_mut())
    }

    /// The demo in the state `name` of the design (the data; what the window itself shows is `app`).
    #[must_use]
    pub fn for_state(name: &str) -> Self {
        let d = Self::new();
        d.with(|s| match name {
            "battery-on-battery" => s.battery = Some(Battery { pct: 64, ac: false, charging: false, left: Some(4 * 3600 + 20 * 60) }),
            "battery-low" => s.battery = Some(Battery { pct: 14, ac: false, charging: false, left: Some(38 * 60) }),
            "battery-none" => (s.battery, s.plans[0]) = (None, "Power saver".into()),
            "net-ethernet" => {
                s.adapters = vec![adapter("Ethernet", "Realtek USB GbE Family Controller", false, true, 1_000_000_000, Some(ipv4(192, 168, 1, 31))), adapter("Wi-Fi", "Intel Wi-Fi 6E AX211", true, true, 866_000_000, Some(ipv4(192, 168, 1, 24)))];
            }
            "net-no-wifi-adapter" => {
                s.adapters = vec![adapter("Ethernet", "Realtek USB GbE Family Controller", false, true, 1_000_000_000, Some(ipv4(192, 168, 1, 31)))];
                (s.radio, s.nets) = (None, Vec::new());
            }
            "net-offline" => {
                s.adapters = vec![adapter("Wi-Fi", "Intel Wi-Fi 6E AX211", true, false, 0, None), adapter("Ethernet", "Realtek USB GbE Family Controller", false, false, 0, None)];
                s.radio = Some((false, true));
                s.nets.iter_mut().for_each(|n| n.connected = false);
            }
            "net-airplane" => {
                s.adapters = vec![adapter("Wi-Fi", "Intel Wi-Fi 6E AX211", true, false, 0, None), adapter("Ethernet", "Realtek USB GbE Family Controller", false, false, 0, None)];
                s.radio = Some((false, true));
                s.bt.air = Some(true);
                s.nets.iter_mut().for_each(|n| n.connected = false);
            }
            "bt-searching" | "bt-pairing" => {
                s.bt.scanning = name == "bt-searching";
                s.bt.nearby = vec![bt::Dev { id: "px".into(), name: "Pixel 8 Pro".into(), ..bt::Dev::default() }];
            }
            // the states of the pairing dialog: the nearby list of the prototype
            n if n.starts_with("bt-pair-") => {
                let dev = |id: &str, name: &str| bt::Dev { id: id.into(), name: name.into(), ..bt::Dev::default() };
                s.bt.nearby = vec![dev("px", "Pixel 8 Pro"), dev("mxk", "MX Keys"), dev("jvc", "JVC Car Audio"), dev("jbl", "JBL Flip 6"), dev("tab", "Galaxy Tab S9")];
                if n == "bt-pair-long-name" {
                    s.bt.nearby[0].name = "Alex\u{2019}s Pixel 8 Pro (work phone, second SIM, do not disturb)".into();
                }
            }
            "bt-needs-pin" => s.bt.nearby = vec![bt::Dev { id: "gb".into(), name: "Galaxy Buds2".into(), ..bt::Dev::default() }],
            "bt-off" => s.bt.bt = Some(false),
            "bt-none" => s.bt.paired.clear(),
            "sound-none" => s.out.clear(),
            "sound-many" => s.out.extend([("LG ULTRAGEAR (NVIDIA High Definition Audio)", "hdmi"), ("WH-1000XM5 (2- Bluetooth headphones of the living room)", "xm5")].map(|(n, id)| (id.to_string(), n.to_string()))),
            "notify-quiet" => {
                s.flags.insert(format!("{:?}", Flag::Dnd), true);
            }
            "theme-mixed" => {
                s.reg.insert((crate::PERSONALIZE.to_string(), "SystemUsesLightTheme".to_string()), 1);
            }
            "changed" | "undo" => (s.plan, s.screen) = (2, 4),
            "wu-available" | "wu-available-optional" | "wu-license" => s.wu = wu::State { found: Some(demo_updates()), ..wu::State::default() },
            "wu-stale" => {
                s.wu = wu::State::default();
                s.wu_extra.last_check = Some(when(1, 21, 40));
            }
            "wu-downloading" | "wu-installing" => {
                let installing = name == "wu-installing";
                s.wu = wu::State { found: Some(demo_updates()), phase: if installing { wu::Phase::Installing } else { wu::Phase::Downloading }, pct: if installing { 84.0 } else { 38.0 }, run: demo_updates().into_iter().filter(|u| !u.optional).collect(), ..wu::State::default() };
            }
            "wu-restart-schedule" | "wu-restart-dialog" => {
                s.wu = wu::State { found: Some(Vec::new()), run: demo_updates().into_iter().filter(|u| !u.optional).collect(), ..wu::State::default() };
                s.wu_extra.restart = true;
            }
            "wu-scheduled" => {
                s.wu = wu::State { found: Some(Vec::new()), sched: Some("03:00".into()), run: demo_updates().into_iter().filter(|u| !u.optional).collect(), ..wu::State::default() };
                s.wu_extra.restart = true;
            }
            "wu-failed" => {
                s.wu = wu::State {
                    found: Some(Vec::new()),
                    run: demo_updates().into_iter().filter(|u| !u.optional).collect(),
                    failed: Some(wu::Failure { title: "2026-11 Cumulative Update for .NET Framework 3.5 and 4.8.1 for Windows 11, version 24H2".into(), kb: "KB5045934".into(), code: "0x800f0922".into(), text: "Windows couldn\u{2019}t finish setting it up and rolled it back. This usually fixes itself on the next try; if it keeps failing, free up space on C: or turn off a VPN while it downloads.".into() }),
                    ..wu::State::default()
                };
            }
            "wu-checking" | "update-checking" => s.wu = wu::State { phase: wu::Phase::Checking, ..wu::State::default() },
            "wu-restart" => {
                s.wu = wu::State { found: Some(Vec::new()), run: demo_updates().into_iter().filter(|u| !u.optional).collect(), ..wu::State::default() };
                s.wu_extra.restart = true;
            }
            "appearance-night-light" => s.night = 4800,
            // the maximum asked for, on a Windows that takes no ramp that warm
            "display-night-limited" => (s.night, s.night_limit) = (2500, Some(3600)),
            "display-single" => {
                s.mons.truncate(1);
                s.names.truncate(1);
            }
            "apps-many" => s.programs = (0..400).map(|i| app_entry(&format!("Program {i:03}"), &format!("{}.{}.{}", i % 9 + 1, i % 7, i % 13), "")).collect(),
            "sound-muted" => s.mute = [true, true],
            "power-plans-many" => s.plans = vec!["Power saver".into(), "Balanced".into(), "High performance".into(), "Ultimate Performance".into()],
            "notify-off" => {
                s.reg.insert((crate::more::TOAST.to_string(), "ToastEnabled".to_string()), 0);
            }
            "privacy-camera-off" => {
                s.flags.insert(format!("{:?}", Flag::Access(Cap::Cam, Who::Pc)), false);
            }
            "security-attention" => {
                use crate::security::Health;
                (s.sec.fw, s.sec.sig_when, s.sec.hvci) = (Health::Poor, Some(when(9, 15, 12)), false);
            }
            "security-off" => {
                use crate::security::Health;
                (s.sec.av, s.sec.fw, s.sec.realtime, s.sec.hvci) = (Health::Poor, Health::Poor, Some(false), false);
            }
            "security-scanning" => s.sec.busy = Some(crate::security::Run::Quick),
            "security-found" => {
                use crate::security::{Found, Log, Run, Threat};
                let t = |id: &str, name: &str, path: &str| Threat { id: id.into(), name: name.into(), date: "2026-12-22".into(), act: 2, action: "Quarantine".into(), path: path.into() };
                if let Log::List(l, n) = &mut s.sec.log {
                    l.splice(0..0, [t("n1", "Trojan:Win32/Vidar.PA!MTB", r"C:\Users\Lime\Downloads\free-fonts-pack\setup.exe"), t("n2", "PUA:Win32/InstallCore", r"C:\Users\Lime\Downloads\codec-setup.exe")]);
                    *n += 2;
                }
                s.sec.found = Some(Found { run: Run::Quick, n: 2, ids: vec!["n1".into(), "n2".into()], kept: true });
            }
            "security-restoring" => s.sec.restoring = Some("t1".into()),
            "security-restored" => s.sec.restored = vec!["t1".into()],
            "security-log-loading" => s.sec.log = crate::security::Log::Loading,
            "security-log-empty" => s.sec.log = crate::security::Log::List(Vec::new(), 0),
            "security-log-error" => s.sec.log = crate::security::Log::Error,
            "security-other-av" => {
                (s.sec.av_other, s.sec.fw_other, s.sec.realtime) = ("Kaspersky Standard".into(), "Kaspersky Standard".into(), None);
                s.sec.log = crate::security::Log::List(Vec::new(), 0);
            }
            "security-no-defender" => {
                use crate::security::{Health, Log};
                (s.sec.av, s.sec.fw, s.sec.defender, s.sec.realtime) = (Health::Unknown, Health::Unknown, false, None);
                (s.sec.sig, s.sec.sig_when, s.sec.log) = (String::new(), None, Log::Error);
            }
            "time-manual" | "time-wrong" => {
                s.flags.insert(format!("{:?}", Flag::AutoTime), false);
            }
            "time-zone-auto" => {
                s.flags.insert(format!("{:?}", Flag::AutoZone), true);
            }
            "about-update" => {
                s.flags.insert(format!("{:?}", Flag::AutoUpdate), true); // WinRust is installed, and updates itself
            }
            // the terminal off, two actions on Win+E, a key of one's own; under Explorer, with ShareX running
            "keys-rows" | "keys-rows-end" => {
                s.keys = "term = none\r\nnotifications = Win+E\r\ndisk = Ctrl+Alt+D\r\n".into();
                s.keys_env = crate::keyspage::Env { explorer: true, always: true, other_capture: true, ..crate::keyspage::Env::OURS };
            }
            "keys-reset-all" => s.keys = "term = none\r\ndisk = Ctrl+Alt+D\r\n".into(),
            "keys-reset-taken" => s.keys = "files = Win+F\r\ndisk = Win+E\r\n".into(),
            "keys-win-i" => s.keys = "win-i = windows\r\n".into(),
            "excl-old" => s.excl_old = true,
            "excl-none" => s.excl = "# nothing yet\r\n".into(),
            // thirty-four rules: the page scrolls
            "excl-many" => s.excl = DEMO_EXCL.replace('\n', "\r\n") + &(1..=29).map(|i| format!("E:\\Projects\\client-{i:02}\\build\r\n")).collect::<String>(),
            "live-none" => {
                s.lw.displays.truncate(1);
                (s.lw.on, s.lw.now) = (vec![None], vec![None]);
            }
            "live-videos" | "live-volume-list" => s.lw = demo_live(&MINE, [None, None]),
            "live-plays" | "live-second" => s.lw = demo_live(&MINE, [Some(MINE[0]), Some(MINE[1])]),
            "live-paused" | "live-saver" | "live-failed" => {
                s.lw = demo_live(&MINE, [Some(MINE[0]), None]);
                s.lw.now[0] = Some(match name {
                    "live-paused" => Now::Window,
                    "live-saver" => Now::Saver,
                    _ => Now::Failed,
                });
            }
            "live-we" | "live-we-silent" => (s.lw, s.lw_silent) = (demo_engine([None, None], false), name == "live-we-silent"),
            "live-we-displays" => s.lw = demo_engine([Some("Mountain hut at dusk"), None], false),
            "live-we-plays" | "live-we-all" => s.lw = demo_engine([Some("Mountain hut at dusk"), Some(MINE[1])], false),
            "live-we-starting" => {
                s.lw = demo_engine([None, None], false);
                s.lw.starting = Some(r"D:\SteamLibrary\steamapps\workshop\content\431960\Rainy window, Kadıköy\project.json".into());
            }
            "live-we-reading" => {
                s.lw = demo_engine([None, None], false);
                s.lw.engine = Some(crate::live::Subs::Reading);
            }
            "live-we-empty" => {
                s.lw = demo_engine([None, None], false);
                s.lw.engine = Some(crate::live::Subs::List(Vec::new()));
            }
            "live-we-long" => s.lw = demo_engine([None, None], true),
            "live-adding" => {
                s.lw = demo_live(&MINE, [None, None]);
                s.lw.adding = true;
            }
            "barmenu-all" => {
                let rules = [BarItem::BarSettings, BarItem::TaskManager, BarItem::Shot, BarItem::CloseBar];
                s.bar.rows = winrust_common::barmenu::ALL.iter().map(|&item| BarRow { item, rule: rules.contains(&item) }).collect();
            }
            "barmenu-missing" => {
                s.bar = BarMenu::parse("bar-settings\ntask-manager\neject\n-\nclose");
                s.bar_without = vec![BarItem::Eject];
            }
            "barmenu-only" => s.bar = BarMenu::parse("bar-settings"),
            "barmenu-nokeys" => s.bar.keys = false,
            "barmenu-win10" => s.bar.rows = BarMenu::windows10(),
            "menu-loading" => s.menu = None,            "menu-empty" => s.menu = Some(Vec::new()),
            // "After hiding one" of the design: Dropbox is hidden too
            "menu-saved" => s.menu.iter_mut().flatten().filter(|e| e.name == "Dropbox").for_each(|e| e.on = false),
            "proxy-on" => {
                s.reg.insert((ext::INET.to_string(), "ProxyEnable".to_string()), 1);
                s.proxy = "proxy.example.com:8080".into();
            }
            _ => {}
        });
        d
    }
}

impl Default for Demo {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the window in a state of the design

/// The window in the state `name` (`""`: the first state) on the demo source: the page it shows, what is open, what has been clicked.
#[must_use]
pub fn settings(name: &str) -> (crate::app::Settings, Rc<Demo>) {
    let d = Rc::new(Demo::for_state(name));
    set_os(d.clone());
    crate::set_app_query(""); // the Apps page's own search box starts empty in every state
    crate::more::set_ext_query("");
    crate::wupage::reset();
    crate::more::set_pv_tab(Cap::Mic); // and the Privacy page's tab is the design's first one
    crate::menupage::set_tab(menu::Target::File); // as is the Right-click menu page's
    crate::barpage::show(name.starts_with("barmenu"));
    crate::live::pick(match name { "live-second" => 1, "live-we-all" => 2, _ => 0 }); // the live wallpapers' group acts on the first display
    let page = match name {
        "sound" | "sound-muted" | "sound-none" | "sound-many" => 1,
        "storage" => crate::STORAGE_PAGE,
        "mouse" => crate::MOUSE_PAGE,
        "region" => crate::REGION_PAGE,
        "power" | "changed" | "undo" | "battery-charging" | "battery-on-battery" | "battery-low" | "battery-none" | "power-plans-many" => 2,
        "network" | "net-wifi" | "net-ethernet" | "net-no-wifi-adapter" | "net-offline" | "net-airplane" | "wifi-password" | "wifi-connected-open" | "adapter-open" | "network-hidden" | "network-hidden-saved" | "network-hidden-new" | "proxy-on" => 3,
        "bluetooth" | "bt-paired" | "bt-none" | "bt-searching" | "bt-needs-pin" | "bt-off" | "bt-pairing" | "bt-pair-compare" | "bt-pair-compare-late" | "bt-pair-display" | "bt-pair-pin" | "bt-pair-pin-wrong" | "bt-pair-connecting" | "bt-pair-connected" | "bt-pair-failed" | "bt-pair-timeout" | "bt-pair-other" | "bt-pair-long-name" | "bt-pair-cancelled" | "bt-pair-unsupported" | "bt-pair-row-failed" | "bt-device-open" => 4,
        "apps" | "apps-many" | "apps-search" | "apps-none" => 5,
        "update" | "wu-up-to-date" | "wu-available" | "wu-installing" | "wu-restart" | "update-checking" | "wu-stale" | "wu-available-optional" | "wu-downloading" | "wu-restart-schedule" | "wu-scheduled" | "wu-failed" | "wu-history" | "wu-restart-dialog" | "wu-license" => crate::WU_PAGE,
        "excl" | "excl-dup" | "excl-old" | "excl-none" | "excl-many" | "excl-empty-name" => crate::SEARCH_PAGE,
        "menu" | "menu-saved" | "menu-search" | "menu-loading" | "menu-empty" => crate::MENU_PAGE,
        n if n.starts_with("barmenu") => crate::MENU_PAGE,
        "defaults" | "defaults-lookup" | "defaults-none" => crate::DEFAULTS_PAGE,
        "notify" | "notify-open" | "notify-off" | "notify-quiet" => crate::NOTIFY_PAGE,
        "personal" | "appearance-dark" | "appearance-light" | "personal-light" | "theme-mixed" | "theme-undo" => crate::PERSONAL_PAGE,
        n if n.starts_with("live-") => crate::LIVE_PAGE,
        "privacy" | "privacy-camera-off" | "privacy-location" => crate::PRIVACY_PAGE,
        n if n.starts_with("security") => crate::SECURITY_PAGE,
        n if n.starts_with("keys") => crate::KEYS_PAGE,
        "keyboard" => crate::KEYBOARD_PAGE,
        "time" | "time-manual" | "time-wrong" | "time-zone-auto" => crate::TIME_PAGE,
        "about" | "about-update" => crate::ABOUT_PAGE,
        _ => 0,
    };
    let mut s = crate::app::Settings::new(page);
    match name {
        "dialog-keep-display" => s.demo_confirm(),
        "wifi-password" => s.demo_open("wifi:TurkTelekom_ZT4F2", Some("Password: 8 to 63 characters")),
        "wifi-connected-open" => s.demo_open("wifi:Home-5G", None),
        "time-manual" => {
            s.demo_open("clock", None);
            s.fill_clock();
        }
        "time-wrong" => {
            s.demo_open("clock", None);
            s.fill_clock();
            s.fields.date.set_text("31.02.2026");
            s.save_clock(&mut winrust_ui::frame::Cx::default());
        }
        "bt-device-open" => s.demo_open("bt:xm5", None),
        "adapter-open" => crate::toggle_adapter("Ethernet"),
        "network-hidden" => s.demo_open("wifi:other", None),
        "network-hidden-saved" | "network-hidden-new" => {
            s.demo_open("wifi:other", None);
            s.fields.ssid.set_text("Home-5G");
            s.hidden_new = name == "network-hidden-new";
        }
        "identify" => s.demo_identify = true,
        "bt-pairing" => s.pair = Some(demo_pair("px", "Pixel 8 Pro", &[(PairKind::ConfirmOnly, "")], 0)),
        "bt-pair-compare" => s.pair = Some(demo_pair("px", "Pixel 8 Pro", &[(PairKind::ConfirmPinMatch, "482915")], 9_000)),
        "bt-pair-compare-late" => s.pair = Some(demo_pair("px", "Pixel 8 Pro", &[(PairKind::ConfirmPinMatch, "482915")], 24_000)),
        "bt-pair-long-name" => s.pair = Some(demo_pair("px", "Alex\u{2019}s Pixel 8 Pro (work phone, second SIM, do not disturb)", &[(PairKind::ConfirmPinMatch, "482915")], 9_000)),
        "bt-pair-display" => s.pair = Some(demo_pair("mxk", "MX Keys", &[(PairKind::DisplayPin, "123456")], 6_000)),
        "bt-pair-pin" => s.pair = Some(demo_pair("jvc", "JVC Car Audio", &[(PairKind::ProvidePin, "")], 4_000)),
        "bt-pair-pin-wrong" => {
            let mut d = demo_pair("jvc", "JVC Car Audio", &[(PairKind::ProvidePin, "")], 0);
            d.primary("0000", winrust_ui::anim::now_ms());
            d.result(PairOutcome::AuthFailed, "AuthenticationFailure", winrust_ui::anim::now_ms());
            s.fields.pin.set_text("0000");
            s.fields.pin.select_all();
            s.pair = Some(d);
        }
        "bt-pair-connecting" => {
            let mut d = demo_pair("jbl", "JBL Flip 6", &[(PairKind::ConfirmPinMatch, "739204")], 0);
            d.primary("", winrust_ui::anim::now_ms());
            s.pair = Some(d);
        }
        "bt-pair-connected" => {
            let mut d = demo_pair("px", "Pixel 8 Pro", &[(PairKind::ConfirmPinMatch, "482915")], 0);
            d.primary("", winrust_ui::anim::now_ms());
            d.result(PairOutcome::Paired, "Paired", winrust_ui::anim::now_ms());
            s.pair = Some(d);
        }
        "bt-pair-failed" | "bt-pair-timeout" | "bt-pair-other" => {
            let mut d = demo_pair("px", "Pixel 8 Pro", &[(PairKind::ConfirmPinMatch, "482915")], 0);
            d.primary("", winrust_ui::anim::now_ms());
            let (o, st) = match name {
                "bt-pair-failed" => (PairOutcome::Declined, "ConnectionRejected"),
                "bt-pair-timeout" => (PairOutcome::TimedOut, "AuthenticationTimeout"),
                _ => (PairOutcome::Other, "HardwareFailure"),
            };
            d.result(o, st, winrust_ui::anim::now_ms());
            s.pair = Some(d);
        }
        "bt-pair-cancelled" => s.pair_note = Some(("px".into(), Left::Cancelled)),
        "bt-pair-unsupported" => s.pair_note = Some(("jvc".into(), Left::Unsupported)),
        "bt-pair-row-failed" => s.pair_note = Some(("px".into(), Left::Failed(Fail::TimedOut))),
        "live-volume-list" => s.demo_clicks.extend(s.flat_of(|l| l.key == "live-Volume").map(|f| crate::app::row_id(f, crate::app::P_CTL))),
        "live-we-displays" => s.demo_clicks.push(crate::app::ID_FIRST_SELECT),
        "live-we-silent" => s.demo_clicks.extend(s.flat_of(|l| l.key == "live-engine").map(|f| crate::app::row_id(f, crate::app::P_CTL))),
        "dropdown" => s.demo_clicks.push(crate::app::ID_FIRST_SELECT), // the Resolution line
        "apps-search" => s.demo_app_search("micro"),
        "apps-none" => s.demo_app_search("photoshop"),
        "notify-open" => s.demo_open("na:telegram", None),
        "defaults-lookup" => s.demo_app_search(".webp"),
        "wu-available-optional" => crate::wupage::set_optional(true),
        "wu-restart-schedule" => crate::wupage::set_chips(true),
        "wu-failed" => crate::wupage::set_details(true),
        "wu-history" => crate::wupage::set_history_all(true),
        "wu-restart-dialog" => s.demo_restart_dialog(),
        "wu-license" => {
            crate::wupage::set_optional(true);
            crate::wupage::toggle("nv", true);
            s.demo_terms();
        }
        "defaults-none" => s.demo_app_search(".xyz"),
        "theme-undo" | "undo" => s.reset(&mut winrust_ui::frame::Cx::default()),
        "excl-dup" => s.demo_excl_name("node_modules"), // the line is there already: the error stands under the field
        "excl-empty-name" => s.demo_excl_name(""),
        // the board's Dragging: the terminal's row picked up, on its way to over the recording
        "barmenu-drag" => s.bar_drag = Some(crate::app::BarDrag { from: 5, grab: 20.0, start: (0.0, 0.0), at: (400.0, 560.0), moved: true }),
        "menu-saved" => s.menu_dirty = true,
        "menu-search" => {
            crate::menupage::set_tab(menu::Target::Folder);
            s.demo_app_search("git");
        }
        "privacy-camera-off" => crate::more::set_pv_tab(Cap::Cam),
        // the states of the threat history are at the end of the page
        "security-restore-confirm" => {
            s.demo_arm("lg:t1");
            s.reveal = Some("lg:t1".into());
        }
        "security-restoring" | "security-restored" => s.reveal = Some("lg:t1".into()),
        "security-log-loading" => s.reveal = Some("lg:l".into()),
        "display-night-limited" => s.reveal = Some("night-strength".into()),
        "security-log-empty" => s.reveal = Some("lg:0".into()),
        "security-log-error" => s.reveal = Some("lg:e".into()),
        "privacy-location" => crate::more::set_pv_tab(Cap::Loc),
        "keys-record" => s.demo_key(Act::Desktop, None),
        "keys-refused" => s.demo_key(Act::Desktop, Some(crate::keyspage::no_text(keys::No::Lock, keys::WIN | 0x4C))),
        "keys-taken" => s.demo_key(Act::Desktop, Some(crate::keyspage::taken_text(keys::WIN | 0x45, Act::Files))),
        "keys-reset-all" => s.demo_arm(crate::keyspage::RESET_ALL),
        "keys-reset-taken" => {
            s.rec_err = Some((Act::Files, crate::keyspage::default_taken_text(keys::WIN | 0x45, Act::Disk)));
            s.reveal = Some("sc:files".into());
        }
        "keys-win-i" | "keys-rows-end" => s.reveal = Some("sc:win-i".into()),
        "keys-search" => s.demo_app_search("win + shift"),
        "keys-none" => s.demo_app_search("zzzq"),
        "search" => s.demo_search("net"),
        "search-page" => s.demo_search("blue"),
        "search-none" => s.demo_search("zzzq"),
        _ => {}
    }
    s.reread();
    (s, d)
}

/// A pairing dialog brought to the stage the requests `asked` lead to, `ago` milliseconds after that stage began (the ring shows it).
fn demo_pair(id: &str, name: &str, asked: &[(PairKind, &str)], ago: u64) -> Dialog {
    let now = winrust_ui::anim::now_ms();
    let mut d = Dialog::new(id, name, 1, now);
    for (kind, pin) in asked {
        d.request(*kind, pin, now);
    }
    d.since = now.saturating_sub(ago);
    d
}

/// The window of `state` as a boxed [`App`] (what `--render`, `--bench` and `--selftest` take).
pub fn app(state: &str) -> Box<dyn App> {
    Box::new(settings(state).0)
}

// ---------------------------------------------------------------------------------------------------------------------
// the command line

/// `--render`, `--render-all`, `--bench` and `--selftest`: on the demo source, with the language file of a folder of our own (so the
/// renders are in English, and nothing is written to the real `%ProgramData%\WinRust`). Some(exit code) when one of them was asked.
pub fn cli(args: &[String]) -> Option<i32> {
    let has = |f: &str| args.iter().any(|a| a == f);
    if !(has("--render") || has("--render-all") || has("--bench") || has("--selftest")) {
        return None;
    }
    let dir = std::env::temp_dir().join("winrust-settings-demo");
    let _ = std::fs::create_dir_all(dir.join("WinRust"));
    let lang = args.iter().find_map(|a| a.strip_prefix("lang=")).unwrap_or("en");
    let _ = std::fs::write(dir.join("WinRust").join("lang.txt"), lang);
    // SAFETY: before any other thread exists and before the language is first read.
    unsafe { std::env::set_var("ProgramData", &dir) };
    set_os(Rc::new(Demo::new()));
    if let Some(i) = args.iter().position(|a| a == "--bench")
        && args.get(i + 1).map(String::as_str) == Some("pages")
    {
        return Some(bench_pages(has("light")));
    }
    if let Some(i) = args.iter().position(|a| a == "--selftest")
        && args.get(i + 1).map(String::as_str) == Some("identify")
    {
        return Some(crate::identify::selftest());
    }
    winrust_ui::render::cli(args, app, &STATES)
}

// ---------------------------------------------------------------------------------------------------------------------
// `--bench pages`

fn stats(v: &mut [f64]) -> (f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    v.sort_by(f64::total_cmp);
    (v.iter().sum::<f64>() / v.len() as f64, v[(v.len() * 95).div_ceil(100) - 1], v[v.len() - 1])
}

/// What a page switch and a hover cost: the window drawn into a DIB, no window, the demo source. CPU only (the draw and the
/// copy out of the GPU); the live window's numbers are `--bench hover` and the others of the shared benchmark.
fn bench_pages(light: bool) -> i32 {
    use std::time::Instant;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use winrust_ui::{
        core::Core,
        frame::Button,
        gfx::{Gfx, Surface},
    };
    // SAFETY: COM for WIC on this thread, once.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    winrust_common::style::set_light(light);
    let scale = 1.0;
    let (w, h) = (1000.0f32, 780.0f32);
    let Ok(mut g) = Gfx::new(scale) else { return 1 };
    let (app, _d) = settings("");
    let mut core = Core::new(Box::new(app), (w, h), scale, 0);
    let mut surf = Surface::new();
    let mut t = 1_000_000u64;
    // (ok, the draw alone, the draw and the copy out of the GPU)
    let mut frame = |core: &mut Core, g: &mut Gfx, t: u64| {
        let t0 = Instant::now();
        let mut draw = 0.0;
        let ok = g
            .paint(&mut surf, w as i32, h as i32, |c| {
                let t1 = Instant::now();
                core.draw(c, t);
                draw = t1.elapsed().as_secs_f64() * 1000.0;
            })
            .is_ok();
        (ok, draw, t0.elapsed().as_secs_f64() * 1000.0)
    };
    for _ in 0..3 {
        t += 400;
        frame(&mut core, &mut g, t);
    }
    // every page once: each section, its other tabs, and back to its first one
    let steps: Vec<winrust_ui::frame::Id> = (1..crate::sections::SECTIONS)
        .chain([0])
        .flat_map(|s| {
            let n = crate::sections::pages_of(s).len() as i32;
            [crate::app::ID_NAV + s as i32].into_iter().chain((1..n).chain([0]).map(|k| crate::app::ID_TAB + k))
        })
        .collect();
    let (mut pages, mut hovers, mut pages_all, mut hovers_all) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..12 {
        for id in &steps {
            t += 600;
            let Some((x, y)) = core.hits().get(*id).map(|h| (h.r.cx(), h.r.cy())) else { return 1 };
            core.pointer_move(x, y, t);
            core.down(Button::Left, x, y, t);
            core.up(Button::Left, x, y, t);
            core.take_host();
            let (ok, ms, all) = frame(&mut core, &mut g, t);
            if !ok {
                return 1;
            }
            pages.push(ms);
            pages_all.push(all);
            // the pointer walks down the rows: every step moves a hover
            for k in 0..20 {
                t += 8;
                core.pointer_move(500.0 + k as f32 * 5.0, 130.0 + k as f32 * 25.0, t);
                let (_, ms, all) = frame(&mut core, &mut g, t);
                hovers.push(ms);
                hovers_all.push(all);
            }
        }
    }
    // 400 programs on the Apps page, scrolled by the wheel: only the lines in view are drawn
    let (app, _d) = settings("apps-many");
    let mut core = Core::new(Box::new(app), (w, h), scale, 0);
    let (mut scrolls, mut scrolls_all) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        t += 400;
        frame(&mut core, &mut g, t);
    }
    core.pointer_move(600.0, 400.0, t);
    for k in 0..300 {
        t += 8;
        core.wheel(0.0, if (k / 100) % 2 == 0 { -0.4 } else { 0.4 }, Default::default(), t);
        let (_, ms, all) = frame(&mut core, &mut g, t);
        scrolls.push(ms);
        scrolls_all.push(all);
    }
    let (a, b, c, d) = (stats(&mut pages), stats(&mut hovers), stats(&mut pages_all), stats(&mut hovers_all));
    let (e, f) = (stats(&mut scrolls), stats(&mut scrolls_all));
    println!("ms per frame at scale {scale}, {} theme, no window (the draw alone, then with the copy of the frame out of the GPU into a DIB)", if light { "light" } else { "dark" });
    println!("scenario            |  mean    p95    max");
    println!("page switch, draw   | {:6.3} {:6.3} {:6.3}   ({} frames)", a.0, a.1, a.2, pages.len());
    println!("page switch, + copy | {:6.3} {:6.3} {:6.3}", c.0, c.1, c.2);
    println!("hover, draw         | {:6.3} {:6.3} {:6.3}   ({} frames)", b.0, b.1, b.2, hovers.len());
    println!("hover, + copy       | {:6.3} {:6.3} {:6.3}", d.0, d.1, d.2);
    println!("scroll 400, draw    | {:6.3} {:6.3} {:6.3}   ({} frames)", e.0, e.1, e.2, scrolls.len());
    println!("scroll 400, + copy  | {:6.3} {:6.3} {:6.3}", f.0, f.1, f.2);
    0
}
