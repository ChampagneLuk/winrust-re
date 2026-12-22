//! The painter: one frame of the bar from its layout and motion state: the plate, the buttons with their hover plates and
//! indicators, the system group, the clock with its badge, the recording button and the show-desktop button.
use super::*;

/// The theme's colours as the painter wants them.
pub(super) struct Palette {
    pub(super) bg: Rgba,
    line: Rgba,
    text: Rgba,
    dim: Rgba,
    accent: Rgba,
}

impl Palette {
    pub(super) fn now() -> Self {
        let p = style::pal();
        Self { bg: Rgba::colorref(p.bg), line: Rgba::colorref(p.line), text: Rgba::colorref(p.text), dim: Rgba::colorref(p.dim), accent: Rgba::colorref(p.accent) }
    }

    /// The colours on the bar's material: the theme's, and on glass the plate's own colour behind the badges; light glass has
    /// the design's ink whatever the theme's text is (`fg: '#15171d'`, the date at 68 % of it).
    pub(super) fn on(glass: Option<Glass>) -> Self {
        let mut p = Self::now();
        if let Some(g) = glass {
            p.bg = g.plate(p.bg).alpha(1.0);
            if g.light() {
                p.text = Rgba::new(21.0 / 255.0, 23.0 / 255.0, 29.0 / 255.0, 1.0);
                p.dim = p.text.alpha(0.68);
            } else if !g.solid {
                p.dim = p.text.alpha(0.78); // the theme's grey is made for a dark bar and is lost over a blurred picture
            }
        }
        p
    }
}

pub(super) struct Look {
    pub(super) bg: Rgba,
    pub(super) radius: f32,
    pub(super) edge: f32,
    pub(super) ring: f32,
}

const RED_HOVER: Rgba = Rgba::css(255, 120, 120, 1.0);
const RED_TEXT: Rgba = Rgba::hex(0xff9a9a);
const BAD: Rgba = Rgba::hex(0xff453a);
const GOOD: Rgba = Rgba::hex(0x30d158);
const WARN: Rgba = Rgba::hex(0xffd60a);
/// A segment of the load capsule under high load (`.mon.hot`): its amber, and the colour of its backing (14 %, 16 % on paper).
const HOT: Rgba = Rgba::pair(0xf5b544, 0x9a5a06);
const HOT_BG: Rgba = Rgba::pair(0xf5a524, 0xd68a0a);
/// `--t3`: the percent sign and the CPU / RAM label.
const T3: Rgba = Rgba::css(138, 144, 162, 1.0);
const EASE_IN_OUT: CubicBezier = CubicBezier::new(0.42, 0.0, 0.58, 1.0);

/// `@keyframes x{50%{opacity:<low>}}` with `ease-in-out`, `period` ms long: the opacity at `now`. Still when the motion is not full.
fn breathe(now: u64, period: u64, low: f32) -> f32 {
    if style::anim() != style::Anim::Full {
        return 1.0;
    }
    let ph = (now % period) as f32 / period as f32;
    1.0 - (1.0 - low) * EASE_IN_OUT.ease(1.0 - (2.0 * ph - 1.0).abs())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(c: &mut Canvas<'_>, lay: &Layout, v: &View, live: &Live, m: &Motion, look: &Look, pal: &Palette, dock: bool, vert: bool) {
    let now = live.now;
    let bar = lay.bar;
    c.fill(bar, look.radius, look.bg);
    // the edge facing the windows, w thick
    let edge = |w: f32| match (vert, v.side == Side::Left) {
        (false, _) => Rect::new(bar.x, bar.y, bar.w, w),
        (true, true) => Rect::new(bar.x + bar.w - w, bar.y, w, bar.h),
        (true, false) => Rect::new(bar.x, bar.y, w, bar.h),
    };
    if let Some(g) = v.glass {
        // glass (`.bar.gl`): the sheen over the tint; inside the floating bars a hairline ring (half a pixel, a whole one of 8 % on
        // the solid plate) and over it the lit edge, bright at the top, gone at 60 % of the height, back to a third at the bottom;
        // on the flat bar a lit hairline along the edge facing the windows, and the lit edge is one more pixel of 22 % there
        let (light, white) = (g.light(), Rgba::pure_white);
        if let Some((top, bottom)) = g.sheen() {
            c.gradient(bar, look.radius, white(top), white(bottom));
        }
        let lit = g.rim && !g.solid;
        if look.ring > 0.0 {
            let (w, a) = if g.solid { (1.0, if light { 0.5 } else { 0.08 }) } else { (0.5, if light { 0.5 } else { 0.14 }) };
            c.ring(bar, look.radius, w, white(a * look.ring));
            if lit {
                let s = (if light { [0.9, 0.3, 0.1, 0.5] } else { [0.42, 0.06, 0.0, 0.14] }).map(|a| white(a * look.ring));
                c.ring_gradient(bar, look.radius, 1.0, &[(0.0, s[0]), (0.4, s[1]), (0.6, s[2]), (1.0, s[3])]);
            }
        }
        if look.edge > 0.0 {
            c.fill(edge(0.5), 0.0, white(if light { 0.6 } else { 0.22 } * look.edge));
            if lit {
                c.fill(edge(1.0), 0.0, white(0.22 * look.edge));
            }
        }
    } else {
        // a hairline for the flat bar, a ring for the floating ones
        if look.edge > 0.0 {
            c.fill(edge(1.0), 0.0, pal.line.fade(look.edge));
        }
        if look.ring > 0.0 {
            c.ring(bar, look.radius, 1.0, pal.line.fade(look.ring));
        }
    }
    for l in &lay.lines {
        // on glass the separators are fainter (`opacity: .7`), on light glass all of them 14 % of black; the rule before the
        // right group is plain white there
        let col = match v.glass {
            None => Rgba::white(l.alpha),
            Some(_) if l.group => Rgba::pure_white(0.12),
            Some(g) if g.light() => Rgba::white(0.14 * 0.7),
            Some(_) => Rgba::white(l.alpha * 0.7),
        };
        if l.edge > 0.0 {
            c.fade_line(l.rect, l.vertical, l.edge, col);
        } else {
            c.fill(l.rect, 0.0, col);
        }
    }
    // A drag has to be seen at once: everything but the carried button steps back (half as bright), and the slot the button
    // would land in is marked, so the eye has the button and its place and nothing else.
    let dim = m.val(BAR_KEY, DIM, now);
    let is_carried = |it: &Item| it.kind == Kind::App && m.val(it.key, CARRY, now) > 0.01;
    let left = v.side == Side::Left;
    // an app button stands where its glide has got to, not always in its slot
    let placed = |it: &Item| {
        let d = app_shift(lay, m, live, it, vert);
        Item { rect: if vert { it.rect.shift(0.0, d) } else { it.rect.shift(d, 0.0) }, ..*it }
    };
    let rest = |c: &mut Canvas<'_>| {
        capsule(c, lay, v.glass);
        for it in lay.items.iter().filter(|it| !is_carried(it)) {
            match it.kind {
                Kind::Mon => {
                    if let Some(seg) = v.mon.get(it.idx) {
                        mon(c, it, seg, v, m, now, pal, vert);
                    }
                }
                Kind::ShowDesk => shd(c, it, bar, v, m, now, look, pal, vert),
                Kind::App => app(c, &placed(it), &v.apps[it.idx], m, now, pal, dock, vert, left, (v.icon, lay.small, v.glass, v.size == style::TINY)),
                Kind::More => more(c, it, lay, v, m, now, pal, dock),
                _ => button(c, it, lay, v, live, m, pal, dock, vert),
            }
        }
    };
    if dim > 0.001 { c.faded(1.0 - (1.0 - DIMMED) * dim, rest) } else { rest(c) }
    for it in lay.items.iter().filter(|it| it.kind == Kind::App) {
        let mark = m.val(it.key, MARK, now);
        if mark > 0.01 {
            let slot = it.rect.inset(1.0);
            c.fill(slot, 10.0, pal.accent.alpha(0.14 * mark));
            c.ring(slot, 10.0, 1.5, pal.accent.alpha(0.8 * mark));
        }
    }
    // the carried button last, over everything: bigger, on a plate of the bar's own colour with a shadow under it
    for it in lay.items.iter().filter(|it| is_carried(it)) {
        let (lift, at) = (m.val(it.key, CARRY, now), placed(it));
        let r = at.rect;
        c.transformed(r.cx(), r.cy(), 1.0 + 0.1 * lift, 0.0, 0.0, |c| {
            c.shadow(r, 12.0, 4.0, 16.0, Rgba::css(0, 0, 0, 0.5 * lift));
            c.fill(r, 12.0, pal.bg.alpha(0.96 * lift));
            c.fill(r, 12.0, Rgba::white(0.1 * lift));
            c.ring(r, 12.0, 1.0, pal.line.fade(lift));
            app(c, &at, &v.apps[it.idx], m, now, pal, dock, vert, left, (v.icon, lay.small, v.glass, v.size == style::TINY));
        });
    }
}

