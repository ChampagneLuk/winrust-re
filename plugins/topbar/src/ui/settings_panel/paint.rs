//! Painting the settings panel: each kind of item (rows, segments, chips, switches, the bar's preview, the update hero).
use super::*;

/// What painting needs besides the items.
pub(super) struct Dc<'a> {
    pub(super) walls: Option<&'a Walls>,
    pub(super) accent: Rgba,
    pub(super) now: u64,
    pub(super) open_at: u64,
    pub(super) upd: Upd,
    pub(super) version: String,
    pub(super) themes: Vec<Theme>,
}

/// What the mockup puts under its previews: `#0b0d14` with the user's wallpaper over it at `opacity` (.92 on the cards, .6 on
/// the thumbnails, .85 on the bar preview), cut to the rounded box. The cards and the bar preview keep that dark base in both
/// modes (`base` = false: a literal), so the picture reads as it is on paper too; the thumbnails' base is the token `--h0b0d14`.
/// Without a wallpaper file a dark gradient stands in.
pub(super) fn wallpaper(c: &mut Canvas<'_>, r: Rect, radius: f32, pic: Option<&Picture>, opacity: f32, token_base: bool) {
    c.fill(r, radius, if token_base { Rgba::css(11, 13, 20, 1.0) } else { Rgba::new(11.0 / 255.0, 13.0 / 255.0, 20.0 / 255.0, 1.0) });
    match pic {
        Some(p) => c.picture_cover(p, r, radius, opacity),
        None => c.gradient(r, radius, Rgba::css(36, 48, 92, 0.6), Rgba::css(10, 12, 22, 0.6)),
    }
}

/// A bar in miniature: the fill, the half-pixel ring, and optionally the three squares.
fn mini_bar(c: &mut Canvas<'_>, r: Rect, radius: f32, accent: Rgba, o: f32, dots: bool) {
    let p = pal();
    c.faded(o, |c| {
        c.fill(r, radius, Rgba::colorref(p.bg));
        c.ring(r, radius, 0.5, Rgba::colorref(p.line));
        if dots {
            let fg = Rgba::colorref(p.text).fade(0.55);
            let x0 = r.cx() - 8.0;
            let y = r.cy() - 2.0;
            for (k, col) in [accent, fg, fg].into_iter().enumerate() {
                c.fill(Rect::new(x0 + k as f32 * 6.0, y, 4.0, 4.0), 1.0, col);
            }
        }
    });
}

pub(super) fn draw_item(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, d: &Dc<'_>) {
    if it.op < 1.0 {
        c.faded(it.op, |c| draw_kind(c, f, it, d));
    } else {
        draw_kind(c, f, it, d);
    }
}

