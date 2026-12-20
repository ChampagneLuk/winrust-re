//! topbar: a window dropped on a screen edge snaps to that half or is maximized, and one dropped near an edge sticks to it
//! (the window magnet) (split out of main.rs; shares its items through `super::*`).
use super::*;

/// A window dropped with the pointer on the screen edge snaps (Windows 11 style): left / right edge = that half of the monitor's
/// work area, top edge = maximized. Only resizable windows; without Explorer nothing else does this.
pub(crate) unsafe extern "system" fn snap_proc(_: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK, ev: u32, w: HWND, id: i32, _: i32, _: u32, _: u32) {
    if id != 0 || w.is_null() {
        return;
    }
    if ev == 0x000A {
        // the drag starts: its size, so that the end can tell a move (magnet) from a resize (left alone)
        let r = frame(w);
        DRAG_SIZE.set(if IsZoomed(w) != 0 { (0, 0) } else { (r.right - r.left, r.bottom - r.top) }); // a maximized window is restored by the drag: its size says nothing
        return;
    }
    // a window dropped on the other monitor takes its button to that monitor's bar (with "only that monitor's windows")
    if i18n::style::apps_on() == i18n::style::AppsOn::Here && !WIN_DIRTY.replace(true) {
        SetTimer(BAR.load(Relaxed) as HWND, 8, 30, None);
    }
    if IsWindowVisible(w) == 0 || IsZoomed(w) != 0 {
        return;
    }
    // the end of a resize ends here too: the pointer at the screen edge then only means the border was dragged there
    let r = frame(w);
    if DRAG_SIZE.get() != (0, 0) && DRAG_SIZE.get() != (r.right - r.left, r.bottom - r.top) {
        return;
    }
    match drop_action(stick(), drag_snap() && edge_snap(w)) {
        OnDrop::Magnet => {
            if DRAG_SIZE.get() == (r.right - r.left, r.bottom - r.top) {
                magnet_window(w, r);
            }
            return;
        }
        OnDrop::Nothing => return,
        OnDrop::Snap => {}
    }
    if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
        return;
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut mi) == 0 {
        return;
    }
    let (m, a) = (mi.rcMonitor, mi.rcWork);
    let half = (a.right - a.left) / 2;
    if pt.y <= m.top + 1 {
        ShowWindow(w, SW_MAXIMIZE);
    } else if pt.x <= m.left + 1 {
        SetWindowPos(w, null_mut(), a.left, a.top, half, a.bottom - a.top, SWP_NOZORDER | SWP_NOACTIVATE);
    } else if pt.x >= m.right - 2 {
        SetWindowPos(w, null_mut(), a.left + half, a.top, half, a.bottom - a.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

// ---------- window magnet (#133): a dragged window that ends near a screen edge or another window's edge sticks to it ----------

thread_local! {
    static DRAG_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
}
static STICK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0xFF); // 0 off, 1 on, 0xFF not read yet

fn stick_file() -> PathBuf {
    appdata_file("topbar-stick.txt")
}

pub(crate) fn stick() -> bool {
    if STICK.load(Relaxed) == 0xFF {
        STICK.store(std::fs::read_to_string(stick_file()).is_ok_and(|s| s.trim() == "1") as u8, Relaxed);
    }
    STICK.load(Relaxed) == 1
}

pub(crate) fn set_stick(on: bool) {
    STICK.store(on as u8, Relaxed);
    let _ = std::fs::write(stick_file(), if on { "1" } else { "0" });
}

/// What a window dropped after a move does.
#[derive(Debug, PartialEq)]
enum OnDrop {
    /// the window magnet: it sticks to a near edge
    Magnet,
    /// the pointer's screen edge: half of the monitor or maximized
    Snap,
    Nothing,
}

/// `magnet`: windows stick to edges and each other; `snaps`: the snap takes this drop (it is on, #936, and the pointer is on a screen
/// edge). A drop the snap does not take goes to the magnet, when that is on.
fn drop_action(magnet: bool, snaps: bool) -> OnDrop {
    match (snaps, magnet) {
        (true, _) => OnDrop::Snap,
        (false, true) => OnDrop::Magnet,
        (false, false) => OnDrop::Nothing,
    }
}

static DRAG_SNAP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0xFF); // 0 off, 1 on, 0xFF not read yet

