//! topbar: the window arrangements of the bar's menu (#1102), which Windows 10's taskbar had: cascaded, stacked, side by side; and
//! the way back. Each monitor's windows are arranged in its own work area; minimized ones stay as they are.
//!
//! Moving another program's window waits for that program, so nothing of it is done on the bar's thread, every window has a thread
//! of its own, and one whose program hangs is left where it is and holds up nobody.
use super::*;
use std::sync::atomic::AtomicU64;
use winrust_common::barmenu::Item;

/// A window as it was before it was arranged. The process and the thread tell it from a later window with the same handle.
#[derive(Clone, Copy)]
struct Kept {
    w: isize,
    owner: (u32, u32),
    placement: WINDOWPLACEMENT,
    rect: [i32; 4],
}

thread_local! {
    /// What "Undo" takes back: the last arrangement, and its windows as they were.
    static UNDO: RefCell<Option<(Item, Vec<Kept>)>> = const { RefCell::new(None) };
}

/// The arrangement (or the undo) asked for last: a window that comes to its turn after another one was asked for is left to that.
static LAST: AtomicU64 = AtomicU64::new(0);

unsafe fn owner(w: HWND) -> (u32, u32) {
    let mut pid = 0;
    let tid = GetWindowThreadProcessId(w, &mut pid);
    (pid, tid)
}

unsafe fn keep(w: HWND) -> Option<Kept> {
    let mut placement: WINDOWPLACEMENT = zeroed();
    placement.length = size_of::<WINDOWPLACEMENT>() as u32;
    let mut r: RECT = zeroed();
    (GetWindowPlacement(w, &mut placement) != 0 && GetWindowRect(w, &mut r) != 0).then(|| Kept { w: w as isize, owner: owner(w), placement, rect: arr(r) })
}

/// The open windows of every monitor in the arrangement `kind`.
pub(crate) unsafe fn arrange(kind: Item) {
    // front first; a window whose program does not answer now has no place kept for it
    let wins: Vec<HWND> = app_windows().into_iter().filter(|&w| IsIconic(w) == 0 && IsHungAppWindow(w) == 0).collect();
    let mut screens: Vec<([i32; 4], i32, Vec<HWND>)> = Vec::new();
    for w in wins {
        let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            continue;
        }
        let (work, whole, r) = (arr(mi.rcWork), mi.rcMonitor, frame(w));
        if IsZoomed(w) == 0 && r.left <= whole.left && r.top <= whole.top && r.right >= whole.right && r.bottom >= whole.bottom {
            continue; // a full-screen game or film keeps its screen
        }
        match screens.iter_mut().find(|s| s.0 == work) {
            Some(s) => s.2.push(w),
            None => {
                let (mut dx, mut dy) = (96u32, 96u32);
                windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(mon, 0, &mut dx, &mut dy); // MDT_EFFECTIVE_DPI; 96 stays when it fails
                screens.push((work, dx as i32, vec![w]));
            }
        }
    }
    let (turn, mut kept) = (LAST.fetch_add(1, Relaxed) + 1, Vec::new());
    for (work, dpi, wins) in screens {
        for (w, target) in wins.iter().copied().zip(places(kind, work, wins.len(), 32 * dpi / 96)) {
            let Some(k) = keep(w) else { continue };
            kept.push(k);
            busy::off_bar(w, move |w, answers| {
                if answers && LAST.load(Relaxed) == turn {
                    // SAFETY: calls on a window that the system checks.
                    unsafe { put(w, target) }
                }
            });
        }
    }
    if !kept.is_empty() {
        UNDO.set(Some((kind, kept)));
    }
}

/// Puts the visible frame of `w` at `target`, without the focus and in its place among the other windows. A window that has only
/// one size keeps it and goes to the corner.
unsafe fn put(w: HWND, mut target: [i32; 4]) {
    if IsZoomed(w) != 0 {
        ShowWindow(w, SW_SHOWNOACTIVATE); // back to its normal size: a maximized window takes no other
    }
    if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
        let f = arr(frame(w));
        (target[2], target[3]) = (target[0] + f[2] - f[0], target[1] + f[3] - f[1]);
    }
    place_frame(w, target);
}

/// The arrangement that can be undone, while one of its windows is still there.
pub(crate) unsafe fn undoable() -> Option<Item> {
    UNDO.with_borrow(|u| u.as_ref().filter(|(_, k)| k.iter().any(|k| owner(k.w as HWND) == k.owner)).map(|u| u.0))
}