/// The load capsule (`.monwrap`) around its segments: 2 px of padding, radius 13, the ink from 8 % down to 4 %, a 7 % ring inside
/// and a lit top edge. On dark glass it stands on a dark plate of its own: its small print has to be read over any picture.
fn capsule(c: &mut Canvas<'_>, lay: &Layout, glass: Option<Glass>) {
    let mut segs = lay.items.iter().filter(|it| it.kind == Kind::Mon).map(|it| it.rect);
    let Some(first) = segs.next() else { return };
    let last = segs.last().unwrap_or(first);
    let r = Rect::new(first.x - 2.0, first.y - 2.0, last.x + last.w - first.x + 4.0, last.y + last.h - first.y + 4.0);
    if glass.is_some_and(|g| !g.light() && !g.solid) {
        c.fill(r, 13.0, Rgba::css(10, 12, 18, 0.42));
    }
    c.gradient(r, 13.0, Rgba::white(0.08), Rgba::white(0.04));
    c.ring(r, 13.0, 1.0, Rgba::white(0.07));
    c.inset_edge(r, 13.0, 1.0, Rgba::white(0.05));
}

/// A segment of the load capsule (`.mon`): the ring with a dot at the end of its arc (or the last minute as twelve bars), the
/// number in a column of a fixed width with tabular digits, so that 9 %, 10 % and 100 % take the same room, and CPU or RAM under
/// it. A vertical bar stacks the ring over the text and never draws the graph. From 85 % the segment is amber on an amber backing
/// and its arc (or its last bar) breathes.
#[allow(clippy::too_many_arguments)]
fn mon(c: &mut Canvas<'_>, it: &Item, seg: &MonSeg, v: &View, m: &Motion, now: u64, pal: &Palette, vert: bool) {
    let (r, d) = (it.rect, mon_dim(v.size));
    let hot = seg.pct >= MON_HOT;
    let hover = m.val(it.key, BG, now);
    if hot {
        c.fill(r, 11.0, HOT_BG.alpha(if style::light() { 0.16 } else { 0.14 }).fade(1.0 - hover / 0.1));
    }
    c.fill(r, 11.0, Rgba::white(hover));
    if it.idx > 0 {
        // the rule between the segments: 3 px before the second one, over the middle 56 %
        let line = if vert { Rect::new(r.x + r.w * 0.22, r.y - 3.0, r.w * 0.56, 1.0) } else { Rect::new(r.x - 3.0, r.y + r.h * 0.22, 1.0, r.h * 0.56) };
        c.fill(line, 0.0, Rgba::white(0.1));
    }
    if let Some((dn, up)) = &seg.net {
        // `.nsp`: two lines of 12.5, the arrows 600 in their colours (down #5bc8af, up #62a0ea), the speeds 500 tabular
        let (arrow, digits) = (Font::new(10.5, 600), Font::new(10.5, 500).tabular());
        let (x, top) = if vert { (r.cx() - NET_TEXT / 2.0 + 6.0, r.y + 7.0) } else { (r.x + d.gap, r.cy() - 12.5) };
        for (i, (sign, val, col)) in [("↓", dn, 0x5bc8af), ("↑", up, 0x62a0ea)].into_iter().enumerate() {
            let line = Rect::new(x, top + 12.5 * i as f32, NET_TEXT, 12.5);
            c.text(sign, line, arrow, Rgba::hex(col), Align::Start);
            let sw = c.measure(sign, arrow);
            c.text(val, Rect::new(line.x + sw + 3.0, line.y, NET_TEXT, 12.5), digits, pal.text, Align::Start);
        }
        return;
    }
    let ink = if hot { HOT } else { pal.accent.accent_text() };
    let pulse = if hot { breathe(now, 1600, 0.35) } else { 1.0 };
    let graph = v.mon_graph && !vert;
    let left = r.x + d.gap - 1.0;
    // where the text column starts, and its top
    let (tx, top) = if vert {
        (r.cx() - d.text / 2.0, r.y + 7.0 + d.ring + 3.0)
    } else {
        (left + if graph { d.graph.0 } else { d.ring } + d.gap, r.cy() - d.text_h() / 2.0)
    };
    if graph {
        let (gw, gh) = d.graph;
        let (step, bottom) = ((gw - 2.4) / 11.0, r.cy() + gh / 2.0);
        for i in 0..12 {
            let h = (m.val(it.key, BAR0 + i as u8, now) * gh).max(2.0);
            let o = (0.22 + 0.78 * (i as f32 / 11.0).powf(1.6)) * if i == 11 { pulse } else { 1.0 };
            c.fill(Rect::new(left + step * i as f32, bottom - h, 2.4, h), 1.2, ink.fade(o));
        }
    } else {
        // the mockup's ring is drawn in a 22 px box: radius 8.6, 2.4 thick, the dot 1.9
        let centre = if vert { (r.cx(), r.y + 7.0 + d.ring / 2.0) } else { (left + d.ring / 2.0, r.cy()) };
        let k = d.ring / 22.0;
        let (rad, w, dot) = (8.6 * k, 2.4 * k, 1.9 * k);
        let sweep = 3.6 * m.val(it.key, ARC, now).clamp(0.0, 100.0);
        c.arc(centre, rad, 0.0, 360.0, w, Rgba::white(0.13));
        let arc = ink.fade(pulse);
        if !style::light() {
            // `drop-shadow(0 0 2.5px ..55%)`: a soft halo around the arc
            c.arc(centre, rad, -90.0, sweep, w + 2.5, arc.fade(0.16));
            c.arc(centre, rad, -90.0, sweep, w + 5.0, arc.fade(0.07));
        }
        c.arc(centre, rad, -90.0, sweep, w, arc);
        let a = (sweep - 90.0).to_radians();
        let (px, py) = (centre.0 + rad * a.cos(), centre.1 + rad * a.sin());
        if style::light() {
            c.circle(px, py, dot + 0.5, ink);
            c.circle(px, py, dot - 0.5, Rgba::pure_white(1.0));
        } else {
            c.circle(px, py, dot + 0.3, Rgba::new(0.0, 0.0, 0.0, 0.28));
            c.circle(px, py, dot, Rgba::pure_white(1.0));
        }
    }
    let small = if v.glass.is_some() { pal.dim } else { T3 };
    let (num, sign, label) = (Font::new(d.num, 600).tabular().tracking(0.005), Font::new(d.num * 0.84, 500), Font::new(d.label, 600).tracking(0.08));
    let (nh, lh) = (d.num * 1.1, d.label * 1.1);
    let text = seg.pct.clamp(0, 100).to_string();
    let w = c.measure(&text, num);
    c.text(&text, Rect::new(tx, top, d.text, nh), num, if hot { HOT } else { pal.text }, Align::Start);
    // the sign is smaller and sits on the number's baseline
    c.text("%", Rect::new(tx + w + 1.0, top + d.num * 0.06, d.text, nh), sign, if hot { HOT.fade(0.75) } else { small }, Align::Start);
    c.text(match seg.key { MON_CPU => "CPU", MON_GPU => "GPU", _ => "RAM" }, Rect::new(tx, top + nh + 1.0, d.text + 8.0, lh), label, small, Align::Start);
}

