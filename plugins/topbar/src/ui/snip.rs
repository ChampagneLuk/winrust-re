//! The screenshot picker (Win+Shift+S) and the screen-recording overlay (Win+Shift+R) of the Obsidian mockup, without windows:
//! the selection model, the layout of the chrome and the painting, all in DIPs of one monitor (`Mon::scale` device pixels each).
//! `snip.rs` (the host) puts them into windows; `--render-panel shot|shot-window|shot-opts|shot-count|rec-pick|rec-live` into PNGs.
//!
//! The model is in device pixels of the virtual desktop, the chrome in DIPs: the mockup's numbers (toolbar 550 x 48 at the top
//! middle, handles 10 x 10, the action bar 40 high, ...) are used as they are.

use std::{cell::RefCell, collections::HashMap};

use winrust_common::style::{self, pal};

use super::anim::{self, EASE, SNAP, SPRING, Transition};
use super::gfx::{Align, Canvas, Font, Picture, Rect, Rgba};
use super::icons;

mod geom;
mod marks;
mod paint;
mod pinned;
mod rec;
pub use geom::*;
pub use marks::*;
pub use pinned::*;
pub use rec::*;

// ---------------------------------------------------------------------------------------------------------------------
// what is chosen and remembered

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Shot,
    Rec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Region,
    Window,
    Full,
}

/// The choices of the popover and the last mode and kind; they live in `%APPDATA%\topbar-snip.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opts {
    pub kind: Kind,
    pub mode: Mode,
    pub clip: bool,
    pub save: bool,
    pub notify: bool,
    /// Seconds before a screenshot is taken: 0, 3 or 5.
    pub delay: u8,
    pub mic: bool,
    /// Seconds before a recording starts: 0, 3 or 5.
    pub countdown: u8,
    /// The colour and the width a mark is drawn with (indexes into `INKS` and `WIDTHS`).
    pub ink: u8,
    pub width: u8,
}

pub const DELAYS: [u8; 3] = [0, 3, 5];

impl Default for Opts {
    fn default() -> Self {
        Self { kind: Kind::Shot, mode: Mode::Region, clip: true, save: true, notify: true, delay: 0, mic: true, countdown: 3, ink: 0, width: 1 }
    }
}

impl Opts {
    #[must_use]
    pub fn to_text(self) -> String {
        let b = |v: bool| u8::from(v);
        format!(
            "kind={}\nmode={}\nclip={}\nsave={}\nnotify={}\ndelay={}\nmic={}\ncountdown={}\nink={}\nwidth={}\n",
            if self.kind == Kind::Rec { "rec" } else { "shot" },
            match self.mode {
                Mode::Region => "region",
                Mode::Window => "window",
                Mode::Full => "full",
            },
            b(self.clip),
            b(self.save),
            b(self.notify),
            self.delay,
            b(self.mic),
            self.countdown,
            self.ink,
            WIDTHS[usize::from(self.width) % WIDTHS.len()]
        )
    }

    /// What `to_text` wrote; a line that is missing or makes no sense leaves the default.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut o = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.trim().split_once('=') else { continue };
            let flag = |d: bool| match v {
                "1" => true,
                "0" => false,
                _ => d,
            };
            let secs = |d: u8| v.parse::<u8>().ok().filter(|s| DELAYS.contains(s)).unwrap_or(d);
            match k {
                "kind" => o.kind = if v == "rec" { Kind::Rec } else { Kind::Shot },
                "mode" => o.mode = match v { "window" => Mode::Window, "full" => Mode::Full, _ => Mode::Region },
                "clip" => o.clip = flag(o.clip),
                "save" => o.save = flag(o.save),
                "notify" => o.notify = flag(o.notify),
                "delay" => o.delay = secs(o.delay),
                "mic" => o.mic = flag(o.mic),
                "countdown" => o.countdown = secs(o.countdown),
                "ink" => o.ink = v.parse().ok().filter(|&i| usize::from(i) < INKS.len()).unwrap_or(o.ink),
                "width" => o.width = WIDTHS.iter().position(|w| w.to_string() == v).map_or(o.width, |i| i as u8),
                _ => {}
            }
        }
        o
    }

    /// The seconds the current kind waits before it acts.
    #[must_use]
    pub const fn wait(&self) -> u8 {
        if matches!(self.kind, Kind::Rec) { self.countdown } else { self.delay }
    }

    /// The switches of the popover for the current kind: label, sub label, state.
    #[must_use]
    pub fn switches(&self) -> Vec<(String, String, bool)> {
        if self.kind == Kind::Rec {
            vec![(
                t!("Микрофон", "Microphone", ja: "マイク", pt: "Microfone", zh: "麦克风").into(),
                t!("Записывает ваш голос", "Records your voice", ja: "音声を録音します", pt: "Grava sua voz", zh: "录制你的声音").into(),
                self.mic,
            )]
        } else {
            vec![
                (
                    t!("Копировать в буфер", "Copy to clipboard", ja: "クリップボードにコピー", pt: "Copiar para a área de transferência", zh: "复制到剪贴板").into(),
                    t!("Сразу вставляйте куда угодно", "Paste it anywhere right away", ja: "すぐにどこにでも貼り付けられます", pt: "Cole em qualquer lugar na hora", zh: "可立即粘贴到任何地方").into(),
                    self.clip,
                ),
                (
                    t!("Сохранять в «Снимки экрана»", "Save to Screenshots", ja: "スクリーンショットに保存", pt: "Salvar em Capturas de tela", zh: "保存到截图文件夹").into(),
                    t!("Изображения › Снимки экрана, PNG", "Pictures › Screenshots, as PNG", ja: "ピクチャ › スクリーンショット、PNG 形式", pt: "Imagens › Capturas de tela, em PNG", zh: "图片 › 屏幕截图，PNG 格式").into(),
                    self.save,
                ),
                (
                    t!("Показывать уведомление", "Show a notification", ja: "通知を表示", pt: "Mostrar uma notificação", zh: "显示通知").into(),
                    t!("С превью и быстрыми действиями", "With a preview and quick actions", ja: "プレビューとクイック操作つき", pt: "Com pré-visualização e ações rápidas", zh: "带预览和快捷操作").into(),
                    self.notify,
                ),
            ]
        }
    }

    pub fn toggle(&mut self, i: usize) {
        match (self.kind, i) {
            (Kind::Rec, 0) => self.mic = !self.mic,
            (Kind::Shot, 0) => self.clip = !self.clip,
            (Kind::Shot, 1) => self.save = !self.save,
            (Kind::Shot, 2) => self.notify = !self.notify,
            _ => {}
        }
    }

    pub fn set_wait(&mut self, secs: u8) {
        if self.kind == Kind::Rec { self.countdown = secs } else { self.delay = secs }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the controls

/// What on the chrome can be pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ctl {
    Kind(Kind),
    Mode(Mode),
    Gear,
    Close,
    /// The `x` of the action bar.
    Cancel,
    /// A mark-up tool, the button of the colours and widths, a colour and a width of its popover (indexes), and Undo.
    Tool(Tool),
    Palette,
    Ink(usize),
    Width(usize),
    Undo,
    /// The picture stays on the screen, on top of the windows; and the text that is in it.
    Pin,
    Text,
    Copy,
    /// Done (a screenshot) or Record.
    Go,
    Switch(usize),
    Wait(usize),
    /// The strip of windows as a whole (it takes the press and does nothing), one of its cards (an index into `Snip::strip`),
    /// and the "Record the full screen" button of its empty state.
    Strip,
    Pick(usize),
    ToFull,
}