fn draw_kind(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, d: &Dc<'_>) {
    let r = it.r;
    match &it.k {
        K::NavBg | K::NavTitle | K::Nav { .. } | K::About { .. } | K::Head { .. } | K::HeadBtn { .. } | K::IconBtn { .. } | K::Tab { .. } | K::GroupLink(_) | K::Rel(_) => frame::draw(c, f, it, d),
        K::Stage(p) => stage::draw(c, f, it, p, d),
        K::Text { s, font, ink, align } => c.text(s, r, *font, ink.rgba(d.accent), *align),
        K::Rule(col) => c.fill(r, 0.0, *col),
        K::Theme(st) => {
            let on = *st == style::style();
            let hot = f.hover(it.id, 160, EASE);
            let prev = Rect::new(r.x, r.y, r.w, 92.0);
            wallpaper(c, prev, 10.0, d.walls.and_then(|w| w.card.as_ref()), 0.92, false);
            let (l, bottom, rad) = match st {
                Style::Classic => (0.0, 0.0, 0.0),
                Style::Floating => (5.0, 5.0, 4.0),
                Style::Dock => (prev.w * 0.26, 5.0, 4.0),
            };
            let bar = Rect::new(prev.x + l, prev.y + prev.h - bottom - 10.0, prev.w - 2.0 * l, 10.0);
            if rad == 0.0 {
                // flush with the card's rounded corners
                c.clipped(bar, |c| mini_bar(c, Rect::new(bar.x, bar.y - 10.0, bar.w, 20.0), 10.0, d.accent, 1.0, false));
                let fg = Rgba::colorref(pal().text).fade(0.55);
                for (k, col) in [d.accent, fg, fg].into_iter().enumerate() {
                    c.fill(Rect::new(bar.cx() - 8.0 + k as f32 * 6.0, bar.cy() - 2.0, 4.0, 4.0), 1.0, col);
                }
            } else {
                mini_bar(c, bar, rad, d.accent, 1.0, true);
            }
            let ring = Rgba::white(0.1).mix(Rgba::white(0.3), hot);
            if on {
                c.ring(prev, 10.0, 2.0, d.accent);
            } else {
                c.ring(prev, 10.0, 1.0 + 0.5 * hot, ring);
            }
            c.text(style_name(*st), Rect::new(r.x, r.y + 98.0, r.w, 15.0), LABEL, if on { INK } else { SOFT }, Align::Center);
        }
        K::Dot(a) => {
            let on = *a == style::accent() && style::custom_colors().is_none_or(|c| c[4] == u32::MAX);
            let k = 1.0 + 0.1 * f.hover(it.id, 200, SPRING);
            let col = Rgba::colorref(a.color());
            let (cx, cy) = (r.cx(), r.cy());
            c.transformed(cx, cy, k, 0.0, 0.0, |c| {
                if on {
                    c.ring(Rect::new(cx - 11.0, cy - 11.0, 22.0, 22.0), 11.0, 1.6, col);
                }
                c.circle(cx, cy, if on { 7.0 } else { 9.0 }, col);
            });
        }
        K::Appearance => draw_appearance(c, f, r),
        K::Row(row) => draw_row(c, f, it, row, d),
        K::ColorRow { i, open } => {
            let hot = f.hover(it.id, 140, SPRING);
            let p = pal();
            let cols = style::custom_colors();
            let eff = [p.bg, p.line, p.hover, p.active, p.accent, p.text, p.dim][*i];
            let set = cols.is_some_and(|c| c[*i] != u32::MAX);
            if *open {
                c.fill(Rect::new(r.x, r.y, r.w, 78.0), 11.0, Rgba::white(0.05));
            }
            c.fill(r, 10.0, Rgba::white(0.09 * hot));
            let (cx, cy) = (r.x + 10.0 + 10.0, r.cy());
            c.circle(cx, cy, 9.0, Rgba::colorref(eff));
            c.ring(Rect::new(cx - 9.5, cy - 9.5, 19.0, 19.0), 9.5, 1.0, Rgba::white(0.22));
            c.text(color_name(*i), Rect::new(r.x + 42.0, r.y, r.w - 70.0, r.h), BODY, INK, Align::Start);
            c.circle(r.x + r.w - 10.0 - 4.0, cy, 4.0, d.accent.fade(f32::from(set)));
        }
        K::Chip { i, hex } => {
            let sel = style::custom_colors().is_some_and(|c| c[*i] == colorref(*hex));
            let k = 1.0 + 0.12 * f.hover(it.id, 160, SPRING);
            let (cx, cy) = (r.cx(), r.cy());
            let e = chips_in(d);
            c.faded(e.0, |c| {
                c.transformed(cx, cy, k, 0.0, 0.0, |c| {
                    if sel {
                        c.ring(Rect::new(cx - 11.0, cy - 11.0, 22.0, 22.0), 11.0, 1.5, Rgba::pure_white(1.0));
                    }
                    c.circle(cx, cy, 8.0, Rgba::colorref(colorref(*hex))); // already the mode's value (see `chip`)
                    c.ring(Rect::new(cx - 8.0, cy - 8.0, 16.0, 16.0), 8.0, 0.75, Rgba::white(0.2));
                });
            });
        }
        K::ChipReset(s) => {
            let hot = f.hover(it.id, 140, SPRING);
            let e = chips_in(d);
            c.faded(e.0, |c| {
                c.fill(r, 7.0, Rgba::white(0.06).mix(Rgba::white(0.09), hot));
                c.text(s, r, Font::new(11.0, 400), SOFT, Align::Center);
            });
        }
        K::Seg { labels, cur, base } => c.faded(if *base < 0 { 0.45 } else { 1.0 }, |c| draw_seg(c, f, r, labels, *cur, *base)),
        K::GlassPreview { on, flat } => draw_glass_preview(c, r, d, *on, *flat),
        K::GlassNote { title, sub } => {
            // `.gnote`: amber, 10 % with a ring of 22 %, the warning sign before the two lines
            let amber = Rgba::css(229, 162, 58, 1.0);
            c.fill(r, 12.0, amber.alpha(0.1));
            c.ring(r, 12.0, 1.0, amber.alpha(0.22));
            c.icon("M12 4l9 15.5H3zM12 10v4.5M12 17.2v.3", (r.x + 22.0, r.cy()), 18.0, 1.9, amber, 0.0);
            c.text_fit(title, Rect::new(r.x + 42.0, r.cy() - 17.0, r.w - 52.0, 17.0), MEDIUM, INK, Align::Start);
            c.text_fit(sub, Rect::new(r.x + 42.0, r.cy() + 1.0, r.w - 52.0, 16.0), SMALL, SOFT, Align::Start);
        }
        K::Hit => {}
        K::Shot(s) => shot_page::draw(c, f, it, s, d),
        K::Cal(s) => cal_page::draw(c, f, it, s, d),
        K::Switch { label, sub, kbd, on, off } => {
            let hot = if *off { 0.0 } else { f.hover(it.id, 140, SPRING) };
            c.faded(if *off { 0.45 } else { 1.0 }, |c| {
                c.fill(r, 11.0, Rgba::white(0.09 * hot));
                // the label and the line under it, in the middle of the row (lines of 1.35)
                let h = 17.55 * label.len() as f32 + if sub.is_empty() { 0.0 } else { 2.0 + 16.2 * sub.len() as f32 };
                let mut y = r.cy() - h / 2.0;
                for l in label {
                    c.text(l, Rect::new(r.x + 10.0, y, r.w - 66.0, 17.55), BODY, INK, Align::Start);
                    y += 17.55;
                }
                y += 2.0;
                for l in sub {
                    c.text(l, Rect::new(r.x + 10.0, y, r.w - 66.0, 16.2), SMALL, DIM, Align::Start);
                    y += 16.2;
                }
                let at = r.x + r.w - 10.0 - 36.0;
                switch(c, f, it.id, (at, r.cy() - 10.0), *on, d.accent);
                // the keys of the shortcut (`.bkb`), 10 px before the switch and 3 px apart
                let mut x = at - 10.0;
                for k in kbd.iter().rev() {
                    let w = c.measure(k, KBD) + 12.0;
                    let key = Rect::new(x - w, r.cy() - 11.0, w, 22.0);
                    c.fill(key, 6.0, Rgba::white(0.07));
                    c.clipped(Rect::new(key.x, key.y + 21.0, w, 1.0), |c| c.fill(key, 6.0, Rgba::white(0.12)));
                    c.ring(key, 6.0, 1.0, Rgba::white(0.07));
                    c.text(k, key, KBD, SOFT, Align::Center);
                    x -= w + 3.0;
                }
            });
        }
        K::Search { q, focus, all } => {
            // `.bsq`; when focused or non-empty the field shows its accent ring and blinking caret; when non-empty also the cross
            let has_text = !q.is_empty();
            let active = *focus || has_text;
            let hot = f.hover(it.id, 140, EASE);
            c.fill(r, 11.0, Rgba::white(if active { 0.08 } else { 0.06 + 0.02 * hot }));
            if active {
                c.ring(r, 11.0, 1.5, d.accent.fade(0.65));
            } else {
                c.ring(r, 11.0, 1.0, Rgba::white(0.06 + 0.08 * hot));
            }
            c.icon(SEARCH, (r.x + 11.0 + 7.5, r.cy()), 15.0, 2.0, if active { SOFT } else { DIM }, 0.0);
            let tx = Rect::new(r.x + 34.0, r.y, r.w - 34.0 - 38.0, r.h);
            if has_text {
                let w = c.measure(q, BODY);
                let shown = Rect::new(tx.x - (w - tx.w + 2.0).max(0.0), tx.y, w.max(tx.w), tx.h);
                c.clipped(tx, |c| {
                    if *all {
                        c.fill(Rect::new(shown.x, r.cy() - 9.0, w, 18.0), 2.0, d.accent.alpha(0.45));
                    }
                    c.text(q, shown, BODY, INK, Align::Start);
                });
                if (d.now / 530).is_multiple_of(2) {
                    c.fill(Rect::new(tx.x + w.min(tx.w - 2.0) + 1.0, r.cy() - 8.0, 1.0, 16.0), 0.0, INK);
                }
                let x = Rect::new(r.x + r.w - 30.0, r.y + 6.0, 24.0, 24.0);
                c.fill(x, 7.0, Rgba::white(0.08).mix(Rgba::white(0.14), f.hover(CLEAR, 140, SPRING)));
                c.icon(CROSS, (x.cx(), x.cy()), 11.0, 2.6, SOFT, 0.0);
            } else {
                c.text(t!("Поиск настроек", "Search settings", ja: "設定を検索", pt: "Pesquisar configurações", zh: "搜索设置"), tx, BODY, DIM, Align::Start);
                if *focus && (d.now / 530).is_multiple_of(2) {
                    c.fill(Rect::new(tx.x, r.cy() - 8.0, 1.0, 16.0), 0.0, INK);
                }
            }
        }
        K::Grp => c.fill(r, 14.0, Rgba::white(0.035)),
        K::Template { name, sub, th, arm } => {
            // `.tplr`: the row is lit under the pointer, over its buttons too, and the buttons with it (.4 at rest)
            let act = |k: i32| TPL_ACT + 3 * *th as i32 + k;
            let over = [0, 1, 2].map(|k| f.hover(act(k), 140, EASE));
            let hot = over.iter().fold(f.hover(it.id, 140, EASE), |a, &b| a.max(b)).max(f32::from(*arm));
            c.fill(r, 10.0, Rgba::white(0.06 * hot));
            let thm = &d.themes[*th];
            let thumb = Rect::new(r.x + 10.0, r.cy() - 14.0, 44.0, 28.0);
            let bg = if thm.colors[0] != u32::MAX { thm.colors[0] } else { style::BASE.bg };
            let acc = if thm.colors[4] != u32::MAX { thm.colors[4] } else { thm.accent.color() };
            wallpaper(c, thumb, 6.0, d.walls.and_then(|w| w.thumb.as_ref()), 0.6, true);
            c.clipped(Rect::new(thumb.x, thumb.y + 21.0, 44.0, 7.0), |c| c.fill(Rect::new(thumb.x, thumb.y + 8.0, 44.0, 20.0), 6.0, Rgba::colorref(bg)));
            c.fill(Rect::new(thumb.x + 19.0, thumb.y + 28.0 - 2.0 - 3.0, 6.0, 3.0), 1.0, Rgba::colorref(acc));
            let w = tpl_act(r, 0).x - 4.0 - (r.x + 66.0);
            c.text_fit(name, Rect::new(r.x + 66.0, r.y + 8.0, w, 16.0), MEDIUM, INK, Align::Start);
            c.text_fit(sub, Rect::new(r.x + 66.0, r.y + 25.0, w, 15.0), SMALL, DIM, Align::Start);
            c.faded(0.4 + 0.6 * hot, |c| {
                for (k, icon) in [PENCIL, TO_FILE, if *arm { CHECK } else { TRASH }].into_iter().enumerate() {
                    let b = tpl_act(r, k as i32);
                    if k == 2 && *arm {
                        c.fill(b, 8.0, RED.alpha(0.2));
                        c.icon(icon, (b.cx(), b.cy()), 15.0, 1.9, BAD, 0.0);
                    } else {
                        c.fill(b, 8.0, Rgba::white(0.1 * over[k]));
                        c.icon(icon, (b.cx(), b.cy()), 15.0, 1.9, SOFT.mix(INK, over[k]), 0.0);
                    }
                }
            });
        }
        K::MonCard => c.fill(r, 14.0, Rgba::white(0.035)),
        K::Mon { number, main, bar } => {
            // `.dspm`: the wallpaper at .8, the number in the corner, the bar with four buttons along the bottom
            let s = Rect::new(r.x, r.y, r.w, r.h - 23.0);
            let dark = Rgba::new(11.0 / 255.0, 13.0 / 255.0, 20.0 / 255.0, 1.0);
            c.fill(s, 8.0, dark);
            match d.walls.and_then(|w| w.card.as_ref()) {
                Some(p) => c.picture_cover(p, s, 8.0, 0.8),
                None => c.gradient(s, 8.0, Rgba::css(36, 48, 92, 0.6), Rgba::css(10, 12, 22, 0.6)),
            }
            if *bar {
                let b = Rect::new(s.x, s.y + s.h - 9.0, s.w, 9.0);
                c.clipped(b, |c| c.fill(Rect::new(b.x, b.y - 10.0, b.w, 19.0), 8.0, Rgba::new(18.0 / 255.0, 19.0 / 255.0, 26.0 / 255.0, 0.92)));
                for k in 0..4 {
                    let col = if *main && k == 0 { d.accent } else { Rgba::pure_white(0.6) };
                    c.fill(Rect::new(b.cx() - 12.5 + 7.0 * k as f32, b.cy() - 2.0, 4.0, 4.0), 1.5, col);
                }
            }
            let (n, f11) = (number.to_string(), Font::new(11.0, 600));
            c.text(&n, Rect::new(s.x + 6.0, s.y + 6.0, 30.0, 14.0), f11, Rgba::new(0.0, 0.0, 0.0, 0.6), Align::Start);
            c.text(&n, Rect::new(s.x + 6.0, s.y + 5.0, 30.0, 14.0), f11, Rgba::pure_white(1.0), Align::Start);
            let hot = if *main { 0.0 } else { f.hover(it.id, 140, EASE) };
            if *main {
                c.ring(s.inset(-2.0), 10.0, 2.0, d.accent);
            } else {
                c.ring(s.inset(-1.0 - hot), 9.0 + hot, 1.0 + hot, Rgba::white(0.2 + 0.14 * hot));
            }
            c.text(mon_text(*main, *bar), Rect::new(r.cx() - 80.0, r.y + r.h - 15.0, 160.0, 15.0), Font::new(11.5, 400), if *main { INK } else { DIM.mix(INK, hot) }, Align::Center);
        }
        K::Name(text) => {
            // `.tpli`
            c.fill(r, 9.0, if style::light() { Rgba::white(0.05) } else { Rgba::new(0.0, 0.0, 0.0, 0.22) });
            c.ring(r, 9.0, 1.5, d.accent);
            let tx = Rect::new(r.x + 10.0, r.y, r.w - 20.0, r.h);
            let w = c.measure(text, MEDIUM);
            let shown = Rect::new(tx.x - (w - tx.w + 2.0).max(0.0), tx.y, w.max(tx.w), tx.h);
            c.clipped(tx, |c| c.text(text, shown, MEDIUM, INK, Align::Start));
            if (d.now / 530).is_multiple_of(2) {
                c.fill(Rect::new(tx.x + w.min(tx.w - 2.0) + 1.0, r.cy() - 8.0, 1.0, 16.0), 0.0, INK);
            }
        }
        K::Note(s) => {
            c.fill(r, 12.0, Rgba::white(0.04));
            c.text(s, r, BODY, DIM, Align::Center);
        }
        K::Action { icon, label, ink, h } => {
            let hot = f.hover(it.id, 140, SPRING);
            let hov = if *ink == Tone::Bad { Rgba::css(229, 72, 77, 0.14) } else { Rgba::white(0.09) };
            c.fill(r, 10.0, hov.fade(hot));
            c.icon(icon, (r.x + 19.0, r.y + h / 2.0), 18.0, 1.8, if *ink == Tone::Ink { SOFT } else { ink.rgba(d.accent) }, 0.0);
            let (font, text) = if *ink == Tone::Accent { (MEDIUM, d.accent.accent_text()) } else { (BODY, ink.rgba(d.accent)) }; // the label is `aT`, the plus stays the accent
            c.text(label, Rect::new(r.x + 40.0, r.y, r.w - 50.0, *h), font, text, Align::Start);
        }
        K::LangRow { code, name, on } => {
            let hot = f.hover(it.id, 140, SPRING);
            c.fill(r, 10.0, Rgba::white(if *on { 0.05 } else { 0.0 }).mix(Rgba::white(0.09), hot));
            let chip = Rect::new(r.x + 12.0, r.cy() - 10.0, 28.0, 20.0);
            c.fill(chip, 5.0, Rgba::white(0.08));
            c.text(code, chip, Font::new(10.0, 600).tracking(0.02), SOFT, Align::Center);
            c.text(name, Rect::new(r.x + 52.0, r.y, 240.0, r.h), MEDIUM, INK, Align::Start);
            if *on {
                c.icon(CHECK, (r.x + r.w - 12.0 - 8.0, r.cy()), 16.0, 2.6, d.accent, 0.0);
            }
        }
        K::Badge(icon) => {
            c.circle(r.cx(), r.cy(), 24.0, Rgba::css(229, 72, 77, 0.14));
            c.icon(icon, (r.cx(), r.cy()), 22.0, 2.0, BAD, 0.0);
        }
        K::Button { label, red } => {
            let hot = f.hover(it.id, 200, EASE);
            let press = f.tween(it.id, 3, if f.press == Some(it.id) { 0.96 } else { 1.0 }, 200, SPRING);
            c.transformed(r.cx(), r.cy(), if *red { press } else { 1.0 }, 0.0, 0.0, |c| {
                if *red {
                    let k = 1.0 + 0.15 * hot;
                    c.fill(r, 12.0, Rgba::new((RED.r * k).min(1.0), (RED.g * k).min(1.0), (RED.b * k).min(1.0), 1.0));
                    c.text(label, r, Font::new(13.0, 600), Rgba::pure_white(1.0), Align::Center);
                } else {
                    c.fill(r, 12.0, Rgba::white(0.07).mix(Rgba::white(0.09), hot));
                    c.text(label, r, MEDIUM, INK, Align::Center);
                }
            });
        }
        K::Hero { when } => draw_hero(c, f, r, when, d),
        K::Card => {
            c.fill(r, 16.0, Rgba::white(0.04));
            c.ring(r, 16.0, 1.0, Rgba::white(0.06));
        }
        K::UpdToggle { label, sub, on } => {
            let hot = if on.is_some() { f.hover(it.id, 140, SPRING) } else { 0.0 };
            c.clipped(r, |c| c.fill(Rect::new(r.x, r.y, r.w, r.h + 200.0), 16.0, Rgba::white(0.09 * hot)));
            let tile = Rect::new(r.x + 12.0, r.y + 12.0, 32.0, 32.0);
            c.fill(tile, 9.0, Rgba::white(0.06));
            c.icon(REFRESH, (tile.cx(), tile.cy()), 17.0, 1.8, SOFT, 0.0);
            c.text(label, Rect::new(r.x + 56.0, r.y + 12.0, r.w - 118.0, 17.5), MEDIUM, INK, Align::Start);
            for (k, l) in sub.iter().enumerate() {
                c.text(l, Rect::new(r.x + 56.0, r.y + 12.0 + 19.5 + k as f32 * 16.2, r.w - 118.0, 16.2), SMALL, DIM, Align::Start);
            }
            c.faded(if on.is_some() { 1.0 } else { 0.45 }, |c| switch(c, f, it.id, (r.x + r.w - 14.0 - 36.0, r.cy() - 10.0), on.unwrap_or(false), d.accent));
        }
        K::Signed { label, sub } => {
            let tile = Rect::new(r.x + 12.0, r.y + 12.0, 32.0, 32.0);
            c.fill(tile, 9.0, GREEN.alpha(0.12));
            c.icon(SHIELD, (tile.cx(), tile.cy()), 17.0, 1.8, GREEN, 0.0);
            c.text(label, Rect::new(r.x + 56.0, r.y + 12.0, r.w - 70.0, 17.5), MEDIUM, INK, Align::Start);
            for (k, l) in sub.iter().enumerate() {
                c.text(l, Rect::new(r.x + 56.0, r.y + 12.0 + 19.5 + k as f32 * 16.2, r.w - 70.0, 16.2), SMALL, DIM, Align::Start);
            }
        }
        K::NewsHead => {
            c.text(t!("Что нового", "What's new"), Rect::new(r.x, r.y, 120.0, 20.0), Font::new(13.0, 600), INK, Align::Start);
            let tw = c.measure(t!("Что нового", "What's new"), Font::new(13.0, 600)).ceil();
            let badge = Rect::new(r.x + tw + 8.0, r.y, c.measure(&d.version, Font::new(11.0, 600)).ceil() + 14.0, 20.0);
            c.fill(badge, 6.0, d.accent.fade(0.2));
            c.text(&d.version, badge, Font::new(11.0, 600), d.accent.accent_text(), Align::Center);
        }
        K::News { icon, title, sub, first } => {
            if !first {
                c.fill(Rect::new(r.x, r.y, r.w, 1.0), 0.0, Rgba::white(0.06));
            }
            let top = r.y + if *first { 8.0 } else { 9.0 };
            let tile = Rect::new(r.x, top, 24.0, 24.0);
            c.fill(tile, 7.0, Rgba::white(0.06));
            c.icon(icon, (tile.cx(), tile.cy()), 14.0, 2.0, SOFT, 0.0);
            c.text(title, Rect::new(r.x + 36.0, top, r.w - 36.0, 18.2), MEDIUM, INK, Align::Start);
            for (k, l) in sub.iter().enumerate() {
                c.text(l, Rect::new(r.x + 36.0, top + 19.2 + k as f32 * 16.8, r.w - 36.0, 16.8), SMALL, DIM, Align::Start);
            }
        }
    }
}