/// A tray icon on a lighter bar (`.ti`): 19 px (one more than the tray's size, `px`). A blinking one flickers with a period of a second (whole, 35 % for the middle
/// half, whole again: `steps(2, jump-none)`) over a soft glow of the accent that breathes with it.
fn tray2_icon(c: &mut Canvas<'_>, r: Rect, icon: HICON, (blink, px): (bool, f32), pal: &Palette, now: u64) {
    let mut op = 1.0;
    if blink {
        c.fill(Rect::new(r.x + 3.0, r.y + 6.0, r.w - 6.0, r.h - 12.0), 9.0, pal.accent.alpha(0.26 * breathe(now, 1000, 0.0)));
        if style::anim() == style::Anim::Full && (250..750).contains(&(now % 1000)) {
            op = 0.35;
        }
    }
    c.hicon(icon, Rect::new(r.cx() - px / 2.0, r.cy() - px / 2.0, px, px), op);
}

/// The show-desktop button (`.shd`): a glow from the outer edge (ink 13 %, or the accent's 24 % while "on") and, in the middle, a
/// pill of 3 x 16 that grows to 26 on hover; "on" it is the accent with a 12 px glow of its own.
#[allow(clippy::too_many_arguments)]
fn shd(c: &mut Canvas<'_>, it: &Item, bar: Rect, v: &View, m: &Motion, now: u64, look: &Look, pal: &Palette, vert: bool) {
    let (glow, hov, on, len) = (m.val(it.key, BG, now), m.val(it.key, SHD_HOV, now), m.val(it.key, SHD_ON, now), m.val(it.key, SHD_PILL, now));
    let r = it.rect;
    if glow > 0.001 {
        let (from, to) = if v.desk_on { (pal.accent.alpha(0.24 * glow), pal.accent.alpha(0.0)) } else { (Rgba::white(0.13 * glow), Rgba::white(0.0)) };
        // the corners at the far end are the bar's own (a vertical bar's: 12), the others are square: the rounded rectangle is drawn
        // longer on the square side and cut to the button, so that the gradient still runs over the button alone; the dock's
        // 2 px that reach past the bar are cut as well
        let (pr, ext, rad, deg) = if vert {
            let pr = Rect::new(r.x, r.y, r.w, (r.y + r.h).min(bar.y + bar.h) - r.y);
            let rad = 12.0f32.min(pr.w / 2.0);
            (pr, Rect::new(pr.x, pr.y - rad, pr.w, pr.h + rad), rad, 0.0)
        } else {
            let pr = Rect::new(r.x, r.y, (r.x + r.w).min(bar.x + bar.w) - r.x, r.h);
            let rad = look.radius.min(pr.h / 2.0);
            (pr, Rect::new(pr.x - rad, pr.y, pr.w + rad, pr.h), rad, 270.0)
        };
        let k = if vert { pr.h / ext.h } else { pr.w / ext.w };
        c.clipped(pr, |c| c.gradient_angle(ext, rad, deg, &[(0.0, from), (k, to), (1.0, to)]));
    }
    let (cx, cy) = (r.cx(), r.cy());
    let pill = if vert { Rect::new(cx - len / 2.0, cy - 1.5, len, 3.0) } else { Rect::new(cx - 1.5, cy - len / 2.0, 3.0, len) };
    if on > 0.01 {
        c.shadow(pill, 1.5, 0.0, 12.0, pal.accent.alpha(0.7 * on));
    }
    c.fill(pill, 1.5, Rgba::white(0.26 + 0.36 * hov).mix(pal.accent, on));
}