fn drag_snap_file() -> PathBuf {
    appdata_file("topbar-no-drag-snap.txt") // "1": a window dropped on a screen edge stays as it is (same file as upstream's switch)
}

/// A window dropped on a screen edge snaps (default on).
pub(crate) fn drag_snap() -> bool {
    if DRAG_SNAP.load(Relaxed) == 0xFF {
        DRAG_SNAP.store(std::fs::read_to_string(drag_snap_file()).is_ok_and(|s| s.trim() == "1") as u8 ^ 1, Relaxed);
    }
    DRAG_SNAP.load(Relaxed) == 1
}

/// (no row of the settings panel calls it yet: its Windows page is full, the switch's row goes with the panel's next rework)
#[allow(dead_code)]
pub(crate) fn set_drag_snap(on: bool) {
    DRAG_SNAP.store(on as u8, Relaxed);
    let _ = std::fs::write(drag_snap_file(), if on { "0" } else { "1" });
}

/// Would the edge snap above take this drop (the pointer on a screen edge)?
unsafe fn edge_snap(w: HWND) -> bool {
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) != 0
        && GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME != 0
        && (pt.y <= mi.rcMonitor.top + 1 || pt.x <= mi.rcMonitor.left + 1 || pt.x >= mi.rcMonitor.right - 2)
}

/// The window's visible frame (without the invisible resize borders Windows 10/11 add around it).
unsafe fn frame(w: HWND) -> RECT {
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(w, 9, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32) != 0 {
        GetWindowRect(w, &mut r); // DWMWA_EXTENDED_FRAME_BOUNDS failed
    }
    r
}

/// How far to move `r` so that its nearest edge within `d` px lands on one of the edges (0 when none is that close).
/// `xs`/`ys`: the vertical / horizontal lines it may stick to.
fn magnet(r: RECT, xs: &[i32], ys: &[i32], d: i32) -> (i32, i32) {
    let best = |a: i32, b: i32, es: &[i32]| es.iter().flat_map(|&e| [e - a, e - b]).filter(|v| v.abs() <= d).min_by_key(|v| v.abs()).unwrap_or(0);
    (best(r.left, r.right, xs), best(r.top, r.bottom, ys))
}

unsafe fn magnet_window(w: HWND, r: RECT) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return;
    }
    let a = mi.rcWork;
    let (mut xs, mut ys) = (vec![a.left, a.right], vec![a.top, a.bottom]);
    // the other windows' edges: only those beside this one (overlapping along the other axis), so a far window does not pull
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as LPARAM);
    for o in v.into_iter().filter(|&o| o != w && IsIconic(o) == 0 && IsZoomed(o) == 0) {
        let f = frame(o);
        if f.top < r.bottom && f.bottom > r.top {
            xs.extend([f.left, f.right]);
        }
        if f.left < r.right && f.right > r.left {
            ys.extend([f.top, f.bottom]);
        }
    }
    let (dx, dy) = magnet(r, &xs, &ys, sc(14));
    if (dx, dy) != (0, 0) {
        let mut wr: RECT = zeroed();
        GetWindowRect(w, &mut wr);
        SetWindowPos(w, null_mut(), wr.left + dx, wr.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

// ---------- Win+arrow keys, Win+M, Win+Shift+M, Win+Home without Explorer (Explorer's shell does these itself, #907) ----------

thread_local! {
    static BEFORE_SNAP: RefCell<Vec<(HWND, RECT)>> = const { RefCell::new(Vec::new()) }; // a window's rectangle before Win+arrow snapped or maximized it
    static MINIMIZED_ALL: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // what Win+M minimized, front first (Win+Shift+M)
    static MINIMIZED_OTHERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // what Win+Home minimized (its second press)
}

fn arr(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

/// The windows that have a button on the bars (the bars' own filter), front first; never the desktop.
unsafe fn app_windows() -> Vec<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as LPARAM);
    v.retain(|&w| {
        let mut cls = [0u16; 32];
        let n = GetClassNameW(w, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
        !matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Progman" | "WorkerW")
    });
    v
}

/// The work area of the monitor `w` is on, and those of all monitors.
unsafe fn work_areas_of(w: HWND) -> Option<([i32; 4], Vec<[i32; 4]>)> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> i32 {
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut mi) != 0 {
            (*(lp as *mut Vec<[i32; 4]>)).push(arr(mi.rcWork));
        }
        1
    }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return None;
    }
    let mut all: Vec<[i32; 4]> = Vec::new();
    EnumDisplayMonitors(null_mut(), null(), Some(each), &mut all as *mut _ as LPARAM);
    Some((arr(mi.rcWork), all))
}

