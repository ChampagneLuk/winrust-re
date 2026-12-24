//! Settings shown as pictures: devices as cards, the four themes, the strips of the desktop with a pop-up or the bar's clock on them,
//! and the backgrounds to choose from.

use super::live::Pictures;
use super::*;
use crate::{
    Desk, Dev, Devs, ToastPic,
    app::{ID_CARD, ID_PIC, ID_THEME},
};
use winrust_common::glass;

/// A narrow window has room for fewer in a row.
const NARROW: f32 = 480.0;

/// `n` boxes in `cols` columns of the room `r`: `pad` round them, `gap` between, each `h` high.
fn cell(r: Rect, i: usize, cols: usize, (pad, gap): (f32, f32), h: f32) -> Rect {
    let w = (r.w - 2.0 * pad - gap * (cols - 1) as f32) / cols as f32;
    Rect::new(r.x + pad + (w + gap) * (i % cols) as f32, r.y + pad + (h + gap) * (i / cols) as f32, w, h)
}

fn cells_h(n: usize, cols: usize, (pad, gap): (f32, f32), h: f32) -> f32 {
    let rows = n.div_ceil(cols);
    if rows == 0 { 0.0 } else { 2.0 * pad + rows as f32 * (h + gap) - gap }
}

fn focus(c: &mut Canvas<'_>, on: bool, r: Rect, radius: f32) {
    if on {
        c.ring(r.inset(-3.0), radius + 3.0, 2.0, winrust_ui::widgets::look::focus_ring().fade(0.9));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// devices

const DEV: (f32, f32) = (12.0, 10.0);

fn dev_cols(vw: f32) -> usize {
    if vw < NARROW { 2 } else { 3 }
}

/// A card is as high as the highest: with a battery bar when one of them has it.
fn dev_h(d: &Devs) -> f32 {
    if d.cards.iter().any(|d| d.battery.is_some()) { 137.0 } else { 112.0 }
}

pub(super) fn devs_height(d: &Devs, vw: f32) -> f32 {
    cells_h(d.cards.len(), dev_cols(vw), DEV, dev_h(d))
}

/// Draws the cards; `vw` is the width the page was laid out for, `sel` the card whose line is unfolded.
pub(super) fn paint_devs(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, vw: f32, d: &Devs, sel: Option<usize>) {
    for (i, dev) in d.cards.iter().enumerate() {
        paint_dev(c, f, ID_CARD + i as Id, cell(r, i, dev_cols(vw), DEV, dev_h(d)), dev, d.pick, if d.pick { dev.on } else { sel == Some(i) });
    }
}

fn paint_dev(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, b: Rect, d: &Dev, radio: bool, sel: bool) {
    let hot = f.focusable(id, b);
    f.hand();
    let on = f.tween(id, 9, f32::from(d.on), 160, EASE);
    let picked = f.tween(id, 10, f32::from(sel), 160, EASE);
    c.fill(b, 12.0, ink((0.04 + 0.04 * hot.hover) * (1.0 - on)));
    c.fill(b, 12.0, acc_at(0.13 * on));
    c.ring(b, 12.0, 1.5, acc().accent_fill().fade(picked));
    let t = Rect::new(b.x + 14.0, b.y + 14.0, 38.0, 38.0);
    c.fill(t, 11.0, ink(0.07 * (1.0 - on)));
    c.fill(t, 11.0, acc_at(0.26 * on));
    c.icon(d.icon, (t.cx(), t.cy()), 21.0, 1.8, T2.mix(acc().accent_text(), on), 0.0);
    let w = b.w - 28.0;
    if c.measure(&d.name, BODY_M) > w {
        f.tip(d.name.clone());
    }
    c.text_fit(&d.name, Rect::new(t.x, b.y + 64.0, w, 16.0), BODY_M, T1, Align::Start);
    c.text_fit(&d.sub, Rect::new(t.x, b.y + 83.0, w, 15.0), SMALL, T3, Align::Start);
    if let Some(p) = d.battery {
        let words = format!("{p}%");
        let font = Font::new(11.5, 400).tabular();
        let tw = c.measure(&words, font).ceil();
        let y = b.y + 109.0;
        c.text(&words, Rect::new(t.x, y, w, 14.0), font, T2, Align::End);
        let bar = Rect::new(t.x, y + 5.0, (w - tw - 8.0).max(0.0), 4.0);
        c.fill(bar, 2.0, ink(0.12));
        // a battery that is nearly empty says so, as the battery's card does
        c.fill(Rect::new(bar.x, bar.y, bar.w * f32::from(p.min(100)) / 100.0, 4.0), 2.0, if p <= 20 { AMBER } else { GREEN });
    }
    if radio {
        let k = Rect::new(b.x + b.w - 30.0, b.y + 14.0, 16.0, 16.0);
        c.ring(k, 8.0, 1.5 + 3.5 * picked, ink(0.28).mix(acc().accent_fill(), picked));
    }
    focus(c, hot.focus, b, 12.0);
}

// ---------------------------------------------------------------------------------------------------------------------
// the desktop

/// The wallpaper over `r`, which the caller cuts to its shape.
fn desk(c: &mut Canvas<'_>, r: Rect, d: &Desk, pics: &mut Pictures) {
    match d.pic.as_ref().and_then(|t| super::live::picture(c, pics, t).map(|p| (p, t))) {
        Some((p, t)) => {
            let k = (r.w / t.w as f32).max(r.h / t.h as f32);
            let (w, h) = (t.w as f32 * k, t.h as f32 * k);
            c.picture_in(p, Rect::new(r.cx() - w / 2.0, r.cy() - h / 2.0, w, h), 0.0, 1.0, Sample::Smooth);
        }
        None => paint_fill(c, r, 0.0, d.fill),
    }
}

const THEME: (f32, f32) = (14.0, 12.0);
const THEME_H: f32 = 92.0;

fn theme_cols(vw: f32) -> usize {
    if vw < NARROW { 2 } else { 4 }
}

pub(super) fn themes_height(vw: f32) -> f32 {
    cells_h(crate::THEMES.len(), theme_cols(vw), THEME, THEME_H + 22.5)
}

/// The four themes: a window over the wallpaper and the bar under it, in the colours each gives them.
pub(super) fn paint_themes(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, vw: f32, d: &Desk, pics: &mut Pictures) {
    let cur = crate::theme_now();
    for (i, (apps, system)) in crate::THEMES.into_iter().enumerate() {
        let id = ID_THEME + i as Id;
        let b = cell(r, i, theme_cols(vw), THEME, THEME_H + 22.5);
        let hot = f.focusable(id, b);
        f.hand();
        let on = i == cur;
        let name = crate::theme_name(i);
        let p = Rect { h: THEME_H, ..b };
        let (win, words) = if apps { (0x22232a, 0xeceef4) } else { (0xf6f6f9, 0x1b1d23) };
        let (bar, marks) = if system { (0x15161b, 0xeceef4) } else { (0xebebf0, 0x1b1d23) };
        c.masked(p, 10.0, Xf::NONE, |c| {
            desk(c, p, d, pics);
            let w = Rect::new(p.x + 16.0, p.y + 12.0, p.w - 32.0, p.h - 32.0);
            c.shadow(w, 6.0, 4.0, 12.0, Rgba::css(0, 0, 0, 0.35));
            c.fill(w, 6.0, look::rgb(win));
            c.fill(Rect::new(w.x + 8.0, w.y + 9.0, w.w * 0.38, 5.0), 2.5, look::rgb(words).alpha(0.7));
            c.fill(Rect::new(w.x + 8.0, w.y + 20.0, w.w - 16.0, 14.0), 3.0, look::rgb(words).alpha(0.2));
            let t = Rect::new(p.x, p.y + p.h - 12.0, p.w, 12.0);
            c.fill(t, 0.0, look::rgb(bar));
            for k in 0..4 {
                let m = Rect::new(t.cx() - 14.5 + 8.0 * k as f32, t.cy() - 2.5, 5.0, 5.0);
                c.fill(m, 1.5, if k == 0 { acc() } else { look::rgb(marks).alpha(0.55) });
            }
        });
        if on {
            c.ring(p.inset(-2.0), 12.0, 2.0, CARD);
            c.ring(p.inset(-4.0), 14.0, 2.0, acc().accent_fill());
        } else {
            c.ring(p, 10.0, 1.0, ink(0.12));
            c.ring(p.inset(-2.0), 12.0, 2.0, ink(0.26 * hot.hover));
        }
        let font = Font::new(12.0, 500);
        if c.measure(name, font) > b.w {
            f.tip(name);
        }
        c.text_fit(name, Rect::new(b.x, p.y + p.h + 8.0, b.w, 14.5), font, if on { T1 } else { T2.mix(T1, hot.hover) }, Align::Center);
        focus(c, hot.focus, b, 10.0);
    }
}

const STRIP: f32 = 12.0;
pub(super) const TOAST_H: f32 = 132.0 + 2.0 * STRIP;
pub(super) const CLOCK_H: f32 = 112.0 + 2.0 * STRIP;

/// A strip of the desktop in the card `ex`, with what `over` draws on it.
fn strip(c: &mut Canvas<'_>, ex: Rect, d: &Desk, pics: &mut Pictures, over: impl FnOnce(&mut Canvas<'_>, Rect)) {
    let r = ex.inset(STRIP);
    c.masked(r, 11.0, Xf::NONE, |c| {
        desk(c, r, d, pics);
        over(c, r);
    });
    c.ring(r, 11.0, 1.0, ink(0.12));
}

/// The pop-up of the Notifications page as the switches below make it.
pub(super) fn paint_toast(c: &mut Canvas<'_>, f: &mut Frame<'_>, ex: Rect, p: &ToastPic, pics: &mut Pictures) {
    let on = f.tween(ID_PIC, 3, f32::from(p.shows), 280, EASE);
    strip(c, ex, &p.desk, pics, |c, r| {
        // in a narrow window the words go to the top corner, out of the pop-up's way
        let w = 308.0f32.min(r.w - 28.0);
        let text = t!("Встреча в шесть в силе?", "Are we still on for the review at six?", ja: "6 時の打ち合わせは予定どおりですか？", pt: "A reunião das seis está de pé?", zh: "六点的会议还照常吗？");
        let n = c.lines(text, BODY, w - 72.0).clamp(1, 2);
        let h = 27.0 + 17.5 * (1 + n) as f32;
        let b = Rect::new(r.x + r.w - 14.0 - w, r.y + r.h - 14.0 - h, w, h);
        if on > 0.0 {
            c.faded(on, |c| {
                c.transformed(b.cx(), b.cy(), 1.0, 24.0 * (1.0 - on), 0.0, |c| {
                    c.outside(b, 14.0, |c| c.shadow(b, 14.0, 12.0, 30.0, Rgba::css(0, 0, 0, 0.4)));
                    c.fill(b, 14.0, look::ui::MENU);
                    c.ring(b, 14.0, 1.0, ink(0.1));
                    let icon = winrust_ui::widgets::sections::art(c, glass::MAIL, 32.0);
                    if !icon.is_invalid() {
                        c.hicon(icon, Rect::new(b.x + 14.0, b.y + 12.0, 32.0, 32.0), 1.0);
                    }
                    let (x, tw) = (b.x + 58.0, b.w - 72.0);
                    c.text_fit(t!("Анна", "Anna", ja: "アンナ", pt: "Ana", zh: "安娜"), Rect::new(x, b.y + 12.0, tw, 17.5), Font::new(13.0, 600), T1, Align::Start);
                    c.text_wrapped(text, Rect::new(x, b.y + 32.5, tw, 17.5 * n as f32), BODY, T2, 17.5, n);
                });
            });
        }
        let y = if r.w < 540.0 { r.y + 10.0 } else { r.y + r.h - 40.0 };
        let tw = c.measure(&p.words, SMALL).ceil().min(r.w - 28.0 - 41.0);
        let n = Rect::new(r.x + 14.0, y, tw + 41.0, 26.0);
        // on a picture, so the same in both themes
        c.fill(n, 8.0, Rgba::css(10, 12, 18, 0.72));
        c.icon(p.glyph, (n.x + 17.0, n.cy()), 14.0, 2.0, look::rgb(0xeceef4), 0.0);
        c.text_fit(&p.words, Rect::new(n.x + 31.0, n.y, tw, n.h), SMALL, look::rgb(0xeceef4), Align::Start);
    });
}

/// The end of the bar with its clock, as the formats below write it.
pub(super) fn paint_clock(c: &mut Canvas<'_>, ex: Rect, d: &Desk, time: &str, date: &str, pics: &mut Pictures) {
    strip(c, ex, d, pics, |c, r| {
        let b = Rect::new(r.x, r.y + r.h - 48.0, r.w, 48.0);
        c.fill(b, 0.0, look::ui::MENU);
        c.fill(Rect::new(b.x, b.y, b.w, 1.0), 0.0, ink(0.1));
        let (tf, df) = (Font::new(13.0, 600).tabular(), Font::new(11.5, 400).tabular());
        let w = c.measure(time, tf).max(c.measure(date, df)).ceil();
        let x = b.x + b.w - 16.0 - w;
        if date.is_empty() {
            c.text(time, Rect::new(x, b.y, w, b.h), tf, T1, Align::End);
        } else {
            c.text(time, Rect::new(x, b.cy() - 16.0, w, 16.0), tf, T1, Align::End);
            c.text(date, Rect::new(x, b.cy() + 1.0, w, 14.5), df, T2, Align::End);
        }
        c.icon(look::SPEAKER, (x - 14.0 - 8.0, b.cy()), 16.0, 2.0, T1, 0.0);
        c.icon(look::WIFI, (x - 14.0 - 16.0 - 14.0 - 8.0, b.cy()), 16.0, 2.0, T1, 0.0);
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// the backgrounds

const WALL: (f32, f32) = (14.0, 12.0);
const WALL_H: f32 = 64.0;

fn wall_cols(vw: f32) -> usize {
    if vw < NARROW { 4 } else { 6 }
}

/// `n` backgrounds and "Choose…".
pub(super) fn walls_height(n: usize, vw: f32) -> f32 {
    cells_h(n + 1, wall_cols(vw), WALL, WALL_H)
}

pub(super) fn paint_walls(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, vw: f32, walls: &[crate::Wall], pics: &mut Pictures) {
    for i in 0..=walls.len() {
        let id = ID_WALL + i as Id;
        let b = cell(r, i, wall_cols(vw), WALL, WALL_H);
        let hot = f.focusable(id, b);
        f.hand();
        let lift = f.tween(id, 13, hot.hover, 200, SPRING);
        let b = b.shift(0.0, -2.0 * lift);
        let Some(w) = walls.get(i) else {
            c.fill(b, 9.0, ink(0.05));
            c.ring(b, 9.0, 1.0, ink(0.14));
            c.icon(look::PLUS, (b.cx(), b.cy() - 9.0), 16.0, 2.0, T2, 0.0);
            c.text(t!("Выбрать…", "Choose\u{2026}", ja: "選択\u{2026}", pt: "Escolher\u{2026}", zh: "选择\u{2026}"), Rect::new(b.x, b.cy() + 3.0, b.w, 14.0), Font::new(11.5, 400), T2, Align::Center);
            focus(c, hot.focus, b, 9.0);
            continue;
        };
        f.tip(w.label.clone());
        match w.pic.as_ref() {
            Some(t) => {
                let d = Desk { fill: w.fill, pic: Some(t.clone()) };
                c.masked(b, 9.0, Xf::NONE, |c| desk(c, b, &d, pics));
            }
            None => paint_fill(c, b, 9.0, w.fill),
        }
        if w.on {
            c.ring(b.inset(-2.0), 11.0, 2.0, CARD);
            c.ring(b.inset(-4.0), 13.0, 2.0, acc());
        } else {
            c.ring(b, 9.0, 1.0, ink(0.1));
        }
        focus(c, hot.focus, b, 9.0);
    }
}
