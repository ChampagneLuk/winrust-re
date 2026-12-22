//! Win+D without Explorer: minimize every app window, press again to bring the same windows back.
//! Used by reshell (keyboard hook) and rs-shell (when it is the shell).
use std::sync::Mutex;
use windows_sys::{
    core::BOOL,
    Win32::{Foundation::{HWND, LPARAM}, Graphics::Dwm::DwmGetWindowAttribute, UI::WindowsAndMessaging::*},
};

static HIDDEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());
/// The primary-monitor press has a list of its own: neither brings back what the other put away.
static HIDDEN_PRIMARY: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// What one press does, from what is on screen now and what the last press put away (a pure function, so it can be tested).
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// Minimize these (the visible app windows) and remember exactly them.
    Away(Vec<isize>),
    /// Bring back these: the remembered ones that are still there and still minimized.
    Back(Vec<isize>),
    Nothing,
}

/// Anything open on screen means "minimize": after a window was brought back by hand the old list must not turn the next
/// press into a silent "restore". With nothing open the remembered windows come back, and only those still minimized (a
/// window that is gone, or that was restored by hand, is left alone: `SW_RESTORE` would un-maximize it).
pub fn plan(visible: &[isize], remembered: &[isize], minimized: impl Fn(isize) -> bool) -> Plan {
    if !visible.is_empty() {
        return Plan::Away(visible.to_vec());
    }
    let back: Vec<isize> = remembered.iter().copied().filter(|&h| minimized(h)).collect();
    if back.is_empty() { Plan::Nothing } else { Plan::Back(back) }
}

fn is_minimized(h: isize) -> bool {
    unsafe { IsWindow(h as HWND) != 0 && IsIconic(h as HWND) != 0 }
}

fn visible_windows() -> Vec<isize> {
    let mut v: Vec<isize> = vec![];
    unsafe { EnumWindows(Some(collect), &mut v as *mut _ as LPARAM) };
    v
}

/// Every monitor's windows: the bar's Show desktop button, its menu, and Win+D unless it is set to the primary monitor.
pub fn toggle() {
    press(&HIDDEN, visible_windows());
}

/// Win+D: [`toggle`], or with the choice made (#1327) the same for the primary monitor's windows only; the windows of the
/// others are never touched. The choice is read at every press.
pub fn toggle_shortcut() {
    if crate::style::DESKTOP_PRIMARY.get() {
        press(&HIDDEN_PRIMARY, visible_windows().into_iter().filter(|&h| on_primary(h as HWND)).collect());
    } else {
        toggle();
    }
}

fn on_primary(h: HWND) -> bool {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow};
    // SAFETY: plain queries into a local.
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONULL), &mut mi) != 0 && mi.dwFlags & 1 != 0 // MONITORINFOF_PRIMARY
    }
}

fn press(list: &Mutex<Vec<isize>>, visible: Vec<isize>) {
    let mut hid = list.lock().unwrap();
    match plan(&visible, &hid, is_minimized) {
        // ShowWindowAsync: ShowWindow on another process's window waits for its message loop, and one hung app would freeze the caller
        Plan::Away(v) => {
            v.iter().for_each(|&h| unsafe { ShowWindowAsync(h as HWND, SW_MINIMIZE); });
            *hid = v;
        }
        Plan::Back(v) => {
            v.iter().for_each(|&h| unsafe { ShowWindowAsync(h as HWND, SW_RESTORE); });
            hid.clear();
        }
        Plan::Nothing => hid.clear(),
    }
}

/// True while the windows the last press put away are still minimized: what the bar's "Show desktop" button shows as pressed.
/// (The caller adds "and nothing else is open": a window opened since means the next press minimizes, not restores.)
pub fn away() -> bool {
    HIDDEN.lock().unwrap().iter().any(|&h| is_minimized(h))
}

/// The windows the last press put away, front to back (they were listed in z-order): the bar's Alt+Tab switcher puts them first,
/// the one that was in front at the head, so that a quick Alt+Tab from the desktop brings back what was there.
pub fn remembered() -> Vec<isize> {
    HIDDEN.lock().unwrap().clone()
}

/// A window belongs in the shell's lists (bar buttons, Alt+Tab, Win+D) with a title, or without one when it asks for a taskbar
/// button (apps that draw their own title bar, GPUI, leave it empty: dropping them looked like a crash, #566) or has an app's
/// frame, a system menu and a minimize box (a wxWidgets slicer's untitled main window: minimized, it had no button to come
/// back from, upstream #1007). As Windows' own taskbar lists it.
pub fn listed(title: bool, ex: u32, style: u32) -> bool {
    const APP_FRAME: u32 = WS_SYSMENU | WS_MINIMIZEBOX;
    title || ex & WS_EX_APPWINDOW != 0 || style & APP_FRAME == APP_FRAME
}

