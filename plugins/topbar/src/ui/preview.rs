//! The previews over an app button that has windows: one card per window, 208 × 136, a title row (the app's icon, the title,
//! a close cross on hover) over a body that shows the window live. The body is a hole in the glass: DWM draws the window's
//! thumbnail in a window under the panel (see [`super::live`]). The window in front has an accent ring. The panel
//! rises in (`pvIn`, .2 s) and its cards one after the other (`pvcIn`, .24 s, 30 ms apart); it does not take the focus.
//!
//! Before them stand the groups of windows snapped beside each other that the app has a window in (`.pvg`): the screen in small,
//! each window a pane with its program's icon. After them "+N" when the app has more windows than fit.

use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::HICON;
use winrust_common::style::pal;

use super::anim::{EASE, SNAP};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::menu::{DIM, INK};
use super::panel::{Button, Content, Cx, Entry, Frame, Hole, Id, Look, Origin, Place, Pose, Shadow};

pub const CARD_W: f32 = 208.0;
pub const CARD_H: f32 = 136.0;
const GAP: f32 = 8.0;
const PAD: f32 = 8.0;
const TITLE: f32 = 34.0;
const CLOSE_BASE: i32 = 1000; // far above any number of cards
const CROSS: &str = "M7 7l10 10M17 7L7 17";
const MEDIA_BASE: i32 = 2000; // + 3 × card + button
/// The groups' cards and the "+N" card, far above the players' buttons.
const GROUP_BASE: i32 = 3000;
const MORE: i32 = 4000;
const MORE_W: f32 = 100.0;
/// The player's strip under the card of the window that plays (`.pvm`): a 2 px track, then 44 px of names and buttons.
pub const MEDIA_H: f32 = 46.0;
/// The player's green (`#1ed760`): the track and the buttons' hover.
const GREEN: Rgba = Rgba::css(30, 215, 96, 1.0);
const PREV: &str = "M6 6h2.2v12H6zM19 6.3v11.4L9.6 12z";
const NEXT: &str = "M15.8 6H18v12h-2.2zM5 6.3v11.4l9.4-5.7z";
const PAUSE: &str = "M7 5h3.6v14H7zM13.4 5H17v14h-3.6z";
const PLAY: &str = "M8.5 5.5v13l11-6.5z";

/// What plays in a window: the track, the artist, whether it plays, how far it is (0..1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardMedia {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub progress: f32,
}

/// One window of the app.
pub struct Card {
    pub hwnd: isize,
    pub title: String,
    /// What its thumbnail shows, device pixels (for the aspect).
    pub src: (i32, i32),
    /// A minimized window has no thumbnail: its card shows the app's icon.
    pub minimized: bool,
    /// The window in front.
    pub current: bool,
    /// The player's strip, on the one window that plays.
    pub media: Option<CardMedia>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Window(isize),
    Close(isize),
    /// A button of the player's strip: 0 previous, 1 play or pause, 2 next.
    Media(u8),
    /// A group of snapped windows, by its place in the list.
    Group(usize),
    /// "+N": all the windows.
    More,
}

/// A window of a group: where it is on its screen (left, top, right, bottom, 0..1), and whose it is.
pub struct PaneCard {
    pub at: [f32; 4],
    pub icon: HICON,
    pub color: Rgba,
    pub minimized: bool,
}

/// A group of windows snapped beside each other.
pub struct GroupCard {
    /// The programs, each once: "Edge (2), Files".
    pub names: String,
    /// Width by height of its screen's work area.
    pub aspect: f32,
    pub panes: Vec<PaneCard>,
}

impl GroupCard {
    /// The picture of the arrangement (the board's, on the 24 grid): halves, a half and two, quarters, columns.
    fn glyph(&self) -> &'static str {
        let full = |p: &&PaneCard| p.at[3] - p.at[1] > 0.8;
        match (self.panes.len(), self.panes.iter().filter(full).count()) {
            (2, 0) if self.panes[0].at[0] == self.panes[1].at[0] => "M2.25 3.75h19.5v16.5H2.25zM2.25 12h19.5",
            (0..=2, _) => "M2.25 3.75h19.5v16.5H2.25zM12 3.75v16.5",
            (n, m) if n == m => "M2.25 3.75h19.5v16.5H2.25zM8.7 3.75v16.5M15.3 3.75v16.5",
            (3, _) => "M2.25 3.75h19.5v16.5H2.25zM12 3.75v16.5M12 12h9.75",
            _ => "M2.25 3.75h19.5v16.5H2.25zM12 3.75v16.5M2.25 12h19.5",
        }
    }

    /// The screen in small: 86 high, or 184 wide when it is wider than that.
    fn screen(&self, card: Rect) -> Rect {
        let h = (184.0 / self.aspect).min(86.0);
        let w = (h * self.aspect).round();
        Rect::new((card.cx() - w / 2.0).round(), card.y + TITLE + 4.0, w, h.round())
    }
}

