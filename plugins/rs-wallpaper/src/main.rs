#![windows_subsystem = "windows"]
//! rs-wallpaper: the videos behind the desktop icons, a window for each display that has one. WinRust Settings (Personalization, "Live
//! wallpapers") writes what to play and how (`winrust_common::live_wallpaper`) and starts this program; it follows the file and ends by
//! itself once nothing is chosen. It runs with the user's own rights and never twice in a session.
//!
//! Two processes of the one exe. The guard (no arguments) holds the mutex, starts the player (`--play`) and waits: a video is somebody else's
//! file and the decoder may crash on it, and then the guard puts the ordinary wallpaper back and starts the player again (three times at
//! most). With the guard gone the player ends too (its stdin closes).
//!
//! Where the windows go depends on whose desktop it is (`host`): ours (rust-explorer), Explorer's of Windows 11 24H2 and later, or the older
//! one. A display is paused, on its last frame, while nobody sees it: under a maximized or full-screen window, in the Game profile, on a
//! locked or switched-off screen, and while Windows saves the battery.
//!
//! rs-wallpaper --render <out.bmp> <video> [w=640] [h=360] [fit]   one frame as the desktop would show it (a window off the screen)
//! rs-wallpaper --selftest <video>                                 plays, pauses, fails (windows off the screen; the desktop is not touched)
use std::{
    cell::Cell,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    time::{Duration, Instant, SystemTime},
};
use windows::Win32::{Media::MediaFoundation::*, System::Com::*};
use windows_core::{BSTR, Interface, implement};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Gdi::*,
    },
    System::{LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::WTSRegisterSessionNotification, Threading::CreateMutexW},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
use winrust_common::{
    deskwall,
    live_wallpaper::{self, CLASS, Display, Live, Now, displays},
    wide,
};

mod probe;

/// An engine has something to say: wParam the surface's number, lParam the event.
const WM_ENGINE: u32 = WM_APP + 1;
const TICK_MS: u32 = 500;
/// Ticks between two new tries of a video that did not open: five minutes.
const RETRY_TICKS: u32 = 600;
/// The player's exit codes: nothing is chosen any more; an update has put another exe in its place, which the guard starts; it was asked to end
/// (the installer, the end of the session). Any other is a crash.
const IDLE: i32 = 0;
const UPDATED: i32 = 3;
const CLOSED: i32 = 4;
const SURFACE: &str = "WinRustWallpaper";

type Box4 = (i32, i32, i32, i32);

// ---------------------------------------------------------------------------------------------------------------------
// the desktop

/// Where a surface goes.
#[derive(Clone, Copy)]
struct Host {
    parent: HWND,
    /// The sibling it stands right under; null: on top of the parent's.
    under: HWND,
    /// The parent is composed without a surface of its own: only a layered child shows there.
    layered: bool,
}

/// The desktop window of this session: ours when rust-explorer is the desktop (it is over Explorer's when both are there), else Explorer's.
fn desktop() -> HWND {
    let ours = deskwall::desktop_window();
    // SAFETY: no arguments.
    if ours.is_null() { unsafe { GetShellWindow() } } else { ours }
}

fn child(parent: HWND, class: &str) -> HWND {
    // SAFETY: NUL-terminated names that outlive the call.
    unsafe { FindWindowExW(parent, null_mut(), wide(class).as_ptr(), null()) }
}

