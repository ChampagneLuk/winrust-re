//! The menus of the bar: right click on an empty spot and on the clock (Win+X has its own panel, `winx`). The mockup's menus in one piece: the jump list's
//! glass (`rgba(16,17,24,.82)`, blur 40, radius 20, padding 8) and the desktop menu's rows (`.dmr`: 38 px, a 17 px icon,
//! the label, a hint on the right, `rgba(255,255,255,.08)` on hover, red for what destroys something), the sections divided
//! by a hairline and rising one after the other. It opens like the jump list does: unrolls from the bar.

use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::HICON;
use winrust_common::style::Side;

use super::anim::{CubicBezier, SNAP, SPRING};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::panel::{Button, Content, Cx, Dir, Entry, Exit, Frame, Id, Inset, Look, Origin, Place, Pose, Shadow};

pub const INK: Rgba = Rgba::css(236, 238, 244, 1.0);
pub const DIM: Rgba = Rgba::css(163, 169, 184, 1.0);
pub const MUTED: Rgba = Rgba::css(138, 144, 162, 1.0);
/// `--t1b`: the letters of a key cap.
const CAP_INK: Rgba = Rgba::pair(0xc9cdd8, 0x343848);
pub const DANGER: Rgba = Rgba::pair(0xff8a8f, 0xc8333a); // `--dangerT`: pink on the dark style, deep red on the light one

pub const PAD: f32 = 8.0;
pub const ROW: f32 = 38.0;
/// A rule between sections: 1 px with 6 px above and below.
const RULE: f32 = 13.0;

/// What stands on the right of a row.
#[derive(Clone, Copy)]
pub enum Hint {
    None,
    /// Keys as little caps: `["Alt", "F4"]`.
    Keys(&'static [&'static str]),
    /// The check mark of a row that is switched on (the file menu's: 13 px, stroke 2.2); a row that is off keeps its room.
    Check(bool),
    /// The check mark of the bar's own menu: 15 px, in the accent; a click flips it and leaves the menu open.
    On(bool),
    /// A combination (`winrust_common::keys`) in one cap: "Win Shift S".
    Combo(u32),
    /// The bar's opacity: a click goes on to the next of the Colors page's and leaves the menu open.
    Opacity(u8),
}

pub struct Item {
    pub icon: &'static str,
    pub label: String,
    pub hint: Hint,
    pub danger: bool,
    /// A rule is drawn above it (a new section begins).
    pub rule: bool,
    /// A program's own icon in the glyph's place (16 px, as the file menu draws a bitmap).
    pub pic: Option<HICON>,
    /// In the bar's own menu: a tile of a strip, its picture over this short word (the label is its tooltip).
    pub tile: Option<&'static str>,
}

impl Item {
    #[must_use]
    pub fn new(icon: &'static str, label: impl Into<String>) -> Self {
        Self { icon, label: label.into(), hint: Hint::None, danger: false, rule: false, pic: None, tile: None }
    }

    /// A row that is switched on and off: a click flips its check mark and leaves the menu open.
    #[must_use]
    pub const fn check(mut self, on: bool) -> Self {
        self.hint = Hint::Check(on);
        self
    }

    #[must_use]
    pub const fn pic(mut self, icon: HICON) -> Self {
        self.pic = Some(icon);
        self
    }

