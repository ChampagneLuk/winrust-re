//! The list of the bar's menu (the mockup's `.bme`) and the items that are not in it (`.bmo`). A row is 40 high, 13 lower when a rule
//! stands over it; its buttons are quiet until the pointer or the focus is on it. A row that is carried follows the pointer, its place
//! in the list is faint, and a line of the accent says where it would go.
use super::*;
use crate::{
    app::{B_DOWN, B_OUT, B_RULE, B_UP, ID_BAR_OUT, bar_id},
    barpage::BarRow,
};
use winrust_common::barmenu::Item;

const PAD: f32 = 8.0;
const ROW: f32 = 40.0;
const RULE: f32 = 13.0;
/// A button of a row, 2 apart from the next, the last 6 from the row's edge.
const BTN: f32 = 28.0;
const BTNS: f32 = 4.0 * BTN + 3.0 * 2.0;
/// An item that is not in the menu, 8 apart from its neighbours.
const CHIP: f32 = 32.0;
const CHIP_FONT: Font = Font::new(12.5, 500);

pub(super) fn bar_height(rows: &[BarRow]) -> f32 {
    2.0 * PAD + rows.iter().map(|r| ROW + if r.rule { RULE } else { 0.0 }).sum::<f32>()
}

pub(super) const fn out_height(lines: usize) -> f32 {
    28.0 + lines as f32 * CHIP + (lines as f32 - 1.0) * 8.0
}

impl Settings {
    pub(super) fn paint_bar_menu(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, ex: Rect, rows: &[BarRow]) {
        let mut y = ex.y + PAD;
        self.bar_spots = rows
            .iter()
            .map(|r| {
                y += if r.rule { RULE } else { 0.0 };
                y += ROW;
                Rect::new(ex.x + PAD, y - ROW, ex.w - 2.0 * PAD, ROW)
            })
            .collect();
        let (spots, over) = (self.bar_spots.clone(), self.bar_over());
        let carried = self.bar_drag.filter(|d| d.moved && d.from < rows.len());
        for (i, (row, &r)) in rows.iter().zip(&spots).enumerate() {
            if row.rule {
                c.fill(Rect::new(r.x + 8.0, r.y - 7.0, r.w - 16.0, 1.0), 0.0, ink(0.12));
            }
            let hot = f.item(bar_id(i, 0), r);
            f.cursor(Cursor::Move);
            // the pointer on a button of the row is on the row too
            let on = f.hover.is_some_and(|h| (bar_id(i, 0)..=bar_id(i, B_OUT)).contains(&h)) && carried.is_none();
            let lit = f.tween(bar_id(i, 0), 2, f32::from(on), 140, EASE).max(if carried.is_none() { hot.hover } else { 0.0 });
            c.fill(r, 9.0, ink(0.05 * lit));
            c.faded(if carried.is_some_and(|d| d.from == i) { 0.4 } else { 1.0 }, |c| {
                self.bar_row(c, row, r);
                self.bar_buttons(c, f, i, rows.len(), row, r, lit);
            });
        }
        if let (Some(d), Some(to)) = (carried, over) {
            let at = spots.get(to).map_or_else(|| spots.last().map_or(0.0, |r| r.y + r.h), |r| r.y - 2.0);
            c.fill(Rect::new(ex.x + PAD, at, ex.w - 2.0 * PAD, 2.0), 1.0, acc());
            // the row that is carried stands beside the line on the pointer's side, so that it never hides where it goes
            let y = if d.at.1 >= at + 1.0 { at + 5.0 } else { at - ROW - 3.0 };
            let y = f.tween(bar_id(0, 0), 3, y - ex.y, 120, SPRING) + ex.y;
            let r = Rect { x: ex.x + PAD + 6.0, y, ..spots[d.from] };
            c.outside(r, 9.0, |c| c.shadow(r, 9.0, 8.0, 24.0, Rgba::css(0, 0, 0, 0.3)));
            c.fill(r, 9.0, winrust_ui::widgets::look::MENU_SOLID);
            c.ring(r, 9.0, 1.0, ink(0.06));
            self.bar_row(c, &rows[d.from], r);
        }
    }
    /// The grip, the picture, the name and the words at the right.
    fn bar_row(&self, c: &mut Canvas<'_>, row: &BarRow, r: Rect) {
        for (dx, dy) in [(2.5, 3.0), (7.5, 3.0), (2.5, 8.0), (7.5, 8.0), (2.5, 13.0), (7.5, 13.0)] {
            c.circle(r.x + 8.0 + dx, r.cy() - 8.0 + dy, 1.2, T4);
        }
        c.faded(if row.here { 1.0 } else { 0.5 }, |c| c.icon(row.item.icon(), (r.x + 28.0 + 8.0, r.cy()), 16.0, 1.8, T2, 0.0));
        let right = r.x + r.w - 6.0 - BTNS - 10.0;
        let x = r.x + 54.0;
        let mut nw = if row.note.is_empty() { 0.0 } else { c.measure(&row.note, SMALL).ceil() };
        if row.here && c.measure(row.item.label(), BODY_M) > right - nw - 10.0 - x {
            nw = 0.0; // a narrow window: the name comes before its shortcut
        }
        if nw > 0.0 {
            c.text(&row.note, Rect::new(right - nw, r.y, nw, r.h), SMALL, T3, Align::End);
        }
        c.faded(if row.here { 1.0 } else { 0.5 }, |c| c.text_fit(row.item.label(), Rect::new(x, r.y, (right - nw - 10.0 - x).max(0.0), r.h), BODY_M, T1, Align::Start));
    }