/// Every window of the last arrangement goes back to where it was, maximized again if it was; one that is gone is left out.
pub(crate) unsafe fn undo() {
    let turn = LAST.fetch_add(1, Relaxed) + 1;
    let mut kept = UNDO.take().map(|u| u.1).unwrap_or_default();
    kept.retain(|k| owner(k.w as HWND) == k.owner);
    let front = kept.first().map(|k| k.w as HWND);
    let (max, rest) = maximized_apart(kept);
    for k in rest {
        // (a busy program is asked too: the calls only post, and it goes back when it can)
        busy::off_bar(k.w as HWND, move |w, _| unsafe { back(w, &k) });
    }
    // maximizing a window activates it: one after another on one thread, from the back, then the one that was in front again
    let Some(front) = front.filter(|_| !max.is_empty()) else { return };
    let request = bring_request(front);
    busy::off_bar(front, move |front, answers| unsafe {
        for k in max {
            if LAST.load(Relaxed) != turn {
                return;
            }
            back(k.w as HWND, &k);
            busy::answers(k.w as HWND); // waits until it is done; a program that hangs holds the others up for 200 ms at most
        }
        switch_to(front, request, answers);
    });
}

/// The windows of `kept` (front first) that were maximized, the one at the back first, and the others.
fn maximized_apart(kept: Vec<Kept>) -> (Vec<Kept>, Vec<Kept>) {
    let (mut max, rest): (Vec<_>, Vec<_>) = kept.into_iter().partition(|k| k.placement.showCmd == SW_SHOWMAXIMIZED as u32);
    max.reverse();
    (max, rest)
}

/// Enough of `r` is on a monitor to see the window and take hold of it. The invisible border alone, which reaches over onto the
/// screen beside, does not count: the window's own screen may be the one that was unplugged.
pub(crate) unsafe fn on_screen([l, t, r, b]: [i32; 4]) -> bool {
    const IN: i32 = 32;
    !MonitorFromRect(&RECT { left: l + IN, top: t + IN, right: r - IN, bottom: b - IN }, MONITOR_DEFAULTTONULL).is_null()
}