    #[must_use]
    pub const fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// `.jli:nth-child(n)` delays of the jump list's sections, ms.
pub const DELAYS: [u32; 5] = [0, 30, 60, 80, 100];

/// How the glass of a bar's popup unrolls out of the bar and rolls back (`jlIn` / `jlOut`): from a 40 px stub at the bar
/// to the whole box. The mockup's bar is at the bottom; for a side bar the same motion turns toward the bar.
#[must_use]
pub fn reveal(side: Side, (w, h): (f32, f32)) -> (Entry, Exit) {
    let (dx, dy, clip) = match side {
        Side::Bottom => (0.0, 42.0, Inset::new(h - 40.0, w / 2.0 - 20.0, 0.0, w / 2.0 - 20.0, 10.0)),
        Side::Left => (-42.0, 0.0, Inset::new(h / 2.0 - 20.0, w - 40.0, h / 2.0 - 20.0, 0.0, 10.0)),
        Side::Right => (42.0, 0.0, Inset::new(h / 2.0 - 20.0, 0.0, h / 2.0 - 20.0, w - 40.0, 10.0)),
    };
    let origin = Origin::Frac(0.5, 1.0);
    let entry = Entry { from: Pose { opacity: 0.9, dx, dy, k: 1.0, clip: Some(clip) }, dur: 320, ease: SNAP, origin };
    let exit = Exit { to: Pose { opacity: 0.5, dx, dy, k: 1.0, clip: Some(clip) }, dur: 200, ease: super::anim::EXIT, origin };
    (entry, exit)
}

/// The jump list's glass: radius 20, `0 30px 80px rgba(0,0,0,.6)`.
#[must_use]
pub const fn look() -> Look {
    Look::glass(20.0, 0.82, Shadow { dy: 30.0, blur: 80.0, color: Rgba::css(0, 0, 0, 0.6) })
}

/// The width of the key cap of `text` (`kbd`: 11 px, weight 500, padding 1 x 6).
pub fn cap_width(c: &mut Canvas<'_>, text: &str) -> f32 {
    c.measure(text, Font::new(11.0, 500)).ceil() + 12.0
}

/// One key cap with its left edge at `x`, centred on `cy`: radius 4, `plate` white behind it and a lit lower edge.
pub fn cap(c: &mut Canvas<'_>, x: f32, cy: f32, text: &str, ink: Rgba, plate: f32) -> f32 {
    let w = cap_width(c, text);
    let r = Rect::new(x, cy - 7.5, w, 15.0);
    c.fill(r, 4.0, Rgba::white(plate));
    c.fill(Rect::new(r.x + 1.5, r.y + r.h - 1.0, r.w - 3.0, 1.0), 0.0, Rgba::white(0.08));
    c.text(text, r, Font::new(11.0, 500), ink, Align::Center);
    w
}

/// One key cap of a row's hint; returns where the next one to its left ends.
pub fn kbd(c: &mut Canvas<'_>, right: f32, cy: f32, text: &str) -> f32 {
    let w = cap_width(c, text);
    cap(c, right - w, cy, text, DIM, 0.07);
    right - w - 3.0
}

/// A row of a menu: the hover plate, the icon, the label and the hint. `hot` is the hover 0..1.
pub fn draw_row(c: &mut Canvas<'_>, r: Rect, hot: f32, danger: bool, icon: &'static str, label: &str, hint: Hint) {
    let plate = if danger { Rgba::css(229, 72, 77, 0.14) } else { Rgba::white(0.08) };
    draw_row_ink(c, r, plate.alpha(plate.a * hot), icon, if danger { DANGER } else { DIM }, if danger { DANGER } else { INK }, label, hint);
}

/// [`draw_row`] with its colours given: the plate as it is now, the icon's and the label's.
#[allow(clippy::too_many_arguments)]
pub fn draw_row_ink(c: &mut Canvas<'_>, r: Rect, plate: Rgba, icon: &'static str, icon_ink: Rgba, ink: Rgba, label: &str, hint: Hint) {
    c.fill(r, 10.0, plate);
    if !icon.is_empty() {
        c.icon(icon, (r.x + 10.0 + 8.5, r.cy()), 17.0, 1.8, icon_ink, 0.0);
    }
    let mut right = r.x + r.w - 10.0;
    match hint {
        Hint::Keys(keys) => {
            for k in keys.iter().rev() {
                right = kbd(c, right, r.cy(), k);
            }
            right += 3.0;
        }
        Hint::Check(on) => {
            if on {
                c.icon(crate::filemenu::CHECK, (right - 6.5, r.cy()), 13.0, 2.2, DIM, 0.0);
            }
            right -= 13.0 + 3.0;
        }
        Hint::On(true) => {
            c.icon(crate::filemenu::CHECK, (right - 7.5, r.cy()), 15.0, 2.4, Rgba::colorref(winrust_common::style::pal().accent), 0.0);
            right -= 15.0 + 4.0;
        }
        Hint::Combo(combo) => {
            let caps = winrust_common::keys::caps(combo).join(" ");
            let w = cap_width(c, &caps);
            // (a long name of the row comes before its keys: "Gerenciador de Tarefas")
            if !caps.is_empty() && c.measure(label, Font::new(13.0, 400)) <= right - w - 12.0 - (r.x + 39.0) {
                cap(c, right - w, r.cy(), &caps, CAP_INK, 0.08);
                right -= w + 4.0;
            }
        }
        Hint::Opacity(v) => {
            let (text, font) = (format!("{v}%"), Font::new(12.0, 400));
            let w = c.measure(&text, font).ceil();
            c.text(&text, Rect::new(right - w, r.y, w, r.h), font, MUTED, Align::End);
            right -= w + 4.0;
        }
        Hint::None | Hint::On(false) => {}
    }
    let x = r.x + 10.0 + 17.0 + 12.0;
    c.text_fit(label, Rect::new(x, r.y, (right - 8.0 - x).max(10.0), r.h), Font::new(13.0, 400), ink, Align::Start);
}

struct Placed {
    rect: Rect,
    section: usize,
}

pub struct MenuPanel {
    items: Vec<Item>,
    rows: Vec<Placed>,
    /// The y of each rule.
    rules: Vec<f32>,
    size: (f32, f32),
    side: Side,
    place: Place,
    pick: Rc<dyn Fn(usize)>,
    /// A caption over the rows (the jump list's "Recent": 12 px, weight 500, muted).
    title: Option<String>,
    /// Where the rows show (the box less its padding and the caption) and how far they are scrolled: a list that is taller than
    /// the room even with its rows at 30 scrolls in it.
    view: Rect,
    scroll: Cell<f32>,
    /// The menu of the bar itself, in the look of its own board (`.bmm`).
    own: bool,
}

/// The menu of the bar itself: 300 wide, rows of 36 that touch and 6 px round a rule; with more than 13 lines 32 and 4 (`.dense`).
pub const BAR_W: f32 = 300.0;
const MANY: usize = 13;
/// Its tiles (`.bmt`): 56 high, 4 apart.
const TILE_H: f32 = 56.0;
const TILE_GAP: f32 = 4.0;

/// The caption's line: the jump list's 26.
const TITLE: f32 = 26.0;

impl MenuPanel {
    /// `max_h` is the room there is (DIPs): a menu that is taller shrinks its rows to fit (down to 30), then scrolls.
    #[must_use]
    pub fn new(items: Vec<Item>, width: f32, max_h: f32, side: Side, pick: impl Fn(usize) + 'static) -> Self {
        Self::titled(None, items, width, max_h, side, pick)
    }

