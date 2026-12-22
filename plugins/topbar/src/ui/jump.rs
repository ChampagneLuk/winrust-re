//! The jump list: the right click on an app button of the bar. The app (its icon in a tile, its name, "Pinned · 2 windows" with
//! a status dot), its windows (a row each, a close cross on hover), the app's recent files when Windows keeps a list for it,
//! the actions (new window, unpin, move, Start), and below a rule: close the windows, end the process in red.
//! Glass `rgba(16,17,24,.82)`, blur 40, radius 20, 288 wide; it unrolls from the button (`jlIn`) and its parts rise one after
//! the other (`jliIn`, 30 ms apart).

use std::rc::Rc;

use winrust_common::style::{Side, pal};
use windows::Win32::UI::WindowsAndMessaging::HICON;

use super::anim::{SNAP, SPRING};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::menu::{self, DELAYS, Hint, INK, MUTED, PAD, ROW};
use super::panel::{Button, Content, Cx, Dir, Entry, Exit, Frame, Id, Look, Place};

const W: f32 = 288.0;
const WIN_ROW: f32 = 40.0;
/// A row of the app's own list and of the recent files, and the caption over them (`.jlg`).
const SMALL_ROW: f32 = 32.0;
const CAPTION: f32 = 24.0;

const WIN_BASE: i32 = 0;
// a stride of 1000 per kind of row, so a long list of windows never meets the next kind
const CLOSE_BASE: i32 = 1000;
const RECENT_BASE: i32 = 2000;
const ACT_BASE: i32 = 3000;
const CLOSE_ALL: i32 = 4000;
const KILL: i32 = 4001;
const TASK_BASE: i32 = 6000; // + the n-th task of the app's own jump list, over all its groups

const CROSS: &str = "M7 7l10 10M17 7L7 17";
const CLOSE_WINDOW: &str = "M4 5h16v14H4zM9.5 9.5l5 5M14.5 9.5l-5 5";
const END_PROCESS: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM5.6 5.6l12.8 12.8";
const FILE: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5";
const FOLDER: &str = "M3.5 7.5V18h17V9h-9l-2-2h-6z";
const TASK: &str = "M8 5l11 7-11 7z";

/// What was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Bring this window to the front.
    Window(isize),
    CloseWindow(isize),
    /// The n-th recent file.
    Recent(usize),
    /// The n-th action, in the order the owner gave them.
    Act(usize),
    /// The n-th task or item of the app's own jump list ("New incognito window", "Recently closed"), over all its groups.
    Task(usize),
    CloseAll,
    Kill,
    /// The running-app mark takes this colour (None: the icon's own again).
    Mark(Option<u32>),
}

/// The colours the running-app mark may take besides the icon's own, in the order of the swatches, with their names.
pub const SWATCHES: [u32; 8] = [0xf2555a, 0xff9f43, 0xf5c542, 0x4fd38a, 0x3cc4f2, 0x6aa8ff, 0xa78bfa, 0xf472b6];

fn swatch_name(i: usize) -> &'static str {
    use winrust_common::t;
    match i {
        1 => t!("Красный", "Red", ja: "赤", pt: "Vermelho", zh: "红色"),
        2 => t!("Оранжевый", "Orange", ja: "オレンジ", pt: "Laranja", zh: "橙色"),
        3 => t!("Жёлтый", "Yellow", ja: "黄", pt: "Amarelo", zh: "黄色"),
        4 => t!("Зелёный", "Green", ja: "緑", pt: "Verde", zh: "绿色"),
        5 => t!("Голубой", "Sky", ja: "空色", pt: "Céu", zh: "天蓝"),
        6 => t!("Синий", "Blue", ja: "青", pt: "Azul", zh: "蓝色"),
        7 => t!("Фиолетовый", "Violet", ja: "紫", pt: "Violeta", zh: "紫色"),
        8 => t!("Розовый", "Pink", ja: "ピンク", pt: "Rosa", zh: "粉色"),
        _ => t!("Из значка", "From icon", ja: "アイコンから", pt: "Do ícone", zh: "取自图标"),
    }
}

