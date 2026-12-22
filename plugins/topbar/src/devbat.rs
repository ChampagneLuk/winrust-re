//! topbar: the paired Bluetooth devices with their connection and charge, the devices that keep their charge to themselves (a
//! DualSense, a mouse behind a Logitech receiver, an Arctis Nova 7: after upstream #1010), and connecting or disconnecting a
//! headset (after #904).
//!
//! Everything is read on a thread that ends with the reading: the device tree and the devices' own reports are too slow for the
//! bar's thread. A reading is made when quick settings opens, every 3 s while its Bluetooth page is open, and every 30 s while
//! the bar may have to show a charge ("Device battery on the bar" is not off) and can be seen. Nothing here touches the radio or
//! looks for devices around.
use super::*;
use ui::devs::{Dev, Kind};
use windows_sys::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*},
        Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile},
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
    core::GUID,
};

const BAR_MS: u64 = 30_000;
pub(crate) const PAGE_MS: u64 = 3000;

#[derive(Default)]
struct State {
    /// A reading has come in.
    read: bool,
    paired: Vec<Dev>,
    /// What answers over HID; `true`: it is a pad on Bluetooth, which Windows lists too, without a charge.
    hid: Vec<(Dev, bool)>,
    /// The device that is being connected (true) or disconnected.
    busy: Option<(String, bool)>,
    /// What came of the last action; `true`: it failed.
    note: Option<(String, bool)>,
}

static STATE: std::sync::Mutex<State> = std::sync::Mutex::new(State { read: false, paired: Vec::new(), hid: Vec::new(), busy: None, note: None });

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

// ---------------------------------------------------------------------------------------------------------------------
// what is shown

/// The paired devices (the connected ones first, each part by name) and the others with a charge of their own.
fn lists(paired: &[Dev], hid: &[(Dev, bool)]) -> (Vec<Dev>, Vec<Dev>) {
    let (mut paired, mut other) = (paired.to_vec(), Vec::new());
    for (d, bt) in hid {
        // a DualSense on Bluetooth stands in the list already ("DualSense Wireless Controller"): the charge is its
        match paired.iter_mut().find(|p| *bt && p.connected && p.charge.is_none() && (p.name.contains("DualSense") || p.name == "Wireless Controller")) {
            Some(p) => p.charge = d.charge,
            None => other.push(d.clone()),
        }
    }
    paired.sort_by_cached_key(|d| (!d.connected, d.name.to_lowercase()));
    (paired, other)
}

/// Every device that is there and says its charge.
fn charged() -> Vec<Dev> {
    let (paired, other) = with(|s| lists(&s.paired, &s.hid));
    paired.into_iter().chain(other).filter(|d| d.connected && d.charge.is_some()).collect()
}

/// What the bar shows of them: all, the low ones or none, as the settings say.
pub(crate) fn on_bar() -> Vec<Dev> {
    use i18n::style::DeviceBattery;
    let choice = i18n::style::device_battery();
    if choice == DeviceBattery::Off { Vec::new() } else { charged().into_iter().filter(|d| choice == DeviceBattery::All || d.low()).collect() }
}

/// The charge of the device a sound endpoint is called after ("Bluetooth · battery 80%" in the list of outputs).
pub(crate) fn charge_of(name: &str) -> Option<u8> {
    charged().into_iter().find(|d| d.name == name)?.charge
}

/// What the Bluetooth page of quick settings shows.
pub(crate) fn page() -> ui::quick_popup::Bt {
    with(|s| {
        let (paired, other) = lists(&s.paired, &s.hid);
        ui::quick_popup::Bt { on: crate::quick::bluetooth() == Some(true), loaded: s.read, paired, other, busy: s.busy.clone(), note: s.note.clone() }
    })
}

/// The card over the bar's button: every device with a charge.
pub(crate) unsafe fn card_open() {
    let Some(a) = anchor(DEVBAT) else { return };
    // 14 from the button, which lies inside the bar (12 beside a side bar, whose buttons are 4 from its edge)
    let gap = if vert() { 8.0 } else { (14.0 - ((shape().thick - 40.0) / 2.0).max(0.0)).max(3.0) };
    hover_panel(DEVBAT, Box::new(ui::devs::Card::new(charged, gap, || unsafe { bt_page_toggle() })), a);
}

// ---------------------------------------------------------------------------------------------------------------------
// when it is read