/// An owned window (a dialog) gets no button unless it asks for one, as on Windows' taskbar: VB6 and Delphi programs own their
/// main window by a hidden one (upstream #996).
pub fn owner_allows(owned: bool, ex: u32) -> bool {
    !owned || ex & WS_EX_APPWINDOW != 0
}

/// Extended styles of a window that belongs in the lists: not a tool window unless it asks for a button (WS_EX_APPWINDOW), and
/// never a tool window that cannot be activated: that is an overlay (a full-screen layer of a tray app), even with
/// WS_EX_APPWINDOW. Such apps also call ITaskbarList::DeleteTab, but one that did it before the bar started is only caught
/// here (#482). Win+D goes by the same rule as the bar (upstream #1145).
pub fn app_style(ex: u32) -> bool {
    let overlay = ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_NOACTIVATE != 0;
    (ex & WS_EX_TOOLWINDOW == 0 || ex & WS_EX_APPWINDOW != 0) && !overlay
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let mut cloaked = 0u32; // DWMWA_CLOAKED: UWP ghosts that are "visible" but not on screen
        DwmGetWindowAttribute(h, 14, &mut cloaked as *mut _ as _, 4);
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let owned = !GetWindow(h, GW_OWNER).is_null();
        // app_style leaves out the tool windows: topbar, desktop, tray hosts
        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && app_style(ex) && cloaked == 0 && owner_allows(owned, ex) && listed(GetWindowTextLengthW(h) > 0, ex, GetWindowLongW(h, GWL_STYLE) as u32) && !is_desktop(h) {
            (*(lp as *mut Vec<isize>)).push(h as isize);
        }
        1
    }
}

/// The desktop itself (Explorer's, or the rust-explorer one, which also registers as "Progman") must never be minimized.
fn is_desktop(h: HWND) -> bool {
    let mut cls = [0u16; 32];
    let n = unsafe { GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32) } as usize;
    is_desktop_class(&String::from_utf16_lossy(&cls[..n]))
}

fn is_desktop_class(c: &str) -> bool {
    matches!(c, "Progman" | "WorkerW")
}

#[cfg(test)]
mod tests {
    use super::{Plan, app_style, listed, owner_allows, plan};

    const APPWINDOW: u32 = 0x0004_0000;
    const TOOL: u32 = 0x80;

    #[test]
    fn an_untitled_window_is_listed_when_it_asks_for_a_button_or_has_an_apps_frame() {
        assert!(listed(true, 0, 0) && listed(false, APPWINDOW, 0), "WS_EX_APPWINDOW without a title (#566)");
        // a wxWidgets main window: WS_POPUP | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX
        assert!(listed(false, 0x100, 0x860f_0000));
        assert!(!listed(false, 0, 0) && !listed(false, TOOL, 0), "helpers, splashes, tool windows");
        assert!(!listed(false, 0, 0x8000_0000), "a bare popup");
        assert!(!listed(false, 0, 0x0008_0000), "a system menu alone: a dialog-like helper");
    }

    #[test]
    fn an_owned_or_tool_window_gets_a_button_only_when_it_asks() {
        assert!(owner_allows(false, 0) && owner_allows(true, APPWINDOW) && !owner_allows(true, 0));
        assert!(app_style(0) && app_style(TOOL | APPWINDOW) && !app_style(TOOL));
        assert!(!app_style(TOOL | APPWINDOW | 0x0800_0000), "a layer that cannot be activated");
    }

    #[test]
    fn a_press_with_windows_open_minimizes_exactly_those_and_forgets_the_old_list() {
        assert_eq!(plan(&[1, 2], &[7, 8], |_| true), Plan::Away(vec![1, 2]));
    }

    #[test]
    fn the_next_press_restores_only_the_remembered_windows_that_are_still_minimized() {
        let minimized = |h: isize| h != 3; // 3 was brought back by hand (or is gone)
        assert_eq!(plan(&[], &[1, 3, 2], minimized), Plan::Back(vec![1, 2]));
        assert_eq!(plan(&[], &[3], minimized), Plan::Nothing);
        assert_eq!(plan(&[], &[], |_| true), Plan::Nothing);
    }
}