/// The place behind the icons of the desktop `root`, which is asked to make it first (0x052C, what every wallpaper program sends).
///
/// * rust-explorer's desktop makes a `WorkerW` child under its icon list and turns the list see-through while a window is in it
///   (`desk::check_live`): the surface is a plain child of that `WorkerW`.
/// * Explorer of Windows 11 24H2 and later has the icons (`SHELLDLL_DefView`) and the picture (`WorkerW`) as children of a `Progman` that DWM
///   composes itself (WS_EX_NOREDIRECTIONBITMAP): the surface is a layered child of `Progman` between the two.
/// * Explorer before that moves the icons to a top-level `WorkerW` and makes a second one behind it, which takes a plain child.
fn host(root: HWND) -> Option<Host> {
    unsafe extern "system" fn behind_icons(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` is the local of `host`, alive for the whole enumeration.
        unsafe {
            if child(w, "SHELLDLL_DefView").is_null() {
                return 1;
            }
            *(out as *mut HWND) = FindWindowExW(null_mut(), w, wide("WorkerW").as_ptr(), null());
            0
        }
    }
    // SAFETY: plain window calls; the message carries no pointers and gives up on a desktop that hangs.
    unsafe {
        SendMessageTimeoutW(root, 0x052C, 0xD, 1, SMTO_ABORTIFHUNG, 1000, null_mut());
        let icons = child(root, "SHELLDLL_DefView");
        if root != deskwall::desktop_window() && !icons.is_null() && GetWindowLongPtrW(root, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0 {
            return Some(Host { parent: root, under: icons, layered: true });
        }
        let mut worker = child(root, "WorkerW");
        if worker.is_null() {
            EnumWindows(Some(behind_icons), &raw mut worker as LPARAM);
        }
        (!worker.is_null()).then_some(Host { parent: worker, under: null_mut(), layered: false })
    }
}

/// The picture is drawn again where a surface was. Our desktop does that by itself; Explorer's may keep the last frame, so it is asked to read
/// its wallpaper again (nothing is written: no path is given and no flag says to save).
fn repaint_desktop() {
    if !deskwall::desktop_window().is_null() {
        return;
    }
    // SAFETY: plain calls; a null rectangle and region mean the whole window.
    unsafe {
        let root = GetShellWindow();
        if !root.is_null() {
            RedrawWindow(root, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, null_mut(), 0);
        }
    }
}

/// What hides the desktop: the whole screen of every maximized window (it stops above a bar, yet the wallpaper is all but gone) and the
/// rectangle of the window in front.
fn covering() -> Vec<Box4> {
    fn shown(w: HWND) -> bool {
        let mut cloaked = 0u32;
        // SAFETY: plain queries into a local.
        unsafe {
            DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            IsWindowVisible(w) != 0 && IsIconic(w) == 0 && cloaked == 0
        }
    }
    unsafe extern "system" fn maximized(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` is the vector below, alive for the whole enumeration.
        unsafe {
            if IsZoomed(w) != 0 && shown(w) {
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                    let r = mi.rcMonitor;
                    (*(out as *mut Vec<Box4>)).push((r.left, r.top, r.right, r.bottom));
                }
            }
            1
        }
    }
    let mut v: Vec<Box4> = vec![];
    // SAFETY: a synchronous enumeration into a local; plain queries of the window in front.
    unsafe {
        EnumWindows(Some(maximized), &raw mut v as LPARAM);
        let w = GetForegroundWindow();
        let mut name = [0u16; 64];
        GetClassNameW(w, name.as_mut_ptr(), 64);
        // the desktop itself covers every screen
        let desktop = ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&winrust_common::from_wide(&name).as_str());
        let mut r: RECT = std::mem::zeroed();
        if !desktop && shown(w) && GetWindowRect(w, &mut r) != 0 {
            v.push((r.left, r.top, r.right, r.bottom));
        }
    }
    v
}

fn covers(w: Box4, d: Box4) -> bool {
    w.0 <= d.0 && w.1 <= d.1 && w.2 >= d.2 && w.3 >= d.3
}

/// Windows saves the battery.
fn saver() -> bool {
    // SAFETY: a plain out-parameter.
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) != 0 && s.SystemStatusFlag == 1
    }
}

/// Why the display `d` stands still, if it does. `hidden`: the session is locked or the screens are off. The battery and a hidden screen do
/// not ask the switch in Settings: that one is about games and windows.
fn why_paused(live: &Live, d: Box4, front: &[Box4], game: bool, saver: bool, hidden: bool) -> Option<Now> {
    if saver {
        Some(Now::Saver)
    } else if live.pause && game {
        Some(Now::Game)
    } else if hidden || live.pause && front.iter().any(|&w| covers(w, d)) {
        Some(Now::Window)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// a video on a display

#[implement(IMFMediaEngineNotify)]
struct Notify(isize, usize);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _p1: usize, _p2: u32) -> windows_core::Result<()> {
        if [MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY, MF_MEDIA_ENGINE_EVENT_ERROR].iter().any(|e| e.0 as u32 == event) {
            // SAFETY: a posted message without pointers; the window may be gone.
            unsafe { PostMessageW(self.0 as HWND, WM_ENGINE, self.1, event as LPARAM) };
        }
        Ok(())
    }
}

