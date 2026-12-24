//! The frame of a window of settings: sections with a coloured picture on the left, the pages of a section as tabs over the content, a
//! button in the title that puts a page back, links under it. Numbers are the mockups' (`.sti`, `.stf`, `.stt`, `.srs`, `.srl`).
use std::cell::RefCell;

use windows::Win32::UI::WindowsAndMessaging::HICON;

use super::look::{BODY, DANGER, T1, T2, T3, accent, focus_ring};
use crate::{
    anim::EASE,
    frame::{Frame, Hot, Id},
    gfx::{Align, Canvas, Font, Rect, Rgba},
};

/// The width of the column of sections, the height of the title over the content, the widest the content gets.
pub const RAIL_W: f32 = 252.0;
pub const HEAD_H: f32 = 68.0;
pub const COLUMN_W: f32 = 684.0;
/// A section, from the top of one to the top of the next (in a low window they may stand closer).
pub const PITCH: f32 = 54.0;
pub const FOOT_H: f32 = 58.0;
pub const TAB_H: f32 = 34.0;
pub const ACTION_H: f32 = 30.0;
pub const LINK_H: f32 = 30.0;

const NAME: Font = Font::new(13.0, 500);
const SUB: Font = Font::new(11.5, 400);
const TAB: Font = Font::new(12.5, 500);
const SMALL: Font = Font::new(12.0, 500);

thread_local! { static ART: RefCell<Vec<(usize, i32, isize)>> = const { RefCell::new(Vec::new()) } }

/// One of the coloured pictures of `winrust_common::glass` for `dip` DIPs, made once for a size (a scale changes seldom, and an icon
/// of an old one is freed then). Null when it cannot be made.
pub fn art(c: &Canvas<'_>, ico: &'static [u8], dip: f32) -> HICON {
    let (at, px) = (ico.as_ptr() as usize, (dip * c.scale()).round().max(1.0) as i32);
    let h = ART.with_borrow_mut(|v| {
        if let Some(e) = v.iter().find(|e| e.0 == at && e.1 == px) {
            return e.2;
        }
        if v.len() >= 64 {
            for (.., h) in v.drain(..) {
                // SAFETY: icons made here and used by nobody once their entry is gone.
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(h as _) };
            }
        }
        let h = winrust_common::glass::hicon(ico, px);
        v.push((at, px, h));
        h
    });
    HICON(h as *mut _)
}

fn ring(c: &mut Canvas<'_>, hot: &Hot, r: Rect, radius: f32) {
    if hot.focus {
        c.ring(r.inset(-3.0), radius + 3.0, 2.0, focus_ring().fade(0.9));
    }
}

/// The dot that says "changed by you".
fn dot(c: &mut Canvas<'_>, cx: f32, cy: f32) {
    c.circle(cx, cy, 3.0, accent());
}

/// A section in the column.
pub struct Section<'a> {
    pub art: &'static [u8],
    pub name: &'a str,
    pub sub: &'a str,
    pub on: bool,
    /// Something in it was changed.
    pub dot: bool,
}

/// Draws a section (`.sti`); one too low for two lines shows its name alone.
pub fn section(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, s: &Section<'_>) {
    let hot = f.focusable(id, r);
    f.hand();
    let on = f.tween(id, 9, f32::from(s.on), 160, EASE);
    c.fill(r, 12.0, Rgba::white(0.05 * hot.hover * (1.0 - on)));
    c.fill(r, 12.0, accent().alpha(0.18 * on));
    let icon = art(c, s.art, 28.0);
    if !icon.is_invalid() {
        c.hicon(icon, Rect::new(r.x + 10.0, r.cy() - 14.0, 28.0, 28.0), 1.0);
    }
    let (x, right) = (r.x + 50.0, r.x + r.w - 10.0 - if s.dot { 18.0 } else { 0.0 });
    names(c, Rect::new(x, r.y, (right - x).max(0.0), r.h), s.name, if r.h >= 40.0 { s.sub } else { "" }, T3);
    if s.dot {
        dot(c, r.x + r.w - 13.0, r.cy());
    }
    ring(c, &hot, r, 12.0);
}

/// A name and the dimmer line under it, together in the middle of `r`.
fn names(c: &mut Canvas<'_>, r: Rect, name: &str, sub: &str, sub_ink: Rgba) {
    if sub.is_empty() {
        c.text_fit(name, r, NAME, T1, Align::Start);
        return;
    }
    let top = r.cy() - 16.25;
    c.text_fit(name, Rect::new(r.x, top + 0.75, r.w, 16.0), NAME, T1, Align::Start);
    c.text_fit(sub, Rect::new(r.x, top + 18.0, r.w, 14.5), SUB, sub_ink, Align::Start);
}