/// The colour row of a running app: the colour chosen for its mark (None: the icon's), and the icon's colour.
pub struct MarkColor {
    pub chosen: Option<u32>,
    pub icon: Rgba,
}

pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The one in front: an accent bar and a plate.
    pub active: bool,
}

pub struct Recent {
    pub name: String,
    pub folder: bool,
}

pub struct Act {
    pub icon: &'static str,
    pub label: String,
}

/// A row of the app's own jump list: its title and its icon (null: a plain arrow).
pub struct Task {
    pub title: String,
    pub icon: HICON,
}

/// A category of the app's own jump list ("Recently closed") or its tasks, under a caption of its own.
pub struct Tasks {
    pub caption: String,
    pub items: Vec<Task>,
}

pub struct Data {
    pub icon: HICON,
    pub name: String,
    pub meta: String,
    pub running: bool,
    pub wins: Vec<Win>,
    pub recent: Vec<Recent>,
    /// The app's own jump list (what Windows' taskbar shows above "Pin"), between its windows and its recent files.
    pub tasks: Vec<Tasks>,
    pub acts: Vec<Act>,
    /// "Close window" / "Close all windows", when the app is running.
    pub close: Option<String>,
    pub kill: Option<String>,
    /// The mark's colour, for a running app while the bar draws marks.
    pub mark: Option<MarkColor>,
}

pub struct JumpPanel {
    d: Data,
    pick: Rc<dyn Fn(Pick)>,
    side: Side,
    size: (f32, f32),
    /// Tops of the parts (header, windows, recent, acts, rule, close group) in DIPs.
    y: [f32; 6],
    /// Top of the mark's colour block (its rule), between the acts and the close group.
    ym: f32,
    /// Where each group of the app's own jump list begins (top, and the number of its first row over all groups).
    groups: Vec<(f32, usize)>,
    caption: String,
}

/// The colour block: a rule, the caption row, the row of swatches.
const MARK_H: f32 = 13.0 + 22.0 + 40.0;
const SWATCH: f32 = 22.0;
const MARK_BASE: i32 = 5000; // + 0 the icon's own, 1.. the swatches

fn kbd_alt_f4() -> &'static [&'static str] {
    &["Alt", "F4"]
}

impl JumpPanel {
    #[must_use]
    pub fn new(d: Data, side: Side, pick: impl Fn(Pick) + 'static) -> Self {
        let mut y = [0.0f32; 6];
        let mut at = PAD;
        y[0] = at;
        at += 8.0 + 44.0 + 12.0;
        y[1] = at;
        if !d.wins.is_empty() {
            let n = d.wins.len() as f32;
            at += 8.0 + n * WIN_ROW + (n - 1.0) * 2.0 + 6.0;
        }
        let mut groups = Vec::new();
        let mut first = 0;
        for g in d.tasks.iter().filter(|g| !g.items.is_empty()) {
            groups.push((at, first));
            first += g.items.len();
            at += CAPTION + g.items.len() as f32 * (SMALL_ROW + 1.0) - 1.0 + 13.0;
        }
        y[2] = at;
        if !d.recent.is_empty() {
            let n = d.recent.len() as f32;
            at += CAPTION + n * (SMALL_ROW + 1.0) - 1.0 + 13.0;
        }
        y[3] = at;
        if !d.acts.is_empty() {
            let n = d.acts.len() as f32;
            at += n * ROW + (n - 1.0);
        }
        let ym = at;
        if d.mark.is_some() {
            at += MARK_H;
        }
        y[4] = at;
        let tail = usize::from(d.close.is_some()) + usize::from(d.kill.is_some());
        y[5] = at;
        if tail > 0 {
            at += 13.0;
            y[5] = at;
            at += tail as f32 * ROW + (tail as f32 - 1.0);
        }
        let caption = winrust_common::t!("Недавние", "Recent", ja: "最近使った項目", pt: "Recentes", zh: "最近").to_string();
        Self { d, pick: Rc::new(pick), side, size: (W, at + PAD), y, ym, groups, caption }
    }

