//! The settings panel of the bar (opened by the gear): 848 px wide, the sections with their icons on the left (Appearance, Bar,
//! Start, Dynamic Island, Windows, Keys, System, and WinRust:RE itself at the foot), the pages of a section as tabs on the
//! right. A page may start with a picture of what its rows change; a row that is found by the search works right there.
//!
//! A page is a list of `Item`s: a box, an id (0 = nothing to click) and what to draw there. The same list gives the content's
//! height, answers the hit test and is painted, so the three can not drift apart. Text is measured with the font it is drawn in.
//! The first `fixed` items (the sections, the head, the tabs and the picture) stay; the rest scrolls under them.
//!
//! The parts: `frame` the sections, the head and the search, `pages` the rows, `look_page` the look, the templates and the
//! languages, `about` WinRust:RE itself, `stage` the pictures, `defaults` "Defaults" and its undo, `press` the clicks.

use winrust_common::style::{self, Accent, Anim, ModePref, Side, Style, Theme, pal};
use winrust_common::{Lang, keys, lang};
use winrust_ui::widgets::look;

use super::anim::{self, EASE, SNAP, SPRING};
use super::gfx::{Align, Canvas, Font, Gfx, Picture, Rect, Rgba};
use super::icons;
use super::panel::{Along, Button, Content, Cx, Dir, Entry, Exit, Frame, Id, Inset, Look, Place, Shadow};

mod paint;
mod cal_page;
mod shot_page;
use paint::*;
mod about;
mod defaults;
mod frame;
mod look_page;
mod pages;
mod press;
mod stage;
pub(crate) use paint::switch;

const W: f32 = 848.0;
/// The height of every page (the screen may leave less).
const H: f32 = 640.0;
/// The width of the sections' column.
const NAV: f32 = 240.0;
/// Where what a page holds begins, and how wide it is.
const X0: f32 = NAV + 20.0;
const CW: f32 = W - X0 - 20.0;
/// What stays free under the end of a page.
const FOOT: f32 = 22.0;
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
const TILE_ICON: &str = "M4 4h7v16H4zM14 4h6v7h-6zM14 14h6v6h-6z";
const DISPLAYS_ICON: &str = "M3 5h11v9H3zM6 18h5M8.5 14v4M17 9h4v8h-6";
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
const GO_LOOK: i32 = 30;
const GO_TEMPLATES: i32 = 31;
const GO_LANG: i32 = 32;
const TILE: i32 = 34;
const GO_UPD: i32 = 36;
const GO_RESET: i32 = 37;
/// The cross of the search field.
const CLEAR: i32 = 42;
const GO_SHOT: i32 = 46;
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
// the window itself
const SECT: i32 = 1700; // + the section's place in `frame::SECS`
const TAB: i32 = 1710; // + the tab's place in its section
const CLOSE: i32 = 1720;
const DEFAULTS: i32 = 1721;
const UNDO_RESET: i32 = 1722;
const REL: i32 = 1730; // + a link of "Related"
const STRIP: i32 = 1740; // + a button of the bar drawn on "What is on the bar", in the order of `press::strip`
const GHOST: i32 = 1760; // + 0 bottom, 1 left, 2 right: an edge of the picture of the bar's place
const FOUND: i32 = 1770; // + the page: the name of a group of what the search found
/// Tween keys of things that are not hovered.
const PREVIEW: i32 = 9000;

/// The pages of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The theme, the accent, the motion, the opacity and the colours.
    Look,
    Glass,
    Templates,
    /// Where the bar is, its size and the room it takes.
    Layout,
    /// The buttons, the meters, the tray and the clock.
    Items,
    /// What a button of a running app shows and does.
    AppButtons,
    /// The bars of several monitors: which have one, and what the others hold.
    Displays,
    Start,
    Island,
    Windows,
    Keys,
    /// The screenshots: the key, the folder, the name, the format and the upload.
    Shot,
    System,
    Lang,
    Upd,
    Help,
    /// "Reset everything?" and "Uninstall?", under Help.
    Reset,
    Rollback,
    /// The calendars the clock shows, under Items (and reached from the calendar panel).
    Calendar,
}