/// The card at the foot of the column: whose PC this is, and what waits there.
pub struct Foot<'a> {
    pub name: &'a str,
    pub sub: &'a str,
    /// The red number; 0: none.
    pub count: usize,
    pub on: bool,
}

/// Draws the card (`.stf`).
pub fn foot(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, p: &Foot<'_>) {
    let hot = f.focusable(id, r);
    f.hand();
    let on = f.tween(id, 9, f32::from(p.on), 160, EASE);
    c.fill(r, 14.0, Rgba::white((0.045 + 0.005 * hot.hover) * (1.0 - on)));
    c.fill(r, 14.0, accent().alpha(0.18 * on));
    let av = Rect::new(r.x + 10.0, r.cy() - 16.0, 32.0, 32.0);
    c.circle(av.cx(), av.cy(), 16.0, accent().alpha(0.24));
    let initial = p.name.chars().next().map_or("?".into(), |ch| ch.to_uppercase().to_string());
    c.text(&initial, av, Font::new(14.0, 600), accent().accent_text(), Align::Center);
    let n = p.count.to_string();
    let bw = if p.count > 0 { (c.measure(&n, Font::new(11.0, 600)).ceil() + 10.0).max(18.0) } else { 0.0 };
    let (x, right) = (r.x + 54.0, r.x + r.w - 10.0 - if bw > 0.0 { bw + 12.0 } else { 0.0 });
    names(c, Rect::new(x, r.y, (right - x).max(0.0), r.h), p.name, p.sub, T3);
    if bw > 0.0 {
        let b = Rect::new(r.x + r.w - 10.0 - bw, r.cy() - 9.0, bw, 18.0);
        c.fill(b, 9.0, DANGER);
        c.text(&n, b, Font::new(11.0, 600), Rgba::pure_white(1.0), Align::Center);
    }
    ring(c, &hot, r, 14.0);
}

/// A page of the section.
pub struct Tab<'a> {
    /// A 24 x 24 stroked path.
    pub icon: &'static str,
    pub label: &'a str,
    pub on: bool,
    pub dot: bool,
}

/// Where the tabs stand in a row `w` wide: (x from its start, width), and whether they have room for their icons. In a narrow window
/// the icons go first, then the longest names are cut.
pub fn tab_spots(names: &[f32], dots: &[bool], w: f32) -> (Vec<(f32, f32)>, bool) {
    let extra = |k: usize| if dots.get(k) == Some(&true) { 13.0 } else { 0.0 };
    let gaps = 4.0 * names.len().saturating_sub(1) as f32;
    let mut icons = true;
    let mut ws: Vec<f32> = names.iter().enumerate().map(|(k, n)| 46.0 + n + extra(k)).collect();
    if ws.iter().sum::<f32>() + gaps > w {
        icons = false;
        ws = names.iter().enumerate().map(|(k, n)| 26.0 + n + extra(k)).collect();
        // the widest is cut to the next one's width, until it fits
        let room = (w - gaps).max(0.0);
        let over = |cap: f32, ws: &[f32]| ws.iter().map(|x| x.min(cap)).sum::<f32>() > room;
        let mut cap = ws.iter().copied().fold(0.0, f32::max);
        while cap > 40.0 && over(cap, &ws) {
            cap -= 1.0;
        }
        for x in &mut ws {
            *x = x.min(cap);
        }
    }
    let mut x = 0.0;
    let spots = ws.into_iter().map(|tw| {
        let s = (x, tw);
        x += tw + 4.0;
        s
    });
    (spots.collect(), icons)
}

