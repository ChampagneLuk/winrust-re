//! topbar: tray (split out of main.rs; shares its items through `super::*`).
use super::*;

thread_local! {
    static NOTIFY: Cell<HWND> = const { Cell::new(null_mut()) }; // the host's "TrayNotifyWnd" child, as in Explorer's taskbar
    static WATCHED: Cell<u32> = const { Cell::new(0) }; // the explorer process `watch_explorer` waits on
    static HOST_WAIT: Cell<(u64, bool)> = const { Cell::new((0, false)) }; // host gone: give up waiting at (ms), explorer ready on the last tick
}

/// Posted to the bar by `watch_explorer`: the process of explorer's taskbar ended.
pub(crate) const EXPLORER_GONE: u32 = WM_APP + 32; // 28 is WIN_ARROW (main.rs)
/// The bar's timer that waits for a restarted Explorer to become the shell (`host_back`).
pub(crate) const HOST_TIMER: usize = 45;

/// Our own Shell_TrayWnd (hidden, topmost, so apps find it before explorer's): apps register their tray icons here.
pub(crate) unsafe fn create_host() {
    let (hi, tc) = (GetModuleHandleW(null()), wide("Shell_TrayWnd"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: hi, lpszClassName: tc.as_ptr(), ..zeroed() }); // again after explorer_gone: fails, the class stays
    let host = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, tc.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), hi, null());
    HOST.set(host);
    // The bar may run elevated while apps and explorer do not; UIPI would drop their messages to us (icon data, appbar callbacks).
    for m in [WM_COPYDATA, badges::SET_OVERLAY /* ITaskbarList3::SetOverlayIcon */, SH_MSG.get()] {
        ChangeWindowMessageFilterEx(host, m, MSGFLT_ALLOW, null_mut());
    }
    // ITaskbarList::HrInit reads the task band from this property of the first Shell_TrayWnd, which is ours: without it
    // HrInit failed (E_NOTIMPL) for every app while the bar ran. DeleteTab / AddTab then come here (tray_proc).
    SetPropW(host, wide("TaskbandHWND").as_ptr(), host);
}