    /// Swatch `i` (0: the icon's own): nine of them spread over the row, 12 in from its ends.
    fn swatch(&self, i: usize) -> Rect {
        let (x0, w) = (PAD + 12.0, W - 2.0 * PAD - 24.0);
        Rect::new(x0 + i as f32 * (w - SWATCH) / 8.0, self.ym + 13.0 + 22.0 + 8.0, SWATCH, SWATCH)
    }

    /// The colour block (`jl.cT`, `jl.sw`): "Indicator colour" with the colour now and its name, then the swatches; the chosen
    /// one ringed in the ink with a gap of the menu's colour.
    fn mark_block(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, m: &MarkColor) {
        c.fill(Rect::new(PAD + 8.0, self.ym + 6.0, W - 2.0 * PAD - 16.0, 1.0), 0.0, Rgba::white(0.07));
        let top = self.ym + 13.0;
        let cur = m.chosen.and_then(|c| SWATCHES.iter().position(|&s| s == c)).map_or(0, |i| i + 1);
        let small = Font::new(12.0, 400);
        let name = swatch_name(cur);
        let right = W - PAD - 10.0;
        let nw = c.measure(name, small).ceil();
        c.text(name, Rect::new(right - nw, top, nw + 1.0, 20.0), small, MUTED.mix(INK, 0.4), Align::Start);
        let now = m.chosen.map_or(m.icon, Rgba::hex);
        c.fill(Rect::new(right - nw - 8.0 - 16.0, top + 10.0 - 1.75, 16.0, 3.5), 1.75, now);
        let caption = winrust_common::t!("Цвет метки", "Indicator colour", ja: "インジケーターの色", pt: "Cor do indicador", zh: "指示颜色");
        c.text_fit(caption, Rect::new(PAD + 10.0, top, right - nw - 32.0 - PAD - 10.0, 20.0), small, MUTED, Align::Start);
        for i in 0..9 {
            let r = self.swatch(i);
            let hot = f.hover(MARK_BASE + i as i32, 140, SPRING);
            let s = Rect::new(r.cx() - 11.0 * (1.0 + 0.08 * hot), r.cy() - 11.0 * (1.0 + 0.08 * hot), 22.0 * (1.0 + 0.08 * hot), 22.0 * (1.0 + 0.08 * hot));
            if i == 0 {
                c.ring(s.inset(0.75), s.w / 2.0, 1.5, Rgba::white(0.3));
                c.text("A", s, Font::new(9.0, 600), MUTED.mix(INK, 0.4), Align::Center);
            } else {
                c.fill(s, s.w / 2.0, Rgba::hex(SWATCHES[i - 1]));
                c.ring(s.inset(0.5), s.w / 2.0, 1.0, Rgba::css(0, 0, 0, 0.18));
            }
            if i == cur {
                c.ring(s.inset(-2.75), s.w / 2.0 + 2.75, 1.5, INK);
            }
        }
    }

    fn win_row(&self, i: usize) -> Rect {
        Rect::new(PAD + 4.0, self.y[1] + 4.0 + i as f32 * (WIN_ROW + 2.0), W - 2.0 * PAD - 8.0, WIN_ROW)
    }

    fn win_close(&self, i: usize) -> Rect {
        let r = self.win_row(i);
        Rect::new(r.x + r.w - 10.0 - 24.0, r.cy() - 12.0, 24.0, 24.0)
    }

    /// The groups of the app's own jump list that have rows, each with its caption.
    fn task_groups(&self) -> impl Iterator<Item = (&Tasks, (f32, usize))> {
        self.d.tasks.iter().filter(|g| !g.items.is_empty()).zip(self.groups.iter().copied())
    }

    /// Row `n` of the app's own jump list (over all groups).
    fn task_row(&self, n: usize) -> Option<Rect> {
        let (_, (top, first)) = self.task_groups().find(|(g, (_, first))| n >= *first && n < first + g.items.len())?;
        Some(Rect::new(PAD, top + CAPTION + (n - first) as f32 * (SMALL_ROW + 1.0), W - 2.0 * PAD, SMALL_ROW))
    }

    fn tasks_len(&self) -> usize {
        self.d.tasks.iter().map(|g| g.items.len()).sum()
    }

