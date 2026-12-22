//! Bluetooth and airplane mode through Windows.Devices.Radios / Devices.Enumeration (no admin, no Settings app): the radio switch,
//! paired devices with their connection state, pairing a nearby device (Windows' questions wait for the person: see `pair`) and
//! removing a paired one. The WinRT calls wait, so they run in a
//! thread and leave their result in `STATE`, which the window reads on its next refresh.
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};
use windows::{
    Devices::{
        Bluetooth::BluetoothDevice,
        Enumeration::{DeviceInformation, DevicePairingKinds, DevicePairingRequestedEventArgs, DevicePairingResultStatus, DeviceUnpairingResultStatus},
        Radios::{Radio, RadioKind, RadioState},
    },
    Foundation::{Deferral, IPropertyValue, TypedEventHandler},
    core::{HSTRING, Interface},
};
use windows_collections::IIterable;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dev {
    pub id: String,
    pub name: String,
    pub connected: bool,
    /// The charge Windows reports for a connected device, percent.
    pub battery: Option<u8>,
    /// It has sound endpoints, so the audio driver can be asked to let it go (a mouse or a keyboard cannot be).
    pub audio: bool,
    /// Windows' container of the physical device: its sound endpoints carry the same one.
    pub container: Option<u128>,
}

#[derive(Default, Clone)]
pub struct State {
    pub bt: Option<bool>,        // a Bluetooth radio: on or off; None without one
    pub air: Option<bool>,       // every radio is off
    pub paired: Vec<Dev>,
    pub nearby: Vec<Dev>,
    pub scanning: bool,
    pub note: String,            // the outcome of the last pairing / removal
}

static STATE: Mutex<State> = Mutex::new(State { bt: None, air: None, paired: vec![], nearby: vec![], scanning: false, note: String::new() });
static BUSY: AtomicBool = AtomicBool::new(false);
/// (kind, name, was on) of every radio when airplane mode was switched on here: leaving it turns on only those that were on.
static BEFORE_AIR: Mutex<Vec<(i32, String, bool)>> = Mutex::new(vec![]);

pub fn state() -> State {
    STATE.lock().map(|s| s.clone()).unwrap_or_default()
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.lock().ok().map(|mut s| f(&mut s))
}

fn radios() -> Vec<Radio> {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    Radio::GetRadiosAsync().and_then(|a| a.join()).map(|v| v.into_iter().collect()).unwrap_or_default()
}

/// Radio and device lists, read again in a thread (one at a time); `done` runs afterwards (to repaint).
pub fn refresh(done: impl FnOnce() + Send + 'static) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let rs = radios();
        let bt: Vec<_> = rs.iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth)).collect();
        let bt_on = (!bt.is_empty()).then(|| bt.iter().any(|r| r.State().is_ok_and(|s| s == RadioState::On)));
        let air = (!rs.is_empty()).then(|| rs.iter().all(|r| r.State().is_ok_and(|s| s != RadioState::On)));
        let mut paired = if bt_on == Some(true) { list(true) } else { vec![] };
        if paired.iter().any(|d| d.connected) {
            let (levels, ends) = (batteries(), audio_containers());
            for d in paired.iter_mut().filter(|d| d.connected) {
                d.battery = level_of(&levels, &d.name);
                d.audio = ends.iter().any(|&e| owns(d.container, e));
            }
        }
        with(|s| (s.bt, s.air, s.paired) = (bt_on, air, paired));
        BUSY.store(false, Relaxed);
        done();
    });
}

/// The property of a paired device that names its container.
const CONTAINER: &str = "System.Devices.Aep.ContainerId";

