//! topbar: windows snapped beside each other are one group (#1105): the previews over an app button offer it, and a click brings all
//! of it back where it stood.
//!
//! Nothing is asked of Windows on a timer of its own: the groups are looked at when the bar looks at its windows ([`observe`], on
//! window events) and when the previews open. A group is remembered while its windows are only minimized or covered; it is gone
//! once one of them is moved out, maximized or closed (what still stands snapped is then found again as a group of its own).
use super::*;
use ui::preview::{GroupCard, PaneCard};

/// A window of a group: its place on the screen, by its visible frame and by its whole rectangle (what puts it back).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pane {
    w: isize,
    frame: [i32; 4],
    rect: [i32; 4],
}

#[derive(Clone, Debug)]
pub(crate) struct Group {
    /// The work area of its monitor.
    work: [i32; 4],
    /// Left to right, then top to bottom.
    panes: Vec<Pane>,
    /// The one that was in front last: it gets the focus.
    front: isize,
}

impl Group {
    pub(crate) fn has(&self, w: isize) -> bool {
        self.panes.iter().any(|p| p.w == w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    Minimized,
    Maximized,
}

/// A window as it is now.
#[derive(Clone, Copy, Debug)]
struct Seen {
    pane: Pane,
    state: State,
    work: [i32; 4],
    /// How far two edges may be apart and still touch: 24 at 100 %.
    tol: i32,
}

thread_local! {
    static GROUPS: RefCell<Vec<Group>> = const { RefCell::new(Vec::new()) };
}

// ---------------------------------------------------------------------------------------------------------------------
// the rule, without Windows

fn near(a: i32, b: i32, tol: i32) -> bool {
    (a - b).abs() <= tol
}

fn area(r: [i32; 4]) -> i64 {
    i64::from((r[2] - r[0]).max(0)) * i64::from((r[3] - r[1]).max(0))
}

/// How much of `a` and `b` lies side by side along the axis `k` (0: left to right, 1: top to bottom).
fn shared(a: [i32; 4], b: [i32; 4], k: usize) -> i32 {
    a[k + 2].min(b[k + 2]) - a[k].max(b[k])
}

/// A side of `a` across the axis `k` meets the opposite side of `b`.
fn meets(a: [i32; 4], b: [i32; 4], k: usize, tol: i32) -> bool {
    (near(a[k], b[k + 2], tol) || near(a[k + 2], b[k], tol)) && shared(a, b, 1 - k) > tol
}

/// Which of the windows `v` (one monitor's, front first) stand snapped in front now; empty when it is not a group. Every one of
/// them takes 8 to 85 % of the work area, holds on to its edge or to a neighbour in both directions, has a neighbour, and none
/// covers another; together they take 45 % at least. A window that floats somewhere else on the screen changes nothing.
fn snapped(work: [i32; 4], v: &[[i32; 4]], tol: i32) -> Vec<usize> {
    let whole = area(work).max(1);
    let inside = |r: [i32; 4]| r[0] >= work[0] - tol && r[1] >= work[1] - tol && r[2] <= work[2] + tol && r[3] <= work[3] + tol;
    let mut set: Vec<usize> = (0..v.len()).filter(|&i| inside(v[i]) && (8..=85).contains(&(area(v[i]) * 100 / whole))).collect();
    loop {
        let holds = |i: usize, k: usize| near(v[i][k], work[k], tol) || near(v[i][k + 2], work[k + 2], tol) || set.iter().any(|&j| j != i && meets(v[i], v[j], k, tol));
        let beside = |i: usize| set.iter().any(|&j| j != i && (meets(v[i], v[j], 0, tol) || meets(v[i], v[j], 1, tol)));
        let mut next: Vec<usize> = Vec::new();
        for &i in &set {
            let covered = next.iter().any(|&j| shared(v[i], v[j], 0) > tol && shared(v[i], v[j], 1) > tol);
            if !covered && holds(i, 0) && holds(i, 1) && beside(i) {
                next.push(i);
            }
        }
        if next == set {
            break;
        }
        set = next; // one that went may have been another's neighbour
    }
    if set.len() < 2 || set.iter().map(|&i| area(v[i])).sum::<i64>() * 100 / whole < 45 { Vec::new() } else { set }
}

/// The groups after a look at the windows (`seen`, front first): the ones that broke up go, the ones on the screen now come.
/// `alive`: a window that is not among `seen` (on another desktop) still exists.
fn follow(groups: &mut Vec<Group>, seen: &[Seen], alive: impl Fn(isize) -> bool) {
    groups.retain(|g| {
        g.panes.iter().all(|p| match seen.iter().find(|s| s.pane.w == p.w) {
            None => alive(p.w),
            Some(s) => match s.state {
                State::Minimized => true,
                State::Maximized => false,
                State::Open => (0..4).all(|i| near(s.pane.frame[i], p.frame[i], s.tol)),
            },
        })
    });
    let mut done: Vec<[i32; 4]> = Vec::new();
    for s in seen.iter().filter(|s| s.state == State::Open) {
        if done.contains(&s.work) {
            continue;
        }
        done.push(s.work);
        let here: Vec<&Seen> = seen.iter().filter(|o| o.state == State::Open && o.work == s.work).collect();
        let mut panes: Vec<Pane> = snapped(s.work, &here.iter().map(|o| o.pane.frame).collect::<Vec<_>>(), s.tol).into_iter().map(|i| here[i].pane).collect();
        // (part of a group that is remembered, the rest of it minimized: nothing new)
        if panes.is_empty() || groups.iter().any(|g| panes.iter().all(|p| g.has(p.w))) {
            continue;
        }
        groups.retain(|g| !g.panes.iter().all(|p| panes.iter().any(|q| q.w == p.w))); // it has grown
        let front = panes[0].w;
        panes.sort_by_key(|p| ((p.frame[0] - s.work[0] + s.tol / 2) / s.tol.max(1), p.frame[1])); // (one column in spite of a pixel)
        groups.insert(0, Group { work: s.work, panes, front });
        groups.truncate(16);
    }
    for g in groups {
        if let Some(s) = seen.iter().find(|s| s.state == State::Open && g.has(s.pane.w)) {
            g.front = s.pane.w;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the windows

/// Looks at the windows `wins` (front first).
pub(crate) unsafe fn observe(wins: &[HWND]) {
    let mut seen = Vec::with_capacity(wins.len());
    for &w in wins {
        let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        let mut r: RECT = zeroed();
        if GetMonitorInfoW(mon, &mut mi) == 0 || GetWindowRect(w, &mut r) == 0 {
            continue;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(mon, 0, &mut dx, &mut dy); // MDT_EFFECTIVE_DPI; 96 stays when it fails
        let state = if IsIconic(w) != 0 {
            State::Minimized
        } else if IsZoomed(w) != 0 {
            State::Maximized
        } else {
            State::Open
        };
        seen.push(Seen { pane: Pane { w: w as isize, frame: arr(frame(w)), rect: arr(r) }, state, work: arr(mi.rcWork), tol: 24 * dx as i32 / 96 });
    }
    // SAFETY: a plain query.
    GROUPS.with_borrow_mut(|g| follow(g, &seen, |w| unsafe { IsWindow(w as HWND) != 0 }));
}

/// The groups that hold one of `wins`, the one in front first; only whole ones (a group with a window on another desktop waits,
/// and so does one of a screen that was unplugged: its minimized windows still have their places there).
pub(crate) unsafe fn of(wins: &[HWND]) -> Vec<Group> {
    let mut all: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut all as *mut _ as LPARAM);
    observe(&all);
    let at = |w: isize| all.iter().position(|&a| a as isize == w);
    let mut v: Vec<Group> = GROUPS.with_borrow(|g| g.iter().filter(|g| wins.iter().any(|&w| g.has(w as isize)) && g.panes.iter().all(|p| at(p.w).is_some() && arrange::on_screen(p.frame))).cloned().collect());
    v.sort_by_key(|g| at(g.front));
    v
}

/// Brings the whole group back: the window that was in front last comes up as a click on its button brings it, the one change of the
/// focus there is; the others take their places right behind it, without the focus.
pub(crate) unsafe fn bring(g: &Group) {
    let front = g.front as HWND;
    let request = bring_request(front);
    let rest: Vec<Pane> = g.panes.iter().copied().filter(|p| p.w != g.front).collect();
    rest.iter().for_each(|p| _ = new_request(p.w as HWND)); // a minimize or a restore still on its way for them no longer counts
    let own = g.panes.iter().copied().find(|p| p.w == g.front);
    busy::off_bar(front, move |w, answers| unsafe {
        switch_to(w, request, answers);
        if let Some(p) = own {
            put(p, None);
        }
        // each behind the front one, not behind the one before it: each call is only posted, so that one may not be there yet
        for p in rest {
            put(p, Some(w));
        }
    });
}

/// The window a pane of a group goes right behind (0: on top of the ordinary ones), or None: it stays where it is among the others.
/// A window kept on top stays so; an ordinary one right behind a front window kept on top would be kept on top as well.
fn after(front: Option<isize>, front_on_top: bool, on_top: bool) -> Option<isize> {
    front.filter(|_| !on_top).map(|f| if front_on_top { 0 } else { f })
}

/// Restores a pane and puts it in its place, behind the `front` window of the group (None: it is that window). Only posted to its
/// program: a busy one takes its place when it can.
unsafe fn put(p: Pane, front: Option<HWND>) {
    let w = p.w as HWND;
    if IsIconic(w) != 0 {
        if front.is_none() {
            return; // the one in front is still on its way back: it goes where it was by itself
        }
        ShowWindowAsync(w, SW_SHOWNOACTIVATE);
    }
    let on_top = |w: HWND| GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
    let to = after(front.map(|f| f as isize), front.is_some_and(|f| on_top(f)), on_top(w));
    let [l, t, r, b] = p.rect;
    let flags = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if to.is_none() { SWP_NOZORDER } else { 0 };
    SetWindowPos(w, to.unwrap_or(0) as HWND, l, t, r - l, b - t, flags);
}

/// The card of a group for the previews: the programs' names, and the screen in small with each window's icon.
pub(crate) unsafe fn card(g: &Group) -> GroupCard {
    let (w, h) = ((g.work[2] - g.work[0]).max(1) as f32, (g.work[3] - g.work[1]).max(1) as f32);
    let mut names: Vec<(String, usize)> = Vec::new();
    let panes = g
        .panes
        .iter()
        .map(|p| {
            let hw = p.w as HWND;
            let (pin, icon) = BTNS.with_borrow(|b| b.iter().find(|b| b.wins.contains(&hw)).map_or((None, null_mut()), |b| (b.pin, b.icon)));
            let icon = pin.and_then(|i| PINS.with_borrow(|v| v.get(i).map(|p| p.icon))).filter(|i| !i.is_null()).unwrap_or(icon);
            let icon = if icon.is_null() { icon_of(hw) } else { icon };
            let name = app_label(pin, Some(hw));
            match names.iter_mut().find(|n| n.0 == name) {
                Some(n) => n.1 += 1,
                None => names.push((name, 1)),
            }
            let f = p.frame;
            let part = |v: i32, from: i32, of: f32| ((v - from) as f32 / of).clamp(0.0, 1.0);
            PaneCard {
                at: [part(f[0], g.work[0], w), part(f[1], g.work[1], h), part(f[2], g.work[0], w), part(f[3], g.work[1], h)],
                icon: wicon(icon),
                color: icon_color(icon),
                minimized: IsIconic(hw) != 0,
            }
        })
        .collect();
    let names: Vec<String> = names.into_iter().map(|(n, k)| if k > 1 { format!("{n} ({k})") } else { n }).collect();
    GroupCard { names: names.join(", "), aspect: w / h, panes }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: [i32; 4] = [0, 0, 1920, 1040];
    const LEFT: [i32; 4] = [0, 0, 960, 1040];
    const RIGHT: [i32; 4] = [960, 0, 1920, 1040];
    const TOP_RIGHT: [i32; 4] = [960, 0, 1920, 520];
    const LOW_RIGHT: [i32; 4] = [960, 520, 1920, 1040];

    fn seen(w: isize, r: [i32; 4], state: State) -> Seen {
        Seen { pane: Pane { w, frame: r, rect: [r[0] - 7, r[1], r[2] + 7, r[3] + 7] }, state, work: WORK, tol: 24 }
    }

    fn look(groups: &mut Vec<Group>, v: &[(isize, [i32; 4], State)]) -> Vec<Vec<isize>> {
        follow(groups, &v.iter().map(|&(w, r, s)| seen(w, r, s)).collect::<Vec<_>>(), |w| w < 100);
        groups.iter().map(|g| g.panes.iter().map(|p| p.w).collect()).collect()
    }

    #[test]
    fn a_pane_goes_right_behind_the_front_window_and_does_not_get_kept_on_top_by_it() {
        assert_eq!(after(Some(7), false, false), Some(7));
        assert_eq!(after(Some(7), true, false), Some(0), "the top of the ordinary windows");
        assert_eq!(after(Some(7), false, true), None, "it is kept on top itself");
        assert_eq!(after(None, false, false), None, "the one in front");
    }

    #[test]
    fn halves_quarters_and_columns_are_groups() {
        let find = |v: &[[i32; 4]]| snapped(WORK, v, 24);
        assert_eq!(find(&[LEFT, RIGHT]), [0, 1]);
        assert_eq!(find(&[LEFT, TOP_RIGHT, LOW_RIGHT]), [0, 1, 2]);
        assert_eq!(find(&[[0, 0, 960, 520], TOP_RIGHT, [0, 520, 960, 1040], LOW_RIGHT]).len(), 4);
        assert_eq!(find(&[[0, 0, 640, 1040], [640, 0, 1280, 1040], [1280, 0, 1920, 1040]]).len(), 3, "the middle one holds on to its neighbours");
        assert_eq!(find(&[[8, 8, 952, 1032], [968, 8, 1912, 1032]]).len(), 2, "with gaps between them, as a tiling program leaves");
        assert_eq!(find(&[LEFT, TOP_RIGHT]).len(), 2, "a quarter closed: the rest is still snapped");
    }

    #[test]
    fn floating_covered_and_lone_windows_are_no_group() {
        let find = |v: &[[i32; 4]]| snapped(WORK, v, 24);
        assert!(find(&[LEFT]).is_empty() && find(&[]).is_empty());
        assert!(find(&[LEFT, [1100, 200, 1700, 800]]).is_empty(), "a window that floats beside a half");
        assert!(find(&[[0, 0, 500, 400], [500, 0, 1000, 400]]).is_empty(), "two small ones in a corner");
        assert!(find(&[WORK, WORK]).is_empty());
        assert_eq!(find(&[[700, 300, 1300, 800], LEFT, RIGHT]), [1, 2], "one that floats over a group changes nothing");
        assert_eq!(find(&[LEFT, RIGHT, LEFT, TOP_RIGHT]), [0, 1], "of two on one place the one in front counts");
    }

    #[test]
    fn a_group_is_remembered_while_its_windows_are_minimized_or_covered() {
        use State::*;
        let mut g = Vec::new();
        assert_eq!(look(&mut g, &[(2, RIGHT, Open), (1, LEFT, Open)]), [[1, 2]], "left to right");
        assert_eq!(g[0].front, 2);
        assert_eq!(look(&mut g, &[(1, LEFT, Open), (2, [-32000, -32000, -31840, -31972], Minimized)]), [[1, 2]]);
        assert_eq!(g[0].front, 1, "the one used last");
        assert_eq!(look(&mut g, &[(1, LEFT, Minimized), (2, RIGHT, Minimized)]), [[1, 2]]);
        assert_eq!(g[0].front, 1);
        // two others take the screen: a second group, and the first is still there
        assert_eq!(look(&mut g, &[(3, LEFT, Open), (4, RIGHT, Open), (1, LEFT, Open), (2, RIGHT, Open)]), [[3, 4], [1, 2]]);
        // on another desktop: not listed, but alive
        assert_eq!(look(&mut g, &[(3, LEFT, Open), (4, RIGHT, Open)]).len(), 2);
    }

    #[test]
    fn a_window_moved_out_maximized_or_closed_breaks_its_group_up() {
        use State::*;
        let three = [(1, LEFT, Open), (2, TOP_RIGHT, Open), (3, LOW_RIGHT, Open)];
        for (what, now) in [("moved", (1, [200, 100, 1100, 900], Open)), ("maximized", (1, WORK, Maximized))] {
            let mut g = Vec::new();
            assert_eq!(look(&mut g, &[(1, LEFT, Open), (2, RIGHT, Open)]).len(), 1);
            assert!(look(&mut g, &[now, (2, RIGHT, Open)]).is_empty(), "{what}");
        }
        // closed: a group of two is gone, one of three is the two that are left
        let mut g = Vec::new();
        look(&mut g, &[(100, LEFT, Open), (2, RIGHT, Open)]);
        assert!(look(&mut g, &[(2, RIGHT, Open)]).is_empty(), "100 is no window any more");
        let mut g = Vec::new();
        assert_eq!(look(&mut g, &three), [[1, 2, 3]]);
        assert_eq!(look(&mut g, &[(1, LEFT, Open), (2, TOP_RIGHT, Open), (3, [300, 300, 900, 900], Open)]), [[1, 2]]);
        // and it grows again when a third stands beside them
        assert_eq!(look(&mut g, &three), [[1, 2, 3]]);
        // the third minimized: the two on the screen are still a part of the three
        assert_eq!(look(&mut g, &[three[0], three[1], (3, LOW_RIGHT, Minimized)]), [[1, 2, 3]]);
    }
}