    /// [`MenuPanel::new`] under a caption.
    #[must_use]
    pub fn titled(title: Option<String>, items: Vec<Item>, width: f32, max_h: f32, side: Side, pick: impl Fn(usize) + 'static) -> Self {
        let rules = items.iter().skip(1).filter(|i| i.rule).count() as f32;
        let n = items.len() as f32;
        let top = PAD + if title.is_some() { TITLE } else { 0.0 };
        let fixed = top + PAD + rules * RULE + (n - 1.0 - rules).max(0.0) * 1.0;
        let row = ((max_h - fixed) / n.max(1.0)).clamp(30.0, ROW);
        let (mut y, mut section) = (top, 0);
        let (mut rows, mut rule_ys) = (Vec::new(), Vec::new());
        for (i, it) in items.iter().enumerate() {
            if it.rule && i > 0 {
                rule_ys.push(y + 6.0);
                y += RULE;
                section += 1;
            } else if i > 0 {
                y += 1.0;
            }
            rows.push(Placed { rect: Rect::new(PAD, y, width - 2.0 * PAD, row), section });
            y += row;
        }
        let h = (y + PAD).min(max_h.max(top + 30.0 + PAD));
        let view = Rect::new(0.0, top, width, h - PAD - top);
        Self { items, rows, rules: rule_ys, size: (width, h), side, place: Place { gap: 8.0, ..Place::default() }, pick: Rc::new(pick), title, view, scroll: Cell::new(0.0), own: false }
    }

