//! "Defaults" of a page and its undo. A page has the settings its rows change; what a fresh install has is asked from
//! `winrust_common::style` (`Flag::standard`, `style::standard`), so the button and "Reset everything" can not disagree.
use winrust_common::bar_displays;
use winrust_common::style::{Flag, standard};

use super::*;

/// One setting, as a number: a switch, or the place of a choice in its list.
struct Set {
    get: fn() -> i64,
    put: fn(i64),
    std: fn() -> i64,
}

macro_rules! flag {
    ($f:ident) => {
        Set { get: || flag_get(&style::$f), put: |v| style::$f.set(v != 0), std: || i64::from(style::$f.standard()) }
    };
}

fn flag_get(f: &Flag) -> i64 {
    i64::from(f.get())
}

macro_rules! pick {
    ($all:expr, $get:path, $put:path, $std:expr) => {
        Set { get: || place(&$all, $get()), put: |v| $put($all[v as usize]), std: || place(&$all, $std) }
    };
}

fn place<T: PartialEq>(all: &[T], v: T) -> i64 {
    all.iter().position(|x| *x == v).unwrap_or(0) as i64
}

macro_rules! plain {
    ($get:path, $put:path, $std:expr, $ty:ty) => {
        Set { get: || $get() as i64, put: |v| $put(v as $ty), std: || $std as i64 }
    };
}

macro_rules! yes {
    ($get:path, $put:path, $std:expr) => {
        Set { get: || i64::from($get()), put: |v| $put(v != 0), std: || i64::from($std) }
    };
}

/// Colour `I` of the bar (`u32::MAX`: the theme's own).
const fn color<const I: usize>() -> Set {
    Set {
        get: || style::custom_colors().map_or(u32::MAX, |c| c[I]) as i64,
        put: |v| style::set_custom_color(I, Some(v as u32).filter(|&c| c != u32::MAX)),
        std: || u32::MAX as i64,
    }
}

const LOOK: &[Set] = &[
    pick!(Accent::ALL, style::accent, style::set_accent, standard::ACCENT),
    pick!(Anim::ALL, style::anim_choice, style::set_anim, standard::ANIM),
    plain!(style::bar_opacity, style::set_bar_opacity, standard::OPACITY, u8),
    color::<0>(),
    color::<1>(),
    color::<2>(),
    color::<3>(),
    color::<4>(),
    color::<5>(),
    color::<6>(),
];
const GLASS: &[Set] = &[
    flag!(GLASS),
    pick!(style::GlassDensity::ALL, style::glass_density, style::set_glass_density, style::GlassDensity::default()),
    pick!(style::GlassTint::ALL, style::glass_tint, style::set_glass_tint, style::GlassTint::default()),
    flag!(GLASS_RIM),
    flag!(GLASS_BATTERY),
];
const SIDES: [Side; 3] = [Side::Bottom, Side::Left, Side::Right];
const LAYOUT: &[Set] = &[
    pick!(SIDES, style::side, style::set_side, standard::SIDE),
    plain!(style::bar_size, style::set_bar_size, standard::BAR_SIZE, u8),
    yes!(style::align_left, style::set_align_left, standard::ALIGN_LEFT),
    yes!(style::start_left, style::set_start_left, standard::START_LEFT),
    flag!(FIT_CONTENT),
    pick!(style::AutoHide::ALL, style::autohide_mode, style::set_autohide, standard::AUTOHIDE),
    flag!(BAR_OVER),
    pick!(style::DockFull::ALL, style::dock_full, style::set_dock_full, style::DockFull::default()),
];
const ITEMS: &[Set] = &[
    flag!(SHOW_SEARCH),
    pick!(style::DockSearch::ALL, style::dock_search, style::set_dock_search, style::DockSearch::default()),
    flag!(SHOW_TASKVIEW),
    flag!(SHOW_GEAR),
    flag!(CPU_WIDGET),
    flag!(RAM_WIDGET),
    flag!(GPU_WIDGET),
    flag!(NET_WIDGET),
    flag!(LOAD_GRAPH),
    flag!(SHOW_TRAY),
    flag!(SHOW_INPUT_LANGUAGE),
    pick!(style::DeviceBattery::ALL, style::device_battery, style::set_device_battery, style::DeviceBattery::default()),
    plain!(style::tray_icon, style::set_tray_icon, standard::TRAY_ICON, u8),
    flag!(TRAY_DOT),
    flag!(CLOCK_SECONDS),
    flag!(SHOW_RESTART),
    flag!(SHOW_SHUTDOWN),
    flag!(SHOW_HIBERNATE),
    flag!(SHOW_RECYCLE),
];
const APPS: &[Set] = &[
    plain!(style::app_icon, style::set_app_icon, standard::APP_ICON, u8),
    pick!(style::DockIcon::ALL, style::dock_icon, style::set_dock_icon, style::DockIcon::default()),
    plain!(style::icon_gap, style::set_icon_gap, standard::ICON_GAP, i8),
    flag!(SHRINK_ICONS),
    pick!(style::Mark::ALL, style::mark, style::set_mark, standard::MARK),
    flag!(DISCORD_COUNT),
    flag!(ATTENTION_DOT),
    flag!(DOCK_LIFT),
    flag!(DOCK_LABEL),
    pick!(style::GroupClick::ALL, style::group_click, style::set_group_click, standard::GROUP_CLICK),
    flag!(PREVIEW_ON_CLICK),
    flag!(MIDDLE_NEW),
    flag!(NEVER_COMBINE),
    flag!(SHOW_KILL),
];
const DISPLAYS: &[Set] = &[
    yes!(style::bar_on_all_displays, style::set_bar_on_all_displays, standard::ALL_DISPLAYS),
    pick!(style::AppsOn::ALL, style::apps_on, style::set_apps_on, standard::APPS_ON),
    pick!(style::OtherBars::ALL, style::other_bars, style::set_other_bars, standard::OTHER_BARS),
    flag!(DESKTOP_PRIMARY),
    flag!(SECOND_START),
    flag!(SECOND_PINS),
    flag!(SECOND_CLOCK),
    flag!(SECOND_TRAY),
    flag!(TRAY_OTHER_MONITORS),
];
const START: &[Set] = &[flag!(START_COMPACT), flag!(START_FOLDERS)];
const ISLAND_SET: &[Set] = &[
    flag!(ISLAND),
    flag!(ISLAND_NOTCH),
    flag!(ISLAND_THIN),
    flag!(ISLAND_PC),
    pick!(style::IslandDelay::ALL, style::island_delay, style::set_island_delay, style::IslandDelay::default()),
    pick!(style::IslandMax::ALL, style::island_max, style::set_island_max, standard::ISLAND_MAX),
    flag!(ISLAND_FULL),
    flag!(ISLAND_KEEP),
];
const WINDOWS: &[Set] = &[
    // (as "Reset everything" leaves them)
    Set { get: || i64::from(crate::stick()), put: |v| crate::set_stick(v != 0), std: || 0 },
    Set { get: || i64::from(crate::drag_snap()), put: |v| crate::set_drag_snap(v != 0), std: || 1 },
    yes!(style::alttab_per_monitor, style::set_alttab_per_monitor, standard::ALTTAB_PER_MONITOR),
    flag!(ALTTAB_HOVER),
];