/// How many of `groups` and of `windows` a panel of at most `avail` DIPs shows, and how many windows its "+N" stands for.
#[must_use]
pub fn fit(avail: f32, groups: usize, windows: usize) -> (usize, usize, usize) {
    let slot = CARD_W + GAP;
    let groups = groups.min((((avail - 2.0 * PAD - MORE_W - 1.0 - GAP) / slot) as usize).max(1));
    let room = avail - 2.0 * PAD - groups as f32 * slot - if groups > 0 { 1.0 + GAP } else { 0.0 };
    let all = ((room + GAP) / slot).max(1.0) as usize;
    if windows <= all {
        return (groups, windows, 0);
    }
    let some = ((room - MORE_W) / slot).max(0.0) as usize;
    (groups, some, windows - some)
}

pub struct PreviewPanel {
    cards: Vec<Card>,
    icon: HICON,
    /// The app's colour (`color-mix(.. 10%, #16171c)` is the body's ground).
    color: Rgba,
    pick: Rc<dyn Fn(Pick)>,
    holes: Vec<Hole>,
    /// Appears at once (the panel is laid out again after a window was closed).
    calm: bool,
    groups: Vec<GroupCard>,
    /// How many windows the "+N" card stands for; 0: there is none.
    more: usize,
}

impl PreviewPanel {
    #[must_use]
    pub fn new(cards: Vec<Card>, icon: HICON, color: Rgba, calm: bool, pick: impl Fn(Pick) + 'static) -> Self {
        Self { cards, icon, color, pick: Rc::new(pick), holes: Vec::new(), calm, groups: Vec::new(), more: 0 }
    }

    /// With the groups before the cards and "+`more`" after them.
    #[must_use]
    pub fn grouped(self, groups: Vec<GroupCard>, more: usize) -> Self {
        Self { groups, more, ..self }
    }

    fn group(i: usize) -> Rect {
        Rect::new(PAD + i as f32 * (CARD_W + GAP), PAD, CARD_W, CARD_H)
    }

    /// Card `i`: after the groups and the line that parts them from the windows.
    fn card(&self, i: usize) -> Rect {
        let n = self.groups.len();
        Self::group(n + i).shift(if n > 0 { 1.0 + GAP } else { 0.0 }, 0.0)
    }

    fn more_card(&self) -> Rect {
        Rect { w: MORE_W, ..self.card(self.cards.len()) }
    }

    /// The strip's buttons of the card `r`, 28 × 28, 2 apart, 6 from the right edge.
    fn media_button(r: Rect, k: usize) -> Rect {
        Rect::new(r.x + CARD_W - 6.0 - 28.0 * (3 - k) as f32 - 2.0 * (2 - k) as f32, r.y + CARD_H + 2.0 + 8.0, 28.0, 28.0)
    }

    /// The panel is as tall with the strip whichever card has it, and stays so while it is open.
    fn media_h(&self) -> f32 {
        if self.cards.iter().any(|c| c.media.is_some()) { MEDIA_H } else { 0.0 }
    }

    fn close(&self, i: usize) -> Rect {
        let r = self.card(i);
        Rect::new(r.x + CARD_W - 6.0 - 24.0, r.y + 5.0, 24.0, 24.0)
    }

    /// Where the thumbnail of card `i` goes: the largest rectangle of the window's aspect in the body.
    fn thumb(&self, i: usize) -> Rect {
        let r = self.card(i);
        let area = Rect::new(r.x + 8.0, r.y + TITLE, CARD_W - 16.0, CARD_H - TITLE - 8.0);
        let (sw, sh) = self.cards[i].src;
        let k = (area.w / sw.max(1) as f32).min(area.h / sh.max(1) as f32);
        let (w, h) = ((sw as f32 * k).floor(), (sh as f32 * k).floor());
        Rect::new((area.cx() - w / 2.0).round(), (area.cy() - h / 2.0).round(), w, h)
    }
}

