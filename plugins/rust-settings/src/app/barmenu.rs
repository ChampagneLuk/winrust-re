//! The bar's menu being arranged (barpage.rs): a row dragged by the pointer, its four buttons, the items put back. Every change is
//! written at once; the bar shows it the next time its menu opens.

use super::*;
use winrust_common::barmenu::Menu;

/// A row that is held, and carried once the pointer has left the spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarDrag {
    pub from: usize,
    /// The pointer from the row's top when it went down.
    pub grab: f32,
    /// Where the button went down, and where the pointer is.
    pub start: (f32, f32),
    pub at: (f32, f32),
    pub moved: bool,
}

/// The buttons of a row, after the row itself (part 0).
pub const B_RULE: Id = 1;
pub const B_UP: Id = 2;
pub const B_DOWN: Id = 3;
pub const B_OUT: Id = 4;

#[must_use]
pub const fn bar_id(row: usize, part: Id) -> Id {
    ID_BAR + row as Id * 8 + part
}

impl Settings {
    /// Before which row the row that is carried would go (the number of the rows: after the last).
    #[must_use]
    pub fn bar_over(&self) -> Option<usize> {
        let d = self.bar_drag.filter(|d| d.moved)?;
        Some(self.bar_spots.iter().filter(|r| r.cy() < d.at.1).count())
    }

    /// Changes the menu and writes it; what could not be written is said, and the list stays as it was.
    fn bar_change(&mut self, cx: &mut Cx, f: impl FnOnce(&mut Menu)) -> bool {
        let old = os().bar_menu();
        let mut m = old.clone();
        f(&mut m);
        let ok = m == old || os().bar_menu_save(&m);
        if !ok {
            self.say(denied(), cx);
        }
        self.read_page();
        cx.invalidate();
        ok
    }

    pub(super) fn bar_down(&mut self, id: Id, b: Button, x: f32, y: f32) {
        self.bar_mouse = true;
        let (row, part) = ((id - ID_BAR) as usize / 8, (id - ID_BAR) % 8);
        if part == 0 && b == Button::Left
            && let Some(r) = self.bar_spots.get(row)
        {
            self.bar_drag = Some(BarDrag { from: row, grab: y - r.y, start: (x, y), at: (x, y), moved: false });
        }
    }

    pub(super) fn bar_move(&mut self, x: f32, y: f32) {
        let Some(d) = self.bar_drag.as_mut() else { return };
        d.at = (x, y);
        d.moved |= (x - d.start.0).abs().max((y - d.start.1).abs()) > 4.0;
        // the list goes on under a row that is carried to the window's edge
        if d.moved && (y < 96.0 || y > self.win.1 - 40.0) {
            scroll::wheel(&mut self.scroll, Some((x, y)), if y < 96.0 { 1.0 } else { -1.0 }, 12.0, anim::now_ms());
        }
    }

    pub(super) fn bar_drop(&mut self, cx: &mut Cx) {
        let to = self.bar_over();
        if let (Some(d), Some(to)) = (self.bar_drag.take(), to) {
            self.bar_change(cx, |m| _ = m.shift(d.from, to));
        }
    }

    /// A click on a button of row `row`. With the keyboard the focus goes with the row, to a button that can still be pressed.
    pub(super) fn bar_click(&mut self, row: usize, part: Id, cx: &mut Cx) {
        let by_mouse = std::mem::take(&mut self.bar_mouse);
        let n = os().bar_menu().rows.len();
        let mut at = (row, part);
        match part {
            B_RULE if row > 0 => _ = self.bar_change(cx, |m| m.flip_rule(row)),
            B_UP if row > 0 => {
                if self.bar_change(cx, |m| _ = m.shift(row, row - 1)) {
                    at = (row - 1, if row == 1 { B_DOWN } else { B_UP });
                }
            }
            B_DOWN if row + 1 < n => {
                if self.bar_change(cx, |m| _ = m.shift(row, row + 2)) {
                    at = (row + 1, if row + 2 == n { B_UP } else { B_DOWN });
                }
            }
            B_OUT => {
                self.bar_change(cx, |m| m.remove(row));
                // the row that took its place; "Bar settings" has no button to go to there
                let m = os().bar_menu();
                let near = row.min(m.rows.len().saturating_sub(1));
                at = (near, if m.rows.get(near).is_some_and(|r| r.item == winrust_common::barmenu::Item::BarSettings) { if near + 1 < m.rows.len() { B_DOWN } else { B_UP } } else { B_OUT });
            }
            _ => {}
        }
        if !by_mouse && part > 0 {
            cx.focus(bar_id(at.0, at.1));
        }
    }

    /// A click on item `k` of the ones that are not in the menu: it is the last row now.
    pub(super) fn bar_back(&mut self, k: usize, cx: &mut Cx) {
        if let Some(&item) = os().bar_menu().out().get(k) {
            self.bar_change(cx, |m| m.put_back(item));
        }
    }

    pub(super) fn bar_keys(&mut self, cx: &mut Cx) {
        self.bar_change(cx, |m| m.keys = !m.keys);
    }

    pub(super) fn bar_reset(&mut self, cx: &mut Cx) {
        if self.bar_change(cx, |m| m.rows = Menu::default().rows) {
            self.say(t!("Меню панели снова как было", "The bar menu is back to the default", ja: "バーのメニューを既定に戻しました", pt: "O menu da barra voltou ao padrão", zh: "任务栏菜单已恢复默认"), cx);
        }
    }

    pub(super) fn bar_win10(&mut self, cx: &mut Cx) {
        if self.bar_change(cx, |m| m.rows = Menu::windows10()) {
            self.say(t!("Меню панели теперь как в Windows 10", "Bar menu follows Windows 10", ja: "バーのメニューが Windows 10 と同じになりました", pt: "O menu da barra segue o Windows 10", zh: "任务栏菜单已采用 Windows 10 的顺序"), cx);
        }
    }
}