/// The bar's tick, once a second: every half a minute a reading for the bar, while the settings ask for one and it can be seen.
pub(crate) unsafe fn tick() {
    thread_local!(static AT: Cell<Option<u64>> = const { Cell::new(None) });
    if i18n::style::device_battery() == i18n::style::DeviceBattery::Off {
        return AT.set(None); // switched on again it is read at once
    }
    let now = now_ms();
    if AT.get().is_none_or(|at| now.saturating_sub(at) >= BAR_MS) && !bars::main_bar().is_some_and(|b| b.fs.get()) {
        AT.set(Some(now));
        refresh(true);
    }
}

/// Reads the devices again behind the bar, one reading at a time. `hid`: the ones that have to be asked themselves too, which may
/// take seconds.
pub(crate) fn refresh(hid: bool) {
    static READING: AtomicBool = AtomicBool::new(false);
    if READING.swap(true, Relaxed) {
        return;
    }
    /// Lets the next reading start, however this one ended.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            READING.store(false, Relaxed);
        }
    }
    thread::spawn(move || {
        let done = Done;
        read_paired();
        if hid {
            // SAFETY: reads through handles of its own; see `Hid`.
            let found = unsafe { hid_devices() };
            with(|s| s.hid = found);
        }
        drop(done);
        ui::panel::refresh();
    });
}

/// Forgets what came of the last action (the page was opened, the list is read anew).
pub(crate) fn clear_note() {
    with(|s| s.note = None);
}

fn read_paired() {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoUninitialize};
    // SAFETY: COM for the audio endpoints on this thread, ended when they are read.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    // SAFETY: the set is this thread's own.
    let nodes = unsafe { ["BTHENUM", "BTHLE"].into_iter().flat_map(|e| nodes_of(e)).collect::<Vec<_>>() };
    let audio = if nodes.iter().any(|n| n.device) { audio_containers() } else { Vec::new() }; // no paired device: nothing to match
    let paired = devices(nodes, &audio);
    if com {
        // SAFETY: pairs the call above.
        unsafe { CoUninitialize() };
    }
    with(|s| (s.paired, s.read) = (paired, true));
    ui::panel::refresh();
}

// ---------------------------------------------------------------------------------------------------------------------
// Windows' device tree

/// DEVPKEY_Bluetooth_Battery: what Windows' own list shows as a device's charge.
const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
/// A paired device's node stays "present" while the device is off: this says whether it is connected.
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };
/// DEVPKEY_Bluetooth_ClassOfDevice.
const CLASS: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x2bd67d8b_8beb_48d5_87e0_6cda3428040a), pid: 10 };

/// A node of the device tree under one of the Bluetooth enumerators: a device (`BTHENUM\DEV_..`) or one of its services.
#[derive(Clone, Debug, Default)]
struct Node {
    device: bool,
    name: String,
    /// Windows' container of the physical device: its services and its sound endpoints carry the same one.
    container: Option<u128>,
    connected: Option<bool>,
    class: u32,
    level: Option<u8>,
}

unsafe fn nodes_of(enumerator: &str) -> Vec<Node> {
    let mut out = Vec::new();
    let set = SetupDiGetClassDevsW(null(), wide(enumerator).as_ptr(), null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT);
    if set as isize == -1 {
        return out;
    }
    let mut info: SP_DEVINFO_DATA = zeroed();
    info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
    let mut i = 0;
    while SetupDiEnumDeviceInfo(set, i, &mut info) != 0 {
        i += 1;
        let prop = |key: &DEVPROPKEY| {
            let (mut ty, mut n, mut buf) = (0u32, 0u32, [0u8; 512]);
            (SetupDiGetDevicePropertyW(set, &info, key, &mut ty, buf.as_mut_ptr(), buf.len() as u32, &mut n, 0) != 0).then(|| buf[..(n as usize).min(buf.len())].to_vec())
        };
        let text = |b: Vec<u8>| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect::<Vec<_>>());
        out.push(Node {
            device: prop(&DEVPKEY_Device_InstanceId).map(text).is_some_and(|id| id.split('\\').nth(1).is_some_and(|s| s.to_ascii_uppercase().starts_with("DEV_"))),
            name: prop(&DEVPKEY_Device_FriendlyName).map(text).unwrap_or_default(),
            container: prop(&DEVPKEY_Device_ContainerId).and_then(|b| b.first_chunk().copied()).map(guid_of),
            connected: prop(&CONNECTED).and_then(|b| b.first().copied()).map(|b| b != 0),
            class: prop(&CLASS).and_then(|b| b.first_chunk().copied()).map_or(0, u32::from_le_bytes),
            level: prop(&BATTERY).and_then(|b| b.first().copied()).filter(|&l| l <= 100),
        });
    }
    SetupDiDestroyDeviceInfoList(set);
    out
}