    /// The menu of the bar itself. Its [`Item::tile`]s stand side by side, a strip for every run of them.
    #[must_use]
    pub fn bar(items: Vec<Item>, max_h: f32, side: Side, pick: impl Fn(usize) + 'static) -> Self {
        // the runs: a row alone, or the tiles up to the next rule
        let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            match runs.last_mut() {
                Some(r) if it.tile.is_some() && !it.rule && items[r.start].tile.is_some() => r.end = i + 1,
                _ => runs.push(i..i + 1),
            }
        }
        let dense = runs.len() > MANY;
        let (row, gap) = if dense { (32.0, 4.0) } else { (36.0, 6.0) };
        let rules = items.iter().skip(1).filter(|i| i.rule).count() as f32;
        let strips = runs.iter().filter(|r| items[r.start].tile.is_some()).count() as f32;
        let fixed = 2.0 * PAD + rules * (2.0 * gap + 1.0) + strips * TILE_H;
        let row = ((max_h - fixed) / (runs.len() as f32 - strips).max(1.0)).clamp(28.0, row);
        let (mut y, mut section, inner) = (PAD, 0, BAR_W - 2.0 * PAD);
        let (mut rows, mut rule_ys) = (Vec::new(), Vec::new());
        for r in runs {
            if items[r.start].rule && r.start > 0 {
                rule_ys.push(y + gap);
                y += 2.0 * gap + 1.0;
                section += 1;
            }
            let tiles = items[r.start].tile.is_some();
            let n = r.len() as f32;
            let (w, h) = if tiles { ((inner - (n - 1.0) * TILE_GAP) / n, TILE_H) } else { (inner, row) };
            rows.extend((0..r.len()).map(|k| Placed { rect: Rect::new(PAD + k as f32 * (w + TILE_GAP), y, w, h), section }));
            y += h;
        }
        let h = (y + PAD).min(max_h.max(28.0 + 2.0 * PAD));
        // from the click: 20 px to the right of the box's edge, beside a side bar 60 px under its top (see `menus::bar_menu`)
        let place = Place { along: super::panel::Along::Start, gap: if side == Side::Bottom { 8.0 } else { 12.0 } };
        Self { items, rows, rules: rule_ys, size: (BAR_W, h), side, place, pick: Rc::new(pick), title: None, view: Rect::new(0.0, PAD, BAR_W, h - 2.0 * PAD), scroll: Cell::new(0.0), own: true }
    }

    /// The bar's own menu: its rows, tiles and rules, all at once.
    fn draw_own(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        for (i, (it, p)) in self.items.iter().zip(&self.rows).enumerate() {
            let (r, hot) = (p.rect, f.hover(i as i32, 140, SPRING));
            if let Some(word) = it.tile {
                c.fill(r, 11.0, Rgba::white(0.05 + 0.04 * hot));
                // the picture (18) and the word (its line 13) with 5 between them, in the middle
                c.icon(it.icon, (r.cx(), r.y + 10.0 + 9.0), 18.0, 1.7, INK, 0.0);
                c.text_fit(word, Rect::new(r.x + 2.0, r.y + 33.0, r.w - 4.0, 13.0), Font::new(11.0, 400), DIM, Align::Center);
            } else {
                draw_row(c, r, hot, it.danger, it.icon, &it.label, it.hint);
            }
        }
        for &y in &self.rules {
            c.fill(Rect::new(PAD + 10.0, y, self.size.0 - 2.0 * PAD - 20.0, 1.0), 0.0, Rgba::white(0.08));
        }
    }

    /// How far the rows can be scrolled: 0 for a list that fits.
    fn max_scroll(&self) -> f32 {
        self.rows.last().map_or(0.0, |r| (r.rect.y + r.rect.h - self.view.y - self.view.h).max(0.0))
    }

    /// The rows, each section rising after the one before.
    fn draw_rows(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        if self.own {
            return self.draw_own(c, f);
        }
        let sections = self.rows.last().map_or(0, |r| r.section + 1);
        for s in 0..sections {
            let rise = f.rise(DELAYS[s.min(DELAYS.len() - 1)], 300, SNAP, 12.0, 1.0);
            let (lo, hi) = (self.rows.iter().position(|r| r.section == s).unwrap_or(0), self.rows.iter().rposition(|r| r.section == s).unwrap_or(0));
            let top = self.rows[lo].rect;
            rise.draw(c, (top.cx(), top.y), |c| {
                for i in lo..=hi {
                    let (it, r) = (&self.items[i], self.rows[i].rect);
                    let hot = f.hover(i as i32, 140, SPRING);
                    draw_row(c, r, hot, it.danger, if it.pic.is_some() { "" } else { it.icon }, &it.label, it.hint);
                    if let Some(pic) = it.pic {
                        c.hicon(pic, Rect::new(r.x + 10.0 + 0.5, r.cy() - 8.0, 16.0, 16.0), 1.0);
                    }
                }
                if s > 0 {
                    let y = self.rules[s - 1];
                    c.fill(Rect::new(PAD + 8.0, y, self.size.0 - 2.0 * PAD - 16.0, 1.0), 0.0, Rgba::white(0.07));
                }
            });
        }
    }