/// Search as a field on a glass bar (`.dkfield`): a pill of 7 % white with a hairline ring (12 % and 22 % under the pointer;
/// on light glass 46 % and 62 % with a ring of 8 % black), the glyph in a 32 px circle of the accent, the word at 72 % and the
/// keys that open it as two chips at 56 %.
fn search_field(c: &mut Canvas<'_>, r: Rect, light: bool, hot: f32, pal: &Palette) {
    let (white, black) = (Rgba::pure_white, |a: f32| Rgba::new(0.0, 0.0, 0.0, a));
    let rad = r.h / 2.0;
    if light {
        c.fill(r, rad, white(0.46 + 0.16 * hot));
        c.ring(r, rad, 0.5, black(0.08));
    } else {
        c.fill(r, rad, white(0.07 + 0.05 * hot));
        c.ring(r, rad, 0.5, white(0.14 + 0.08 * hot));
    }
    let (cx, cy) = (r.x + 4.0 + 16.0, r.cy());
    c.circle(cx, cy, 16.0, pal.accent.alpha(if light { 0.2 } else { 0.24 }));
    let glyph = if light { pal.accent.mix(black(1.0), 0.38) } else { pal.accent.mix(white(1.0), 0.45) };
    c.icon(icons::SEARCH, (cx, cy), 16.0, 2.0, glyph, 0.0);
    // the chips from the right: 8 px of padding, 4 px between them
    let (font, mut x) = (Font::new(11.0, 500), r.x + r.w - 8.0);
    for key in ["Space", "Alt"] {
        let w = (c.measure(key, font).ceil() + 12.0).max(20.0);
        let chip = Rect::new(x - w, cy - 10.0, w, 20.0);
        c.ring(chip, 6.0, 0.5, if light { black(0.28 * 0.56) } else { white(0.3 * 0.56) });
        c.text(key, chip, font, pal.text.fade(0.56), Align::Center);
        x = chip.x - 4.0;
    }
    let word = t!("Поиск", "Search", ja: "検索", pt: "Pesquisar", zh: "搜索");
    let tx = r.x + 4.0 + 32.0 + 8.0;
    c.text_fit(word, Rect::new(tx, r.y, x - 4.0 - tx, r.h), Font::new(13.0, 400), pal.text.fade(0.72), Align::Start);
}

#[allow(clippy::too_many_arguments)]
fn button(c: &mut Canvas<'_>, it: &Item, lay: &Layout, v: &View, live: &Live, m: &Motion, pal: &Palette, dock: bool, vert: bool) {
    let (now, r) = (live.now, it.rect);
    let a = m.val(it.key, BG, now);
    if let Some(g) = v.glass.filter(|g| g.field && it.kind == Kind::Search && !vert) {
        return search_field(c, r, g.light(), (a / 0.1).min(1.0), pal);
    }
    let power = it.kind == Kind::Power;
    let hover = if it.kind == Kind::Qs { matches!(live.hot, WIFI_I | VOL_I | BAT_I) } else { live.hot == it.key };
    if a > 0.0 && !matches!(it.kind, Kind::Rec | Kind::Alarm) {
        // on light glass the pointer's fill is white, 40 % (`.bar.gl.glight .hv:hover`)
        if hover && !power && v.glass.is_some_and(|g| g.light()) {
            c.fill(r, 10.0, Rgba::pure_white((a * 4.0).min(0.4)));
        } else {
            let base = if power { RED_HOVER } else { Rgba::white(1.0) };
            c.fill(r, 10.0, base.alpha(a));
        }
    }
    let ink = if power && hover { RED_TEXT } else { pal.text };
    let (cx, cy) = (r.cx(), r.cy());
    match it.kind {
        Kind::Gear => c.icon(icons::GEAR, (cx, cy), 19.0, 1.8, ink, m.val(it.key, TURN, now)),
        Kind::Search => c.icon(icons::SEARCH, (cx, cy), 19.0, 1.9, ink, 0.0),
        Kind::TaskView => c.icon(icons::TASK_VIEW, (cx, cy), 19.0, 1.9, ink, 0.0),
        Kind::Trash => c.hicon(crate::wicon(crate::bin_icon()), Rect::new(cx - 11.0, cy - 11.0, 22.0, 22.0), 1.0),
        Kind::Start => {
            let k = {
                let t = m.val(it.key, SQ, now);
                if t == 0.0 { 1.0 } else { t }
            };
            c.transformed(cx, cy, k, 0.0, 0.0, |c| {
                let u = 20.0 / 24.0;
                for (x, y) in icons::START_SQUARES {
                    let (sx, sy) = (cx - 10.0 + x * u, cy - 10.0 + y * u);
                    c.fill(Rect::new(sx, sy, icons::START_SQUARE * u, icons::START_SQUARE * u), icons::START_RADIUS * u, pal.accent.accent_text());
                }
            });
        }
        Kind::Chevron => {
            c.icon(icons::CHEVRON, (cx, cy), 15.0, 2.2, ink, m.val(it.key, TURN, now));
            if v.chevron_dot && it.key == TAPP {
                c.fill(Rect::new(cx + 5.0, cy - 11.0, 7.0, 7.0), 3.5, BADGE_RED);
            }
        }
        Kind::Tray => {
            if let Some(&i) = v.tray.get(it.idx) {
                if v.tray2 && !v.full {
                    tray2_icon(c, r, i, (v.blink.get(it.idx).copied().unwrap_or(false), v.tray_px + 1.0), pal, now);
                } else {
                    c.hicon(i, Rect::new(cx - v.tray_px / 2.0, cy - v.tray_px / 2.0, v.tray_px, v.tray_px), 1.0);
                }
                if v.tray_dot.get(it.idx) == Some(&true) {
                    let p = Rect::new(cx + v.tray_px / 2.0 - 5.0, cy - v.tray_px / 2.0 - 3.0, 8.0, 8.0);
                    c.fill(p.inset(-1.5), 5.5, pal.bg.alpha(1.0));
                    c.fill(p, 4.0, BADGE_RED);
                }
            }
        }
        Kind::Lang => {
            let t = m.val(LANG, LANG_IN, now);
            let off = (1.0 - t) * 16.0;
            c.clipped(r, |c| {
                let font = if vert { FONT_LANG_V } else { FONT_LANG };
                c.text(&v.lang, Rect::new(r.x, r.y + off, r.w, r.h), font, ink.fade(t), Align::Center);
            });
        }
        Kind::DevBat => dev_bat(c, r, v, ink, vert),
        Kind::Qs => qs(c, &lay.qs, v, ink, now),
        Kind::Restart => c.icon(icons::RESTART, (cx, cy), 18.0, 1.9, ink, 0.0),
        Kind::Hibernate => c.icon(icons::HIBERNATE, (cx, cy), 18.0, 1.9, ink, 0.0),
        Kind::Power => c.icon(icons::POWER, (cx, cy), 18.0, 1.9, ink, 0.0),
        Kind::Clock => clock(c, r, v, pal, dock, vert, (m, now)),
        Kind::Rec => rec_button(c, r, v, a, vert, now),
        Kind::Alarm => alarm_pill(c, r, v, (a, live.alarm), pal, vert, now),
        Kind::App | Kind::More | Kind::ShowDesk | Kind::Mon => {}
    }
}