fn list(paired: bool) -> Vec<Dev> {
    let Ok(sel) = BluetoothDevice::GetDeviceSelectorFromPairingState(paired) else { return vec![] };
    let more = IIterable::<HSTRING>::from(vec![HSTRING::from(CONTAINER)]);
    let Ok(all) = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&sel, &more).and_then(|a| a.join()) else { return vec![] };
    let mut out: Vec<Dev> = all
        .into_iter()
        .filter_map(|d| {
            let (id, name) = (d.Id().ok()?.to_string(), d.Name().ok()?.to_string());
            let connected = paired && BluetoothDevice::FromIdAsync(&HSTRING::from(&id)).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()).is_ok_and(|c| c.0 == 1);
            let container = d.Properties().and_then(|p| p.Lookup(&HSTRING::from(CONTAINER))).and_then(|v| v.cast::<IPropertyValue>()).and_then(|v| v.GetGuid()).ok().map(|g| g.to_u128());
            (!name.trim().is_empty()).then_some(Dev { id, name, connected, container, ..Dev::default() })
        })
        .collect();
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// Switches every radio of that kind (`None`: all radios, which is airplane mode) and re-reads the state.
pub fn set(kind: Option<RadioKind>, on: bool, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        for r in radios().into_iter().filter(|r| kind.is_none_or(|k| r.Kind().is_ok_and(|rk| rk == k))) {
            let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
        }
        BUSY.store(false, Relaxed);
        refresh(done);
    });
}

pub fn set_bluetooth(on: bool, done: impl FnOnce() + Send + 'static) {
    set(Some(RadioKind::Bluetooth), on, done);
}

pub fn set_airplane(on: bool, done: impl FnOnce() + Send + 'static) {
    // airplane mode: everything off; back from it: Wi-Fi and Bluetooth (the radios that have a switch of their own) on again, but
    // not one that was off before (nothing is remembered when airplane mode came from elsewhere: then both go on)
    std::thread::spawn(move || {
        let key = |r: &Radio| (r.Kind().map_or(-1, |k| k.0), r.Name().map(|n| n.to_string()).unwrap_or_default());
        let rs = radios();
        if on {
            let now: Vec<_> = rs.iter().map(|r| (key(r), r.State().is_ok_and(|s| s == RadioState::On))).collect();
            // a second switch-on with everything already off must not replace what was remembered
            if now.iter().any(|(_, was_on)| *was_on) && let Ok(mut b) = BEFORE_AIR.lock() {
                *b = now.into_iter().map(|((k, n), was_on)| (k, n, was_on)).collect();
            }
        }
        let before = if on { vec![] } else { BEFORE_AIR.lock().map(|mut b| std::mem::take(&mut *b)).unwrap_or_default() };
        for r in rs {
            let kind = r.Kind().ok();
            let (k, n) = key(&r);
            let was_off = before.iter().any(|(bk, bn, was_on)| *bk == k && *bn == n && !was_on);
            if on || (matches!(kind, Some(RadioKind::WiFi | RadioKind::Bluetooth)) && !was_off) {
                let _ = r.SetStateAsync(if on { RadioState::Off } else { RadioState::On }).and_then(|a| a.join());
            }
        }
        BUSY.store(false, Relaxed);
        refresh(done);
    });
}

/// Looks for devices in range (it takes about ten seconds).
pub fn scan(done: impl FnOnce() + Send + 'static) {
    if with(|s| std::mem::replace(&mut s.scanning, true)) != Some(false) {
        return;
    }
    std::thread::spawn(move || {
        let found = list(false);
        with(|s| (s.nearby, s.scanning) = (found, false));
        done();
    });
}

/// What Windows asks of the person when it pairs a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairKind {
    /// Nothing to compare or type: pressing "Pair" was the consent.
    ConfirmOnly,
    /// A code to type on the device's own keyboard.
    DisplayPin,
    /// A code that must be the same on the device (the one request that must never be accepted unseen).
    ConfirmPinMatch,
    /// A PIN from the device's manual to type here.
    ProvidePin,
    /// A password or an address: not something this window asks for.
    Unsupported,
}

impl PairKind {
    /// What a request says it is (the flags Windows sets; the strictest one wins if it ever sends several).
    #[must_use]
    pub fn of(k: DevicePairingKinds) -> Self {
        if k.0 & DevicePairingKinds::ConfirmPinMatch.0 != 0 {
            Self::ConfirmPinMatch
        } else if k.0 & DevicePairingKinds::DisplayPin.0 != 0 {
            Self::DisplayPin
        } else if k.0 & DevicePairingKinds::ProvidePin.0 != 0 {
            Self::ProvidePin
        } else if k == DevicePairingKinds::ConfirmOnly {
            Self::ConfirmOnly
        } else {
            Self::Unsupported
        }
    }
}