struct Surface {
    hwnd: HWND,
    id: usize,
    display: Display,
    video: String,
    engine: IMFMediaEngine,
}

/// The part of the picture that is shown (0..1 of its sides): all of it, or what fills `w` × `h` from its middle.
fn part(vw: u32, vh: u32, w: i32, h: i32, fit: bool) -> MFVideoNormalizedRect {
    let (x, y, pw, ph) = if fit { (0, 0, vw as i32, vh as i32) } else { deskwall::fill_src(vw as i32, vh as i32, w, h) };
    let (vw, vh) = (vw as f32, vh as f32);
    MFVideoNormalizedRect { left: x as f32 / vw, top: y as f32 / vh, right: (x + pw) as f32 / vw, bottom: (y + ph) as f32 / vh }
}

fn is_audio(e: &IMFMediaEngineEx, i: u32) -> bool {
    use windows::Win32::System::{Com::StructuredStorage::PropVariantClear, Variant::VT_CLSID};
    // SAFETY: the variant is read as a class id only when it says it is one, and cleared after.
    unsafe {
        let Ok(mut pv) = e.GetStreamAttribute(i, &MF_MT_MAJOR_TYPE) else { return false };
        let a = &pv.Anonymous.Anonymous;
        let yes = a.vt == VT_CLSID && !a.Anonymous.puuid.is_null() && *a.Anonymous.puuid == MFMediaType_Audio;
        let _ = PropVariantClear(&mut pv);
        yes
    }
}