    #[cfg(test)]
    #[must_use]
    pub const fn height(&self) -> f32 {
        self.size.1
    }
}

impl Content for MenuPanel {
    fn id(&self) -> Id {
        Id::Menu
    }

    fn look(&self) -> Look {
        if self.own { Look { saturate: 1.5, ..Look::glass(18.0, 0.9, Shadow { dy: 24.0, blur: 64.0, color: Rgba::css(0, 0, 0, 0.5) }) } } else { look() }
    }

    fn entry(&self) -> Entry {
        if self.own {
            // `ovIn`: from `opacity: 0; translateY(6px)` in .18 s
            return Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: 6.0, k: 1.0, clip: None }, dur: 180, ease: CubicBezier::new(0.2, 0.8, 0.2, 1.0), origin: Origin::Frac(0.5, 1.0) };
        }
        reveal(self.side, self.size).0
    }

    fn exit(&self) -> Exit {
        if self.own {
            return Exit::none();
        }
        reveal(self.side, self.size).1
    }

    fn place(&self) -> Place {
        self.place
    }

    fn size(&mut self, _g: &mut Gfx) -> (f32, f32) {
        self.size
    }

    fn settle(&self) -> u32 {
        if self.own { 0 } else { 500 }
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        // a tile has room for a short word: its tooltip has the whole
        let i = id as usize;
        self.items.get(i).filter(|it| it.tile.is_some()).map(|it| (it.label.clone(), self.rows[i].rect))
    }

    fn tip_at_item(&self, _id: i32) -> bool {
        true
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let out = f.fade_out(100);
        let (view, scroll, max) = (self.view, self.scroll.get(), self.max_scroll());
        c.faded(out, |c| {
            if let Some(t) = &self.title {
                c.text_fit(t, Rect::new(PAD + 10.0, PAD + 4.0, self.size.0 - 2.0 * PAD - 20.0, 18.0), Font::new(12.0, 500), MUTED, Align::Start);
            }
            if max <= 0.0 {
                return self.draw_rows(c, f);
            }
            // the list, scrolled and cut to its viewport, with the file menu's scroll bar
            c.clipped(view, |c| c.transformed(0.0, 0.0, 1.0, 0.0, -scroll, |c| self.draw_rows(c, f)));
            super::file_menu::scrollbar(c, Rect::new(view.x, view.y, view.w - 2.0, view.h), scroll, view.h + max); // clear of the ring
        });
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        if !self.view.contains(x, y) {
            return None;
        }
        let y = y + self.scroll.get();
        self.rows.iter().position(|r| r.rect.contains(x, y)).map(|i| i as i32)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if b == Button::Middle {
            return;
        }
        let pick = Rc::clone(&self.pick);
        let i = id as usize;
        match self.items.get_mut(i).map(|it| &mut it.hint) {
            Some(Hint::Check(on) | Hint::On(on)) => *on = !*on,
            Some(Hint::Opacity(v)) => *v = crate::menus::next_opacity(*v),
            _ => return cx.close_then(move || pick(i)),
        }
        cx.run(move || pick(i)); // the menu stays: several rows are switched in one go
    }

    fn wheel(&mut self, _x: f32, _y: f32, up: bool) {
        self.scroll.set((self.scroll.get() + if up { -48.0 } else { 48.0 }).clamp(0.0, self.max_scroll()));
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let n = self.items.len() as i32;
        let (tile, top) = (|i: i32| self.items.get(i as usize).is_some_and(|it| it.tile.is_some()), |i: i32| self.rows[i as usize].rect.y);
        let i = match (from, dir) {
            (_, Dir::First) | (None, Dir::Down | Dir::Right) => 0,
            (_, Dir::Last) | (None, Dir::Up | Dir::Left) => n - 1,
            // out of a strip of tiles, and into one by its first
            (Some(i), Dir::Down) if tile(i) => (i..n).find(|&k| top(k) > top(i)).unwrap_or(i),
            (Some(i), Dir::Up) => {
                let up = (0..i).rev().find(|&k| top(k) < top(i)).unwrap_or(if tile(i) { i } else { 0 });
                if tile(up) && up != i { (0..=up).find(|&k| top(k) == top(up)).unwrap_or(up) } else { up }
            }
            (Some(i), Dir::Left) => i - 1,
            (Some(i), Dir::Down | Dir::Right) => i + 1,
        };
        let i = (n > 0).then(|| i.clamp(0, n - 1))?;
        // the keys bring the row they reach into view
        let r = self.rows[i as usize].rect;
        self.scroll.set(super::file_menu::reveal(self.scroll.get(), r.y - self.view.y, r.h, self.view.h).clamp(0.0, self.max_scroll()));
        Some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checked_row_flips_and_leaves_the_menu_open_and_a_plain_row_closes_it() {
        let got = Rc::new(Cell::new(None));
        let g = Rc::clone(&got);
        let rows = vec![Item::new("", "a").check(true), Item::new("", "b").check(false), Item::new("M0 0", "plain")];
        let mut m = MenuPanel::titled(Some("Icons".into()), rows, 288.0, 900.0, Side::Bottom, move |i| g.set(Some(i)));
        assert_eq!(m.rows[0].rect.y, PAD + TITLE, "the caption's line stands over the rows");
        for (i, on) in [(1, true), (1, false), (0, false)] {
            let mut cx = Cx::default();
            m.click(i, Button::Left, &mut cx);
            assert!(!cx.close, "several rows are switched in one go");
            cx.run_for_test();
            assert!(got.take() == Some(i as usize) && matches!(m.items[i as usize].hint, Hint::Check(x) if x == on));
        }
        let mut cx = Cx::default();
        m.click(2, Button::Left, &mut cx);
        assert!(cx.close && matches!(m.items[2].hint, Hint::None));
    }

    #[test]
    fn a_list_taller_than_the_room_scrolls_by_the_wheel_and_the_keys() {
        let rows = |n: usize| (0..n).map(|i| Item::new("", format!("icon {i}")).check(i < 3)).collect::<Vec<_>>();
        let fits = MenuPanel::titled(Some("t".into()), rows(8), 288.0, 800.0, Side::Bottom, |_| {});
        assert_eq!((fits.max_scroll(), fits.rows[0].rect.h), (0.0, ROW));
        let mut m = MenuPanel::titled(Some("t".into()), rows(60), 288.0, 800.0, Side::Bottom, |_| {});
        assert_eq!((m.height(), m.rows[0].rect.h), (800.0, 30.0), "the rows shrink first, then the box stops at the room");
        assert!(m.max_scroll() > 0.0);
        let first = m.rows[0].rect;
        assert_eq!(m.hit(first.cx(), first.cy()), Some(0));
        assert_eq!(m.hit(first.cx(), PAD + 10.0), None, "the caption is not a row");
        m.wheel(0.0, 0.0, false);
        assert_eq!(m.hit(first.cx(), first.cy()), Some(2), "48 px down: a row of 30 and its gap, and most of the next");
        m.wheel(0.0, 0.0, true);
        m.wheel(0.0, 0.0, true);
        assert_eq!(m.scroll.get(), 0.0, "never past the top");
        assert_eq!(m.nav(None, Dir::Last), Some(59));
        assert!((m.scroll.get() - m.max_scroll()).abs() < 0.01, "the keys bring the last row into view");
        let last = m.rows[59].rect;
        assert_eq!(m.hit(last.cx(), last.cy() - m.scroll.get()), Some(59));
        assert_eq!(m.hit(last.cx(), m.height() - 2.0), None, "the padding under the list");
    }

    fn items(n: usize) -> Vec<Item> {
        (0..n).map(|i| Item { rule: i == n - 4, ..Item::new("M0 0", "x") }).collect()
    }

    #[test]
    fn a_tall_menu_shrinks_its_rows_to_the_room_there_is() {
        let roomy = MenuPanel::new(items(12), 288.0, 900.0, Side::Bottom, |_| {});
        let tight = MenuPanel::new(items(12), 288.0, 450.0, Side::Bottom, |_| {});
        assert_eq!(roomy.rows[0].rect.h, ROW);
        assert!(tight.rows[0].rect.h < ROW && tight.rows[0].rect.h >= 30.0);
        assert!(tight.height() <= 450.5, "{}", tight.height());
    }

    #[test]
    fn the_bars_menu_has_tiles_rows_and_a_denser_shape_when_it_is_long() {
        let row = |rule| Item { rule, ..Item::new("M0 0", "row") };
        let tile = || Item { tile: Some("t"), ..Item::new("M0 0", "tile") };
        let menu = |rows: usize, tiles: usize, room: f32| {
            let items = (0..tiles).map(|_| tile()).chain((0..rows).map(|i| row(i % 5 == 0))).collect();
            MenuPanel::bar(items, room, Side::Bottom, |_| {})
        };
        // the board: 12 rows of 36, three rules of 13
        let items = (0..12).map(|i| row(matches!(i, 4 | 8 | 11))).collect();
        let m = MenuPanel::bar(items, 800.0, Side::Bottom, |_| {});
        assert_eq!((m.size, m.rows[0].rect.h), ((300.0, 16.0 + 12.0 * 36.0 + 3.0 * 13.0), 36.0));
        // four tiles over 14 rows
        let m = menu(14, 4, 800.0);
        assert_eq!((m.rows[4].rect.h, m.rows[0].rect), (32.0, Rect::new(8.0, 8.0, 68.0, 56.0)));
        assert_eq!((m.rows[3].rect.x + m.rows[3].rect.w, m.rows[4].rect.y), (292.0, 8.0 + 56.0 + 9.0));
        assert_eq!(m.tip(2).map(|t| t.0).as_deref(), Some("tile"), "the whole name of a tile is its tooltip");
        assert!(m.tip(4).is_none() && m.max_scroll() == 0.0);
        // everything on, on a screen 720 high, fits without a scroll bar; a very low one scrolls
        assert!(menu(15, 4, 646.0).max_scroll() == 0.0 && menu(15, 4, 300.0).max_scroll() > 0.0);
    }

    #[test]
    fn the_arrows_walk_the_tiles_and_step_over_the_strip() {
        let tile = |rule| Item { tile: Some("t"), rule, ..Item::new("M0 0", "tile") };
        let items = vec![Item::new("", "undo"), tile(true), tile(false), tile(false), Item { rule: true, ..Item::new("", "a") }, Item::new("", "b")];
        let m = MenuPanel::bar(items, 800.0, Side::Bottom, |_| {});
        assert_eq!(m.nav(None, Dir::Down), Some(0));
        assert_eq!(m.nav(Some(0), Dir::Down), Some(1), "into the strip by its first");
        assert_eq!((m.nav(Some(1), Dir::Right), m.nav(Some(3), Dir::Right), m.nav(Some(2), Dir::Left)), (Some(2), Some(4), Some(1)));
        assert_eq!((m.nav(Some(2), Dir::Down), m.nav(Some(4), Dir::Up), m.nav(Some(3), Dir::Up)), (Some(4), Some(1), Some(0)));
        assert_eq!((m.nav(Some(0), Dir::Up), m.nav(Some(5), Dir::Down), m.nav(None, Dir::Last)), (Some(0), Some(5), Some(5)));
    }

    #[test]
    fn a_switch_and_the_opacity_leave_the_menu_open_and_show_what_they_are_now() {
        let items = vec![Item { hint: Hint::On(false), ..Item::new("", "lock") }, Item { hint: Hint::Opacity(40), ..Item::new("", "opacity") }];
        let mut m = MenuPanel::bar(items, 800.0, Side::Bottom, |_| {});
        for i in 0..2 {
            let mut cx = Cx::default();
            m.click(i, Button::Left, &mut cx);
            assert!(!cx.close);
        }
        assert!(matches!((m.items[0].hint, m.items[1].hint), (Hint::On(true), Hint::Opacity(0))));
    }

    #[test]
    fn rows_answer_to_their_own_rectangle_and_a_rule_opens_a_section() {
        let m = MenuPanel::new(items(8), 288.0, 900.0, Side::Bottom, |_| {});
        let r = m.rows[2].rect;
        assert_eq!(m.hit(r.cx(), r.cy()), Some(2));
        assert_eq!(m.hit(2.0, 2.0), None);
        assert_eq!(m.rows[3].section, 0);
        assert_eq!(m.rows[4].section, 1);
        assert_eq!(m.rules.len(), 1);
    }
}