    fn recent_row(&self, i: usize) -> Rect {
        Rect::new(PAD, self.y[2] + CAPTION + i as f32 * (SMALL_ROW + 1.0), W - 2.0 * PAD, SMALL_ROW)
    }

    fn act_row(&self, i: usize) -> Rect {
        Rect::new(PAD, self.y[3] + i as f32 * (ROW + 1.0), W - 2.0 * PAD, ROW)
    }

    fn tail_row(&self, i: usize) -> Rect {
        Rect::new(PAD, self.y[5] + i as f32 * (ROW + 1.0), W - 2.0 * PAD, ROW)
    }

    fn header(&self, c: &mut Canvas<'_>) {
        let tile = Rect::new(PAD + 8.0, PAD + 8.0, 44.0, 44.0);
        c.fill(tile, 12.0, Rgba::white(0.07));
        c.ring(tile, 12.0, 1.0, Rgba::white(0.06));
        c.hicon(self.d.icon, Rect::new(tile.cx() - 17.0, tile.cy() - 17.0, 34.0, 34.0), 1.0);
        let x = tile.x + 44.0 + 12.0;
        let top = tile.cy() - 17.5;
        c.text_fit(&self.d.name, Rect::new(x, top, W - PAD - 8.0 - x, 18.0), Font::new(15.0, 600), INK, Align::Start);
        let dot = if self.d.running { Rgba::css(76, 195, 138, 1.0) } else { Rgba::white(0.25) };
        c.circle(x + 3.0, top + 20.0 + 7.5, 3.0, dot);
        c.text_fit(&self.d.meta, Rect::new(x + 12.0, top + 20.0, W - PAD - 8.0 - x - 12.0, 15.0), Font::new(12.0, 400), MUTED, Align::Start);
    }
}

impl Content for JumpPanel {
    fn id(&self) -> Id {
        Id::Jump
    }

    fn look(&self) -> Look {
        menu::look()
    }

    fn entry(&self) -> Entry {
        menu::reveal(self.side, self.size).0
    }

    fn exit(&self) -> Exit {
        menu::reveal(self.side, self.size).1
    }

    fn place(&self) -> Place {
        // `bottom: calc(var(--pb) - 4px)`: 4 DIPs nearer the bar than the quick settings
        Place { gap: 8.0, ..Place::default() }
    }

    fn size(&mut self, _g: &mut Gfx) -> (f32, f32) {
        self.size
    }

    fn settle(&self) -> u32 {
        500
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let accent = Rgba::colorref(pal().accent);
        let out = f.fade_out(100);
        let mut part = 0usize;
        let mut next = |f: &Frame<'_>| {
            let d = DELAYS[part.min(DELAYS.len() - 1)];
            part += 1;
            f.rise(d, 300, SNAP, 12.0, 1.0)
        };
        let mid = W / 2.0;

        let rise = next(f);
        c.faded(out, |c| rise.draw(c, (mid, 0.0), |c| self.header(c)));

        if !self.d.wins.is_empty() {
            let rise = next(f);
            let n = self.d.wins.len() as f32;
            let list = Rect::new(PAD, self.y[1], W - 2.0 * PAD, 8.0 + n * WIN_ROW + (n - 1.0) * 2.0);
            c.faded(out, |c| {
                rise.draw(c, (mid, list.y), |c| {
                    c.fill(list, 14.0, Rgba::white(0.04));
                    for (i, w) in self.d.wins.iter().enumerate() {
                        let (r, id) = (self.win_row(i), WIN_BASE + i as i32);
                        let (hot, xhot) = (f.hover(id, 140, SPRING), f.hover(CLOSE_BASE + i as i32, 140, SPRING));
                        let plate = if w.active { 0.06 } else { 0.0 };
                        c.fill(r, 10.0, Rgba::white(plate + (0.08 - plate) * hot));
                        c.fill(Rect::new(r.x + 10.0, r.cy() - 8.0, 4.0, 16.0), 2.0, if w.active { accent } else { Rgba::white(0.18) });
                        c.text_fit(&w.title, Rect::new(r.x + 10.0 + 4.0 + 10.0, r.y, r.w - 24.0 - 10.0 - 10.0 - 24.0 - 4.0, r.h), Font::new(13.0, 400), INK, Align::Start);
                        let show = hot.max(xhot);
                        let x = self.win_close(i);
                        c.faded(show, |c| {
                            c.fill(x, 6.0, Rgba::white(0.1 * xhot));
                            c.icon(CROSS, (x.cx(), x.cy()), 12.0, 2.4, if xhot > 0.0 { MUTED.mix(INK, xhot) } else { MUTED }, 0.0);
                        });
                    }
                });
            });
        }