fn color_name(i: usize) -> &'static str {
    [
        t!("Фон", "Background", ja: "背景", pt: "Fundo", zh: "背景"),
        t!("Линии и рамки", "Lines and borders", ja: "線と枠", pt: "Linhas e bordas", zh: "线条与边框"),
        t!("Наведение", "Hover", ja: "ホバー", pt: "Passar o mouse", zh: "悬停"),
        t!("Нажатие и выбранное", "Pressed and selected", ja: "押下中と選択中", pt: "Pressionado e selecionado", zh: "按下和选中"),
        t!("Акцент", "Accent", ja: "アクセント", pt: "Destaque", zh: "强调色"),
        t!("Текст", "Text", ja: "テキスト", pt: "Texto", zh: "文本"),
        t!("Второстепенный текст", "Secondary text", ja: "補助テキスト", pt: "Texto secundário", zh: "次要文本"),
    ][i]
}

/// `chipsIn`: the chips of a row that has just opened fade in and settle 4 px (opacity, dy).
fn chips_in(d: &Dc<'_>) -> (f32, f32) {
    let (dur, _) = anim::timing(style::anim(), 220, 0);
    if dur == 0 {
        return (1.0, 0.0);
    }
    let e = SNAP.ease((d.now.saturating_sub(d.open_at) as f32 / dur as f32).clamp(0.0, 1.0));
    (e, anim::lerp(-4.0, 0.0, e))
}