/// What a page can put back. The theme and the mode are a choice, not a change; the templates, the keys, the screenshots and
/// the parts of Windows have no "Defaults".
fn sets(page: Page) -> &'static [Set] {
    match page {
        Page::Look => LOOK,
        Page::Glass => GLASS,
        Page::Layout => LAYOUT,
        Page::Items => ITEMS,
        Page::AppButtons => APPS,
        Page::Displays => DISPLAYS,
        Page::Start => START,
        Page::Island => ISLAND_SET,
        Page::Windows => WINDOWS,
        _ => &[],
    }
}

/// What a page held before "Defaults".
pub(super) struct Before {
    pub(super) page: Page,
    vals: Vec<i64>,
    /// The templates that follow Windows: a colour put back by hand ends that.
    follow: Option<style::Follow>,
    /// The displays without a bar, and the one chosen for the main bar.
    displays: Option<(String, String)>,
}

fn write(sets: &[Set], vals: impl Iterator<Item = i64>) {
    for (s, v) in sets.iter().zip(vals) {
        if (s.get)() != v {
            (s.put)(v);
        }
    }
}

impl SettingsPanel {
    /// Something on `page` is not as a fresh install has it.
    pub(super) fn changed(&self, page: Page) -> bool {
        let shown = page != Page::Displays || self.displays.len() > 1; // with one display the page has no rows to change
        shown && sets(page).iter().any(|s| (s.get)() != (s.std)()) || page == Page::Displays && self.displays.iter().any(|d| d.main && !d.primary || !d.main && !d.on)
    }

    pub(super) fn put_defaults(&mut self) {
        let (page, list) = (self.page, sets(self.page));
        self.before = Some(Before {
            page,
            vals: list.iter().map(|s| (s.get)()).collect(),
            follow: (page == Page::Look).then(style::follow),
            displays: (page == Page::Displays).then(|| (bar_displays::list(), bar_displays::main_choice())),
        });
        write(list, list.iter().map(|s| (s.std)()));
        if page == Page::Displays {
            bar_displays::clear();
            self.displays = (self.info.displays)();
        }
        self.open = None;
    }

    pub(super) fn undo_defaults(&mut self) {
        let Some(old) = self.before.take() else { return };
        write(sets(old.page), old.vals.iter().copied());
        if let Some(f) = old.follow.filter(style::Follow::any) {
            style::put_follow(&f);
        }
        if let Some((hidden, main)) = old.displays {
            for key in hidden.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let _ = bar_displays::set_hidden(key, true);
            }
            let _ = bar_displays::set_main_choice(&main);
            self.displays = (self.info.displays)();
        }
    }
}