/// Draws the tabs of a section from the left of `r` (`.stt`); tab `k` is item `id + k`.
pub fn tabs(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, list: &[Tab<'_>]) {
    let names: Vec<f32> = list.iter().map(|t| c.measure(t.label, TAB).ceil()).collect();
    let dots: Vec<bool> = list.iter().map(|t| t.dot).collect();
    let (spots, icons) = tab_spots(&names, &dots, r.w);
    for (k, (t, (x, w))) in list.iter().zip(spots).enumerate() {
        let id = id + k as Id;
        let b = Rect::new(r.x + x, r.y, w, TAB_H);
        let hot = f.focusable(id, b);
        f.hand();
        let on = f.tween(id, 9, f32::from(t.on), 160, EASE);
        c.fill(b, 10.0, Rgba::white((0.05 + 0.04 * hot.hover) * (1.0 - on)));
        c.fill(b, 10.0, accent().alpha(0.22 * on));
        let ink = T2.mix(T1, hot.hover.max(on));
        let mut tx = b.x + if icons { 10.0 } else { 13.0 };
        if icons {
            c.icon(t.icon, (tx + 8.0, b.cy()), 16.0, 1.8, ink.mix(accent().accent_text(), on), 0.0);
            tx += 23.0;
        }
        let end = b.x + b.w - 13.0 - if t.dot { 13.0 } else { 0.0 };
        if names[k] > end - tx + 0.5 {
            f.tip(t.label.to_string());
        }
        c.text_fit(t.label, Rect::new(tx, b.y, (end - tx).max(0.0), b.h), TAB, ink, Align::Start);
        if t.dot {
            dot(c, end + 10.0, b.cy());
        }
        ring(c, &hot, b, 10.0);
    }
}

/// The width of [`action`].
pub fn action_width(c: &mut Canvas<'_>, label: &str) -> f32 {
    c.measure(label, SMALL).ceil() + 43.0
}

/// A quiet button of the title with an icon (`.srs`): "Defaults", "Undo".
pub fn action(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, icon: &'static str, label: &str, tip: &'static str) {
    let hot = f.focusable(id, r);
    f.hand();
    f.tip(tip);
    let ink = T2.mix(T1, hot.hover);
    c.transformed(r.cx(), r.cy(), 1.0 - 0.03 * hot.press, 0.0, 0.0, |c| {
        c.fill(r, 9.0, Rgba::white(0.07 + 0.05 * hot.hover));
        c.icon(icon, (r.x + 18.0, r.cy()), 14.0, 2.0, ink, 0.0);
        c.text(label, Rect::new(r.x + 32.0, r.y, r.w - 32.0, r.h), SMALL, ink, Align::Start);
    });
    ring(c, &hot, r, 9.0);
}

/// The width of [`link`].
pub fn link_width(c: &mut Canvas<'_>, label: &str) -> f32 {
    c.measure(label, SMALL).ceil() + 37.0
}

/// A way to another page (`.srl button`): the words and a chevron.
pub fn link(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, label: &str) {
    let hot = f.focusable(id, r);
    f.hand();
    let ink = T2.mix(T1, hot.hover);
    c.transformed(r.cx(), r.cy(), 1.0 - 0.03 * hot.press, 0.0, 0.0, |c| {
        c.fill(r, 9.0, Rgba::white(0.055 + 0.045 * hot.hover));
        c.text(label, Rect::new(r.x + 11.0, r.y, r.w - 37.0 + 1.0, r.h), SMALL, ink, Align::Start);
        c.icon("M9 6l6 6-6 6", (r.x + r.w - 14.5, r.cy()), 11.0, 2.4, ink, 0.0);
    });
    ring(c, &hot, r, 9.0);
}

/// The title over the content (`.sth2`): the section's name and what its open page is about, in the middle of a strip [`HEAD_H`] high.
pub fn title(c: &mut Canvas<'_>, r: Rect, name: &str, about: &str) {
    let font = Font::new(18.0, 600).tracking(-0.01);
    if about.is_empty() {
        c.text_fit(name, r, font, T1, Align::Start);
        return;
    }
    let top = r.cy() - 21.0;
    c.text_fit(name, Rect::new(r.x, top, r.w, 22.0), font, T1, Align::Start);
    c.text_fit(about, Rect::new(r.x, top + 26.0, r.w, 15.0), Font { size: 12.5, ..BODY }, T3, Align::Start);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_give_up_their_icons_and_then_the_longest_names() {
        let (wide, icons) = tab_spots(&[80.0, 60.0], &[false, true], 400.0);
        assert!(icons && wide == [(0.0, 126.0), (130.0, 119.0)]);
        // without icons they fit
        let (s, icons) = tab_spots(&[80.0, 60.0], &[false, false], 200.0);
        assert!(!icons && s == [(0.0, 106.0), (110.0, 86.0)]);
        // only the longest is cut, and the row ends inside
        let (s, icons) = tab_spots(&[60.0, 200.0, 60.0], &[false; 3], 300.0);
        assert!(!icons && s[0].1 == 86.0 && s[2].1 == 86.0 && s[2].0 + s[2].1 <= 300.0, "{s:?}");
    }
}