/// A GUID as the property holds it in memory (its first three parts little-endian), as the number its text spells.
fn guid_of(b: [u8; 16]) -> u128 {
    let mut v = b;
    v[..4].reverse();
    v[4..6].reverse();
    v[6..8].reverse();
    u128::from_be_bytes(v)
}

/// The paired devices out of the nodes: a device on both the classic radio and Low Energy has a node on each and is one; its
/// charge may stand on a service of it (a headset keeps it on its hands-free node). `audio`: the containers of the sound endpoints.
fn devices(nodes: Vec<Node>, audio: &[u128]) -> Vec<Dev> {
    let mut out: Vec<(Option<u128>, Dev)> = Vec::new();
    for n in nodes.iter().filter(|n| n.device && !n.name.trim().is_empty()) {
        let known = out.iter().position(|(c, d)| if n.container.is_some() { *c == n.container } else { d.name == n.name });
        let i = known.unwrap_or_else(|| {
            let key = n.container.map_or_else(|| n.name.clone(), |c| format!("{c:032x}"));
            out.push((n.container, Dev { key, name: n.name.clone(), kind: kind_of(n.class, &n.name), connected: false, audio: n.container.is_some_and(|c| audio.contains(&c)), charge: None }));
            out.len() - 1
        });
        out[i].1.connected |= n.connected == Some(true);
        if out[i].1.kind == Kind::Other {
            out[i].1.kind = kind_of(n.class, &n.name);
        }
    }
    for (c, d) in out.iter_mut().filter(|d| d.1.connected) {
        // by the container; a node without one by its name ("WH-1000XM5 Hands-Free AG")
        d.charge = nodes.iter().filter(|n| if c.is_some() && n.container.is_some() { n.container == *c } else { n.name.strip_prefix(&d.name).is_some_and(|r| r.is_empty() || r.starts_with(" Hands-Free")) }).find_map(|n| n.level);
    }
    out.into_iter().map(|d| d.1).collect()
}

/// What a device is, by its Bluetooth class, else by its name (Low Energy has no class).
fn kind_of(class: u32, name: &str) -> Kind {
    let (major, minor) = ((class >> 8) & 0x1f, (class >> 2) & 0x3f);
    match (major, minor & 0x30, minor & 0x0f) {
        (4, ..) => return if crate::audio::bt_kind(class) == Some(ui::quick_popup::Kind::Speakers) { Kind::Speaker } else { Kind::Headphones },
        (5, 0x20, _) => return Kind::Mouse,
        (5, 0x10 | 0x30, _) => return Kind::Keyboard,
        (5, _, 1 | 2) => return Kind::Pad,
        _ => {}
    }
    let n = name.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["mouse", "мышь", "mx master", "mx anywhere", "trackball"]) {
        Kind::Mouse
    } else if has(&["keyboard", "клавиатура", "keychron", "mx keys"]) {
        Kind::Keyboard
    } else if has(&["controller", "gamepad", "dualsense", "xbox"]) {
        Kind::Pad
    } else if has(&["headphone", "headset", "buds", "airpods", "wh-1000", "wf-1000"]) {
        Kind::Headphones
    } else {
        Kind::Other
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// connecting and disconnecting a headset

/// The container of an audio endpoint.
///
/// # Safety
/// COM is initialized on this thread.
unsafe fn container_of(end: &windows::Win32::Media::Audio::IMMDevice) -> Option<u128> {
    use windows::Win32::{Foundation::PROPERTYKEY, System::Com::STGM_READ};
    // PKEY_Device_ContainerId
    let key = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
    let text = end.OpenPropertyStore(STGM_READ).ok()?.GetValue(&key).ok()?.to_string();
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten()
}

/// Every audio endpoint, unplugged ones too (a headset that is off has them).
unsafe fn endpoints() -> windows::core::Result<Vec<windows::Win32::Media::Audio::IMMDevice>> {
    use windows::Win32::Media::Audio::{DEVICE_STATE, DEVICE_STATEMASK_ALL, eAll};
    let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let ends = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
    Ok((0..ends.GetCount()?).filter_map(|i| ends.Item(i).ok()).collect())
}

fn audio_containers() -> Vec<u128> {
    // SAFETY: COM objects made and used on this thread.
    unsafe { endpoints().unwrap_or_default().iter().filter_map(|e| container_of(e)).collect() }
}

/// Asks the Bluetooth audio driver to connect or disconnect the device of `container`, as a click in Windows' own list does:
/// every audio endpoint of it leads to a driver filter that takes KSPROPERTY_ONESHOT_RECONNECT or _DISCONNECT. True when one took it.
unsafe fn audio_link(container: u128, connect: bool) -> bool {
    use windows::Win32::{
        Media::{Audio::*, KernelStreaming::*},
        System::Com::CoTaskMemFree,
    };
    let mut taken = false;
    for end in endpoints().unwrap_or_default().iter().filter(|e| container_of(e) == Some(container)) {
        let one = (|| -> windows::core::Result<()> {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let topology: IDeviceTopology = end.Activate(CLSCTX_ALL, None)?;
            let filter: IPart = topology.GetConnector(0)?.GetConnectedTo()?.cast()?;
            let id = filter.GetTopologyObject()?.GetDeviceId()?;
            let driver = all.GetDevice(id);
            CoTaskMemFree(Some(id.0 as _));
            let control: IKsControl = driver?.Activate(CLSCTX_ALL, None)?;
            let mut property = KSIDENTIFIER::default();
            property.Anonymous.Anonymous = KSIDENTIFIER_0_0 {
                Set: windows::core::GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d), // KSPROPSETID_BtAudio
                Id: u32::from(!connect),
                Flags: 1, // KSPROPERTY_TYPE_GET
            };
            let mut got = 0;
            control.KsProperty(&property, size_of::<KSIDENTIFIER>() as u32, null_mut(), 0, &mut got)
        })();
        taken |= one.is_ok();
    }
    taken
}