/// What a pointer press landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Ctl(Ctl),
    /// A part of the chrome that is no button: it takes the press and does nothing.
    Chrome,
    /// Open screen: the picker's own business.
    Canvas,
}

/// What the host has to do after an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    Cancel,
    Capture { copy_only: bool },
    /// Like Done, with a file whatever the popover says (Ctrl+S).
    Save,
    Pin,
    Text,
    /// A card of the strip was picked (an index into `Snip::strip`): the host brings the window and takes it.
    Window(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Esc,
    Enter,
    Char(char),
    /// Tab, backwards with Shift.
    Tab { back: bool },
    Space,
    /// A letter with Ctrl; Ctrl+Shift+Z comes as `Y`.
    Ctrl(char),
}

/// Where the chrome of one monitor stands, DIPs of that monitor.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub size: (f32, f32),
    pub tool: Option<Rect>,
    pub pop: Option<Rect>,
    pub bar: Option<Rect>,
    /// The action bar shows icons alone (the monitor is too narrow for the words), and where the lines between its groups are.
    pub narrow: bool,
    pub seps: Vec<f32>,
    /// The popover of the colours and widths.
    pub palette: Option<Rect>,
    pub items: Vec<(Ctl, Rect)>,
    /// The size label, above the selection.
    pub label: Option<Rect>,
    /// The strip of windows, the part of it the cards scroll in, each card (its index into `Snip::strip`) where it stands now, and
    /// how far they can scroll.
    pub strip: Option<Rect>,
    pub view: Option<Rect>,
    pub cards: Vec<(usize, Rect)>,
    pub scroll_max: f32,
}

impl Layout {
    #[must_use]
    pub fn rect_of(&self, c: Ctl) -> Option<Rect> {
        self.items.iter().find(|(k, _)| *k == c).map(|(_, r)| *r)
    }

    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        if let Some((c, _)) = self.items.iter().rev().find(|(_, r)| r.contains(x, y)) {
            return Hit::Ctl(*c);
        }
        if [self.pop, self.tool, self.bar, self.palette].into_iter().flatten().any(|r| r.contains(x, y)) {
            return Hit::Chrome;
        }
        Hit::Canvas
    }
}

pub const TOOL_W: f32 = 550.0;
pub const TOOL_H: f32 = 48.0;
pub const TOOL_TOP: f32 = 16.0;
const POP_W: f32 = 300.0;
const KINDS: [Kind; 2] = [Kind::Shot, Kind::Rec];
const MODES: [Mode; 3] = [Mode::Region, Mode::Window, Mode::Full];

const F_MODE: Font = Font::new(12.5, 500);
const F_GO: Font = Font::new(12.5, 600);
const F_KBD: Font = Font::new(10.5, 600);
const F_LABEL: Font = Font::new(12.0, 600).tabular();
const F_COORD: Font = Font::new(11.5, 600).tabular();
const F_HINT: Font = Font::new(12.0, 400);
const F_TITLE: Font = Font::new(11.0, 600).tracking(0.05);
const F_SUB: Font = Font::new(11.5, 400);
const F_SEG: Font = Font::new(12.0, 500);
const F_ATK: Font = Font::new(11.0, 500);
const F_FOOT: Font = Font::new(12.0, 400);
const F_HEAD: Font = Font::new(12.0, 600);
const F_CARD: Font = Font::new(12.0, 500);
const F_TAG: Font = Font::new(11.0, 500);
const F_BODY: Font = Font::new(13.0, 400);
const F_BTN: Font = Font::new(13.0, 500);
const F_TIP: Font = Font::new(12.0, 500);
/// The strip (`.shpick`): 20 from the bottom, 10 / 12 / 12 of padding, a 32 high head, cards of 150 x 117 with 8 between, 1160 at most.
const STRIP_BOTTOM: f32 = 20.0;
const STRIP_MAX: f32 = 1160.0;
const STRIP_HEAD: f32 = 32.0;
const CARD_W: f32 = 150.0;
const CARD_H: f32 = 117.0;
const CARD_GAP: f32 = 8.0;
/// The height the scrollbar takes under the cards when they do not all fit.
const SCROLL_H: f32 = 10.0;

const INK: Rgba = Rgba::css(236, 238, 244, 1.0);
const DIM_INK: Rgba = Rgba::css(163, 169, 184, 1.0);
const SOFT_INK: Rgba = Rgba::css(201, 205, 216, 1.0);
const MUTED: Rgba = Rgba::css(138, 144, 162, 1.0);
const TITLE_INK: Rgba = Rgba::css(111, 116, 134, 1.0);
const SCRIM: Rgba = Rgba::css(5, 7, 12, 0.5);
const PLATE: Rgba = Rgba::css(12, 13, 18, 0.9);
const RED: Rgba = Rgba::hex(0xe5484d);

// icons on the 24 grid, from the mockup
const I_SHOT: &str = "M4 8h3l2-3h6l2 3h3v11H4zM12 16.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z";
const I_REC: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z";
const I_REGION: &str = "M8 4H4v4M16 4h4v4M8 20H4v-4M16 20h4v-4";
const I_WINDOW: &str = "M4 5h16v14H4zM4 9h16";
const I_FULL: &str = "M4 5h16v12H4zM9 21h6M12 17v4";
const I_X: &str = "M7 7l10 10M17 7L7 17";
const I_COPY: &str = "M8 8h11v11H8zM5 15V5h10";
const I_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const I_UNDO: &str = "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3";
const I_PIN: &str = "M12 16.5V21M9 3.5h6l-.8 5.5 3.3 3.5v2h-11v-2L9.8 9z";
const I_TEXT: &str = "M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16M8.5 9h7M12 9v6.5";
/// How long the pointer rests on a button before its hint comes.
const TIP_MS: u64 = 450;

pub(crate) fn accent() -> Rgba {
    Rgba::colorref(pal().accent)
}

fn mode_label(m: Mode) -> &'static str {
    match m {
        Mode::Region => t!("Область", "Region", ja: "範囲", pt: "Região", zh: "区域"),
        Mode::Window => t!("Окно", "Window", ja: "ウィンドウ", pt: "Janela", zh: "窗口"),
        Mode::Full => t!("Весь экран", "Full screen", ja: "全画面", pt: "Tela cheia", zh: "全屏"),
    }
}

