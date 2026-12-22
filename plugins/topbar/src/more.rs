//! topbar: the app buttons that did not fit a bar. The layout leaves the last ones off and puts "+N" in their place
//! (`ui::bar`); here is that button's popup (`ui::more_popup`): which apps it lists, and what a click on one does. A hidden
//! button keeps its key (its place in the bar's list), so everything that works by key works for it: Win+1..9, the click
//! rules, the jump list, which opens from "+N" (shares main.rs's items through `super::*`).
use super::*;

thread_local! {
    static BAR_OF: Cell<HWND> = const { Cell::new(null_mut()) }; // the bar whose "+N" the popup was opened from
    static SHOWN: Cell<u64> = const { Cell::new(0) }; // what the open popup lists: read again when the bar draws something else
}

/// How many apps of the bar being served have no button.
fn hidden_on(b: &bars::BarCx) -> usize {
    b.ui.try_borrow().ok().and_then(|u| u.as_ref().map(|u| u.layout().hidden)).unwrap_or(0)
}

/// The hint of "+N" on the bar being served.
pub(crate) fn tip() -> String {
    ui::more_popup::MorePanel::hint(bars::cur().map_or(0, |b| hidden_on(&b)))
}

/// What the app behind a button is called: the pin's shortcut, else the app of its first window.
unsafe fn name_of(pin: Option<usize>, wins: &[HWND]) -> String {
    if let Some((lnk, manager)) = pin.and_then(|p| PINS.with_borrow(|p2| p2.get(p).map(|x| (wstr_of(&x.lnk), x.file_manager)))) {
        if manager {
            return file_manager::NAME.into();
        }
        let stem = std::path::Path::new(&lnk).file_stem().unwrap_or_default().to_string_lossy().to_string();
        return stem.chars().take(1).flat_map(char::to_uppercase).chain(stem.chars().skip(1)).collect();
    }
    wins.first().map_or_else(String::new, |&w| appid::of(w, &win_meta(w).0).name.clone())
}

/// The apps behind "+N" of the bar the popup belongs to, read afresh while it is open.
fn rows() -> Vec<ui::more_popup::Row> {
    let Some(b) = bars::of(BAR_OF.get()) else { return Vec::new() };
    let shown = b.btns.borrow();
    let first = shown.len().saturating_sub(hidden_on(&b));
    // SAFETY: reads the foreground window and the windows' own properties.
    unsafe {
        let fg = GetForegroundWindow();
        BTNS.with_borrow(|btns| {
            shown.iter().enumerate().skip(first).filter_map(|(i, bb)| btns.get(bb.idx).map(|x| ui::more_popup::Row { app: app_view(x, &bb.wins, fg), name: name_of(x.pin, &bb.wins), key: i as i32 + 1 })).collect()
        })
    }
}

/// What a press on a cell is, as the same press on the app's button is (`wndproc`).
#[derive(Debug, PartialEq)]
enum Press {
    List,
    /// One more copy of the app: Shift+click, and the middle button when the settings say so.
    Instance,
    Click,
}

fn press_of(b: ui::panel::Button, shift_click: bool, middle_new: bool) -> Press {
    use ui::panel::Button;
    match b {
        Button::Right => Press::List,
        Button::Left if shift_click => Press::Instance,
        Button::Middle if middle_new => Press::Instance,
        _ => Press::Click,
    }
}

/// A click on a cell: what the same click on the app's button does, on the bar the popup came from. Left and middle are the
/// button's own (activate, launch, the group-click rules; close the window, or one more copy), right is its jump list, which
/// opens from "+N".
fn act(key: i32, b: ui::panel::Button) {
    use ui::panel::Button;
    // SAFETY: the bar's own click handlers and the keyboard as it was at the press, on the bar's thread.
    bars::serving(BAR_OF.get(), || unsafe {
        // the popup's click brings no wParam: the same bits from the keyboard (MK_LBUTTON 1, MK_SHIFT 4, MK_CONTROL 8)
        let held = |vk: u16| GetKeyState(i32::from(vk)) < 0;
        let keys = 1 | (usize::from(held(VK_SHIFT)) * 4) | (usize::from(held(VK_CONTROL)) * 8);
        match press_of(b, shift_click(WM_LBUTTONDOWN, keys), i18n::style::MIDDLE_NEW.get()) {
            Press::List => jump_list(key),
            Press::Instance => launch_instance(key),
            Press::Click => click(key, b == Button::Left, b == Button::Middle),
        }
    });
}

/// "+N" was clicked: its popup opens, or closes.
pub(crate) unsafe fn toggle() {
    ui::panel::toggle(ui::panel::Id::More, || {
        let b = bars::cur()?;
        let a = anchor(MORE)?;
        BAR_OF.set(b.hwnd);
        SHOWN.set(0);
        // the design hangs it 16 px above the button, and the button stands inside the bar
        let gap = 16.0 - (a.button.1 - a.bar.1) as f32 / b.scale.get();
        Some((Box::new(ui::more_popup::MorePanel::new(rows, act, gap)), a))
    });
}

/// A frame of bar `hwnd` was drawn with `hidden` of `view`'s apps behind "+N": the open popup of that bar reads them again when
/// they are not what it lists, and closes when every button fits again.
pub(crate) fn drawn(hwnd: HWND, view: &barui::View, hidden: usize) {
    use std::hash::{Hash, Hasher};
    if hwnd != BAR_OF.get() || !ui::panel::is_open(ui::panel::Id::More) {
        return;
    }
    if hidden == 0 {
        return ui::panel::close();
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for a in &view.apps[view.apps.len().saturating_sub(hidden)..] {
        (a.icon.0 as usize, a.wins, a.flash, a.overlay.0 as usize, a.count, a.mark.map(|m| [m.r.to_bits(), m.g.to_bits(), m.b.to_bits()])).hash(&mut h);
    }
    let sig = h.finish() | 1;
    if SHOWN.replace(sig) != sig {
        ui::panel::refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::panel::Button;

    #[test]
    fn a_press_in_plus_n_is_the_press_on_the_button() {
        assert_eq!(press_of(Button::Middle, false, true), Press::Instance, "the setting: a new window, not a closed one");
        assert_eq!(press_of(Button::Middle, false, false), Press::Click);
        assert_eq!(press_of(Button::Left, true, false), Press::Instance);
        assert_eq!(press_of(Button::Left, false, true), Press::Click);
        assert_eq!(press_of(Button::Right, false, true), Press::List);
    }
}