/// The alarms pill (`alpill`): radius 16; lit (`rgba(ink,.12)`) while its panel is open, an accent wash (16 %) while a timer runs
/// or something rings; the glyph and the text in the accent then, in `--t1` for the next alarm, `--t3` otherwise. Ringing, it
/// pulses (`alPulse`, opacity .55 at the middle of .9 s).
fn alarm_pill(c: &mut Canvas<'_>, r: Rect, v: &View, (hover, open): (f32, bool), pal: &Palette, vert: bool, now: u64) {
    let Some(p) = &v.alarm else { return };
    let hot = matches!(p.state, PillState::Run | PillState::Ring);
    let k = if p.state == PillState::Ring { breathe(now, 900, 0.55) } else { 1.0 };
    let ink = match p.state {
        PillState::Run | PillState::Ring => pal.accent.accent_text(),
        PillState::Next => pal.text,
        _ if v.glass.is_some() => pal.dim,
        _ => T3,
    };
    c.faded(k, |c| {
        if open {
            c.fill(r, 16.0, Rgba::white(0.12));
        } else if hot {
            c.fill(r, 16.0, pal.accent.alpha(0.16));
        }
        if hover > 0.0 {
            c.fill(r, 16.0, Rgba::white(hover));
        }
        let glyph = if p.timer { icons::TIMER } else { icons::ALARM };
        if vert || p.text.is_empty() {
            c.icon(glyph, (r.cx(), r.cy()), 18.0, 1.9, ink, 0.0); // the size of the tray icons beside it
        } else {
            c.icon(glyph, (r.x + 9.0 + 9.0, r.cy()), 18.0, 1.9, ink, 0.0);
            c.text(&p.text, Rect::new(r.x + 9.0 + 18.0 + 6.0, r.y, r.w, r.h), FONT_PILL, ink, Align::Start);
        }
    });
}

/// The recording button: `rgba(229,72,77,.16)`, the time in `#ff9a9e`, a dot that pulses (`recPulse`, 1.3 s).
fn rec_button(c: &mut Canvas<'_>, r: Rect, v: &View, hover: f32, vert: bool, now: u64) {
    let Some(t) = &v.rec else { return };
    c.fill(r, 15.0, Rgba::css(229, 72, 77, 0.16));
    if hover > 0.0 {
        c.fill(r, 15.0, Rgba::white(hover));
    }
    let ph = (now % 1300) as f32 / 1300.0;
    let e = CubicBezier::new(0.42, 0.0, 0.58, 1.0).ease(1.0 - (2.0 * ph - 1.0).abs());
    let d = 8.0 * (1.0 - 0.18 * e);
    let red = Rgba::css(229, 72, 77, 1.0).fade(1.0 - 0.55 * e);
    let ink = Rgba::css(255, 154, 158, 1.0);
    if vert {
        c.text(t, r, FONT_REC, ink, Align::Center);
        c.fill(Rect::new(r.cx() - d / 2.0, r.y + 4.0 - d / 2.0, d, d), d / 2.0, red);
    } else {
        c.fill(Rect::new(r.x + 9.0 + 4.0 - d / 2.0, r.cy() - d / 2.0, d, d), d / 2.0, red);
        c.text(t, Rect::new(r.x + 9.0 + 8.0 + 7.0, r.y, r.w, r.h), FONT_REC, ink, Align::Start);
    }
}

/// The charge of the devices: the icon of each and its percent, a low one in red (darker on light glass).
fn dev_bat(c: &mut Canvas<'_>, r: Rect, v: &View, ink: Rgba, vert: bool) {
    let low = if v.glass.is_some_and(|g| g.light()) { Rgba::hex(0xb3202a) } else { crate::ui::devs::LOW };
    let (mut x, mut y) = (r.x + 10.0, r.y + 8.0);
    for d in &v.devs {
        let (ink, text) = (if d.low() { low } else { ink }, dev_pct(d));
        if vert {
            c.icon(d.kind.icon(), (r.cx(), y + 9.0), 18.0, 1.8, ink, 0.0);
            c.text(&text, Rect::new(r.x, y + 20.0, r.w, 13.0), FONT_DEV_V, ink, Align::Center);
            y += DEV_V + 8.0;
        } else {
            c.icon(d.kind.icon(), (x + 9.0, r.cy()), 18.0, 1.8, ink, 0.0);
            let w = c.measure(&text, FONT_DEV).ceil();
            c.text(&text, Rect::new(x + 23.0, r.y, w + 1.0, r.h), FONT_DEV, ink, Align::Start);
            x += 23.0 + w + 12.0;
        }
    }
}

