//! A picture pinned on top of the windows (`shpin`): where it is, how it is resized, and its painting. `snip/pin.rs` is its window.
use super::*;
use crate::ui::gfx::Sample;

/// The room round the picture in its window, DIPs: the accent ring and the corner grips, which also take the pointer.
pub const PIN_ROOM: f32 = 8.0;
/// A pinned picture is never made smaller than this (a smaller one stays as it is), DIPs.
const PIN_MIN: f32 = 64.0;
/// How far inside the picture its edges are still caught, DIPs.
const EDGE: f32 = 4.0;

const F_CHIP: Font = Font::new(11.5, 500).tabular();

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinned {
    /// The picture's size as it was taken, and where it is on the desktop now (pixels).
    size: (i32, i32),
    pub at: IRect,
    pub mon: Mon,
}

impl Pinned {
    /// Pinned where it was taken from.
    #[must_use]
    pub const fn new(at: IRect, mon: Mon) -> Self {
        Self { size: (at.w(), at.h()), at, mon }
    }

    /// How big it shows: 1 is pixel for pixel.
    #[must_use]
    pub fn zoom(&self) -> f32 {
        self.at.w() as f32 / self.size.0 as f32
    }

    /// The size at `zoom`, kept between 64 DIPs (or the picture's own size) and the monitor (or, again, its own size).
    fn sized(&self, zoom: f32) -> (i32, i32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let least = (PIN_MIN * self.mon.scale / w.min(h)).min(1.0);
        let most = (self.mon.rect.w() as f32 / w).min(self.mon.rect.h() as f32 / h).max(1.0);
        let z = zoom.clamp(least, most);
        ((w * z).round() as i32, (h * z).round() as i32)
    }

    /// The wheel over the point `p`: 10 % of the picture's own size a notch, and what is under the pointer stays there.
    pub fn wheel(&mut self, notches: f32, p: (i32, i32)) {
        // whole tenths, so that 100 % is met again on the way back
        let (w, h) = self.sized(((self.zoom() * 10.0).round() + notches) / 10.0);
        let keep = |p: i32, from: i32, old: i32, new: i32| p - ((p - from) as f32 / old as f32 * new as f32).round() as i32;
        let (l, t) = (keep(p.0, self.at.l, self.at.w(), w), keep(p.1, self.at.t, self.at.h(), h));
        self.at = IRect::new(l, t, l + w, t + h);
    }

    /// What of it is under a point: an edge or a corner (it resizes), or the picture (it moves).
    #[must_use]
    pub fn grip_at(&self, p: (i32, i32)) -> Option<Grip> {
        let k = self.mon.scale;
        if !self.at.grown((PIN_ROOM * k).round() as i32).contains(p) {
            return None;
        }
        // a corner reaches further along the sides than they are wide: it is easier to catch
        let (e, c) = ((EDGE * k) as i32, (12.0 * k) as i32);
        let near = |v: i32, lo: i32, hi: i32, d: i32| if v < lo + d { -1 } else if v >= hi - d { 1 } else { 0 };
        let (x, y) = (near(p.0, self.at.l, self.at.r, e), near(p.1, self.at.t, self.at.b, e));
        let (cx, cy) = (near(p.0, self.at.l, self.at.r, c), near(p.1, self.at.t, self.at.b, c));
        let (x, y) = if x != 0 || y != 0 { (cx, cy) } else { (0, 0) };
        Some(match (x, y) {
            (-1, -1) => Grip::Nw,
            (1, -1) => Grip::Ne,
            (-1, 1) => Grip::Sw,
            (1, 1) => Grip::Se,
            (-1, _) => Grip::W,
            (1, _) => Grip::E,
            (_, -1) => Grip::N,
            (_, 1) => Grip::S,
            _ => Grip::Move,
        })
    }

