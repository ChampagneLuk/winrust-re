//! Marking up the selection: the four tools of the action bar, the marks on the frozen picture, and the picture that leaves the
//! tool. A hidden part ("Blur") is made of averages alone ([`Cells`]): what is saved, copied, uploaded and pinned has them in place
//! of the pixels, so there is nothing under it to bring back.
use super::*;
use crate::ui::gfx::{Gfx, Sample, Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Pen,
    Box,
    Arrow,
    Blur,
}

pub const TOOLS: [Tool; 4] = [Tool::Pen, Tool::Box, Tool::Arrow, Tool::Blur];
/// The colours (`0xRRGGBB`, the same on both themes: they are drawn on a picture) and the line widths (DIPs) of the popover.
pub const INKS: [u32; 4] = [0xff453a, 0xffd60a, 0x4c9bff, 0xffffff];
pub const WIDTHS: [u8; 3] = [2, 4, 7];

/// A hidden part is averaged over squares of this many DIPs (and at least as many pixels).
const CELL: f32 = 12.0;

/// A colour that no theme changes.
pub(super) const fn plain(rgb: u32) -> Rgba {
    Rgba::pair(rgb, rgb)
}

/// What is left of a hidden part: the mean colour of every square, spread over its neighbours and rounded to 32 steps, so that
/// neither the letters nor their exact mean can be read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    pub r: IRect,
    /// The side of a square and the width of the lines between them, pixels.
    step: i32,
    line: i32,
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Cells {
    /// The squares of `r` on the picture `px` of the monitor `mon`, `k` pixels to a DIP. `None`: nothing of `r` is on it.
    #[must_use]
    pub fn of(px: &[u32], mon: IRect, r: IRect, k: f32) -> Option<Self> {
        let r = r.intersect(mon)?;
        let step = ((CELL * k).round() as i32).max(CELL as i32);
        let (w, h) = ((r.w() + step - 1) / step, (r.h() + step - 1) / step);
        let mut mean = Vec::with_capacity((w * h) as usize);
        for cy in 0..h {
            for cx in 0..w {
                let (x0, y0) = (r.l + cx * step, r.t + cy * step);
                let (x1, y1) = ((x0 + step).min(r.r), (y0 + step).min(r.b));
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for y in y0..y1 {
                    let row = (y - mon.t) as usize * mon.w() as usize;
                    for &p in px.get(row + (x0 - mon.l) as usize..row + (x1 - mon.l) as usize).unwrap_or(&[]) {
                        sum = [sum[0] + ((p >> 16) & 255), sum[1] + ((p >> 8) & 255), sum[2] + (p & 255)];
                        n += 1;
                    }
                }
                mean.push(sum.map(|s| s / n.max(1)));
            }
        }
        let px = (0..w * h)
            .map(|i| {
                let (cx, cy) = (i % w, i / w);
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for y in (cy - 1).max(0)..(cy + 2).min(h) {
                    for x in (cx - 1).max(0)..(cx + 2).min(w) {
                        let m = mean[(y * w + x) as usize];
                        sum = [sum[0] + m[0], sum[1] + m[1], sum[2] + m[2]];
                        n += 1;
                    }
                }
                sum.iter().fold(0xff, |p, s| p << 8 | ((s / n) & 0xf8) | 4)
            })
            .collect();
        Some(Self { r, step, line: (k.round() as i32).max(1), w, h, px })
    }

    /// The pixel at a point of the desktop inside `r`: between the middles of the four squares around it, with the faint lines.
    #[must_use]
    pub fn at(&self, x: i32, y: i32) -> u32 {
        let (dx, dy) = (x - self.r.l, y - self.r.t);
        let axis = |d: i32, n: i32| {
            let f = ((d as f32 + 0.5) / self.step as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (f as i32, (f as i32 + 1).min(n - 1), f.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (axis(dx, self.w), axis(dy, self.h));
        let c = |x: i32, y: i32, s: u32| ((self.px[(y * self.w + x) as usize] >> s) & 255) as f32;
        // where two lines cross they add up, as they do on the screen
        let lit = 1.0 - (1.0 - LINE_A).powi(i32::from(dx % self.step < self.line) + i32::from(dy % self.step < self.line));
        [16, 8, 0].into_iter().fold(0xff00_0000, |p, s| {
            let v = anim::lerp(anim::lerp(c(x0, y0, s), c(x1, y0, s), fx), anim::lerp(c(x0, y1, s), c(x1, y1, s), fx), fy);
            p | (anim::lerp(v, 255.0, lit).round() as u32) << s
        })
    }

    /// The same on the screen: `org` is the canvas's corner on the desktop.
    fn paint(&self, c: &mut Canvas<'_>, org: (i32, i32), k: f32) {
        let r = at_rect(self.r, org, k);
        let Some(p) = c.pixels(&self.px, self.w, self.h) else { return };
        let (step, line) = (self.step as f32 / k, self.line as f32 / k);
        c.clipped(r, |c| {
            c.picture_in(&p, Rect::new(r.x, r.y, step * self.w as f32, step * self.h as f32), 0.0, 1.0, Sample::Linear);
            for x in 0..self.w {
                c.fill(Rect::new(r.x + step * x as f32, r.y, line, r.h), 0.0, Rgba::pure_white(LINE_A));
            }
            for y in 0..self.h {
                c.fill(Rect::new(r.x, r.y + step * y as f32, r.w, line), 0.0, Rgba::pure_white(LINE_A));
            }
        });
    }
}

/// The lines between the squares: `rgba(255,255,255,.07)`.
const LINE_A: f32 = 0.07;

fn at_rect(r: IRect, org: (i32, i32), k: f32) -> Rect {
    r.dip(IRect::new(org.0, org.1, org.0, org.1), k)
}

/// A mark, in pixels of the desktop: it stays where it was drawn on the picture when the selection is moved or resized.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    /// `0xRRGGBB`, and the line's width in DIPs.
    pub ink: u32,
    pub width: u8,
    /// The pen's whole line; of the others the point where it was begun and the one where it ends.
    pub pts: Vec<(i32, i32)>,
    pub cells: Option<Cells>,
}

impl Mark {
    #[must_use]
    pub fn new(tool: Tool, ink: u32, width: u8, p: (i32, i32)) -> Self {
        Self { tool, ink, width, pts: if tool == Tool::Pen { vec![p] } else { vec![p, p] }, cells: None }
    }

    /// The pointer went to `p`.
    pub fn draw_to(&mut self, p: (i32, i32)) {
        if self.tool != Tool::Pen {
            self.pts[1] = p;
        } else if self.pts.last() != Some(&p) {
            self.pts.push(p);
        }
    }

    /// The rectangle around its points.
    #[must_use]
    pub fn rect(&self) -> IRect {
        self.pts.iter().fold(IRect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN), |r, p| IRect::new(r.l.min(p.0), r.t.min(p.1), r.r.max(p.0), r.b.max(p.1)))
    }

    /// A press that drew nothing worth keeping: a pen's dot, or a shape under 6 DIPs both ways.
    #[must_use]
    pub fn tiny(&self, k: f32) -> bool {
        let r = self.rect();
        if self.tool == Tool::Pen { self.pts.len() < 3 } else { (r.w() as f32) < 6.0 * k && (r.h() as f32) < 6.0 * k }
    }

    fn drawn(&self) -> bool {
        self.tool != Tool::Blur
    }

    /// How far past its points it is drawn (the line, the arrow's head, the shadow), DIPs.
    fn reach(&self) -> f32 {
        9.0 + f32::from(self.width) * 3.0 + 6.0
    }

    /// Its line `grow` wider than it is, in the colour `c`; the points in DIPs of the canvas.
    fn stroke(&self, cv: &mut Canvas<'_>, org: (i32, i32), k: f32, grow: f32, c: Rgba) {
        let w = f32::from(self.width) + grow;
        let at = |p: (i32, i32)| ((p.0 - org.0) as f32 / k, (p.1 - org.1) as f32 / k);
        match self.tool {
            Tool::Pen => cv.polyline(&self.pts.iter().map(|&p| at(p)).collect::<Vec<_>>(), w, c),
            Tool::Box => cv.ring(at_rect(self.rect(), org, k).inset(-w / 2.0), 4.0 + w / 2.0, w, c),
            Tool::Arrow => {
                let ((x1, y1), (x2, y2)) = (at(self.pts[0]), at(self.pts[1]));
                let (an, len) = ((y2 - y1).atan2(x2 - x1), 9.0 + f32::from(self.width) * 2.4);
                let back = |d: f32, l: f32| (x2 - l * (an + d).cos(), y2 - l * (an + d).sin());
                if (x2 - x1).hypot(y2 - y1) > len * 0.6 {
                    cv.polyline(&[(x1, y1), back(0.0, len * 0.6)], w, c);
                }
                let head = [(x2, y2), back(0.42, len), back(-0.42, len), (x2, y2)];
                cv.area(&head, y2, c, c); // a path from the tip's height round the head and back to it: the triangle itself
                cv.polyline(&head, (f32::from(self.width) * 0.5).max(1.0) + grow, c);
            }
            Tool::Blur => {}
        }
    }
}

/// The lines of `marks` over their shadows (`drop-shadow(0 1px 1.5px rgba(0,0,0,.45))` on all of them together).
fn paint_lines(c: &mut Canvas<'_>, marks: &[Mark], org: (i32, i32), k: f32) {
    c.transformed(0.0, 0.0, 1.0, 0.0, 1.0, |c| {
        for (grow, a) in [(4.0, 0.08), (2.0, 0.14), (0.0, 0.22)] {
            marks.iter().for_each(|m| m.stroke(c, org, k, grow, Rgba::new(0.0, 0.0, 0.0, a)));
        }
    });
    marks.iter().for_each(|m| m.stroke(c, org, k, 0.0, plain(m.ink)));
}

/// The marks on the screen: the hidden parts, then the lines.
pub(super) fn paint_marks(c: &mut Canvas<'_>, marks: &[Mark], org: (i32, i32), k: f32) {
    marks.iter().filter_map(|m| m.cells.as_ref()).for_each(|b| b.paint(c, org, k));
    paint_lines(c, marks, org, k);
}

/// Puts the marks into the picture `px` of `sel`: in the hidden parts the pixels are replaced, the lines (`lines`: without them the
/// text of the picture is easier to read) are drawn over it. A hidden part whose squares are missing is painted black: it never
/// goes out as it was.
pub fn bake(g: &mut Gfx, px: &mut [u32], sel: IRect, marks: &[Mark], lines: bool) {
    let w = sel.w() as usize;
    for m in marks.iter().filter(|m| m.tool == Tool::Blur) {
        let Some(r) = m.rect().intersect(sel) else { continue };
        let cells = m.cells.as_ref().filter(|c| c.r == m.rect());
        for y in r.t..r.b {
            for x in r.l..r.r {
                px[(y - sel.t) as usize * w + (x - sel.l) as usize] = cells.map_or(0xff00_0000, |c| c.at(x, y));
            }
        }
    }
    // the lines on a layer of their own, only as big as they are
    let k = g.scale();
    let around = marks.iter().filter(|m| lines && m.drawn()).map(|m| m.rect().grown((m.reach() * k).ceil() as i32)).reduce(|a, b| IRect::new(a.l.min(b.l), a.t.min(b.t), a.r.max(b.r), a.b.max(b.b)));
    let Some(r) = around.and_then(|r| r.intersect(sel)) else { return };
    let mut layer = Surface::new();
    // a renderer whose device was just lost gives nothing the first time
    if !(0..2).any(|_| g.paint(&mut layer, r.w(), r.h(), |c| paint_lines(c, marks, (r.l, r.t), k)).is_ok()) {
        return;
    }
    for (row, line) in layer.pixels().chunks_exact(r.w() as usize).enumerate() {
        let from = ((r.t - sel.t) as usize + row) * w + (r.l - sel.l) as usize;
        for (d, &s) in px[from..].iter_mut().zip(line).filter(|(_, s)| **s >> 24 != 0) {
            let left = 255 - (s >> 24);
            let ch = |sh: u32| (((s >> sh) & 255) + (((*d >> sh) & 255) * left + 127) / 255).min(255) << sh;
            *d = 0xff00_0000 | ch(16) | ch(8) | ch(0);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the words

pub(super) fn tool_label(t: Tool) -> &'static str {
    match t {
        Tool::Pen => t!("Перо", "Pen", ja: "ペン", pt: "Caneta", zh: "画笔"),
        Tool::Box => t!("Рамка", "Box", ja: "枠", pt: "Moldura", zh: "方框"),
        Tool::Arrow => t!("Стрелка", "Arrow", ja: "矢印", pt: "Seta", zh: "箭头"),
        Tool::Blur => t!("Размыть", "Blur", ja: "ぼかし", pt: "Desfocar", zh: "模糊"),
    }
}

pub(super) fn ink_label(i: usize) -> &'static str {
    match i {
        0 => t!("Красный", "Red", ja: "赤", pt: "Vermelho", zh: "红色"),
        1 => t!("Жёлтый", "Yellow", ja: "黄", pt: "Amarelo", zh: "黄色"),
        2 => t!("Синий", "Blue", ja: "青", pt: "Azul", zh: "蓝色"),
        _ => t!("Белый", "White", ja: "白", pt: "Branco", zh: "白色"),
    }
}

pub(super) fn width_label(i: usize) -> &'static str {
    match i {
        0 => t!("Тонкая", "Thin", ja: "細い", pt: "Fina", zh: "细"),
        1 => t!("Средняя", "Medium", ja: "中", pt: "Média", zh: "中"),
        _ => t!("Толстая", "Thick", ja: "太い", pt: "Grossa", zh: "粗"),
    }
}

/// The tool's icon on the 24 grid: its strokes, and what of it is filled at half strength.
pub(super) const fn tool_icon(t: Tool) -> (&'static str, &'static str) {
    match t {
        Tool::Pen => ("M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19zM14.5 6.5l3 3", ""),
        Tool::Box => ("M5 6.5h14v11H5z", ""),
        Tool::Arrow => ("M6 18L18 6M9.5 6H18v8.5", ""),
        Tool::Blur => ("M4 4h7v7H4zM13 13h7v7h-7z", "M13 4h7v7h-7zM4 13h7v7H4z"),
    }
}