impl Page {
    /// By its name (`--render-panel settings:<page>`); the pages of the panel before this one lead to where their rows are now.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "look" | "main" | "colors" => Self::Look,
            "glass" => Self::Glass,
            "templates" => Self::Templates,
            "layout" => Self::Layout,
            "items" | "buttons" | "widgets" => Self::Items,
            "apps" => Self::AppButtons,
            "displays" => Self::Displays,
            "start" => Self::Start,
            "island" => Self::Island,
            "windows" => Self::Windows,
            "keys" => Self::Keys,
            "shot" => Self::Shot,
            "system" => Self::System,
            "lang" => Self::Lang,
            "upd" => Self::Upd,
            "help" => Self::Help,
            "reset" => Self::Reset,
            "rollback" => Self::Rollback,
            "calendar" => Self::Calendar,
            _ => return None,
        })
    }
}

/// How a page arrives: with the panel, from the sections (a short rise), deeper or back (a slide).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Open,
    Nav,
    Fwd,
    Back,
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
    Text { s: String, font: Font, ink: Tone, align: Align },
    Rule(Rgba),
    /// The column of the sections, and its title.
    NavBg,
    NavTitle,
    /// A section: `small` on a low screen (no second line).
    Nav { n: usize, on: bool, dot: bool, small: bool },
    /// WinRust:RE at the foot of the column.
    About { sub: String, on: bool },
    Head { title: &'static str, sub: &'static str },
    /// "Defaults", or "Undo" after it.
    HeadBtn { icon: &'static str, label: &'static str },
    IconBtn { icon: &'static str, size: f32, stroke: f32 },
    /// (`icon` false: the tabs are too long for their icons in this language.)
    Tab { page: Page, on: bool, dot: bool, icon: bool },
    /// The name of a group of found rows: a link to their page.
    GroupLink(&'static str),
    Rel(&'static str),
    Theme(Style),
    Dot(Accent),
    /// The Appearance row's three-way control (Light, Dark, Auto); its options are `K::Hit` areas.
    Appearance,
    Row(Row),
    ColorRow { i: usize, open: bool },
    Chip { i: usize, hex: u32 },
    ChipReset(&'static str),
    /// (`base` below zero: the row is greyed out and has no hit areas.)
    Seg { labels: Vec<String>, cur: usize, base: i32 },
    /// The glass page's preview: a little bar on the wallpaper, as the settings make it.
    GlassPreview { on: bool, flat: bool },
    /// The amber note of the glass page: glass can not be shown, and why.
    GlassNote { title: &'static str, sub: &'static str },
    /// An option of a segmented control (hit area only).
    Hit,
    /// A switch of a group: the label and the line under it as they wrap, the keys of a shortcut before the switch.
    Switch { label: Vec<String>, sub: Vec<String>, kbd: Vec<String>, on: bool, off: bool },
    /// The search field, its text, focus state and select-all highlight.
    Search { q: String, focus: bool, all: bool },
    /// The card a group's rows stand on.
    Grp,
    /// A picture of the pages (`stage`).
    Stage(stage::P),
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
    /// A row that does nothing until the glass is on, but can be set: dimmed, with a word about that.
    Soft(Box<R>),
    /// Light, dark or auto; the five accents; the size of Start as two pictures.
    Mode,
    Accents,
    StartSize,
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
    /// The title is a link (a group of what the search found).
    link: i32,
    rows: Vec<R>,
}

fn grp(title: &'static str, rows: Vec<R>) -> Grp {
    Grp { title, link: 0, rows }
}

#[derive(Clone)]
struct Item {
    id: i32,
    r: Rect,
    /// The opacity of a row that waits for something, or of the pictures of a thing that is off.
    op: f32,
    k: K,
}

struct B {
    items: Vec<Item>,
    op: f32,
}

impl B {
    const fn new() -> Self {
        Self { items: Vec::new(), op: 1.0 }
    }

    fn put(&mut self, id: i32, r: Rect, k: K) {
        self.items.push(Item { id, r, op: self.op, k });
    }

    fn text(&mut self, r: Rect, s: impl Into<String>, font: Font, ink: Tone) {
        self.put(0, r, K::Text { s: s.into(), font, ink, align: Align::Start });
    }
}

/// A page laid out from its natural top: the first `fixed` items stay, the rest, from `top` down to `end`, scrolls.
struct Laid {
    items: Vec<Item>,
    fixed: usize,
    top: f32,
    end: f32,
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

/// The wallpaper under the previews, made once for each of the boxes it fills (`object-fit: cover`).
struct Walls {
    path: String,
    card: Option<Picture>,
    thumb: Option<Picture>,
    preview: Option<Picture>,
    screen: Option<Picture>,
}

/// The boxes of the previews: a theme card (and the smaller pictures of the pages), a template's thumbnail, the picture on top of
/// a page, a screen of the size of Start (width, height).
const CARD: (f32, f32) = ((CW - 16.0) / 3.0, 104.0);
const THUMB: (f32, f32) = (44.0, 28.0);
const PREVIEW_BOX: (f32, f32) = (CW, 156.0);
const SCREEN_BOX: (f32, f32) = (CW / 2.0, 216.0);

pub struct SettingsPanel {
    info: Info,
    walls: Option<Walls>,
    page: Page,
    /// The tab each section was left on.
    last: [Page; frame::SECS.len()],
    /// How the page arrived.
    way: Way,
    /// When the page was mounted (`None` until the next frame stamps it).
    page_at: Option<u64>,
    open: Option<usize>,
    open_at: Option<u64>,
    /// The template whose trash button was pressed once, and since when (`None` until the next frame stamps it).
    arm: Option<(usize, Option<u64>)>,
    /// The template being renamed, and what has been typed.
    ren: Option<(usize, String)>,
    /// The most the panel may take of the screen's height.
    room: f32,
    themes: Vec<Theme>,
    /// The "Follow Windows" rows of the templates page.
    follow: style::Follow,
    tiled: bool,
    upd: Upd,
    /// What is typed in the search field.
    query: String,
    /// Whether the search field has been focused explicitly by click or typing.
    search_focus: bool,
    /// Whether Ctrl+A selected the current search query.
    search_all: bool,
    /// What the page held before "Defaults", for its undo.
    before: Option<defaults::Before>,
    items: Vec<Item>,
    /// How many of `items` stay when the page scrolls, where the rest begins, how far it is scrolled and how far it can be.
    fixed: usize,
    top: f32,
    scroll: f32,
    over: f32,
    /// What the keyboard has just moved to: the next layout brings it into view.
    seek: std::cell::Cell<Option<i32>>,
    size: (f32, f32),
    sys: System,
    /// The displays, as they were when the panel opened (a switch changes its own).
    displays: Vec<Display>,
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
        let mut last = frame::SECS.map(|s| s.pages[0]);
        if frame::is_tab(page) {
            last[frame::section(page)] = page;
        }
        Self {
            info,
            walls: None,
            page,
            last,
            way: Way::Open,
            page_at: None,
            open: None,
            open_at: None,
            arm: None,
            ren: None,
            room: H,
            themes,
            follow: style::follow(),
            tiled: false,
            upd: Upd::Idle,
            query: String::new(),
            search_focus: false,
            search_all: false,
            before: None,
            items: Vec::new(),
            fixed: 0,
            top: 0.0,
            scroll: 0.0,
            over: 0.0,
            seek: std::cell::Cell::new(None),
            size: (W, H),
            sys,
            displays,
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
        self.way = match dir {
            Some(true) => Way::Fwd,
            Some(false) => Way::Back,
            None => Way::Open,
        };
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

    /// For the renderer: the panel with `q` typed in its search field.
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

    /// For the renderer: the page scrolled this far down (as far as it goes, at most).
    #[must_use]
    pub fn scrolled(mut self, px: f32) -> Self {
        self.scroll = px;
        self
    }

    /// For the renderer: the Calendars page with its form in one of the mockup's states (`form`, `wrong`, `busy`, `icloud`).
    #[must_use]
    pub fn with_cal(mut self, state: &str) -> Self {
        self.cal.in_state(state);
        self
    }

    fn go(&mut self, page: Page, way: Way) {
        self.shot.leave();
        self.cal.form = None; // what was typed as an address does not outlive its page
        match page {
            Page::Shot => self.shot.reload(),
            Page::Templates => self.follow = style::follow(), // a look set by hand on another page has ended the following
            _ => {}
        }
        if frame::is_tab(page) {
            self.last[frame::section(page)] = page;
        }
        self.scroll = 0.0;
        self.page = page;
        self.way = way;
        self.clear_search();
        self.page_at = None;
        self.open = None;
        self.arm = None;
        self.ren = None;
    }

    fn clear_search(&mut self) {
        self.query.clear();
        self.search_focus = false;
        self.search_all = false;
    }

    /// What the search looks for, in small letters; "" while it shows nothing.
    fn wanted(&self) -> String {
        self.query.trim().to_lowercase()
    }

    /// Loads the wallpaper for the previews, unless the cached one is the file that is the wallpaper now.
    fn load_walls(&mut self, c: &mut Canvas<'_>) {
        let path = (self.info.wallpaper)();
        if self.walls.as_ref().is_some_and(|w| w.path == path) {
            return;
        }
        let mut load = |(w, h): (f32, f32)| if path.is_empty() { None } else { c.image(&path, w, h) };
        self.walls = Some(Walls { card: load(CARD), thumb: load(THUMB), preview: load(PREVIEW_BOX), screen: load(SCREEN_BOX), path: path.clone() });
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

    fn build(&self, m: Measure<'_>) -> Laid {
        let mut b = B::new();
        self.sections(&mut b);
        let mut top = self.head(&mut b, m);
        let q = self.wanted();
        if !q.is_empty() {
            let fixed = b.items.len();
            let end = self.results(&mut b, m, &q, top);
            return Laid { items: b.items, fixed, top, end };
        }
        // the picture of the page stays over its rows, unless a low screen leaves them no room under it
        let mut fixed = b.items.len();
        let mut y = self.stage(&mut b, m, top);
        if self.size.1 - y >= 150.0 {
            (fixed, top) = (b.items.len(), y);
        }
        y = match self.page {
            Page::Look => self.look_page(&mut b, m, y),
            Page::Templates => self.templates_page(&mut b, m, y),
            Page::Lang => Self::lang_page(&mut b, y),
            Page::Shot => shot_page::page(self, &mut b, m, y),
            Page::Calendar => cal_page::page(self, &mut b, m, y),
            Page::Reset => Self::confirm_page(&mut b, y, RESET, true),
            Page::Rollback => Self::confirm_page(&mut b, y, TRASH, false),
            Page::Upd => self.upd_page(&mut b, m, y),
            page => {
                y = if page == Page::Glass { self.glass_note(&mut b, y) } else { y };
                Self::groups(&mut b, m, y, &self.rows(page))
            }
        };
        let end = Self::related(&mut b, m, self.page, y);
        Laid { items: b.items, fixed, top, end }
    }

    /// Keeps a new layout: what is under the head moves up by the scroll.
    fn laid(&mut self, l: Laid) {
        let view = self.size.1 - l.top;
        self.over = (l.end + FOOT - l.top - view).max(0.0);
        // what the keyboard moved to comes into view, with a little of what is around it
        if let Some(r) = self.seek.take().and_then(|id| l.items.iter().skip(l.fixed).find(|it| it.id == id)).map(|it| it.r) {
            let (up, down) = (r.y - l.top - 34.0, r.y + r.h - l.top - view + 24.0);
            self.scroll = self.scroll.min(up.max(0.0)).max(down);
        }
        self.scroll = self.scroll.clamp(0.0, self.over);
        (self.items, self.fixed, self.top) = (l.items, l.fixed, l.top);
        for it in self.items.iter_mut().skip(self.fixed) {
            it.r.y -= self.scroll;
            // (the buttons a row draws inside itself)
            if let K::Shot(shot_page::S::Key { btn, .. }) = &mut it.k {
                btn.y -= self.scroll;
            }
            if let K::Shot(shot_page::S::Folder { open, btn, .. }) = &mut it.k {
                open.y -= self.scroll;
                btn.y -= self.scroll;
            }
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
        Entry::reveal(40.0, Inset::new(self.size.1 - 40.0, W - 44.0, 0.0, 4.0, 10.0), 0.9, 360)
    }

    /// `bsOut`: back into that square, 220 ms.
    fn exit(&self) -> Exit {
        Exit::reveal(40.0, Inset::new(self.size.1 - 40.0, W - 44.0, 0.0, 4.0, 10.0), 0.5, 220)
    }

    fn fit(&mut self, screen: (f32, f32)) {
        self.room = screen.1 - AROUND;
        self.size = (W, H.min(self.room));
    }

    fn size(&mut self, g: &mut Gfx) -> (f32, f32) {
        self.size = (W, H.min(self.room));
        let l = self.build(&mut |s, f| g.measure(s, f));
        self.laid(l);
        self.size
    }

    fn max_size(&mut self, _g: &mut Gfx) -> Option<(f32, f32)> {
        Some((W, H.min(self.room)))
    }

    /// Something takes the letters: a name, a form, or the search field. (Letters typed when nothing does start the search.)
    fn typing(&self) -> bool {
        self.ren.is_some() || self.search_focus || !self.query.is_empty() || self.page == Page::Shot && self.shot.focus || self.page == Page::Calendar && self.cal.form.is_some()
    }

    fn text(&mut self, ch: char, _cx: &mut Cx) {
        let searching = self.search_focus || !self.query.is_empty();
        if !searching {
            if self.page == Page::Shot && self.shot.focus {
                return self.shot.typed(ch);
            }
            if self.page == Page::Calendar && self.cal.form.is_some() {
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
            // a letter starts the search, but Space presses what is lit, and the key button of the Screenshots page wants the keys
            if ch.is_control() || ch == ' ' || self.page == Page::Shot && self.shot.waits() {
                return;
            }
        }
        self.search_focus = true;
        self.scroll = 0.0; // what is found stands from the top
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

    /// Esc empties the search field first, and leaves what is being typed on a page.
    fn escape(&mut self) -> bool {
        if self.search_focus || !self.query.is_empty() {
            let used = !self.query.is_empty();
            self.clear_search();
            self.scroll = 0.0;
            return used;
        }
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
        false
    }

    /// The caret of a field blinks while it is focused or has text.
    fn pulse(&self) -> u32 {
        if self.search_focus || !self.query.is_empty() || self.ren.is_some() || self.arm.is_some() {
            return 106;
        }
        match self.page {
            Page::Shot => self.shot.pulse(),
            Page::Calendar => self.cal.pulse(),
            _ => 0,
        }
    }

    fn wheel(&mut self, _x: f32, _y: f32, up: bool) {
        self.scroll = (self.scroll + if up { -64.0 } else { 64.0 }).clamp(0.0, self.over);
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        let text = self.frame_tip(id).or_else(|| match self.page {
            Page::Shot => shot_page::Shot::tip(id),
            Page::Calendar => self.cal.tip(id),
            Page::Templates if (TPL_ACT..TPL_ACT + 3 * MAX_TEMPLATES as i32).contains(&id) => Some(match (id - TPL_ACT) % 3 {
                0 => t!("Переименовать", "Rename", ja: "名前を変更", pt: "Renomear", zh: "重命名"),
                1 => t!("Сохранить в файл", "Save to a file", ja: "ファイルに保存", pt: "Salvar em um arquivo", zh: "保存到文件"),
                _ if self.arm.is_some_and(|a| a.0 as i32 == (id - TPL_ACT) / 3) => t!("Нажмите ещё раз, чтобы удалить", "Click again to delete", ja: "もう一度クリックすると削除", pt: "Clique de novo para excluir", zh: "再次单击以删除"),
                _ => t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除"),
            }.to_string()),
            _ => None,
        })?;
        let at = self.items.iter().position(|it| it.id == id)?;
        self.seen(at, self.items[at].r.cy()).then(|| (text, self.items[at].r))
    }

    /// The form of the Calendars page: Enter connects, Tab changes the field, Ctrl+V pastes.
    fn key(&mut self, vk: u32, cx: &mut Cx) -> bool {
        let searching = self.search_focus || !self.query.is_empty();
        if vk == 0x0D && self.ren.is_some() {
            self.rename(cx);
            return true;
        }
        if !searching && self.page == Page::Calendar && self.cal.form.is_some() {
            return self.cal.key(vk, cx.mods.ctrl);
        }
        if cx.mods.ctrl && vk == 0x56 && self.ren.is_none() && !(self.page == Page::Shot && self.shot.focus) {
            if let Some(text) = winrust_ui::window::clipboard_text(crate::ui::panel::hwnd() as _) {
                self.search_focus = true;
                self.scroll = 0.0;
                if std::mem::take(&mut self.search_all) {
                    self.query.clear();
                }
                let room = 40usize.saturating_sub(self.query.chars().count());
                self.query.extend(text.trim().chars().filter(|c| !c.is_control()).take(room));
            }
            return true;
        }
        if vk == 0x2E && std::mem::take(&mut self.search_all) {
            self.query.clear();
            self.scroll = 0.0;
            return true;
        }
        false
    }

    fn resized(&mut self, g: &mut Gfx, _now: u64) -> Option<(f32, f32)> {
        let l = self.build(&mut |s, f| g.measure(s, f));
        self.laid(l);
        None // every page is as big as the first one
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
        // the page arrives: a slide of 28 px deeper or back (.3 s), a rise of 5 px from the sections (.18 s)
        let (ms, dx, dy) = match self.way {
            Way::Open => (0, 0.0, 0.0),
            Way::Nav => (180, 0.0, 5.0),
            Way::Fwd => (300, 28.0, 0.0),
            Way::Back => (300, -28.0, 0.0),
        };
        let (dur, _) = anim::timing(style::anim(), ms, 0);
        let e = if dur == 0 { 1.0 } else { SNAP.ease((now.saturating_sub(page_at) as f32 / dur as f32).clamp(0.0, 1.0)) };
        let (stay, body) = self.items.split_at(self.fixed.min(self.items.len()));
        stay.iter().for_each(|it| draw_item(c, f, it, &d));
        let view = Rect::new(NAV + 1.0, self.top, W - NAV - 1.0, self.size.1 - self.top);
        c.clipped(view, |c| {
            c.faded(e, |c| {
                c.transformed(0.0, 0.0, 1.0, dx * (1.0 - e), dy * (1.0 - e), |c| {
                    // (what is out of the view is not painted; the open row's chips and the shadows reach a little past their boxes)
                    body.iter().filter(|it| it.r.y < view.y + view.h + 40.0 && it.r.y + it.r.h > view.y - 80.0).for_each(|it| draw_item(c, f, it, &d));
                });
            });
        });
        if self.over > 0.0 {
            let track = view.h - 8.0;
            let th = (track * view.h / (view.h + self.over)).max(28.0);
            c.fill(Rect::new(W - 8.0, view.y + (track - th) * self.scroll / self.over, 4.0, th), 2.0, Rgba::white(0.18));
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        self.items.iter().enumerate().rev().find(|&(i, it)| it.id != 0 && it.r.contains(x, y) && self.seen(i, y)).map(|(_, it)| it.id)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if b == Button::Left {
            self.press(id, cx);
        }
    }

    /// The arrows go through everything there is to press, in the order it is read: the sections, the head, the tabs, the page.
    /// Right from a section goes into its page, Left from the tabs or the head back to the sections.
    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let order: Vec<i32> = self.items.iter().filter(|it| it.id != 0 && !matches!(it.id, SEARCH_FIELD | CLEAR)).map(|it| it.id).collect();
        let n = order.len();
        let section = |id: i32| (SECT..SECT + frame::SECS.len() as i32).contains(&id);
        let at = from.and_then(|f| order.iter().position(|&o| o == f));
        let i = match (at, dir) {
            (Some(i), Dir::Right) if section(order[i]) => order.iter().position(|&id| !section(id) && !matches!(id, CLOSE | DEFAULTS | UNDO_RESET)).unwrap_or(i),
            (Some(i), Dir::Left) if order[i] == TAB => order.iter().position(|&id| id == SECT + frame::section(self.page) as i32).unwrap_or(i),
            (_, Dir::First) | (None, Dir::Down | Dir::Right) => 0,
            (_, Dir::Last) | (None, Dir::Up | Dir::Left) => n.checked_sub(1)?,
            (Some(i), Dir::Up | Dir::Left) => i.saturating_sub(1),
            (Some(i), Dir::Down | Dir::Right) => (i + 1).min(n - 1),
        };
        self.seek.set(order.get(i).copied());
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
    /// Item `i` can be pointed at from a point `y` high: what the page has scrolled out of its view is not there.
    fn seen(&self, i: usize, y: f32) -> bool {
        i < self.fixed || (self.top..self.size.1).contains(&y)
    }
}

#[cfg(test)]
mod tests;
