//! "Defaults" and "Undo" of a page: the values Windows starts with, put back by the same calls that set them, and what stood there
//! before. Only what this window sets itself, only where the first value is known (the documented one, the power plan's own, the
//! region's own), and nothing that would ask for administrator rights: the wallpaper, the zone and the time service stay as they are.
use crate::{
    KEYBOARD_PAGE, MOUSE_PAGE, NOTIFY_PAGE, PERSONAL_PAGE, PERSONALIZE, POWER_PAGE, REGION_PAGE, STORAGE_PAGE, STORAGE_SENSE, TIME_PAGE,
    more::{self, Flag, Gauge, Opt},
    os::os,
    power::Timeout,
};

/// One setting and a value of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    /// A DWORD of `HKCU`.
    Reg(&'static str, &'static str, u32),
    Flag(Flag, bool),
    Opt(Opt, usize),
    Gauge(Gauge, f32),
    Accent(usize),
    Plan(usize),
    Time(Timeout, usize),
}

/// What a page starts with; empty for a page that has nothing to put back.
#[must_use]
pub fn of(page: usize) -> Vec<Val> {
    let o = os();
    let opt = |x: Opt| o.opt_default(x).map(|i| Val::Opt(x, i));
    match page {
        PERSONAL_PAGE => vec![
            Val::Reg(PERSONALIZE, "AppsUseLightTheme", 1),
            Val::Reg(PERSONALIZE, "SystemUsesLightTheme", 1),
            Val::Reg(PERSONALIZE, "EnableTransparency", 1),
            Val::Reg(crate::DWM, "ColorPrevalence", 0),
            Val::Accent(0),
        ],
        STORAGE_PAGE => vec![Val::Reg(STORAGE_SENSE, "01", 0)],
        // the plan first: the two times are the plan's
        POWER_PAGE => o.power_defaults().map_or_else(Vec::new, |(plan, screen, sleep)| [Some(Val::Plan(plan)), screen.map(|i| Val::Time(Timeout::Screen, i)), sleep.map(|i| Val::Time(Timeout::Sleep, i))].into_iter().flatten().collect()),
        NOTIFY_PAGE => [Some(Val::Reg(more::TOAST, "ToastEnabled", 1)), Some(Val::Flag(Flag::Dnd, false)), opt(Opt::Toast), Some(Val::Reg(more::NOC, more::NOC_SOUND, 1))].into_iter().flatten().collect(),
        KEYBOARD_PAGE => [opt(Opt::LangKey), Some(Val::Gauge(Gauge::KeyDelay, 1.0 / 3.0)), Some(Val::Gauge(Gauge::KeyRate, 1.0))].into_iter().flatten().collect(),
        MOUSE_PAGE => [Some(Val::Gauge(Gauge::Pointer, 9.0 / 19.0)), Some(Val::Flag(Flag::MouseAccel, true)), opt(Opt::Hand), opt(Opt::Wheel)].into_iter().flatten().collect(),
        TIME_PAGE => opt(Opt::Clock).into_iter().collect(),
        REGION_PAGE => [opt(Opt::Date), opt(Opt::Week)].into_iter().flatten().collect(),
        _ => Vec::new(),
    }
}

/// The same setting with the value it has now. None: Windows has none to tell, or one the page cannot name (and so could not bring back).
fn now(v: &Val) -> Option<Val> {
    let o = os();
    Some(match v {
        Val::Reg(k, n, d) => Val::Reg(k, n, o.reg_dword(k, n).unwrap_or(*d)), // a value nobody wrote is the one Windows starts with
        Val::Flag(f, _) => Val::Flag(f.clone(), o.flag(f)?),
        Val::Opt(x, _) => Val::Opt(*x, o.opt_list(*x).1?),
        Val::Gauge(g, _) => Val::Gauge(*g, o.gauge(*g)?),
        Val::Accent(_) => Val::Accent(o.accent()),
        Val::Plan(_) => Val::Plan(o.power_plans().1?),
        Val::Time(t, _) => Val::Time(*t, o.power_timeouts(*t).1?),
    })
}

fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Gauge(_, x), Val::Gauge(_, y)) => (x - y).abs() < 0.02, // a step of the finest scale is 1/31
        _ => a == b,
    }
}

/// Whether something on the page is not as Windows starts with it.
#[must_use]
pub fn changed(page: usize) -> bool {
    of(page).iter().any(|d| now(d).is_some_and(|n| !same(&n, d)))
}

fn set(v: &Val) -> bool {
    let o = os();
    match v {
        Val::Reg(k, n, x) => return o.reg_set_dword(k, n, *x),
        Val::Flag(f, on) => return o.flag_set(f, *on),
        Val::Opt(x, i) => return o.opt_set(*x, *i),
        Val::Gauge(g, x) => o.gauge_set(*g, *x),
        Val::Accent(i) => o.accent_set(*i),
        Val::Plan(i) => o.power_set_plan(*i),
        Val::Time(t, i) => o.power_set_timeout(*t, *i),
    }
    true
}

/// Sets `all`, one after the other. The answer is what brings it all back (the last thing first), and whether Windows took everything.
pub fn put(all: &[Val]) -> (Vec<Val>, bool) {
    let (mut back, mut ok, mut theme) = (Vec::new(), true, false);
    for v in all {
        if let Some(n) = now(v)
            && !same(&n, v)
        {
            if set(v) {
                theme |= matches!(v, Val::Reg(PERSONALIZE, ..));
                back.insert(0, n);
            } else {
                ok = false;
            }
        }
    }
    if theme {
        os().announce_theme();
    }
    (back, ok)
}