    /// Dragged by `d` at `grip` from where it was, `orig`: moved, or resized with its proportions; the side across stays.
    pub fn drag(&mut self, orig: IRect, grip: Grip, d: (i32, i32)) {
        if grip == Grip::Move {
            self.at = IRect::new(orig.l + d.0, orig.t + d.1, orig.r + d.0, orig.b + d.1);
            return;
        }
        let (west, north) = (matches!(grip, Grip::Nw | Grip::W | Grip::Sw), matches!(grip, Grip::Nw | Grip::N | Grip::Ne));
        let by_w = (orig.w() + if west { -d.0 } else { d.0 }) as f32 / self.size.0 as f32;
        let by_h = (orig.h() + if north { -d.1 } else { d.1 }) as f32 / self.size.1 as f32;
        let (w, h) = self.sized(match grip {
            Grip::E | Grip::W => by_w,
            Grip::N | Grip::S => by_h,
            _ => by_w.max(by_h),
        });
        let (l, t) = (if west { orig.r - w } else { orig.l }, if north { orig.b - h } else { orig.t });
        self.at = IRect::new(l, t, l + w, t + h);
    }

    /// The size and the close button in the corner, relative to the picture (DIPs): the whole chip and its button. A picture too
    /// small for the chip has the button alone.
    pub fn chip(&self, measure: &mut dyn FnMut(&str, Font) -> f32) -> (Rect, Rect) {
        let w = self.at.w() as f32 / self.mon.scale;
        let full = 10.0 + measure(&self.percent(), F_CHIP).ceil() + 8.0 + 20.0 + 4.0;
        let cw = if full + 16.0 <= w { full } else { 28.0 };
        let r = Rect::new(w - 8.0 - cw, 8.0, cw, 28.0);
        (r, Rect::new(r.x + cw - 24.0, r.y + 4.0, 20.0, 20.0))
    }

    fn percent(&self) -> String {
        format!("{}%", (self.zoom() * 100.0).round())
    }
}

/// The name of a pinned picture's window (what a screen reader says when it takes the focus).
pub fn pinned_title() -> &'static str {
    t!("Закреплённый снимок", "Pinned snapshot", ja: "固定したスクリーンショット", pt: "Captura fixada", zh: "固定的截图")
}

/// The picture in its window (the canvas is `PIN_ROOM` larger on every side): the accent ring, and under the pointer (`hover` 0..1)
/// the size, the close button (`hot` 0..1) and the grips.
pub fn paint_pinned(c: &mut Canvas<'_>, p: &Pinned, pic: Option<&Picture>, hover: f32, hot: f32) {
    let k = p.mon.scale;
    let room = (PIN_ROOM * k).round() / k;
    let r = Rect::new(room, room, p.at.w() as f32 / k, p.at.h() as f32 / k);
    c.ring(r.inset(-2.0), 6.0, 2.0, accent());
    c.masked(r, 4.0, crate::ui::gfx::Xf { cx: 0.0, cy: 0.0, k: 1.0, dx: 0.0, dy: 0.0 }, |c| match pic {
        Some(pic) if p.at.w() == p.size.0 => c.picture(pic, r.x, r.y),
        Some(pic) => c.picture_in(pic, r, 0.0, 1.0, if p.zoom() < 1.0 { Sample::Smooth } else { Sample::Linear }),
        None => c.fill(r, 0.0, Rgba::new(0.05, 0.05, 0.07, 1.0)),
    });
    let (chip, close) = p.chip(&mut |s, f| c.measure(s, f));
    let ink = plain(0xf1f2f5);
    c.faded(hover, |c| {
        let (chip, close) = (chip.shift(r.x, r.y), close.shift(r.x, r.y));
        c.fill(chip, 8.0, Rgba::new(12.0 / 255.0, 13.0 / 255.0, 18.0 / 255.0, 0.78));
        if chip.w > 28.0 {
            c.text(&p.percent(), Rect::new(chip.x + 10.0, chip.y, chip.w - 42.0 + 4.0, chip.h), F_CHIP, ink, Align::Start);
        }
        c.fill(close, 6.0, Rgba::pure_white(0.12 + 0.12 * hot));
        c.icon(I_X, (close.cx(), close.cy()), 11.0, 2.6, ink, 0.0);
        for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
            let g = Rect::new(x - 5.0, y - 5.0, 10.0, 10.0);
            c.fill(g.inset(-1.5), 4.0, accent());
            c.fill(g, 3.0, Rgba::pure_white(1.0));
        }
    });
}