fn qs(c: &mut Canvas<'_>, centres: &[(i32, f32, f32)], v: &View, ink: Rgba, now: u64) {
    let at = |k: usize| centres.get(k).map(|q| (q.1, q.2));
    let (Some(w), Some(vol)) = (at(0), at(1)) else { return };
    let bat = at(2);
    // network
    let dim = ink.alpha(0.35);
    match v.net {
        Net::Wifi(q) | Net::NoInternet(q) => {
            let lit = if q >= 67 { 3 } else if q >= 34 { 2 } else { 1 };
            for (i, d) in [icons::WIFI_ARC_1, icons::WIFI_ARC_2, icons::WIFI_ARC_3].into_iter().enumerate() {
                c.icon(d, w, 18.0, 1.9, if i < lit { ink } else { dim }, 0.0);
            }
            c.icon(icons::WIFI_DOT, w, 18.0, 1.9, ink, 0.0);
            if matches!(v.net, Net::NoInternet(_)) {
                c.icon(icons::WIFI_WARN, w, 18.0, 1.9, WARN, 0.0);
            }
        }
        Net::Cable => c.icon(icons::CABLE, w, 18.0, 1.9, ink, 0.0),
        Net::Offline => {
            for d in [icons::WIFI_ARC_1, icons::WIFI_ARC_2, icons::WIFI_ARC_3] {
                c.icon(d, w, 18.0, 1.9, dim, 0.0);
            }
            c.icon(icons::WIFI_OFF, w, 18.0, 1.9, ink, 0.0);
        }
    }
    // volume
    let (level, muted) = v.vol;
    let tone = if muted { BAD } else { ink };
    c.icon(icons::SPEAKER, vol, 18.0, 1.9, tone, 0.0);
    if muted || level == 0 {
        c.icon(icons::VOLUME_MUTED, vol, 18.0, 1.9, tone, 0.0);
    } else {
        c.icon(icons::VOLUME_1, vol, 18.0, 1.9, ink, 0.0);
        if level >= 34 {
            c.icon(icons::VOLUME_2, vol, 18.0, 1.9, ink, 0.0);
        }
    }
    // battery: the outline, then the charge inside it (24-grid x 4.3..15.7, y 9.75..14.25 at 18/24 scale)
    if let (Some((pct, ac)), Some(b)) = (v.battery, bat) {
        let col = if ac { GOOD } else if pct <= 15 { BAD } else { ink };
        c.icon(icons::BATTERY, b, 18.0, 1.9, col, 0.0);
        let k = 18.0 / 24.0;
        let (x, y, w, h) = (b.0 + (4.3 - 12.0) * k, b.1 + (9.75 - 12.0) * k, 11.4 * k, 4.5 * k);
        if let Some(n) = charge_of(v, now) {
            // charging: the bars come one by one, as on an old phone
            let (bars, gap) = (CHARGE_BARS as f32, 0.75);
            let bw = (w - gap * (bars - 1.0)) / bars;
            for i in 0..n {
                c.fill(Rect::new(x + (bw + gap) * i as f32, y, bw, h), 0.4, col);
            }
        } else {
            c.fill(Rect::new(x, y, (w * pct.clamp(0, 100) as f32 / 100.0).max(1.0), h), 0.8, col);
        }
    }
}

fn clock(c: &mut Canvas<'_>, r: Rect, v: &View, pal: &Palette, dock: bool, vert: bool, (m, now): (&Motion, u64)) {
    let extra = m.val(CLOCK, EXTRA, now);
    if vert {
        // two stacked numbers, hours over minutes
        let digits: Vec<&str> = v.time.split(|ch: char| !ch.is_ascii_digit()).filter(|s| !s.is_empty()).collect();
        let (hh, mm) = (digits.first().copied().unwrap_or(&v.time), digits.get(1).copied().unwrap_or(""));
        let top = r.cy() - 16.0;
        c.text(hh, Rect::new(r.x, top, r.w, 16.0), FONT_STACK, pal.text, Align::Center);
        c.text(mm, Rect::new(r.x, top + 16.0, r.w, 16.0), FONT_STACK, pal.dim, Align::Center);
        badge(c, Rect::new(r.x + r.w - 3.0 - 16.0, r.y + 3.0, 16.0, 16.0), v, pal, m.val(CLOCK, BADGE, now));
        return;
    }
    let inner = Rect::new(r.x + 10.0, r.y, r.w - 20.0 - extra, r.h);
    if dock {
        c.text(&v.time, inner, FONT_TIME_DOCK, pal.text, Align::End); // the date is hidden in the dock
    } else if v.size == style::TINY {
        // the very small bar: the date beside the time (`.tiny .clk`)
        let dw = c.measure(&v.date, FONT_DATE);
        c.text(&v.date, inner, FONT_DATE, pal.dim, Align::End);
        c.text(&v.time, Rect::new(inner.x, inner.y, inner.w - dw - 8.0, inner.h), FONT_TIME, pal.text, Align::End);
    } else {
        let top = r.cy() - 15.5;
        c.text(&v.time, Rect::new(inner.x, top, inner.w, 15.6), FONT_TIME, pal.text, Align::End);
        c.text(&v.date, Rect::new(inner.x, top + 16.6, inner.w, 14.4), FONT_DATE, pal.dim, Align::End);
    }
    badge(c, Rect::new(r.x + r.w - 8.0 - 18.0, r.cy() - 9.0, 18.0, 18.0), v, pal, m.val(CLOCK, BADGE, now));
}

