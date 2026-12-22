//! topbar: a window dropped on a screen edge snaps to that half or is maximized, and one dropped near an edge sticks to it
//! (the window magnet) (split out of main.rs; shares its items through `super::*`).
use super::*;

/// A window dropped with the pointer on the screen edge snaps (Windows 11 style): left / right edge = that half of the monitor's
/// work area, a corner = that quarter, top edge = maximized. Only resizable windows; without Explorer nothing else does this.
pub(crate) unsafe extern "system" fn snap_proc(_: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK, ev: u32, w: HWND, id: i32, _: i32, _: u32, _: u32) {
    if id != 0 || w.is_null() {
        return;
    }
    if ev == 0x000A {
        // the drag starts: its size, so that the end can tell a move (magnet) from a resize (left alone)
        let r = frame(w);
        DRAG_SIZE.set(if IsZoomed(w) != 0 { (0, 0) } else { (r.right - r.left, r.bottom - r.top) }); // a maximized window is restored by the drag: its size says nothing
        crate::ui::snap_hint::drag_started(w);
        return;
    }
    crate::ui::snap_hint::drag_ended(); // gone at once, before the window lands
    // a window dropped on the other monitor takes its button to that monitor's bar (with "only that monitor's windows")
    // and one that was snapped or pulled out changes the groups (`snap_group`)
    if !WIN_DIRTY.replace(true) {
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
    let snap = snap_target(w);
    match drop_action(stick(), snap.is_some()) {
        OnDrop::Magnet => {
            if DRAG_SIZE.get() == (r.right - r.left, r.bottom - r.top) {
                magnet_window(w, r);
            }
            return;
        }
        OnDrop::Nothing => return,
        OnDrop::Snap => {}
    }
    // the same target the hint showed while the window was dragged (`snap_target` is what both ask). Async: a program that
    // hangs right after the drag must not hold the bar
    match snap {
        Some(t) if t.edge == Edge::Top => _ = ShowWindowAsync(w, SW_MAXIMIZE),
        Some(Target { rect: [l, t, r, b], .. }) => _ = SetWindowPos(w, null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS),
        None => {}
    }
}

/// The screen edge or corner the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Top,
    Left,
    Right,
    Corner(crate::winkeys::Slot),
}

/// Where a window dropped now goes: the monitor's work area (the top edge: maximized) or a half of it, device pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub edge: Edge,
    /// left, top, right, bottom
    pub rect: [i32; 4],
    /// the DPI of the monitor it is on
    pub dpi: u32,
}

/// The edge or corner of monitor `mon` the pointer `pt` is on and what a drop there fills of the work area `work` (all left,
/// top, right, bottom): a corner that quarter, as Windows 11 and the Win+arrow keys do (upstream #1129), else the top edge the
/// whole of it and the left and right edges that half.
pub(crate) fn edge_target(pt: (i32, i32), mon: [i32; 4], work: [i32; 4]) -> Option<(Edge, [i32; 4])> {
    use crate::winkeys::{Slot, slot_rect};
    let half = (work[2] - work[0]) / 2;
    let (left, right) = (pt.0 <= mon[0] + 1, pt.0 >= mon[2] - 2);
    let (top, bottom) = (pt.1 <= mon[1] + 1, pt.1 >= mon[3] - 2);
    let corner = match (left, right, top, bottom) {
        (true, _, true, _) => Some(Slot::TopLeft),
        (_, true, true, _) => Some(Slot::TopRight),
        (true, _, _, true) => Some(Slot::BottomLeft),
        (_, true, _, true) => Some(Slot::BottomRight),
        _ => None,
    };
    if let Some(slot) = corner {
        Some((Edge::Corner(slot), slot_rect(slot, work)))
    } else if top {
        Some((Edge::Top, work))
    } else if left {
        Some((Edge::Left, [work[0], work[1], work[0] + half, work[3]]))
    } else if right {
        Some((Edge::Right, [work[0] + half, work[1], work[0] + 2 * half, work[3]]))
    } else {
        None
    }
}