fn draw_row(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, row: &Row, d: &Dc<'_>) {
    let r = it.r;
    let hot = f.hover(it.id, 140, SPRING);
    let hov = if row.danger { Rgba::css(229, 72, 77, 0.14) } else { Rgba::white(0.09) };
    c.fill(r, if r.h > 40.0 { 11.0 } else { 10.0 }, hov.fade(hot)); // a row of a group is 42 high with corners of 11
    let ink = if row.danger { BAD } else { INK };
    c.icon(row.icon, (r.x + 19.0, r.cy()), 18.0, 1.8, if row.danger { BAD } else { SOFT }, 0.0);
    if row.sub.is_empty() {
        c.text(&row.label, Rect::new(r.x + 40.0, r.y, r.w - 50.0, r.h), BODY, ink, Align::Start);
    } else {
        c.text(&row.label, Rect::new(r.x + 40.0, r.cy() - 16.0, r.w - 76.0, 16.0), BODY, ink, Align::Start);
        c.text_fit(row.sub, Rect::new(r.x + 40.0, r.cy() + 2.0, r.w - 76.0, 14.0), Font::new(11.5, 400), DIM, Align::Start);
    }
    let mut right = r.x + r.w - 10.0;
    if row.chevron {
        c.icon(CHEVRON, (right - 7.0, r.cy()), 14.0, 2.4, DIM, 0.0);
        right -= 14.0 + 12.0;
    }
    if row.check {
        c.icon(CHECK, (r.x + r.w - 10.0 - 8.0, r.cy()), 16.0, 2.6, d.accent, 0.0);
        right -= 16.0 + 8.0;
    }
    match &row.val {
        Val::None => {}
        Val::Text(s) => c.text(s, Rect::new(right - 200.0, r.cy() - 7.5, 200.0, 15.0), SMALL, DIM, Align::End),
    }
}

