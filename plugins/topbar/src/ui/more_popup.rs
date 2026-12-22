//! The popup of the bar's "+N" button (`.ovp`): the apps whose buttons did not fit. 384 wide, padding 8, radius 20, on the glass
//! of the jump list; a head ("3 more" and, dim at the right, how many of them run), then four cells a row, 2 px apart: the icon
//! (36) with the dot of a running app under it and the badges it would wear on the bar, and the name under that. `ovIn` opens it.
//! A cell is the app's button: the clicks go where the button's go.

use winrust_common::style;

use super::anim::{CubicBezier, EASE};
use super::bar::{self, AppView};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::panel::{Button, Content, Cx, Dir, Entry, Frame, Id, Look, Origin, Place, Pose, Shadow};

const COLS: usize = 4;
const W: f32 = 384.0;
const PAD: f32 = 8.0;
const GAP: f32 = 2.0;
/// `.ovh`: `padding: 6px 10px 8px` around a line of 13 px type.
const HEAD: f32 = 6.0 + 17.0 + 8.0;
/// `.ovi`: `padding: 10px 4px 8px`, the icon's box (36 x 40), 6 px, the name's line (11 px, `line-height: 1.3`).
const CELL_H: f32 = 10.0 + 40.0 + 6.0 + 14.3 + 8.0;
const CELL_W: f32 = (W - 2.0 * PAD - (COLS as f32 - 1.0) * GAP) / COLS as f32;
const ICON: f32 = 36.0;

const T1: Rgba = Rgba::css(236, 238, 244, 1.0);
const T2: Rgba = Rgba::css(163, 169, 184, 1.0);
const T3: Rgba = Rgba::css(138, 144, 162, 1.0);

/// One app behind "+N": what its button would show, its name, and the key its button would have on the bar.
#[derive(Clone)]
pub struct Row {
    pub app: AppView,
    pub name: String,
    pub key: i32,
}

pub struct MorePanel {
    rows: Vec<Row>,
    read: fn() -> Vec<Row>,
    /// A click on the cell of the app button with this key.
    act: fn(i32, Button),
    /// How far above the bar the box stands: the design's 16 px above the button, which is inside the bar.
    gap: f32,
    size: (f32, f32),
}

impl MorePanel {
    #[must_use]
    pub fn new(read: fn() -> Vec<Row>, act: fn(i32, Button), gap: f32) -> Self {
        let mut p = Self { rows: read(), read, act, gap, size: (0.0, 0.0) };
        p.size = p.measure();
        p
    }

    // ponytail: no scrolling, the box is as tall as its rows (about 44 apps on a 1080 px screen); a scroll view when someone has more
    fn measure(&self) -> (f32, f32) {
        let r = self.rows.len().div_ceil(COLS).max(1) as f32;
        (W, PAD + HEAD + r * CELL_H + (r - 1.0) * GAP + PAD)
    }

    fn cell_rect(i: usize) -> Rect {
        let (col, row) = ((i % COLS) as f32, (i / COLS) as f32);
        Rect::new(PAD + col * (CELL_W + GAP), PAD + HEAD + row * (CELL_H + GAP), CELL_W, CELL_H)
    }

    /// "3 more": the head of the popup.
    #[must_use]
    pub fn title(n: usize) -> String {
        tf!("Ещё {}", "{} more", ja: "ほか {} 件", pt: "Mais {}", zh: "另外 {} 个", n)
    }

    /// "2 running", beside it.
    #[must_use]
    pub fn running(n: usize) -> String {
        tf!("{} запущено", "{} running", ja: "{} 件実行中", pt: "{} em execução", zh: "{} 个正在运行", n)
    }

    /// "3 more apps": what the button itself says (its hint).
    #[must_use]
    pub fn hint(n: usize) -> String {
        tf!("Ещё приложения: {}", "{} more apps", ja: "ほかのアプリ: {}", pt: "Mais apps: {}", zh: "更多应用：{}", n)
    }
}

impl Content for MorePanel {
    fn id(&self) -> Id {
        Id::More
    }