        for (g, (top, first)) in self.task_groups() {
            let rise = next(f);
            c.faded(out, |c| {
                rise.draw(c, (mid, top), |c| {
                    c.text_fit(&g.caption, Rect::new(PAD + 10.0, top + 4.0, W - 2.0 * PAD - 20.0, 15.0), Font::new(12.0, 500), MUTED, Align::Start);
                    for (i, t) in g.items.iter().enumerate() {
                        let r = self.task_row(first + i).unwrap_or_default();
                        let hot = f.hover(TASK_BASE + (first + i) as i32, 140, SPRING);
                        // the app's own icon of the task when it has one, else an arrow
                        let has = !t.icon.0.is_null();
                        small_row(c, r, hot, if has { "" } else { TASK }, &t.title);
                        if has {
                            c.hicon(t.icon, Rect::new(r.x + 10.0, r.cy() - 8.0, 16.0, 16.0), 1.0);
                        }
                    }
                    let y = top + CAPTION + g.items.len() as f32 * (SMALL_ROW + 1.0) + 6.0 - 1.0;
                    c.fill(Rect::new(PAD, y, W - 2.0 * PAD, 1.0), 0.0, Rgba::white(0.07));
                });
            });
        }

        if !self.d.recent.is_empty() {
            let rise = next(f);
            c.faded(out, |c| {
                rise.draw(c, (mid, self.y[2]), |c| {
                    c.text_fit(&self.caption, Rect::new(PAD + 10.0, self.y[2] + 4.0, W - 2.0 * PAD - 20.0, 15.0), Font::new(12.0, 500), MUTED, Align::Start);
                    for (i, r) in self.d.recent.iter().enumerate() {
                        let hot = f.hover(RECENT_BASE + i as i32, 140, SPRING);
                        small_row(c, self.recent_row(i), hot, if r.folder { FOLDER } else { FILE }, &r.name);
                    }
                    let y = self.y[3] - 7.0;
                    c.fill(Rect::new(PAD, y, W - 2.0 * PAD, 1.0), 0.0, Rgba::white(0.07));
                });
            });
        }

        if !self.d.acts.is_empty() {
            let rise = next(f);
            c.faded(out, |c| {
                rise.draw(c, (mid, self.y[3]), |c| {
                    for (i, a) in self.d.acts.iter().enumerate() {
                        let hot = f.hover(ACT_BASE + i as i32, 140, SPRING);
                        menu::draw_row(c, self.act_row(i), hot, false, a.icon, &a.label, Hint::None);
                    }
                });
            });
        }

        if let Some(m) = &self.d.mark {
            let rise = next(f);
            c.faded(out, |c| rise.draw(c, (mid, self.ym), |c| self.mark_block(c, f, m)));
        }