impl Content for PreviewPanel {
    fn id(&self) -> Id {
        Id::Preview
    }

    fn look(&self) -> Look {
        Look::glass(18.0, 0.82, Shadow { dy: 24.0, blur: 60.0, color: Rgba::css(0, 0, 0, 0.55) })
    }

    fn entry(&self) -> Entry {
        let dur = if self.calm { 0 } else { 200 };
        Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: 8.0, k: 0.98, clip: None }, dur, ease: SNAP, origin: Origin::Frac(0.5, 1.0) }
    }

    fn place(&self) -> Place {
        // `bottom: calc(var(--pb) - 6px)`
        Place { gap: 6.0, ..Place::default() }
    }

    fn size(&mut self, _g: &mut Gfx) -> (f32, f32) {
        let last = if self.more > 0 { self.more_card() } else { self.card(self.cards.len().max(1) - 1) };
        (last.x + last.w + PAD, CARD_H + self.media_h() + 2.0 * PAD)
    }

    fn settle(&self) -> u32 {
        if self.calm { 0 } else { 240 + 30 * self.cards.len().max(self.groups.len()) as u32 }
    }

    fn activates(&self) -> bool {
        false
    }

    fn holes(&self) -> Vec<Hole> {
        self.holes.clone()
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let accent = Rgba::colorref(pal().accent);
        let ground = Rgba::css(22, 23, 28, 1.0).mix(self.color, 0.10);
        self.holes.clear();
        for (i, g) in self.groups.iter().enumerate() {
            let (id, r) = (GROUP_BASE + i as i32, Self::group(i));
            let rise = if self.calm { f.rise(0, 0, SNAP, 0.0, 1.0) } else { f.rise(i as u32 * 30, 240, SNAP, 6.0, 1.0) };
            let (hot, down) = (f.hover(id, 140, EASE), f.tween(id, 1, f32::from(f.press == Some(id)), 90, EASE));
            c.faded(rise.opacity, |c| c.transformed(r.cx(), r.cy(), 1.0 - 0.015 * down, 0.0, rise.dy, |c| group_card(c, g, r, hot)));
        }
        if !self.groups.is_empty() {
            // the line stretches with the panel, 8 from its ends
            c.fill(Rect::new(self.card(0).x - GAP - 1.0, PAD + 8.0, 1.0, CARD_H + self.media_h() - 16.0), 0.0, Rgba::white(0.12));
        }
        if self.more > 0 {
            let (r, hot) = (self.more_card(), f.hover(MORE, 140, EASE));
            c.fill(r, 12.0, Rgba::white(0.06 + 0.06 * hot));
            c.text(&format!("+{}", self.more), r, Font::new(15.0, 600), INK, Align::Center);
        }
        for i in 0..self.cards.len() {
            let r = self.card(i);
            let rise = if self.calm { f.rise(0, 0, SNAP, 0.0, 1.0) } else { f.rise(i as u32 * 30, 240, SNAP, 6.0, 1.0) };
            let (hot_card, hot_x) = (f.hover(i as i32, 160, EASE), f.hover(CLOSE_BASE + i as i32, 140, EASE));
            let hot = hot_card.max(hot_x);
            let card = &self.cards[i];
            let thumb = self.thumb(i);
            let live = !card.minimized;
            let opacity = f.opacity * rise.opacity;
            let ring = if card.current { (2.0, accent) } else { (1.0 + 0.5 * hot, Rgba::white(0.08 + 0.22 * hot)) };
            let (title, icon) = (&card.title, self.icon);
            let media = card.media.as_ref();
            let full = Rect { h: CARD_H + if media.is_some() { MEDIA_H } else { 0.0 }, ..r };
            let glow: [f32; 3] = std::array::from_fn(|k| f.hover(MEDIA_BASE + 3 * i as i32 + k as i32, 150, EASE));
            c.faded(rise.opacity, |c| {
                c.transformed(r.cx(), r.cy(), 1.0, 0.0, rise.dy, |c| {
                    c.fill(full, 12.0, Rgba::css(29, 30, 36, 1.0));
                    c.hicon(icon, Rect::new(r.x + 10.0, r.y + TITLE / 2.0 - 8.0, 16.0, 16.0), 1.0);
                    c.text_fit(title, Rect::new(r.x + 34.0, r.y, CARD_W - 34.0 - 34.0, TITLE), Font::new(12.0, 500), INK, Align::Start);
                    c.clipped(Rect::new(r.x, r.y + TITLE, CARD_W, CARD_H - TITLE), |c| c.fill(r, 12.0, ground));
                    c.clipped(Rect::new(r.x, r.y + TITLE, CARD_W, CARD_H - TITLE), |c| c.fill(r, 12.0, Rgba::white(0.045 * hot)));
                    if live {
                        // the window shows through here; a hair of alpha keeps the pointer on the panel
                        c.erase(thumb, 6.0);
                        c.fill(thumb, 6.0, Rgba::new(0.0, 0.0, 0.0, 1.0 / 255.0));
                    } else {
                        c.hicon(icon, Rect::new(r.cx() - 22.0, r.y + TITLE + (CARD_H - TITLE) / 2.0 - 22.0, 44.0, 44.0), 1.0);
                    }
                    if let Some(m) = media {
                        strip(c, r, m, glow);
                    }
                    c.ring(full, 12.0, ring.0, ring.1);
                    let x = self.close(i);
                    c.faded(hot, |c| {
                        c.fill(x, 7.0, Rgba::css(229, 72, 77, hot_x));
                        c.icon(CROSS, (x.cx(), x.cy()), 11.0, 2.6, DIM.mix(Rgba::pure_white(1.0), hot_x), 0.0);
                    });
                });
            });
            if live {
                self.holes.push(Hole { win: card.hwnd, rect: thumb.shift(0.0, rise.dy), opacity });
            }
        }
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        if id == MORE && self.more > 0 {
            let text = if self.more == 1 { t!("Ещё окон: 1", "1 more window", ja: "ほか 1 個のウィンドウ", pt: "Mais 1 janela", zh: "还有 1 个窗口").into() } else { tf!("Ещё окон: {}", "{} more windows", ja: "ほか {} 個のウィンドウ", pt: "Mais {} janelas", zh: "还有 {} 个窗口", self.more) };
            return Some((text, self.more_card()));
        }
        let i = usize::try_from(id - GROUP_BASE).ok()?;
        let n = self.groups.get(i)?.panes.len();
        Some((tf!("Вернуть все окна: {}", "Bring back all {} windows", ja: "{} 個のウィンドウをすべて元に戻す", pt: "Trazer de volta as {} janelas", zh: "恢复全部 {} 个窗口", n), Self::group(i)))
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        if let Some(i) = (0..self.groups.len()).find(|&i| Self::group(i).contains(x, y)) {
            return Some(GROUP_BASE + i as i32);
        }
        if self.more > 0 && self.more_card().contains(x, y) {
            return Some(MORE);
        }
        for i in 0..self.cards.len() {
            if self.cards[i].media.is_some() {
                if let Some(k) = (0..3).find(|&k| Self::media_button(self.card(i), k).contains(x, y)) {
                    return Some(MEDIA_BASE + 3 * i as i32 + k as i32);
                }
                if (Rect { y: self.card(i).y + CARD_H, h: MEDIA_H, ..self.card(i) }).contains(x, y) {
                    return Some(MEDIA_BASE - 1); // the strip between its buttons: on the panel, not on the window
                }
            }
            if self.close(i).contains(x, y) {
                return Some(CLOSE_BASE + i as i32);
            }
            if self.card(i).contains(x, y) {
                return Some(i as i32);
            }
        }
        None
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        let pick = Rc::clone(&self.pick);
        if id >= GROUP_BASE {
            // (the middle button closes a window's card, and never a whole group)
            if b == Button::Left {
                cx.close_then(move || pick(if id == MORE { Pick::More } else { Pick::Group((id - GROUP_BASE) as usize) }));
            }
            return;
        }
        if id >= MEDIA_BASE - 1 {
            let k = (id - MEDIA_BASE).rem_euclid(3) as u8;
            if id < MEDIA_BASE || b != Button::Left {
                return;
            }
            if let Some(m) = self.cards.get(((id - MEDIA_BASE) / 3) as usize).and_then(|c| c.media.as_ref()).filter(|_| k == 1).cloned() {
                // the button follows the click at once
                self.cards[((id - MEDIA_BASE) / 3) as usize].media = Some(CardMedia { playing: !m.playing, ..m });
            }
            cx.invalidate();
            return cx.run(move || pick(Pick::Media(k)));
        }
        if id >= CLOSE_BASE || b == Button::Middle {
            let Some(w) = self.cards.get((id % CLOSE_BASE) as usize).map(|c| c.hwnd) else { return };
            return cx.run(move || pick(Pick::Close(w)));
        }
        let Some(w) = self.cards.get(id as usize).map(|c| c.hwnd) else { return };
        cx.close_then(move || pick(Pick::Window(w)));
    }
}

