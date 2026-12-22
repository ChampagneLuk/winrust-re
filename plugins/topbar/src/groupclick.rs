//! topbar: what a left click on an app button that has several windows does when the settings ask for more than the list of
//! them (#897): bring up the window used last, then minimize it or move on to the next one on each click.
//! Shares the items of main.rs through `super::*`.
use super::*;
use winrust_common::style::GroupClick;

/// What a click does with the windows of the button.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum GroupAction<W> {
    /// Not this module's: the list of the windows, or their previews.
    List,
    Raise(W),
    Minimize(W),
}

/// The click's action. `wins` must be in a stable order (so that Cycle visits every window); `front` is the window of the
/// button that is in front now (not minimized), `last` the one used last.
pub(crate) fn group_action<W: Copy + PartialEq>(mode: GroupClick, wins: &[W], front: Option<W>, last: Option<W>) -> GroupAction<W> {
    let Some(&first) = wins.first() else { return GroupAction::List };
    let target = last.filter(|w| wins.contains(w)).unwrap_or(first);
    let front = front.and_then(|f| wins.iter().position(|&w| w == f));
    match (mode, front) {
        (GroupClick::Default, _) => GroupAction::List,
        (_, None) => GroupAction::Raise(target),
        (GroupClick::Minimize, Some(i)) => GroupAction::Minimize(wins[i]),
        (GroupClick::Cycle, Some(i)) => GroupAction::Raise(wins[(i + 1) % wins.len()]),
    }
}

/// The window of `wins` used last: the first in the z-order, the always-on-top ones after the normal ones (an overlay must not win).
unsafe fn last_used(wins: &[HWND], active: HWND) -> Option<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut all as *mut _ as LPARAM);
    let z: Vec<(HWND, bool)> = all.into_iter().filter(|w| wins.contains(w)).map(|w| (w, GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0)).collect();
    wins::switcher_order(&z, active).into_iter().next()
}

/// A left click on the button of `wins` (several windows). false: the setting is the default, the caller shows the list.
pub(crate) unsafe fn click_group(wins: &[HWND]) -> bool {
    let mode = i18n::style::group_click();
    if mode == GroupClick::Default {
        return false;
    }
    let fg = GetForegroundWindow();
    // the buttons keep their windows in z-order, which changes with every click: a sorted copy gives Cycle its fixed order
    let mut ordered = wins.to_vec();
    ordered.sort_unstable_by_key(|&w| w as usize);
    match group_action(mode, &ordered, Some(fg).filter(|&f| !f.is_null() && IsIconic(f) == 0), last_used(wins, fg)) {
        GroupAction::List => return false,
        GroupAction::Minimize(w) => {
            new_request(w);
            ShowWindowAsync(w, SW_MINIMIZE); // never wait for the app
        }
        GroupAction::Raise(w) => bring(w),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modes_raise_the_last_used_window_minimize_the_one_in_front_or_move_on() {
        let wins = [10u32, 20, 30];
        let act = |mode, front, last| group_action(mode, &wins, front, last);
        // none of them in front: the one used last comes up (the first one when that is not one of them), in every mode
        for mode in [GroupClick::Minimize, GroupClick::Cycle] {
            assert_eq!(act(mode, None, Some(20)), GroupAction::Raise(20));
            assert_eq!(act(mode, Some(99), Some(30)), GroupAction::Raise(30), "a window of another button is in front");
            assert_eq!(act(mode, None, Some(99)), GroupAction::Raise(10));
        }
        // one in front: Minimize puts it away, Cycle goes to the next and round again
        assert_eq!(act(GroupClick::Minimize, Some(20), Some(20)), GroupAction::Minimize(20));
        assert_eq!([10, 20, 30].map(|f| act(GroupClick::Cycle, Some(f), Some(f))), [20, 30, 10].map(GroupAction::Raise));
        // the default is the list, and a button without windows has none to act on
        assert_eq!(act(GroupClick::Default, Some(10), Some(10)), GroupAction::List);
        assert_eq!(group_action::<u32>(GroupClick::Cycle, &[], None, None), GroupAction::List);
    }
}