/// What a drop of the dragged window `w` would snap to at this moment, if anything: the snap is on, the window is visible,
/// resizable and not maximized, it is moved and not resized, and the pointer is on a screen edge. The drop (`snap_proc`) and the
/// hint (`ui::snap_hint`) both ask this, so the hint never shows what the drop does not do.
pub(crate) unsafe fn snap_target(w: HWND) -> Option<Target> {
    if !drag_snap() || IsWindowVisible(w) == 0 || IsZoomed(w) != 0 || GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
        return None;
    }
    let r = frame(w);
    if DRAG_SIZE.get() != (0, 0) && DRAG_SIZE.get() != (r.right - r.left, r.bottom - r.top) {
        return None; // a resize: the pointer at the screen edge only means the border was dragged there
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut mi) == 0 {
        return None;
    }
    let (edge, rect) = edge_target((pt.x, pt.y), arr(mi.rcMonitor), arr(mi.rcWork))?;
    let (mut dx, mut dy) = (96u32, 96u32);
    windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(mon, 0, &mut dx, &mut dy); // MDT_EFFECTIVE_DPI; 96 stays when it fails
    Some(Target { edge, rect, dpi: dx.max(96) })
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

pub(crate) fn set_drag_snap(on: bool) {
    DRAG_SNAP.store(on as u8, Relaxed);
    let _ = std::fs::write(drag_snap_file(), if on { "0" } else { "1" });
}