unsafe fn back(w: HWND, k: &Kept) {
    let (mut p, normal) = (k.placement, k.placement.showCmd == SW_SHOWNORMAL as u32);
    p.flags |= WPF_ASYNCWINDOWPLACEMENT;
    if normal {
        p.showCmd = SW_SHOWNOACTIVATE as u32;
    }
    SetWindowPlacement(w, &p);
    // (a place on a screen that is gone is not gone back to: the placement alone brings the window onto one that is left)
    if normal && on_screen(k.rect) {
        // the placement of a window that Windows snapped is the one from before the snap: its place on the screen is this
        let [l, t, r, b] = k.rect;
        SetWindowPos(w, null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

/// Where the visible frames of `n` windows go in the work area, the window in front first. `step`: how far a cascade goes down and
/// right for each window, a title bar's height.
fn places(kind: Item, work: [i32; 4], n: usize, step: i32) -> Vec<[i32; 4]> {
    let [l, t, r, b] = work;
    let (w, h, n) = (r - l, b - t, n as i32);
    if kind == Item::Cascade {
        // two thirds of the screen each; when the next would leave it, the cascade starts again from the corner
        let (cw, ch, step) = (w * 2 / 3, h * 2 / 3, step.max(1));
        let round = ((w - cw).min(h - ch) / step + 1).max(1);
        // the window in front is the last of the cascade: nothing covers it, and each title bar shows
        return (0..n).rev().map(|i| i % round * step).map(|d| [l + d, t + d, l + d + cw, t + d + ch]).collect();
    }
    // one lane for up to three windows, then as many as there are windows in one; the last lanes take what is left over
    let lanes = if n <= 3 { 1 } else { n.isqrt() };
    let (each, more) = (n / lanes, n % lanes);
    let mut v = Vec::with_capacity(n as usize);
    for lane in 0..lanes {
        let k = each + i32::from(lane >= lanes - more);
        for i in 0..k {
            v.push(if kind == Item::Stack {
                [l + w * lane / lanes, t + h * i / k, l + w * (lane + 1) / lanes, t + h * (i + 1) / k]
            } else {
                [l + w * i / k, t + h * lane / lanes, l + w * (i + 1) / k, t + h * (lane + 1) / lanes]
            });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: [i32; 4] = [-1920, 40, 0, 1080];

    fn area(r: &[i32; 4]) -> i64 {
        i64::from(r[2] - r[0]) * i64::from(r[3] - r[1])
    }

    #[test]
    fn stacked_and_side_by_side_fill_the_screen_and_no_window_covers_another() {
        for kind in [Item::Stack, Item::SideBySide] {
            for n in 1..=17 {
                let v = places(kind, WORK, n, 32);
                assert_eq!(v.len(), n);
                assert_eq!(v.iter().map(area).sum::<i64>(), area(&WORK), "{kind:?} of {n}");
                for (i, a) in v.iter().enumerate() {
                    assert!(a[0] >= WORK[0] && a[1] >= WORK[1] && a[2] <= WORK[2] && a[3] <= WORK[3]);
                    assert!(v[..i].iter().all(|b| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]), "{kind:?} of {n}");
                }
            }
        }
        assert_eq!(places(Item::Stack, WORK, 2, 32), [[-1920, 40, 0, 560], [-1920, 560, 0, 1080]], "one over the other");
        assert_eq!(places(Item::SideBySide, WORK, 2, 32), [[-1920, 40, -960, 1080], [-960, 40, 0, 1080]]);
        assert!(places(Item::SideBySide, WORK, 0, 32).is_empty());
    }

    #[test]
    fn undo_maximizes_from_the_back_so_that_the_front_window_ends_on_top() {
        let k = |w, cmd: i32| {
            // SAFETY: a plain C struct, zeroes are a value of it.
            let mut placement: WINDOWPLACEMENT = unsafe { zeroed() };
            placement.showCmd = cmd as u32;
            Kept { w, owner: (0, 0), placement, rect: [0; 4] }
        };
        let (max, rest) = maximized_apart(vec![k(1, SW_SHOWMAXIMIZED), k(2, SW_SHOWNORMAL), k(3, SW_SHOWMAXIMIZED)]);
        let ids = |v: Vec<Kept>| v.iter().map(|k| k.w).collect::<Vec<_>>();
        assert_eq!((ids(max), ids(rest)), (vec![3, 1], vec![2]));
    }

    #[test]
    fn a_place_on_a_screen_that_is_gone_is_not_on_a_screen() {
        // SAFETY: plain queries of the monitors.
        unsafe {
            assert!(on_screen([100, 100, 600, 500]));
            assert!(!on_screen([100_000, 100, 100_500, 500]));
            // the left half of a screen that was on the right: only the invisible border reaches over
            let right = GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN);
            assert!(!on_screen([right - 7, 0, right + 960, 700]));
        }
    }

    #[test]
    fn a_cascade_shows_every_title_and_stays_on_the_screen() {
        let v = places(Item::Cascade, WORK, 4, 32);
        assert_eq!(v[3][..2], [-1920, 40], "the window at the back starts in the corner");
        assert_eq!(v[0][..2], [-1920 + 96, 40 + 96], "the one in front is the last");
        for n in [1, 12, 60] {
            for r in places(Item::Cascade, WORK, n, 32) {
                assert!(r[2] <= WORK[2] && r[3] <= WORK[3], "{n}: {r:?}");
            }
        }
    }

    /// A window nobody sees (off the screen, of a thread of its own), maximized by its style alone.
    #[test]
    fn a_window_goes_back_to_where_it_was_and_one_that_is_gone_is_left_out() {
        // SAFETY: a window of this process, never shown.
        unsafe {
            let w = busy::tests::window();
            let before = keep(w).unwrap();
            SetWindowPos(w, null_mut(), -29000, -29000, 300, 200, SWP_NOZORDER | SWP_NOACTIVATE);
            assert_ne!(keep(w).unwrap().rect, before.rect);
            let hide = |k: &Kept| {
                let mut k = *k;
                k.placement.showCmd = SW_HIDE as u32; // the test's window stays out of sight
                k
            };
            back(w, &hide(&before));
            let mut p: WINDOWPLACEMENT = zeroed();
            p.length = size_of::<WINDOWPLACEMENT>() as u32;
            // it was only posted to the window's thread, which gets to it when the PC lets it
            for _ in 0..100 {
                GetWindowPlacement(w, &mut p);
                if arr(p.rcNormalPosition) == arr(before.placement.rcNormalPosition) {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(arr(p.rcNormalPosition), arr(before.placement.rcNormalPosition));
            // another window under the same handle is not this one
            UNDO.set(Some((Item::Cascade, vec![Kept { owner: (1, 1), ..before }])));
            assert_eq!(undoable(), None);
            UNDO.set(Some((Item::Cascade, vec![before])));
            assert_eq!(undoable(), Some(Item::Cascade));
            PostMessageW(w, WM_CLOSE, 0, 0);
            for _ in 0..50 {
                if IsWindow(w) == 0 {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(undoable(), None, "it was closed");
            undo();
            assert!(UNDO.take().is_none());
        }
    }
}