/// How a pairing ended, as far as the person is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairOutcome {
    Paired,
    /// A wrong PIN when one was typed, a refusal otherwise.
    AuthFailed,
    /// The device or Windows said no.
    Declined,
    TimedOut,
    /// Cancelled (by us, or by the device).
    Cancelled,
    /// The device wants something this window does not ask for (a password, an address): Windows' own settings do.
    Unsupported,
    Other,
}

/// The outcome of a `DevicePairingResultStatus` and the status' name (shown in small print for whoever has to look it up).
#[must_use]
pub fn outcome_of(code: i32) -> (PairOutcome, &'static str) {
    use DevicePairingResultStatus as S;
    let s = S(code);
    let name = match s {
        S::Paired => "Paired",
        S::NotReadyToPair => "NotReadyToPair",
        S::NotPaired => "NotPaired",
        S::AlreadyPaired => "AlreadyPaired",
        S::ConnectionRejected => "ConnectionRejected",
        S::TooManyConnections => "TooManyConnections",
        S::HardwareFailure => "HardwareFailure",
        S::AuthenticationTimeout => "AuthenticationTimeout",
        S::AuthenticationNotAllowed => "AuthenticationNotAllowed",
        S::AuthenticationFailure => "AuthenticationFailure",
        S::NoSupportedProfiles => "NoSupportedProfiles",
        S::ProtectionLevelCouldNotBeMet => "ProtectionLevelCouldNotBeMet",
        S::AccessDenied => "AccessDenied",
        S::InvalidCeremonyData => "InvalidCeremonyData",
        S::PairingCanceled => "PairingCanceled",
        S::OperationAlreadyInProgress => "OperationAlreadyInProgress",
        S::RequiredHandlerNotRegistered => "RequiredHandlerNotRegistered",
        S::RejectedByHandler => "RejectedByHandler",
        S::RemoteDeviceHasAssociation => "RemoteDeviceHasAssociation",
        S::Failed => "Failed",
        _ => "Unknown",
    };
    let o = match s {
        S::Paired | S::AlreadyPaired => PairOutcome::Paired,
        S::AuthenticationFailure => PairOutcome::AuthFailed,
        S::ConnectionRejected | S::AuthenticationNotAllowed => PairOutcome::Declined,
        S::AuthenticationTimeout => PairOutcome::TimedOut,
        S::PairingCanceled | S::RejectedByHandler => PairOutcome::Cancelled,
        S::RequiredHandlerNotRegistered => PairOutcome::Unsupported,
        _ => PairOutcome::Other,
    };
    (o, name)
}

/// What the pairing thread tells the window, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairWhat {
    /// Windows wants an answer (the pairing waits for it); `pin` is the code to show, empty when there is none.
    Request { kind: PairKind, pin: String },
    /// The pairing is over; `status` is Windows' name for what happened.
    Result { outcome: PairOutcome, status: String },
}

/// One thing said about the pairing of `session` (the window numbers its attempts, so a late word of an abandoned one is ignored).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairEvent {
    pub session: u32,
    pub what: PairWhat,
}

/// What the pairing thread calls after it has put an event in the queue (the window then reads the queue on its own thread).
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// A request Windows is holding open for us: it waits for `Accept` until the deferral is completed.
struct Hold {
    args: DevicePairingRequestedEventArgs,
    deferral: Deferral,
    /// Which request it is, for the watchdog.
    no: u32,
}