/// The count of unread notifications (`.ncbadge`: the accent, 11 px bold, `badgeIn` pops it in), or the moon of Do not disturb.
/// `at` is the 18 px square at the clock's right edge; `t` how far `badgeIn` has run, 0..1.
fn badge(c: &mut Canvas<'_>, at: Rect, v: &View, pal: &Palette, t: f32) {
    if v.dnd {
        c.fill(at, at.w / 2.0, Rgba::white(0.1));
        c.glyph(icons::MOON, (at.cx(), at.cy()), 9.0 * at.w / 18.0, Rgba::css(201, 205, 216, 1.0));
    } else if v.unread > 0 {
        let label = if v.unread > 9 { "9+".to_string() } else { v.unread.to_string() };
        let font = Font::new(11.0 * at.w / 18.0, 700);
        let w = (c.measure(&label, font).ceil() + 10.0).max(at.w);
        // `badgeIn`: 0 -> 1.25 over the first 60 %, back to 1 over the rest, each leg with the spring curve
        let k = if t < 0.6 { SPRING.ease(t / 0.6) * 1.25 } else { 1.25 - 0.25 * SPRING.ease((t - 0.6) / 0.4) };
        let r = Rect::new(at.x + at.w - w, at.y, w, at.h);
        c.transformed(r.cx(), r.cy(), k, 0.0, 0.0, |c| {
            c.fill(r, r.h / 2.0, pal.accent.accent_fill());
            c.text(&label, r, font, Rgba::pair(0x0b1220, 0xffffff), Align::Center); // `aF` and `onA`
        });
    }
}

/// The side of an app icon, in dips: the size chosen in the "App icons" row, or with Auto (0) the design's 30 (the dock's 40).
/// Among the smaller buttons of a bar that is too full (`small`, the design's `.dks`) it is 26 at most, the dock's 32.
pub(super) fn icon_size(choice: u8, dock: bool, small: bool) -> f32 {
    let own = match choice {
        0 if dock => 40.0,
        0 => 30.0,
        px => f32::from(px),
    };
    if small { own.min(if dock { 32.0 } else { 26.0 }) } else { own }
}

/// "+N" (`.ovb`, `.ovt`): a chip with the number of app buttons that did not fit, where the next icon would stand: 30 high
/// with corners of 9 and 12 px type, the dock's 36 / 11 / 13 (32 / 10 / 12 among its smaller buttons); at least as wide, 4 px
/// beside the number. 8 % of the ink with a ring of 8 %, 14 % under the pointer and while its popup is open, the number then
/// in the text's colour. Under it the dot of a running app (`.xdot`: 4 px, half the ink) when any of the hidden ones runs.
/// One that asks for attention shows here as it would on its own button: the red dot at the chip's corner, or the accent over
/// the chip (the design has no look for it).
#[allow(clippy::too_many_arguments)]
fn more(c: &mut Canvas<'_>, it: &Item, lay: &Layout, v: &View, m: &Motion, now: u64, pal: &Palette, dock: bool) {
    let (r, on) = (it.rect, m.val(it.key, BG, now));
    let (side, rad, font) = match (dock, lay.small) {
        (false, _) => (30.0, 9.0, Font::new(12.0, 600).tabular()),
        (true, false) => (36.0, 11.0, Font::new(13.0, 600).tabular()),
        (true, true) => (32.0, 10.0, Font::new(12.0, 600).tabular()),
    };
    let label = format!("+{}", lay.hidden);
    let w = (c.measure(&label, font).ceil() + 8.0).max(side);
    let chip = Rect::new(r.cx() - w / 2.0, r.y + (r.h - if dock { 6.0 } else { 4.0 } - side) / 2.0, w, side);
    let (running, flash) = behind_more(v, lay.hidden);
    // on glass the chip is white (10 %, on light glass 46 %) with a hairline ring, its number in the bar's ink, and it does not
    // change under the pointer (`.bar.gl .ovt`)
    let (fill, ring, ink) = match v.glass {
        None => (Rgba::white(0.08 + 0.06 * on), (1.0, Rgba::white(0.08)), pal.dim.mix(pal.text, on)),
        Some(g) if g.light() => (Rgba::pure_white(0.46), (0.5, Rgba::new(0.0, 0.0, 0.0, 0.08)), pal.text),
        Some(_) => (Rgba::pure_white(0.1), (0.5, Rgba::pure_white(0.16)), pal.text),
    };
    c.fill(chip, rad, fill);
    if flash && !style::ATTENTION_DOT.get() {
        c.fill(chip, rad, pal.accent.alpha(0.4));
    }
    c.ring(chip, rad, ring.0, ring.1);
    c.text(&label, chip, font, ink, Align::Center);
    if running {
        c.fill(Rect::new(r.cx() - 2.0, r.y + r.h - 5.0, 4.0, 4.0), 2.0, if v.glass.is_some() { pal.text.fade(0.6) } else { Rgba::white(0.5) });
    }
    if flash && style::ATTENTION_DOT.get() {
        let p = Rect::new(chip.x + chip.w - 7.0, chip.y - 3.0, 10.0, 10.0);
        c.fill(p.inset(-2.0), 7.0, pal.bg.alpha(1.0));
        c.fill(p, 5.0, BADGE_RED);
    }
}

/// What sits on the icon of an app that has no button on the bar (a cell of the "+N" popup): the same badges as on a button.
pub fn cell_badges(c: &mut Canvas<'_>, cell: Rect, icon: Rect, a: &AppView) {
    badges(c, cell, icon, a, a.flash && style::ATTENTION_DOT.get(), &Palette::now());
}

