//! The bar settings panel (the gear on the bar), drawn like the Obsidian mockup's `Bar settings`: a 392 px glass panel. Its
//! first page is a hub: a search over every setting, the theme cards, accent dots and the Appearance control, ten tiles that
//! each say in a line what their page holds, and Updates and Troubleshooting under them. The pages of switches (bar layout,
//! displays, app buttons, widgets and tray, windows, shortcuts, and so on) are one list of categories ([`Cat`]): a page
//! draws its category's groups, and the search draws the rows it finds, grouped by page, which switch where they are found.
//! Colours, templates, the language and the updates keep pages of their own.
//!
//! The panel keeps to the corner above the bar and changes size with its page (`resized`); the page changes with the mockup's
//! `pgF`/`pgB` slide, the first page's blocks rise in one after another (`bsiIn`), and the panel itself opens and closes with the
//! `bsIn`/`bsOut` reveal out of the gear. Choices go straight to `winrust_common::style` (the bar and every other WinRust
//! window follow); what needs the bar itself (a repaint, tiling, a restart, a toast) goes through [`Act`].
//!
//! Layout is built as a list of [`Item`]s (geometry and content, no drawing), so the same numbers serve the size, the hit test
//! and the painting. Every number is the mockup's own, measured from its DOM.

use winrust_common::style::{self, Accent, Anim, ModePref, Side, Style, Theme, pal};
use winrust_common::{Lang, keys, lang};
use winrust_ui::widgets::look;

use super::anim::{self, EASE, SNAP, SPRING};
use super::gfx::{Align, Canvas, Font, Gfx, Picture, Rect, Rgba};
use super::icons;
use super::panel::{Along, Button, Content, Cx, Dir, Entry, Exit, Frame, Id, Inset, Look, Place, Rise, Shadow};

mod paint;
mod cal_page;
mod shot_page;
use paint::*;
pub(crate) use paint::switch;

const W: f32 = 392.0;
const PAD: f32 = 8.0;
/// The width of what sits inside the panel's padding.
const CW: f32 = W - 2.0 * PAD;
/// Height of the main page: the panel opens on it (the reveal's clip is measured from it).
const MAIN_H: f32 = 707.0;
/// What the bar and the gaps around the panel take from the screen's height (54, and 12 above and below).
const AROUND: f32 = 78.0;

const INK: Rgba = Rgba::css(236, 238, 244, 1.0);
const DIM: Rgba = Rgba::css(138, 144, 162, 1.0);
const SOFT: Rgba = Rgba::css(163, 169, 184, 1.0);
/// The text of a destructive row (`--dangerT`): pink on the dark style, a deep red on the light one.
const BAD: Rgba = Rgba::pair(0xff8a8f, 0xc8333a);
const RED: Rgba = Rgba::css(229, 72, 77, 1.0);
const GREEN: Rgba = Rgba::css(76, 195, 138, 1.0);
const GREEN_INK: Rgba = Rgba::pair(0x7fe0ad, 0x18804d); // the green of "Up to date": lighter on dark, deeper on light

const BODY: Font = Font::new(13.0, 400);
/// The Appearance control: 2 px padding and three 86 px options.
const AP_W: f32 = 86.0;
const APPEARANCE_W: f32 = 4.0 + 3.0 * AP_W;
const MEDIUM: Font = Font::new(13.0, 500);
const SMALL: Font = Font::new(12.0, 400);
const LABEL: Font = Font::new(12.0, 500);
/// A key of a shortcut (`.bkb`).
const KBD: Font = Font::new(11.5, 500);

const PALETTE: &str = "M12 21a9 9 0 1 1 9-9c0 2-1.5 3-3 3h-2a2 2 0 0 0-1.5 3.3A2 2 0 0 1 12 21zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01";
const GRID: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z";
const GLOBE: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c2.5 2.6 3.7 5.6 3.7 9s-1.2 6.4-3.7 9c-2.5-2.6-3.7-5.6-3.7-9S9.5 5.6 12 3z";
const BAR_ICON: &str = "M3 5h18v14H3zM3 15h18";
const TILE_ICON: &str = "M4 4h7v16H4zM14 4h6v7h-6zM14 14h6v6h-6z";
const WIDGETS: &str = "M3 17l4-6 4 3 4-7 6 8M3 20h18";
const KEYS: &str = "M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8";
const SYSTEM: &str = "M4 5l7-1v7H4zM13 3.7l7-1V11h-7zM4 13h7v7l-7-1zM13 13h7v8.3l-7-1z";
const HELP: &str = "M14.5 6.5a4 4 0 0 0-5.3 5.3L4 17v3h3l5.2-5.2a4 4 0 0 0 5.3-5.3L15 12l-3-3z";
const DISPLAYS_ICON: &str = "M3 5h11v9H3zM6 18h5M8.5 14v4M17 9h4v8h-6";
const BUTTONS_ICON: &str = "M3 5h18v14H3zM7 15h.01M12 15h.01M17 15h.01";
const SEARCH: &str = "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4";
const DOWNLOAD: &str = "M12 4v11M7 10.5l5 5 5-5M5 20h14";
const RESET: &str = "M3 12a9 9 0 1 0 3-6.7M3 4v5h5";
const CHEVRON: &str = "M9 6l6 6-6 6";
const BACK_ARROW: &str = "M15 5l-7 7 7 7";
const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const SUN: &str = "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4";
const MOON: &str = "M20 14.5A8 8 0 1 1 9.5 4 6.5 6.5 0 0 0 20 14.5z";
const TRASH: &str = "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13";
const PLUS: &str = "M12 5v14M5 12h14";
const CROSS: &str = "M7 7l10 10M17 7L7 17";
const FILE: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5";
const REFRESH: &str = "M20 12a8 8 0 1 1-2.5-5.8M20 4v5h-5";
const SHIELD: &str = "M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6zM9 12l2 2 4-4";
const SPIN_ARC: &str = "M12 3a9 9 0 0 1 9 9";
const NEWS_POWER: &str = "M12 3v9M6.3 6.8a8 8 0 1 0 11.4 0";
const NEWS_SLIDERS: &str = "M4 8h10M18 8h2M4 16h2M10 16h10M14 6v4M6 14v4";
const NEWS_CLIP: &str = "M9 4h6v3H9zM7.5 5.5H5.5V20h13V5.5H17";
const NEWS_FOLDER: &str = "M3.5 7.5V18h17V9h-9l-2-2h-6z";

/// The twelve chips of a colour row.
const CHIPS: [u32; 12] = [0x14151b, 0x0b0d14, 0x1d1e24, 0x2a2b33, 0xeceef4, 0xffffff, 0xa3a9b8, 0x62a0ea, 0x5bc8af, 0xc0a5f5, 0xffa348, 0xf08aa6];
const OPACITIES: [u8; 7] = [100, 85, 70, 55, 40, 20, 0];

// ids of what can be hovered and clicked
const BACK: i32 = 1;
const THEME: i32 = 10;
const ACCENT: i32 = 20;
const GO_COLORS: i32 = 30;
const GO_TEMPLATES: i32 = 31;
const GO_LANG: i32 = 32;
const GO_LAYOUT: i32 = 33;
const TILE: i32 = 34;
const GO_WIDGETS: i32 = 35;
const GO_UPD: i32 = 36;
const GO_RESET: i32 = 37;
const GO_WINDOWS: i32 = 38;
const GO_KEYS: i32 = 39;
const GO_SYSTEM: i32 = 40;
const GO_HELP: i32 = 41;
/// The cross of the search field.
const CLEAR: i32 = 42;
const GO_BUTTONS: i32 = 43;
const GO_DISPLAYS: i32 = 44;
const GO_APPBTN: i32 = 45;
const GO_SHOT: i32 = 46;
const GO_GLASS: i32 = 47;
const GO_CAL: i32 = 48;
/// The search field of the main page.
const SEARCH_FIELD: i32 = 49;
const GLASS_ON: i32 = 1100; // the glass material: the switch of the layout page, + 1 the one of its own page
const GLASS_FLAG: i32 = 1102; // + 0 the lit edge, 1 no blur on battery, 2 lift on hover, 3 the name above the icon
const GLASS_DENSITY: i32 = 1110; // + the place in `style::GlassDensity::ALL`
const GLASS_TINT: i32 = 1115; // + the place in `style::GlassTint::ALL`
const DOCK_ICON: i32 = 1120; // + the place in `style::DockIcon::ALL`
const DOCK_SEARCH: i32 = 1125; // + the place in `style::DockSearch::ALL`
const DOCK_FULL: i32 = 1130; // + the place in `style::DockFull::ALL`
const COLOR_ROW: i32 = 100; // + row
const CHIP: i32 = 2000; // + row * 20 + chip (12 is "as in the theme")
const OPACITY: i32 = 300;
const RESET_COLORS: i32 = 320;
const TEMPLATE: i32 = 400; // + n, below MAX_TEMPLATES
pub(crate) const MAX_TEMPLATES: usize = 50; // the ids from TEMPLATE to SAVE: more rows would answer to Save, Delete and the Language rows
const SAVE: i32 = 450;
const FOLLOW: i32 = 460; // the light mode's template
const FOLLOW_DARK: i32 = FOLLOW + 1;
const FIXED: i32 = 462;
const IMPORT: i32 = 467;
/// The field a template's name is typed in.
const NAME_FIELD: i32 = 468;
/// The three buttons of template n's row: + 3 n, and 0 rename, 1 save to a file, 2 delete.
const TPL_ACT: i32 = 3000;
/// How long "Click again to delete" waits for the second click, ms.
const ARM_MS: u64 = 4000;
const PENCIL: &str = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
const TO_FILE: &str = "M12 4v11M7.5 10.5L12 15l4.5-4.5M5 20h14";
const FROM_FILE: &str = "M3.5 7.5a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2zM12 11v5M9.5 13.5L12 11l2.5 2.5";
const LANG: i32 = 500;
const SIDE: i32 = 600;
const SIZE: i32 = 610;
const APPEARANCE: i32 = 670; // + 0 light, 1 dark, 2 auto
const BEHAVIOR: i32 = 620; // + a switch of `toggle`, below SWITCHES
const SWITCHES: i32 = 20;
const SHOW_ALL: i32 = 640;
const APPS_ON: i32 = 650; // + 0 all bars, 1 where the window is
const OTHER_BARS: i32 = 660; // + 0 like Windows 11, 1 the same as the main bar
const APP_ICON: i32 = 680; // + the place in `style::APP_ICON_SIZES`
const AUTOHIDE: i32 = 690; // + the place in `style::AutoHide::ALL`
const ISLAND: i32 = 693; // the Dynamic Island
const ISLAND_FOLD: i32 = 694; // its "fold to a thin line"
const ISLAND_SHAPE: i32 = 695; // + 0 island, 1 notch
const CAPTURE_KEYS: i32 = 697; // the bar's own Win+Shift+S / PrtSc
const CANCEL: i32 = 700;
const YES: i32 = 701;
const ANIM: i32 = 820;
const MARK: i32 = 860; // + the place in `style::Mark::ALL`
const DISCORD: i32 = 863; // Discord's unread count
const ATT_DOT: i32 = 864; // the attention dot instead of the lit button
const NET: i32 = 865; // the network's segment of the load capsule
const ISLAND_KEEP: i32 = 866; // the island stays open while music plays
const FIT: i32 = 867; // the bar as long as its contents
const GPU: i32 = 868; // the graphics adapter's segment of the load capsule
const SHRINK: i32 = 869; // app icons get smaller before app buttons go under "+N"
const RECYCLE: i32 = 960; // the Recycle Bin button
const CLOCK_SEC: i32 = 961; // seconds in the clock
const DRAG_SNAP: i32 = 962; // a window dropped on a screen edge snaps
const ICON_GAP: i32 = 970; // + the place in `style::ICON_GAPS`
const TRAY_PX: i32 = 980; // + the place in `style::TRAY_ICON_SIZES`
const GROUP_CLICK: i32 = 990; // + the place in `style::GroupClick::ALL`
const BAR_MON: i32 = 1000; // + the display's place in `SettingsPanel::displays`
const ISLAND_MAX: i32 = 870; // + the place in `style::IslandMax::ALL`
const ALT_SPACE: i32 = 840;
// the switches of v0.8.8, from 1500 up: past the glass, the screenshots and the calendars
const MIDDLE_NEW: i32 = 1500;
const HIBERNATE: i32 = 1501;
const WIN_I: i32 = 1502; // + 0 WinRust Settings, 1 Windows Settings
const WIN_D: i32 = 1504; // + 0 every monitor, 1 the primary one
const SECOND_START: i32 = 1506;
const SECOND_PINS: i32 = 1507;
const SECOND_CLOCK: i32 = 1508;
const TRAY_DOT: i32 = 1509;
const ISLAND_DELAY: i32 = 1510; // + the place in `style::IslandDelay::ALL`
const ISLAND_FULL: i32 = 1513;
const ISLAND_PC: i32 = 1514; // the processor, the memory and the network in the island
const DEV_BATTERY: i32 = 1515; // + the place in `style::DeviceBattery::ALL`
const BAR_OVER: i32 = 1520;
const BAR_HOST: i32 = 1530; // + 0 the primary display, 1.. the others in the order of `SettingsPanel::displays`
const MON_PIC: i32 = 1540; // + the display's place: its picture on the Displays page
const SHOW_TRAY: i32 = 1550; // the arrow of the hidden tray icons
const START_SIZE: i32 = 1551; // + 0 the whole screen, 1 a card over the bar
const START_FOLD: i32 = 1553; // the folders of Windows' own Start menu
const OPEN_LOG: i32 = 830;
const RESTART: i32 = 831;
const CHECK_NOW: i32 = 900;
const AUTO_UPDATE: i32 = 901;
const REMOVE: i32 = 902;
const UNDO: i32 = 950;
const REMOVE_YES: i32 = 951;
/// Tween keys of things that are not hovered.
const PREVIEW: i32 = 9000;

/// The pages of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Colors,
    Templates,
    Lang,
    /// Where the bar is, its size, what it does and the bars of the other monitors.
    Layout,
    Buttons,
    /// The bars of several monitors: which have one, and what the others hold.
    Displays,
    /// The glass material, the dock's icons, search and the full-screen tab (under Layout).
    Glass,
    /// The calendars the clock shows, reached from Widgets and from the calendar panel.
    Calendar,
    /// What a button of a running app shows and does.
    AppButtons,
    Widgets,
    Windows,
    Keys,
    /// The screenshots: the key, the folder, the name, the format and the upload (under Keys).
    Shot,
    System,
    Help,
    Reset,
    Upd,
    Rollback,
}

impl Page {
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "main" => Self::Main,
            "colors" => Self::Colors,
            "templates" => Self::Templates,
            "lang" => Self::Lang,
            "layout" => Self::Layout,
            "buttons" => Self::Buttons,
            "displays" => Self::Displays,
            "glass" => Self::Glass,
            "calendar" => Self::Calendar,
            "apps" => Self::AppButtons,
            "widgets" => Self::Widgets,
            "windows" => Self::Windows,
            "keys" => Self::Keys,
            "shot" => Self::Shot,
            "system" => Self::System,
            "help" => Self::Help,
            "reset" => Self::Reset,
            "upd" => Self::Upd,
            "rollback" => Self::Rollback,
            _ => return None,
        })
    }
}

/// What the panel asks the bar to do (always after the click is over, with the panel still open).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The bar's look, size or side changed: repaint, move, and bring the panel along.
    Relook,
    /// The language changed.
    Language,
    /// Light, dark or auto was picked: the bar and whatever is open are painted again in the mode.
    Mode,
    /// Tile the open windows.
    Tile,
    OpenLog,
    Restart,
    /// Remove every plugin (the installer asks for its UAC prompt).
    Remove,
    /// Ask the updater for a new release.
    CheckUpdate,
    AutoUpdate(bool),
    /// Alt+Space opens the bar's search (true) or is left to the program in front (false).
    AltSpace(bool),
    /// A toast (the text of the mockup for that switch).
    Say(&'static str),
    /// The Screenshots page: choose the folder, show it in Explorer, open `shot.txt` in Notepad.
    ShotFolder,
    ShotOpenFolder,
    ShotEdit,
    /// The saved look at this place to a file, and looks from a file (the bar shows the file window).
    LookExport(usize),
    LooksImport,
}

/// What the panel needs from the program around it.
pub struct Info {
    /// The installed WinRust version, `0.5.9`.
    pub version: String,
    /// Whether the updater's scheduled task is on; `None` when it is not there.
    pub auto: fn() -> Option<bool>,
    pub act: fn(Act),
    /// Whether the machine runs WinRust as its shell, has `rs-launcher` and the task manager installed (the Shortcuts and
    /// Integration pages show them; the installer changes them).
    pub system: fn() -> System,
    /// The file of the desktop wallpaper (empty when there is none): it goes under the previews.
    pub wallpaper: fn() -> String,
    /// The displays there are, the main one first: the "Other monitors" group has a switch for each (#691).
    pub displays: fn() -> Vec<Display>,
    /// Why a glass bar is solid now (a remote session, no transparency effects, the system refused, on battery); `None`:
    /// nothing is in its way.
    pub glass: fn() -> Option<crate::glass::Why>,
}

/// One display, as the "Other monitors" rows show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    /// What the list of displays without a bar (`winrust_common::bar_displays`) knows it by.
    pub key: String,
    pub name: String,
    /// The main bar is on it.
    pub main: bool,
    /// Windows' primary display, and its number.
    pub primary: bool,
    pub number: u32,
    /// Pixels, for its picture.
    pub size: (i32, i32),
    /// It has a bar.
    pub on: bool,
}

/// `s` as a `&'static str`, for a row's label (rows hold those): a handful of displays make a handful of names, each kept once.
fn leak(s: &str) -> &'static str {
    thread_local!(static KEPT: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) });
    KEPT.with_borrow_mut(|k| match k.iter().find(|&&x| x == s) {
        Some(&x) => x,
        None => {
            let x: &'static str = Box::leak(s.to_string().into_boxed_str());
            k.push(x);
            x
        }
    })
}

/// What the Shortcuts and Integration pages can tell about the machine.
#[derive(Clone, Copy, Debug, Default)]
pub struct System {
    pub shell: bool,
    pub tray: Option<bool>,
    /// Whether Alt+Space opens the bar's search (the switch on the Shortcuts page; the bar keeps it in a file).
    pub search_key: bool,
    pub taskmgr_key: bool,
    pub clipboard: bool,
    /// The combinations as the settings' Shortcuts page has them, and the capture key (`shotcfg`).
    pub keys: keys::Keys,
    pub capture: u32,
    /// The PC can hibernate (the Hibernate button's switch is greyed where it can not).
    pub hibernate: bool,
    pub wsearch_off: Option<bool>,
    pub taskbar_hidden: bool,
}