/// The pairing that runs now (only one does).
struct Active {
    session: u32,
    /// Cancels the `PairAsync` that runs.
    cancel_op: Option<Arc<dyn Fn() + Send + Sync>>,
    hold: Option<Hold>,
    cancelled: bool,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static EVENTS: Mutex<VecDeque<PairEvent>> = Mutex::new(VecDeque::new());
static REQUESTS: AtomicU32 = AtomicU32::new(0);

/// How long a request may stay unanswered before it is let go without being accepted (the window gives up after 30 s; this is for a
/// window that is gone).
const HOLD_LIMIT: Duration = Duration::from_secs(45);

fn say(session: u32, what: PairWhat) {
    if let Ok(mut q) = EVENTS.lock() {
        q.push_back(PairEvent { session, what });
    }
}

/// What the pairing threads said since the last call.
pub fn pair_poll() -> Vec<PairEvent> {
    EVENTS.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default()
}

/// Whether a request of Windows is held for the person: not once the pairing was cancelled, and not while another waits (its code
/// is the one on show, and the answer to it must not go to a request nobody has seen).
const fn may_hold(cancelled: bool, one_waits: bool) -> bool {
    !cancelled && !one_waits
}

/// The window has closed: a pairing it cancelled gets a moment to hear of it, or Windows would go on without us and the device might
/// be paired after all.
pub fn pair_settle() {
    let running = || ACTIVE.lock().is_ok_and(|a| a.is_some());
    for _ in 0..40 {
        if !running() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Lets a request go without accepting it (Windows then treats it as refused).
fn release(h: Hold) {
    let _ = h.deferral.Complete();
}

/// The request of `session` that waits, taken out of its hold.
fn take_hold(session: u32) -> Option<Hold> {
    ACTIVE.lock().ok().and_then(|mut a| a.as_mut().filter(|a| a.session == session).and_then(|a| a.hold.take()))
}

/// Answers the request that waits: `Accept()` (with the PIN when there is one), and completes the deferral. The call goes to a thread
/// of its own because it is a COM call into Windows' broker and the caller is the window.
pub fn pair_accept(session: u32, pin: Option<String>) {
    let Some(h) = take_hold(session) else { return };
    std::thread::spawn(move || {
        let _ = match &pin {
            Some(p) => h.args.AcceptWithPin(&HSTRING::from(p.as_str())),
            None => h.args.Accept(),
        };
        release(h);
    });
}

/// Ends the pairing without accepting anything: the request that waits is let go, and a pairing that has gone on is cancelled.
pub fn pair_cancel(session: u32) {
    let (hold, op) = {
        let Ok(mut g) = ACTIVE.lock() else { return };
        let Some(a) = g.as_mut().filter(|a| a.session == session) else { return };
        a.cancelled = true;
        (a.hold.take(), a.cancel_op.clone())
    };
    std::thread::spawn(move || {
        if let Some(h) = hold {
            release(h);
        }
        if let Some(cancel) = op {
            cancel();
        }
    });
}

/// Pairs a device from `nearby`. Windows' questions come back as events (`pair_poll`) and wait, held with a deferral, for
/// `pair_accept` or `pair_cancel`: nothing is accepted here, so a code to compare is only ever accepted by a person who saw it.
pub fn pair(id: String, session: u32, notify: Notify) {
    // an attempt that is still winding down is cancelled: only one pairing runs
    let before = ACTIVE.lock().ok().and_then(|a| a.as_ref().map(|a| a.session));
    if let Some(old) = before {
        pair_cancel(old);
    }
    if let Ok(mut a) = ACTIVE.lock() {
        *a = Some(Active { session, cancel_op: None, hold: None, cancelled: false });
    }
    std::thread::spawn(move || {
        let done = notify.clone();
        let r = (|| -> windows::core::Result<(PairOutcome, String)> {
            let info = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id))?.join()?;
            let custom = info.Pairing()?.Custom()?;
            let ask = notify.clone();
            let token = custom.PairingRequested(&TypedEventHandler::new(move |_, args: windows::core::Ref<DevicePairingRequestedEventArgs>| {
                let Some(a) = args.as_ref() else { return Ok(()) };
                let kind = PairKind::of(a.PairingKind()?);
                let pin = a.Pin().map(|p| p.to_string()).unwrap_or_default();
                let deferral = a.GetDeferral()?;
                let no = REQUESTS.fetch_add(1, Relaxed) + 1;
                // one request at a time: a second one while the first waits would be what the "Codes match" of the first accepts
                let held = ACTIVE.lock().ok().is_some_and(|mut g| {
                    g.as_mut().filter(|x| x.session == session && may_hold(x.cancelled, x.hold.is_some())).is_some_and(|x| {
                        x.hold = Some(Hold { args: a.clone(), deferral: deferral.clone(), no });
                        true
                    })
                });
                if !held {
                    let _ = deferral.Complete(); // nobody is asking any more, or another code is on show: not accepted
                    return Ok(());
                }
                say(session, PairWhat::Request { kind, pin });
                ask();
                // a request nobody answers is not held for ever
                std::thread::spawn(move || {
                    std::thread::sleep(HOLD_LIMIT);
                    let late = ACTIVE.lock().ok().and_then(|mut g| g.as_mut().filter(|x| x.session == session && x.hold.as_ref().is_some_and(|h| h.no == no)).and_then(|x| x.hold.take()));
                    if let Some(h) = late {
                        release(h);
                    }
                });
                Ok(())
            }))?;
            let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::DisplayPin | DevicePairingKinds::ConfirmPinMatch | DevicePairingKinds::ProvidePin;
            let res = (|| -> windows::core::Result<(PairOutcome, &'static str)> {
                let op = custom.PairAsync(kinds)?;
                let stop = op.clone();
                let cancel: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                    let _ = stop.Cancel();
                });
                let cancelled = ACTIVE.lock().ok().is_some_and(|mut g| {
                    g.as_mut().filter(|a| a.session == session).is_some_and(|a| {
                        a.cancel_op = Some(cancel.clone());
                        a.cancelled
                    })
                });
                if cancelled {
                    cancel();
                }
                let r = op.join()?;
                Ok(outcome_of(r.Status()?.0))
            })();
            let _ = custom.RemovePairingRequested(token);
            res.map(|(o, name)| (o, name.to_string()))
        })();
        // whatever is still held (the pairing ended first) is let go, and the attempt is over
        let (hold, cancelled) = ACTIVE
            .lock()
            .ok()
            .and_then(|mut g| if g.as_ref().is_some_and(|a| a.session == session) { g.take().map(|a| (a.hold, a.cancelled)) } else { None })
            .unwrap_or((None, false));
        if let Some(h) = hold {
            release(h);
        }
        let (outcome, status) = match r {
            Ok(x) => x,
            Err(_) if cancelled => (PairOutcome::Cancelled, "PairingCanceled".to_string()),
            Err(e) => (PairOutcome::Other, format!("0x{:08X}", e.code().0)),
        };
        say(session, PairWhat::Result { outcome, status });
        done();
        BUSY.store(false, Relaxed);
        refresh(|| {});
    });
}