/// The window's visible frame (without the invisible resize borders Windows 10/11 add around it).
pub(crate) unsafe fn frame(w: HWND) -> RECT {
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
        SetWindowPos(w, null_mut(), wr.left + dx, wr.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

// ---------- Win+arrow keys, Win+M, Win+Shift+M, Win+Home without Explorer (Explorer's shell does these itself, #907) ----------

/// A window's rectangle before Win+arrow snapped or maximized it (window, left top right bottom).
static BEFORE_SNAP: Mutex<Vec<(isize, [i32; 4])>> = Mutex::new(Vec::new());

fn before_snap() -> std::sync::MutexGuard<'static, Vec<(isize, [i32; 4])>> {
    BEFORE_SNAP.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static MINIMIZED_ALL: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // what Win+M minimized, front first (Win+Shift+M)
    static MINIMIZED_OTHERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // what Win+Home minimized (its second press)
}

pub(crate) fn arr(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

/// The windows that have a button on the bars (the bars' own filter), front first; never the desktop.
pub(crate) unsafe fn app_windows() -> Vec<HWND> {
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
pub(crate) unsafe fn place_frame(w: HWND, target: [i32; 4]) {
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
    let mut v = before_snap();
    v.retain(|&(x, _)| IsWindow(x as HWND) != 0 && x != w as isize);
    v.push((w as isize, arr(r)));
}

/// A minimize of ours: a restore still on its way for the window (`bring`) must not undo it.
unsafe fn minimize(w: HWND, cmd: i32) {
    new_request(w);
    ShowWindowAsync(w, cmd);
}

/// Win+Left/Right/Up/Down (`key` 0..3), with Shift: Left/Right move the window to the next monitor.
/// Only the window in front, and only one that has a button on a bar.
pub(crate) unsafe fn win_arrow(key: usize, shift: bool) {
    use crate::winkeys::Arrow;
    let Some(key) = [Arrow::Left, Arrow::Right, Arrow::Up, Arrow::Down].get(key).copied() else { return };
    let w = GetForegroundWindow();
    if w.is_null() || IsIconic(w) != 0 || !app_windows().contains(&w) {
        return;
    }
    // moving the window waits for its program: off the bar's thread; a busy one is left where it is
    crate::busy::off_bar(w, move |w, answers| {
        if answers {
            // SAFETY: calls on a window that the system checks.
            unsafe { arrow(w, key, shift) }
        }
    });
}

/// What one Win+arrow press does to window `w`.
unsafe fn arrow(w: HWND, key: crate::winkeys::Arrow, shift: bool) {
    // (the bar is per-monitor DPI aware: every rectangle here is in real pixels of its monitor)
    use crate::winkeys::{State, Step, neighbour, slot_rect, state_of};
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
                if !before_snap().iter().any(|&(x, _)| x == w as isize) {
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
            } else {
                let had = {
                    let mut v = before_snap();
                    v.iter().position(|&(x, _)| x == w as isize).map(|i| v.swap_remove(i).1)
                };
                if let Some([l, t, r, b]) = had {
                    SetWindowPos(w, null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE);
                }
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
        // back to front, so the window that was in front ends up in front again; one after the other on a thread of their own,
        // a busy program is only asked (it comes back when it can)
        let list: Vec<isize> = list.into_iter().filter(|&w| IsWindow(w) != 0 && IsIconic(w) != 0).map(|w| w as isize).collect();
        list.iter().for_each(|&w| _ = new_request(w as HWND));
        std::thread::spawn(move || unsafe {
            for w in list.into_iter().rev().map(|w| w as HWND) {
                if crate::busy::answers(w) {
                    ShowWindow(w, SW_RESTORE);
                } else {
                    ShowWindowAsync(w, SW_RESTORE);
                }
            }
        });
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
    fn the_edge_under_the_pointer_gives_the_whole_work_area_or_a_half() {
        use super::{Edge::*, edge_target as t};
        use crate::winkeys::Slot;
        let (mon, work) = ([0, 0, 1920, 1080], [0, 0, 1920, 1040]);
        assert_eq!(t((0, 500), mon, work), Some((Left, [0, 0, 960, 1040])));
        assert_eq!(t((1, 500), mon, work), Some((Left, [0, 0, 960, 1040])));
        assert_eq!(t((2, 500), mon, work), None);
        assert_eq!(t((1918, 500), mon, work), Some((Right, [960, 0, 1920, 1040])));
        assert_eq!(t((1917, 500), mon, work), None);
        assert_eq!(t((700, 1), mon, work), Some((Top, work)), "the top edge maximizes: the whole work area, not the bar's strip");
        // a corner: that quarter of the work area, on all four
        assert_eq!(t((0, 0), mon, work), Some((Corner(Slot::TopLeft), [0, 0, 960, 520])));
        assert_eq!(t((1919, 1), mon, work), Some((Corner(Slot::TopRight), [960, 0, 1920, 520])));
        assert_eq!(t((1, 1079), mon, work), Some((Corner(Slot::BottomLeft), [0, 520, 960, 1040])));
        assert_eq!(t((1918, 1078), mon, work), Some((Corner(Slot::BottomRight), [960, 520, 1920, 1040])));
        assert_eq!(t((700, 1079), mon, work), None, "the bottom edge alone does nothing");
        assert_eq!(t((0, 2), mon, work), Some((Left, [0, 0, 960, 1040])), "beside the corner: the half");
        assert_eq!(t((700, 500), mon, work), None);
        // a portrait monitor to the left, at negative coordinates, with a bar on its left side and an odd width
        let (mon, work) = ([-1080, -400, 0, 1520], [-1026, -400, 0, 1520]);
        assert_eq!(t((-1080, -400), mon, work), Some((Corner(Slot::TopLeft), [-1026, -400, -513, 560])));
        assert_eq!(t((-1080, 0), mon, work), Some((Left, [-1026, -400, -513, 1520])));
        assert_eq!(t((-2, 0), mon, work), Some((Right, [-513, -400, 0, 1520])));
        assert_eq!(t((-500, -399), mon, work), Some((Top, work)));
        let odd = [0, 0, 1367, 728];
        assert_eq!(t((1366, 300), [0, 0, 1367, 768], odd), Some((Right, [683, 0, 1366, 728])), "both halves are floor(width / 2) wide");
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