/// A group's card: the arrangement and the programs in the title, under it the screen with a pane for every window; one that is
/// minimized is only an outline.
fn group_card(c: &mut Canvas<'_>, g: &GroupCard, r: Rect, hot: f32) {
    c.fill(r, 12.0, Rgba::css(29, 30, 36, 1.0).mix(INK, 0.10 * hot));
    c.ring(r, 12.0, 1.0 + 0.5 * hot, Rgba::white(0.08 + 0.22 * hot));
    c.icon(g.glyph(), (r.x + 10.0 + 8.0, r.y + TITLE / 2.0), 16.0, 1.95, DIM, 0.0);
    let title = tf!("Группа \u{b7} {}", "Group \u{b7} {}", ja: "グループ \u{b7} {}", pt: "Grupo \u{b7} {}", zh: "组 \u{b7} {}", g.names);
    c.text_fit(&title, Rect::new(r.x + 34.0, r.y, CARD_W - 34.0 - 10.0, TITLE), Font::new(12.0, 500), INK, Align::Start);
    let s = g.screen(r);
    c.fill(s, 6.0, Rgba::css(0, 0, 0, 0.28));
    for p in &g.panes {
        let (x, y) = (s.x + s.w * p.at[0] + 1.0, s.y + s.h * p.at[1] + 1.0);
        let b = Rect::new(x, y, (s.w * (p.at[2] - p.at[0]) - 2.0).max(4.0), (s.h * (p.at[3] - p.at[1]) - 2.0).max(4.0));
        // the icon 22, smaller only in a pane that has no room for it
        let d = 22.0f32.min(b.w - 4.0).min(b.h - 4.0).max(8.0);
        let icon = Rect::new(b.cx() - d / 2.0, b.cy() - d / 2.0 + if p.minimized || b.h < 34.0 { 0.0 } else { 2.5 }, d, d);
        if p.minimized {
            c.ring(b, 5.0, 1.0, Rgba::white(0.16));
        } else {
            c.fill(b, 5.0, Rgba::css(22, 23, 28, 1.0).mix(p.color, 0.16));
            c.clipped(Rect { h: 6.0, ..b }, |c| c.fill(b, 5.0, Rgba::white(0.08)));
            c.ring(b, 5.0, 1.0, Rgba::white(0.1));
        }
        c.hicon(p.icon, icon, if p.minimized { 0.55 } else { 1.0 });
    }
}