/// An audio endpoint is the device's when both sit in one container, Windows' own grouping of a physical device. Names cannot
/// tell: "Buds" is a part of "Buds Pro", and two devices may be called the same.
fn owns(device: Option<u128>, endpoint: Option<u128>) -> bool {
    device.is_some() && device == endpoint
}

/// The container of an audio endpoint.
///
/// # Safety
/// COM is initialized on this thread.
unsafe fn container_of(end: &windows::Win32::Media::Audio::IMMDevice) -> Option<u128> {
    use windows::{
        Win32::{Foundation::PROPERTYKEY, System::Com::STGM_READ},
        core::GUID,
    };
    // PKEY_Device_ContainerId
    let key = PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
    // SAFETY: a property store of a live endpoint, the key is read.
    let text = unsafe { end.OpenPropertyStore(STGM_READ).ok()?.GetValue(&key).ok()?.to_string() };
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten()
}

/// The container of every audio endpoint.
fn audio_containers() -> Vec<Option<u128>> {
    use windows::Win32::{Media::Audio::*, System::Com::*};
    // SAFETY: COM objects made and used on this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(all) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return vec![] };
        let Ok(ends) = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL)) else { return vec![] };
        (0..ends.GetCount().unwrap_or(0)).filter_map(|i| ends.Item(i).ok()).map(|e| container_of(&e)).collect()
    }
}

/// DEVPKEY_Bluetooth_Battery: what Windows' own list shows as a device's charge.
const BATTERY: windows_sys::Win32::Foundation::DEVPROPKEY = windows_sys::Win32::Foundation::DEVPROPKEY { fmtid: windows_sys::core::GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };

/// (the device node's name, its charge) of every present device that reports one.
fn batteries() -> Vec<(String, u8)> {
    use windows_sys::Win32::Devices::{DeviceAndDriverInstallation::*, Properties::DEVPKEY_Device_FriendlyName};
    let mut out = Vec::new();
    // SAFETY: the set is destroyed once; properties are read into a local buffer of the size given.
    unsafe {
        let set = SetupDiGetClassDevsW(std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT);
        if set as isize == -1 {
            return out;
        }
        let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
        info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
        let mut i = 0;
        while SetupDiEnumDeviceInfo(set, i, &mut info) != 0 {
            i += 1;
            let mut buf = [0u8; 512];
            let mut read = |key: &windows_sys::Win32::Foundation::DEVPROPKEY| {
                let (mut ty, mut n) = (0u32, 0u32);
                (SetupDiGetDevicePropertyW(set, &info, key, &mut ty, buf.as_mut_ptr(), buf.len() as u32, &mut n, 0) != 0).then(|| buf[..(n as usize).min(buf.len())].to_vec())
            };
            let Some(&level) = read(&BATTERY).as_ref().and_then(|b| b.first()) else { continue };
            let name: Vec<u16> = read(&DEVPKEY_Device_FriendlyName).unwrap_or_default().as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
            out.push((String::from_utf16_lossy(&name), level));
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// The charge of the device `name`: of the node of that name, else of its hands-free node (where a headset keeps it).
fn level_of(nodes: &[(String, u8)], name: &str) -> Option<u8> {
    let of = |hit: fn(&str) -> bool| nodes.iter().find(|(n, l)| *l <= 100 && n.strip_prefix(name).is_some_and(hit)).map(|n| n.1);
    of(str::is_empty).or_else(|| of(|rest| rest.starts_with(" Hands-Free")))
}

/// Asks the Bluetooth audio driver to connect or disconnect a paired headset or speaker, as a click in Windows' own list does:
/// every audio endpoint of the device leads to a driver filter that takes KSPROPERTY_ONESHOT_RECONNECT or
/// ..._DISCONNECT. Returns how many accepted; 0 for a device without audio (a mouse, a keyboard: those connect by themselves).
unsafe fn audio_link(device: Option<u128>, connect: bool) -> windows::core::Result<u32> {
    use windows::{
        Win32::{
            Media::{Audio::*, KernelStreaming::*},
            System::Com::*,
        },
        core::{GUID, Interface},
    };
    // SAFETY: COM calls on this thread; the id string Windows hands out is freed once it has been used.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let ends = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
        let mut done = 0;
        for i in 0..ends.GetCount()? {
            let one = (|| -> windows::core::Result<()> {
                let end = ends.Item(i)?;
                if !owns(device, container_of(&end)) {
                    return Err(windows::core::Error::empty());
                }
                let topology: IDeviceTopology = end.Activate(CLSCTX_ALL, None)?;
                let filter: IPart = topology.GetConnector(0)?.GetConnectedTo()?.cast()?;
                let id = filter.GetTopologyObject()?.GetDeviceId()?;
                let driver = all.GetDevice(id);
                CoTaskMemFree(Some(id.0 as _));
                let control: IKsControl = driver?.Activate(CLSCTX_ALL, None)?;
                let mut property = KSIDENTIFIER::default();
                property.Anonymous.Anonymous = KSIDENTIFIER_0_0 {
                    Set: GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d), // KSPROPSETID_BtAudio
                    Id: u32::from(!connect),                                      // KSPROPERTY_ONESHOT_RECONNECT, _DISCONNECT
                    Flags: 1,                                                     // KSPROPERTY_TYPE_GET
                };
                let mut got = 0;
                control.KsProperty(&property, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut got)
            })();
            done += u32::from(one.is_ok());
        }
        Ok(done)
    }
}

/// Connects a paired device that is in range, or lets a connected one go (a click on it in Windows' own list does the
/// same); the note says what came of it (`said` runs once it is there, `done` once the list is read again).
pub fn connect(id: String, on: bool, said: impl FnOnce() + Send + 'static, done: impl FnOnce() + Send + 'static) {
    let Some(Dev { name, container, .. }) = with(|s| s.paired.iter().find(|d| d.id == id).cloned()).flatten() else { return };
    std::thread::spawn(move || {
        // SAFETY: see `audio_link`.
        let taken = unsafe { audio_link(container, on) }.unwrap_or(0) > 0;
        let msg = match (on, taken) {
            (true, true) => tf!("Подключаю «{}»…", "Connecting \"{}\"…", ja: "「{}」に接続しています…", pt: "Conectando \"{}\"…", zh: "正在连接“{}”…", name),
            (true, false) => tf!("«{}» подключается сам, когда включён", "\"{}\" connects by itself when it is on", ja: "「{}」は電源が入っていると自動で接続されます", pt: "\"{}\" conecta sozinho quando está ligado", zh: "“{}”开启后会自行连接", name),
            (false, true) => tf!("Отключаю «{}»…", "Disconnecting \"{}\"…", ja: "「{}」を切断しています…", pt: "Desconectando \"{}\"…", zh: "正在断开“{}”…", name),
            (false, false) => tf!("Не удалось отключить «{}»", "Could not disconnect \"{}\"", ja: "「{}」を切断できませんでした", pt: "Não foi possível desconectar \"{}\"", zh: "无法断开“{}”", name),
        };
        // the link takes a moment: then the list says what it is now
        report(msg, said, || std::thread::sleep(Duration::from_secs(3)), |done| refresh(done), done);
    });
}

/// The line first; the list after Windows had a moment, and `done` when that reading is in (not when it has only begun).
fn report<D: FnOnce()>(msg: String, said: impl FnOnce(), settle: impl FnOnce(), reread: impl FnOnce(D), done: D) {
    with(|s| s.note = msg);
    said();
    settle();
    reread(done);
}

/// Removes a paired device.
pub fn unpair(id: String, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let msg = (|| -> windows::core::Result<String> {
            let info = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id))?.join()?;
            let r = info.Pairing()?.UnpairAsync()?.join()?;
            Ok(if r.Status()? == DeviceUnpairingResultStatus::Unpaired { t!("Устройство удалено", "Device removed", ja: "デバイスを削除しました", pt: "Dispositivo removido", zh: "设备已移除").into() } else { tf!("Не удалось удалить (код {})", "Could not remove (code {})", ja: "削除できませんでした (コード {})", pt: "Não foi possível remover (código {})", zh: "无法移除（代码 {}）", r.Status()?.0) })
        })()
        .unwrap_or_else(|e| tf!("Не удалось удалить: {}", "Could not remove: {}", ja: "削除できませんでした: {}", pt: "Não foi possível remover: {}", zh: "无法移除：{}", e.message()));
        with(|s| s.note = msg);
        BUSY.store(false, Relaxed);
        refresh(|| {});
        done();
    });
}