/// A click on device `key` of the page: a headset connects or disconnects; anything else connects by itself, and the page says so.
pub(crate) fn pick(key: &str) {
    let dev = with(|s| {
        let d = s.paired.iter().find(|d| d.key == key).cloned()?;
        if s.busy.is_some() {
            return None;
        }
        if !d.audio {
            if !d.connected {
                s.note = Some((tf!("«{}» подключается сам, когда включён", "“{}” connects by itself when it is on", ja: "「{}」は電源が入ると自動で接続します", pt: "“{}” conecta sozinho quando está ligado", zh: "“{}”开启后会自动连接", d.name), false));
            }
            return None;
        }
        (s.busy, s.note) = (Some((d.key.clone(), !d.connected)), None);
        Some(d)
    });
    let Some(dev) = dev else { return };
    thread::spawn(move || {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoUninitialize};
        let on = !dev.connected;
        // SAFETY: COM on this thread for the calls below, ended after them.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let taken = u128::from_str_radix(&dev.key, 16).is_ok_and(|c| unsafe { audio_link(c, on) });
        // the link takes a moment; a device that is off or away is given up after ten seconds
        let done = taken
            && (0..12).any(|_| {
                thread::sleep(std::time::Duration::from_millis(800));
                read_paired();
                with(|s| s.paired.iter().any(|d| d.key == dev.key && d.connected == on))
            });
        if com {
            // SAFETY: pairs the call above.
            unsafe { CoUninitialize() };
        }
        with(|s| {
            s.busy = None;
            if !done {
                s.note = Some((
                    if on {
                        tf!("Не удалось подключить «{}»", "Could not connect “{}”", ja: "「{}」に接続できませんでした", pt: "Não foi possível conectar “{}”", zh: "无法连接“{}”", dev.name)
                    } else {
                        tf!("Не удалось отключить «{}»", "Could not disconnect “{}”", ja: "「{}」を切断できませんでした", pt: "Não foi possível desconectar “{}”", zh: "无法断开“{}”", dev.name)
                    },
                    true,
                ));
            }
        });
        qs::read_audio_soon(); // the sound went to it, or back
        ui::panel::refresh();
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// the devices that keep their charge to themselves (after upstream #1010)

/// The HID interfaces present: (lower-case path for matching, NUL-terminated path to open).
unsafe fn hid_paths() -> Vec<(String, Vec<u16>)> {
    let mut g: GUID = zeroed();
    HidD_GetHidGuid(&mut g);
    let mut len = 0u32;
    if CM_Get_Device_Interface_List_SizeW(&mut len, &g, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize];
    if CM_Get_Device_Interface_ListW(&g, null(), buf.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
        return Vec::new();
    }
    buf.split(|&c| c == 0).filter(|p| !p.is_empty()).map(|p| (String::from_utf16_lossy(p).to_lowercase(), p.iter().copied().chain([0]).collect())).collect()
}

/// A HID collection opened for overlapped I/O: every read and write gives up after 1.5 s, so a device that does not answer
/// (asleep, out of range) cannot hold up the reading. A mouse behind a Logitech receiver takes up to 0.8 s.
struct Hid(HANDLE);

impl Hid {
    unsafe fn open(path: &[u16]) -> Option<Hid> {
        let h = CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, null_mut());
        (h != INVALID_HANDLE_VALUE).then_some(Hid(h))
    }

    unsafe fn write(&self, b: &[u8]) -> bool {
        self.io(b.as_ptr().cast_mut(), b.len(), true).is_some()
    }

    unsafe fn read(&self, b: &mut [u8]) -> Option<usize> {
        self.io(b.as_mut_ptr(), b.len(), false)
    }

    unsafe fn io(&self, p: *mut u8, n: usize, write: bool) -> Option<usize> {
        let mut ov: OVERLAPPED = zeroed();
        ov.hEvent = CreateEventW(null(), 1, 0, null());
        if ov.hEvent.is_null() {
            return None;
        }
        let ok = if write { WriteFile(self.0, p, n as u32, null_mut(), &mut ov) } else { ReadFile(self.0, p, n as u32, null_mut(), &mut ov) };
        if ok == 0 && GetLastError() != ERROR_IO_PENDING {
            CloseHandle(ov.hEvent);
            return None; // refused at once: nothing is on its way, and a wait for it would never end
        }
        let mut got = 0u32;
        let done = WaitForSingleObject(ov.hEvent, 1500) == WAIT_OBJECT_0 && GetOverlappedResult(self.0, &ov, &mut got, 0) != 0;
        if !done {
            CancelIoEx(self.0, &ov);
            GetOverlappedResult(self.0, &ov, &mut got, 1); // the buffer must outlive the cancelled request
        }
        CloseHandle(ov.hEvent);
        done.then_some(got as usize)
    }
}

impl Drop for Hid {
    fn drop(&mut self) {
        // SAFETY: the handle is this value's own and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

unsafe fn hid_devices() -> Vec<(Dev, bool)> {
    let paths = hid_paths();
    let mut out: Vec<(Dev, bool)> = Vec::new();
    let mut add = |name: String, kind, pct: u8, bt| out.push((Dev { key: name.clone(), name, kind, connected: true, audio: false, charge: Some(pct) }, bt));
    for (s, path) in &paths {
        if let Some((edge, bt)) = dualsense_path(s)
            && let Some(pct) = Hid::open(path).and_then(|h| read_dualsense(&h, bt, |h, r| _ = HidD_GetFeature(h.0, r.as_mut_ptr().cast(), 41)))
        {
            add(if edge { "DualSense Edge" } else { "DualSense" }.into(), Kind::Pad, pct, bt);
        }
        // the receiver's HID++ pair: short reports (0x10) go out on Col01, the long answers (0x11) come back on Col02
        if s.contains("vid_046d") && s.contains("&mi_02&col01") {
            let long = paths.iter().find(|(l, _)| hidpp_pair(s, l));
            if let (Some(short), Some(long)) = (Hid::open(path), long.and_then(|(_, l)| Hid::open(l))) {
                // ponytail: device slots 1 and 2 only (a mouse, a keyboard); a Unifying receiver with more is rare
                for (name, kind, pct) in (1..=2).filter_map(|dev| logitech(&short, &long, dev)) {
                    add(name, kind, pct, false);
                }
            }
        }
        // ponytail: only the Arctis Nova 7 Gen 2 (1038:227E) is known to upstream; other models answer other commands
        if s.contains("vid_1038&pid_227e&mi_03")
            && let Some(pct) = Hid::open(path).and_then(|h| read_arctis(&h))
        {
            add("Arctis Nova 7".into(), Kind::Headphones, pct, false);
        }
    }
    out
}

/// Whether the interface is a DualSense's (054C:0CE6, the Edge 054C:0DF2), and then (it is an Edge, it is on Bluetooth).
fn dualsense_path(s: &str) -> Option<(bool, bool)> {
    if !s.contains("054c") {
        return None;
    }
    let pid = |p: &str| [format!("pid_{p}"), format!("pid&{p}")].iter().position(|x| s.contains(x)).map(|i| i == 1);
    pid("0df2").map(|bt| (true, bt)).or_else(|| pid("0ce6").map(|bt| (false, bt)))
}

/// `long` is the Col02 sibling of the Col01 interface `short` (same device instance, next collection).
fn hidpp_pair(short: &str, long: &str) -> bool {
    let inst = |p: &str| p.split('#').nth(2).map(|i| i[..i.len().saturating_sub(4)].to_string());
    long.replace("&col02", "&col01").split('#').nth(1) == short.split('#').nth(1) && inst(long) == inst(short) && long.contains("&col02")
}

/// `feature` asks the pad for a feature report: its calibration (0x05) on the cable, as before. Over Bluetooth nothing is asked:
/// that request switches the pad from its short report 0x01 (no battery) to the full 0x31, and DirectInput games cannot read the
/// pad then until it is switched off and on. The level is there only when a game or Steam has switched it already.
unsafe fn read_dualsense(h: &Hid, bt: bool, feature: impl FnOnce(&Hid, &mut [u8])) -> Option<u8> {
    let mut r = [0u8; 128];
    if !bt {
        r[0] = 0x05;
        feature(h, &mut r);
    }
    for _ in 0..30 {
        let n = h.read(&mut r)?;
        if let Some(p) = dualsense_level(&r[..n], bt) {
            return Some(p);
        }
        if bt && r[0] == 0x01 {
            break; // the short mode: no report of this pad has a level
        }
    }
    None
}

/// The level in a DualSense input report: USB 0x01 (64 bytes) or Bluetooth 0x31; low nibble 0..10, high nibble 2 = full. Windows
/// pads a short report to the longest one's length, so over Bluetooth a long 0x01 says nothing either.
fn dualsense_level(r: &[u8], bt: bool) -> Option<u8> {
    let b = match (r.first(), r.len()) {
        (Some(0x31), n) if n > 54 => r[54],
        (Some(0x01), n) if !bt && n >= 64 => r[53],
        _ => return None,
    };
    Some(if b >> 4 == 2 { 100 } else { ((b & 0x0f) * 10 + 5).min(100) })
}

/// One HID++ 2.0 request to device slot `dev` of a receiver and its answer (feature `feat`, function `func`).
unsafe fn hidpp(short: &Hid, long: &Hid, dev: u8, feat: u8, func: u8, params: [u8; 3]) -> Option<[u8; 20]> {
    const SW: u8 = 0x0a; // our software id, to tell our answers from G HUB's
    let id = func << 4 | SW;
    if !short.write(&[0x10, dev, feat, id, params[0], params[1], params[2]]) {
        return None;
    }
    let mut r = [0u8; 20];
    for _ in 0..8 {
        // other software and the device's own notices share the channel
        let n = long.read(&mut r)?;
        if n >= 5 && r[..4] == [0x11, dev, feat, id] {
            return Some(r);
        }
    }
    None
}

/// A Logitech device behind a receiver: its name (0x0005), what it is and its Unified Battery (0x1004) level.
/// ponytail: devices with only the older Battery Voltage feature (0x1001) are not read; add its voltage curve if one shows up
unsafe fn logitech(short: &Hid, long: &Hid, dev: u8) -> Option<(String, Kind, u8)> {
    let feature = |id: u16| hidpp(short, long, dev, 0, 0, [(id >> 8) as u8, id as u8, 0]).map(|r| r[4]).filter(|&i| i != 0);
    let bat = feature(0x1004)?;
    let pct = hidpp(short, long, dev, bat, 1, [0; 3])?[4].min(100);
    let info = feature(0x0005); // DeviceNameType
    let name = info.and_then(|f| {
        let len = hidpp(short, long, dev, f, 0, [0; 3])?[4] as usize;
        let mut b = Vec::new();
        while b.len() < len {
            b.extend_from_slice(&hidpp(short, long, dev, f, 1, [b.len() as u8, 0, 0])?[4..20]);
        }
        b.truncate(len);
        Some(String::from_utf8_lossy(&b).trim().to_string())
    });
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Logitech".into());
    // getDeviceType: 0 keyboard, 2 number pad, 3 mouse, 4 trackpad, 5 trackball, 8 headset, 11 / 12 joystick / gamepad
    let kind = match info.and_then(|f| hidpp(short, long, dev, f, 2, [0; 3])).map(|r| r[4]) {
        Some(0 | 2) => Kind::Keyboard,
        Some(3..=5) => Kind::Mouse,
        Some(8) => Kind::Headphones,
        Some(11 | 12) => Kind::Pad,
        _ => kind_of(0, &name),
    };
    Some((name, kind, pct))
}

unsafe fn read_arctis(h: &Hid) -> Option<u8> {
    let mut r = [0u8; 65];
    r[1] = 0xb0;
    if !h.write(&r) {
        return None;
    }
    for _ in 0..4 {
        let n = h.read(&mut r)?;
        if let Some(p) = arctis_level(&r[..n]) {
            return Some(p);
        }
    }
    None
}

/// The answer to 0xb0: `00 b0 <state> <percent>`; state 0 = the headset is off (the dongle still answers).
fn arctis_level(r: &[u8]) -> Option<u8> {
    match r {
        [0, 0xb0, state, pct, ..] if *state != 0 && *pct <= 100 => Some(*pct),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(device: bool, name: &str, container: u128, connected: bool, class: u32, level: Option<u8>) -> Node {
        Node { device, name: name.into(), container: Some(container), connected: Some(connected), class, level }
    }

    #[test]
    fn a_device_is_put_together_from_its_nodes_by_its_container() {
        let nodes = vec![
            node(true, "WH-1000XM5", 1, true, 0x240404, None),
            node(false, "WH-1000XM5 Hands-Free AG", 1, true, 0, Some(80)),
            node(true, "WH-1000XM5", 1, false, 0, None), // its Low Energy side is quiet
            node(true, "MX Master 3S", 2, true, 0, Some(12)),
            node(true, "JBL Flip 6", 3, false, 0x240414, Some(40)), // off: the charge of last time says nothing
            node(true, " ", 4, true, 0, None),
            node(false, "Service Discovery Service", 5, true, 0, None),
        ];
        let d = devices(nodes, &[1, 3]);
        let view: Vec<_> = d.iter().map(|d| (d.name.as_str(), d.kind, d.connected, d.audio, d.charge)).collect();
        assert_eq!(view, [("WH-1000XM5", Kind::Headphones, true, true, Some(80)), ("MX Master 3S", Kind::Mouse, true, false, Some(12)), ("JBL Flip 6", Kind::Speaker, false, true, None)]);
        assert_eq!(u128::from_str_radix(&d[0].key, 16), Ok(1), "the key is the container: the driver is asked by it");
        // no container at all: by the name, and "Buds" is not "Buds Pro"
        let bare = |device, name: &str, level| Node { container: None, ..node(device, name, 0, true, 0, level) };
        let d = devices(vec![bare(true, "Buds", None), bare(true, "Buds Pro", Some(30)), bare(false, "Buds Hands-Free AG", Some(55))], &[]);
        assert_eq!(d.iter().map(|d| d.charge).collect::<Vec<_>>(), [Some(55), Some(30)]);
    }

    #[test]
    fn a_container_is_the_same_number_from_the_device_tree_and_from_the_sound_endpoint() {
        // {00112233-4455-6677-8899-aabbccddeeff} in memory
        let b = [0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];
        assert_eq!(guid_of(b), 0x00112233_4455_6677_8899_aabbccddeeff);
    }

    #[test]
    fn a_kind_comes_from_the_class_and_then_from_the_name() {
        assert_eq!([0x2508, 0x0580, 0x0540, 0x240404, 0x240414].map(|c| kind_of(c, "x")), [Kind::Pad, Kind::Mouse, Kind::Keyboard, Kind::Headphones, Kind::Speaker]);
        assert_eq!(["MX Master 3S", "Keychron K3", "Xbox Wireless Controller", "Galaxy Buds2 Pro", "Pixel 9"].map(|n| kind_of(0, n)), [Kind::Mouse, Kind::Keyboard, Kind::Pad, Kind::Headphones, Kind::Other]);
    }

    #[test]
    fn a_pad_on_bluetooth_is_listed_once_and_a_device_on_a_dongle_among_the_others() {
        let dev = |name: &str, kind, connected, charge| Dev { key: name.into(), name: name.into(), kind, connected, audio: false, charge };
        let paired = [dev("beta", Kind::Mouse, false, None), dev("DualSense Wireless Controller", Kind::Pad, true, None), dev("Alpha", Kind::Mouse, false, None)];
        let hid = [(dev("DualSense", Kind::Pad, true, Some(45)), true), (dev("Arctis Nova 7", Kind::Headphones, true, Some(60)), false)];
        let (p, o) = lists(&paired, &hid);
        assert_eq!(p.iter().map(|d| (d.name.as_str(), d.charge)).collect::<Vec<_>>(), [("DualSense Wireless Controller", Some(45)), ("Alpha", None), ("beta", None)]);
        assert_eq!(o.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Arctis Nova 7"]);
        // on a cable it is not in Bluetooth's list
        let (_, o) = lists(&paired, &[(hid[0].0.clone(), false)]);
        assert_eq!(o.len(), 1);
    }

    #[test]
    fn a_dualsense_says_its_level_on_the_cable_and_on_bluetooth() {
        let mut bt = [0u8; 78];
        (bt[0], bt[54]) = (0x31, 0x07);
        assert_eq!(dualsense_level(&bt, true), Some(75));
        bt[54] = 0x2a; // full
        assert_eq!(dualsense_level(&bt, true), Some(100));
        let mut usb = [0u8; 64];
        (usb[0], usb[53]) = (0x01, 0x1a); // charging, level 10
        assert_eq!(dualsense_level(&usb, false), Some(100));
        assert_eq!(dualsense_level(&[0x01; 10], true), None, "Bluetooth's short report has no battery");
        assert_eq!(dualsense_path(r"\\?\hid#vid_054c&pid_0ce6&mi_03#8&1#{4d1e55b2}"), Some((false, false)));
        assert_eq!(dualsense_path(r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0df2#9&1#{4d1e55b2}"), Some((true, true)));
        assert_eq!(dualsense_path(r"\\?\hid#vid_046d&pid_c547&mi_02&col01#c&1&0&0000#{4d1e55b2}"), None);
    }

    /// A pipe of this test's own in place of a device: its server end and a `Hid` on its client end.
    unsafe fn pipe(tag: &str) -> (HANDLE, Hid) {
        use windows_sys::Win32::{Storage::FileSystem::PIPE_ACCESS_DUPLEX, System::Pipes::CreateNamedPipeW};
        let name = wide(&format!(r"\\.\pipe\winrust-test-{tag}-{}", std::process::id()));
        let server = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, 0, 1, 4096, 4096, 0, null());
        assert!(server != INVALID_HANDLE_VALUE);
        (server, Hid::open(&name).expect("the client end"))
    }

    #[test]
    fn a_read_or_a_write_that_is_refused_at_once_is_not_waited_for() {
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || unsafe {
            let (server, hid) = pipe("gone");
            CloseHandle(server); // the device went away: every request now fails at once, none is pending
            let mut b = [0u8; 8];
            tx.send((hid.read(&mut b), hid.write(&b))).unwrap();
        });
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(10)), Ok((None, false)), "it never came back");
    }

    #[test]
    fn a_dualsense_on_bluetooth_is_only_listened_to() {
        // SAFETY: a pipe of our own stands for the pad; no device is opened and no report goes to one.
        unsafe {
            let (server, hid) = pipe("pad");
            let read = |report: &[u8], bt| {
                let (mut n, mut asked) = (0, false);
                assert!(WriteFile(server, report.as_ptr(), report.len() as u32, &mut n, null_mut()) != 0);
                (read_dualsense(&hid, bt, |_, _| asked = true), asked)
            };
            let mut full = [0u8; 78];
            (full[0], full[54]) = (0x31, 0x07);
            assert_eq!(read(&full, true), (Some(75), false), "no feature request over Bluetooth");
            let mut short = [0u8; 78]; // the short report as Windows pads it
            short[0] = 0x01;
            assert_eq!(read(&short, true), (None, false), "nothing rather than a made-up level");
            let mut usb = [0u8; 64];
            (usb[0], usb[53]) = (0x01, 0x04);
            assert_eq!(read(&usb, false), (Some(45), true), "the cable is as it was");
            CloseHandle(server);
        }
    }

    #[test]
    fn an_arctis_that_is_off_has_no_level() {
        assert_eq!(arctis_level(&[0x00, 0xb0, 0x02, 0x4f, 0x00, 0x64]), Some(79));
        assert_eq!(arctis_level(&[0x00, 0xb0, 0x00, 0x00]), None);
        assert_eq!(arctis_level(&[0x00, 0xb7, 0x4f]), None, "an answer to something else");
    }

    #[test]
    fn the_receivers_two_collections_are_found_together() {
        let col = |n: u32, inst: &str| format!(r"\\?\hid#vid_046d&pid_c547&mi_02&col0{n}#c&{inst}&0&000{}#{{4d1e55b2}}", n - 1);
        assert!(hidpp_pair(&col(1, "1eeec483"), &col(2, "1eeec483")));
        assert!(!hidpp_pair(&col(1, "1eeec483"), &col(2, "99999999")) && !hidpp_pair(&col(1, "1eeec483"), &col(1, "1eeec483")));
    }

    /// Reads this machine's paired devices, no radio and no device touched; says how many there are, without names.
    #[test]
    #[ignore = "reads the machine's own device tree"]
    fn the_machines_paired_devices_can_be_read() {
        let t = std::time::Instant::now();
        read_paired();
        let took = t.elapsed();
        with(|s| {
            let n = |f: fn(&Dev) -> bool| s.paired.iter().filter(|d| f(d)).count();
            println!("{} paired in {took:?}: {} connected, {} with sound, {} with a charge, {} of a known kind", s.paired.len(), n(|d| d.connected), n(|d| d.audio), n(|d| d.charge.is_some()), n(|d| d.kind != Kind::Other));
        });
    }
}