        if self.d.close.is_some() || self.d.kill.is_some() {
            let (rule, group) = (next(f), next(f));
            c.faded(out, |c| {
                rule.draw(c, (mid, self.y[4]), |c| c.fill(Rect::new(PAD + 8.0, self.y[4] + 6.0, W - 2.0 * PAD - 16.0, 1.0), 0.0, Rgba::white(0.07)));
                group.draw(c, (mid, self.y[5]), |c| {
                    let mut slot = 0;
                    if let Some(l) = &self.d.close {
                        let hot = f.hover(CLOSE_ALL, 140, SPRING);
                        menu::draw_row(c, self.tail_row(slot), hot, false, CLOSE_WINDOW, l, Hint::Keys(kbd_alt_f4()));
                        slot += 1;
                    }
                    if let Some(l) = &self.d.kill {
                        let hot = f.hover(KILL, 140, SPRING);
                        menu::draw_row(c, self.tail_row(slot), hot, true, END_PROCESS, l, Hint::None);
                    }
                });
            });
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        for i in 0..self.d.wins.len() {
            if self.win_close(i).contains(x, y) {
                return Some(CLOSE_BASE + i as i32);
            }
            if self.win_row(i).contains(x, y) {
                return Some(WIN_BASE + i as i32);
            }
        }
        if let Some(i) = (0..self.tasks_len()).find(|&i| self.task_row(i).is_some_and(|r| r.contains(x, y))) {
            return Some(TASK_BASE + i as i32);
        }
        if let Some(i) = (0..self.d.recent.len()).find(|&i| self.recent_row(i).contains(x, y)) {
            return Some(RECENT_BASE + i as i32);
        }
        if let Some(i) = (0..self.d.acts.len()).find(|&i| self.act_row(i).contains(x, y)) {
            return Some(ACT_BASE + i as i32);
        }
        if self.d.mark.is_some() && let Some(i) = (0..9).find(|&i| self.swatch(i).inset(-3.0).contains(x, y)) {
            return Some(MARK_BASE + i as i32);
        }
        let mut slot = 0;
        if self.d.close.is_some() {
            if self.tail_row(slot).contains(x, y) {
                return Some(CLOSE_ALL);
            }
            slot += 1;
        }
        (self.d.kill.is_some() && self.tail_row(slot).contains(x, y)).then_some(KILL)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        let pick = Rc::clone(&self.pick);
        let what = match id {
            WIN_BASE..CLOSE_BASE => {
                let Some(w) = self.d.wins.get((id - WIN_BASE) as usize) else { return };
                if b == Button::Middle { Pick::CloseWindow(w.hwnd) } else { Pick::Window(w.hwnd) }
            }
            CLOSE_BASE..RECENT_BASE => {
                let Some(w) = self.d.wins.get((id - CLOSE_BASE) as usize) else { return };
                Pick::CloseWindow(w.hwnd)
            }
            TASK_BASE..7000 => Pick::Task((id - TASK_BASE) as usize),
            RECENT_BASE..ACT_BASE => Pick::Recent((id - RECENT_BASE) as usize),
            ACT_BASE..CLOSE_ALL => Pick::Act((id - ACT_BASE) as usize),
            CLOSE_ALL => Pick::CloseAll,
            KILL => Pick::Kill,
            MARK_BASE..=5008 => {
                // the menu stays: the mark changes under it, and another colour may be tried
                let c = (id > MARK_BASE).then(|| SWATCHES[(id - MARK_BASE - 1) as usize]);
                if let Some(m) = &mut self.d.mark {
                    m.chosen = c;
                }
                pick(Pick::Mark(c));
                cx.invalidate();
                return;
            }
            _ => return,
        };
        cx.close_then(move || pick(what));
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let mut order: Vec<i32> = (0..self.d.wins.len() as i32).collect();
        order.extend((0..self.tasks_len() as i32).map(|i| TASK_BASE + i));
        order.extend((0..self.d.recent.len() as i32).map(|i| RECENT_BASE + i));
        order.extend((0..self.d.acts.len() as i32).map(|i| ACT_BASE + i));
        if self.d.mark.is_some() {
            order.extend(MARK_BASE..MARK_BASE + 9);
        }
        if self.d.close.is_some() {
            order.push(CLOSE_ALL);
        }
        if self.d.kill.is_some() {
            order.push(KILL);
        }
        let n = order.len();
        let at = from.and_then(|f| order.iter().position(|&o| o == f || ((CLOSE_BASE..RECENT_BASE).contains(&f) && o == f - CLOSE_BASE)));
        let i = match (at, dir) {
            (_, Dir::First) | (None, Dir::Down | Dir::Right) => 0,
            (_, Dir::Last) | (None, Dir::Up | Dir::Left) => n.checked_sub(1)?,
            (Some(i), Dir::Up | Dir::Left) => i.saturating_sub(1),
            (Some(i), Dir::Down | Dir::Right) => (i + 1).min(n - 1),
        };
        order.get(i).copied()
    }
}