/// Puts the visible frame of `w` at `target`. Twice: a move onto a monitor with another DPI makes the app resize itself
/// (WM_DPICHANGED) and changes its invisible border, the second pass corrects for both.
unsafe fn place_frame(w: HWND, target: [i32; 4]) {
    if IsZoomed(w) != 0 || IsIconic(w) != 0 {
        ShowWindow(w, SW_RESTORE);
    }
    for _ in 0..2 {
        let mut wr: RECT = zeroed();
        GetWindowRect(w, &mut wr);
        let [l, t, r, b] = crate::winkeys::with_border(target, arr(wr), arr(frame(w)));
        SetWindowPos(w, null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE);
        // let the app finish what the move started (its own resize for the new DPI) before the next pass measures it
        SendMessageTimeoutW(w, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 200, null_mut());
    }
}

/// Keeps the rectangle a window had before the first Win+arrow snap or maximize, for the way back.
unsafe fn remember(w: HWND) {
    let mut r: RECT = zeroed();
    GetWindowRect(w, &mut r);
    BEFORE_SNAP.with_borrow_mut(|v| {
        v.retain(|&(x, _)| IsWindow(x) != 0 && x != w);
        v.push((w, r));
    });
}

/// A minimize of ours: a restore still on its way for the window (`bring`) must not undo it.
unsafe fn minimize(w: HWND, cmd: i32) {
    new_request(w);
    ShowWindow(w, cmd);
}