/// Posts EXPLORER_GONE to the bar when the process that owns explorer's taskbar `tray` ends (crash, killed, signed out).
pub(crate) unsafe fn watch_explorer(bar: HWND, tray: HWND) {
    let pid = if tray.is_null() { 0 } else { window_pid(tray) };
    if pid == 0 || WATCHED.replace(pid) == pid {
        return;
    }
    use windows_sys::Win32::System::Threading::{INFINITE, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if p.is_null() {
        return;
    }
    let (p, bar) = (p as usize, bar as usize);
    thread::spawn(move || unsafe {
        WaitForSingleObject(p as HANDLE, INFINITE);
        CloseHandle(p as HANDLE);
        PostMessageW(bar as HWND, EXPLORER_GONE, 0, 0);
    });
}

/// Explorer's process ended, and Winlogon starts a new one at once. That one becomes the shell only in part when it finds our
/// Shell_TrayWnd before its own: windows opened from then on got no virtual desktop (GetWindowDesktopId failed with
/// TYPE_E_ELEMENTNOTFOUND) and showed on every desktop. Like at sign-in (`wait_for_explorer`), the host is gone until the new
/// Explorer is the shell with its taskbar up, or 15 s have passed; at once when no Explorer is coming (rs-shell lent it, #959).
pub(crate) unsafe fn explorer_gone(bar: HWND) {
    WATCHED.set(0);
    let host = HOST.replace(null_mut());
    if host.is_null() {
        return;
    }
    DestroyWindow(host); // and its TrayNotifyWnd child
    NOTIFY.set(null_mut());
    if !winrust_common::settings::explorer_comes() {
        create_host();
        announce();
        return;
    }
    HOST_WAIT.set((now_ms() + 15_000, false));
    SetTimer(bar, HOST_TIMER, 500, None);
}

/// HOST_TIMER: the host comes back once the new Explorer was ready on two ticks in a row (it may still be starting up when its
/// taskbar appears), and the apps register their icons with us again.
pub(crate) unsafe fn host_back(bar: HWND) {
    let (due, was) = HOST_WAIT.get();
    let ready = winrust_common::settings::explorer_ready();
    HOST_WAIT.set((due, ready));
    if !(ready && was) && now_ms() < due {
        return;
    }
    KillTimer(bar, HOST_TIMER);
    create_host();
    announce();
}

/// The tray part of the bar in the host window's client coordinates (the host covers the bar): `span` (screen pixels, along the bar)
/// from the first tray icon to the end of the clock, across the whole bar, like Explorer's TrayNotifyWnd.
fn notify_rect(span: (i32, i32), bar: (i32, i32, i32, i32), vertical: bool) -> RECT {
    let (w, h) = (bar.2 - bar.0, bar.3 - bar.1);
    if vertical {
        RECT { left: 0, top: span.0 - bar.1, right: w, bottom: span.1 - bar.1 }
    } else {
        RECT { left: span.0 - bar.0, top: 0, right: span.1 - bar.0, bottom: h }
    }
}

/// From the first tray icon (or the arrow) to the end of the clock, along the bar, in screen pixels: None while the bar has neither.
unsafe fn tray_span() -> Option<(i32, i32)> {
    let vertical = vert();
    let keys = std::iter::once(TAPP).chain((0..bar_idx().len() as i32).map(|s| TAPP + s + 1)).chain([CLOCK]);
    keys.filter_map(|k| anchor_main(k).map(|a| a.button))
        .filter(|b| b.2 > b.0 && b.3 > b.1)
        .map(|b| if vertical { (b.1, b.3) } else { (b.0, b.2) })
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// Apps that place their tray menu by the taskbar window itself (the rectangle of "Shell_TrayWnd" or of its "TrayNotifyWnd" child)
/// found our hidden 0x0 window in the screen's corner and opened the menu at the top left (Logitech G Hub, upstream #804). The host
/// stays hidden but takes the main bar's rectangle, and a TrayNotifyWnd child the tray's. Once a second, with the re-raise (explorer
/// re-raises its own Shell_TrayWnd now and then; ours must stay in front so apps keep finding it first).
pub(crate) unsafe fn sync_host() {
    let host = HOST.get();
    if host.is_null() {
        return;
    }
    let Some(a) = anchor_main(NONE).map(|a| a.bar).filter(|b| b.2 > b.0 && b.3 > b.1) else {
        SetWindowPos(host, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        return;
    };
    SetWindowPos(host, HWND_TOPMOST, a.0, a.1, a.2 - a.0, a.3 - a.1, SWP_NOACTIVATE);
    if NOTIFY.get().is_null() {
        let (hi, class) = (GetModuleHandleW(null()), wide("TrayNotifyWnd"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
        NOTIFY.set(CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD, 0, 0, 0, 0, host, null_mut(), hi, null()));
        if NOTIFY.get().is_null() {
            return;
        }
    }
    let Some(span) = tray_span() else { return };
    let n = notify_rect(span, a, vert());
    SetWindowPos(NOTIFY.get(), null_mut(), n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOZORDER | SWP_NOACTIVATE);
}

/// The window belongs to a process called explorer.exe. `--restore` runs in a second process, where HOST is empty and the live
/// bar's own Shell_TrayWnd host (created topmost, so found first) looks like Explorer's taskbar: restoring that one hid nothing
/// back and deleted the saved state.
unsafe fn of_explorer(h: HWND) -> bool {
    let mut pid = 0u32;
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, &mut pid);
    winrust_common::proc::exe_name(pid).is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe"))
}

/// First top-level window of the class that is not our own tray host (explorer's real taskbar).
pub(crate) unsafe fn find_other(class: &str) -> HWND {
    let (c, mut h) = (wide(class), null_mut());
    loop {
        h = FindWindowExW(null_mut(), h, c.as_ptr(), null());
        if h.is_null() || (h != HOST.get() && of_explorer(h)) {
            return h;
        }
    }
}

pub(crate) unsafe fn tray() -> [HWND; 2] {
    [find_other("Shell_TrayWnd"), find_other("Shell_SecondaryTrayWnd")]
}

/// The window classes of Explorer's taskbars: the primary monitor's, and one secondary taskbar for each other monitor.
const TASKBAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub(crate) fn is_taskbar_class(class: &str) -> bool {
    TASKBAR_CLASSES.contains(&class)
}

/// Every window of Explorer's taskbars, one per monitor (`tray()` finds the first of each class only, which left the taskbars of a
/// third monitor on screen over its bar).
pub(crate) unsafe fn taskbar_windows() -> Vec<HWND> {
    let mut v = Vec::new();
    for class in TASKBAR_CLASSES {
        let (c, mut h) = (wide(class), null_mut());
        for _ in 0..16 {
            h = FindWindowExW(null_mut(), h, c.as_ptr(), null());
            if h.is_null() {
                break;
            }
            if h != HOST.get() && of_explorer(h) {
                v.push(h);
            }
        }
    }
    v
}

/// The window is one of Explorer's taskbars (a class name, not a button of the bar).
pub(crate) unsafe fn is_taskbar(w: HWND) -> bool {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(w, cls.as_mut_ptr(), 32).max(0) as usize;
    w != HOST.get() && is_taskbar_class(&String::from_utf16_lossy(&cls[..n]))
}

/// Whether Explorer's taskbar mode (the `ABM_GETSTATE` answer) still has to be set to auto-hide. Setting it on every pass told
/// every appbar (`ABN_STATECHANGE`) and made Explorer lay its taskbars out each time, so it is set only when it is not ours yet.
pub(crate) fn autohide_needed(state: usize) -> bool {
    state & ABS_AUTOHIDE as usize == 0
}

/// Tells the apps to register their tray icons with whichever Shell_TrayWnd is found first: every window while we have no icons or
/// no host (they go back to Explorer), else only the windows whose icon we do not have. Some apps make a new icon each time they
/// are told (Intel Graphics Software, our #7, after upstream #1019).
pub(crate) unsafe fn announce() {
    let msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
    if HOST.get().is_null() || TAPPS.with_borrow(|t| t.is_empty()) {
        PostMessageW(HWND_BROADCAST, msg, 0, 0);
    } else {
        EnumWindows(Some(ask_missing), msg as LPARAM);
    }
}

/// Posts the message `msg` to a window that has no icon with us.
unsafe extern "system" fn ask_missing(h: HWND, msg: LPARAM) -> i32 {
    let pid = window_pid(h);
    if !TAPPS.with_borrow(|t| t.iter().any(|x| x.hwnd == h && x.pid == pid)) {
        PostMessageW(h, msg as u32, 0, 0);
    }
    1
}

/// Programs with a single tray icon that add it again under a new id, window or GUID: whatever they add is that icon.
fn single_icon(exe: &str) -> bool {
    exe == "intelgraphicssoftware.exe"
}

/// The new icon (`uid`, `guid`) of the process `pid`, whose program is `exe`, is the icon `x` added again. The same uid and GUID
/// from a new window is the same icon (#799); two icons of one process that share a uid collapse, upgrade if one shows up.
fn added_again(x: &TIcon, pid: u32, exe: &str, uid: u32, guid: &[u8; 16]) -> bool {
    pid != 0 && x.pid == pid && (single_icon(exe) || (x.uid == uid && x.guid == *guid))
}

pub(crate) fn hide_onedrive() -> bool {
    // topbar.cfg sits next to the exe (the launcher writes it); no file or no line = OneDrive hidden
    std::env::current_exe().ok().and_then(|e| std::fs::read_to_string(e.with_file_name("topbar.cfg")).ok()).is_none_or(|c| !c.contains("hide_onedrive=0"))
}

/// Explorer's volume, network and power icons ({7820AE73/74/75-23E3-4229-82C1-E41CB67D5B9C}): the bar draws those itself.
/// Its other icons (printer queue, Safely Remove Hardware, microphone in use) stay (#127).
fn own_icon(guid: &[u8; 16]) -> bool {
    matches!(guid[0], 0x73..=0x75) && guid[1..] == [0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C]
}

/// The size of a Shell_NotifyIcon payload (it ends with the GUID@944).
const TRAY_DATA: usize = 964;

/// What a WM_COPYDATA carries, when it is at least `min` bytes and points somewhere; None for a null pointer or a short payload.
unsafe fn copy_payload<'a>(c: &Cds, min: usize) -> Option<&'a [u8]> {
    (!c.p.is_null() && c.cb as usize >= min).then(|| std::slice::from_raw_parts(c.p, c.cb as usize))
}

/// The process that owns a window, 0 when it is gone.
unsafe fn window_pid(h: HWND) -> u32 {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    pid
}

/// A GUID icon belongs to the process that registered it, as in Explorer: another process may not re-bind it while the owner is
/// alive. Shell_NotifyIcon puts nid.hWnd in the message, which is 0 for GUID-only updates (H.NotifyIcon), so ownership can only
/// be checked when the message names a window. A GUID whose owner window is gone is free again (after upstream #688).
unsafe fn owns_guid(x: &TIcon, h: HWND) -> bool {
    if h.is_null() {
        return true; // a GUID-only update: no window to check
    }
    let pid = window_pid(h);
    pid != 0 && (x.pid == pid || (!x.hwnd.is_null() && window_pid(x.hwnd) == 0))
}

/// WM_COPYDATA (dwData 1) from Shell_NotifyIcon: u32 magic, u32 NIM_*, then the platform-neutral NOTIFYICONDATA
/// (32-bit handles): hWnd@12 uID@16 uFlags@20 callback@24 hIcon@28 dwState@288 mask@292 version@808 guid@944.
/// The bar builds with panic = "abort": one bad slice here would end it, so a short payload is dropped here too.
/// Tells `(accepted, changed)`: what Shell_NotifyIcon answers its caller, and whether what the bar draws changed (an icon
/// added, removed, replaced or shown/hidden, or its tip), so the caller repaints at once: apps flash their icon by toggling
/// NIM_MODIFY, which the one-second tick cannot show (#545). Not accepted above all: NIM_MODIFY of an icon that was never
/// added. A program that modifies first and adds only when that fails got no icon at all from a yes (upstream #1297).
pub(crate) unsafe fn tray_request(d: &[u8]) -> (bool, bool) {
    if d.len() < TRAY_DATA {
        return (false, false);
    }
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let (op, flags, uid) = (u(4), u(20), u(16));
    let h = u(12) as i32 as isize as HWND;
    let guid: [u8; 16] = if flags & 0x20 != 0 { d[944..960].try_into().unwrap() } else { [0; 16] };
    if op == 0 && h.is_null() {
        return (false, false); // NIM_ADD without a callback window: a click would post to the bar's own message queue
    }
    let mut balloon = None;
    let mut changed = false;
    let mut accepted = true;
    TAPPS.with_borrow_mut(|t| {
        // A GUID icon is identified by its GUID alone: H.NotifyIcon (Wave Link) sends modify, set version and delete with
        // hWnd = 0 and uID = 0. Without a GUID, window and id identify the icon (#688).
        let pos = if guid != [0; 16] {
            t.iter().position(|x| x.guid == guid)
        } else {
            t.iter().position(|x| x.hwnd == h && x.uid == uid && x.guid == guid)
        };
        if guid != [0; 16] && pos.is_some_and(|i| !owns_guid(&t[i], h)) {
            accepted = false; // another program's GUID icon
            return;
        }
        match (op, pos) {
            (2, Some(i)) => {
                destroy_icon(t.remove(i).icon);
                changed = true;
            }
            (4, Some(i)) => t[i].ver = u(808),
            (0 | 1, _) => {
                let i = match pos {
                    Some(i) => i,
                    None if op == 1 => {
                        accepted = false; // modify of an icon we never saw: the program adds it then
                        return;
                    }
                    None => {
                        let exe = exe_of(h);
                        let n = exe.rsplit('\\').next().unwrap_or("");
                        if (n == "explorer.exe" && own_icon(&guid)) || n == "topbar.exe" || (n == "onedrive.exe" && hide_onedrive()) {
                            return; // the system's own icons are drawn by the bar itself
                        }
                        let pid = window_pid(h);
                        if let Some(j) = t.iter().position(|x| added_again(x, pid, n, uid, &guid) && window_pid(x.hwnd) == pid) {
                            t[j].guid = guid;
                            j
                        } else {
                            t.push(TIcon { hwnd: h, uid, guid, pid, icon: null_mut(), cb: 0, ver: 0, hidden: false, tip: String::new(), key: n.to_string(), exe: exe.clone(), changed: [0; 3] });
                            changed = true;
                            t.len() - 1
                        }
                    }
                };
                let x = &mut t[i];
                if !h.is_null() {
                    // the owner recreated its window: NIM_ADD or NIM_MODIFY carries the new handle
                    x.hwnd = h;
                    x.uid = uid;
                }
                if flags & 1 != 0 {
                    x.cb = u(24);
                }
                if flags & 2 != 0 {
                    // hIcon = 0 is the off half of a blink, not a no-op: the icon is cleared (#624)
                    let raw = u(28) as i32 as isize as HICON;
                    let ic = if raw.is_null() { null_mut() } else { CopyIcon(raw) };
                    if raw.is_null() == ic.is_null() && (!ic.is_null() || !x.icon.is_null()) {
                        if !x.icon.is_null() {
                            destroy_icon(x.icon);
                            x.changed = [x.changed[1], x.changed[2], windows_sys::Win32::System::SystemInformation::GetTickCount()];
                        }
                        x.icon = ic;
                        changed = true;
                    }
                }
                if flags & 4 != 0 {
                    let w: Vec<u16> = d[32..288].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
                    let tip = String::from_utf16_lossy(&w);
                    changed |= x.tip != tip;
                    x.tip = tip;
                }
                if flags & 8 != 0 && u(292) & 1 != 0 {
                    let hidden = u(288) & 1 != 0; // NIS_HIDDEN
                    changed |= x.hidden != hidden;
                    x.hidden = hidden;
                }
                // a balloon: it becomes a notification of the app that owns the icon
                balloon = notify::parse_balloon(d).map(|b| (b, x.hwnd, x.uid));
            }
            _ => {}
        }
    });
    if let Some((b, hwnd, uid)) = balloon {
        balloon_note(&b, hwnd, uid);
    }
    (accepted, changed)
}

/// A tray balloon as a note: the app's own face and name; a click on it is a click on the balloon.
unsafe fn balloon_note(b: &notify::Balloon, hwnd: HWND, uid: u32) {
    use notify::{App, AppIcon, Note, Target};
    let exe = exe_of(hwnd);
    let name = if exe.is_empty() { b.title.clone() } else { notify::app_name(&exe) };
    let key = if exe.is_empty() { format!("window:{:x}", hwnd as usize) } else { exe.to_lowercase() };
    let icon = if exe.is_empty() { AppIcon::Winrust } else { AppIcon::Exe(exe) };
    let (title, body) = if b.title.is_empty() { (name.clone(), b.text.clone()) } else { (b.title.clone(), b.text.clone()) };
    notify::post(Note::new(App { key, name, icon }, title, body).target(Target::Balloon { hwnd: hwnd as isize, uid }));
}

/// A click on a balloon's note: the app is told what Explorer tells it, `NIN_BALLOONUSERCLICK`, the way a click on its icon is.
pub(crate) unsafe fn balloon_click(hwnd: isize, uid: u32) {
    let Some((cb, ver)) = TAPPS.with_borrow(|t| t.iter().find(|x| x.hwnd as isize == hwnd && x.uid == uid).map(|x| (x.cb, x.ver))) else { return };
    if cb == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    AllowSetForegroundWindow(pid); // so the app can bring its window to the front
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    const NIN_BALLOONUSERCLICK: u32 = 0x405;
    if ver >= 4 {
        PostMessageW(hwnd, cb, ((pt.x as u32 & 0xffff) | (pt.y as u32) << 16) as usize, (NIN_BALLOONUSERCLICK | (uid & 0xffff) << 16) as isize);
    } else {
        PostMessageW(hwnd, cb, uid as usize, NIN_BALLOONUSERCLICK as isize);
    }
}

/// A Shell_NotifyIconGetRect request (WM_COPYDATA, dwData 3): the icon asked about and which corner of its rectangle.
#[derive(Debug, PartialEq)]
pub(crate) struct IconQuery {
    /// 1 = top left corner, 2 = bottom right corner.
    corner: u32,
    hwnd: HWND,
    uid: u32,
    guid: [u8; 16],
}

/// The request Windows sends (32-bit handles for every app): u32 signature 0x34753423, u32 corner, u32 cbSize, u32 padding,
/// u32 hWnd@16, u32 uID@20, GUID@24. None for anything else.
pub(crate) fn parse_icon_query(d: &[u8]) -> Option<IconQuery> {
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    if d.len() < 40 || u(0) != 0x3475_3423 || !matches!(u(4), 1 | 2) {
        return None;
    }
    Some(IconQuery { corner: u(4), hwnd: u(16) as i32 as isize as HWND, uid: u(20), guid: d[24..40].try_into().unwrap() })
}

/// left, top, right, bottom in screen pixels.
type ScreenRect = (i32, i32, i32, i32);

thread_local! {
    /// The icon of the hidden icons panel clicked last, and its cell on the screen: where `Shell_NotifyIconGetRect` puts it.
    static PANEL_CLICK: Cell<(usize, u32, ScreenRect)> = const { Cell::new((0, 0, (0, 0, 0, 0))) };
}

/// Where the icon of the query is on the screen (left, top, right, bottom): its button on the bar, its cell in the panel that
/// was clicked last, else the arrow that opens the panel. None if no such icon is known.
unsafe fn icon_rect(q: &IconQuery) -> Option<(i32, i32, i32, i32)> {
    let (i, hwnd, uid) = TAPPS.with_borrow(|t| {
        let by_guid = q.guid != [0; 16];
        let i = t.iter().position(|x| if by_guid { x.guid == q.guid } else { x.hwnd == q.hwnd && x.uid == q.uid })?;
        Some((i, t[i].hwnd, t[i].uid))
    })?;
    // clicked last in the panel or on another monitor's bar: there
    let (h, u, r) = PANEL_CLICK.get();
    if h == hwnd as usize && u == uid {
        return Some(r);
    }
    let key = match bar_idx().iter().position(|&b| b == i) {
        Some(slot) => TAPP + slot as i32 + 1, // the same key click() works out for the button
        None => TAPP,
    };
    anchor(key).map(|a| a.button)
}

/// The answer to a request for one corner: MAKELONG(x, y) in screen pixels.
fn rect_reply(corner: u32, r: (i32, i32, i32, i32)) -> LRESULT {
    let (x, y) = if corner == 1 { (r.0, r.1) } else { (r.2, r.3) };
    ((x as i16 as u16 as u32) | (y as i16 as u16 as u32) << 16) as LRESULT
}

/// What ITaskbarList asks of the task band, applied to `skip`: DeleteTab (HSHELL_WINDOWDESTROYED for a window that lives
/// on) takes the window's button away, AddTab (HSHELL_WINDOWCREATED) gives it back. Closed windows are forgotten.
/// true = the window's button comes or goes.
fn taskband(skip: &mut Vec<HWND>, code: WPARAM, w: HWND, alive: impl Fn(HWND) -> bool) -> bool {
    skip.retain(|&x| alive(x));
    let had = skip.contains(&w);
    match code {
        2 if !had && alive(w) => skip.push(w),
        1 if had => skip.retain(|&x| x != w),
        _ => return false,
    }
    true
}

pub(crate) unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == badges::SET_OVERLAY {
        badges::set_overlay(wp as HWND, lp as HICON);
        return 0;
    }
    if msg != 0 && msg == SH_MSG.get() {
        // ITaskbarList on the task band we named in TaskbandHWND. Tauri's skipTaskbar works this way, and Tauri sends it again
        // when the bar announces itself (TaskbarCreated), so a restarted bar learns it too.
        if SKIP.with_borrow_mut(|s| taskband(s, wp, lp as HWND, |x| IsWindow(x) != 0)) {
            let bar = BAR.load(Relaxed) as HWND;
            if !bar.is_null() && !WIN_DIRTY.replace(true) {
                SetTimer(bar, 8, 30, None);
            }
        }
        return 0;
    }
    if msg == WM_COPYDATA {
        // any process may send this (it passes UIPI), so nothing is read before the pointer and the length are known (#423)
        let Some(c) = (lp as *const Cds).as_ref() else { return 0 };
        if c.dw == 1 && let Some(d) = copy_payload(c, TRAY_DATA) {
            let (accepted, changed) = tray_request(d);
            if changed {
                crate::bars::invalidate_all();
            }
            return accepted as LRESULT;
        }
        if c.dw == 3 && let Some(d) = copy_payload(c, 40) {
            // Shell_NotifyIconGetRect: apps (Tauri tray-icon, Epic Games Launcher) ask where an icon is before they open a menu
            if let Some(q) = parse_icon_query(d)
                && let Some(r) = icon_rect(&q)
            {
                return rect_reply(q.corner, r);
            }
        }
        // SHAppBarMessage (our own bar's work-area reservation, ABM_SETSTATE...) also goes to "Shell_TrayWnd": hand it to explorer's
        // with a timeout: a hung explorer must not freeze the bar
        let mut r = 0usize;
        SendMessageTimeoutW(find_other("Shell_TrayWnd"), msg, wp, lp, SMTO_ABORTIFHUNG, 2000, &mut r);
        return r as LRESULT;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

thread_local! {
    static LAST_CLICK: Cell<(usize, u32, u32)> = const { Cell::new((0, 0, 0)) }; // (icon window, icon id, tick) of the last left click
}

/// The tray icon of a running program, by its exe (lower-case full path, as pins and `exe_of` have it): what a click on its pin
/// uses when the program has no window open.
pub(crate) fn tray_icon_of(exe: &str) -> Option<(HWND, u32, u32, u32)> {
    if exe.is_empty() {
        return None;
    }
    TAPPS.with_borrow(|t| t.iter().find(|x| x.exe == exe && x.cb != 0).map(|x| (x.hwnd, x.uid, x.cb, x.ver)))
}

// ---------- a program that asks for attention with no button on the bar (#632) ----------

/// The processes of the windows in `flash` that no button stands for: all the user can be shown of them is their tray icon.
fn hidden_askers(flash: &[HWND], has_button: impl Fn(HWND) -> bool, pid_of: impl Fn(HWND) -> u32) -> Vec<u32> {
    flash.iter().copied().filter(|&w| !has_button(w)).map(pid_of).filter(|&p| p != 0).collect()
}

fn has_button(w: HWND) -> bool {
    BTNS.with_borrow(|b| b.iter().any(|b| b.wins.contains(&w)))
}

/// The processes whose tray icons wear the dot now; none while the switch is off.
pub(crate) fn asking() -> Vec<u32> {
    if !i18n::style::TRAY_DOT.get() {
        return Vec::new();
    }
    // SAFETY: a plain query of a window.
    FLASH.with_borrow(|f| hidden_askers(f, has_button, |w| unsafe { window_pid(w) }))
}

/// The user went to the program through its icon: it has been seen.
unsafe fn calm(pid: u32) {
    if asking().contains(&pid) {
        FLASH.with_borrow_mut(|f| f.retain(|&w| has_button(w) || window_pid(w) != pid));
        bars::invalidate_all();
    }
}

/// Posts the same messages explorer would for a click on the icon; the app shows its own window or menu.
pub(crate) unsafe fn tray_click(t: (HWND, u32, u32, u32), left: bool) {
    let (hwnd, uid, cb, ver) = t;
    if cb == 0 || hwnd.is_null() {
        return;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if left {
        calm(pid);
    }
    AllowSetForegroundWindow(pid); // so the app can bring its popup menu to the front
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let post = |ev: u32| {
        if ver >= 4 {
            PostMessageW(hwnd, cb, ((pt.x as u32 & 0xffff) | (pt.y as u32) << 16) as usize, (ev | (uid & 0xffff) << 16) as isize);
        } else {
            PostMessageW(hwnd, cb, uid as usize, ev as isize);
        }
    };
    // what Explorer sends: the raw button messages always, plus NIN_SELECT / WM_CONTEXTMENU for version 4. Many apps open
    // only on the button-up or the double click (Steam), so NIN_SELECT alone left them dead (#115).
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount();
    let prev = if left { LAST_CLICK.replace((hwnd as usize, uid, now)) } else { (0, 0, 0) };
    let double = left && (prev.0, prev.1) == (hwnd as usize, uid) && now.wrapping_sub(prev.2) <= GetDoubleClickTime();
    if double {
        LAST_CLICK.set((0, 0, 0)); // a third click starts a new pair
    }
    match (left, ver >= 4) {
        (true, v4) => {
            [WM_LBUTTONDOWN, WM_LBUTTONUP].into_iter().for_each(post);
            if v4 { post(0x400); } // NIN_SELECT
            if double { post(WM_LBUTTONDBLCLK); }
        }
        (false, v4) => {
            [WM_RBUTTONDOWN, WM_RBUTTONUP].into_iter().for_each(post);
            if v4 { post(WM_CONTEXTMENU); }
        }
    }
}

/// Indices into TAPPS of the icons kept on the bar; the rest live in the chevron flyout.
pub(crate) fn bar_idx() -> Vec<usize> {
    let shown = SHOWN.with_borrow(|s| s.clone());
    TAPPS.with_borrow(|t| {
        let mut v: Vec<usize> = t.iter().enumerate().filter(|(_, x)| !x.hidden && shown.as_ref().is_some_and(|s| s.contains(&x.key))).map(|(i, _)| i).collect();
        in_order(&mut v, t);
        v
    })
}

// ---------- the order of the icons on the bar, as dragged (#821) ----------

thread_local! {
    /// The programs (exe names) in the order their icons were dragged into, `%APPDATA%\topbar-tray-order.txt`; empty: nothing was
    /// ever dragged, and the icons stand in the order their programs registered them, as before.
    static ORDERED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The tray icon held with the left button: a click when it comes up without having moved.
    pub(crate) static TRAY_DRAG: RefCell<Option<TrayDrag>> = const { RefCell::new(None) };
}

pub(crate) struct TrayDrag {
    pub(crate) key: String,
    pub(crate) start: (i32, i32),
    pub(crate) moved: bool,
}

fn order_file() -> PathBuf {
    appdata_file("topbar-tray-order.txt")
}

/// The saved order, at the start.
pub(crate) fn load_order() {
    ORDERED.set(std::fs::read_to_string(order_file()).unwrap_or_default().lines().map(str::to_string).collect());
}

/// Puts indices into `t` in the saved order. A program the order does not name comes after the named ones, in the order it
/// registered; so a new one is always at the end.
fn in_order(v: &mut [usize], t: &[TIcon]) {
    ORDERED.with_borrow(|o| {
        if !o.is_empty() {
            v.sort_by_key(|&i| o.iter().position(|k| *k == t[i].key).unwrap_or(usize::MAX));
        }
    });
}

/// Moves `key` to where `target` stands: after it when it came from before it, before it when it came from behind.
fn move_key(list: &mut Vec<String>, key: &str, target: &str) -> bool {
    let at = |l: &[String], k: &str| l.iter().position(|x| x == k);
    let (Some(from), Some(to)) = (at(list, key), at(list, target)) else { return false };
    let k = list.remove(from);
    list.insert(to, k);
    from != to
}

/// The key of the program whose icon stands in slot `h` of a whole bar's tray; None for anything else (the arrow too).
pub(crate) fn tray_key(h: i32) -> Option<String> {
    let slot = usize::try_from(h - TAPP).ok().filter(|s| (1..100).contains(s))?;
    bar_idx().get(slot - 1).and_then(|&i| TAPPS.with_borrow(|t| t.get(i).map(|x| x.key.clone())))
}

/// The icon of `key` was dragged onto the one of `target`: it takes its place. True when something moved.
pub(crate) fn drag_icon(key: &str, target: &str) -> bool {
    let shown: Vec<String> = TAPPS.with_borrow(|t| bar_idx().into_iter().map(|i| t[i].key.clone()).collect());
    let mut order = ORDERED.with_borrow(Clone::clone);
    for k in shown {
        if !order.contains(&k) {
            order.push(k);
        }
    }
    let moved = move_key(&mut order, key, target);
    if moved {
        ORDERED.set(order);
    }
    moved
}

/// The drag is over: the order is kept for the next start.
pub(crate) fn save_order() {
    let _ = std::fs::write(order_file(), ORDERED.with_borrow(|o| o.join("\n")));
}
/// Indices into TAPPS of the icons only the flyout shows (everything not kept on the bar).
pub(crate) fn over_idx() -> Vec<usize> {
    let bar = bar_idx();
    TAPPS.with_borrow(|t| {
        let mut v: Vec<usize> = (0..t.len()).filter(|i| !t[*i].hidden && !bar.contains(i)).collect();
        in_order(&mut v, t);
        v
    })
}

/// `key` before `before` in the list, or at its end.
fn put_before(list: &mut Vec<String>, key: &str, before: Option<&str>) {
    list.retain(|k| k != key);
    let at = before.and_then(|b| list.iter().position(|k| k == b)).unwrap_or(list.len());
    list.insert(at, key.to_string());
}

/// The icon of the panel with this token was dropped before that one (`None`: at the end); the order is kept.
fn panel_put(token: usize, before: Option<usize>) {
    let mut shown = bar_idx();
    shown.extend(over_idx());
    let mut order = ORDERED.with_borrow(Clone::clone);
    let (key, before) = TAPPS.with_borrow(|t| {
        for k in shown.iter().map(|&i| &t[i].key) {
            if !order.contains(k) {
                order.push(k.clone());
            }
        }
        let of = |i: usize| t.get(i).map(|x| x.key.clone());
        (of(token), before.and_then(of))
    });
    if let Some(key) = key.filter(|k| Some(k) != before.as_ref()) {
        put_before(&mut order, &key, before.as_deref());
        ORDERED.set(order);
        save_order();
        ui::panel::refresh();
    }
}

/// Back to the icons a fresh install keeps on the bar: none (every tray icon in the chevron flyout), and the file that says
/// otherwise goes (after upstream #356).
pub(crate) fn reset_shown() {
    forget_shown(&appdata_file("topbar-tray.txt"));
    let _ = std::fs::remove_file(order_file());
    ORDERED.set(Vec::new());
}

fn forget_shown(file: &std::path::Path) {
    let _ = std::fs::remove_file(file);
    SHOWN.set(None);
}
pub(crate) fn toggle_shown(key: &str) {
    let mut cur = SHOWN.with_borrow(|s| s.clone()).unwrap_or_else(|| TAPPS.with_borrow(|t| bar_idx().into_iter().map(|i| t[i].key.clone()).collect()));
    match cur.iter().position(|k| k == key) {
        Some(p) => drop(cur.remove(p)),
        None => cur.push(key.to_string()),
    }
    let _ = std::fs::write(appdata_file("topbar-tray.txt"), cur.join("\n"));
    SHOWN.set(Some(cur));
}

/// What a list says of a tray icon: its own hint (the first line that says something), else `name`.
pub(crate) fn icon_label(tip: &str, name: &str) -> String {
    tip.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(name).to_string()
}

/// Right click on the arrow: every program with a tray icon as a row, a check mark on those kept on the bar; a click on a row
/// moves the program's icons between the bar and the panel, as a middle click on the icon does (#402, #477).
pub(crate) unsafe fn tray_list() {
    use ui::menu::Item;
    let Some(a) = anchor(TAPP) else { return };
    let shown = SHOWN.with_borrow(|s| s.clone()).unwrap_or_default();
    let (mut keys, mut items): (Vec<String>, Vec<Item>) = (Vec::new(), Vec::new());
    TAPPS.with_borrow(|t| {
        // a program's icons are one choice (they move together), as on the other monitors' list
        for x in t.iter().filter(|x| !x.hidden) {
            if keys.contains(&x.key) {
                continue;
            }
            let name = if x.exe.is_empty() { x.key.clone() } else { notify::app_name(&x.exe) };
            items.push(Item::new("", icon_label(&x.tip, &name)).pic(wicon(x.icon)).check(shown.contains(&x.key)));
            keys.push(x.key.clone());
        }
    });
    if items.is_empty() {
        return;
    }
    menus::tray_menu(items, a, move |i| {
        if let Some(k) = keys.get(i) {
            toggle_shown(k);
            // SAFETY: invalidating our own bar windows.
            unsafe { bars::invalidate_all() };
        }
    });
}

// ---------- the tray on the other monitors: the chosen icons beside an arrow on every lighter bar ----------

thread_local! {
    /// The programs whose icons the lighter bars show (exe name, full path), four at most: one list for all of them, kept in
    /// `%ProgramData%\WinRust\tray-other-monitors-icons.txt` beside the switch that turns the feature on. `None`: not read yet.
    static SHOWN2: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) };
    /// The icons of chosen programs that have closed, by path: read from the file once.
    static AWAY_ICONS: RefCell<HashMap<String, HICON>> = RefCell::new(HashMap::new());
}

/// The list as its file holds it: a line for each program, `exe name<TAB>full path`.
pub(crate) fn parse_picks(text: &str) -> Vec<(String, String)> {
    let line = |l: &str| l.split_once('\t').map_or_else(|| (l.trim().to_string(), String::new()), |(k, p)| (k.trim().to_string(), p.trim().to_string()));
    text.lines().map(line).filter(|p| !p.0.is_empty()).take(ui::tray_pick::MAX).collect()
}

/// Switches a program on the list (`path`: its exe, for when it has closed). false = it is not on it and the list is full.
pub(crate) fn toggle_pick(list: &mut Vec<(String, String)>, key: &str, path: &str) -> bool {
    match list.iter().position(|p| p.0 == key) {
        Some(i) => drop(list.remove(i)),
        None if list.len() < ui::tray_pick::MAX => list.push((key.to_string(), path.to_string())),
        None => return false,
    }
    true
}

/// An icon is blinking: its program has changed its picture three times in a row no more than .8 s apart (a messenger's unread
/// flicker is about half a second), the last time no longer than 1.2 s ago. An icon that redraws itself once a second (a
/// network meter, a clock) is not.
pub(crate) fn blinks(changed: [u32; 3], now: u32) -> bool {
    changed[0] != 0 && now.wrapping_sub(changed[2]) <= 1200 && changed[2].wrapping_sub(changed[1]) <= 800 && changed[1].wrapping_sub(changed[0]) <= 800
}

/// The programs chosen for the lighter bars.
pub(crate) fn picks() -> Vec<(String, String)> {
    SHOWN2.with_borrow_mut(|s| s.get_or_insert_with(|| i18n::data_file("tray-other-monitors-icons.txt").and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse_picks(&t)).unwrap_or_default()).clone())
}

/// Indices into TAPPS of the icons a lighter bar shows: those of the chosen programs, four at most.
pub(crate) fn tray2_idx() -> Vec<usize> {
    let picks = picks();
    TAPPS.with_borrow(|t| {
        let mut v: Vec<usize> = t.iter().enumerate().filter(|(_, x)| !x.hidden && picks.iter().any(|p| p.0 == x.key)).map(|(i, _)| i).collect();
        in_order(&mut v, t);
        v.truncate(ui::tray_pick::MAX);
        v
    })
}

/// A row of the menu was clicked: the program's icons come to the lighter bars or leave them.
fn tray2_pick(key: &str) {
    let mut list = picks();
    let path = TAPPS.with_borrow(|t| t.iter().find(|x| x.key == key).map(|x| x.exe.clone())).unwrap_or_default();
    if !toggle_pick(&mut list, key, &path) {
        return;
    }
    if let Some(f) = i18n::data_file("tray-other-monitors-icons.txt") {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, list.iter().map(|(k, p)| format!("{k}\t{p}\n")).collect::<String>());
    }
    SHOWN2.set(Some(list));
    // SAFETY: invalidating our own bar windows.
    unsafe { bars::invalidate_all() };
}

/// A fifth icon was asked for.
fn tray2_refuse() {
    let text = t!(
        "Здесь помещается до 4 значков. Сначала выключите один.",
        "Up to 4 icons fit here. Turn one off first.",
        ja: "ここに置けるのは 4 個までです。先に 1 つオフにしてください。",
        pt: "Cabem até 4 ícones aqui. Desative um primeiro.",
        zh: "这里最多放 4 个图标。请先关闭一个。"
    );
    // SAFETY: a toast over the bar the menu came from.
    unsafe { say(text) };
}

/// The menu's rows, read afresh while it is open: every program with a tray icon (its icons are one choice), then the chosen
/// ones that are not running.
fn tray2_rows() -> Vec<ui::tray_pick::Row> {
    use ui::tray_pick::Row;
    let picks = picks();
    let on = |key: &str| picks.iter().any(|p| p.0 == key);
    let mut rows: Vec<Row> = Vec::new();
    TAPPS.with_borrow(|t| {
        for x in t.iter().filter(|x| !x.hidden) {
            if rows.iter().any(|r| r.key == x.key) {
                continue;
            }
            let name = if x.exe.is_empty() { x.key.clone() } else { notify::app_name(&x.exe) };
            let sub = icon_label(&x.tip, &x.key);
            rows.push(Row { key: x.key.clone(), name, sub, icon: wicon(x.icon), on: on(&x.key), away: false });
        }
    });
    for (key, path) in picks.iter().filter(|p| !rows.iter().any(|r| r.key == p.0)).cloned().collect::<Vec<_>>() {
        let name = if path.is_empty() { key.clone() } else { notify::app_name(&path) };
        let sub = t!("Закрыто · вернётся при запуске", "Closed · returns when it starts", ja: "終了 · 起動すると戻ります", pt: "Fechado · volta ao iniciar", zh: "已关闭 · 启动后恢复").to_string();
        // the shell pumps messages while it loads: the cache is not borrowed meanwhile (see `icons::cached_icon`)
        let had = AWAY_ICONS.with_borrow(|m| m.get(&path).copied());
        let icon = had.unwrap_or_else(|| {
            // SAFETY: the shell reads the file's icon; the handle lives as long as the bar.
            let ic = if path.is_empty() { null_mut() } else { unsafe { item_icon(&path, 32) } };
            AWAY_ICONS.with_borrow_mut(|m| *m.entry(path.clone()).or_insert(ic))
        });
        rows.push(Row { key, name, sub, icon: wicon(icon), on: true, away: true });
    }
    rows
}

/// The arrow of a lighter bar was clicked: its menu of tray icons opens, or closes.
pub(crate) unsafe fn tray2_toggle() {
    ui::panel::toggle(ui::panel::Id::Tray, || {
        let a = anchor(TAPP2)?;
        let scale = bars::cur().map_or(SCALE.get(), |b| b.scale.get());
        let room = if a.side == Side::Bottom { a.bar.1 - a.origin.1 } else { a.screen.1 } as f32 / scale - 24.0;
        Some((Box::new(ui::tray_pick::TrayPick::new(tray2_rows, tray2_pick, tray2_refuse, room)), a))
    });
}

/// A click on icon `slot` (0..) of a lighter bar: it goes to the program as a click in the main tray does.
pub(crate) unsafe fn tray2_click(slot: usize, left: bool) {
    let Some(t) = tray2_idx().get(slot).and_then(|&i| TAPPS.with_borrow(|t| t.get(i).map(|x| (x.hwnd, x.uid, x.cb, x.ver)))) else { return };
    // before the click: the program asks where its icon is as it opens its menu, and it is here, not on the main bar
    if let Some(a) = anchor(TAPP2 + slot as i32 + 1) {
        PANEL_CLICK.set((t.0 as usize, t.1, a.button));
    }
    tray_click(t, left);
}

/// A click on an icon of the main bar: it is where the program will find it (not where it was clicked last elsewhere).
pub(crate) fn forget_click() {
    PANEL_CLICK.set((0, 0, (0, 0, 0, 0)));
}

// ---------- the hidden icons panel (the chevron): every icon, clicks work as in the real tray ----------

/// The icons the panel shows, read afresh while it is open (programs add and drop their icons any time).
fn panel_cells() -> Vec<ui::tray_popup::Cell> {
    let (over, asking) = (over_idx(), asking());
    TAPPS.with_borrow(|t| {
        over.iter()
            .map(|&i| ui::tray_popup::Cell { icon: wicon(t[i].icon), tip: t[i].tip.clone(), token: i, dot: asking.contains(&t[i].pid) })
            .collect()
    })
}

/// Whether a click on a tray icon moves it between the bar and the panel instead of going to its program: the middle button, or
/// Ctrl+left for a touchpad that has none (#402).
pub(crate) fn moves_icon(middle: bool, left: bool, ctrl: bool) -> bool {
    middle || (left && ctrl)
}

/// A click on an icon of the panel (`cell`: its rectangle on the screen): left and right go to its program, middle (or Ctrl+left)
/// moves it onto the bar. The panel is still open (#396).
fn panel_click(token: usize, b: ui::panel::Button, cell: (i32, i32, i32, i32)) {
    use ui::panel::Button;
    let icon = TAPPS.with_borrow(|t| t.get(token).map(|x| ((x.hwnd, x.uid, x.cb, x.ver), x.key.clone())));
    let Some((t, key)) = icon else { return };
    // SAFETY: posts the click to the program's own window; reads the Ctrl key (still down: this runs within the click).
    unsafe {
        if moves_icon(b == Button::Middle, b == Button::Left, GetAsyncKeyState(VK_CONTROL as i32) < 0) {
            toggle_shown(&key);
            bars::invalidate_all(); // the bar has it at once
            return ui::panel::refresh(); // and the panel closes the gap it left
        }
        PANEL_CLICK.set((t.0 as usize, t.1, cell)); // before the click: the program asks where the icon is as it opens its menu
        // the program takes the focus for its menu or window: the panel is lent to it instead of closing on that
        let mut pid = 0u32;
        GetWindowThreadProcessId(t.0, &mut pid);
        ui::panel::lend(pid);
        tray_click(t, b == Button::Left);
    }
}

/// The arrow on the bar was clicked: open the panel of hidden icons, or close it.
pub(crate) unsafe fn tray_toggle() {
    ui::panel::toggle(ui::panel::Id::Tray, || {
        let a = anchor(TAPP)?;
        Some((Box::new(ui::tray_popup::TrayPanel::new(panel_cells, panel_click, panel_put)), a))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether what the bar draws changed.
    unsafe fn tray_msg(d: &[u8]) -> bool {
        tray_request(d).1
    }

    #[test]
    fn a_modify_before_add_is_answered_with_no_so_the_program_adds_its_icon() {
        unsafe {
            let w = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, -28000, -24700, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let send = |op: u8, uid: u8| {
                let mut m = vec![0u8; TRAY_DATA];
                m[4] = op;
                m[12..16].copy_from_slice(&(w as isize as i32).to_le_bytes());
                m[16] = uid;
                tray_request(&m)
            };
            TAPPS.set(Vec::new());
            assert_eq!(send(1, 5), (false, false), "an unknown icon cannot be modified");
            assert_eq!(send(0, 5), (true, true));
            assert_eq!(send(1, 5), (true, false), "now it is there");
            assert_eq!(send(2, 6), (true, false), "deleting an icon that is not there is no failure");
            TAPPS.set(Vec::new());
            DestroyWindow(w);
        }
    }

    #[test]
    fn a_dropped_icon_goes_before_the_other_or_to_the_end() {
        let put = |key: &str, before: Option<&str>| {
            let mut v = ["a", "b", "c", "d"].map(String::from).to_vec();
            put_before(&mut v, key, before);
            v.concat()
        };
        assert_eq!([put("d", Some("b")), put("a", Some("d")), put("b", None), put("c", Some("gone"))], ["adbc", "bcad", "acdb", "abdc"]);
    }

    fn query(sig: u32, corner: u32) -> Vec<u8> {
        let mut d = [sig, corner, 40, 0, 0x1234, 7].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        d.extend(0..16u8); // the GUID
        d
    }

    #[test]
    fn the_notify_window_spans_the_tray_to_the_clock_across_the_bar() {
        let bar = (100, 1032, 2020, 1080); // a bottom bar on a monitor that starts at x = 100
        let n = notify_rect((1600, 2000), bar, false);
        assert_eq!((n.left, n.top, n.right, n.bottom), (1500, 0, 1900, 48));
        let side = (0, 0, 56, 1080); // a bar on the left or right edge runs downwards
        let n = notify_rect((700, 1060), side, true);
        assert_eq!((n.left, n.top, n.right, n.bottom), (0, 700, 56, 1060));
    }

    #[test]
    fn reset_brings_the_tray_back_to_no_icon_kept_on_the_bar() {
        let file = std::env::temp_dir().join(format!("winrust-tray-reset-{}.txt", std::process::id()));
        std::fs::write(&file, "a.exe\nb.exe").unwrap();
        SHOWN.set(Some(vec!["a.exe".to_string()]));
        forget_shown(&file);
        assert!(!file.exists(), "the saved choice is gone");
        assert!(SHOWN.with_borrow(Option::is_none), "and so is the one in memory");
    }
    #[test]
    fn get_rect_request_is_parsed_and_answered() {
        for corner in [1, 2] {
            let q = parse_icon_query(&query(0x3475_3423, corner)).unwrap();
            assert_eq!((q.corner, q.hwnd as usize, q.uid, q.guid[15]), (corner, 0x1234, 7, 15));
        }
        assert_eq!(parse_icon_query(&query(0x1111_1111, 1)), None, "somebody else's signature");
        assert_eq!(parse_icon_query(&query(0x3475_3423, 3)), None, "an unknown corner");
        assert_eq!(parse_icon_query(&query(0x3475_3423, 1)[..39]), None, "too short");
        // MAKELONG(x, y), negative coordinates (a monitor on the left) keep their 16 bits
        assert_eq!(rect_reply(1, (100, 200, 300, 400)), 100 | 200 << 16);
        assert_eq!(rect_reply(2, (100, 200, 300, 400)), 300 | 400 << 16);
        assert_eq!(rect_reply(1, (-5, 2, 0, 0)), 0xfffb | 2 << 16);
    }

    #[test]
    fn a_tray_icon_moves_on_a_middle_click_or_ctrl_and_left() {
        assert!(moves_icon(true, false, false) && moves_icon(true, false, true));
        assert!(moves_icon(false, true, true), "a touchpad has no middle button");
        assert!(!moves_icon(false, true, false), "a plain left click goes to the program");
        assert!(!moves_icon(false, false, true), "Ctrl and right click is the program's menu");
    }

    #[test]
    fn a_row_of_the_arrows_list_says_the_icons_hint_or_the_programs_name() {
        assert_eq!(icon_label("Telegram\r\n2 unread chats", "telegram.exe"), "Telegram", "the first line");
        assert_eq!(icon_label("\n  Volume: 40%  \n", "x"), "Volume: 40%", "the first line that says something, trimmed");
        assert_eq!(icon_label("", "Discord"), "Discord");
        assert_eq!(icon_label(" \r\n\t", "discord.exe"), "discord.exe", "a hint of blanks is no hint");
    }

    #[test]
    fn a_null_or_short_copydata_is_dropped_before_anything_is_read() {
        let buf = vec![0u8; TRAY_DATA];
        let cds = |dw: usize, cb: u32, p: *const u8| Cds { dw, cb, p };
        unsafe {
            assert!(copy_payload(&cds(1, TRAY_DATA as u32, std::ptr::null()), TRAY_DATA).is_none(), "null pointer, full length");
            assert!(copy_payload(&cds(1, 0, std::ptr::null()), 40).is_none());
            assert!(copy_payload(&cds(1, TRAY_DATA as u32 - 1, buf.as_ptr()), TRAY_DATA).is_none(), "one byte short");
            assert!(copy_payload(&cds(1, 0, buf.as_ptr()), TRAY_DATA).is_none());
            assert_eq!(copy_payload(&cds(1, TRAY_DATA as u32, buf.as_ptr()), TRAY_DATA).map(<[u8]>::len), Some(TRAY_DATA));
            // a payload that gets past a caller's check but is short still ends in a return, not in an out-of-range slice
            assert!(!tray_msg(&[]) && !tray_msg(&buf[..TRAY_DATA - 1]) && !tray_msg(&buf[..21]));
        }
    }

    #[test]
    fn an_icon_change_is_reported_at_once_and_an_empty_icon_clears_it() {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{LoadIconW, IDI_APPLICATION};
            let mut d = vec![0u8; TRAY_DATA];
            d[16..20].copy_from_slice(&7u32.to_le_bytes());
            let message = |op: u8, flags: u8, icon: isize| {
                let mut m = d.clone();
                m[4] = op;
                m[20] = flags;
                m[28..32].copy_from_slice(&(icon as i32).to_le_bytes());
                m
            };
            TAPPS.set(vec![TIcon { hwnd: null_mut(), uid: 7, guid: [0; 16], pid: 0, icon: null_mut(), cb: 0, ver: 0, hidden: false,
                tip: String::new(), key: "fixture".into(), exe: String::new(), changed: [0; 3] }]);
            assert!(!tray_msg(&message(1, 1, 0)), "a callback-only modify changes nothing drawn");
            assert!(!tray_msg(&message(1, 2, 0)), "an empty icon over no icon changes nothing");
            let icon = LoadIconW(null_mut(), IDI_APPLICATION) as isize;
            assert!(tray_msg(&message(1, 2, icon)), "a new icon reaches the bar at once (#545)");
            assert!(!TAPPS.with_borrow(|t| t[0].icon).is_null());
            assert!(tray_msg(&message(1, 2, 0)), "the off half of a blink (#624)");
            assert!(TAPPS.with_borrow(|t| t[0].icon).is_null());
            let mut hidden = message(1, 8, 0);
            hidden[288..292].copy_from_slice(&1u32.to_le_bytes()); // NIS_HIDDEN
            hidden[292..296].copy_from_slice(&1u32.to_le_bytes());
            assert!(tray_msg(&hidden) && TAPPS.with_borrow(|t| t[0].hidden));
            assert!(tray_msg(&message(2, 0, 0)) && TAPPS.with_borrow(|t| t.is_empty()));
            assert!(!tray_msg(&message(1, 2, icon)), "modify of an icon we never saw");
        }
    }

    /// Two hidden windows of this process, far off screen.
    unsafe fn two_windows() -> (HWND, HWND) {
        let make = || CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, -28000, -24900, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        let (a, b) = (make(), make());
        assert!(!a.is_null() && !b.is_null());
        (a, b)
    }

    #[test]
    fn an_app_that_adds_its_icon_from_a_new_window_gets_one_icon() {
        unsafe {
            let (a, b) = two_windows();
            let add = |w: HWND, uid: u32| {
                let mut m = vec![0u8; TRAY_DATA];
                m[12..16].copy_from_slice(&(w as isize as i32).to_le_bytes());
                m[16..20].copy_from_slice(&uid.to_le_bytes());
                m
            };
            TAPPS.set(Vec::new());
            assert!(tray_msg(&add(a, 3)));
            tray_msg(&add(b, 3)); // the same process and uid from a new window: the same icon (#799)
            assert_eq!(TAPPS.with_borrow(|t| (t.len(), t[0].hwnd)), (1, b));
            tray_msg(&add(a, 4)); // another uid is another icon
            assert_eq!(TAPPS.with_borrow(|t| t.len()), 2);
            // a retry asks the window without an icon, not the one whose icon is here
            TAPPS.with_borrow_mut(|t| t.retain(|x| x.hwnd == b));
            let asked = |w: HWND| {
                let mut m: MSG = zeroed();
                PeekMessageW(&mut m, w, WM_APP + 42, WM_APP + 42, PM_REMOVE) != 0
            };
            ask_missing(a, (WM_APP + 42) as LPARAM);
            ask_missing(b, (WM_APP + 42) as LPARAM);
            assert!(asked(a) && !asked(b));
            // Intel's program has one icon, whatever id it comes back with
            TAPPS.with_borrow(|t| {
                let (x, pid) = (&t[0], window_pid(b));
                assert!(added_again(x, pid, "intelgraphicssoftware.exe", 9, &[0; 16]));
                assert!(!added_again(x, pid, "other.exe", 9, &[0; 16]) && added_again(x, pid, "other.exe", 3, &[0; 16]));
                assert!(!added_again(x, pid + 4, "intelgraphicssoftware.exe", 3, &[0; 16]), "another process");
            });
            TAPPS.set(Vec::new());
            DestroyWindow(a);
            DestroyWindow(b);
        }
    }

    #[test]
    fn a_guid_icon_is_found_by_its_guid_alone() {
        unsafe {
            let (a, b) = two_windows();
            TAPPS.set(Vec::new());
            let mut d = vec![0u8; TRAY_DATA];
            d[944..960].copy_from_slice(&[7u8; 16]);
            let message = |window: HWND, op: u8, flags: u8| {
                let mut m = d.clone();
                m[4] = op;
                m[20] = flags;
                m[12..16].copy_from_slice(&(window as isize as i32).to_le_bytes());
                m
            };
            let state = |m: &mut Vec<u8>, hidden: u32| {
                m[288..292].copy_from_slice(&hidden.to_le_bytes()); // dwState: NIS_HIDDEN or not
                m[292..296].copy_from_slice(&1u32.to_le_bytes()); // dwStateMask
            };
            assert!(!tray_msg(&message(null_mut(), 0, 0x20)), "NIM_ADD without a window is refused");
            assert!(TAPPS.with_borrow(|t| t.is_empty()));
            // NIM_ADD with NIF_GUID | NIF_STATE, hidden: hWnd and uID are stored
            let mut add = message(a, 0, 0x20 | 0x08);
            add[16..20].copy_from_slice(&7u32.to_le_bytes());
            state(&mut add, 1);
            assert!(tray_msg(&add));
            assert!(TAPPS.with_borrow(|t| t.len() == 1 && t[0].hidden && t[0].hwnd == a && t[0].uid == 7));
            // NIM_MODIFY with only the GUID (hWnd = 0, uID = 0) makes the icon visible
            let mut show = message(null_mut(), 1, 0x20 | 0x08);
            state(&mut show, 0);
            assert!(tray_msg(&show), "showing a GUID icon reaches the bar at once");
            assert!(!TAPPS.with_borrow(|t| t[0].hidden));
            // a message that names another process's window cannot re-add, modify or delete the icon
            TAPPS.with_borrow_mut(|t| t[0].pid = 0xFFFF_FFFF);
            let mut rebind = message(b, 0, 0x20);
            state(&mut rebind, 0);
            assert!(!tray_msg(&rebind));
            let mut hide = message(b, 1, 0x20 | 0x08);
            state(&mut hide, 1);
            assert!(!tray_msg(&hide));
            assert!(!tray_msg(&message(b, 2, 0x20)));
            assert!(TAPPS.with_borrow(|t| t.len() == 1 && t[0].hwnd == a && !t[0].hidden));
            // its owner adding the icon again from a new window refreshes the handle
            TAPPS.with_borrow_mut(|t| t[0].pid = window_pid(a));
            assert!(!tray_msg(&rebind), "adding the same icon again changes nothing drawn");
            assert!(TAPPS.with_borrow(|t| t.len() == 1 && t[0].hwnd == b));
            // NIM_MODIFY with a new window refreshes the handle and the id too
            let mut moved = message(a, 1, 0x20);
            moved[16..20].copy_from_slice(&9u32.to_le_bytes());
            assert!(!tray_msg(&moved));
            assert!(TAPPS.with_borrow(|t| t.len() == 1 && t[0].hwnd == a && t[0].uid == 9));
            // NIM_SETVERSION with only the GUID
            let mut ver = message(null_mut(), 4, 0x20);
            ver[808..812].copy_from_slice(&4u32.to_le_bytes());
            assert!(!tray_msg(&ver));
            assert_eq!(TAPPS.with_borrow(|t| t[0].ver), 4);
            // NIM_DELETE with only the GUID (H.NotifyIcon sends hWnd = 0)
            assert!(tray_msg(&message(null_mut(), 2, 0x20)));
            assert!(TAPPS.with_borrow(|t| t.is_empty()));
            DestroyWindow(a);
            DestroyWindow(b);
        }
    }

    #[test]
    fn every_explorer_taskbar_is_one_and_the_auto_hide_mode_is_set_only_when_it_is_not_ours() {
        assert!(is_taskbar_class("Shell_TrayWnd") && is_taskbar_class("Shell_SecondaryTrayWnd"));
        assert!(!is_taskbar_class("topbar") && !is_taskbar_class("topbar_extra") && !is_taskbar_class("Progman"));
        assert!(autohide_needed(ABS_ALWAYSONTOP as usize), "the user's own mode: ours is to be set");
        assert!(autohide_needed(0));
        assert!(!autohide_needed(ABS_AUTOHIDE as usize) && !autohide_needed((ABS_AUTOHIDE | ABS_ALWAYSONTOP) as usize));
    }

    #[test]
    fn the_other_monitors_list_holds_four_programs_by_exe_and_a_fifth_is_refused() {
        let mut list = parse_picks("telegram.exe\tc:\\apps\\telegram.exe\r\n\r\nonedrive.exe\n");
        assert_eq!(list, [("telegram.exe".to_string(), r"c:\apps\telegram.exe".to_string()), ("onedrive.exe".to_string(), String::new())]);
        assert!(toggle_pick(&mut list, "discord.exe", r"c:\d\discord.exe") && toggle_pick(&mut list, "spotify.exe", ""));
        assert!(!toggle_pick(&mut list, "steam.exe", ""), "the fifth");
        assert_eq!(list.len(), 4);
        assert!(toggle_pick(&mut list, "telegram.exe", ""), "one of the four can always be switched off");
        assert!(toggle_pick(&mut list, "steam.exe", "") && list.last().unwrap().0 == "steam.exe");
        assert_eq!(parse_picks("a\nb\nc\nd\ne\n").len(), 4, "a file with more lines than fit");
        assert!(parse_picks("").is_empty());
    }

    #[test]
    fn an_icon_blinks_when_its_picture_changes_fast_and_not_when_it_is_redrawn_once_a_second() {
        assert!(blinks([1000, 1500, 2000], 2400), "a messenger's flicker");
        assert!(!blinks([1000, 1500, 2000], 3300), "it stopped");
        assert!(!blinks([1000, 2000, 3000], 3100), "a meter that redraws itself every second");
        assert!(!blinks([0, 1500, 2000], 2100) && !blinks([0; 3], 5), "two changes are not a blink yet");
        assert!(blinks([u32::MAX - 600, u32::MAX - 100, 400], 900), "the tick count wraps");
    }

    #[test]
    fn a_dragged_icon_takes_the_targets_place_and_a_new_program_goes_to_the_end() {
        let icon = |key: &str| TIcon { hwnd: null_mut(), uid: 0, guid: [0; 16], pid: 0, icon: null_mut(), cb: 0, ver: 0, hidden: false, tip: String::new(), key: key.into(), exe: String::new(), changed: [0; 3] };
        let keys = || bar_idx().into_iter().map(|i| TAPPS.with_borrow(|t| t[i].key.clone())).collect::<Vec<_>>();
        TAPPS.set(["a", "b", "c"].into_iter().map(icon).collect());
        SHOWN.set(Some(["c", "b", "a", "new"].map(String::from).to_vec()));
        assert_eq!(keys(), ["a", "b", "c"], "nothing was dragged: the order the programs registered in, not the list's");
        assert!(drag_icon("a", "c"));
        assert_eq!(keys(), ["b", "c", "a"]);
        assert!(drag_icon("a", "b"));
        assert_eq!(keys(), ["a", "b", "c"]);
        assert!(!drag_icon("a", "a") && !drag_icon("a", "gone"));
        assert!(drag_icon("c", "a"));
        TAPPS.with_borrow_mut(|t| t.insert(0, icon("new")));
        assert_eq!(keys(), ["c", "a", "b", "new"], "what the order does not name comes after");
        TAPPS.set(Vec::new());
        SHOWN.set(None);
        ORDERED.set(Vec::new());
    }

    #[test]
    fn only_a_window_with_no_button_makes_its_tray_icon_ask() {
        let (shown, hidden, gone) = (1 as HWND, 2 as HWND, 3 as HWND);
        let pid = |w: HWND| if w == gone { 0 } else { w as u32 * 10 };
        assert_eq!(hidden_askers(&[shown, hidden, gone], |w| w == shown, pid), [20]);
        assert!(hidden_askers(&[], |_| false, pid).is_empty());
    }

    #[test]
    fn delete_tab_hides_and_add_tab_brings_back() {
        let (a, b, gone) = (1 as HWND, 2 as HWND, 3 as HWND);
        let alive = |x: HWND| x != gone;
        let mut skip = vec![];
        assert!(taskband(&mut skip, 2, a, alive)); // DeleteTab
        assert!(!taskband(&mut skip, 2, a, alive)); // again (Tauri repeats it on TaskbarCreated): nothing new
        assert!(!taskband(&mut skip, 1, b, alive)); // AddTab of a window that kept its button
        assert!(!taskband(&mut skip, 2, gone, alive)); // a closed window
        assert!(!taskband(&mut skip, 4, a, alive)); // ActivateTab and the rest change nothing
        assert_eq!(skip, [a]);
        assert!(taskband(&mut skip, 1, a, alive)); // AddTab
        assert!(skip.is_empty());
        skip.push(gone);
        assert!(!taskband(&mut skip, 1, b, alive));
        assert!(skip.is_empty(), "closed windows are forgotten");
    }
}