fn draw_seg(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, labels: &[String], cur: usize, base: i32) {
    look::seg_track(c, r, 10.0);
    let n = labels.len();
    let w = (r.w - 6.0) / n as f32;
    let pos = f.tween(base, 7, cur as f32, 320, SNAP);
    let thumb = Rect::new(r.x + 3.0 + pos * w, r.y + 3.0, w, 28.0);
    look::seg_thumb(c, thumb, 7.0);
    for (k, l) in labels.iter().enumerate() {
        let id = base + k as i32;
        let sel = f.tween(id, 8, f32::from(k == cur), 200, EASE);
        let hot = f.hover(id, 200, EASE);
        let col = DIM.mix(INK, sel.max(hot));
        c.text(l, Rect::new(r.x + 3.0 + k as f32 * w, r.y + 3.0, w, 28.0), LABEL, col, Align::Center);
    }
}

/// The Appearance control (`apRow`): Light, Dark and Auto in a 262×32 trough, the chosen one on a `--segOn` thumb that glides
/// (`.3s`); each option an icon and a label, `--t1` when chosen and `--t2` otherwise.
fn draw_appearance(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
    const AUTO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18zM12 3v18M12 7.5h4.5M12 12h6M12 16.5h4.5";
    c.fill(r, 10.0, Rgba::white(0.07));
    let cur = ModePref::ALL.iter().position(|&p| p == style::mode_pref()).unwrap_or(2);
    let pos = f.tween(APPEARANCE, 7, cur as f32, 300, SNAP);
    let thumb = Rect::new(r.x + 2.0 + pos * AP_W, r.y + 2.0, AP_W, 28.0);
    c.outside(thumb, 8.0, |c| c.shadow(thumb, 8.0, 1.0, 3.0, Rgba::css(0, 0, 0, 0.18)));
    c.fill(thumb, 8.0, if style::light() { Rgba::pure_white(1.0) } else { Rgba::pure_white(0.14) }); // `--segOn`
    c.ring(thumb, 8.0, 0.5, Rgba::white(0.08));
    let options = [(SUN, t!("Светлое", "Light", ja: "ライト", pt: "Claro", zh: "浅色")), (MOON, t!("Тёмное", "Dark", ja: "ダーク", pt: "Escuro", zh: "深色")), (AUTO, t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动"))];
    for (k, (icon, label)) in options.into_iter().enumerate() {
        let sel = f.tween(APPEARANCE + k as i32, 8, f32::from(k == cur), 200, EASE);
        let col = SOFT.mix(INK, sel);
        let b = Rect::new(r.x + 2.0 + k as f32 * AP_W, r.y + 2.0, AP_W, 28.0);
        let tw = c.measure(label, LABEL).ceil();
        let x = b.cx() - (14.0 + 5.0 + tw) / 2.0;
        c.icon(icon, (x + 7.0, b.cy()), 14.0, 2.0, col, 0.0);
        c.text(label, Rect::new(x + 19.0, b.y, tw + 4.0, b.h), LABEL, col, Align::Start);
    }
}

/// A switch: the 36×20 track and the 16 px knob (`.16s` colour, `.18s` slide). Key 0, a row that only shows what is, does not move:
/// several rows of a page have it, and with one movement between them each showed the state of the last.
pub(crate) fn switch(c: &mut Canvas<'_>, f: &mut Frame<'_>, key: i32, (x, y): (f32, f32), on: bool, accent: Rgba) {
    let at = f32::from(on);
    let (k, slide) = if key == 0 { (at, at) } else { (f.tween(key, 1, at, 160, EASE), f.tween(key, 2, at, 180, SPRING)) };
    c.fill(Rect::new(x, y, 36.0, 20.0), 10.0, Rgba::white(0.16).mix(accent, k));
    c.circle(x + 2.0 + 8.0 + 16.0 * slide, y + 10.0, 8.0, Rgba::pure_white(1.0));
}

const GLASS_APPS: [&[u8]; 7] = {
    use winrust_common::glass;
    [glass::EXPLORER, glass::STORE, glass::MUSIC, glass::TM, glass::MAIL, glass::CALENDAR, glass::NOTEPAD]
};

/// The glass page's preview (`.gpvbox`): the wallpaper and on it a little bar of the style in use: the dock's pill in the
/// middle, the classic bar along the bottom, the floating one 8 px inside. Its plate is the glass as the settings make it (the
/// tint as dense as the density says, the sheen and the lit edge), the plain bar while glass is off, and solid when nothing may
/// blur; seven icons of the size picked for the dock, the first four running. A chip in the corner says "off" or "solid".
fn draw_glass_preview(c: &mut Canvas<'_>, r: Rect, d: &Dc<'_>, on: bool, flat: bool) {
    use style::DockIcon;
    wallpaper(c, r, 14.0, d.walls.and_then(|w| w.preview.as_ref()), 1.0, false);
    let st = style::style();
    let icon = match (st == Style::Dock && on, style::dock_icon()) {
        (true, DockIcon::S) => 15.0,
        (true, DockIcon::L) => 22.0,
        (true, DockIcon::Xl) => 25.0,
        _ => 19.0,
    };
    let (w, h) = (7.0 * icon + 6.0 * 4.0 + 16.0, icon + 14.0);
    let (bar, rad) = match st {
        Style::Dock => (Rect::new(r.cx() - w / 2.0, r.y + r.h - 12.0 - h, w, h), 14.0),
        Style::Floating => (Rect::new(r.x + 8.0, r.y + r.h - 8.0 - h, r.w - 16.0, h), 10.0),
        Style::Classic => (Rect::new(r.x, r.y + r.h - h, r.w, h), 0.0),
    };
    let glass = crate::ui::bar::Glass { density: style::glass_density(), tint: style::glass_tint(), rim: style::GLASS_RIM.get(), solid: flat, ..Default::default() };
    let white = Rgba::pure_white;
    c.clipped(r, |c| {
        c.shadow(bar, rad, 8.0, 20.0, Rgba::new(0.0, 0.0, 0.0, 0.28));
        if on {
            c.fill(bar, rad, glass.plate(Rgba::colorref(pal().bg))); // the plate of the bar itself
            if let Some((top, bottom)) = glass.sheen() {
                c.gradient(bar, rad, white(top), white(bottom));
            }
            c.ring(bar, rad, 0.5, white(0.14));
            if glass.rim && !flat {
                let s = if glass.light() { [0.9, 0.3, 0.1, 0.5] } else { [0.42, 0.06, 0.0, 0.14] }.map(white);
                c.ring_gradient(bar, rad, 1.0, &[(0.0, s[0]), (0.4, s[1]), (0.6, s[2]), (1.0, s[3])]);
            }
        } else {
            c.fill(bar, rad, Rgba::colorref(pal().bg).alpha(f32::from(style::bar_opacity()) / 100.0));
            c.ring(bar, rad, 0.5, Rgba::white(0.2));
        }
        // seven of the project's own app icons, the first four running
        let x0 = bar.cx() - (7.0 * icon + 6.0 * 4.0) / 2.0;
        for (i, ico) in GLASS_APPS.into_iter().enumerate() {
            let t = Rect::new(x0 + i as f32 * (icon + 4.0), bar.y + 6.0, icon, icon);
            frame::art(c, ico, t, 1.0);
            if i < 4 {
                c.circle(t.cx(), t.y + icon + 3.5, 1.5, white(0.85));
            }
        }
    });
    if !on || flat {
        let s = if on { solid_fill() } else { t!("Стекло выключено", "Glass is off", ja: "ガラスはオフ", pt: "Vidro desligado", zh: "玻璃已关闭") };
        let f = Font::new(11.0, 400);
        let chip = Rect::new(r.x + 10.0, r.y + 10.0, c.measure(s, f).ceil() + 16.0, 20.0);
        c.fill(chip, 7.0, Rgba::new(10.0 / 255.0, 12.0 / 255.0, 18.0 / 255.0, 0.55));
        c.text(s, chip, f, Rgba::new(232.0 / 255.0, 234.0 / 255.0, 240.0 / 255.0, 1.0), Align::Center);
    }
    c.ring(r, 14.0, 1.0, Rgba::white(0.12));
}

fn draw_hero(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, when: &str, d: &Dc<'_>) {
    c.fill(r, 18.0, Rgba::white(0.04));
    c.radial(r, 18.0, (r.x, r.y), (r.w * 1.2, r.h * 0.9), d.accent.fade(0.2), 0.6);
    c.ring(r, 18.0, 1.0, Rgba::white(0.07));
    // the logo tile
    let logo = Rect::new(r.x + 18.0, r.y + 20.0, 56.0, 56.0);
    c.outside(logo, 16.0, |c| c.shadow(logo, 16.0, 8.0, 20.0, Rgba::css(0, 0, 0, 0.35)));
    c.gradient(logo, 16.0, Rgba::css(35, 37, 46, 1.0), Rgba::css(23, 24, 30, 1.0));
    c.ring(logo, 16.0, 1.0, Rgba::white(0.08));
    let (lx, ly) = (logo.cx() - 12.0 * 32.0 / 24.0, logo.cy() - 12.0 * 32.0 / 24.0);
    let k = 32.0 / 24.0;
    for (i, (sx, sy)) in [(2.0, 2.0), (2.0, 13.0)].into_iter().enumerate() {
        c.fill(Rect::new(lx + sx * k, ly + sy * k, 9.0 * k, 9.0 * k), 2.2 * k, d.accent.fade(if i == 0 { 1.0 } else { 0.7 }));
    }
    c.icon("M14.5 4.5h3.2a3.2 3.2 0 0 1 0 6.4h-3.2zM14.5 10.9l5.4 9.6M14.5 4.5v16", (logo.cx(), logo.cy()), 32.0, 2.2, INK, 0.0);
    c.text("WinRust:RE", Rect::new(r.x + 88.0, r.y + 26.5, 150.0, 15.0), SMALL, SOFT, Align::Start);
    c.text(&d.version, Rect::new(r.x + 88.0, r.y + 45.5, 150.0, 24.0), Font::new(24.0, 600).tracking(-0.02).tabular(), INK, Align::Start);
    // the status chip
    let busy = matches!(d.upd, Upd::Busy(_));
    let chip_text = match d.upd {
        Upd::Busy(_) => t!("Проверяю", "Checking"),
        Upd::Done(_) => t!("Проверка запущена", "Check started"),
        Upd::Idle => t!("Установлена", "Installed"),
    };
    let tw = c.measure(chip_text, MEDIUM.with_size(12.0)).ceil();
    let cw = 10.0 + 12.0 + 6.0 + tw + 10.0;
    let chip = Rect::new(r.x + r.w - 18.0 - cw, r.y + 35.0, cw, 26.0);
    let pulse = if let Upd::Done(at) = d.upd && style::anim() != style::Anim::Off { SNAP.ease((d.now.saturating_sub(at) as f32 / 350.0).clamp(0.0, 1.0)) } else { 1.0 };
    let (bg, fg) = if busy { (Rgba::white(0.08), SOFT) } else { (GREEN.alpha(0.14), GREEN_INK) };
    c.transformed(chip.cx(), chip.cy(), anim::lerp(0.9, 1.0, pulse), 0.0, 0.0, |c| {
        c.faded(anim::lerp(0.4, 1.0, pulse), |c| {
            c.fill(chip, 13.0, bg);
            let ic = (chip.x + 10.0 + 6.0, chip.cy());
            if busy {
                c.ring(Rect::new(ic.0 - 4.5, ic.1 - 4.5, 9.0, 9.0), 4.5, 1.5, Rgba::white(0.18));
                let turn = (d.now % 900) as f32 / 900.0 * 360.0;
                c.icon(SPIN_ARC, ic, 12.0, 3.0, fg, turn);
            } else {
                c.icon(CHECK, ic, 12.0, 3.0, fg, 0.0);
            }
            c.text(chip_text, Rect::new(chip.x + 10.0 + 12.0 + 6.0, chip.y, tw + 4.0, chip.h), MEDIUM.with_size(12.0), fg, Align::Start);
        });
    });
    // the check row
    c.text(when, Rect::new(r.x + 18.0, r.y + 101.5, 200.0, 15.0), SMALL, DIM, Align::Start);
    let btn = about::hero_button(r);
    let hot = f.hover(CHECK_NOW, 160, EASE);
    c.fill(btn, 10.0, Rgba::white(0.1).mix(Rgba::white(0.16), hot));
    c.ring(btn, 10.0, 1.0, Rgba::white(0.08));
    let turn = if busy { (d.now % 900) as f32 / 900.0 * 360.0 } else { 0.0 };
    c.icon(REFRESH, (btn.x + 12.0 + 7.5, btn.cy()), 15.0, 2.2, INK, turn);
    let label = if busy { t!("Проверяю…", "Checking…") } else { t!("Проверить", "Check now") };
    c.text(label, Rect::new(btn.x + 12.0 + 15.0 + 8.0, btn.y, 90.0, btn.h), MEDIUM, INK, Align::Start);
}

trait WithSize {
    fn with_size(self, s: f32) -> Self;
}
impl WithSize for Font {
    fn with_size(self, s: f32) -> Self {
        Self { size: s, ..self }
    }
}