/// Win+Left/Right/Up/Down (`key` 0..3), with Shift: Left/Right move the window to the next monitor.
/// Only the window in front, and only one that has a button on a bar.
pub(crate) unsafe fn win_arrow(key: usize, shift: bool) {
    // (the bar is per-monitor DPI aware: every rectangle here is in real pixels of its monitor)
    use crate::winkeys::{Arrow, State, Step, neighbour, slot_rect, state_of};
    let Some(key) = [Arrow::Left, Arrow::Right, Arrow::Up, Arrow::Down].get(key).copied() else { return };
    let w = GetForegroundWindow();
    if w.is_null() || IsIconic(w) != 0 || !app_windows().contains(&w) {
        return;
    }
    let Some((work, all)) = work_areas_of(w) else { return };
    let style = GetWindowLongW(w, GWL_STYLE) as u32;
    let sizable = style & WS_THICKFRAME != 0;
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w).max(96) as i32;
    let state = state_of(IsZoomed(w) != 0, arr(frame(w)), work, 16 * dpi / 96);
    if shift {
        // Win+Shift+Left/Right: the same window on the next monitor, maximized stays maximized, a half stays that half
        let Some(next) = neighbour(work, &all, key).map(|i| all[i]) else { return };
        match state {
            State::Maximized => {
                ShowWindow(w, SW_RESTORE);
                place_frame(w, crate::winkeys::move_to(arr(frame(w)), work, next));
                ShowWindow(w, SW_MAXIMIZE);
            }
            State::Snapped(s) => place_frame(w, slot_rect(s, next)),
            State::Normal => place_frame(w, crate::winkeys::move_to(arr(frame(w)), work, next)),
        }
        return;
    }
    match crate::winkeys::step(state, key) {
        Step::Snap(s) if sizable => {
            if state == State::Maximized {
                ShowWindow(w, SW_RESTORE); // its normal rectangle is the way back, unless an earlier snap left one
                if BEFORE_SNAP.with_borrow(|v| !v.iter().any(|&(x, _)| x == w)) {
                    remember(w);
                }
            } else if state == State::Normal {
                remember(w); // a window moved by hand since an earlier snap: its place now is the way back
            }
            place_frame(w, slot_rect(s, work));
        }
        Step::SnapNext(s) if sizable => {
            if let Some(next) = neighbour(work, &all, key).map(|i| all[i]) {
                place_frame(w, slot_rect(s, next));
            }
        }
        Step::Maximize if style & WS_MAXIMIZEBOX != 0 => {
            if state == State::Normal {
                remember(w);
            }
            ShowWindow(w, SW_MAXIMIZE);
        }
        Step::Restore => {
            if state == State::Maximized {
                ShowWindow(w, SW_RESTORE);
            } else if let Some((_, r)) = BEFORE_SNAP.with_borrow_mut(|v| v.iter().position(|&(x, _)| x == w).map(|i| v.swap_remove(i))) {
                SetWindowPos(w, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        Step::Minimize if style & WS_MINIMIZEBOX != 0 => minimize(w, SW_MINIMIZE),
        _ => {}
    }
}

/// `what` 0: Win+M minimizes every window with a button. 1: Win+Shift+M brings back what Win+M minimized.
/// 2: Win+Home minimizes all but the window in front; pressed again it brings them back.
pub(crate) unsafe fn min_windows(what: usize) {
    let restore = |list: Vec<HWND>| {
        // back to front, so the window that was in front ends up in front again
        for &w in list.iter().rev() {
            if IsWindow(w) != 0 && IsIconic(w) != 0 {
                new_request(w);
                ShowWindow(w, SW_RESTORE);
            }
        }
    };
    let minimize_all = |list: &[HWND]| list.iter().for_each(|&w| minimize(w, SW_SHOWMINNOACTIVE));
    match what {
        0 => {
            let v: Vec<HWND> = app_windows().into_iter().filter(|&w| IsIconic(w) == 0).collect();
            minimize_all(&v);
            if !v.is_empty() {
                MINIMIZED_ALL.set(v);
            }
        }
        1 => restore(MINIMIZED_ALL.take()),
        _ => {
            let kept = MINIMIZED_OTHERS.take();
            if kept.iter().any(|&w| IsWindow(w) != 0 && IsIconic(w) != 0) {
                return restore(kept);
            }
            let front = GetForegroundWindow();
            let v: Vec<HWND> = app_windows().into_iter().filter(|&w| w != front && IsIconic(w) == 0).collect();
            minimize_all(&v);
            MINIMIZED_OTHERS.set(v);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_drop_snaps_sticks_or_is_left_alone() {
        use super::{OnDrop::*, drop_action as act};
        assert_eq!(act(true, true), Snap, "on a screen edge, snapping on");
        assert_eq!(act(false, true), Snap);
        assert_eq!(act(true, false), Magnet, "anywhere else the magnet; also on an edge once snapping is off (#936)");
        assert_eq!(act(false, false), Nothing);
    }

    #[test]
    fn magnet_picks_the_nearest_edge_within_reach() {
        let r = windows_sys::Win32::Foundation::RECT { left: 105, top: 50, right: 505, bottom: 350 };
        assert_eq!(super::magnet(r, &[100, 900], &[0, 1000], 14), (-5, 0)); // left edge to 100
        assert_eq!(super::magnet(r, &[512, 100], &[], 14), (-5, 0)); // 105->100 (5) beats 505->512 (7)
        assert_eq!(super::magnet(r, &[515], &[340], 14), (10, -10)); // right edge to 515, bottom to 340
        assert_eq!(super::magnet(r, &[130, 0], &[80], 14), (0, 0)); // nothing close enough
    }
}