/// The player's strip under the card `r` (`.pvm`): a line of ink over it, the track in green, the names, then previous, play or
/// pause on a plate of ink, next; a button under the pointer takes the green.
fn strip(c: &mut Canvas<'_>, r: Rect, m: &CardMedia, glow: [f32; 3]) {
    let s = Rect::new(r.x, r.y + CARD_H, CARD_W, MEDIA_H);
    c.fill(Rect::new(s.x, s.y, s.w, 1.0), 0.0, Rgba::white(0.07));
    let track = Rect::new(s.x, s.y + 1.0, s.w, 2.0);
    c.fill(track, 0.0, Rgba::white(0.08));
    c.fill(Rect { w: track.w * m.progress.clamp(0.0, 1.0), ..track }, 0.0, GREEN);
    let names = Rect::new(s.x + 10.0, s.y + 2.0 + 6.0, CARD_W - 10.0 - 6.0 - 3.0 * 28.0 - 2.0 * 2.0 - 6.0, 32.0);
    c.text_fit(&m.title, Rect { h: 16.0, ..names }, Font::new(12.0, 500), INK, Align::Start);
    c.text_fit(&m.artist, Rect { y: names.y + 17.0, h: 14.0, ..names }, Font::new(11.0, 400), DIM, Align::Start);
    for (k, icon) in [PREV, if m.playing { PAUSE } else { PLAY }, NEXT].into_iter().enumerate() {
        let b = PreviewPanel::media_button(r, k);
        let plate = if k == 1 { Rgba::white(0.1) } else { Rgba::white(0.0) };
        c.fill(b, 8.0, plate.mix(GREEN.fade(0.24), glow[k]));
        c.glyph(icon, (b.cx(), b.cy()), 13.0, INK);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_shows_what_fits_and_counts_the_rest() {
        // the board: 1440 wide, 12 free on both sides
        assert_eq!(fit(1416.0, 0, 3), (0, 3, 0));
        assert_eq!(fit(1416.0, 1, 3), (1, 3, 0));
        assert_eq!(fit(1416.0, 2, 7), (2, 3, 4), "two groups, three windows and +4");
        assert_eq!(fit(1416.0, 0, 6), (0, 6, 0));
        assert_eq!(fit(200.0, 3, 5), (1, 0, 5), "a screen with no room keeps a group and the count");
        for (g, w) in [(0, 1), (0, 9), (1, 4), (2, 5), (5, 2), (9, 20)] {
            let (gn, wn, more) = fit(1416.0, g, w);
            assert!(gn <= g && wn + more == w && (wn > 0 || more > 0));
            let width = 16.0 + (gn + wn) as f32 * 216.0 - 8.0 + if gn > 0 { 9.0 } else { 0.0 } + if more > 0 { 108.0 } else { 0.0 };
            assert!(width <= 1416.0, "{g} groups and {w} windows: {width}");
        }
    }

    fn panel() -> (PreviewPanel, Rc<std::cell::Cell<Option<Pick>>>) {
        let got = Rc::new(std::cell::Cell::new(None));
        let g = Rc::clone(&got);
        let card = |n: isize| Card { hwnd: n, title: "w".into(), src: (16, 9), minimized: true, current: false, media: Some(CardMedia::default()) };
        let pane = |at| PaneCard { at, icon: HICON::default(), color: INK, minimized: false };
        let group = || GroupCard { names: "A, B".into(), aspect: 1.6, panes: vec![pane([0.0, 0.0, 0.5, 1.0]), pane([0.5, 0.0, 1.0, 1.0])] };
        (PreviewPanel::new(vec![card(7), card(8)], HICON::default(), INK, true, move |p| g.set(Some(p))).grouped(vec![group(), group()], 3), got)
    }

    #[test]
    fn a_click_on_a_group_brings_it_back_and_a_window_answers_beside_it() {
        let (mut p, got) = panel();
        let mut press = |at: Rect, b| {
            let mut cx = Cx::default();
            let id = p.hit(at.cx(), at.y + 60.0).unwrap();
            p.click(id, b, &mut cx);
            let closes = cx.close;
            cx.run_for_test();
            (got.take(), closes)
        };
        let (first, card1, more) = (PreviewPanel::group(0), PreviewPanel::group(3).shift(9.0, 0.0), PreviewPanel::group(4).shift(9.0, 0.0));
        assert_eq!(press(PreviewPanel::group(1), Button::Left), (Some(Pick::Group(1)), true));
        assert_eq!(press(first, Button::Middle), (None, false), "a group is never closed as a whole");
        assert_eq!(press(card1, Button::Left), (Some(Pick::Window(8)), true));
        assert_eq!(press(card1, Button::Middle).0, Some(Pick::Close(8)));
        assert_eq!(press(Rect { w: MORE_W, ..more }, Button::Left), (Some(Pick::More), true));
    }

    #[test]
    fn the_small_screen_keeps_the_shape_of_the_real_one() {
        let mut g = panel().0.groups.remove(0);
        let card = PreviewPanel::group(0);
        for (aspect, w, h) in [(1.6, 138.0, 86.0), (2.37, 184.0, 78.0), (0.5, 43.0, 86.0)] {
            g.aspect = aspect;
            let s = g.screen(card);
            assert_eq!((s.w, s.h), (w, h));
            assert!(s.x >= card.x && s.x + s.w <= card.x + card.w && s.y + s.h <= card.y + card.h);
        }
    }
}