impl System {
    /// Some combination opens the search: another than Alt+Space, given on the settings' Shortcuts page, or Alt+Space itself.
    fn search_on(&self) -> bool {
        match self.keys.said(keys::Act::Search) {
            Some(c) if self.keys.moved(keys::Act::Search) => c != keys::NONE,
            _ => self.search_key,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upd {
    Idle,
    /// Checking since (`None` until the next frame stamps it).
    Busy(Option<u64>),
    Done(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Ink,
    Dim,
    Soft,
    Bad,
    Accent,
    /// The label of a row that can not be changed now: the ink at the 45 % of a greyed switch.
    Faint,
}

impl Tone {
    fn rgba(self, accent: Rgba) -> Rgba {
        match self {
            Self::Ink => INK,
            Self::Dim => DIM,
            Self::Soft => SOFT,
            Self::Bad => BAD,
            Self::Accent => accent,
            Self::Faint => INK.fade(0.45),
        }
    }
}

#[derive(Clone, PartialEq)]
enum Val {
    None,
    Text(String),
}

#[derive(Clone)]
struct Row {
    icon: &'static str,
    label: String,
    /// A second line under the label (the path of the install log).
    sub: &'static str,
    val: Val,
    chevron: bool,
    danger: bool,
    /// The tick of "Tile the windows".
    check: bool,
}

impl Row {
    fn new(icon: &'static str, label: &str) -> Self {
        Self { icon, label: label.to_string(), sub: "", val: Val::None, chevron: false, danger: false, check: false }
    }

    fn val(self, val: Val) -> Self {
        Self { val, chevron: true, ..self }
    }

    fn chevron(self) -> Self {
        Self { chevron: true, ..self }
    }

    fn danger(self) -> Self {
        Self { danger: true, ..self }
    }
}

#[derive(Clone)]
enum K {
    Header,
    Text { s: String, font: Font, ink: Tone, align: Align },
    Rule(Rgba),
    Theme(Style),
    Dot(Accent),
    /// The Appearance row's three-way control (Light, Dark, Auto); its options are `K::Hit` areas.
    Appearance,
    Row(Row),
    Back,
    ColorRow { i: usize, open: bool },
    Chip { i: usize, hex: u32 },
    ChipReset(&'static str),
    /// (`base` below zero: the row is greyed out and has no hit areas.)
    Seg { labels: Vec<String>, cur: usize, base: i32 },
    /// The glass page's preview: a little dock on the wallpaper, as the settings make it.
    GlassPreview { on: bool, flat: bool },
    /// The amber note of the glass page: glass can not be shown, and why.
    GlassNote { title: &'static str, sub: &'static str },
    /// An option of a segmented control (hit area only).
    Hit,
    /// A switch of a group: the label and the line under it as they wrap, the keys of a shortcut before the switch.
    Switch { label: Vec<String>, sub: Vec<String>, kbd: Vec<String>, on: bool, off: bool },
    /// The search field of the main page, its text, focus state and select-all highlight.
    Search { q: String, focus: bool, all: bool },
    /// A tile of the main page: a page's name and what it holds now (`dots`: the three colours of the bar instead).
    Tile { icon: &'static str, label: &'static str, sum: String, dots: bool },
    /// Updates and Troubleshooting under the tiles.
    Foot { icon: &'static str, label: &'static str, version: Option<String> },
    /// The icon tile, title and subtitle of a page of switches.
    PageHead { icon: &'static str, title: &'static str, sub: &'static str },
    /// The card a group's rows stand on.
    Grp,
    Preview,
    /// `arm`: its trash button was pressed once and waits for the second click.
    Template { name: String, sub: String, th: usize, arm: bool },
    /// The card behind the pictures of the displays.
    MonCard,
    /// A display as a little screen with its number and its bar, and under it what stands there.
    Mon { number: u32, main: bool, bar: bool },
    /// The name of a template being typed.
    Name(String),
    Note(String),
    Action { icon: &'static str, label: String, ink: Tone, h: f32 },
    LangRow { code: &'static str, name: &'static str, on: bool },
    Badge(&'static str),
    Button { label: String, red: bool },
    Hero { when: String },
    Card,
    UpdToggle { label: String, sub: Vec<String>, on: Option<bool> },
    Signed { label: String, sub: Vec<String> },
    NewsHead,
    News { icon: &'static str, title: String, sub: Vec<String>, first: bool },
    Remove(String),
    /// A part of the Screenshots page.
    Shot(shot_page::S),
    /// A part of the Calendars page.
    Cal(cal_page::C),
}

/// A row of a page of switches, and of what the search finds.
#[derive(Clone)]
enum R {
    /// `id` 0: not something the bar can change, shown as the machine has it and greyed out.
    Sw { id: i32, label: &'static str, sub: &'static str, kbd: Vec<String>, on: bool },
    Seg { base: i32, label: &'static str, opts: Vec<&'static str>, cur: usize },
    /// The same, greyed out: it shows what is chosen and can not be changed now.
    SegOff { base: i32, label: &'static str, opts: Vec<&'static str>, cur: usize },
    Link(i32, Row),
}

const GLASS_ICON: &str = "M4 16.5c0-2.5 2-4.5 4.5-4.5h7c2.5 0 4.5 2 4.5 4.5v0c0 1.4-1.1 2.5-2.5 2.5h-11C5.1 19 4 17.9 4 16.5zM8 12V7.5M12 12V5M16 12V8.5";

fn glass_title() -> &'static str {
    t!("Стекло и значки", "Glass and icons", ja: "ガラスとアイコン", pt: "Vidro e ícones", zh: "玻璃和图标")
}

fn solid_fill() -> &'static str {
    t!("Сплошной фон", "Solid fill", ja: "単色", pt: "Preenchimento sólido", zh: "纯色")
}

fn density_name(d: style::GlassDensity) -> &'static str {
    match d {
        style::GlassDensity::Clear => t!("Прозрачное", "Clear", ja: "クリア", pt: "Transparente", zh: "透明"),
        style::GlassDensity::Regular => t!("Обычное", "Regular", ja: "標準", pt: "Normal", zh: "常规"),
        style::GlassDensity::Frosted => t!("Плотное", "Frosted", ja: "フロスト", pt: "Fosco", zh: "磨砂"),
    }
}

/// Why glass can not be shown, for the note of its page. On battery there is no note: that is the page's own switch at work.
fn glass_note(why: crate::glass::Why) -> Option<&'static str> {
    use crate::glass::Why;
    Some(match why {
        Why::Remote => t!("В удалённом сеансе нет фона, док сплошной", "No backdrop in remote sessions, the dock is solid", ja: "リモートでは背景なし、ドックは単色", pt: "Sem fundo em sessão remota, dock sólido", zh: "远程会话无背景，停靠栏为纯色"),
        Why::NoTransparency => t!("Эффекты прозрачности выключены в Windows, док сплошной", "Transparency effects are off in Windows, the dock is solid", ja: "Windows の透明効果がオフのため、ドックは単色", pt: "Efeitos de transparência desligados no Windows, dock sólido", zh: "Windows 透明效果已关闭，停靠栏为纯色"),
        Why::Refused => t!("Система не дала размытие, док сплошной", "The system refused the blur, the dock is solid", ja: "システムがぼかしを拒否、ドックは単色", pt: "O sistema recusou o desfoque, dock sólido", zh: "系统未提供模糊，停靠栏为纯色"),
        Why::Battery => return None,
    })
}

/// A switch without a shortcut.
fn sw(id: i32, label: &'static str, sub: &'static str, on: bool) -> R {
    R::Sw { id, label, sub, kbd: Vec::new(), on }
}

struct Grp {
    title: &'static str,
    rows: Vec<R>,
}

/// A page of switches: its tile on the main page (`short`, `sum`), its head and its groups.
struct Cat {
    page: Page,
    go: i32,
    icon: &'static str,
    short: &'static str,
    title: &'static str,
    sub: &'static str,
    sum: String,
    groups: Vec<Grp>,
}

#[derive(Clone)]
struct Item {
    id: i32,
    r: Rect,
    /// The `.bsi` child of the main page this belongs to; the others do not rise.
    stage: u8,
    k: K,
}

struct B {
    items: Vec<Item>,
    stage: u8,
}

const NO_STAGE: u8 = 255;

impl B {
    fn put(&mut self, id: i32, r: Rect, k: K) {
        self.items.push(Item { id, r, stage: self.stage, k });
    }

    fn text(&mut self, r: Rect, s: impl Into<String>, font: Font, ink: Tone) {
        self.put(0, r, K::Text { s: s.into(), font, ink, align: Align::Start });
    }
}

type Measure<'a> = &'a mut dyn FnMut(&str, Font) -> f32;

/// Breaks `s` into lines no wider than `w`: at spaces, or between letters when a word is too long (Chinese, Japanese).
pub(super) fn wrap(m: Measure<'_>, s: &str, f: Font, w: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_inclusive(' ') {
        if m(&(cur.clone() + word), f) <= w + 0.01 || cur.is_empty() && m(word, f) <= w {
            cur.push_str(word);
            continue;
        }
        if !cur.is_empty() {
            lines.push(cur.trim_end().to_string());
            cur.clear();
        }
        for ch in word.chars() {
            let mut next = cur.clone();
            next.push(ch);
            if m(next.trim_end(), f) > w && !cur.is_empty() {
                lines.push(cur.trim_end().to_string());
                cur = ch.to_string();
            } else {
                cur = next;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur.trim_end().to_string());
    }
    lines
}

/// The panel's own sub-page animation and rise delays.
const RISE_DELAYS: [u32; 12] = [0, 30, 60, 85, 105, 0, 0, 0, 0, 0, 0, 0];

/// The wallpaper under the previews, made once for each of the three boxes it fills (`object-fit: cover`).
struct Walls {
    path: String,
    card: Option<Picture>,
    thumb: Option<Picture>,
    preview: Option<Picture>,
}

/// The boxes of the previews: a theme card, a template's thumbnail, the bar page's preview (width, height).
const CARD: (f32, f32) = ((CW - 8.0 - 16.0) / 3.0, 64.0);
const THUMB: (f32, f32) = (44.0, 28.0);
const PREVIEW_BOX: (f32, f32) = (CW, 112.0);

pub struct SettingsPanel {
    info: Info,
    walls: Option<Walls>,
    page: Page,
    /// How the page arrived: `Some(true)` forward (`pgF`), `Some(false)` back (`pgB`), `None` it was the first one.
    dir: Option<bool>,
    /// When the page was mounted (`None` until the next frame stamps it).
    page_at: Option<u64>,
    open: Option<usize>,
    open_at: Option<u64>,
    /// The template whose trash button was pressed once, and since when (`None` until the next frame stamps it).
    arm: Option<(usize, Option<u64>)>,
    /// The template being renamed, and what has been typed.
    ren: Option<(usize, String)>,
    /// The page was opened from the main one: Back returns there (Displays and App buttons are also links of other pages).
    from_hub: bool,
    /// The most the panel may take of the screen's height, and whether the main page is longer than that and scrolls.
    room: f32,
    tall: bool,
    themes: Vec<Theme>,
    /// The "Follow Windows" rows of the templates page.
    follow: style::Follow,
    tiled: bool,
    upd: Upd,
    /// What is typed in the search field of the main page.
    query: String,
    /// Whether the search field has been focused explicitly by click or typing.
    search_focus: bool,
    /// Whether Ctrl+A selected the current search query.
    search_all: bool,
    items: Vec<Item>,
    size: (f32, f32),
    sys: System,
    /// The displays, as they were when the panel opened (a switch changes its own).
    displays: Vec<Display>,
    /// What the layout was made for: the language (texts), so a new language relays out.
    built: Option<(Page, Lang, bool)>,
    /// The Screenshots page.
    shot: shot_page::Shot,
    /// The Calendars page.
    cal: cal_page::CalPage,
}

impl Drop for SettingsPanel {
    /// A panel closed while its key button waited: the keyboard is everyone's again.
    fn drop(&mut self) {
        self.shot.leave();
    }
}

impl SettingsPanel {
    #[must_use]
    pub fn new(info: Info, themes: Vec<Theme>, page: Page) -> Self {
        let sys = (info.system)();
        let displays = (info.displays)();
        Self {
            info,
            walls: None,
            page,
            dir: None,
            page_at: None,
            open: None,
            open_at: None,
            arm: None,
            ren: None,
            from_hub: false,
            room: 900.0 - AROUND,
            tall: false,
            themes,
            follow: style::follow(),
            tiled: false,
            upd: Upd::Idle,
            query: String::new(),
            search_focus: false,
            search_all: false,
            items: Vec::new(),
            size: (W, MAIN_H),
            sys,
            displays,
            built: None,
            shot: shot_page::Shot::new(),
            cal: cal_page::CalPage::default(),
        }
    }

    /// For the renderer and the tests: the Screenshots page over `text` (what `shot.txt` would hold) instead of the file, on a
    /// machine with these (`capture`: the keys are the bar's; `webp`: it has a codec), in the state `rec` (`rec`, `bad`), with
    /// "keep at least one" under the clipboard's switch (`Some(false)`) or the file's.
    #[must_use]
    pub fn with_shot(mut self, text: &str, (capture, webp, sending): (bool, bool, bool), rec: &str, warn: Option<bool>) -> Self {
        self.shot = shot_page::Shot::of(text, capture, webp, sending).showing(rec, warn);
        self
    }

    /// For the renderer: the state a page shows in the mockup's screenshots.
    pub fn show(&mut self, open: Option<usize>, upd: Upd, tiled: bool, del: bool, dir: Option<bool>) {
        self.dir = dir;
        self.open = open;
        self.upd = upd;
        self.tiled = tiled;
        self.arm = del.then_some((2, None));
    }

    /// For the renderer: the templates page with `text` typed in place of template `n`'s name.
    #[must_use]
    pub fn renaming(mut self, n: usize, text: &str) -> Self {
        self.ren = Some((n, text.to_string()));
        self
    }

    /// For the renderer and the tests: the "Follow Windows" rows hold these templates, whatever the settings say.
    #[must_use]
    pub fn following(mut self, light: &str, dark: &str) -> Self {
        self.follow = style::Follow::of(light, dark);
        self
    }

    /// For the renderer: the main page with `q` typed in its search field.
    #[must_use]
    pub fn typed(mut self, q: &str) -> Self {
        self.query = q.to_string();
        self
    }

    /// For the renderer and the tests: the keys the Shortcuts page of the settings gave (its file's text), and the capture key.
    #[must_use]
    pub fn with_keys(mut self, text: &str) -> Self {
        self.sys.keys = keys::Keys::parse(text);
        self.sys.capture = match self.sys.keys.said(keys::Act::Screen) {
            Some(keys::NONE) => crate::shotcfg::NO_KEY,
            k => k.unwrap_or(0),
        };
        self
    }

    /// For the renderer: the Screenshots page scrolled this far down (as far as it goes, at most).
    #[must_use]
    pub fn scrolled(mut self, px: f32) -> Self {
        self.shot.scroll = px;
        self
    }

    /// For the renderer: the Calendars page with its form in one of the mockup's states (`form`, `wrong`, `busy`, `icloud`).
    #[must_use]
    pub fn with_cal(mut self, state: &str) -> Self {
        self.cal.in_state(state);
        self
    }

    fn go(&mut self, page: Page, forward: bool) {
        self.shot.leave();
        self.cal.form = None; // what was typed as an address does not outlive its page
        if page == Page::Shot {
            self.shot.reload();
        }
        self.shot.scroll = 0.0;
        self.from_hub = forward && self.page == Page::Main;
        self.page = page;
        self.query.clear();
        self.search_focus = false;
        self.search_all = false;
        self.dir = Some(forward);
        self.page_at = None;
        self.open = None;
        self.arm = None;
        self.ren = None;
    }

    /// Loads the wallpaper for the three previews, unless the cached one is the file that is the wallpaper now.
    fn load_walls(&mut self, c: &mut Canvas<'_>) {
        let path = (self.info.wallpaper)();
        if self.walls.as_ref().is_some_and(|w| w.path == path) {
            return;
        }
        let mut load = |(w, h): (f32, f32)| if path.is_empty() { None } else { c.image(&path, w, h) };
        self.walls = Some(Walls { card: load(CARD), thumb: load(THUMB), preview: load(PREVIEW_BOX), path: path.clone() });
    }

    fn say(&self, cx: &mut Cx, text: &'static str) {
        let act = self.info.act;
        cx.run(move || {
            act(Act::Relook);
            act(Act::Say(text));
        });
    }

    fn relook(&self, cx: &mut Cx) {
        let act = self.info.act;
        cx.run(move || act(Act::Relook));
    }

    // ----------------------------------------------------------------------------------------------------------------
    // layout

    fn build(&self, m: Measure<'_>) -> (Vec<Item>, f32) {
        let mut b = B { items: Vec::new(), stage: NO_STAGE };
        let h = match self.page {
            Page::Main => self.main_page(&mut b, m),
            Page::Colors => self.colors_page(&mut b, m),
            Page::Templates => self.templates_page(&mut b, m),
            Page::Lang => self.lang_page(&mut b, m),
            Page::Layout | Page::Buttons | Page::Displays | Page::Glass | Page::AppButtons | Page::Widgets | Page::Windows | Page::Keys | Page::System | Page::Help => self.cat_page(&mut b, m),
            Page::Shot => shot_page::page(self, &mut b, m),
            Page::Calendar => cal_page::page(self, &mut b, m),
            Page::Reset => self.confirm_page(&mut b, m, RESET, true),
            Page::Rollback => self.confirm_page(&mut b, m, TRASH, false),
            Page::Upd => self.upd_page(&mut b, m),
        };
        (b.items, h)
    }

    /// The back button and the page title; returns the y below them.
    fn head(&self, b: &mut B, m: Measure<'_>, title: &str, sub: &str) -> f32 {
        let back = t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回");
        let w = 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0;
        b.put(BACK, Rect::new(PAD, PAD, w, 36.0), K::Back);
        b.text(Rect::new(18.0, 48.0, 356.0, 19.0), title, Font::new(15.0, 600), Tone::Ink);
        b.text(Rect::new(18.0, 69.0, 356.0, 15.0), sub, SMALL, Tone::Dim);
        94.0
    }

    /// A 40 px row at `y`; returns the y under it.
    fn row(b: &mut B, id: i32, y: f32, row: Row) -> f32 {
        b.put(id, Rect::new(PAD, y, CW, 40.0), K::Row(row));
        y + 40.0
    }

    fn main_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        b.stage = 0;
        b.put(0, Rect::new(PAD, PAD, CW, 60.0), K::Header);
        b.stage = 1;
        // `.bsq`: 36 high, 6 from the panel's padding; its cross is 24 px, 6 from the field's right edge
        b.put(SEARCH_FIELD, Rect::new(14.0, 68.0, 364.0, 36.0), K::Search { q: self.query.clone(), focus: self.search_focus, all: self.search_all });
        if !self.query.is_empty() {
            b.put(CLEAR, Rect::new(348.0, 74.0, 24.0, 24.0), K::Hit);
        }
        let q = self.query.trim().to_lowercase();
        if !q.is_empty() {
            // what the search found stands in place of the hub, and does not rise
            b.stage = NO_STAGE;
            let found = self.found(&q);
            if found.is_empty() {
                let none = tf!("Ничего не нашлось по запросу «{}». Попробуйте другое слово.", "No setting matches “{}”. Try another word.", ja: "「{}」に一致する設定はありません。別の言葉をお試しください。", pt: "Nenhuma configuração corresponde a “{}”. Tente outra palavra.", zh: "没有与“{}”匹配的设置。请换个词试试。", self.query.trim());
                let mut y = 116.0 + 36.0;
                for line in wrap(m, &none, BODY, CW - 40.0) {
                    b.put(0, Rect::new(PAD + 20.0, y, CW - 40.0, 19.5), K::Text { s: line, font: BODY, ink: Tone::Dim, align: Align::Center });
                    y += 19.5;
                }
                return y + 40.0 + 4.0 + PAD;
            }
            return Self::groups(b, m, 116.0, &found) + 4.0 + PAD;
        }
        b.stage = 2;
        let (look, theme) = (t!("Внешний вид", "Look", ja: "外観", pt: "Aparência", zh: "外观"), t!("Тема", "Theme", ja: "テーマ", pt: "Tema", zh: "主题"));
        b.text(Rect::new(18.0, 116.0, 340.0, 15.0), format!("{look} · {theme}"), LABEL, Tone::Dim);
        b.stage = 3;
        let cw = CARD.0;
        for (i, _) in style::ALL.iter().enumerate() {
            b.put(THEME + i as i32, Rect::new(12.0 + i as f32 * (cw + 8.0), 139.0, cw, 85.0), K::Theme(style::ALL[i]));
        }
        b.stage = 4;
        b.text(Rect::new(18.0, 243.0, 120.0, 16.0), t!("Акцент", "Accent", ja: "アクセント", pt: "Destaque", zh: "强调色"), MEDIUM, Tone::Ink);
        for (i, a) in Accent::ALL.iter().enumerate() {
            b.put(ACCENT + i as i32, Rect::new(220.0 + i as f32 * 32.0, 236.0, 30.0, 30.0), K::Dot(*a));
        }
        b.stage = 5;
        // Appearance: Light / Dark / Auto, a 262 x 32 control at the row's right (the design's `apRow`)
        b.text(Rect::new(18.0, 286.0, 96.0, 16.0), t!("Оформление", "Appearance", ja: "外観", pt: "Aparência", zh: "外观"), MEDIUM, Tone::Ink);
        let ap = Rect::new(W - PAD - 6.0 - APPEARANCE_W, 278.0, APPEARANCE_W, 32.0);
        b.put(0, ap, K::Appearance);
        for k in 0..3 {
            b.put(APPEARANCE + k, Rect::new(ap.x + 2.0 + k as f32 * AP_W, ap.y + 2.0, AP_W, 28.0), K::Hit);
        }
        b.stage = 6;
        b.put(0, Rect::new(18.0, 324.0, 356.0, 1.0), K::Rule(Rgba::white(0.07)));
        // the tiles: two columns of 183 x 58 with 6 between, 2 from the panel's padding
        b.stage = 7;
        let n = self.themes.len();
        let saved = if n > 0 {
            tf!("{} сохранено", "{} saved", ja: "{} 件保存済み", pt: "{} salvos", zh: "{} 个已保存", n)
        } else {
            t!("Сохранить свой вид", "Save your own look", ja: "外観を保存", pt: "Salve seu visual", zh: "保存自己的外观").to_string()
        };
        let mut tiles = vec![
            (GO_COLORS, PALETTE, t!("Цвета", "Colors", ja: "色", pt: "Cores", zh: "颜色"), String::new()),
            (GO_TEMPLATES, GRID, t!("Шаблоны", "Templates", ja: "テンプレート", pt: "Modelos", zh: "模板"), saved),
        ];
        tiles.extend(self.cats().into_iter().filter(|c| !matches!(c.page, Page::Help | Page::Buttons | Page::Glass)).map(|c| (c.go, c.icon, c.short, c.sum)));
        tiles.push((GO_LANG, GLOBE, t!("Язык", "Language", ja: "言語", pt: "Idioma", zh: "语言"), lang().name().to_string()));
        for (i, (id, icon, label, sum)) in tiles.into_iter().enumerate() {
            let r = Rect::new(10.0 + (i % 2) as f32 * 189.0, 335.0 + (i / 2) as f32 * 64.0, 183.0, 58.0);
            b.put(id, r, K::Tile { icon, label, sum, dots: id == GO_COLORS });
        }
        // Updates and Troubleshooting: each as wide as what it holds, and half of the room that is left (`flex: 1 1 auto`)
        b.stage = 8;
        let y = 335.0 + 5.0 * 64.0 - 6.0 + 8.0;
        let version = format!("v{}", self.info.version);
        let (upd, help) = (updates_name(), t!("Диагностика", "Troubleshooting", ja: "トラブル対応", pt: "Diagnóstico", zh: "疑难解答"));
        let w1 = 39.0 + m(upd, BODY) + 10.0 + 13.0 + m(&version, SMALL) + 12.0;
        let w2 = 39.0 + m(help, BODY) + 10.0 + 14.0 + 12.0;
        let w1 = w1 + (372.0 - 6.0 - w1 - w2) / 2.0;
        b.put(GO_UPD, Rect::new(10.0, y, w1, 40.0), K::Foot { icon: DOWNLOAD, label: upd, version: Some(version) });
        b.put(GO_HELP, Rect::new(16.0 + w1, y, 366.0 - w1, 40.0), K::Foot { icon: HELP, label: help, version: None });
        y + 40.0 + 2.0 + PAD
    }

    fn colors_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let mut y = self.head(b, m, t!("Цвета и прозрачность", "Colors and transparency", ja: "色と透明度", pt: "Cores e transparência", zh: "颜色与透明度"), t!("Поверх выбранной темы", "On top of the chosen theme", ja: "選択したテーマの上に適用", pt: "Sobre o tema escolhido", zh: "在所选主题之上"));
        b.text(Rect::new(18.0, y, 356.0, 15.0), t!("Цвета (точка справа: изменён вами)", "Colors (dot on the right: changed by you)", ja: "色 (右の点: 変更済み)", pt: "Cores (ponto à direita: alterada por você)", zh: "颜色（右侧圆点：已由你更改）"), LABEL, Tone::Dim);
        y += 21.0;
        for i in 0..7 {
            let open = self.open == Some(i);
            let h = if open { 108.0 } else { 40.0 };
            b.put(COLOR_ROW + i as i32, Rect::new(PAD, y, CW, 40.0), K::ColorRow { i, open });
            if open {
                for (k, &hex) in CHIPS.iter().take(11).enumerate() {
                    b.put(CHIP + (i * 20 + k) as i32, Rect::new(50.0 + k as f32 * 30.0, y + 42.0, 24.0, 24.0), K::Chip { i, hex: chip(hex) });
                }
                b.put(CHIP + (i * 20 + 11) as i32, Rect::new(50.0, y + 72.0, 24.0, 24.0), K::Chip { i, hex: chip(CHIPS[11]) });
                let theme = t!("Как в теме", "Theme", ja: "テーマ", pt: "Tema", zh: "主题");
                let w = m(theme, Font::new(11.0, 400)).ceil() + 16.0;
                b.put(CHIP + (i * 20 + 12) as i32, Rect::new(80.0, y + 72.0, w, 24.0), K::ChipReset(theme));
            }
            y += h + 1.0;
        }
        y -= 1.0;
        b.text(Rect::new(18.0, y + 14.0, 340.0, 15.0), t!("Непрозрачность панели", "Bar opacity", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度"), LABEL, Tone::Dim);
        y += 37.0;
        let labels: Vec<String> = OPACITIES.iter().map(|v| format!("{v}%")).collect();
        let cur = OPACITIES.iter().position(|&v| v == style::bar_opacity()).unwrap_or(1);
        Self::seg(b, OPACITY, Rect::new(14.0, y, 364.0, 34.0), labels, cur);
        y += 42.0 + 4.0;
        y = Self::row(b, RESET_COLORS, y, Row::new(RESET, t!("Вернуть цвета темы", "Back to the theme's colors", ja: "テーマの色に戻す", pt: "Voltar às cores do tema", zh: "恢复主题颜色")).danger());
        y + PAD
    }

    /// A segmented control in `r` (34 high) and the hit areas of its options.
    fn seg(b: &mut B, base: i32, r: Rect, labels: Vec<String>, cur: usize) {
        let n = labels.len();
        let w = (r.w - 6.0) / n as f32;
        b.put(0, r, K::Seg { labels, cur, base });
        for k in 0..n {
            b.put(base + k as i32, Rect::new(r.x + 3.0 + k as f32 * w, r.y + 3.0, w, 28.0), K::Hit);
        }
    }

    fn templates_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let mut y = self.head(b, m, t!("Шаблоны", "Templates", ja: "テンプレート", pt: "Modelos", zh: "模板"), t!("Свои наборы на любое настроение", "Your own looks for any mood", ja: "気分に合わせたオリジナルの外観", pt: "Suas próprias aparências para qualquer humor", zh: "随心保存自己的外观"));
        b.text(Rect::new(18.0, y, 356.0, 15.0), t!("Мои шаблоны", "My templates", ja: "マイ テンプレート", pt: "Meus modelos", zh: "我的模板"), LABEL, Tone::Dim);
        y += 21.0;
        if self.themes.is_empty() {
            b.put(0, Rect::new(14.0, y, 364.0, 56.0), K::Note(t!("Пока пусто: настройте вид и сохраните", "None yet: set up a look and save it", ja: "まだありません: 外観を設定して保存してください", pt: "Nenhum ainda: monte uma aparência e salve", zh: "暂无：设置好外观后保存").to_string()));
            y += 56.0 + 8.0;
        }
        for (i, th) in self.themes.iter().enumerate().take(MAX_TEMPLATES) {
            let sub = format!("{} · {}%", style_name(th.style), th.opacity);
            match &self.ren {
                // `.tpli`: 36 high in the row, 8 px from its sides
                Some((n, text)) if *n == i => b.put(NAME_FIELD, Rect::new(PAD + 8.0, y + 6.0, CW - 16.0, 36.0), K::Name(text.clone())),
                _ => {
                    b.put(TEMPLATE + i as i32, Rect::new(PAD, y, CW, 48.0), K::Template { name: th.name.clone(), sub, th: i, arm: self.arm.is_some_and(|a| a.0 == i) });
                    // `.tpla`: rename, save to a file, delete; 28 square, 2 apart, 8 from the row's end
                    for k in 0..3 {
                        b.put(TPL_ACT + (i * 3) as i32 + k, tpl_act(Rect::new(PAD, y, CW, 48.0), k), K::Hit);
                    }
                }
            }
            y += 49.0;
        }
        if !self.themes.is_empty() {
            y -= 1.0;
        }
        y += 6.0;
        b.put(0, Rect::new(PAD, y, CW, 1.0), K::Rule(Rgba::white(0.07)));
        y += 7.0;
        let save = t!("Сохранить текущий вид как шаблон", "Save the current look as a template", ja: "現在の外観をテンプレートとして保存", pt: "Salvar a aparência atual como modelo", zh: "将当前外观保存为模板");
        b.put(SAVE, Rect::new(PAD, y, CW, 40.0), K::Action { icon: PLUS, label: save.to_string(), ink: Tone::Accent, h: 40.0 });
        y += 41.0;
        b.put(IMPORT, Rect::new(PAD, y, CW, 40.0), K::Action { icon: FROM_FILE, label: t!("Добавить из файла…", "Add from a file…", ja: "ファイルから追加…", pt: "Adicionar de um arquivo…", zh: "从文件添加…").to_string(), ink: Tone::Ink, h: 40.0 });
        y += 40.0;
        // Follow Windows: a template for the light mode and one for the dark; with both chosen the bar wears the one of its mode
        if !self.themes.is_empty() {
            let val = |name: &str| {
                let saved = self.themes.iter().any(|t| t.name == name);
                Val::Text(if saved { name.to_string() } else { t!("Выбрать…", "Choose…", ja: "選択…", pt: "Escolher…", zh: "选择…").to_string() })
            };
            let mut rows = vec![
                R::Link(FOLLOW, Row::new(SUN, t!("Светлый", "Light", ja: "ライト", pt: "Claro", zh: "浅色")).val(val(&self.follow.light))),
                R::Link(FOLLOW_DARK, Row::new(MOON, t!("Тёмный", "Dark", ja: "ダーク", pt: "Escuro", zh: "深色")).val(val(&self.follow.dark))),
            ];
            if self.follow.any() {
                rows.push(R::Link(FIXED, Row::new(RESET, t!("Использовать постоянный вид", "Use the fixed look", ja: "固定の外観を使う", pt: "Usar a aparência fixa", zh: "使用固定外观"))));
            }
            y = Self::groups(b, m, y, &[Grp { title: t!("Как в Windows", "Follow Windows", ja: "Windows に合わせる", pt: "Seguir o Windows", zh: "跟随 Windows"), rows }]);
        }
        y + PAD
    }

    fn lang_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let mut y = self.head(b, m, t!("Язык", "Language", ja: "言語", pt: "Idioma", zh: "语言"), t!("Язык всех программ WinRust:RE", "The language of every WinRust:RE program", ja: "すべての WinRust:RE プログラムの言語", pt: "O idioma de todos os programas da WinRust:RE", zh: "所有 WinRust:RE 程序的语言"));
        let cur = lang();
        for (i, (l, code)) in [(Lang::En, "EN"), (Lang::Ru, "RU"), (Lang::Ja, "JA"), (Lang::Pt, "PT"), (Lang::Zh, "ZH")].into_iter().enumerate() {
            b.put(LANG + i as i32, Rect::new(PAD, y, CW, 44.0), K::LangRow { code, name: l.name(), on: l == cur });
            y += 45.0;
        }
        y - 1.0 + PAD
    }

    /// The pages of switches, as the machine and the settings are now.
    fn cats(&self) -> Vec<Cat> {
        use style::{ALTTAB_HOVER, CPU_WIDGET, LOAD_GRAPH, PREVIEW_ON_CLICK, PRTSC_REGION, RAM_WIDGET, TRAY_OTHER_MONITORS};
        let s = self.sys;
        let (side, size) = (style::side(), style::bar_size());
        let dock = style::style() == Style::Dock;
        let left_off = dock || side != Side::Bottom;
        let left_sub = if !left_off {
            ""
        } else if side != Side::Bottom {
            t!("Только когда панель снизу", "Only when the bar is at the bottom", ja: "バーが下にあるときのみ", pt: "Só com a barra embaixo", zh: "仅当任务栏在底部时")
        } else {
            t!("В доке кнопки всегда по центру", "The dock keeps buttons centered", ja: "ドックではボタンは常に中央", pt: "No dock os botões ficam no centro", zh: "停靠模式下按钮始终居中")
        };
        let start_sub = if dock { t!("В доке Пуск всегда среди кнопок", "The dock keeps Start among the buttons", ja: "ドックではスタートはボタンの間", pt: "No dock o Iniciar fica entre os botões", zh: "停靠模式下开始按钮在按钮之间") } else { "" };
        let sides = [Side::Bottom, Side::Left, Side::Right];
        let layout = Cat {
            page: Page::Layout,
            go: GO_LAYOUT,
            icon: BAR_ICON,
            short: t!("Панель", "Bar layout", ja: "バー", pt: "Barra", zh: "任务栏"),
            title: t!("Расположение панели", "Bar layout", ja: "バーのレイアウト", pt: "Layout da barra", zh: "任务栏布局"),
            sub: t!("Где она стоит и какого размера", "Where it sits and how big it is", ja: "位置とサイズ", pt: "Onde fica e o tamanho", zh: "位置和大小"),
            sum: format!("{} · {}", side_name(side), size_name(size)),
            groups: vec![
                Grp {
                    title: "",
                    rows: vec![
                        R::Seg { base: SIDE, label: t!("Положение", "Position", ja: "位置", pt: "Posição", zh: "位置"), opts: sides.iter().map(|&s| side_name(s)).collect(), cur: sides.iter().position(|&s| s == side).unwrap_or(0) },
                        R::Seg { base: SIZE, label: t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"), opts: style::BAR_SIZES.map(size_name).to_vec(), cur: style::BAR_SIZES.iter().position(|&v| v == size).unwrap_or(2) },
                    ],
                },
                Grp {
                    title: "",
                    rows: vec![
                        R::Seg {
                            base: AUTOHIDE,
                            label: t!("Скрывать автоматически", "Hide automatically", ja: "自動的に隠す", pt: "Ocultar automaticamente", zh: "自动隐藏"),
                            opts: vec![t!("Нет", "Off", ja: "オフ", pt: "Não", zh: "关闭"), t!("Под окнами", "Under windows", ja: "ウィンドウの下", pt: "Sob janelas", zh: "被窗口遮挡时"), t!("Всегда", "Always", ja: "常に", pt: "Sempre", zh: "始终")],
                            cur: style::AutoHide::ALL.iter().position(|&m| m == style::autohide_mode()).unwrap_or(0),
                        },
                        // a bar that hides takes no room as it is
                        sw(
                            if style::autohide() { 0 } else { BAR_OVER },
                            t!("Не отнимать место у окон", "Do not take space from windows", ja: "ウィンドウの領域を取らない", pt: "Não tirar espaço das janelas", zh: "不占用窗口空间"),
                            t!("Панель лежит поверх развёрнутых окон", "The bar lies on top of maximized windows", ja: "最大化したウィンドウの上にバーを重ねます", pt: "A barra fica sobre as janelas maximizadas", zh: "任务栏覆盖在最大化窗口上"),
                            style::BAR_OVER.get() && !style::autohide(),
                        ),
                        sw(if left_off { 0 } else { BEHAVIOR + 1 }, t!("Кнопки слева, как в Windows 10", "Buttons on the left, like Windows 10", ja: "ボタンを左に配置 (Windows 10 風)", pt: "Botões à esquerda, como no Windows 10", zh: "按钮靠左，如同 Windows 10"), left_sub, style::align_left() && !left_off),
                        sw(if dock { 0 } else { BEHAVIOR + 2 }, t!("Кнопка «Пуск» слева", "Start button on the left", ja: "スタートボタンを左に配置", pt: "Botão Iniciar à esquerda", zh: "开始按钮靠左"), start_sub, style::start_left() && !dock),
                        R::Seg {
                            base: START_SIZE,
                            label: t!("Размер «Пуска»", "Start size", ja: "スタートのサイズ", pt: "Tamanho do Iniciar", zh: "“开始”大小"),
                            opts: vec![t!("Во весь экран", "Full screen", ja: "全画面", pt: "Tela inteira", zh: "全屏"), t!("Компактный", "Compact", ja: "コンパクト", pt: "Compacto", zh: "紧凑")],
                            cur: style::START_COMPACT.get() as usize,
                        },
                        sw(
                            START_FOLD,
                            t!("Папки из «Пуска» Windows", "Folders from the Windows Start menu", ja: "Windows のスタート メニューのフォルダー", pt: "Pastas do menu Iniciar do Windows", zh: "Windows“开始”菜单中的文件夹"),
                            t!("Приложения стоят в тех же папках, что и в Windows", "Apps stand in the same folders as in Windows", ja: "アプリを Windows と同じフォルダーに表示", pt: "Os apps ficam nas mesmas pastas do Windows", zh: "应用按 Windows 中的文件夹排列"),
                            style::START_FOLDERS.get(),
                        ),
                        R::Link(GO_BUTTONS, Row::new(BUTTONS_ICON, t!("Кнопки на панели", "Buttons on the bar", ja: "バーのボタン", pt: "Botões na barra", zh: "任务栏按钮")).chevron()),
                        R::Link(GO_DISPLAYS, Row::new(DISPLAYS_ICON, t!("Дисплеи", "Displays", ja: "ディスプレイ", pt: "Monitores", zh: "显示器")).val(Val::Text(self.displays.len().max(1).to_string()))),
                        // (a vertical bar has no "+N": its buttons shrink as they did)
                        sw(
                            if dock || side != Side::Bottom { 0 } else { FIT },
                            t!("Длина по содержимому", "Fit width to content", ja: "コンテンツに合わせた幅", pt: "Largura pelo conteúdo", zh: "按内容调整宽度"),
                            t!("Для классической и плавающей панели. Не уже 240 px", "For classic and floating bars. At least 240 px", ja: "クラシックとフローティング。最小 240 px", pt: "Barras clássica e flutuante. Mínimo 240 px", zh: "经典和浮动任务栏。至少 240 px"),
                            style::FIT_CONTENT.get() && !dock && side == Side::Bottom,
                        ),
                        sw(
                            if side != Side::Bottom { 0 } else { SHRINK },
                            t!("Уменьшать значки, когда не помещаются", "Shrink icons when they do not fit", ja: "収まらないときはアイコンを縮小", pt: "Reduzir ícones quando não couberem", zh: "放不下时缩小图标"),
                            t!("Что не влезло и после этого, уходит под «+N»", "Whatever still does not fit goes under +N", ja: "それでも収まらない分は「+N」へ", pt: "O que ainda não couber vai para +N", zh: "仍放不下的收进“+N”"),
                            style::SHRINK_ICONS.get() && side == Side::Bottom,
                        ),
                    ],
                },
                // the material, as the design has it under the rest: the switch, and the page with everything else about it
                Grp {
                    title: t!("Материал", "Material", ja: "素材", pt: "Material", zh: "材质"),
                    rows: vec![
                        sw(
                            GLASS_ON,
                            t!("Стекло", "Glass", ja: "ガラス", pt: "Vidro", zh: "玻璃"),
                            t!("Фон за панелью размывается, край подсвечен. Для всех трёх стилей", "Blurs what is behind the bar, with a lit edge. Works with all three styles", ja: "バーの背後をぼかし、縁を明るく。3 つのスタイルすべて", pt: "Desfoca o fundo da barra, com borda iluminada. Nos três estilos", zh: "模糊任务栏背后，边缘发光。三种样式均可"),
                            style::GLASS.get(),
                        ),
                        R::Link(GO_GLASS, Row::new(GLASS_ICON, glass_title()).val(Val::Text(self.glass_sum().to_string()))),
                    ],
                },
            ],
        };
        // the widgets and the second tray are the bar's to draw; the switches keep what was chosen
        let (cpu, ram, tray) = (CPU_WIDGET.get(), RAM_WIDGET.get(), TRAY_OTHER_MONITORS.get());
        let gpu = style::GPU_WIDGET.get();
        let any = cpu || ram || gpu;
        let shown: Vec<&str> = [style::ISLAND.get().then_some(t!("Остров", "Island", ja: "アイランド", pt: "Ilha", zh: "灵动岛")), cpu.then_some("CPU"), ram.then_some("RAM"), gpu.then_some("GPU"), tray.then_some(t!("трей", "tray", ja: "トレイ", pt: "bandeja", zh: "托盘"))].into_iter().flatten().collect();
        let same = style::other_bars() == style::OtherBars::Same;
        // the displays page (#691): the pictures of the displays, which one has the main bar, whether every one has a bar, where the
        // app buttons are, what the other bars hold, and a switch for each display. With one display there is nothing to choose
        let (many, others) = (self.displays.len() > 1, self.displays.iter().filter(|d| !d.main && d.on).count());
        // without another bar the rows about the other bars wait, greyed
        let lone = !style::bar_on_all_displays() || others == 0;
        let seg = |base: i32, label: &'static str, opts: Vec<&'static str>, cur: usize| if lone { R::SegOff { base, label, opts, cur } } else { R::Seg { base, label, opts, cur } };
        let here = |id: i32| if lone { 0 } else { id };
        let displays = Cat {
            page: Page::Displays,
            go: GO_DISPLAYS,
            icon: DISPLAYS_ICON,
            short: t!("Дисплеи", "Displays", ja: "ディスプレイ", pt: "Monitores", zh: "显示器"),
            title: t!("Дисплеи", "Displays", ja: "ディスプレイ", pt: "Monitores", zh: "显示器"),
            sub: t!("Панели на нескольких мониторах", "Bars on more than one monitor", ja: "複数モニターのバー", pt: "Barras em mais de um monitor", zh: "多显示器上的任务栏"),
            sum: match (many, lone, self.displays.len()) {
                (false, ..) => t!("1 дисплей", "1 display", ja: "1 台のディスプレイ", pt: "1 monitor", zh: "1 台显示器").to_string(),
                (_, true, _) => t!("Только основной", "Main only", ja: "メインのみ", pt: "Só no principal", zh: "仅主显示器").to_string(),
                (_, _, 2) => t!("Панель на обоих", "Bar on both", ja: "両方にバー", pt: "Barra nos dois", zh: "两台均有任务栏").to_string(),
                (_, _, n) => tf!("Панель на {} из {}", "Bar on {} of {}", ja: "{} / {} 台にバー", pt: "Barra em {} de {}", zh: "{} / {} 台有任务栏", others + 1, n),
            },
            groups: if many { vec![
                Grp {
                    title: "",
                    rows: self.host_row().into_iter().chain([
                        sw(SHOW_ALL, t!("Панель на всех дисплеях", "Bar on every display", ja: "すべてのディスプレイにバーを表示", pt: "Barra em todos os monitores", zh: "所有显示器都有任务栏"), "", style::bar_on_all_displays()),
                        seg(
                            APPS_ON,
                            t!("Кнопки приложений", "App buttons", ja: "アプリのボタン", pt: "Botões de apps", zh: "应用按钮"),
                            vec![t!("На всех панелях", "On every bar", ja: "すべてのバー", pt: "Em todas as barras", zh: "所有任务栏"), t!("Где окно", "Where the window is", ja: "ウィンドウのある画面", pt: "Onde a janela está", zh: "窗口所在的显示器")],
                            style::apps_on() as usize,
                        ),
                        seg(
                            OTHER_BARS,
                            t!("Остальные панели", "Other bars", ja: "ほかのバー", pt: "Outras barras", zh: "其他任务栏"),
                            vec![t!("Как в Windows 11", "As in Windows 11", ja: "Windows 11 と同じ", pt: "Como no Windows 11", zh: "如 Windows 11"), t!("Как главная", "Like the main one", ja: "メインと同じ", pt: "Como a principal", zh: "与主任务栏相同")],
                            style::other_bars() as usize,
                        ),
                        R::Seg {
                            base: WIN_D,
                            label: t!("Win+D сворачивает окна", "Win+D minimizes windows", ja: "Win+D で最小化するウィンドウ", pt: "Win+D minimiza janelas", zh: "Win+D 最小化窗口"),
                            opts: vec![t!("Всех мониторов", "On all monitors", ja: "すべてのモニター", pt: "Em todos os monitores", zh: "所有显示器"), t!("Только основного", "On the main one", ja: "メインのみ", pt: "Só no principal", zh: "仅主显示器")],
                            cur: usize::from(style::DESKTOP_PRIMARY.get()),
                        },
                    ]).collect(),
                },
                Grp {
                    title: t!("На других мониторах", "On the other monitors", ja: "ほかのモニター", pt: "Nos outros monitores", zh: "其他显示器上"),
                    rows: vec![
                        sw(here(SECOND_START), t!("Кнопка «Пуск»", "Start button", ja: "スタートボタン", pt: "Botão Iniciar", zh: "开始按钮"), "", style::SECOND_START.get()),
                        sw(here(SECOND_PINS), t!("Закреплённые приложения без окон", "Pinned apps without windows", ja: "ウィンドウのないピン留めアプリ", pt: "Apps fixados sem janelas", zh: "没有窗口的固定应用"), "", style::SECOND_PINS.get()),
                        sw(here(SECOND_CLOCK), t!("Часы", "Clock", ja: "時計", pt: "Relógio", zh: "时钟"), "", style::SECOND_CLOCK.get()),
                        // on bars that are the same as the main one the tray is there unless switched off; on the others it is
                        // the chosen icons, when switched on
                        if same {
                            sw(here(BEHAVIOR + 11), t!("Значки трея на других мониторах", "Tray icons on other monitors", ja: "ほかのモニターにトレイ アイコン", pt: "Ícones da bandeja em outros monitores", zh: "在其他显示器显示托盘图标"), "", style::SECOND_TRAY.get())
                        } else {
                            sw(
                                here(BEHAVIOR + 11),
                                t!("Значки трея на других мониторах", "Tray icons on other monitors", ja: "ほかのモニターにトレイ アイコン", pt: "Ícones da bandeja em outros monitores", zh: "在其他显示器显示托盘图标"),
                                t!("Выбранные значки — в меню «⌃» на втором мониторе", "Pick the icons from the “⌃” menu on the second monitor", ja: "2 台目のモニターの「⌃」メニューで選択", pt: "Escolha os ícones no menu “⌃” do segundo monitor", zh: "在第二台显示器的“⌃”菜单中选择图标"),
                                tray,
                            )
                        },
                    ],
                },
                Grp { title: t!("Панель на дисплее", "Bar on a display", ja: "ディスプレイごとのバー", pt: "Barra em um monitor", zh: "显示器上的任务栏"), rows: self.display_rows() },
            ] } else { vec![Grp { title: "", rows: vec![R::Link(0, Row { sub: t!("Здесь появятся его настройки", "Its settings will show up here", ja: "その設定がここに表示されます", pt: "As configurações dele aparecem aqui", zh: "其设置将显示在这里"), ..Row::new(DISPLAYS_ICON, t!("Подключите второй монитор", "Connect a second monitor", ja: "2 台目のモニターを接続してください", pt: "Conecte um segundo monitor", zh: "请连接第二台显示器")) })] }] },
        };
        let widgets = Cat {
            page: Page::Widgets,
            go: GO_WIDGETS,
            icon: WIDGETS,
            short: t!("Виджеты и трей", "Widgets & tray", ja: "ウィジェット", pt: "Widgets", zh: "小组件"),
            title: t!("Виджеты и трей", "Widgets and tray", ja: "ウィジェットとトレイ", pt: "Widgets e bandeja", zh: "小组件和托盘"),
            sub: t!("Что ещё показывать на панели", "What else the bar shows", ja: "バーに表示する項目", pt: "O que mais a barra mostra", zh: "任务栏上还显示什么"),
            sum: if shown.is_empty() { t!("Выключены", "Off", ja: "オフ", pt: "Desativados", zh: "已关闭").to_string() } else { shown.join(" · ") },
            groups: vec![
                Grp {
                    title: "Dynamic Island",
                    rows: vec![
                        sw(
                            ISLAND,
                            t!("Показывать вверху экрана", "Show at the top of the screen", ja: "画面上部に表示", pt: "Mostrar no topo da tela", zh: "在屏幕顶部显示"),
                            t!("Часы, музыка и батарея. Раскрывается, если задержать курсор; щелчок закрепляет, правый щелчок открывает меню", "Clock, music and battery. Rest the pointer to expand, click pins, right-click opens a menu", ja: "時計・音楽・バッテリー。カーソルを止めると展開、クリックで固定、右クリックでメニュー", pt: "Relógio, música e bateria. Parar o cursor expande, clique fixa, botão direito abre um menu", zh: "时钟、音乐和电池。停住指针展开，单击固定，右键打开菜单"),
                            style::ISLAND.get(),
                        ),
                        R::Seg {
                            base: ISLAND_SHAPE,
                            label: t!("Форма", "Shape", ja: "形", pt: "Forma", zh: "形状"),
                            opts: vec![t!("Остров", "Island", ja: "アイランド", pt: "Ilha", zh: "灵动岛"), t!("Вырез", "Notch", ja: "ノッチ", pt: "Entalhe", zh: "刘海")],
                            cur: usize::from(style::ISLAND_NOTCH.get()),
                        },
                        sw(ISLAND_FOLD, t!("Сворачивать в тонкую линию", "Fold to a thin line", ja: "細い線に折りたたむ", pt: "Recolher em linha fina", zh: "收起为细线"), t!("Когда ничего не происходит", "When nothing is happening", ja: "何も起きていないとき", pt: "Quando nada está acontecendo", zh: "空闲时"), style::ISLAND_THIN.get()),
                        R::Seg {
                            base: ISLAND_MAX,
                            label: t!("Когда окно развёрнуто", "When a window is maximized", ja: "ウィンドウ最大化時", pt: "Com janela maximizada", zh: "窗口最大化时"),
                            opts: vec![t!("Линия", "Line", ja: "線", pt: "Linha", zh: "细线"), t!("Место сверху", "Make room", ja: "上を空ける", pt: "Abrir espaço", zh: "留出空间"), t!("Поверх", "On top", ja: "前面", pt: "Por cima", zh: "置顶")],
                            cur: style::island_max() as usize,
                        },
                        sw(ISLAND_PC, t!("Показывать процессор, память и сеть", "Show the processor, memory and network", ja: "プロセッサ、メモリ、ネットワークを表示", pt: "Mostrar processador, memória e rede", zh: "显示处理器、内存和网络"), t!("Пока играет музыка, показания видны в раскрытом острове", "While music plays, open the island to see them", ja: "音楽の再生中は展開すると表示されます", pt: "Com música tocando, abra a ilha para ver", zh: "播放音乐时展开后可见"), style::ISLAND_PC.get()),
                        R::Seg {
                            base: ISLAND_DELAY,
                            label: t!("Задержка перед раскрытием", "Delay before it opens", ja: "展開までの時間", pt: "Atraso antes de abrir", zh: "展开前的延迟"),
                            opts: vec![t!("Короткая", "Short", ja: "短い", pt: "Curto", zh: "短"), t!("Обычная", "Normal", ja: "標準", pt: "Normal", zh: "正常"), t!("Длинная", "Long", ja: "長い", pt: "Longo", zh: "长")],
                            cur: style::island_delay() as usize,
                        },
                        sw(ISLAND_FULL, t!("Показывать и над полноэкранными приложениями", "Show over full-screen apps too", ja: "全画面アプリの上にも表示", pt: "Mostrar também sobre apps em tela cheia", zh: "全屏应用上方也显示"), "", style::ISLAND_FULL.get()),
                        sw(ISLAND_KEEP, t!("Не сворачивать при воспроизведении", "Stay open while music plays", ja: "再生中は折りたたまない", pt: "Não recolher durante a reprodução", zh: "播放时不收起"), "", style::ISLAND_KEEP.get()),
                    ],
                },
                Grp {
                    title: t!("Часы и календарь", "Clock and calendar", ja: "時計とカレンダー", pt: "Relógio e calendário", zh: "时钟和日历"),
                    rows: vec![R::Link(GO_CAL, {
                        let n = crate::calendars::with(|b| b.cals.len());
                        let row = Row { sub: cal_page::link_sub(), ..Row::new(cal_page::CAL_ICON, cal_page::title()) };
                        if n == 0 { row.chevron() } else { row.val(Val::Text(n.to_string())) }
                    })],
                },
                Grp {
                    title: t!("Bluetooth и устройства", "Bluetooth and devices", ja: "Bluetooth とデバイス", pt: "Bluetooth e dispositivos", zh: "蓝牙和设备"),
                    rows: vec![R::Seg {
                        base: DEV_BATTERY,
                        label: t!("Заряд устройств на панели", "Device battery on the bar", ja: "バーのデバイス残量", pt: "Bateria dos dispositivos na barra", zh: "任务栏上的设备电量"),
                        opts: vec![t!("Когда мало", "When low", ja: "残量低下時", pt: "Quando baixa", zh: "电量低时"), t!("Всегда", "Always", ja: "常に", pt: "Sempre", zh: "始终"), t!("Нет", "Never", ja: "なし", pt: "Nunca", zh: "从不")],
                        cur: style::device_battery() as usize,
                    }],
                },
                Grp {
                    title: t!("Нагрузка системы", "System load", ja: "システム負荷", pt: "Carga do sistema", zh: "系统负载"),
                    rows: vec![
                        sw(BEHAVIOR + 8, t!("Процессор на панели", "Processor on the bar", ja: "バーにプロセッサを表示", pt: "Processador na barra", zh: "在任务栏显示处理器"), t!("Обновляется раз в секунду", "Updates once a second", ja: "1 秒ごとに更新", pt: "Atualiza a cada segundo", zh: "每秒更新一次"), cpu),
                        sw(BEHAVIOR + 9, t!("Память на панели", "Memory on the bar", ja: "バーにメモリを表示", pt: "Memória na barra", zh: "在任务栏显示内存"), "", ram),
                        sw(GPU, t!("Видеокарта на панели", "Graphics card on the bar", ja: "バーにグラフィックスを表示", pt: "Placa de vídeo na barra", zh: "在任务栏显示显卡"), "", gpu),
                        sw(NET, t!("Сеть на панели", "Network on the bar", ja: "バーにネットワークを表示", pt: "Rede na barra", zh: "在任务栏显示网络"), t!("Загрузка и отдача, раз в секунду", "Download and upload, every second", ja: "ダウンロードとアップロード、毎秒", pt: "Download e upload, a cada segundo", zh: "下载和上传，每秒"), style::NET_WIDGET.get()),
                        sw(
                            if any { BEHAVIOR + 10 } else { 0 },
                            t!("График за последнюю минуту", "Graph of the last minute", ja: "直近 1 分のグラフ", pt: "Gráfico do último minuto", zh: "最近一分钟的图表"),
                            if any {
                                t!("Вместо кольца-индикатора", "Instead of the ring gauge", ja: "リング ゲージの代わりに", pt: "Em vez do anel", zh: "代替环形指示")
                            } else {
                                t!("Сначала включите процессор, память или видеокарту", "Turn on processor, memory or graphics card first", ja: "先にプロセッサ、メモリ、グラフィックスのいずれかをオンに", pt: "Ative processador, memória ou placa de vídeo primeiro", zh: "请先开启处理器、内存或显卡")
                            },
                            any && LOAD_GRAPH.get(),
                        ),
                    ],
                },
            ],
        };
        let tile = Row { val: Val::Text("Ctrl+Alt+W".to_string()), check: self.tiled, ..Row::new(TILE_ICON, t!("Разложить окна плиткой", "Tile the windows", ja: "ウィンドウを並べて表示", pt: "Lado a lado", zh: "平铺窗口")) };
        let windows = Cat {
            page: Page::Windows,
            go: GO_WINDOWS,
            icon: TILE_ICON,
            short: t!("Окна", "Windows", ja: "ウィンドウ", pt: "Janelas", zh: "窗口"),
            title: t!("Окна", "Windows", ja: "ウィンドウ", pt: "Janelas", zh: "窗口"),
            sub: t!("Как окна встают, переключаются и двигаются", "How windows snap, switch and move", ja: "スナップ、切り替え、アニメーション", pt: "Como as janelas encaixam e alternam", zh: "窗口的吸附、切换与动画"),
            sum: t!("Alt+Tab, анимации", "Snapping, Alt+Tab", ja: "スナップ、Alt+Tab", pt: "Encaixe, Alt+Tab", zh: "吸附、Alt+Tab").to_string(),
            groups: vec![
                Grp {
                    title: t!("Расстановка", "Arranging", ja: "配置", pt: "Organização", zh: "排列"),
                    rows: vec![sw(BEHAVIOR + 4, t!("Окна прилипают к краям и друг к другу", "Windows stick to edges and each other", ja: "ウィンドウを端やほかのウィンドウに吸着", pt: "Janelas grudam nas bordas e umas nas outras", zh: "窗口吸附到屏幕边缘和其他窗口"), "", crate::stick()), sw(DRAG_SNAP, t!("Привязка к краю при перетаскивании", "Snap to the screen edge when dragging", ja: "ドラッグ時に画面端へスナップ", pt: "Encaixar na borda ao arrastar", zh: "拖动时吸附屏幕边缘"), t!("Подсветка показывает, куда встанет окно", "A highlight shows where the window will land", ja: "移動先がハイライトされます", pt: "Um destaque mostra onde a janela vai parar", zh: "高亮显示窗口将停靠的位置"), crate::drag_snap()), R::Link(TILE, tile)],
                },
                Grp {
                    title: "Alt+Tab",
                    rows: vec![
                        sw(BEHAVIOR + 3, t!("Только окна этого монитора", "Only windows on this monitor", ja: "このモニターのウィンドウのみ", pt: "Só janelas deste monitor", zh: "仅此显示器上的窗口"), "", style::alttab_per_monitor()),
                        sw(BEHAVIOR + 5, t!("Выбирать окно наведением мыши", "Pointing at a window selects it", ja: "ポインターを合わせて選択", pt: "Apontar seleciona a janela", zh: "鼠标指向即选中窗口"), "", ALTTAB_HOVER.get()),
                    ],
                },
                Grp { title: "", rows: vec![R::Link(GO_APPBTN, Row::new(GRID, t!("Кнопки приложений", "App buttons", ja: "アプリ ボタン", pt: "Botões de apps", zh: "应用按钮")).chevron())] },
                Grp {
                    title: t!("Анимации", "Animations", ja: "アニメーション", pt: "Animações", zh: "动画"),
                    rows: vec![R::Seg {
                        base: ANIM,
                        label: t!("Движение интерфейса", "Interface motion", ja: "インターフェイスの動き", pt: "Movimento da interface", zh: "界面动效"),
                        opts: vec![t!("Полные", "Full", ja: "フル", pt: "Completas", zh: "完整"), t!("Короткие", "Reduced", ja: "控えめ", pt: "Reduzidas", zh: "精简"), t!("Выкл.", "Off", ja: "オフ", pt: "Desl.", zh: "关闭")],
                        cur: style::anim_choice() as usize,
                    }],
                },
            ],
        };
        // the app buttons' page: what a button of a running app shows and does (split off the Windows page, which a 900 px screen holds no more)
        let apps = Cat {
            page: Page::AppButtons,
            go: GO_APPBTN,
            icon: GRID,
            short: t!("Кнопки приложений", "App buttons", ja: "アプリ ボタン", pt: "Botões de apps", zh: "应用按钮"),
            title: t!("Кнопки приложений", "App buttons", ja: "アプリ ボタン", pt: "Botões de apps", zh: "应用按钮"),
            sub: t!("Метка, значки и клик по кнопке", "Indicator, badges and clicks", ja: "インジケーター、バッジ、クリック", pt: "Indicador, selos e cliques", zh: "指示、徽标与单击"),
            sum: match style::mark() {
                style::Mark::Pill => t!("Полоска", "Line", ja: "ライン", pt: "Linha", zh: "线条"),
                style::Mark::Dot => t!("Точки", "Dots", ja: "ドット", pt: "Pontos", zh: "圆点"),
                style::Mark::None => t!("Без метки", "No indicator", ja: "インジケーターなし", pt: "Sem indicador", zh: "无指示"),
            }.to_string(),
            groups: vec![
                Grp {
                    title: t!("Метка и значки", "Indicator and badges", ja: "インジケーターとバッジ", pt: "Indicador e selos", zh: "指示和徽标"),
                    rows: vec![
                        R::Seg {
                            base: MARK,
                            label: t!("Метка запущенной программы", "Running app indicator", ja: "実行中インジケーター", pt: "Indicador de app aberto", zh: "运行指示"),
                            opts: vec![t!("Полоска", "Line", ja: "ライン", pt: "Linha", zh: "线条"), t!("Точки", "Dots", ja: "ドット", pt: "Pontos", zh: "圆点"), t!("Нет", "None", ja: "なし", pt: "Nenhum", zh: "无")],
                            cur: style::mark() as usize,
                        },
                        sw(DISCORD, t!("Число непрочитанных у Discord", "Discord unread count", ja: "Discord の未読数", pt: "Não lidas do Discord", zh: "Discord 未读数"), t!("Красный значок в углу кнопки", "A red badge in the corner of the button", ja: "ボタンの角に赤いバッジ", pt: "Selo vermelho no canto do botão", zh: "按钮角上的红色徽标"), style::DISCORD_COUNT.get()),
                        sw(ATT_DOT, t!("Точка, когда программа просит внимания", "Dot when an app needs attention", ja: "注意が必要なときにドット", pt: "Ponto quando um app pede atenção", zh: "应用需要注意时显示圆点"), t!("Вместо заливки всей кнопки", "Instead of filling the whole button", ja: "ボタン全体の塗りの代わりに", pt: "Em vez de preencher o botão", zh: "代替整个按钮高亮"), style::ATTENTION_DOT.get()),
                        sw(TRAY_DOT, t!("Точка на значке в трее", "Dot on the tray icon", ja: "トレイ アイコンにもドット", pt: "Ponto no ícone da bandeja", zh: "在托盘图标上显示圆点"), t!("Для программ, у которых нет кнопки на панели", "For apps without a button on the bar", ja: "バーにボタンがないアプリ向け", pt: "Para apps sem botão na barra", zh: "用于任务栏上没有按钮的应用"), style::TRAY_DOT.get()),
                    ],
                },
                Grp {
                    title: t!("Клик по кнопке", "Clicking a button", ja: "ボタンのクリック", pt: "Clique no botão", zh: "单击按钮"),
                    rows: vec![
                        R::Seg {
                            base: GROUP_CLICK,
                            label: t!("Если окон несколько", "When an app has several windows", ja: "ウィンドウが複数のとき", pt: "Quando o app tem várias janelas", zh: "应用有多个窗口时"),
                            opts: vec![t!("Выбор окна", "Pick a window", ja: "ウィンドウを選択", pt: "Escolher janela", zh: "选择窗口"), t!("Свернуть", "Minimize", ja: "最小化", pt: "Minimizar", zh: "最小化"), t!("По кругу", "Next window", ja: "次のウィンドウ", pt: "Próxima janela", zh: "下一个窗口")],
                            cur: style::group_click() as usize,
                        },
                        sw(BEHAVIOR + 6, t!("Клик показывает превью, если окон несколько", "A click shows previews when an app has several windows", ja: "複数ウィンドウのときはクリックでプレビュー", pt: "Clique mostra prévias com várias janelas", zh: "有多个窗口时单击显示预览"), "", PREVIEW_ON_CLICK.get()),
                        sw(MIDDLE_NEW, t!("Средний клик открывает новое окно", "Middle click opens a new window", ja: "中クリックで新しいウィンドウ", pt: "Clique do meio abre nova janela", zh: "中键单击打开新窗口"), t!("Вместо закрытия окна", "Instead of closing the window", ja: "ウィンドウを閉じる代わりに", pt: "Em vez de fechar a janela", zh: "代替关闭窗口"), style::MIDDLE_NEW.get()),
                        sw(BEHAVIOR + 18, t!("Своя кнопка у каждого окна", "A button for every window", ja: "ウィンドウごとにボタンを表示", pt: "Um botão para cada janela", zh: "每个窗口都有自己的按钮"), "", style::NEVER_COMBINE.get()),
                        sw(BEHAVIOR + 19, t!("«Завершить процесс» в меню приложения", "“End process” in the app menu", ja: "アプリのメニューに「プロセスを終了」", pt: "Finalizar processo no menu do app", zh: "应用菜单中的“结束进程”"), "", style::SHOW_KILL.get()),
                    ],
                },
            ],
        };
        // what the installer set up is shown as the machine has it (`id` 0); Alt+Space and PrtSc are the bar's own
        let prt = PRTSC_REGION.get();
        // the combinations as they are now; an action without one is off (the search shows the one its switch brings back)
        let has = |a| s.keys.of(a) != keys::NONE;
        let caps = |a| if has(a) { keys::caps(s.keys.of(a)) } else { vec!["\u{2014}".to_string()] };
        let (search, clip, emoji) = (s.search_on(), s.clipboard && has(keys::Act::Clipboard), has(keys::Act::Emoji));
        let search_caps = keys::caps(if has(keys::Act::Search) { s.keys.of(keys::Act::Search) } else { keys::Act::Search.action().key });
        let on = [search, s.taskmgr_key, clip, emoji, prt].into_iter().filter(|&on| on).count();
        let keys = Cat {
            page: Page::Keys,
            go: GO_KEYS,
            icon: KEYS,
            short: t!("Клавиши", "Shortcuts", ja: "ショートカット", pt: "Atalhos", zh: "快捷键"),
            title: t!("Горячие клавиши", "Keyboard shortcuts", ja: "ショートカット キー", pt: "Atalhos de teclado", zh: "键盘快捷键"),
            sub: t!("Какие сочетания WinRust:RE берёт на себя", "Which shortcuts WinRust:RE takes over", ja: "WinRust:RE が受け持つショートカット", pt: "Quais atalhos o WinRust:RE assume", zh: "WinRust:RE 接管哪些快捷键"),
            sum: tf!("{} из 5 вкл.", "{} of 5 on", ja: "{} / 5 オン", pt: "{} de 5 ativos", zh: "{} / 5 已开启", on),
            groups: vec![Grp {
                title: "",
                rows: vec![
                    R::Sw { id: ALT_SPACE, label: t!("Поиск WinRust:RE", "WinRust:RE search", ja: "WinRust:RE 検索", pt: "Pesquisa do WinRust:RE", zh: "WinRust:RE 搜索"), sub: "", kbd: search_caps, on: search },
                    R::Sw { id: 0, label: t!("Диспетчер задач WinRust:RE", "WinRust:RE Task Manager", ja: "WinRust:RE タスク マネージャー", pt: "Gerenciador de Tarefas do WinRust:RE", zh: "WinRust:RE 任务管理器"), sub: "", kbd: caps(keys::Act::TaskManager), on: s.taskmgr_key },
                    R::Sw {
                        id: 0,
                        label: t!("История буфера обмена", "Clipboard history", ja: "クリップボードの履歴", pt: "Histórico da área de transferência", zh: "剪贴板历史记录"),
                        sub: t!("Текст и изображения, хранятся в памяти. Когда Проводник не оболочка", "Text and images, kept in memory. When Explorer is not the shell", ja: "テキストと画像をメモリに保持。エクスプローラーがシェルでないとき", pt: "Texto e imagens, mantidos na memória. Quando o Explorer não é o shell", zh: "文本和图片，保存在内存中。资源管理器不是外壳时"),
                        kbd: caps(keys::Act::Clipboard),
                        on: clip,
                    },
                    // the bar's own emoji picker (#581): always there while Explorer is not the shell, as upstream's cannot be turned off
                    R::Sw { id: 0, label: t!("Эмодзи и символы", "Emoji and symbols", ja: "絵文字と記号", pt: "Emoji e símbolos", zh: "表情符号和符号"), sub: t!("Окно у курсора, рядом история буфера", "Opens at the cursor, next to clipboard history", ja: "カーソル位置に表示、クリップボード履歴と一緒に", pt: "Abre no cursor, junto ao histórico", zh: "在光标处打开，旁边是剪贴板历史"), kbd: caps(keys::Act::Emoji), on: emoji },
                    R::Sw { id: BEHAVIOR + 7, label: t!("Снимок выделенной области", "Capture a region", ja: "範囲を選択してキャプチャ", pt: "Capturar uma região", zh: "截取所选区域"), sub: t!("Вместо снимка всего экрана", "Instead of the whole screen", ja: "全画面の代わりに", pt: "Em vez da tela inteira", zh: "代替全屏截图"), kbd: crate::shotcfg::key_caps(s.capture), on: prt },
                ],
            },
            // the capture key, the folder, the format and the upload have a page of their own
            Grp {
                title: shot_page::title(),
                rows: vec![R::Link(GO_SHOT, Row::new(shot_page_icon(), t!("Папка, формат и загрузка", "Folder, format and upload", ja: "フォルダー、形式、アップロード", pt: "Pasta, formato e upload", zh: "文件夹、格式和上传")).val(Val::Text(self.shot.summary())))],
            }],
        };
        let system = Cat {
            page: Page::System,
            go: GO_SYSTEM,
            icon: SYSTEM,
            short: t!("Интеграция", "Integration", ja: "統合", pt: "Integração", zh: "集成"),
            title: t!("Интеграция с Windows", "Windows integration", ja: "Windows との統合", pt: "Integração com o Windows", zh: "与 Windows 集成"),
            sub: t!("Что WinRust:RE заменяет в системе", "What WinRust:RE replaces in the system", ja: "WinRust:RE が置き換えるもの", pt: "O que o WinRust:RE substitui", zh: "WinRust:RE 在系统中替换的内容"),
            sum: t!("Оболочка и поиск", "Shell and search", ja: "シェルと検索", pt: "Shell e pesquisa", zh: "外壳和搜索").to_string(),
            groups: vec![
                Grp {
                    title: t!("Оболочка", "Shell", ja: "シェル", pt: "Shell", zh: "外壳"),
                    rows: vec![
                        sw(0, t!("WinRust:RE вместо Проводника как оболочка", "WinRust:RE replaces Explorer as the shell", ja: "エクスプローラーの代わりに WinRust:RE をシェルにする", pt: "WinRust:RE substitui o Explorer como shell", zh: "WinRust:RE 代替资源管理器作为外壳"), t!("Применится после повторного входа", "Applies after you sign in again", ja: "次回のサインイン後に適用", pt: "Vale após entrar novamente", zh: "重新登录后生效"), s.shell),
                        sw(0, t!("Диспетчер задач остаётся в трее при закрытии", "Task Manager stays in the tray when closed", ja: "タスク マネージャーを閉じてもトレイに残す", pt: "O Gerenciador de Tarefas fica na bandeja ao fechar", zh: "关闭任务管理器时保留在托盘"), "", s.tray.unwrap_or(false)),
                        R::Seg {
                            base: WIN_I,
                            label: t!("Win+I открывает", "Win+I opens", ja: "Win+I で開くもの", pt: "Win+I abre", zh: "Win+I 打开"),
                            opts: vec![t!("Настройки WinRust", "WinRust Settings", ja: "WinRust の設定", pt: "Config. do WinRust", zh: "WinRust 设置"), t!("Параметры Windows", "Windows Settings", ja: "Windows の設定", pt: "Config. do Windows", zh: "Windows 设置")],
                            cur: usize::from(if cfg!(test) { style::WIN_I_WINDOWS.get() } else { winrust_common::keys::win_i_windows() }),
                        },
                    ],
                },
                Grp {
                    title: t!("Части Windows", "Parts of Windows", ja: "Windows の機能", pt: "Partes do Windows", zh: "Windows 组件"),
                    rows: vec![
                        sw(0, t!("Отключить поиск Windows (WSearch)", "Turn off Windows Search (WSearch)", ja: "Windows Search (WSearch) をオフにする", pt: "Desativar a Pesquisa do Windows (WSearch)", zh: "关闭 Windows 搜索 (WSearch)"), t!("При удалении всё вернётся как было", "Put back when WinRust is removed", ja: "WinRust の削除時に元に戻ります", pt: "Volta ao normal ao remover o WinRust", zh: "卸载 WinRust 时恢复"), s.wsearch_off.unwrap_or(false)),
                        sw(0, t!("Скрыть панель задач Windows", "Hide the Windows taskbar", ja: "Windows のタスク バーを隠す", pt: "Ocultar a barra de tarefas do Windows", zh: "隐藏 Windows 任务栏"), "", s.taskbar_hidden),
                    ],
                },
            ],
        };
        let log = Row { sub: "%ProgramData%\\plugin-launcher\\install.log", ..Row::new(FILE, t!("Открыть журнал установки", "Open the install log", ja: "インストール ログを開く", pt: "Abrir o log de instalação", zh: "打开安装日志")).chevron() };
        let help = Cat {
            page: Page::Help,
            go: GO_HELP,
            icon: HELP,
            short: "",
            title: t!("Диагностика и сброс", "Troubleshooting", ja: "トラブルシューティング", pt: "Solução de problemas", zh: "疑难解答"),
            sub: t!("Если что-то пошло не так", "When something goes wrong", ja: "問題が起きたとき", pt: "Quando algo dá errado", zh: "出现问题时"),
            sum: String::new(),
            groups: vec![
                Grp { title: "", rows: vec![R::Link(OPEN_LOG, log), R::Link(RESTART, Row::new(REFRESH, t!("Перезапустить панель", "Restart the bar", ja: "バーを再起動", pt: "Reiniciar a barra", zh: "重启任务栏")))] },
                Grp { title: "", rows: vec![R::Link(GO_RESET, Row::new(RESET, t!("Сбросить всё по умолчанию…", "Reset everything to defaults…", ja: "すべて初期設定に戻す…", pt: "Restaurar tudo ao padrão…", zh: "将所有设置恢复默认…")).chevron().danger())] },
            ],
        };
        let buttons = Cat {
            page: Page::Buttons, go: GO_BUTTONS, icon: BUTTONS_ICON,
            short: t!("Кнопки на панели", "Buttons on the bar", ja: "バーのボタン", pt: "Botões na barra", zh: "任务栏按钮"), title: t!("Кнопки на панели", "Buttons on the bar", ja: "バーのボタン", pt: "Botões na barra", zh: "任务栏按钮"),
            sub: t!("Что стоит на панели и какого размера", "What sits on the bar and how big it is", ja: "バーに置くものとその大きさ", pt: "O que fica na barra e o tamanho", zh: "任务栏上有什么以及大小"),
            sum: String::new(),
            groups: vec![
                Grp { title: t!("Показывать", "Show", ja: "表示", pt: "Mostrar", zh: "显示"), rows: vec![
                    sw(BEHAVIOR + 12, t!("Настройки панели", "Bar settings", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置"), "", style::SHOW_GEAR.get()),
                    sw(BEHAVIOR + 13, t!("Поиск", "Search", ja: "検索", pt: "Pesquisa", zh: "搜索"), "", style::SHOW_SEARCH.get()),
                    sw(BEHAVIOR + 14, t!("Представление задач", "Task view", ja: "タスク ビュー", pt: "Visão de tarefas", zh: "任务视图"), "", style::SHOW_TASKVIEW.get()),
                    sw(SHOW_TRAY, t!("Скрытые значки", "Hidden icons", ja: "隠れているアイコン", pt: "Ícones ocultos", zh: "隐藏的图标"), "", style::SHOW_TRAY.get()),
                    sw(BEHAVIOR + 15, t!("Язык ввода", "Input language", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言"), "", style::SHOW_INPUT_LANGUAGE.get()),
                    sw(BEHAVIOR + 16, t!("Перезагрузка", "Restart", ja: "再起動", pt: "Reiniciar", zh: "重启"), "", style::SHOW_RESTART.get()),
                    sw(BEHAVIOR + 17, t!("Выключение", "Shut down", ja: "シャットダウン", pt: "Desligar", zh: "关机"), "", style::SHOW_SHUTDOWN.get()),
                    sw(if s.hibernate { HIBERNATE } else { 0 }, t!("Гибернация", "Hibernate", ja: "休止状態", pt: "Hibernar", zh: "休眠"), if s.hibernate { "" } else { t!("На этом компьютере гибернация выключена", "Hibernation is off on this PC", ja: "この PC では休止状態がオフです", pt: "A hibernação está desativada neste PC", zh: "此电脑已关闭休眠") }, s.hibernate && style::SHOW_HIBERNATE.get()),
                    sw(RECYCLE, t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站"), "", style::SHOW_RECYCLE.get()),
                ] },
                Grp { title: t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"), rows: vec![
                    R::Seg {
                        base: APP_ICON,
                        label: t!("Значки программ", "App icons", ja: "アプリのアイコン", pt: "Ícones dos aplicativos", zh: "应用图标"),
                        opts: vec![t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动"), "16", "20", "24", "28", "32"],
                        cur: style::APP_ICON_SIZES.iter().position(|&s| s == style::app_icon()).unwrap_or(0),
                    },
                    R::Seg {
                        base: ICON_GAP,
                        label: t!("Расстояние между значками", "Space between icons", ja: "アイコンの間隔", pt: "Espaço entre ícones", zh: "图标间距"),
                        opts: vec![t!("Минимум", "Tightest", ja: "最小", pt: "Mínimo", zh: "最紧"), t!("Плотно", "Tight", ja: "狭い", pt: "Apertado", zh: "紧凑"), t!("Обычно", "Normal", ja: "標準", pt: "Normal", zh: "正常"), t!("Широко", "Wide", ja: "広い", pt: "Largo", zh: "宽"), t!("Максимум", "Widest", ja: "最大", pt: "Máximo", zh: "最宽")],
                        cur: style::ICON_GAPS.iter().position(|&g| g == style::icon_gap()).unwrap_or(2),
                    },
                    R::Seg {
                        base: TRAY_PX,
                        label: t!("Значки трея", "Tray icons", ja: "トレイ アイコン", pt: "Ícones da bandeja", zh: "托盘图标"),
                        opts: vec![t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动"), "16", "20", "22", "24"],
                        cur: style::TRAY_ICON_SIZES.iter().position(|&s| s == style::tray_icon()).unwrap_or(0),
                    },
                ] },
                Grp { title: t!("Часы", "Clock", ja: "時計", pt: "Relógio", zh: "时钟"), rows: vec![sw(CLOCK_SEC, t!("Секунды", "Seconds", ja: "秒", pt: "Segundos", zh: "秒"), "", style::CLOCK_SECONDS.get())] },
            ],
        };
        vec![layout, displays, apps, widgets, windows, keys, system, help, buttons, self.glass_cat()]
    }

    /// The "Glass and icons" page (under Layout): the material, the dock's icons, search and the full-screen tab, the battery.
    /// Density and the lit edge are greyed out while glass is off or solid, the tint while it is off, the icons' size off the dock.
    fn glass_cat(&self) -> Cat {
        let on = style::GLASS.get();
        Self::glass_page(on, on && (self.info.glass)().is_some(), style::style() == Style::Dock)
    }

    /// The page for a glass that is `on`, solid now (`flat`) and on the dock or not.
    fn glass_page(on: bool, flat: bool, dock: bool) -> Cat {
        use style::{DOCK_LABEL, DOCK_LIFT, DockFull, DockIcon, DockSearch, GLASS_BATTERY, GLASS_RIM, GlassDensity, GlassTint};
        let place = |all: usize, cur: usize| cur.min(all - 1);
        let seg = |live: bool, base: i32, label: &'static str, opts: Vec<&'static str>, cur: usize| if live { R::Seg { base, label, opts, cur } } else { R::SegOff { base, label, opts, cur } };
        Cat {
            page: Page::Glass,
            go: GO_GLASS,
            icon: GLASS_ICON,
            short: glass_title(),
            title: glass_title(),
            sub: t!("Материал панели, значки и поиск", "Bar material, icons and search", ja: "バーの素材、アイコン、検索", pt: "Material da barra, ícones e pesquisa", zh: "任务栏材质、图标和搜索"),
            sum: String::new(),
            groups: vec![
                Grp {
                    title: t!("Материал", "Material", ja: "素材", pt: "Material", zh: "材质"),
                    rows: vec![
                        sw(GLASS_ON + 1, t!("Стекло", "Glass", ja: "ガラス", pt: "Vidro", zh: "玻璃"), "", on),
                        seg(on && !flat, GLASS_DENSITY, t!("Плотность", "Density", ja: "密度", pt: "Densidade", zh: "密度"), GlassDensity::ALL.iter().map(|&d| density_name(d)).collect(), place(3, style::glass_density() as usize)),
                        seg(
                            on,
                            GLASS_TINT,
                            t!("Оттенок", "Tint", ja: "色合い", pt: "Tom", zh: "色调"),
                            vec![t!("Как у панели", "Bar colour", ja: "バーの色", pt: "Cor da barra", zh: "任务栏颜色"), t!("Светлый", "Light", ja: "ライト", pt: "Claro", zh: "浅色"), t!("Тёмный", "Dark", ja: "ダーク", pt: "Escuro", zh: "深色")],
                            GlassTint::ALL.iter().position(|&v| v == style::glass_tint()).unwrap_or(0),
                        ),
                        sw(if on && !flat { GLASS_FLAG } else { 0 }, t!("Светлая кромка", "Lit edge", ja: "明るい縁", pt: "Borda iluminada", zh: "亮边"), t!("Тонкий блик по верху и низу", "A thin highlight along the top and bottom", ja: "上下に細いハイライト", pt: "Um brilho fino em cima e embaixo", zh: "上下细高光"), GLASS_RIM.get()),
                    ],
                },
                Grp {
                    title: t!("Значки", "Icons", ja: "アイコン", pt: "Ícones", zh: "图标"),
                    rows: vec![
                        seg(on && dock, DOCK_ICON, t!("Размер на доке", "Size on the dock", ja: "ドックでのサイズ", pt: "Tamanho no dock", zh: "停靠栏中的大小"), vec!["S · 32", "M · 40", "L · 46", "XL · 52"], DockIcon::ALL.iter().position(|&v| v == style::dock_icon()).unwrap_or(1)),
                        sw(GLASS_FLAG + 2, t!("Приподнимать при наведении", "Lift on hover", ja: "ホバーで持ち上げる", pt: "Elevar ao passar o mouse", zh: "悬停时抬起"), t!("Соседи тоже чуть растут", "Neighbours grow a little too", ja: "隣も少し大きく", pt: "Os vizinhos crescem um pouco", zh: "相邻图标也略微放大"), DOCK_LIFT.get()),
                        sw(GLASS_FLAG + 3, t!("Название над значком", "Name above the icon", ja: "アイコンの上に名前", pt: "Nome acima do ícone", zh: "图标上方显示名称"), t!("Вместо всплывающей подсказки", "Instead of the tooltip", ja: "ツールチップの代わり", pt: "Em vez da dica", zh: "代替工具提示"), DOCK_LABEL.get()),
                    ],
                },
                Grp {
                    title: t!("На панели", "On the bar", ja: "バー上", pt: "Na barra", zh: "任务栏上"),
                    rows: vec![
                        R::Seg {
                            base: DOCK_SEARCH,
                            label: t!("Поиск", "Search", ja: "検索", pt: "Pesquisa", zh: "搜索"),
                            opts: vec![t!("Нет", "None", ja: "なし", pt: "Nenhum", zh: "无"), t!("Значок", "Icon", ja: "アイコン", pt: "Ícone", zh: "图标"), t!("Поле", "Field", ja: "フィールド", pt: "Campo", zh: "搜索框")],
                            cur: DockSearch::ALL.iter().position(|&v| v == style::dock_search()).unwrap_or(1),
                        },
                        R::Seg {
                            base: DOCK_FULL,
                            label: t!("Поверх полноэкранного окна", "Over a full-screen window", ja: "全画面ウィンドウの上", pt: "Sobre janela em tela cheia", zh: "全屏窗口上方"),
                            opts: vec![t!("Язычок", "Tab", ja: "タブ", pt: "Aba", zh: "小标签"), t!("Скрыт", "Hidden", ja: "非表示", pt: "Oculto", zh: "隐藏"), t!("Поверх", "On top", ja: "最前面", pt: "Por cima", zh: "置顶")],
                            cur: DockFull::ALL.iter().position(|&v| v == style::dock_full()).unwrap_or(0),
                        },
                    ],
                },
                Grp {
                    title: t!("Экономия", "Power", ja: "省電力", pt: "Energia", zh: "节能"),
                    rows: vec![sw(GLASS_FLAG + 1, t!("На батарее — без размытия", "No blur on battery", ja: "バッテリー時はぼかしなし", pt: "Sem desfoque na bateria", zh: "使用电池时不模糊"), t!("Док становится сплошным, форма та же", "The dock turns solid, same shape", ja: "ドックは同じ形の単色に", pt: "O dock fica sólido, mesma forma", zh: "停靠栏变为纯色，形状不变"), GLASS_BATTERY.get())],
                },
            ],
        }
    }

    /// What the layout page's link to the glass page says: off, solid, or how dense the glass is.
    fn glass_sum(&self) -> &'static str {
        Self::glass_word(style::GLASS.get(), (self.info.glass)().is_some())
    }

    fn glass_word(on: bool, flat: bool) -> &'static str {
        if !on {
            t!("Выключено", "Off", ja: "オフ", pt: "Desligado", zh: "关")
        } else if flat {
            solid_fill()
        } else {
            density_name(style::glass_density())
        }
    }

    /// The displays that are not the primary one, in the order the page lists them: what the main bar's row offers after it.
    fn other_displays(&self) -> impl Iterator<Item = &Display> {
        self.displays.iter().filter(|d| !d.primary)
    }

    /// Which display hosts the main bar (#1049): the primary one, or another by its number. Nothing with one display. (With the
    /// chosen one unplugged the bar is on the primary one, and so says the row; the choice is kept.)
    fn host_row(&self) -> Option<R> {
        if self.displays.len() < 2 {
            return None;
        }
        let primary = t!("Основной", "Main display", ja: "メイン", pt: "Principal", zh: "主显示器");
        let opts = std::iter::once(primary).chain(self.other_displays().take(5).map(|d| leak(&format!("{} {}", display_word(), d.number)))).collect();
        let cur = self.other_displays().position(|d| d.main).map_or(0, |i| i + 1);
        Some(R::Seg { base: BAR_HOST, label: t!("Главная панель на дисплее", "Main bar on", ja: "メイン バーの表示先", pt: "Barra principal em", zh: "主任务栏所在显示器"), opts, cur })
    }

    /// A switch for each display: a bar on it, or none (#691). The main display always has its bar, so its switch is greyed;
    /// without "Show the bar on all displays" the others' are too. Nothing with one display.
    fn display_rows(&self) -> Vec<R> {
        if self.displays.len() < 2 {
            return Vec::new();
        }
        let all = style::bar_on_all_displays();
        self.displays
            .iter()
            .enumerate()
            .take(8)
            .map(|(i, d)| R::Sw {
                id: if d.main || !all { 0 } else { BAR_MON + i as i32 },
                label: leak(&format!("{} {}", display_word(), d.name)),
                sub: if d.main {
                    t!("Здесь главная панель, она есть всегда", "The main bar is here, so it always stays", ja: "メイン バーはここ: 常に表示されます", pt: "A barra principal está aqui: sempre ligada", zh: "主任务栏在此：始终显示")
                } else if !all {
                    t!("Сначала включите «Панель на всех дисплеях»", "Turn on “Bar on every display” first", ja: "先に「すべてのディスプレイにバーを表示」をオンに", pt: "Ative antes “Mostrar a barra em todos os monitores”", zh: "请先开启“在所有显示器上显示任务栏”")
                } else {
                    ""
                },
                kbd: Vec::new(),
                on: d.main || d.on,
            })
            .collect()
    }

    /// What the search finds for `q` (lower case): the rows of every page whose label, second line, shortcut, options, group
    /// or page name has it, under their page's name, then the pages that have no rows of switches.
    fn found(&self, q: &str) -> Vec<Grp> {
        let has = |parts: &[&str]| parts.join(" ").to_lowercase().contains(q);
        let mut out: Vec<Grp> = Vec::new();
        for c in self.cats() {
            let mut rows = Vec::new();
            for g in c.groups {
                rows.extend(g.rows.into_iter().filter(|r| match r {
                    R::Sw { label, sub, kbd, .. } => has(&[label, sub, c.title, g.title, &kbd.join("+")]),
                    R::Seg { label, opts, .. } | R::SegOff { label, opts, .. } => has(&[label, c.title, g.title, &opts.join(" ")]),
                    R::Link(_, row) => has(&[&row.label, row.sub, c.title, g.title]),
                }));
            }
            if !rows.is_empty() {
                out.push(Grp { title: c.title, rows });
            }
        }
        let n = self.themes.len();
        let version = format!("v{}", self.info.version);
        let pages = [
            (
                GO_COLORS,
                PALETTE,
                t!("Цвета и прозрачность", "Colors and transparency", ja: "色と透明度", pt: "Cores e transparência", zh: "颜色与透明度"),
                String::new(),
                t!("Непрозрачность панели Акцент", "Bar opacity Accent", ja: "不透明度 アクセント", pt: "Opacidade Destaque", zh: "不透明度 强调色"),
            ),
            (
                GO_TEMPLATES,
                GRID,
                t!("Шаблоны", "Templates", ja: "テンプレート", pt: "Modelos", zh: "模板"),
                if n > 0 { n.to_string() } else { String::new() },
                t!("Тема Внешний вид Светлая Тёмная Авто", "Theme Appearance Light Dark Auto", ja: "テーマ 外観 ライト ダーク 自動", pt: "Tema Aparência Claro Escuro Auto", zh: "主题 外观 浅色 深色 自动"),
            ),
            (GO_LANG, GLOBE, t!("Язык", "Language", ja: "言語", pt: "Idioma", zh: "语言"), lang().name().to_string(), ""),
            (GO_UPD, DOWNLOAD, updates_name(), version, ""),
        ];
        let rows: Vec<R> = pages.into_iter().filter(|(_, _, label, val, extra)| has(&[label, val, extra])).map(|(id, icon, label, val, _)| R::Link(id, Row::new(icon, label).val(Val::Text(val)))).collect();
        if !rows.is_empty() {
            out.push(Grp { title: t!("Разделы", "Pages", ja: "ページ", pt: "Páginas", zh: "页面"), rows });
        }
        out
    }

    /// Groups from `y` down (`.bgt`, `.bgrp`): a title, then a card with the rows 4 px inside it and 2 px apart; two cards with
    /// no title between them stand 8 px apart. Returns the y under the last card.
    fn groups(b: &mut B, m: Measure<'_>, mut y: f32, groups: &[Grp]) -> f32 {
        let (x, w) = (PAD + 4.0, CW - 8.0);
        for (i, g) in groups.iter().enumerate() {
            if !g.title.is_empty() {
                let top = if i == 0 { 4.0 } else { 16.0 };
                b.text(Rect::new(PAD + 12.0, y + top, CW - 24.0, 15.0), g.title, LABEL, Tone::Dim);
                y += top + 15.0 + 7.0;
            } else if i > 0 {
                y += 8.0;
            }
            let card = b.items.len();
            b.put(0, Rect::new(PAD, y, CW, 0.0), K::Grp);
            let mut ry = y + 4.0;
            for r in &g.rows {
                let h = match r {
                    R::Sw { id, label, sub, kbd, on } => {
                        // the label has what the switch and the keys leave: 10 px padding, 10 px gaps, 3 px between the keys
                        let keys: f32 = kbd.iter().map(|k| m(k, KBD) + 12.0 + 3.0).sum::<f32>() + if kbd.is_empty() { 0.0 } else { 7.0 };
                        let tw = w - 20.0 - 10.0 - 36.0 - keys;
                        let label = wrap(m, label, BODY, tw);
                        let sub = if sub.is_empty() { vec![] } else { wrap(m, sub, SMALL, tw) };
                        let h = (14.0 + 17.55 * label.len() as f32 + if sub.is_empty() { 0.0 } else { 2.0 + 16.2 * sub.len() as f32 }).max(42.0);
                        b.put(*id, Rect::new(x, ry, w, h), K::Switch { label, sub, kbd: kbd.clone(), on: *on, off: *id == 0 });
                        h
                    }
                    R::Seg { base, label, opts, cur } => {
                        b.text(Rect::new(x + 10.0, ry + 9.0, w - 20.0, 16.0), *label, BODY, Tone::Ink);
                        Self::seg(b, *base, Rect::new(x + 7.0, ry + 32.0, w - 14.0, 34.0), opts.iter().map(ToString::to_string).collect(), *cur);
                        73.0
                    }
                    R::SegOff { base, label, opts, cur } => {
                        b.text(Rect::new(x + 10.0, ry + 9.0, w - 20.0, 16.0), *label, BODY, Tone::Faint);
                        b.put(0, Rect::new(x + 7.0, ry + 32.0, w - 14.0, 34.0), K::Seg { labels: opts.iter().map(ToString::to_string).collect(), cur: *cur, base: -*base });
                        73.0
                    }
                    R::Link(id, row) => {
                        let h = if row.sub.is_empty() { 42.0 } else { 44.0 };
                        b.put(*id, Rect::new(x, ry, w, h), K::Row(row.clone()));
                        h
                    }
                };
                ry += h + 2.0;
            }
            b.items[card].r.h = ry + 2.0 - y;
            y = ry + 2.0;
        }
        y
    }

    /// A page of switches: Back, the head and the category's groups (the bar's preview first on the layout page).
    fn cat_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let Some(cat) = self.cats().into_iter().find(|c| c.page == self.page) else { return MAIN_H };
        let back = t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回");
        b.put(BACK, Rect::new(PAD, PAD, 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0, 36.0), K::Back);
        b.put(0, Rect::new(PAD, 44.0, CW, 52.0), K::PageHead { icon: cat.icon, title: cat.title, sub: cat.sub });
        let mut y = 96.0;
        if cat.page == Page::Layout {
            b.put(0, Rect::new(PAD, y, CW, 112.0), K::Preview);
            y += 112.0 + 4.0;
        }
        if cat.page == Page::Displays {
            y = self.pictures(b, y);
        }
        if cat.page == Page::Glass {
            // the note when the machine can not show glass, then the preview (`.gpvbox`, 120 high)
            let (on, why) = (style::GLASS.get(), (self.info.glass)());
            if let Some(sub) = why.filter(|_| on).and_then(glass_note) {
                b.put(0, Rect::new(PAD, y, CW, 56.0), K::GlassNote { title: t!("Стекло недоступно", "Glass is unavailable", ja: "ガラスを使用できません", pt: "Vidro indisponível", zh: "玻璃不可用"), sub });
                y += 56.0 + 8.0;
            }
            b.put(0, Rect::new(PAD, y, CW, 120.0), K::GlassPreview { on, flat: on && why.is_some() });
            y += 120.0 + 4.0;
        }
        Self::groups(b, m, y, &cat.groups) + 2.0 + PAD
    }

    /// The displays as little screens side by side (`.dspb`, `.dspm`), the widest 132 px, and what stands on each: a click on one
    /// that is not the main bar's gives it a bar or takes it. Returns the y under the card.
    fn pictures(&self, b: &mut B, y: f32) -> f32 {
        let list = &self.displays[..self.displays.len().min(6)];
        let wide: f32 = list.iter().map(|d| d.size.0 as f32).sum();
        let most = list.iter().map(|d| d.size.0).max().unwrap_or(0) as f32;
        if most <= 0.0 {
            return y;
        }
        let n = list.len() as f32;
        let k = (132.0 / most).min((CW - 24.0 - 16.0 * (n - 1.0)) / wide);
        let high = list.iter().map(|d| d.size.1 as f32 * k).fold(0.0, f32::max).round();
        let card = Rect::new(PAD, y, CW, 16.0 + high + 8.0 + 15.0 + 12.0);
        b.put(0, card, K::MonCard);
        let mut x = card.cx() - (wide * k + 16.0 * (n - 1.0)) / 2.0;
        let all = style::bar_on_all_displays();
        for (i, d) in list.iter().enumerate() {
            let (w, h) = ((d.size.0 as f32 * k).round(), (d.size.1 as f32 * k).round());
            // the picture and the words under it are one button (the words may be wider than a narrow screen)
            b.put(if d.main { 0 } else { MON_PIC + i as i32 }, Rect::new(x, y + 16.0 + high - h, w, h + 8.0 + 15.0), K::Mon { number: d.number, main: d.main, bar: d.main || all && d.on });
            x += w + 16.0;
        }
        y + card.h + 4.0
    }

    fn confirm_page(&self, b: &mut B, m: Measure<'_>, icon: &'static str, reset: bool) -> f32 {
        let back = t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回");
        b.put(BACK, Rect::new(PAD, PAD, 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0, 36.0), K::Back);
        b.put(0, Rect::new(172.0, 56.0, 48.0, 48.0), K::Badge(icon));
        let (q, sub) = if reset {
            (t!("Сбросить всё?", "Reset everything?", ja: "すべてをリセットしますか?", pt: "Restaurar tudo?", zh: "全部重置？"), t!("Тема, цвета, панель. Шаблоны останутся", "Theme, colors, bar. Templates stay", ja: "テーマ、色、バー。テンプレートは残ります", pt: "Tema, cores, barra. Os modelos permanecem", zh: "主题、颜色、任务栏。模板保留"))
        } else {
            (t!("Удалить все плагины?", "Remove every plugin?"), t!("Исходные настройки Windows вернутся на место", "The original Windows settings are put back"))
        };
        b.put(0, Rect::new(PAD, 116.0, CW, 20.0), K::Text { s: q.to_string(), font: Font::new(16.0, 600), ink: Tone::Ink, align: Align::Center });
        b.put(0, Rect::new(PAD, 142.0, CW, 16.0), K::Text { s: sub.to_string(), font: BODY, ink: Tone::Soft, align: Align::Center });
        let cancel = t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消");
        let yes = if reset { t!("Да, сбросить", "Yes, reset", ja: "はい、リセットします", pt: "Sim, restaurar", zh: "是，重置") } else { t!("Да, удалить", "Yes, remove") };
        b.put(if reset { CANCEL } else { UNDO }, Rect::new(14.0, 176.0, 178.0, 40.0), K::Button { label: cancel.to_string(), red: false });
        b.put(if reset { YES } else { REMOVE_YES }, Rect::new(200.0, 176.0, 178.0, 40.0), K::Button { label: yes.to_string(), red: true });
        176.0 + 40.0 + 6.0 + PAD
    }

    fn upd_page(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let back = t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回");
        b.put(BACK, Rect::new(PAD, PAD, 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0, 36.0), K::Back);
        // the hero: padding 20 18 18, the logo row 56, the check row 34 after 16
        b.put(0, Rect::new(10.0, 48.0, 372.0, 144.0), K::Hero { when: self.when_text() });
        b.put(CHECK_NOW, Rect::new(10.0 + 372.0 - 18.0 - 118.5, 140.0, 118.5, 34.0), K::Hit);
        let mut y = 200.0;
        // the card of switches: the updater and the signatures
        let auto = (self.info.auto)();
        let t1 = t!("Обновлять автоматически", "Install updates automatically");
        let s1 = wrap(m, t!("Раз в день, файлы заменяются на месте", "Once a day, files are swapped in place"), SMALL, 254.0);
        let h1 = 12.0 + 17.5 + 2.0 + 16.2 * s1.len() as f32 + 12.0;
        let t2 = t!("Обновления подписаны", "Updates are signed");
        let s2 = wrap(m, t!("Перед установкой релиз сверяется с ключом WinRust", "Each release is checked against the WinRust key before it is installed"), SMALL, 302.0);
        let h2 = 12.0 + 17.5 + 2.0 + 16.2 * s2.len() as f32 + 12.0;
        b.put(0, Rect::new(10.0, y, 372.0, h1 + 1.0 + h2), K::Card);
        b.put(if auto.is_some() { AUTO_UPDATE } else { 0 }, Rect::new(10.0, y, 372.0, h1), K::UpdToggle { label: t1.to_string(), sub: s1, on: auto });
        b.put(0, Rect::new(66.0, y + h1, 302.0, 1.0), K::Rule(Rgba::white(0.06)));
        b.put(0, Rect::new(10.0, y + h1 + 1.0, 372.0, h2), K::Signed { label: t2.to_string(), sub: s2 });
        y += h1 + 1.0 + h2 + 8.0;
        // what's new
        let news = [
            (NEWS_POWER, t!("Перезагрузка и выключение", "Restart and Shut down"), t!("Кнопки у часов, с подтверждением", "Next to the clock, with a confirmation")),
            (NEWS_SLIDERS, t!("Новые быстрые настройки", "More quick settings"), t!("Точка доступа, ночной свет, проецирование, плеер", "Mobile hotspot, Night light, Project and a media card")),
            (NEWS_CLIP, t!("История буфера Win+V", "Win+V clipboard history"), t!("И магнит окон к краям экрана", "Plus an optional window magnet")),
            (NEWS_FOLDER, "rust-explorer", t!("«Сначала папки» отключается, размеры папок в фоне", "Folders first can be turned off, sizes fill in the background")),
        ];
        let rows: Vec<(&str, &str, Vec<String>)> = news.iter().map(|&(i, t, s)| (i, t, wrap(m, s, SMALL, 308.0))).collect();
        let total: f32 = 14.0 + 20.0 + 6.0 + rows.iter().enumerate().map(|(i, r)| 16.0 + 18.2 + 1.0 + 16.8 * r.2.len() as f32 + if i > 0 { 1.0 } else { 0.0 }).sum::<f32>() + 6.0;
        b.put(0, Rect::new(10.0, y, 372.0, total), K::Card);
        b.put(0, Rect::new(24.0, y + 14.0, 340.0, 20.0), K::NewsHead);
        let mut iy = y + 14.0 + 20.0 + 6.0;
        for (i, (icon, title, sub)) in rows.into_iter().enumerate() {
            let h = 16.0 + 18.2 + 1.0 + 16.8 * sub.len() as f32 + if i > 0 { 1.0 } else { 0.0 };
            b.put(0, Rect::new(24.0, iy, 344.0, h), K::News { icon, title: title.to_string(), sub, first: i == 0 });
            iy += h;
        }
        y += total + 6.0;
        b.put(REMOVE, Rect::new(PAD, y, CW, 38.0), K::Remove(t!("Удалить все плагины…", "Remove every plugin…").to_string()));
        y += 38.0;
        y + PAD
    }

    fn when_text(&self) -> String {
        match self.upd {
            Upd::Busy(_) => t!("Связываюсь с GitHub…", "Contacting GitHub…").to_string(),
            Upd::Done(_) => t!("Проверка запущена", "The check was started").to_string(),
            Upd::Idle => t!("Релизы на GitHub", "Releases on GitHub").to_string(),
        }
    }
}

fn display_word() -> &'static str {
    t!("Дисплей", "Display", ja: "ディスプレイ", pt: "Monitor", zh: "显示器")
}

/// What stands on a display, under its picture.
fn mon_text(main: bool, bar: bool) -> &'static str {
    match (main, bar) {
        (true, _) => t!("Главная панель", "Main bar", ja: "メイン バー", pt: "Barra principal", zh: "主任务栏"),
        (_, true) => t!("Панель есть", "Has a bar", ja: "バーあり", pt: "Tem barra", zh: "有任务栏"),
        _ => t!("Без панели", "No bar", ja: "バーなし", pt: "Sem barra", zh: "无任务栏"),
    }
}

/// Button `k` of a template's row `r` (0 rename, 1 save to a file, 2 delete).
fn tpl_act(r: Rect, k: i32) -> Rect {
    Rect::new(r.x + r.w - 8.0 - 28.0 * (3 - k) as f32 - 2.0 * (2 - k) as f32, r.cy() - 14.0, 28.0, 28.0)
}

fn updates_name() -> &'static str {
    t!("Обновления", "Updates", ja: "更新", pt: "Atualizações", zh: "更新")
}

fn side_name(s: Side) -> &'static str {
    match s {
        Side::Bottom => t!("Снизу", "Bottom", ja: "下", pt: "Embaixo", zh: "底部"),
        Side::Left => t!("Слева", "Left", ja: "左", pt: "Esquerda", zh: "左侧"),
        Side::Right => t!("Справа", "Right", ja: "右", pt: "Direita", zh: "右侧"),
    }
}

fn size_name(n: u8) -> &'static str {
    match n {
        style::TINY => t!("Крошечная", "Tiny", ja: "極小", pt: "Mínimo", zh: "极小"),
        0 => t!("Маленькая", "Small", ja: "小", pt: "Pequeno", zh: "小"),
        1 => t!("Обычная", "Normal", ja: "通常", pt: "Normal", zh: "正常"),
        _ => t!("Большая", "Large", ja: "大", pt: "Grande", zh: "大"),
    }
}

fn style_name(s: Style) -> &'static str {
    match s {
        Style::Classic => t!("Классика", "Classic", ja: "クラシック", pt: "Clássico", zh: "经典"),
        Style::Floating => t!("Парящая", "Floating", ja: "フローティング", pt: "Flutuante", zh: "悬浮"),
        Style::Dock => t!("Док", "Dock", ja: "ドック", pt: "Dock", zh: "停靠"),
    }
}

/// `#rrggbb` as the GDI colour the style module stores.
fn colorref(hex: u32) -> u32 {
    ((hex >> 16) & 255) | (hex & 0xff00) | ((hex & 255) << 16)
}

/// The camera of the Screenshots page.
const fn shot_page_icon() -> &'static str {
    "M8.5 6l1.5-2h4l1.5 2H19a1.5 1.5 0 0 1 1.5 1.5v10A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5v-10A1.5 1.5 0 0 1 5 6zM12 9.5a3.25 3.25 0 1 0 0 6.5 3.25 3.25 0 0 0 0-6.5z"
}