    fn look(&self) -> Look {
        // `rgba(16,17,24,.97)`, the rings of the glass panels, `0 24px 64px rgba(0,0,0,.5)`
        Look::glass(20.0, 0.97, Shadow { dy: 24.0, blur: 64.0, color: Rgba::css(0, 0, 0, 0.5) })
    }

    fn entry(&self) -> Entry {
        // `ovIn`: from `opacity: 0; translateY(6px)` in .2 s
        Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: 6.0, k: 1.0, clip: None }, dur: 200, ease: CubicBezier::new(0.2, 0.8, 0.2, 1.0), origin: Origin::Frac(0.5, 1.0) }
    }

    fn place(&self) -> Place {
        Place { gap: self.gap, ..Place::default() }
    }

    fn size(&mut self, _g: &mut Gfx) -> (f32, f32) {
        self.size
    }

    fn resized(&mut self, _g: &mut Gfx, _now: u64) -> Option<(f32, f32)> {
        // the apps come and go while the popup is open (a window closes, the bar gets room): the box follows
        self.rows = (self.read)();
        let now = self.measure();
        (now != self.size).then(|| {
            self.size = now;
            now
        })
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let head = Rect::new(PAD + 10.0, PAD + 6.0, W - 2.0 * PAD - 20.0, 17.0);
        c.text(&Self::title(self.rows.len()), head, Font::new(13.0, 500), T1, Align::Start);
        let run = self.rows.iter().filter(|r| r.app.wins > 0).count();
        if run > 0 {
            c.text(&Self::running(run), head, Font::new(12.0, 400).tabular(), T3, Align::End);
        }
        let accent = Rgba::colorref(style::pal().accent);
        for (i, row) in self.rows.iter().enumerate() {
            let (r, a) = (Self::cell_rect(i), &row.app);
            c.fill(r, 12.0, Rgba::white(0.08 * f.hover(i as i32, 140, EASE)));
            if a.flash && !style::ATTENTION_DOT.get() {
                c.fill(r, 12.0, accent.alpha(0.4)); // asking for attention the old way: the accent over the whole cell
            }
            let icon = Rect::new(r.cx() - ICON / 2.0, r.y + 10.0, ICON, ICON);
            if a.icon.is_invalid() {
                c.fill(icon.inset(ICON * 0.08), ICON * 0.22, a.color.alpha(0.9));
            } else {
                c.hicon(a.icon, icon, 1.0);
            }
            bar::cell_badges(c, r, icon, a);
            if a.wins > 0 {
                // `.ovic .xdot`: 4 px, 2 px under the icon's box; in the colour chosen for the app's mark, when one is
                c.fill(Rect::new(r.cx() - 2.0, icon.y + 40.0 - 2.0, 4.0, 4.0), 2.0, a.mark.unwrap_or(Rgba::white(0.5)));
            }
            c.text_fit(&row.name, Rect::new(r.x + 4.0, icon.y + 40.0 + 6.0, r.w - 8.0, 14.3), Font::new(11.0, 400), T2, Align::Center);
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        (0..self.rows.len()).find(|&i| Self::cell_rect(i).contains(x, y)).map(|i| i as i32)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        let Some(key) = self.rows.get(id as usize).map(|r| r.key) else { return };
        let act = self.act;
        match b {
            // the app comes up (or starts): the popup has done its work
            Button::Left => cx.close_then(move || act(key, b)),
            // the jump list takes the popup's place by itself; a middle click closes a window and the next one is a click away
            _ => cx.run(move || act(key, b)),
        }
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let n = self.rows.len() as i32;
        let cols = COLS as i32;
        let i = match (from, dir) {
            (_, Dir::First) | (None, Dir::Down | Dir::Right) => 0,
            (_, Dir::Last) | (None, Dir::Up | Dir::Left) => n - 1,
            (Some(i), Dir::Left) => i - 1,
            (Some(i), Dir::Right) => i + 1,
            (Some(i), Dir::Up) => i - cols,
            (Some(i), Dir::Down) => i + cols,
        };
        (n > 0).then(|| i.clamp(0, n - 1))
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        // the whole name, for one the cell cut short
        self.rows.get(id as usize).map(|r| (r.name.clone(), Self::cell_rect(id as usize)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use windows::Win32::UI::WindowsAndMessaging::HICON;

    thread_local! {
        static APPS: RefCell<Vec<(usize, bool)>> = const { RefCell::new(Vec::new()) }; // (windows, asks for attention)
        static LOG: RefCell<Vec<(i32, Button)>> = const { RefCell::new(Vec::new()) };
    }

    /// A popup of apps with these window counts; their buttons would be the bar's 9th and on.
    fn panel(wins: &[usize]) -> (MorePanel, Gfx) {
        // SAFETY: COM for WIC on the test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        APPS.set(wins.iter().map(|&w| (w, false)).collect());
        LOG.set(Vec::new());
        let read = || {
            let none = HICON(std::ptr::null_mut());
            APPS.with_borrow(|a| a.iter().enumerate().map(|(i, &(wins, flash))| Row { app: AppView { icon: none, wins, active: false, flash, color: T1, mark: None, overlay: none, count: 0 }, name: format!("App {i}"), key: 9 + i as i32 }).collect())
        };
        (MorePanel::new(read, |k, b| LOG.with_borrow_mut(|l| l.push((k, b))), 12.0), Gfx::new(1.0).expect("direct2d"))
    }

    #[test]
    fn the_box_is_the_designs_384_wide_with_four_cells_a_row() {
        let (mut p, mut g) = panel(&[1; 18]);
        let (w, h) = p.size(&mut g);
        // 18 apps: five rows of 78.3 with 2 between them under the 31 px head, inside 8 of padding
        assert_eq!(w, 384.0);
        assert!((h - (8.0 + 31.0 + 5.0 * 78.3 + 4.0 * 2.0 + 8.0)).abs() < 1e-3, "{h}");
        let (a, b, e) = (MorePanel::cell_rect(0), MorePanel::cell_rect(1), MorePanel::cell_rect(4));
        assert!((a.w - 90.5).abs() < 1e-3 && (b.x - a.x - 92.5).abs() < 1e-3 && (e.y - a.y - 80.3).abs() < 1e-3, "{a:?} {b:?} {e:?}");
        assert_eq!((p.hit(a.cx(), a.cy()), p.hit(e.cx(), e.cy()), p.hit(a.cx(), 20.0)), (Some(0), Some(4), None), "the head is no cell");
        assert_eq!(p.hit(MorePanel::cell_rect(18).cx(), MorePanel::cell_rect(18).cy()), None, "the last row has two cells");
        assert_eq!(p.place().gap, 12.0);
    }

    #[test]
    fn a_click_on_a_cell_is_a_click_on_that_apps_button() {
        let (mut p, _g) = panel(&[1, 0, 2]);
        // left: the popup closes and the button's click runs; right (the jump list) and middle (close the window) leave it open
        for (b, closes) in [(Button::Left, true), (Button::Right, false), (Button::Middle, false)] {
            let mut cx = Cx::default();
            p.click(2, b, &mut cx);
            assert_eq!(cx.close, closes, "{b:?}");
            cx.run_for_test();
        }
        assert_eq!(LOG.take(), [(11, Button::Left), (11, Button::Right), (11, Button::Middle)], "the key of the bar's 11th button");
        let mut cx = Cx::default();
        p.click(7, Button::Left, &mut cx);
        assert!(!cx.close && cx.then.is_none(), "no such cell: nothing");
    }

    #[test]
    fn the_box_follows_the_apps_while_it_is_open() {
        let (mut p, mut g) = panel(&[1; 5]);
        let two_rows = p.size(&mut g);
        assert_eq!(p.resized(&mut g, 0), None, "nothing moved: no new box");
        APPS.with_borrow_mut(|a| a.truncate(4)); // a window was closed: its button fits the bar again
        let one_row = p.resized(&mut g, 16).expect("the row it left empty goes");
        assert!((two_rows.1 - one_row.1 - 80.3).abs() < 1e-3);
        assert_eq!(p.hit(MorePanel::cell_rect(4).cx(), MorePanel::cell_rect(4).cy()), None);
    }
}