impl Surface {
    /// A window on `host` that starts to play `video` and is shown with its first frame (`first_frame`): until then, and when the file does not
    /// open, the picture stays. It is disabled, so the mouse goes through it to the desktop. `owner` gets the engine's words.
    fn new(host: Host, display: Display, video: &str, id: usize, owner: HWND) -> windows_core::Result<Surface> {
        // SAFETY: a window of our own class and COM objects of this thread's apartment; each failure lets go of what was made.
        unsafe {
            let hwnd = CreateWindowExW(if host.layered { WS_EX_LAYERED } else { 0 }, wide(SURFACE).as_ptr(), null(), WS_CHILD | WS_DISABLED, 0, 0, 1, 1, host.parent, null_mut(), GetModuleHandleW(null()), null());
            if hwnd.is_null() {
                return Err(windows_core::Error::from_thread());
            }
            if host.layered {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
            SetWindowPos(hwnd, host.under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let made = (|| {
                let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
                let mut attrs = None;
                MFCreateAttributes(&mut attrs, 2)?;
                let attrs: IMFAttributes = attrs.ok_or_else(windows_core::Error::empty)?;
                let notify: IMFMediaEngineNotify = Notify(owner as isize, id).into();
                attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
                attrs.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, hwnd as usize as u64)?;
                let engine = factory.CreateInstance(0, &attrs)?;
                engine.SetMuted(true)?; // until `apply` says whose sound is heard
                engine.SetLoop(true)?;
                engine.SetAutoPlay(true)?;
                engine.SetSource(&BSTR::from(video))?;
                Ok::<_, windows_core::Error>(engine)
            })();
            match made {
                Ok(engine) => {
                    let s = Surface { hwnd, id, display, video: video.into(), engine };
                    s.place();
                    Ok(s)
                }
                Err(e) => {
                    DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    /// Over its display, wherever the desktop's own window has moved to.
    fn place(&self) {
        let (l, t, r, b) = self.display.rect;
        // SAFETY: plain window calls into locals.
        unsafe {
            let mut now: RECT = std::mem::zeroed();
            if GetWindowRect(self.hwnd, &mut now) != 0 && (now.left, now.top, now.right, now.bottom) != (l, t, r, b) {
                let mut at = POINT { x: l, y: t };
                ScreenToClient(GetParent(self.hwnd), &mut at);
                SetWindowPos(self.hwnd, null_mut(), at.x, at.y, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    fn first_frame(&self) {
        // SAFETY: our own window.
        unsafe { ShowWindow(self.hwnd, SW_SHOWNA) };
    }

    /// `heard`: the same video on two displays is heard once.
    fn apply(&self, live: &Live, heard: bool) {
        let e = &self.engine;
        let rate = f64::from(live.speed) / 100.0;
        let sound = heard && live.volume > 0;
        // SAFETY: plain calls on our own engine; the rectangles outlive them.
        unsafe {
            let _ = e.SetMuted(!sound);
            let _ = e.SetVolume(f64::from(live.volume) / 100.0);
            let _ = e.SetDefaultPlaybackRate(rate);
            let _ = e.SetPlaybackRate(rate);
            let (mut vw, mut vh) = (0u32, 0u32);
            let known = e.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)).is_ok() && (1..=16384).contains(&vw) && (1..=16384).contains(&vh);
            let Some(ex) = e.cast::<IMFMediaEngineEx>().ok().filter(|_| known) else { return }; // not loaded yet: the engine's word brings us back
            // a silent wallpaper keeps no sound stream open: Windows does not go to sleep while one is
            let audio: Vec<u32> = (0..ex.GetNumberOfStreams().unwrap_or(0).min(64)).filter(|&i| is_audio(&ex, i)).collect();
            if audio.iter().any(|&i| ex.GetStreamSelection(i).is_ok_and(|on| on.as_bool() != (sound && i == audio[0]))) {
                for &i in &audio {
                    let _ = ex.SetStreamSelection(i, sound && i == audio[0]);
                }
                let _ = ex.ApplyStreamSelections();
            }
            let (l, t, r, b) = self.display.rect;
            let dst = windows::Win32::Foundation::RECT { left: 0, top: 0, right: r - l, bottom: b - t };
            let _ = ex.UpdateVideoStream(Some(&part(vw, vh, r - l, b - t, live.fit)), Some(&dst), Some(&MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 }));
        }
    }

    /// Asks the engine, not a flag of ours: autoplay starts a video that was paused before it had loaded.
    fn pause(&self, on: bool) {
        // SAFETY: plain calls on our own engine.
        unsafe {
            if self.engine.IsPaused().as_bool() != on {
                let _ = if on { self.engine.Pause() } else { self.engine.Play() };
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: the engine is shut down before its window goes; a window the desktop took along fails harmlessly.
        unsafe {
            let _ = self.engine.Shutdown();
            DestroyWindow(self.hwnd);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the player

thread_local! {
    /// What the hidden window heard. Only flags: a sent message may arrive while the player is inside a call of its own.
    static MOVED: Cell<bool> = const { Cell::new(false) };
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    static DARK: Cell<bool> = const { Cell::new(false) };
}

/// The hidden window: a top-level one, because Windows does not broadcast to message-only windows. Its title says what the player does.
unsafe extern "system" fn heard(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_DISPLAYCHANGE => MOVED.set(true),
        // the session leaves the screen (console or remote disconnect, lock) and comes back
        WM_WTSSESSION_CHANGE => match wp as u32 {
            WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOCK => LOCKED.set(true),
            WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT | WTS_SESSION_UNLOCK => LOCKED.set(false),
            _ => {}
        },
        WM_POWERBROADCAST if wp as u32 == PBT_POWERSETTINGCHANGE && lp != 0 => {
            // SAFETY: Windows gives a POWERBROADCAST_SETTING with this event; the one setting asked for is a DWORD (0: the screens are off).
            let s = unsafe { &*(lp as *const POWERBROADCAST_SETTING) };
            if s.DataLength == 4 {
                DARK.set(s.Data[0] == 0);
            }
            return 1;
        }
        WM_CLOSE => {
            // SAFETY: no pointers.
            unsafe { PostQuitMessage(CLOSED) };
            return 0;
        }
        // SAFETY: no pointers.
        WM_ENDSESSION if wp != 0 => unsafe { PostQuitMessage(CLOSED) },
        _ => {}
    }
    // SAFETY: the default handling of our own window's message.
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

fn modified(f: Option<PathBuf>) -> Option<SystemTime> {
    std::fs::metadata(f?).and_then(|m| m.modified()).ok()
}

struct Player {
    owner: HWND,
    live: Live,
    stamp: Option<SystemTime>,
    root: HWND,
    surfaces: Vec<Surface>,
    /// (display, video) that did not open: tried again when the choice changes, when the desktop window is another and every few
    /// minutes (a driver that was reset, a drive that was mounted late).
    failed: Vec<(String, String)>,
    next: usize,
    ticks: u32,
    title: String,
    exe: (PathBuf, Option<SystemTime>),
}

impl Player {
    fn new(owner: HWND) -> Player {
        let exe = std::env::current_exe().unwrap_or_default();
        let at = modified(Some(exe.clone()));
        Player { owner, live: Live::load(), stamp: modified(live_wallpaper::file()), root: null_mut(), surfaces: vec![], failed: vec![], next: 0, ticks: 0, title: String::new(), exe: (exe, at) }
    }

    /// Makes the windows match the choice, the displays and the desktop.
    fn sync(&mut self) {
        let before = self.surfaces.len();
        let root = desktop();
        if root != self.root {
            self.surfaces.clear(); // Explorer started again, or rust-explorer became the desktop
            self.failed.clear();
            self.root = root;
        }
        let want: Vec<(Display, String)> = displays().into_iter().filter_map(|d| self.live.video_for(&d.key).map(str::to_string).map(|v| (d, v))).collect();
        // SAFETY: a plain query of our own window.
        self.surfaces.retain(|s| unsafe { IsWindow(s.hwnd) != 0 } && want.iter().any(|(d, v)| d.key == s.display.key && d.rect == s.display.rect && *v == s.video));
        if self.surfaces.len() < before {
            repaint_desktop();
        }
        let missing: Vec<_> = want.into_iter().filter(|(d, v)| !self.surfaces.iter().any(|s| s.display.key == d.key) && !self.failed.contains(&(d.key.clone(), v.clone()))).collect();
        if !missing.is_empty()
            && !root.is_null()
            && let Some(h) = host(root)
        {
            for (d, v) in missing {
                self.next += 1;
                let key = d.key.clone();
                match Path::new(&v).is_file().then(|| Surface::new(h, d, &v, self.next, self.owner)) {
                    Some(Ok(s)) => self.surfaces.push(s),
                    _ => self.failed.push((key, v)),
                }
            }
        }
        self.surfaces.iter().for_each(Surface::place);
        self.apply();
    }

    fn apply(&self) {
        for (i, s) in self.surfaces.iter().enumerate() {
            s.apply(&self.live, !self.surfaces[..i].iter().any(|o| o.video == s.video));
        }
    }

    /// One more tick. What did not open is forgotten now and then, on a tick that `sync` runs on.
    fn count(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % RETRY_TICKS == 1 {
            self.failed.clear();
        }
    }

    /// Half a second has passed: the exit code when the player is to end.
    fn tick(&mut self) -> Option<i32> {
        let now = modified(live_wallpaper::file());
        let edited = now != self.stamp;
        if edited {
            (self.live, self.stamp) = (Live::load(), now);
            self.failed.clear();
        }
        if !self.live.active() {
            return Some(IDLE);
        }
        self.count();
        if self.ticks.is_multiple_of(20) && self.exe.0.is_file() && modified(Some(self.exe.0.clone())) != self.exe.1 {
            return Some(UPDATED);
        }
        // SAFETY: a plain query of our own windows.
        let gone = self.surfaces.iter().any(|s| unsafe { IsWindow(s.hwnd) == 0 });
        if MOVED.take() || edited || gone || self.ticks % 10 == 1 || desktop() != self.root {
            self.sync();
        }
        let (front, game, saver) = (covering(), winrust_common::eco::game_on(), saver());
        let mut says: Vec<(String, Now)> = self.failed.iter().filter(|(k, v)| self.live.video_for(k) == Some(v)).map(|f| (f.0.clone(), Now::Failed)).collect();
        for s in &self.surfaces {
            let why = why_paused(&self.live, s.display.rect, &front, game, saver, LOCKED.get() || DARK.get());
            s.pause(why.is_some());
            says.push((s.display.key.clone(), why.unwrap_or(Now::Playing)));
        }
        let title = live_wallpaper::status_text(&says);
        if title != self.title {
            // SAFETY: our own window, a NUL-terminated text.
            unsafe { SetWindowTextW(self.owner, wide(&title).as_ptr()) };
            self.title = title;
        }
        None
    }

    /// The surface `id` has its size, its first frame, or cannot play.
    fn engine_says(&mut self, id: usize, event: i32) {
        let Some(i) = self.surfaces.iter().position(|s| s.id == id) else { return };
        match MF_MEDIA_ENGINE_EVENT(event) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => self.apply(),
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => self.surfaces[i].first_frame(),
            _ => {
                let s = self.surfaces.remove(i);
                self.failed.push((s.display.key.clone(), s.video.clone()));
                drop(s);
                repaint_desktop();
                self.apply(); // one that was silent because this one had its sound
            }
        }
    }
}

fn register(class: &str, f: WNDPROC) {
    let name = wide(class);
    // SAFETY: plain data; the name outlives the call.
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: f, hInstance: GetModuleHandleW(null()), lpszClassName: name.as_ptr(), hbrBackground: GetStockObject(BLACK_BRUSH), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
}

/// COM and Media Foundation for this thread, and pixels as they are on every display.
fn start_up() -> windows_core::Result<()> {
    // SAFETY: once, before any window.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
    }
    register(SURFACE, Some(DefWindowProcW));
    Ok(())
}

fn play() -> windows_core::Result<i32> {
    start_up()?;
    register(CLASS, Some(heard));
    // SAFETY: a hidden window of our own and this thread's messages.
    unsafe {
        let owner = CreateWindowExW(WS_EX_TOOLWINDOW, wide(CLASS).as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        if owner.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        // the guard holds the other end of our stdin: it is gone when a read returns
        let at = owner as isize;
        std::thread::spawn(move || {
            let _ = std::io::stdin().read(&mut [0]);
            PostMessageW(at as HWND, WM_CLOSE, 0, 0);
        });
        WTSRegisterSessionNotification(owner, 0);
        RegisterPowerSettingNotification(owner, &windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        SetTimer(owner, 1, TICK_MS, None);
        let mut p = Player::new(owner);
        let mut code = p.tick();
        let mut m: MSG = std::mem::zeroed();
        while code.is_none() {
            if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 {
                code = Some(m.wParam as i32);
            } else if m.hwnd == owner && m.message == WM_TIMER {
                code = p.tick();
            } else if m.hwnd == owner && m.message == WM_ENGINE {
                p.engine_says(m.wParam, m.lParam as i32);
            } else {
                DispatchMessageW(&m);
            }
        }
        drop(p);
        repaint_desktop();
        DestroyWindow(owner);
        let _ = MFShutdown();
        Ok(code.unwrap_or(CLOSED))
    }
}

/// Whether the guard goes on after the player ended with `code`, its crash number `strikes` in a row: a file that kills the decoder would kill it
/// for ever. After IDLE the choice is looked at once more: a video picked in that moment found this guard still here and left it to it.
fn again(code: i32, strikes: u32) -> bool {
    match code {
        IDLE => true,
        UPDATED | CLOSED => false,
        _ => strikes < 3,
    }
}

/// The first process: one in a session, for as long as something is chosen.
fn guard() {
    // SAFETY: a named mutex held until the end; the handle is closed only before the new exe takes over.
    let one = unsafe {
        let h = CreateMutexW(null(), 0, wide(r"Local\WinRustWallpaper").as_ptr());
        if h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return; // the running one follows the file
        }
        h
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let mut strikes = 0;
    while Live::load().active() {
        let t0 = Instant::now();
        let Ok(mut c) = Command::new(&exe).arg("--play").stdin(Stdio::piped()).creation_flags(0x0800_0000).spawn() else { return };
        let end = c.stdin.take(); // `wait` would close a stdin that is still in its hands, and the player would end
        let code = c.wait().ok().and_then(|s| s.code()).unwrap_or(1);
        drop(end);
        if code == UPDATED {
            // SAFETY: closed once: this process ends here.
            unsafe { CloseHandle(one) };
            let _ = Command::new(&exe).spawn();
            return;
        }
        let crashed = ![IDLE, CLOSED].contains(&code);
        if crashed {
            strikes = if t0.elapsed() > Duration::from_secs(600) { 1 } else { strikes + 1 };
            repaint_desktop(); // the player does it itself when it ends in order
        }
        if !again(code, strikes) {
            return;
        }
        if crashed {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

fn main() {
    winrust_common::crash::install("rs-wallpaper"); // a panic leaves its message in %LOCALAPPDATA%\WinRust\crash.log before the abort
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = match args.as_slice() {
        ["--play"] => play().unwrap_or(1),
        ["--version"] => {
            println!("rs-wallpaper {}", env!("CARGO_PKG_VERSION"));
            0
        }
        ["--render", out, video, more @ ..] => probe::render(out, video, more),
        ["--selftest", video] => probe::selftest(video),
        // SAFETY: no arguments.
        [] if unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } != 0 => {
            // a video decoder has no business with administrator rights: started by an elevated program, it starts itself again as the user
            // (once: with UAC off the user's own token is an administrator's)
            std::env::current_exe().is_ok_and(|exe| winrust_common::launch::start_as_session_user(&format!("\"{}\" --as-user", exe.display()))).into()
        }
        [] | ["--as-user"] => {
            guard();
            0
        }
        _ => 2,
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Box4 = (0, 0, 1920, 1080);

    #[test]
    fn only_a_window_over_the_whole_display_covers_it() {
        assert!(covers((0, 0, 1920, 1080), SCREEN));
        assert!(covers((-8, -8, 1928, 1088), SCREEN));
        assert!(!covers((0, 0, 1920, 1032), SCREEN)); // short of the screen: maximized windows count by their screen (see covering)
        assert!(!covers((1920, 0, 3840, 1080), SCREEN));
    }

    #[test]
    fn a_display_stands_still_only_while_nobody_sees_it_or_the_battery_is_saved() {
        let live = Live::default();
        let why = |live: &Live, front: &[Box4], game, saver, hidden| why_paused(live, SCREEN, front, game, saver, hidden);
        assert_eq!(why(&live, &[], false, false, false), None);
        assert_eq!(why(&live, &[(1920, 0, 3840, 1080)], false, false, false), None, "the other display is covered: this one plays");
        assert_eq!(why(&live, &[SCREEN], false, false, false), Some(Now::Window));
        assert_eq!(why(&live, &[], true, false, false), Some(Now::Game));
        let always = Live { pause: false, ..Live::default() };
        assert_eq!(why(&always, &[SCREEN], true, false, false), None, "the switch is off");
        assert_eq!(why(&always, &[], false, true, false), Some(Now::Saver));
        assert!(why(&always, &[], false, false, true).is_some(), "a locked screen shows no wallpaper");
    }

    /// No video is chosen, so no window is made and the desktop is not spoken to.
    #[test]
    fn a_video_that_did_not_open_is_tried_again_on_a_new_desktop_and_after_minutes() {
        let mut p = Player { owner: null_mut(), live: Live::default(), stamp: None, root: null_mut(), surfaces: vec![], failed: vec![], next: 0, ticks: 0, title: String::new(), exe: (PathBuf::new(), None) };
        p.count();
        p.failed.push(("display".into(), "video".into()));
        (1..RETRY_TICKS).for_each(|_| p.count());
        assert_eq!(p.failed.len(), 1, "not on every tick");
        p.count();
        assert!(p.failed.is_empty() && p.ticks % 10 == 1, "and the same tick makes the windows again");
        p.failed.push(("display".into(), "video".into()));
        p.root = 1 as HWND; // the desktop that was there
        p.sync();
        assert!(p.failed.is_empty());
    }

    #[test]
    fn the_player_is_started_again_after_a_crash_but_not_for_ever() {
        assert!(again(IDLE, 0), "the choice is read once more, and the guard ends when there is none");
        assert!(!again(UPDATED, 0) && !again(CLOSED, 0));
        assert!(again(1, 1) && again(-1_073_741_819, 2) && !again(1, 3));
    }

    #[test]
    fn filling_cuts_the_middle_out_and_fitting_keeps_it_all() {
        let near = |r: MFVideoNormalizedRect, want: [f32; 4]| [r.left, r.top, r.right, r.bottom].iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01);
        assert!(near(part(1920, 1080, 1920, 1080, false), [0.0, 0.0, 1.0, 1.0]));
        assert!(near(part(1920, 1080, 1080, 1080, false), [0.219, 0.0, 0.781, 1.0]));
        assert!(near(part(1920, 1080, 1080, 1920, false), [0.342, 0.0, 0.658, 1.0]));
        assert!(near(part(1920, 1080, 1080, 1080, true), [0.0, 0.0, 1.0, 1.0]));
    }
}