fn hint_text(kind: Kind, mode: Mode) -> &'static str {
    match (kind, mode) {
        (Kind::Shot, Mode::Region) => t!("Выделите область мышью · Esc — отмена", "Drag to select an area · Esc to cancel", ja: "ドラッグして範囲を選択 · Esc でキャンセル", pt: "Arraste para selecionar uma área · Esc para cancelar", zh: "拖动选择区域 · Esc 取消"),
        (Kind::Shot, Mode::Window) => t!("Щёлкните окно, чтобы снять его", "Click a window to capture it", ja: "ウィンドウをクリックして撮影", pt: "Clique em uma janela para capturá-la", zh: "点击窗口进行截图"),
        (Kind::Shot, Mode::Full) => t!("Щёлкните или нажмите Enter, чтобы снять экран", "Click or press Enter to capture the screen", ja: "クリックまたは Enter で画面を撮影", pt: "Clique ou pressione Enter para capturar a tela", zh: "点击或按 Enter 截取屏幕"),
        (Kind::Rec, Mode::Region) => t!("Выделите область для записи · Esc — отмена", "Drag to select an area to record · Esc to cancel", ja: "ドラッグして録画する範囲を選択 · Esc でキャンセル", pt: "Arraste para selecionar a área a gravar · Esc para cancelar", zh: "拖动选择录制区域 · Esc 取消"),
        (Kind::Rec, Mode::Window) => t!("Щёлкните окно, чтобы записать его", "Click a window to record it", ja: "ウィンドウをクリックして録画", pt: "Clique em uma janela para gravá-la", zh: "点击窗口开始录制"),
        (Kind::Rec, Mode::Full) => t!("Щёлкните или нажмите Enter, чтобы записать весь экран", "Click or press Enter to record the whole screen", ja: "クリックまたは Enter で画面全体を録画", pt: "Clique ou pressione Enter para gravar a tela inteira", zh: "点击或按 Enter 录制整个屏幕"),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the picker

/// A value that follows a target with a CSS transition, by what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ani {
    Hover(Ctl),
    /// 1 when a toolbar button is the chosen one (its ink is white).
    Tint(Ctl),
    Switch(usize),
    KindX,
    ModeX,
    /// The highlight of Window mode gliding between windows (left, top, width, height in device pixels).
    WinL,
    WinT,
    WinW,
    WinH,
    /// 1 while the window of a strip card is the one pointed at (on the card or on the screen), and while the card is pressed.
    Lit(usize),
    Press(usize),
}

struct Drag {
    /// `None`: a new selection.
    grip: Option<Grip>,
    /// The last of the marks is being drawn.
    mark: bool,
    from: (i32, i32),
    orig: IRect,
}

/// The state of one picker, shared by all of its windows.
pub struct Snip {
    pub mons: Vec<Mon>,
    pub wins: Vec<Win>,
    pub opts: Opts,
    pub sel: Option<IRect>,
    pub cur: Option<(i32, i32)>,
    pub opts_open: bool,
    /// The monitor the toolbar is on.
    pub active: usize,
    hover: Option<usize>,
    hot: Option<Ctl>,
    /// When the pointer came to `hot`: its hint shows a moment later.
    hot_at: u64,
    /// The button of the action bar the keyboard is on.
    focus: Option<Ctl>,
    drag: Option<Drag>,
    /// What is drawn on the picture, and what Undo took back (Ctrl+Y brings it again).
    marks: Vec<Mark>,
    undone: Vec<Mark>,
    tool: Option<Tool>,
    palette: bool,
    palette_at: u64,
    ani: HashMap<Ani, Transition>,
    opened: u64,
    tool_at: u64,
    bar_at: Option<u64>,
    pop_at: u64,
    flash: Option<u64>,
    closing: Option<u64>,
    /// A countdown is running over the picker (a recording about to start): the action bar goes away, as in the mockup.
    pub counting: bool,
    pub dirty: bool,
    /// The strip of windows (Window mode), the pictures the host made of them, and those pictures on this device.
    pub strip: Vec<PickWin>,
    thumbs: HashMap<isize, Thumb>,
    pics: RefCell<HashMap<isize, Picture>>,
    /// The card the pointer is on, how far the cards are scrolled (DIPs), when the strip came up, whether it is up, and whether the
    /// pointer is on it (the screen under it is then not pointed at).
    strip_hover: Option<usize>,
    scroll: f32,
    strip_at: u64,
    strip_up: bool,
    on_strip: bool,
}

fn dur(ms: u32) -> f32 {
    anim::timing(style::anim(), ms, 0).0 as f32
}

/// CSS `animation` progress at `now` for one that began at `at` and lasts `ms` (0..1; an animation mode of Off finishes at once).
fn prog(at: u64, now: u64, ms: u32) -> f32 {
    let d = dur(ms);
    if d <= 0.0 { 1.0 } else { (now.saturating_sub(at) as f32 / d).clamp(0.0, 1.0) }
}

impl Snip {
    #[must_use]
    pub fn new(mons: Vec<Mon>, wins: Vec<Win>, opts: Opts, active: usize, now: u64) -> Self {
        let mut s = Self {
            mons, wins, opts, sel: None, cur: None, opts_open: false, active, hover: None, hot: None, hot_at: now, focus: None, drag: None, ani: HashMap::new(),
            marks: Vec::new(), undone: Vec::new(), tool: None, palette: false, palette_at: now,
            opened: now, tool_at: now, bar_at: None, pop_at: now, flash: None, closing: None, counting: false, dirty: true,
            strip: Vec::new(), thumbs: HashMap::new(), pics: RefCell::new(HashMap::new()), strip_hover: None, scroll: 0.0, strip_at: now, strip_up: false, on_strip: false,
        };
        if opts.mode == Mode::Full {
            s.sel = s.mons.get(active).map(|m| m.rect);
            s.bar_at = Some(now);
        }
        s.snap_toolbar();
        s
    }

    fn snap_toolbar(&mut self) {
        let (k, m) = (self.opts.kind, self.opts.mode);
        self.ani.insert(Ani::KindX, Transition::new(if k == Kind::Rec { 40.0 } else { 0.0 }));
        self.ani.insert(Ani::ModeX, Transition::new(MODES.iter().position(|&x| x == m).unwrap_or(0) as f32 * 112.0));
        for kk in KINDS {
            self.ani.insert(Ani::Tint(Ctl::Kind(kk)), Transition::new(f32::from(kk == k)));
        }
        for mm in MODES {
            self.ani.insert(Ani::Tint(Ctl::Mode(mm)), Transition::new(f32::from(mm == m)));
        }
    }

    fn go(&mut self, key: Ani, to: f32, now: u64, ms: u32, ease: anim::CubicBezier) {
        let (d, _) = anim::timing(style::anim(), ms, 0);
        self.ani.entry(key).or_insert_with(|| Transition::new(to)).set(to, now, d, 0, ease);
        self.dirty = true;
    }

    fn val(&self, key: Ani, now: u64) -> f32 {
        self.ani.get(&key).map_or(0.0, |t| t.value(now))
    }

    #[must_use]
    pub fn ready(&self) -> bool {
        self.sel.is_some() && self.drag.is_none()
    }

    /// The region that would be taken now.
    #[must_use]
    pub fn target(&self) -> Option<IRect> {
        self.sel
    }