/// A row of `.jlg`: 32 high, its corners 9, the icon 16.
fn small_row(c: &mut Canvas<'_>, r: Rect, hot: f32, icon: &'static str, label: &str) {
    c.fill(r, 9.0, Rgba::white(0.09 * hot));
    if !icon.is_empty() {
        c.icon(icon, (r.x + 18.0, r.cy()), 16.0, 1.8, menu::DIM, 0.0);
    }
    c.text_fit(label, Rect::new(r.x + 38.0, r.y, r.w - 48.0, r.h), Font::new(13.0, 400), INK, Align::Start);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(wins: usize, recent: usize) -> Data {
        Data {
            icon: HICON(std::ptr::null_mut()),
            name: "App".into(),
            meta: "Pinned".into(),
            running: wins > 0,
            wins: (0..wins).map(|i| Win { hwnd: i as isize + 10, title: format!("w{i}"), active: i == 0 }).collect(),
            recent: (0..recent).map(|i| Recent { name: format!("f{i}"), folder: false }).collect(),
            tasks: Vec::new(),
            acts: vec![Act { icon: "M0 0", label: "a".into() }, Act { icon: "M0 0", label: "b".into() }],
            close: (wins > 0).then(|| "Close".into()),
            kill: (wins > 0).then(|| "Kill".into()),
            mark: None,
        }
    }

    #[test]
    fn a_swatch_click_picks_its_colour_and_keeps_the_menu() {
        let got = Rc::new(std::cell::Cell::new(None));
        let g = Rc::clone(&got);
        let p = JumpPanel::new(Data { mark: Some(MarkColor { chosen: None, icon: Rgba::hex(0x62a0ea) }), ..data(1, 0) }, Side::Bottom, move |k| g.set(Some(k)));
        let plain = JumpPanel::new(data(1, 0), Side::Bottom, |_| {});
        assert_eq!(p.size.1, plain.size.1 + MARK_H);
        let s = p.swatch(2);
        assert_eq!(p.hit(s.cx(), s.cy()), Some(MARK_BASE + 2));
        let k = p.tail_row(0);
        assert_eq!(p.hit(k.cx(), k.cy()), Some(CLOSE_ALL), "the close row moved down under the swatches");
        assert_eq!(p.nav(Some(ACT_BASE + 1), Dir::Down), Some(MARK_BASE));
    }

    #[test]
    fn the_box_grows_with_what_it_lists_and_its_rows_are_found() {
        let (a, b) = (JumpPanel::new(data(0, 0), Side::Bottom, |_| {}), JumpPanel::new(data(2, 3), Side::Bottom, |_| {}));
        assert!(b.size.1 > a.size.1 + 2.0 * WIN_ROW);
        // a window row, its cross, an action, the tail
        let (r, x) = (b.win_row(1), b.win_close(1));
        assert_eq!(b.hit(r.x + 20.0, r.cy()), Some(WIN_BASE + 1));
        assert_eq!(b.hit(x.cx(), x.cy()), Some(CLOSE_BASE + 1));
        let act = b.act_row(1);
        assert_eq!(b.hit(act.cx(), act.cy()), Some(ACT_BASE + 1));
        let (all, kill) = (b.tail_row(0), b.tail_row(1));
        assert_eq!((b.hit(all.cx(), all.cy()), b.hit(kill.cx(), kill.cy())), (Some(CLOSE_ALL), Some(KILL)));
        // a pinned app that is not running has no window rows and no tail
        assert_eq!(a.hit(a.act_row(0).cx(), a.act_row(0).cy()), Some(ACT_BASE));
        assert_eq!(a.hit(W / 2.0, a.size.1 - 4.0), None);
    }

    #[test]
    fn with_end_process_switched_off_the_tail_is_the_close_row_alone() {
        let with = JumpPanel::new(data(2, 0), Side::Bottom, |_| {});
        let without = JumpPanel::new(Data { kill: None, ..data(2, 0) }, Side::Bottom, |_| {});
        assert_eq!(with.size.1 - without.size.1, ROW + 1.0, "one row and its gap shorter");
        let (all, kill) = (without.tail_row(0), without.tail_row(1));
        assert_eq!((without.hit(all.cx(), all.cy()), without.hit(kill.cx(), kill.cy())), (Some(CLOSE_ALL), None));
        assert_eq!(without.nav(None, Dir::Last), Some(CLOSE_ALL), "the keys end on Close, not on a row that is not there");
    }

    #[test]
    fn a_hundred_windows_do_not_run_into_the_next_kind_of_row() {
        let got = Rc::new(std::cell::Cell::new(None));
        let g = Rc::clone(&got);
        let mut p = JumpPanel::new(data(130, 1), Side::Bottom, move |k| g.set(Some(k)));
        let x = p.win_close(120);
        assert_eq!(p.hit(x.cx(), x.cy()), Some(CLOSE_BASE + 120));
        let mut cx = Cx::default();
        p.click(CLOSE_BASE + 120, Button::Left, &mut cx);
        cx.run_for_test();
        assert_eq!(got.get(), Some(Pick::CloseWindow(130)), "the 121st window, not a recent file");
    }

    #[test]
    fn the_apps_own_jump_list_has_rows_that_are_found_clicked_and_walked() {
        let task = |t: &str| Task { title: t.into(), icon: HICON(std::ptr::null_mut()) };
        let tasks = vec![Tasks { caption: "Recently closed".into(), items: vec![task("a"), task("b")] }, Tasks { caption: "Tasks".into(), items: vec![task("c")] }, Tasks { caption: "Empty".into(), items: vec![] }];
        let got = Rc::new(std::cell::Cell::new(None));
        let g = Rc::clone(&got);
        let plain = JumpPanel::new(data(1, 2), Side::Bottom, |_| {});
        let mut p = JumpPanel::new(Data { tasks, ..data(1, 2) }, Side::Bottom, move |k| g.set(Some(k)));
        // two captions and the rows of 32 under them, a rule of 13 after each; a group without rows takes none
        assert_eq!(p.size.1 - plain.size.1, 2.0 * 24.0 + 3.0 * 32.0 + 1.0 + 2.0 * 13.0);
        // the rows are numbered over the groups, the second group's first row is the third
        for n in 0..3 {
            let r = p.task_row(n).unwrap();
            assert_eq!(p.hit(r.cx(), r.cy()), Some(TASK_BASE + n as i32));
        }
        assert!(p.task_row(3).is_none());
        // the recent files and the acts are still where they were drawn, under the tasks
        let (r, a) = (p.recent_row(1), p.act_row(0));
        assert_eq!((p.hit(r.cx(), r.cy()), p.hit(a.cx(), a.cy())), (Some(RECENT_BASE + 1), Some(ACT_BASE)));
        // the keys walk windows, tasks, recent files
        assert_eq!(p.nav(Some(0), Dir::Down), Some(TASK_BASE));
        assert_eq!(p.nav(Some(TASK_BASE + 2), Dir::Down), Some(RECENT_BASE));
        let mut cx = Cx::default();
        p.click(TASK_BASE + 2, Button::Left, &mut cx);
        cx.run_for_test();
        assert_eq!(got.get(), Some(Pick::Task(2)));
    }

    #[test]
    fn a_click_picks_what_its_row_stands_for() {
        let got = Rc::new(std::cell::Cell::new(None));
        let g = Rc::clone(&got);
        let mut p = JumpPanel::new(data(2, 0), Side::Bottom, move |k| g.set(Some(k)));
        let mut cx = Cx::default();
        p.click(CLOSE_BASE + 1, Button::Left, &mut cx);
        cx.run_for_test();
        assert_eq!(got.get(), Some(Pick::CloseWindow(11)));
        let mut cx = Cx::default();
        p.click(WIN_BASE, Button::Middle, &mut cx);
        cx.run_for_test();
        assert_eq!(got.get(), Some(Pick::CloseWindow(10)));
    }
}