    /// The line over the row, up, down, out of the menu.
    #[allow(clippy::too_many_arguments)] // the frame, the row, where it is in the list and on the page
    fn bar_buttons(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, i: usize, n: usize, row: &BarRow, r: Rect, lit: f32) {
        let fixed = row.item == Item::BarSettings;
        let list: [(Id, &str, &'static str, bool); 4] = [
            (
                B_RULE,
                "M4 8h16M8 14h8M8 18h8",
                if row.rule { t!("Убрать линию сверху", "Remove the line above", ja: "上の線を削除", pt: "Remover a linha acima", zh: "移除上方的分隔线") } else { t!("Добавить линию сверху", "Add a line above", ja: "上に線を追加", pt: "Adicionar uma linha acima", zh: "在上方添加分隔线") },
                i > 0,
            ),
            (B_UP, "M6 15l6-6 6 6", t!("Выше", "Move up", ja: "上へ移動", pt: "Mover para cima", zh: "上移"), i > 0),
            (B_DOWN, "M6 9l6 6 6-6", t!("Ниже", "Move down", ja: "下へ移動", pt: "Mover para baixo", zh: "下移"), i + 1 < n),
            (
                B_OUT,
                if fixed { look::LOCK } else { "M7 7l10 10M17 7L7 17" },
                if fixed { t!("«Настройки панели» всегда остаются в меню", "Bar settings always stay in the menu", ja: "「バーの設定」は常にメニューに残ります", pt: "As configurações da barra sempre ficam no menu", zh: "“任务栏设置”始终保留在菜单中") } else { t!("Убрать из меню", "Remove from the menu", ja: "メニューから削除", pt: "Remover do menu", zh: "从菜单中移除") },
                !fixed,
            ),
        ];
        let x = r.x + r.w - 6.0 - BTNS;
        let within = (B_RULE..=B_OUT).any(|p| f.focused(bar_id(i, p)));
        let shown = if within { 1.0 } else { 0.4 + 0.6 * lit };
        for (k, (part, d, tip, live)) in list.into_iter().enumerate() {
            let b = Rect::new(x + k as f32 * (BTN + 2.0), r.cy() - BTN / 2.0, BTN, BTN);
            let hot = if live { f.focusable(bar_id(i, part), b) } else { f.item(bar_id(i, part), b) };
            if live {
                f.hand();
            }
            f.tip(tip);
            let (over, on) = (if live { hot.hover } else { 0.0 }, part == B_RULE && row.rule);
            c.faded(shown * if live { 1.0 } else { 0.3 }, |c| {
                c.fill(b, 7.0, ink(0.09 * over));
                c.icon(d, (b.cx(), b.cy()), 13.0, 2.2, if on { acc().accent_text() } else { T3.mix(T1, over) }, 0.0);
            });
            if hot.focus {
                c.ring(b.inset(-2.0), 9.0, 2.0, winrust_ui::widgets::look::focus_ring().fade(0.9));
            }
        }
    }

    /// The items that are not in the menu: a click puts one back. They wrap by their real widths, so the card may turn out a line
    /// higher or lower than it was laid out: the next frame has it right.
    pub(super) fn paint_bar_out(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, ex: Rect, out: &[Item]) {
        let (x0, right) = (ex.x + 16.0, ex.x + ex.w - 16.0);
        let (mut x, mut y, mut lines) = (x0, ex.y + 14.0, 1);
        for (k, item) in out.iter().enumerate() {
            let label = item.label();
            let w = (10.0 + 15.0 + 8.0 + c.measure(label, CHIP_FONT).ceil() + 8.0 + 11.0 + 10.0).min(right - x0);
            if x > x0 && x + w > right {
                (x, y, lines) = (x0, y + CHIP + 8.0, lines + 1);
            }
            let r = Rect::new(x, y, w, CHIP);
            x += w + 8.0;
            let hot = f.focusable(ID_BAR_OUT + k as Id, r);
            f.hand();
            f.tip(tf!("Вернуть: {}", "Put back: {}", ja: "戻す: {}", pt: "Devolver: {}", zh: "放回：{}", label));
            c.fill(r, 9.0, ink(0.06 + 0.04 * hot.hover));
            c.icon(item.icon(), (r.x + 10.0 + 7.5, r.cy()), 15.0, 1.8, T1, 0.0);
            c.text_fit(label, Rect::new(r.x + 33.0, r.y, r.w - 33.0 - 29.0, r.h), CHIP_FONT, T1, Align::Start);
            c.icon(look::PLUS, (r.x + r.w - 10.0 - 5.5, r.cy()), 11.0, 2.4, T1.fade(0.6), 0.0);
            if hot.focus {
                c.ring(r.inset(-3.0), 12.0, 2.0, winrust_ui::widgets::look::focus_ring().fade(0.9));
            }
        }
        if self.bar_lines != lines {
            self.bar_lines = lines;
            f.due(f.now);
        }
    }
}