/// A swatch as it is in the current mode: the design's dark literals are colour tokens, so in light mode the first swatches
/// are the light surfaces and the text shades (and what a click stores is what is shown).
fn chip(hex: u32) -> u32 {
    match style::token((hex >> 16) as u8, (hex >> 8) as u8, hex as u8) {
        0 => hex,
        t => style::token_rgb(t),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the panel's contract with the frame

impl Content for SettingsPanel {
    fn id(&self) -> Id {
        Id::Bar
    }

    fn look(&self) -> Look {
        Look::glass(22.0, 0.86, Shadow { dy: 30.0, blur: 80.0, color: Rgba::css(0, 0, 0, 0.6) })
    }

    fn place(&self) -> Place {
        Place { along: Along::Corner, gap: 12.0 }
    }

    /// `bsIn`: from a button-sized rounded square above the gear, 40 px lower, to the whole panel.
    fn entry(&self) -> Entry {
        Entry::reveal(40.0, Inset::new(MAIN_H - 40.0, W - 44.0, 0.0, 4.0, 10.0), 0.9, 360)
    }

    /// `bsOut`: back into that square, 220 ms.
    fn exit(&self) -> Exit {
        Exit::reveal(40.0, Inset::new(self.size.1 - 40.0, W - 44.0, 0.0, 4.0, 10.0), 0.5, 220)
    }

    fn fit(&mut self, screen: (f32, f32)) {
        self.room = screen.1 - AROUND;
    }

    fn size(&mut self, g: &mut Gfx) -> (f32, f32) {
        let (items, h) = self.build(&mut |s, f| g.measure(s, f));
        let h = self.laid(items, h);
        self.size = (W, h);
        self.built = Some((self.page, lang(), self.tiled));
        self.size
    }

    fn max_size(&mut self, _g: &mut Gfx) -> Option<(f32, f32)> {
        Some((W, 840.0)) // the layout page, with room for its notes under the switches a dock greys out
    }

    /// The main page has the search field: what is typed goes to it. So does the name field of the Screenshots page, once
    /// it is clicked.
    fn typing(&self) -> bool {
        self.ren.is_some() || self.page == Page::Main || self.page == Page::Shot && self.shot.focus || self.page == Page::Calendar && self.cal.form.is_some()
    }

    fn text(&mut self, ch: char, _cx: &mut Cx) {
        if self.page == Page::Shot && self.shot.focus {
            return self.shot.typed(ch);
        }
        if self.page == Page::Calendar {
            return self.cal.typed(ch);
        }
        if let Some((_, text)) = &mut self.ren {
            match ch {
                '\u{8}' => _ = text.pop(),
                '\u{7f}' => text.clear(),
                ch if !ch.is_control() && text.chars().count() < style::LOOK_NAME_MAX => text.push(ch),
                _ => {}
            }
            return;
        }
        if self.page != Page::Main {
            return;
        }
        self.search_focus = true;
        self.shot.scroll = 0.0; // what is found stands from the top
        match ch {
            '\u{1}' => self.search_all = !self.query.is_empty(),
            '\u{8}' => {
                if std::mem::take(&mut self.search_all) {
                    self.query.clear();
                } else {
                    self.query.pop();
                }
            }
            '\u{7f}' => {
                if std::mem::take(&mut self.search_all) {
                    self.query.clear();
                } else {
                    let end = self.query.trim_end().len();
                    self.query.truncate(self.query[..end].rfind(' ').map_or(0, |i| i + 1));
                }
            }
            ch if !ch.is_control() => {
                if std::mem::take(&mut self.search_all) {
                    self.query.clear();
                }
                if self.query.chars().count() < 40 {
                    self.query.push(ch);
                }
            }
            _ => {}
        }
    }

    /// Esc empties the search field first.
    fn escape(&mut self) -> bool {
        if self.page == Page::Shot && self.shot.focus {
            self.shot.focus = false; // Esc leaves the name field first
            return true;
        }
        if self.page == Page::Calendar && self.cal.form.take().is_some() {
            return true; // Esc closes the form first, and what was typed in it is gone
        }
        if self.ren.take().is_some() || self.arm.take().is_some() {
            return true; // Esc drops the name being typed, and a delete that waits for its second click
        }
        let used = self.page == Page::Main && !self.query.is_empty();
        self.query.clear();
        self.search_focus = false;
        self.search_all = false;
        used
    }

    /// The caret of the search field blinks while it is focused or has text.
    fn pulse(&self) -> u32 {
        if self.page == Page::Shot {
            return self.shot.pulse();
        }
        if self.page == Page::Calendar {
            return self.cal.pulse();
        }
        if self.ren.is_some() || self.arm.is_some() {
            return 106;
        }
        if self.page == Page::Main && (self.search_focus || !self.query.is_empty()) { 106 } else { 0 }
    }

    /// The Screenshots page is longer than the panel: the wheel moves what is under its head.
    fn wheel(&mut self, _x: f32, _y: f32, up: bool) {
        if self.scrolls() {
            self.shot.scroll = (self.shot.scroll + if up { -64.0 } else { 64.0 }).clamp(0.0, self.shot.over);
        }
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        let text = match self.page {
            Page::Shot => shot_page::Shot::tip(id),
            Page::Calendar => self.cal.tip(id),
            Page::Templates if (TPL_ACT..TPL_ACT + 3 * MAX_TEMPLATES as i32).contains(&id) => Some(match (id - TPL_ACT) % 3 {
                0 => t!("Переименовать", "Rename", ja: "名前を変更", pt: "Renomear", zh: "重命名"),
                1 => t!("Сохранить в файл", "Save to a file", ja: "ファイルに保存", pt: "Salvar em um arquivo", zh: "保存到文件"),
                _ if self.arm.is_some_and(|a| a.0 as i32 == (id - TPL_ACT) / 3) => t!("Нажмите ещё раз, чтобы удалить", "Click again to delete", ja: "もう一度クリックすると削除", pt: "Clique de novo para excluir", zh: "再次单击以删除"),
                _ => t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除"),
            }.to_string()),
            _ => None,
        }?;
        self.items.iter().find(|it| it.id == id).map(|it| (text, it.r))
    }

    /// The form of the Calendars page: Enter connects, Tab changes the field, Ctrl+V pastes.
    fn key(&mut self, vk: u32, cx: &mut Cx) -> bool {
        if vk == 0x0D && self.ren.is_some() {
            self.rename(cx);
            return true;
        }
        if self.page == Page::Main && cx.mods.ctrl && vk == 0x56 {
            if let Some(text) = winrust_ui::window::clipboard_text(crate::ui::panel::hwnd() as _) {
                self.search_focus = true;
                self.shot.scroll = 0.0;
                if std::mem::take(&mut self.search_all) {
                    self.query.clear();
                }
                let room = 40usize.saturating_sub(self.query.chars().count());
                self.query.extend(text.trim().chars().filter(|c| !c.is_control()).take(room));
            }
            return true;
        }
        if self.page == Page::Main && vk == 0x2E && std::mem::take(&mut self.search_all) {
            self.query.clear();
            self.shot.scroll = 0.0;
            return true;
        }
        self.page == Page::Calendar && self.cal.key(vk, cx.mods.ctrl)
    }

    fn resized(&mut self, g: &mut Gfx, _now: u64) -> Option<(f32, f32)> {
        let (items, h) = self.build(&mut |s, f| g.measure(s, f));
        let h = self.laid(items, h);
        let new = (W, h);
        (new != std::mem::replace(&mut self.size, new)).then_some(new)
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let now = f.now;
        if self.page == Page::Shot {
            self.shot.refresh(now);
            self.shot.tick(now);
        }
        if self.page == Page::Calendar {
            self.cal.refresh();
        }
        if self.walls.is_none() || self.page_at.is_none() {
            self.load_walls(c); // when the panel opens and when a page arrives: the wallpaper may have changed
        }
        let page_at = *self.page_at.get_or_insert(now);
        let open_at = *self.open_at.get_or_insert(now);
        self.arm = self.arm.map(|(n, at)| (n, Some(at.unwrap_or(now)))).filter(|(_, at)| at.is_some_and(|t| now < t + ARM_MS));
        match self.upd {
            Upd::Busy(None) => self.upd = Upd::Busy(Some(now)),
            Upd::Busy(Some(at)) if now.saturating_sub(at) >= 1600 => self.upd = Upd::Done(now),
            _ => {}
        }
        let d = Dc { walls: self.walls.as_ref(), accent: Rgba::colorref(pal().accent), now, open_at, upd: self.upd, version: self.info.version.clone(), themes: self.themes.clone() };
        let leave = f.fade_out(100);
        // the page arrives: pgF / pgB, .3 s
        let (po, pdx) = match self.dir {
            Some(fwd) => {
                let (dur, _) = anim::timing(style::anim(), 300, 0);
                let e = if dur == 0 { 1.0 } else { SNAP.ease((now.saturating_sub(page_at) as f32 / dur as f32).clamp(0.0, 1.0)) };
                (e, if fwd { 28.0 } else { -28.0 } * (1.0 - e))
            }
            None => (1.0, 0.0),
        };
        let items = &self.items;
        c.faded(po, |c| {
            c.transformed(0.0, 0.0, 1.0, pdx, 0.0, |c| {
                if self.scrolls() {
                    // Back and the head stay; the rest scrolls inside the view under them
                    let (fixed, top) = self.head_of_scroll();
                    let (head, body) = items.split_at(fixed.min(items.len()));
                    head.iter().for_each(|it| draw_item(c, f, it, &d));
                    let view = Rect::new(0.0, top, W, self.size.1 - PAD - top);
                    c.clipped(view, |c| body.iter().for_each(|it| draw_item(c, f, it, &d)));
                    if self.shot.over > 0.0 {
                        let th = view.h * view.h / (view.h + self.shot.over);
                        c.fill(Rect::new(W - 5.0, view.y + (view.h - th) * self.shot.scroll / self.shot.over, 3.0, th), 1.5, Rgba::white(0.18));
                    }
                    return;
                }
                let mut i = 0;
                while i < items.len() {
                    // one run of items of the same stage rises together
                    let stage = items[i].stage;
                    let j = i + items[i..].iter().take_while(|it| it.stage == stage).count();
                    let rise = if stage == NO_STAGE || self.page != Page::Main {
                        None
                    } else {
                        let (dur, delay) = anim::timing(style::anim(), 300, RISE_DELAYS[usize::from(stage).min(11)]);
                        let age = now.saturating_sub(page_at) as f32;
                        let e = if dur == 0 { 1.0 } else { SNAP.ease(((age - delay as f32) / dur as f32).clamp(0.0, 1.0)) };
                        Some(Rise { opacity: e * leave, dy: anim::lerp(14.0, 0.0, e), k: 1.0 })
                    };
                    let run = &items[i..j];
                    let mut paint = |c: &mut Canvas<'_>| {
                        for it in run {
                            draw_item(c, f, it, &d);
                        }
                    };
                    match rise {
                        Some(r) => r.draw(c, (0.0, 0.0), paint),
                        None => paint(c),
                    }
                    i = j;
                }
            });
        });
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        // (what the Screenshots page has scrolled out of its view is not there to click)
        let (fixed, top) = self.head_of_scroll();
        let seen = !self.scrolls() || (top..self.size.1 - PAD).contains(&y);
        self.items.iter().enumerate().rev().find(|(i, it)| it.id != 0 && it.r.contains(x, y) && (seen || *i < fixed)).map(|(_, it)| it.id)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if b != Button::Left {
            return;
        }
        let act = self.info.act;
        if self.ren.is_some() && id != NAME_FIELD && !self.rename(cx) {
            return; // (the field lost the focus: the name is kept, unless another template has it)
        }
        if id < TPL_ACT || id >= TPL_ACT + 3 * MAX_TEMPLATES as i32 {
            self.arm = None;
        }
        if id != SEARCH_FIELD && id != CLEAR {
            self.search_focus = false;
            self.search_all = false;
        }
        match id {
            BACK => self.go(if self.from_hub { Page::Main } else if self.page == Page::Shot { Page::Keys } else if self.page == Page::Calendar { Page::Widgets } else if self.page == Page::Reset { Page::Help } else if matches!(self.page, Page::Buttons | Page::Displays | Page::Glass) { Page::Layout } else if self.page == Page::AppButtons { Page::Windows } else { Page::Main }, false),
            SEARCH_FIELD => {
                self.search_focus = true;
                self.search_all = false;
            }
            CLEAR => {
                self.query.clear();
                self.search_all = false;
                self.search_focus = true;
            }
            i if (THEME..THEME + 3).contains(&i) => {
                style::set_style(style::ALL[(i - THEME) as usize]);
                self.relook(cx);
            }
            i if (ACCENT..ACCENT + 5).contains(&i) => {
                style::set_accent(Accent::ALL[(i - ACCENT) as usize]);
                self.relook(cx);
            }
            i if (APPEARANCE..APPEARANCE + 3).contains(&i) => {
                // the bar's own pick; Windows' setting stays as it is (Auto follows it)
                if style::set_mode_pref(ModePref::ALL[(i - APPEARANCE) as usize]) {
                    cx.run(move || act(Act::Mode));
                }
            }
            GO_COLORS => self.go(Page::Colors, true),
            GO_TEMPLATES => {
                self.follow = style::follow(); // a look set by hand on another page has ended the following
                self.go(Page::Templates, true);
            }
            GO_LANG => self.go(Page::Lang, true),
            GO_LAYOUT => self.go(Page::Layout, true),
            GO_BUTTONS => self.go(Page::Buttons, true),
            GO_DISPLAYS => self.go(Page::Displays, true),
            GO_GLASS => self.go(Page::Glass, true),
            i if (GLASS_ON..GLASS_FLAG + 4).contains(&i) => {
                use style::{DOCK_LABEL, DOCK_LIFT, GLASS, GLASS_BATTERY, GLASS_RIM};
                let f = [&GLASS, &GLASS, &GLASS_RIM, &GLASS_BATTERY, &DOCK_LIFT, &DOCK_LABEL][(i - GLASS_ON) as usize];
                f.set(!f.get());
                self.relook(cx);
            }
            i if (GLASS_DENSITY..GLASS_DENSITY + 3).contains(&i) => {
                style::set_glass_density(style::GlassDensity::ALL[(i - GLASS_DENSITY) as usize]);
                self.relook(cx);
            }
            i if (GLASS_TINT..GLASS_TINT + 3).contains(&i) => {
                style::set_glass_tint(style::GlassTint::ALL[(i - GLASS_TINT) as usize]);
                self.relook(cx);
            }
            i if (DOCK_ICON..DOCK_ICON + 4).contains(&i) => {
                style::set_dock_icon(style::DockIcon::ALL[(i - DOCK_ICON) as usize]);
                self.relook(cx);
            }
            i if (DOCK_SEARCH..DOCK_SEARCH + 3).contains(&i) => {
                style::set_dock_search(style::DockSearch::ALL[(i - DOCK_SEARCH) as usize]);
                self.relook(cx);
            }
            i if (DOCK_FULL..DOCK_FULL + 3).contains(&i) => {
                style::set_dock_full(style::DockFull::ALL[(i - DOCK_FULL) as usize]);
                self.relook(cx);
            }
            GO_APPBTN => self.go(Page::AppButtons, true),
            GO_WIDGETS => self.go(Page::Widgets, true),
            GO_WINDOWS => self.go(Page::Windows, true),
            GO_KEYS => self.go(Page::Keys, true),
            GO_SHOT => self.go(Page::Shot, true),
            GO_CAL => self.go(Page::Calendar, true),
            i if self.page == Page::Calendar && (cal_page::ADD..cal_page::END).contains(&i) => self.cal.press(i, cx),
            i if self.page == Page::Shot && (shot_page::KEY..shot_page::QUALITY + 6).contains(&i) => {
                if let Some(a) = self.shot.press(i) {
                    cx.run(move || act(a));
                }
            }
            GO_SYSTEM => self.go(Page::System, true),
            GO_HELP => self.go(Page::Help, true),
            GO_UPD => self.go(Page::Upd, true),
            GO_RESET => self.go(Page::Reset, true),
            TILE => {
                self.tiled = true;
                cx.run(move || act(Act::Tile));
            }
            i if (COLOR_ROW..COLOR_ROW + 7).contains(&i) => {
                let row = (i - COLOR_ROW) as usize;
                self.open = if self.open == Some(row) { None } else { Some(row) };
                self.open_at = None;
            }
            i if (CHIP..CHIP + 140).contains(&i) => {
                let (row, k) = (((i - CHIP) / 20) as usize, ((i - CHIP) % 20) as usize);
                style::set_custom_color(row, CHIPS.get(k).map(|&h| colorref(chip(h))));
                self.relook(cx);
            }
            i if (OPACITY..OPACITY + OPACITIES.len() as i32).contains(&i) => {
                style::set_bar_opacity(OPACITIES[(i - OPACITY) as usize]);
                self.relook(cx);
            }
            RESET_COLORS => {
                style::reset_custom();
                self.open = None;
                self.relook(cx);
            }
            i if (TEMPLATE..TEMPLATE + MAX_TEMPLATES as i32).contains(&i) => {
                let n = (i - TEMPLATE) as usize;
                if n >= self.themes.len() {
                    return;
                }
                self.themes[n].apply();
                self.relook(cx);
                self.follow = style::follow();
            }
            i if (TPL_ACT..TPL_ACT + 3 * MAX_TEMPLATES as i32).contains(&i) => {
                let n = ((i - TPL_ACT) / 3) as usize;
                let armed = self.arm.take().is_some_and(|a| a.0 == n);
                let Some(t) = self.themes.get(n) else { return };
                match (i - TPL_ACT) % 3 {
                    0 => self.ren = Some((n, t.name.clone())),
                    1 => cx.run(move || act(Act::LookExport(n))),
                    _ if !armed => self.arm = Some((n, None)),
                    _ => {
                        self.themes.remove(n);
                        style::save_themes(&self.themes);
                        // one of the pair that follows Windows: the fixed look is back
                        if style::follow_sync() {
                            self.relook(cx);
                        }
                        self.follow = style::follow();
                    }
                }
            }
            FOLLOW | FOLLOW_DARK => {
                // the next saved template, round and round
                let light = id == FOLLOW;
                let cur = if light { &self.follow.light } else { &self.follow.dark };
                let next = self.themes.iter().position(|t| t.name == *cur).map_or(0, |n| (n + 1) % self.themes.len());
                if let Some(t) = self.themes.get(next) {
                    style::set_follow(light, &t.name);
                    self.follow = style::follow();
                    self.relook(cx);
                }
            }
            FIXED => {
                style::follow_off();
                self.follow = style::follow();
                self.relook(cx);
            }
            SAVE if self.themes.len() >= MAX_TEMPLATES => {} // a full list: the new one would have no row to be pressed on
            SAVE => {
                let name = |n: usize| format!("{} {n}", t!("Шаблон", "Template", ja: "テンプレート", pt: "Modelo", zh: "模板"));
                let n = (1..).find(|&n| !self.themes.iter().any(|t| t.name == name(n))).unwrap_or(1);
                self.themes.push(Theme::current(&name(n)));
                style::save_themes(&self.themes);
            }
            IMPORT => cx.run(move || act(Act::LooksImport)),
            i if (LANG..LANG + 5).contains(&i) => {
                let l = [Lang::En, Lang::Ru, Lang::Ja, Lang::Pt, Lang::Zh][(i - LANG) as usize];
                winrust_common::set_lang(l);
                cx.run(move || act(Act::Language));
            }
            i if (SIDE..SIDE + 3).contains(&i) => {
                style::set_side([Side::Bottom, Side::Left, Side::Right][(i - SIDE) as usize]);
                self.relook(cx);
            }
            i if (SIZE..SIZE + 4).contains(&i) => {
                style::set_bar_size(style::BAR_SIZES[(i - SIZE) as usize]);
                self.relook(cx);
            }
            i if (BEHAVIOR..BEHAVIOR + SWITCHES).contains(&i) => self.toggle((i - BEHAVIOR) as usize, cx),
            SHOW_ALL => {
                let on = !style::bar_on_all_displays();
                style::set_bar_on_all_displays(on);
                self.say(cx, if on {
                    t!("Панель на каждом дисплее", "A bar on every display", ja: "すべてのディスプレイにバーを表示します", pt: "Uma barra em cada monitor", zh: "每个显示器上都有任务栏")
                } else {
                    t!("Панель только на главном дисплее", "The bar stays on the main display", ja: "メイン ディスプレイのみにバーを表示します", pt: "A barra fica só no monitor principal", zh: "任务栏仅在主显示器上")
                });
            }
            CAPTURE_KEYS | RECYCLE | CLOCK_SEC => {
                let f = match id {
                    CAPTURE_KEYS => &style::CAPTURE_KEYS,
                    RECYCLE => &style::SHOW_RECYCLE,
                    _ => &style::CLOCK_SECONDS,
                };
                f.set(!f.get());
                self.relook(cx);
            }
            DRAG_SNAP => {
                let on = !crate::drag_snap();
                crate::set_drag_snap(on);
                self.say(cx, if on {
                    t!("Окно у края экрана встаёт на место", "A window dropped on a screen edge snaps", ja: "画面端にドロップしたウィンドウはスナップします", pt: "A janela solta na borda da tela encaixa", zh: "拖到屏幕边缘的窗口会吸附")
                } else {
                    t!("Окно остаётся там, где его отпустили", "A window stays where it is dropped", ja: "ウィンドウはドロップした場所に残ります", pt: "A janela fica onde é solta", zh: "窗口停留在放开的位置")
                });
            }
            i if (ICON_GAP..ICON_GAP + style::ICON_GAPS.len() as i32).contains(&i) => {
                style::set_icon_gap(style::ICON_GAPS[(i - ICON_GAP) as usize]);
                self.relook(cx);
            }
            i if (TRAY_PX..TRAY_PX + style::TRAY_ICON_SIZES.len() as i32).contains(&i) => {
                style::set_tray_icon(style::TRAY_ICON_SIZES[(i - TRAY_PX) as usize]);
                self.relook(cx);
            }
            i if (GROUP_CLICK..GROUP_CLICK + 3).contains(&i) => {
                style::set_group_click(style::GroupClick::ALL[(i - GROUP_CLICK) as usize]);
                self.relook(cx);
            }
            i if (BAR_HOST..BAR_HOST + 6).contains(&i) => {
                let key = match (i - BAR_HOST) as usize {
                    0 => String::new(),
                    n => self.other_displays().nth(n - 1).map(|d| d.key.clone()).unwrap_or_default(),
                };
                let _ = winrust_common::bar_displays::set_main_choice(&key);
                self.displays = (self.info.displays)(); // which row is the main bar's now
                self.relook(cx);
            }
            i if (BAR_MON..BAR_MON + 8).contains(&i) => {
                // the display's bar goes or comes: the list is the bar's to read (it follows it at once, `Act::Relook`)
                if let Some(d) = self.displays.get_mut((i - BAR_MON) as usize).filter(|d| !d.main) {
                    d.on = !d.on;
                    let _ = winrust_common::bar_displays::set_hidden(&d.key, !d.on);
                }
                self.relook(cx);
            }
            i if (MON_PIC..MON_PIC + 8).contains(&i) => {
                // its picture: with "Bar on every display" off the first click gives this display a bar, then it comes and goes
                let first = !style::bar_on_all_displays();
                if let Some(d) = self.displays.get_mut((i - MON_PIC) as usize).filter(|d| !d.main) {
                    if first {
                        style::set_bar_on_all_displays(true);
                    }
                    if !first || !d.on {
                        d.on = !d.on;
                        let _ = winrust_common::bar_displays::set_hidden(&d.key, !d.on);
                    }
                }
                self.relook(cx);
            }
            SHOW_TRAY | ISLAND | ISLAND_FOLD | ISLAND_KEEP | DISCORD | ATT_DOT | NET | GPU | FIT | SHRINK | MIDDLE_NEW | HIBERNATE | SECOND_START | SECOND_PINS | SECOND_CLOCK | TRAY_DOT | ISLAND_FULL | ISLAND_PC | BAR_OVER => {
                let f = match id {
                    SHOW_TRAY => &style::SHOW_TRAY,
                    ISLAND => &style::ISLAND,
                    BAR_OVER => &style::BAR_OVER,
                    ISLAND_FULL => &style::ISLAND_FULL,
                    ISLAND_PC => &style::ISLAND_PC,
                    TRAY_DOT => &style::TRAY_DOT,
                    SECOND_START => &style::SECOND_START,
                    SECOND_PINS => &style::SECOND_PINS,
                    SECOND_CLOCK => &style::SECOND_CLOCK,
                    HIBERNATE => &style::SHOW_HIBERNATE,
                    MIDDLE_NEW => &style::MIDDLE_NEW,
                    ISLAND_FOLD => &style::ISLAND_THIN,
                    ISLAND_KEEP => &style::ISLAND_KEEP,
                    DISCORD => &style::DISCORD_COUNT,
                    ATT_DOT => &style::ATTENTION_DOT,
                    NET => &style::NET_WIDGET,
                    GPU => &style::GPU_WIDGET,
                    SHRINK => &style::SHRINK_ICONS,
                    _ => &style::FIT_CONTENT,
                };
                f.set(!f.get());
                self.relook(cx);
            }
            i if (ISLAND_DELAY..ISLAND_DELAY + 3).contains(&i) => {
                style::set_island_delay(style::IslandDelay::ALL[(i - ISLAND_DELAY) as usize]);
                self.relook(cx);
            }
            i if (DEV_BATTERY..DEV_BATTERY + 3).contains(&i) => {
                style::set_device_battery(style::DeviceBattery::ALL[(i - DEV_BATTERY) as usize]);
                self.relook(cx);
            }
            i if (ISLAND_MAX..ISLAND_MAX + 3).contains(&i) => {
                style::set_island_max(style::IslandMax::ALL[(i - ISLAND_MAX) as usize]);
                self.relook(cx);
            }
            i if (MARK..MARK + 3).contains(&i) => {
                style::set_mark(style::Mark::ALL[(i - MARK) as usize]);
                self.relook(cx);
            }
            i if (START_SIZE..START_SIZE + 2).contains(&i) => {
                style::START_COMPACT.set(i > START_SIZE);
                self.relook(cx);
            }
            START_FOLD => {
                style::START_FOLDERS.set(!style::START_FOLDERS.get());
                self.relook(cx);
            }
            i if (WIN_D..WIN_D + 2).contains(&i) => {
                style::DESKTOP_PRIMARY.set(i > WIN_D);
                self.relook(cx);
            }
            i if (WIN_I..WIN_I + 2).contains(&i) => {
                style::WIN_I_WINDOWS.set(i > WIN_I);
                if !cfg!(test) {
                    winrust_common::keys::forget(winrust_common::keys::WIN_I); // (a test never writes the user's file)
                }
                self.relook(cx);
            }
            i if (ISLAND_SHAPE..ISLAND_SHAPE + 2).contains(&i) => {
                style::ISLAND_NOTCH.set(i > ISLAND_SHAPE);
                self.relook(cx);
            }
            i if (APPS_ON..APPS_ON + 2).contains(&i) => {
                style::set_apps_on(style::AppsOn::ALL[(i - APPS_ON) as usize]);
                self.relook(cx);
            }
            i if (OTHER_BARS..OTHER_BARS + 2).contains(&i) => {
                style::set_other_bars(style::OtherBars::ALL[(i - OTHER_BARS) as usize]);
                self.relook(cx);
            }
            i if (APP_ICON..APP_ICON + style::APP_ICON_SIZES.len() as i32).contains(&i) => {
                style::set_app_icon(style::APP_ICON_SIZES[(i - APP_ICON) as usize]);
                self.relook(cx);
            }
            i if (AUTOHIDE..AUTOHIDE + 3).contains(&i) => {
                let mode = style::AutoHide::ALL[(i - AUTOHIDE) as usize];
                style::set_autohide(mode);
                self.say(cx, match mode {
                    style::AutoHide::Off => t!("Панель всегда на виду", "The bar stays visible", ja: "バーを常に表示", pt: "A barra fica visível", zh: "任务栏始终显示"),
                    style::AutoHide::Smart => t!("Панель прячется под окнами — наведите на край экрана", "The bar hides under windows — point at the screen edge", ja: "バーはウィンドウの下に隠れます — 画面の端にポインターを", pt: "A barra se oculta sob janelas — aponte para a borda", zh: "任务栏被窗口遮挡时隐藏 — 指向屏幕边缘"),
                    style::AutoHide::Always => t!("Панель прячется — наведите на край экрана", "The bar hides — point at the screen edge", ja: "バーが隠れます — 画面の端にポインターを", pt: "A barra se oculta — aponte para a borda", zh: "任务栏已隐藏 — 指向屏幕边缘"),
                });
            }
            CANCEL => self.go(Page::Help, false),
            YES => {
                style::reset_all();
                if !cfg!(test) {
                    crate::shot::reset(); // the capture key, the folder, the name and the format; the server's address stays, switched off
                    self.shot.reload();
                }
                super::qs_order::reset(); // the quick settings tiles go back to the design's order too
                crate::reset_shown(); // the tray icons kept on the bar: none
                crate::set_stick(false); // windows do not stick to edges
                crate::set_drag_snap(true); // and a window dropped on an edge snaps
                winrust_common::bar_displays::clear(); // every display has its bar again
                self.displays.iter_mut().for_each(|d| d.on = true);
                self.tiled = false;
                self.go(Page::Main, false);
                self.relook(cx);
            }
            i if (ANIM..ANIM + 3).contains(&i) => style::set_anim(Anim::ALL[(i - ANIM) as usize]),
            ALT_SPACE => {
                let on = !self.sys.search_on();
                (self.sys.search_key, self.sys.keys) = (on, self.sys.keys.without(keys::Act::Search)); // as `set_alt_space` leaves them
                cx.run(move || act(Act::AltSpace(on)));
            }
            OPEN_LOG => cx.run(move || act(Act::OpenLog)),
            RESTART => cx.close_then(move || act(Act::Restart)),
            CHECK_NOW => {
                if !matches!(self.upd, Upd::Busy(_)) {
                    self.upd = Upd::Busy(None);
                    cx.run(move || act(Act::CheckUpdate));
                }
            }
            AUTO_UPDATE => {
                if let Some(on) = (self.info.auto)() {
                    cx.run(move || act(Act::AutoUpdate(!on)));
                }
            }
            REMOVE => self.go(Page::Rollback, true),
            UNDO => self.go(Page::Upd, false),
            REMOVE_YES => {
                self.go(Page::Upd, false);
                cx.run(move || act(Act::Remove));
            }
            _ => {}
        }
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let order: Vec<i32> = self.items.iter().filter(|it| it.id != 0 && it.id != SEARCH_FIELD).map(|it| it.id).collect();
        let n = order.len();
        let at = from.and_then(|f| order.iter().position(|&o| o == f));
        let i = match (at, dir) {
            (_, Dir::First) | (None, Dir::Down | Dir::Right) => 0,
            (_, Dir::Last) | (None, Dir::Up | Dir::Left) => n.checked_sub(1)?,
            (Some(i), Dir::Up | Dir::Left) => i.saturating_sub(1),
            (Some(i), Dir::Down | Dir::Right) => (i + 1).min(n - 1),
        };
        order.get(i).copied()
    }

    fn settle(&self) -> u32 {
        420
    }

    fn animating(&self, now: u64) -> bool {
        let page = self.page_at.is_none_or(|t| now < t + 420) || self.open_at.is_none_or(|t| now < t + 240);
        page || matches!(self.upd, Upd::Busy(_)) || matches!(self.upd, Upd::Done(t) if now < t + 400)
    }
}

impl SettingsPanel {
    /// The page is longer than the panel may be: what is under its head (Back and the title, `shot_page::FIXED` items down to
    /// `shot_page::TOP`) scrolls in a view of `shot_page::VIEW` at most. The Screenshots page; the glass, calendars, widgets and
    /// layout, displays, buttons, app buttons and templates pages like it; the main page on a screen it does not fit.
    fn scrolls(&self) -> bool {
        self.page == Page::Main && self.tall || matches!(self.page, Page::Shot | Page::Glass | Page::Calendar | Page::Widgets | Page::Layout | Page::Displays | Page::Buttons | Page::AppButtons | Page::Templates)
    }

    /// What stays of a scrolling page: how many items, and where the rest begins. The templates page has the plain head (Back,
    /// title, subtitle), the main one its header and the search field (and the field's cross), the others Back and a page head.
    fn head_of_scroll(&self) -> (usize, f32) {
        match self.page {
            Page::Main => (2 + usize::from(!self.query.is_empty()), 110.0),
            Page::Templates => (3, 94.0),
            _ => (shot_page::FIXED, shot_page::TOP),
        }
    }

    /// Keeps a new layout and returns the panel's height for it. The Screenshots page is taller than its view: what is under
    /// its head moves up by the scroll, and the panel is as tall as the head and the view.
    fn laid(&mut self, items: Vec<Item>, h: f32) -> f32 {
        self.items = items;
        self.tall = self.page == Page::Main && h > self.room;
        if !self.scrolls() {
            return h;
        }
        let (fixed, top) = self.head_of_scroll();
        let all = h - top - PAD;
        let most = self.room - top - PAD; // what the screen leaves
        let view = all.min(if self.page == Page::Main { most } else { most.min(shot_page::VIEW) });
        self.shot.over = all - view;
        self.shot.scroll = self.shot.scroll.clamp(0.0, self.shot.over);
        for it in self.items.iter_mut().skip(fixed) {
            it.r.y -= self.shot.scroll;
            // (the buttons a row draws inside itself)
            if let K::Shot(shot_page::S::Key { btn, .. }) = &mut it.k {
                btn.y -= self.shot.scroll;
            }
            if let K::Shot(shot_page::S::Folder { open, btn, .. }) = &mut it.k {
                open.y -= self.shot.scroll;
                btn.y -= self.shot.scroll;
            }
        }
        top + view + PAD
    }

    /// The typed name becomes the template's (an empty one leaves the old one). False: another template has it, and the field
    /// stays with a word about that.
    fn rename(&mut self, cx: &mut Cx) -> bool {
        let Some((n, text)) = &self.ren else { return true };
        if !style::rename_theme(&mut self.themes, *n, &style::look_name(text)) {
            self.say(cx, t!("Шаблон с таким именем уже есть", "There is a template with this name already", ja: "同じ名前のテンプレートがあります", pt: "Já existe um modelo com este nome", zh: "已有同名模板"));
            return false;
        }
        self.ren = None;
        self.follow = style::follow();
        true
    }

    /// One of the switches of the pages (`BEHAVIOR + n`); the ones the bar shows at once say so in a toast.
    fn toggle(&mut self, n: usize, cx: &mut Cx) {
        use style::{ALTTAB_HOVER, CPU_WIDGET, LOAD_GRAPH, PREVIEW_ON_CLICK, PRTSC_REGION, RAM_WIDGET, TRAY_OTHER_MONITORS};
        let text: &'static str = match n {
            0 => return, // was "Hide automatically": the AUTOHIDE row now
            1 => {
                let on = !style::align_left();
                style::set_align_left(on);
                if on {
                    t!("Кнопки прижаты влево", "Buttons are on the left", ja: "ボタンを左に配置しました", pt: "Botões à esquerda", zh: "按钮已靠左")
                } else {
                    t!("Кнопки по центру", "Buttons are centered", ja: "ボタンを中央に配置しました", pt: "Botões centralizados", zh: "按钮已居中")
                }
            }
            2 => {
                let on = !style::start_left();
                style::set_start_left(on);
                if on {
                    t!("Кнопка «Пуск» в левом углу", "Start is in the left corner", ja: "スタートを左端に配置しました", pt: "Iniciar no canto esquerdo", zh: "开始按钮已移到左角")
                } else {
                    t!("Кнопка «Пуск» среди кнопок", "Start is among the buttons", ja: "スタートをボタンの間に戻しました", pt: "Iniciar entre os botões", zh: "开始按钮回到按钮之间")
                }
            }
            3 => {
                let on = !style::alttab_per_monitor();
                style::set_alttab_per_monitor(on);
                if on {
                    t!("Alt+Tab покажет окна только этого монитора", "Alt+Tab lists windows from this monitor only", ja: "Alt+Tab はこのモニターのウィンドウのみ", pt: "Alt+Tab mostra só as janelas deste monitor", zh: "Alt+Tab 仅显示此显示器的窗口")
                } else {
                    t!("Alt+Tab покажет окна всех мониторов", "Alt+Tab lists windows from every monitor", ja: "Alt+Tab はすべてのモニターのウィンドウ", pt: "Alt+Tab mostra as janelas de todos os monitores", zh: "Alt+Tab 显示所有显示器的窗口")
                }
            }
            5..=10 => {
                let f = [&ALTTAB_HOVER, &PREVIEW_ON_CLICK, &PRTSC_REGION, &CPU_WIDGET, &RAM_WIDGET, &LOAD_GRAPH][n - 5];
                f.set(!f.get());
                return self.relook(cx);
            }
            11 if style::other_bars() == style::OtherBars::Same => {
                style::SECOND_TRAY.set(!style::SECOND_TRAY.get());
                return self.relook(cx);
            }
            11 => {
                let on = !TRAY_OTHER_MONITORS.get();
                TRAY_OTHER_MONITORS.set(on);
                if on {
                    t!("Выберите значки в меню «⌃» на втором мониторе", "Pick the icons in the “⌃” menu on the second monitor", ja: "2 台目のモニターの「⌃」で選択", pt: "Escolha os ícones no “⌃” do segundo monitor", zh: "在第二台显示器的“⌃”菜单中选择图标")
                } else {
                    t!("На других мониторах трей скрыт", "The tray is hidden on other monitors", ja: "ほかのモニターではトレイを非表示", pt: "Bandeja oculta nos outros monitores", zh: "其他显示器上已隐藏托盘")
                }
            }
            12..=17 => {
                let f = style::BAR_BUTTONS[n - 12];
                f.set(!f.get());
                return self.relook(cx);
            }
            18 => {
                style::NEVER_COMBINE.set(!style::NEVER_COMBINE.get());
                return self.relook(cx);
            }
            19 => {
                style::SHOW_KILL.set(!style::SHOW_KILL.get());
                return self.relook(cx);
            }
            _ => {
                let on = !crate::stick();
                crate::set_stick(on);
                if on {
                    t!("Окна прилипают к краям и друг к другу", "Windows snap to edges and each other", ja: "ウィンドウが端やほかのウィンドウに吸着します", pt: "As janelas grudam nas bordas", zh: "窗口会吸附到边缘和其他窗口")
                } else {
                    t!("Окна двигаются свободно", "Windows move freely", ja: "ウィンドウは自由に移動します", pt: "As janelas se movem livremente", zh: "窗口可自由移动")
                }
            }
        };
        self.say(cx, text);
    }
}

#[cfg(test)]
mod tests;