#[allow(clippy::too_many_arguments)]
fn app(c: &mut Canvas<'_>, it: &Item, a: &AppView, m: &Motion, now: u64, pal: &Palette, dock: bool, vert: bool, left: bool, (icon, small, glass, tiny): (u8, bool, Option<Glass>, bool)) {
    let r = it.rect;
    let bg = m.val(it.key, BG, now);
    if bg > 0.0 {
        c.fill(r, 10.0, Rgba::white(bg));
    }
    // asking for attention: the accent over the whole button, or (the default) a red dot on the icon, drawn with the badges
    let dot = a.flash && style::ATTENTION_DOT.get();
    if a.flash && !dot {
        c.fill(r, 10.0, pal.accent.alpha(0.4));
    }
    // the hover plate grows out of the middle (glass has none: `.bar.gl .app::before{opacity:0}`)
    let (plate, pk) = (m.val(it.key, PLATE, now), m.val(it.key, PLATE_K, now));
    if plate > 0.0 && glass.is_none() {
        let base = if vert {
            r
        } else if dock {
            Rect::new(r.x + 2.0, r.y + 3.0, r.w - 4.0, r.h - 7.0)
        } else {
            r.inset(1.0)
        };
        let p = base.scale(pk);
        c.fill(p, 12.0 * pk, Rgba::white(if vert { 0.09 } else { 0.1 } * plate));
    }
    // the icon: 30 px (dock 40) or the size the settings ask for, centred above the indicator strip
    // (the glass dock's own: 32, 40, 46 or 52, and 32 at most among the smaller buttons)
    let size = match glass {
        Some(g) if dock => if small { g.dock_app().2.min(32.0) } else { g.dock_app().2 },
        // a very small bar (its buttons are 32 high, the dock's 38): 22 px icons, the dock's 26; a chosen size up to that room
        _ if tiny => if icon == 0 { if dock { 26.0 } else { 22.0 } } else { f32::from(icon).min(if dock { 30.0 } else { 22.0 }) },
        _ => icon_size(icon, dock, small),
    };
    let pad_b = if vert { 0.0 } else if dock { 6.0 } else { 4.0 };
    let (cx, cy) = (r.cx(), r.y + (r.h - pad_b) / 2.0);
    let (ty, zoom, drop) = (m.val(it.key, LIFT, now), m.val(it.key, ZOOM, now), m.val(it.key, DROP, now));
    let zoom = if zoom == 0.0 { 1.0 } else { zoom };
    let box_ = Rect::new(cx - size / 2.0, cy - size / 2.0, size, size);
    // on glass the icon grows from its foot (`transform-origin: 50% 100%`)
    c.transformed(cx, if glass.is_some() { box_.y + size } else { cy }, zoom, 0.0, ty, |c| {
        if a.icon.is_invalid() {
            c.fill(box_.inset(size * 0.08), size * 0.22, a.color.alpha(0.9));
        } else {
            if glass.is_some() {
                // on glass every icon casts a small shadow, always (`drop-shadow(0 2px 4px rgba(0,0,0,.24))`)
                c.icon_shadow(a.icon, box_, 2.0, 4.0, Rgba::new(0.0, 0.0, 0.0, 0.24));
            } else if drop > 0.0 {
                c.faded(drop, |c| c.icon_shadow(a.icon, box_, 4.0, 6.0, Rgba::new(0.0, 0.0, 0.0, 0.35)));
            }
            c.hicon(a.icon, box_, 1.0);
        }
    });
    badges(c, r, box_, a, dot, pal);
    indicators(c, r, a, vert, left);
}

/// The red of the badges (`#e5484d`).
const BADGE_RED: Rgba = Rgba::hex(0xe5484d);

/// What sits on the icon, one at a time: the app's own overlay at the lower right (3/5 of the icon), else Discord's unread count
/// as a red pill at the upper right (15 high, white 10 px bold, "99+" past 99), else the red attention dot (10 px). The pill and
/// the dot wear a 2 px ring of the bar's colour, so they stand apart from the icon. `icon` is the icon's box in the button `r`.
fn badges(c: &mut Canvas<'_>, r: Rect, icon: Rect, a: &AppView, dot: bool, pal: &Palette) {
    let ring = pal.bg.alpha(1.0);
    if !a.overlay.is_invalid() {
        let d = (icon.w * 0.6).round();
        c.hicon(a.overlay, Rect::new(icon.x + icon.w - d + 2.0, icon.y + icon.h - d + 2.0, d, d), 1.0);
    } else if a.count > 0 && style::DISCORD_COUNT.get() {
        let label = if a.count > 99 { "99+".to_string() } else { a.count.to_string() };
        let font = Font::new(10.0, 700);
        let w = (c.measure(&label, font).ceil() + 8.0).max(15.0);
        let right = (icon.x + icon.w + 5.0).min(r.x + r.w - 1.0);
        let p = Rect::new(right - w, (icon.y - 3.0).max(r.y + 1.0), w, 15.0);
        c.fill(p.inset(-2.0), 9.5, ring);
        c.fill(p, 7.5, BADGE_RED);
        c.text(&label, p, font, Rgba::pure_white(1.0), Align::Center);
    } else if dot {
        let right = (icon.x + icon.w + 2.0).min(r.x + r.w - 4.0);
        let p = Rect::new(right - 10.0, (icon.y - 1.0).max(r.y + 3.0), 10.0, 10.0);
        c.fill(p.inset(-2.0), 7.0, ring);
        c.fill(p, 5.0, BADGE_RED);
    }
}

/// Window indicators in the style the settings ask for: up to three pills, the first one a dash when the app has the focus;
/// round dots only; or none. In the app's colour, or the one chosen for it in its jump list.
fn indicators(c: &mut Canvas<'_>, r: Rect, a: &AppView, vert: bool, left: bool) {
    let n = a.wins.min(3);
    let mark = style::mark();
    if n == 0 || mark == style::Mark::None {
        return;
    }
    let (rad, gap) = (1.75, 2.5);
    let dash = mark == style::Mark::Pill && a.active;
    let ws: Vec<f32> = (0..n).map(|i| if i == 0 && dash { 8.0 } else { rad * 2.0 }).collect();
    let total = ws.iter().sum::<f32>() + gap * (n - 1) as f32;
    let mut pos = -total / 2.0;
    // on paper the indicator is the app's colour darkened (`color-mix(in oklab, c 62%, #3a3f4c)`), so it still reads
    let own = a.mark.unwrap_or(a.color);
    let base = if winrust_common::style::light() {
        let [r, g, b] = winrust_common::style::mix_oklab([own.r, own.g, own.b], [58.0 / 255.0, 63.0 / 255.0, 76.0 / 255.0], 0.38);
        Rgba::new(r, g, b, own.a)
    } else {
        own
    };
    for (i, w) in ws.iter().enumerate() {
        let col = base.fade(if i == 0 { 1.0 } else { 0.35 });
        let pill = if vert {
            // on the edge facing the screen border, running along the bar
            let x = if left { r.x + 4.0 } else { r.x + r.w - 4.0 };
            Rect::new(x - rad, r.cy() + pos, rad * 2.0, *w)
        } else {
            Rect::new(r.cx() + pos, r.y + r.h - 5.75, *w, rad * 2.0)
        };
        c.fill(pill, rad, col);
        pos += w + gap;
    }
}