pub fn take_note() -> Option<String> {
    with(|s| std::mem::take(&mut s.note)).filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endpoint_belongs_to_the_device_of_its_container_whatever_it_is_called() {
        // "Buds" and "Buds Pro" of one person, each with its own endpoint: a part of a name would give "Buds" both
        let (buds, pro) = (Some(1), Some(2));
        let endpoints = [("Headphones (Buds Pro)", pro), ("Headphones (Buds)", buds)];
        let of = |device| endpoints.iter().filter(|e| owns(device, e.1)).map(|e| e.0).collect::<Vec<_>>();
        assert_eq!(of(buds), ["Headphones (Buds)"]);
        assert_eq!(of(pro), ["Headphones (Buds Pro)"]);
        // a device Windows gives no container owns nothing, not even an endpoint that has none either
        assert!(!owns(None, None) && !owns(None, buds) && !owns(buds, None));
    }

    #[test]
    fn connecting_is_said_at_once_and_the_list_is_announced_when_it_is_read() {
        let order = std::cell::RefCell::new(Vec::new());
        let step = |s: &'static str| order.borrow_mut().push(s);
        let done: Box<dyn FnOnce() + '_> = Box::new(|| step("done"));
        report(
            "Connecting".into(),
            || {
                assert_eq!(state().note, "Connecting", "the line is there when the window is woken");
                step("said");
            },
            || step("settle"),
            |done: Box<dyn FnOnce() + '_>| {
                step("reading");
                done();
            },
            done,
        );
        assert_eq!(*order.borrow(), ["said", "settle", "reading", "done"]);
    }

    #[test]
    fn a_devices_charge_is_that_of_its_own_node_or_its_hands_free_one() {
        let nodes = [("MX Master 3S".to_string(), 55), ("WH-1000XM5 Hands-Free AG".to_string(), 80), ("Buds Pro".to_string(), 30), ("Bad".to_string(), 255)];
        assert_eq!(level_of(&nodes, "MX Master 3S"), Some(55));
        assert_eq!(level_of(&nodes, "WH-1000XM5"), Some(80));
        assert_eq!(level_of(&nodes, "MX Master"), None, "another device of a longer name");
        assert_eq!(level_of(&nodes, "Buds"), None);
        assert_eq!(level_of(&nodes, "Bad"), None, "not a percentage");
    }

    #[test]
    fn what_windows_asks_is_told_apart() {
        assert_eq!(PairKind::of(DevicePairingKinds::ConfirmOnly), PairKind::ConfirmOnly);
        assert_eq!(PairKind::of(DevicePairingKinds::DisplayPin), PairKind::DisplayPin);
        assert_eq!(PairKind::of(DevicePairingKinds::ConfirmPinMatch), PairKind::ConfirmPinMatch);
        assert_eq!(PairKind::of(DevicePairingKinds::ProvidePin), PairKind::ProvidePin);
        assert_eq!(PairKind::of(DevicePairingKinds::ProvidePasswordCredential), PairKind::Unsupported);
        assert_eq!(PairKind::of(DevicePairingKinds::ProvideAddress), PairKind::Unsupported);
        assert_eq!(PairKind::of(DevicePairingKinds::None), PairKind::Unsupported);
        // if several are ever set together, the one that needs the person's eyes wins, never the plain "yes"
        assert_eq!(PairKind::of(DevicePairingKinds::ConfirmOnly | DevicePairingKinds::ConfirmPinMatch), PairKind::ConfirmPinMatch);
    }

    #[test]
    fn windows_results_become_what_the_person_is_told() {
        use DevicePairingResultStatus as S;
        let o = |s: S| outcome_of(s.0);
        assert_eq!(o(S::Paired), (PairOutcome::Paired, "Paired"));
        assert_eq!(o(S::AlreadyPaired), (PairOutcome::Paired, "AlreadyPaired"));
        assert_eq!(o(S::AuthenticationFailure), (PairOutcome::AuthFailed, "AuthenticationFailure"));
        assert_eq!(o(S::ConnectionRejected), (PairOutcome::Declined, "ConnectionRejected"));
        assert_eq!(o(S::AuthenticationNotAllowed), (PairOutcome::Declined, "AuthenticationNotAllowed"));
        assert_eq!(o(S::AuthenticationTimeout), (PairOutcome::TimedOut, "AuthenticationTimeout"));
        assert_eq!(o(S::PairingCanceled), (PairOutcome::Cancelled, "PairingCanceled"));
        assert_eq!(o(S::RejectedByHandler), (PairOutcome::Cancelled, "RejectedByHandler"));
        assert_eq!(o(S::RequiredHandlerNotRegistered), (PairOutcome::Unsupported, "RequiredHandlerNotRegistered"));
        assert_eq!(o(S::HardwareFailure), (PairOutcome::Other, "HardwareFailure"));
        assert_eq!(outcome_of(12345), (PairOutcome::Other, "Unknown"));
    }

    #[test]
    fn a_second_request_never_takes_the_place_of_the_one_on_show() {
        assert!(may_hold(false, false));
        assert!(!may_hold(false, true), "\"Codes match\" was said of the first code");
        assert!(!may_hold(true, false) && !may_hold(true, true));
    }

    #[test]
    fn answers_for_an_attempt_that_is_not_running_reach_nothing() {
        pair_accept(99, Some("0000".into()));
        pair_cancel(99);
        assert!(pair_poll().is_empty());
    }
}