    #[must_use]
    pub fn mon_rect(&self, i: usize) -> IRect {
        self.mons.get(i).map_or_else(IRect::default, |m| m.rect)
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the strip of windows

    /// The strip's cards (set once the windows are listed; the host fills in their icons and pictures as it gets them).
    pub fn set_strip(&mut self, strip: Vec<PickWin>, now: u64) {
        self.strip = strip;
        self.thumbs.clear();
        self.pics.borrow_mut().clear();
        self.scroll = 0.0;
        self.sync_strip(now);
    }

    /// A card's picture arrived.
    pub fn set_thumb(&mut self, hwnd: isize, t: Thumb) {
        self.pics.borrow_mut().remove(&hwnd);
        self.thumbs.insert(hwnd, t);
        self.dirty = true;
    }

    /// A card's icon (an `HICON`) and gradient colour arrived.
    pub fn set_icon(&mut self, hwnd: isize, icon: isize, tint: Option<Rgba>) {
        if let Some(w) = self.strip.iter_mut().find(|w| w.hwnd == hwnd) {
            (w.icon, w.tint) = (icon, tint);
            self.dirty = true;
        }
    }

    /// The cards the strip shows: a recording only takes what is on this screen.
    fn shown(&self) -> Vec<usize> {
        (0..self.strip.len()).filter(|&i| self.opts.kind == Kind::Shot || !matches!(self.strip[i].at, Where::Monitor(_))).collect()
    }

    /// The strip is up: Window mode with nothing chosen yet, the popover and the countdown out of the way. A recording that has no
    /// window to take still shows it (its empty state offers the whole screen); a screenshot with none has nothing to offer.
    #[must_use]
    pub fn strip_on(&self) -> bool {
        self.opts.mode == Mode::Window && self.sel.is_none() && !self.counting && !self.opts_open && (self.opts.kind == Kind::Rec || !self.strip.is_empty())
    }

    /// The strip comes up with its slide each time it appears (`shpickIn`).
    fn sync_strip(&mut self, now: u64) {
        let up = self.strip_on();
        if up && !self.strip_up {
            self.strip_at = now;
        }
        self.strip_up = up;
        if !up {
            self.strip_hover = None;
            self.on_strip = false;
        }
        self.sync_lit(now);
    }

    /// The cards of the windows that are pointed at (on their card or on the screen) light up (`.14s`).
    fn sync_lit(&mut self, now: u64) {
        let hw = self.hover.and_then(|h| self.wins.get(h)).map_or(0, |w| w.hwnd);
        let (d, _) = anim::timing(style::anim(), 140, 0);
        for i in 0..self.strip.len() {
            let on = self.strip_hover == Some(i) || (hw != 0 && self.strip[i].hwnd == hw);
            self.ani.entry(Ani::Lit(i)).or_insert_with(|| Transition::new(0.0)).set(f32::from(on), now, d, 0, EASE);
        }
        self.dirty = true;
    }

    /// The strip's size: the box, all the cards in a row, and the part of it the cards show in.
    fn strip_dims(n: usize, screen_w: f32) -> (f32, f32, f32) {
        let content = n as f32 * CARD_W + n.saturating_sub(1) as f32 * CARD_GAP;
        let w = (24.0 + content).min(STRIP_MAX).min(screen_w - 24.0).max(24.0);
        (w, content, w - 24.0)
    }

    /// The pointer is on the strip (the wheel moves its cards).
    #[must_use]
    pub const fn over_strip(&self) -> bool {
        self.on_strip
    }

    /// A card was picked and its window is the selection, as if it had been clicked on the screen.
    pub fn choose(&mut self, r: IRect, now: u64) {
        self.sel = Some(r);
        self.hover = None;
        self.sync_strip(now);
    }

    /// The wheel over the strip moves the cards sideways.
    pub fn scroll_by(&mut self, dx: f32) {
        let Some(m) = self.mons.get(self.active) else { return };
        let (_, content, view) = Self::strip_dims(self.shown().len(), m.rect.w() as f32 / m.scale);
        self.scroll = (self.scroll + dx).clamp(0.0, (content - view).max(0.0));
        self.dirty = true;
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the marks

    /// The selection can be marked up: a screenshot of a region that is taken from the picture on the screen. After a delay the
    /// screen is taken anew, and marks made on this picture would land on another one.
    #[must_use]
    pub fn marking(&self) -> bool {
        self.opts.kind == Kind::Shot && self.opts.mode == Mode::Region && self.opts.delay == 0
    }

    /// The marks that show, which are the ones that go into the picture.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        if self.marking() { &self.marks } else { &[] }
    }

    /// The tool that a press inside the selection draws with.
    #[must_use]
    pub fn tool(&self) -> Option<Tool> {
        self.tool.filter(|_| self.marking())
    }

    /// The squares of the hidden parts that were drawn or changed, from the frozen pictures of the monitors.
    pub fn hide_parts(&mut self, frozen: &[Vec<u32>]) {
        for m in self.marks.iter_mut().filter(|m| m.tool == Tool::Blur && m.cells.as_ref().is_none_or(|c| c.r != m.rect())) {
            let i = mon_at(&self.mons, m.pts[0]);
            m.cells = frozen.get(i).and_then(|px| Cells::of(px, self.mons[i].rect, m.rect(), self.mons[i].scale));
        }
    }

    fn drop_marks(&mut self) {
        self.marks.clear();
        self.undone.clear();
        self.palette = false;
    }

    /// Undo takes back the last mark, redo brings the last one taken back again.
    fn undo(&mut self, redo: bool) {
        let (from, to) = if redo { (&mut self.undone, &mut self.marks) } else { (&mut self.marks, &mut self.undone) };
        to.extend(from.pop());
        if self.marks.is_empty() && self.focus == Some(Ctl::Undo) {
            self.focus = Some(Ctl::Palette); // the button goes away with the last mark
        }
    }

    /// The buttons of the action bar from left to right, as Tab goes through them; those of the open popover come after its button.
    fn stops(&self) -> Vec<Ctl> {
        let mut v = vec![Ctl::Cancel];
        if self.marking() {
            v.extend(TOOLS.map(Ctl::Tool));
            v.push(Ctl::Palette);
            if self.palette {
                v.extend((0..INKS.len()).map(Ctl::Ink));
                v.extend((0..WIDTHS.len()).map(Ctl::Width));
            }
            if !self.marks.is_empty() {
                v.push(Ctl::Undo);
            }
        }
        if self.opts.kind == Kind::Shot {
            v.extend([Ctl::Pin, Ctl::Text, Ctl::Copy]);
        }
        v.push(Ctl::Go);
        v
    }

    /// Whether the pointer is over a selection that can be dragged about (a region).
    #[must_use]
    pub fn editable(&self) -> bool {
        self.sel.is_some() && self.opts.mode == Mode::Region && self.drag.is_none()
    }

    pub fn set_kind(&mut self, k: Kind, now: u64) {
        if self.opts.kind == k {
            return;
        }
        self.opts.kind = k;
        self.palette = false;
        self.focus = None;
        self.go(Ani::KindX, if k == Kind::Rec { 40.0 } else { 0.0 }, now, 320, SPRING);
        for kk in KINDS {
            self.go(Ani::Tint(Ctl::Kind(kk)), f32::from(kk == k), now, 160, EASE);
        }
        if self.opts_open {
            self.pop_at = now; // the popover shows the other kind's switches
        }
        if self.ready() {
            self.bar_at = Some(now);
        }
        self.scroll = 0.0;
        self.sync_strip(now);
    }

    pub fn set_mode(&mut self, m: Mode, now: u64) {
        self.opts.mode = m;
        self.sel = if m == Mode::Full { Some(self.mon_rect(self.active)) } else { None };
        self.drop_marks();
        self.focus = None;
        self.hover = None;
        self.drag = None;
        self.bar_at = self.sel.map(|_| now);
        self.go(Ani::ModeX, MODES.iter().position(|&x| x == m).unwrap_or(0) as f32 * 112.0, now, 320, SPRING);
        for mm in MODES {
            self.go(Ani::Tint(Ctl::Mode(mm)), f32::from(mm == m), now, 160, EASE);
        }
        self.sync_strip(now);
    }

    /// The window under `p` as the highlight shows it: its frame, kept to the monitor the pointer is on.
    fn win_rect(&self, i: usize, p: (i32, i32)) -> Option<IRect> {
        self.wins.get(i)?.rect.intersect(self.mon_rect(mon_at(&self.mons, p)))
    }

    /// Where the highlight of Window mode is going, in device pixels.
    fn hover_rect(&self) -> Option<IRect> {
        if let Some(w) = self.strip_hover.and_then(|i| self.strip.get(i)) {
            // a card is pointed at: its window is outlined where it is (on its own monitor), whatever covers it
            return w.rect.intersect(self.mon_rect(mon_at(&self.mons, ((w.rect.l + w.rect.r) / 2, (w.rect.t + w.rect.b) / 2))));
        }
        let (i, p) = (self.hover?, self.cur?);
        self.win_rect(i, p)
    }

    pub fn move_to(&mut self, p: (i32, i32), now: u64) {
        if self.cur == Some(p) {
            return;
        }
        self.cur = Some(p);
        self.dirty = true;
        if let Some(d) = &self.drag {
            let mon = self.mon_rect(mon_at(&self.mons, d.from));
            if let (true, Some(s), Some(m)) = (d.mark, self.sel, self.marks.last_mut()) {
                return m.draw_to((p.0.clamp(s.l, s.r), p.1.clamp(s.t, s.b)));
            }
            self.sel = Some(match d.grip {
                None => drag_new(d.from, p, mon),
                Some(g) => drag_grip(d.orig, g, (p.0 - d.from.0, p.1 - d.from.1), mon),
            });
            return;
        }
        match self.opts.mode {
            Mode::Window if self.on_strip => {}
            Mode::Window => {
                let h = window_at(&self.wins, p).filter(|&i| self.win_rect(i, p).is_some());
                if h != self.hover || h.is_some() {
                    let changed = h != self.hover;
                    self.hover = h;
                    if let Some(r) = self.hover_rect() {
                        self.glide(r, now);
                    }
                    if changed {
                        self.sync_lit(now);
                    }
                }
            }
            Mode::Full => self.sel = Some(self.mon_rect(mon_at(&self.mons, p))),
            Mode::Region => {}
        }
    }

    /// The highlight moves to `r` (`.shsel.anim`: left, top, width, height over .32 s, the first sight does not glide).
    fn glide(&mut self, r: IRect, now: u64) {
        let had = self.ani.contains_key(&Ani::WinL);
        let pairs = [(Ani::WinL, r.l), (Ani::WinT, r.t), (Ani::WinW, r.w()), (Ani::WinH, r.h())];
        for (k, v) in pairs {
            if had {
                self.go(k, v as f32, now, 320, SPRING);
            } else {
                self.ani.insert(k, Transition::new(v as f32));
            }
        }
        self.dirty = true;
    }

    /// The window highlight that is showing: `None` when no window is under the pointer.
    fn showing(&self, now: u64) -> Option<IRect> {
        if let Some(s) = self.sel {
            return Some(s);
        }
        if self.opts.mode != Mode::Window || (self.hover.is_none() && self.strip_hover.is_none()) {
            return None;
        }
        let v = |k| self.val(k, now);
        let (l, t, w, h) = (v(Ani::WinL), v(Ani::WinT), v(Ani::WinW), v(Ani::WinH));
        Some(IRect::new(l.round() as i32, t.round() as i32, (l + w).round() as i32, (t + h).round() as i32))
    }

    pub fn press(&mut self, p: (i32, i32), hit: Hit, now: u64) -> Act {
        self.cur = Some(p);
        self.dirty = true;
        self.focus = None;
        match hit {
            Hit::Ctl(c) => {
                if let Ctl::Pick(i) = c {
                    self.go(Ani::Press(i), 1.0, now, 140, SPRING);
                }
                return self.click(c, now);
            }
            Hit::Chrome => return Act::None,
            Hit::Canvas => {}
        }
        if self.opts_open {
            self.opts_open = false;
            self.sync_strip(now);
            return Act::None;
        }
        if std::mem::take(&mut self.palette) {
            return Act::None;
        }
        let mon = mon_at(&self.mons, p);
        match self.opts.mode {
            Mode::Full => {
                self.sel = Some(self.mon_rect(mon));
                return Act::Capture { copy_only: false };
            }
            Mode::Window => {
                let Some(i) = window_at(&self.wins, p).filter(|&i| self.win_rect(i, p).is_some()) else { return Act::None };
                self.sel = self.win_rect(i, p);
                return Act::Capture { copy_only: false };
            }
            Mode::Region => {}
        }
        if mon != self.active {
            self.active = mon;
            self.tool_at = now;
        }
        self.bar_at = None;
        self.drag = Some(match (self.grip_at(p), self.tool()) {
            (Some(Grip::Move), Some(t)) => {
                self.marks.push(Mark::new(t, INKS[usize::from(self.opts.ink)], WIDTHS[usize::from(self.opts.width)], p));
                Drag { grip: None, mark: true, from: p, orig: IRect::default() }
            }
            (Some(g), _) => Drag { grip: Some(g), mark: false, from: p, orig: self.sel.unwrap_or_default() },
            (None, _) => {
                self.sel = None;
                self.drop_marks();
                Drag { grip: None, mark: false, from: p, orig: IRect::default() }
            }
        });
        Act::None
    }

    /// The handle or the body of the selection under a point (device pixels).
    #[must_use]
    pub fn grip_at(&self, p: (i32, i32)) -> Option<Grip> {
        let s = self.sel.filter(|_| self.opts.mode == Mode::Region)?;
        let k = self.mons[mon_at(&self.mons, (s.l, s.t))].scale;
        let reach = (5.0 + 3.0) * k;
        for (g, fx, fy) in HANDLES {
            let (hx, hy) = (s.l as f32 + s.w() as f32 * fx, s.t as f32 + s.h() as f32 * fy);
            if (p.0 as f32 - hx).abs() <= reach && (p.1 as f32 - hy).abs() <= reach {
                return Some(g);
            }
        }
        s.contains(p).then_some(Grip::Move)
    }

    pub fn release(&mut self, now: u64) {
        for i in 0..self.strip.len() {
            if self.ani.get(&Ani::Press(i)).is_some_and(|t| t.target() > 0.5) {
                self.go(Ani::Press(i), 0.0, now, 140, SPRING);
            }
        }
        let Some(d) = self.drag.take() else { return };
        self.dirty = true;
        let k = self.mons[mon_at(&self.mons, d.from)].scale;
        if d.mark {
            self.bar_at = Some(now);
            if self.marks.last().is_some_and(|m| m.tiny(k)) {
                self.marks.pop();
            } else {
                self.undone.clear();
            }
            return;
        }
        // a click that dragged nothing (under 6 DIPs each way) is no selection
        if d.grip.is_none() && self.sel.is_none_or(|s| (s.w() as f32) < 6.0 * k || (s.h() as f32) < 6.0 * k) {
            self.sel = None;
            return;
        }
        self.bar_at = Some(now);
    }

    fn click(&mut self, c: Ctl, now: u64) -> Act {
        self.dirty = true;
        match c {
            Ctl::Kind(k) => self.set_kind(k, now),
            Ctl::Mode(m) => self.set_mode(m, now),
            Ctl::Gear => {
                self.opts_open = !self.opts_open;
                self.palette = false;
                self.pop_at = now;
                self.sync_strip(now);
            }
            Ctl::Strip => {}
            Ctl::Pick(i) => return Act::Window(i),
            Ctl::ToFull => self.set_mode(Mode::Full, now),
            Ctl::Close | Ctl::Cancel => return Act::Cancel,
            Ctl::Tool(t) => {
                self.tool = if self.tool == Some(t) { None } else { Some(t) };
                self.palette = false;
            }
            Ctl::Palette => {
                self.palette = !self.palette;
                self.palette_at = now;
            }
            Ctl::Ink(i) => self.opts.ink = i as u8,
            Ctl::Width(i) => self.opts.width = i as u8,
            Ctl::Undo => self.undo(false),
            Ctl::Pin => return Act::Pin,
            Ctl::Text => return Act::Text,
            Ctl::Copy => return Act::Capture { copy_only: true },
            Ctl::Go => return Act::Capture { copy_only: false },
            Ctl::Switch(i) => {
                self.opts.toggle(i);
                let on = self.opts.switches().get(i).is_some_and(|s| s.2);
                self.go(Ani::Switch(i), f32::from(on), now, 200, SPRING);
            }
            Ctl::Wait(i) => self.opts.set_wait(DELAYS[i.min(2)]),
        }
        Act::None
    }

    pub fn key(&mut self, k: Key, now: u64) -> Act {
        self.dirty = true;
        match k {
            Key::Esc if self.opts_open => {
                self.opts_open = false;
                self.sync_strip(now);
            }
            Key::Esc if self.palette => {
                self.palette = false;
                self.focus = self.focus.map(|_| Ctl::Palette);
            }
            // a chosen region goes first, with its marks (Full screen is chosen by itself, so there is nothing to let go of)
            Key::Esc if self.sel.is_some() && self.opts.mode == Mode::Region && !self.counting => {
                (self.sel, self.drag, self.bar_at, self.focus) = (None, None, None, None);
                self.drop_marks();
            }
            Key::Esc => return Act::Cancel,
            Key::Enter | Key::Space if self.focus.is_some() && self.ready() => {
                if let Some(c) = self.focus {
                    return self.click(c, now);
                }
            }
            Key::Enter if self.sel.is_some() => return Act::Capture { copy_only: false },
            Key::Enter | Key::Space => {}
            Key::Tab { back } if self.ready() => {
                let v = self.stops();
                let at = self.focus.and_then(|f| v.iter().position(|&c| c == f));
                self.focus = Some(v[at.map_or(if back { v.len() - 1 } else { 0 }, |i| (i + if back { v.len() - 1 } else { 1 }) % v.len())]);
            }
            Key::Tab { .. } => {}
            Key::Ctrl(c) if self.drag.is_none() => match c.to_ascii_lowercase() {
                'z' if self.marking() => self.undo(false),
                'y' if self.marking() => self.undo(true),
                'c' if self.ready() && self.opts.kind == Kind::Shot => return Act::Capture { copy_only: true },
                's' if self.ready() && self.opts.kind == Kind::Shot => return Act::Save,
                _ => {}
            },
            Key::Ctrl(_) => {}
            Key::Char(c) => match c.to_ascii_lowercase() {
                'v' => self.set_kind(Kind::Rec, now),
                's' => self.set_kind(Kind::Shot, now),
                'r' => self.set_mode(Mode::Region, now),
                'w' => self.set_mode(Mode::Window, now),
                'f' => self.set_mode(Mode::Full, now),
                _ => {}
            },
        }
        Act::None
    }

    /// The pointer is over `c` (or over none).
    pub fn point_at(&mut self, c: Option<Ctl>, now: u64) {
        let on = matches!(c, Some(Ctl::Strip | Ctl::Pick(_) | Ctl::ToFull));
        let card = if let Some(Ctl::Pick(i)) = c { Some(i) } else { None };
        if on != self.on_strip || card != self.strip_hover {
            self.on_strip = on;
            if on {
                self.hover = None; // the screen under the strip is not pointed at
            }
            self.strip_hover = card;
            if let Some(r) = self.hover_rect().filter(|_| card.is_some()) {
                self.glide(r, now);
            }
            self.sync_lit(now);
        }
        if self.hot == c {
            return;
        }
        if let Some(old) = self.hot {
            self.go(Ani::Hover(old), 0.0, now, 140, SPRING);
        }
        if let Some(new) = c {
            self.go(Ani::Hover(new), 1.0, now, 140, SPRING);
        }
        self.hot = c;
        self.hot_at = now;
    }

    pub fn flash(&mut self, now: u64) {
        self.flash = Some(now);
        self.opts_open = false;
        self.dirty = true;
    }

    pub fn close(&mut self, now: u64) {
        self.closing = Some(now);
        self.dirty = true;
    }

    /// How opaque the whole overlay is: it fades in over .18 s (`shIn`) and out over .16 s (`dmOut`).
    #[must_use]
    pub fn opacity(&self, now: u64) -> f32 {
        match self.closing {
            Some(at) => 1.0 - EASE.ease(prog(at, now, 160)),
            None => EASE.ease(prog(self.opened, now, 180)),
        }
    }

    /// Something moves: frames on every tick of the screen.
    #[must_use]
    pub fn busy(&self, now: u64) -> bool {
        let early = |at: u64, ms: u32| prog(at, now, ms) < 1.0;
        self.ani.values().any(|t| t.running(now))
            || early(self.opened, 180)
            || early(self.tool_at, 300)
            || self.bar_at.is_some_and(|a| early(a, 220))
            || (self.strip_up && early(self.strip_at, 280))
            || (self.opts_open && early(self.pop_at, 200))
            || (self.palette && early(self.palette_at, 160))
            || (self.ready() && self.hot.is_some() && now.saturating_sub(self.hot_at) < TIP_MS + 200)
            || self.flash.is_some_and(|a| early(a, 320))
            || self.closing.is_some_and(|a| early(a, 160))
    }

    /// The capture flash finished and the picker is ready to begin its close fade.
    #[must_use]
    pub fn flash_done(&self, now: u64) -> bool {
        self.closing.is_none() && self.flash.is_some_and(|a| prog(a, now, 320) >= 1.0)
    }

    /// The close fade reached opacity 0: the overlay windows can be destroyed now.
    #[must_use]
    pub fn closed(&self, now: u64) -> bool {
        self.closing.is_some_and(|a| prog(a, now, 160) >= 1.0)
    }
    // -----------------------------------------------------------------------------------------------------------------
    // layout

    /// The chrome of monitor `i`; `measure` is the text width in DIPs.
    pub fn layout(&self, i: usize, measure: &mut dyn FnMut(&str, Font) -> f32) -> Layout {
        let Some(m) = self.mons.get(i).copied() else { return Layout::default() };
        let (w, h) = (m.rect.w() as f32 / m.scale, m.rect.h() as f32 / m.scale);
        let mut lay = Layout { size: (w, h), ..Layout::default() };
        if i == self.active {
            // centred; on a monitor narrower than the toolbar (high scale) it keeps its right end, so Close stays on the screen
            let tool = Rect::new(((w - TOOL_W) / 2.0).round().min(w - TOOL_W), TOOL_TOP, TOOL_W, TOOL_H);
            let (kx, mx, gx) = (tool.x + 6.0, tool.x + 109.0, tool.x + 468.0);
            for (n, k) in KINDS.into_iter().enumerate() {
                lay.items.push((Ctl::Kind(k), Rect::new(kx + 3.0 + 40.0 * n as f32, tool.y + 7.0, 40.0, 34.0)));
            }
            for (n, md) in MODES.into_iter().enumerate() {
                lay.items.push((Ctl::Mode(md), Rect::new(mx + 3.0 + 112.0 * n as f32, tool.y + 7.0, 112.0, 34.0)));
            }
            lay.items.push((Ctl::Gear, Rect::new(gx, tool.y + 6.0, 36.0, 36.0)));
            lay.items.push((Ctl::Close, Rect::new(gx + 40.0, tool.y + 6.0, 36.0, 36.0)));
            lay.tool = Some(tool);
            if self.opts_open {
                let sw = self.opts.switches();
                let rows = sw.len() as f32;
                let pop = Rect::new(tool.x + TOOL_W - POP_W, tool.y + 56.0, POP_W, 8.0 + 24.0 + 44.0 * rows + 44.0 + 4.0 + 31.0 + 8.0);
                for n in 0..sw.len() {
                    lay.items.push((Ctl::Switch(n), Rect::new(pop.x + 8.0, pop.y + 32.0 + 44.0 * n as f32, POP_W - 16.0, 44.0)));
                }
                let y = pop.y + 32.0 + 44.0 * rows;
                let mut x = pop.x + POP_W - 8.0 - 10.0 - 2.0;
                for n in (0..3).rev() {
                    let bw = measure(wait_label(n, self.opts.kind), F_SEG) + 18.0;
                    x -= bw;
                    lay.items.push((Ctl::Wait(n), Rect::new(x, y + 9.0, bw, 26.0)));
                }
                lay.pop = Some(pop);
            }
        }
        if i == self.active && self.strip_on() {
            self.strip_layout(&mut lay, measure);
        }
        // the strip takes the bottom of the monitor: the label of a window above it does not go under it
        let free = lay.strip.map_or(h, |r| r.y - 8.0);
        if let Some(s) = self.sel.or_else(|| self.hover_rect())
            && let Some(vis) = s.intersect(m.rect)
        {
                let sd = vis.dip(m.rect, m.scale);
                let ready = self.ready();
                if ready && self.flash.is_none() && !self.counting {
                    self.bar_layout(&mut lay, sd, measure);
                }
                let lw = measure(&self.label_text(), F_LABEL) + 18.0;
                // above it, unless the action bar is there
                let taken = lay.bar.is_some_and(|b| b.y < sd.y && b.x < sd.x + lw);
                let ly = if sd.y >= 40.0 && self.opts.mode != Mode::Full && !taken { (sd.y - 32.0).min(free - 24.0) } else { (sd.y + 8.0).max(8.0) };
                lay.label = Some(Rect::new(sd.x, ly, lw, 24.0));
        }
        lay
    }

    /// The action bar of the selection `sd`: 12 below it, else 12 above, else (both ends of the monitor are taken) inside at its foot;
    /// its right end is the selection's. The words go when the monitor has no room for them.
    fn bar_layout(&self, lay: &mut Layout, sd: Rect, measure: &mut dyn FnMut(&str, Font) -> f32) {
        let (w, h) = lay.size;
        let rec = self.opts.kind == Kind::Rec;
        let enter = measure("Enter", F_KBD) + 10.0;
        let (copy, done) = (measure(copy_label(), F_MODE), measure(if rec { rec_label() } else { done_label() }, F_GO));
        let group = |c: Ctl| match c {
            Ctl::Cancel => 0,
            Ctl::Tool(_) | Ctl::Palette | Ctl::Undo => 1,
            _ => 2,
        };
        // each button's place from the bar's left end: groups stand 13 apart with a line between, the tools 2, the rest 4
        let plan = |narrow: bool| {
            let (mut items, mut seps, mut x): (Vec<(Ctl, f32, f32)>, Vec<f32>, f32) = (Vec::new(), Vec::new(), 4.0);
            for c in self.stops().into_iter().filter(|c| !matches!(c, Ctl::Ink(_) | Ctl::Width(_))) {
                if let Some(&(last, ..)) = items.last() {
                    if group(last) != group(c) && !rec {
                        seps.push(x + 6.0);
                        x += 13.0;
                    } else {
                        x += if group(c) == 1 { 2.0 } else { 4.0 };
                    }
                }
                let bw = match c {
                    Ctl::Copy if !narrow => 12.0 + 14.0 + 8.0 + copy + 12.0,
                    Ctl::Go if rec => 10.0 + 10.0 + 8.0 + done + 8.0 + enter + 12.0,
                    Ctl::Go if !narrow => 12.0 + 14.0 + 8.0 + done + 8.0 + enter + 12.0,
                    _ => 32.0,
                };
                items.push((c, x, bw));
                x += bw;
            }
            (items, seps, x + 4.0)
        };
        let mut p = plan(false);
        if p.2 + 16.0 > w && !rec {
            p = plan(true);
            lay.narrow = true;
        }
        let (items, seps, bw) = p;
        let right = sd.x + sd.w;
        let bx = |inset: f32| (right - if rec { 222.0 } else { bw + inset }).min(w - bw - 8.0).max(8.0);
        let below = sd.y + sd.h + 56.0 < h;
        let above = Rect::new(bx(0.0), sd.y - 52.0, bw, 40.0);
        // over the selection there may be no room, or the toolbar in the way
        let blocked = above.y < 8.0 || lay.tool.is_some_and(|t| above.y < t.y + t.h + 4.0 && above.x < t.x + t.w && above.x + above.w > t.x);
        let bar = if below {
            Rect { y: sd.y + sd.h + 12.0, ..above }
        } else if blocked {
            Rect::new(bx(12.0), sd.y + sd.h - 52.0, bw, 40.0)
        } else {
            above
        };
        lay.items.extend(items.into_iter().map(|(c, x, bw)| (c, Rect::new(bar.x + x, bar.y + 4.0, bw, 32.0))));
        lay.seps = seps.into_iter().map(|x| bar.x + x).collect();
        lay.bar = Some(bar);
        if self.palette && self.marking() {
            let n = |k: usize, side: f32, gap: f32| k as f32 * (side + gap) - gap;
            let (inks, widths) = (n(INKS.len(), 32.0, 4.0), n(WIDTHS.len(), 32.0, 2.0));
            let pw = 4.0 + inks + 13.0 + widths + 4.0;
            // away from the selection, where the monitor has room for it
            let py = if below && bar.y + 88.0 <= h { bar.y + 48.0 } else { bar.y - 48.0 };
            let pal = Rect::new((bar.x + 150.0).min(w - pw - 8.0).max(8.0), py, pw, 40.0);
            lay.items.extend((0..INKS.len()).map(|i| (Ctl::Ink(i), Rect::new(pal.x + 4.0 + i as f32 * 36.0, py + 4.0, 32.0, 32.0))));
            lay.items.extend((0..WIDTHS.len()).map(|i| (Ctl::Width(i), Rect::new(pal.x + 4.0 + inks + 13.0 + i as f32 * 34.0, py + 4.0, 32.0, 32.0))));
            lay.palette = Some(pal);
        }
    }

    /// The hint of a button of the action bar: what it is, and its key.
    fn tip(&self, c: Ctl) -> Option<String> {
        let keyed = |s: &str, k: &str| Some(format!("{s} ({k})"));
        match c {
            Ctl::Cancel => Some(t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消").into()),
            Ctl::Tool(t) => Some(tool_label(t).into()),
            Ctl::Palette => Some(t!("Цвет и толщина", "Colour and thickness", ja: "色と太さ", pt: "Cor e espessura", zh: "颜色和粗细").into()),
            Ctl::Ink(i) => Some(ink_label(i).into()),
            Ctl::Width(i) => Some(width_label(i).into()),
            Ctl::Undo => keyed(t!("Отменить", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤销"), "Ctrl+Z"),
            Ctl::Pin => Some(t!("Закрепить поверх окон", "Pin on top", ja: "手前に固定", pt: "Fixar por cima", zh: "固定在最前").into()),
            Ctl::Text => Some(t!("Скопировать текст с картинки", "Copy text from the picture", ja: "画像のテキストをコピー", pt: "Copiar o texto da imagem", zh: "复制图片中的文字").into()),
            Ctl::Copy => keyed(copy_label(), "Ctrl+C"),
            Ctl::Go => keyed(if self.opts.kind == Kind::Rec { rec_label() } else { done_label() }, "Enter"),
            _ => None,
        }
    }

    /// The strip of windows at the bottom middle of the active monitor, and where each card of it stands now.
    fn strip_layout(&self, lay: &mut Layout, measure: &mut dyn FnMut(&str, Font) -> f32) {
        let (w, h) = lay.size;
        let cards = self.shown();
        if cards.is_empty() {
            // a recording with no window to take: the sentence and the button that records the whole screen
            let (tw, bw) = (measure(empty_text(), F_BODY), measure(full_label(), F_BTN) + 24.0);
            let sw = 12.0 + 4.0 + tw + 12.0 + bw + 4.0 + 12.0;
            let r = Rect::new(((w - sw) / 2.0).round(), h - STRIP_BOTTOM - 56.0, sw, 56.0);
            lay.items.push((Ctl::Strip, r));
            lay.items.push((Ctl::ToFull, Rect::new(r.x + 12.0 + 4.0 + tw + 12.0, r.y + 12.0, bw, 30.0)));
            lay.strip = Some(r);
            return;
        }
        let (sw, content, view_w) = Self::strip_dims(cards.len(), w);
        let over = content > view_w + 0.5;
        let row = CARD_H + if over { SCROLL_H } else { 0.0 };
        let sh = 10.0 + STRIP_HEAD + row + 12.0;
        let r = Rect::new(((w - sw) / 2.0).round(), h - STRIP_BOTTOM - sh, sw, sh);
        let view = Rect::new(r.x + 12.0, r.y + 10.0 + STRIP_HEAD, view_w, row);
        let max = (content - view_w).max(0.0);
        let at = self.scroll.clamp(0.0, max);
        lay.items.push((Ctl::Strip, r));
        for (k, &idx) in cards.iter().enumerate() {
            let c = Rect::new(view.x + k as f32 * (CARD_W + CARD_GAP) - at, view.y, CARD_W, CARD_H);
            lay.cards.push((idx, c));
            // the part of a card that is in view takes the pointer
            let (l, rr) = (c.x.max(view.x), (c.x + c.w).min(view.x + view.w));
            if rr > l {
                lay.items.push((Ctl::Pick(idx), Rect::new(l, c.y, rr - l, c.h)));
            }
        }
        (lay.strip, lay.view, lay.scroll_max) = (Some(r), Some(view), max);
    }

    /// What the hint says: Window mode adds the strip when there is one.
    fn hint(&self) -> &'static str {
        let cards = !self.shown().is_empty();
        match (self.opts.kind, self.opts.mode) {
            (Kind::Shot, Mode::Window) if cards => t!("Щёлкните окно, чтобы снять его, или выберите ниже", "Click a window to capture it, or pick one below", ja: "ウィンドウをクリックして撮影、または下から選択", pt: "Clique em uma janela para capturá-la ou escolha abaixo", zh: "点击窗口进行截图，或在下方选择"),
            (Kind::Rec, Mode::Window) if cards => t!("Щёлкните окно, чтобы записать его, или выберите ниже", "Click a window to record it, or pick one below", ja: "ウィンドウをクリックして録画、または下から選択", pt: "Clique em uma janela para gravá-la ou escolha abaixo", zh: "点击窗口开始录制，或在下方选择"),
            (Kind::Rec, Mode::Window) => t!("Здесь нет окон для записи", "No windows here to record", ja: "ここには録画できるウィンドウがありません", pt: "Nenhuma janela aqui para gravar", zh: "此处没有可录制的窗口"),
            (k, m) => hint_text(k, m),
        }
    }

    fn label_text(&self) -> String {
        let Some(s) = self.sel.or_else(|| self.hover_rect()) else { return String::new() };
        let size = format!("{} × {}", s.w(), s.h());
        if let (None, Some(w)) = (self.sel, self.strip_hover.and_then(|i| self.strip.get(i)))
            && self.opts.mode == Mode::Window
        {
            return format!("{} · {size}", trunc(&w.title, 36));
        }
        match (self.sel, self.hover) {
            (None, Some(i)) if self.opts.mode == Mode::Window => format!("{} · {size}", trunc(&self.wins[i].title, 36)),
            _ => size,
        }
    }
}

fn empty_text() -> &'static str {
    t!("На этом экране нет окон для записи.", "There are no windows on this screen to record.", ja: "この画面に録画できるウィンドウはありません。", pt: "Não há janelas nesta tela para gravar.", zh: "此屏幕上没有可录制的窗口。")
}

fn full_label() -> &'static str {
    t!("Записать весь экран", "Record the full screen", ja: "画面全体を録画", pt: "Gravar a tela inteira", zh: "录制整个屏幕")
}

fn wait_label(n: usize, kind: Kind) -> &'static str {
    match (n, kind) {
        (0, Kind::Shot) => t!("Нет", "None", ja: "なし", pt: "Nenhum", zh: "无"),
        (0, Kind::Rec) => t!("Выкл.", "Off", ja: "オフ", pt: "Desl.", zh: "关"),
        (1, _) => t!("3 с", "3 s", ja: "3 秒", pt: "3 s", zh: "3 秒"),
        _ => t!("5 с", "5 s", ja: "5 秒", pt: "5 s", zh: "5 秒"),
    }
}

fn copy_label() -> &'static str {
    t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制")
}

fn done_label() -> &'static str {
    t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成")
}

fn rec_label() -> &'static str {
    t!("Запись", "Record", ja: "録画", pt: "Gravar", zh: "录制")
}

fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) }
}

// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests;
