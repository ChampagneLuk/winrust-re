//! The volume keys' indicator (the mockup's `.osd`): a pill 248 x 52 low on the screen with the speaker, the level as a track and
//! as a number. It comes up 8 px in .18 s, its level glides (.12 s) while the keys keep coming, and 1.2 s after the last of them it
//! fades and sinks 6 px in .2 s. The Dynamic Island shows the volume itself while it is there (see `ui::island`), with the same
//! glyph and words.
//!
//! [`Osd`] is the windowless core; [`show`] drives the one real window (click-through, never active), which is made at the first
//! key: under Explorer, whose own indicator answers the keys, there is none. Resting, it waits for one one-shot timer.

use std::cell::RefCell;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_TOPMOST, KillTimer, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetTimer, SetWindowPos, ShowWindow, WM_TIMER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use winrust_common::style;

use super::anim::{self, CubicBezier, EASE, Transition};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba, Surface};
use super::icons;

/// How long the level stays after the last key, ms (the island's too).
pub const HOLD_MS: u64 = 1200;
const SIZE: (f32, f32) = (248.0, 52.0);
/// Room around the pill for its shadow (`0 16px 40px`), DIPs.
const ROOM: f32 = 60.0;
/// The gap over a bar at the bottom of the screen, and to the screen's own edge where there is none (or it hides).
const OVER_BAR: f32 = 16.0;
const OVER_EDGE: f32 = 48.0;
const IN: CubicBezier = CubicBezier::new(0.2, 0.8, 0.2, 1.0);

const TINT: Rgba = Rgba::css(16, 17, 24, 0.92);
const T1: Rgba = Rgba::css(236, 238, 244, 1.0);
const T2: Rgba = Rgba::css(163, 169, 184, 1.0);
const T3: Rgba = Rgba::css(138, 144, 162, 1.0);
const NUM: Font = Font::new(13.0, 500).tabular();

/// What stands beside the track. (Volume 0 is muted as well: some drivers still play at 0. It reads "0%".)
pub fn words((pct, muted): (u8, bool)) -> String {
    if silent((pct, muted)) { t!("Без звука", "Muted", ja: "ミュート", pt: "Sem som", zh: "静音").to_string() } else { format!("{pct}%") }
}

pub fn silent((pct, muted): (u8, bool)) -> bool {
    muted && pct > 0
}

/// How much of the track is filled, 0..1.
pub fn level(v: (u8, bool)) -> f32 {
    if silent(v) { 0.0 } else { f32::from(v.0.min(100)) / 100.0 }
}

/// The speaker with a wave for any sound and a second one from half of it on; muted, a cross.
pub fn speaker(c: &mut Canvas<'_>, at: (f32, f32), size: f32, stroke: f32, v: (u8, bool), ink: Rgba) {
    let parts = [(true, icons::SPEAKER), (silent(v), icons::VOLUME_MUTED), (!silent(v) && v.0 > 0, icons::VOLUME_1), (!silent(v) && v.0 > 50, icons::VOLUME_2)];
    for (_, d) in parts.into_iter().filter(|p| p.0) {
        c.icon(d, at, size, stroke, ink, 0.0);
    }
}

/// Where the pill rests on the monitor `mon` (left, top, width, height): its upper left corner, device pixels. `bar` is the upper
/// edge of the bar at the bottom, if there is one that stays.
pub fn place(mon: (i32, i32, i32, i32), bar: Option<i32>, scale: f32) -> (i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let foot = bar.map_or(mon.1 + mon.3 - px(OVER_EDGE), |top| top - px(OVER_BAR));
    (mon.0 + (mon.2 - px(SIZE.0)) / 2, foot - px(SIZE.1))
}

/// The pill's state and painting, without a window.
pub struct Osd {
    vol: (u8, bool),
    at: (i32, i32),
    scale: f32,
    op: Transition,
    dy: Transition,
    level: Transition,
    until: Option<u64>,
    surf: Surface,
}

impl Osd {
    #[must_use]
    pub fn new() -> Self {
        Self { vol: (0, false), at: (0, 0), scale: 1.0, op: Transition::new(0.0), dy: Transition::new(8.0), level: Transition::new(0.0), until: None, surf: Surface::composed() }
    }

    /// A key changed the volume to `vol`: the pill comes (or stays) and its time starts again.
    pub fn show(&mut self, vol: (u8, bool), at: (i32, i32), scale: f32, now: u64) {
        let t = |ms| anim::timing(style::anim(), ms, 0).0;
        if self.op.value(now) <= 0.0 {
            self.dy.snap(8.0);
            self.level.snap(level(vol)); // it comes with its level: only a change on it glides
        }
        (self.vol, self.at, self.scale) = (vol, at, scale);
        self.op.set(1.0, now, t(180), 0, IN);
        self.dy.set(0.0, now, t(180), 0, IN);
        self.level.set(level(vol), now, t(120), 0, EASE);
        self.until = Some(now + HOLD_MS);
    }

    /// Something moves: frames on every tick of the screen.
    #[must_use]
    pub fn busy(&self, now: u64) -> bool {
        self.op.running(now) || self.dy.running(now) || self.level.running(now)
    }

    /// When it has to be looked at again though nothing moves until then.
    #[must_use]
    pub const fn wake(&self) -> Option<u64> {
        self.until
    }

    /// Paints the pill at `now`: the window's rectangle in device pixels, whether it is there at all, and its opacity.
    pub fn frame(&mut self, g: &mut Gfx, now: u64) -> ((i32, i32, i32, i32), bool, u8) {
        if self.until.is_some_and(|t| now >= t) {
            self.until = None;
            let ms = anim::timing(style::anim(), 200, 0).0;
            self.op.set(0.0, now, ms, 0, EASE);
            self.dy.set(6.0, now, ms, 0, EASE);
        }
        let op = self.op.value(now);
        if op <= 0.0 && self.until.is_none() {
            return ((0, 0, 0, 0), false, 0);
        }
        let px = |v: f32| (v * self.scale).round() as i32;
        let (w, h) = (px(SIZE.0 + 2.0 * ROOM), px(SIZE.1 + 2.0 * ROOM));
        let (vol, filled) = (self.vol, self.level.value(now));
        let _ = g.paint(&mut self.surf, w, h, |c| pill(c, vol, filled));
        ((self.at.0 - px(ROOM), self.at.1 - px(ROOM) + px(self.dy.value(now)), w, h), true, (255.0 * op.clamp(0.0, 1.0)).round() as u8)
    }

    #[must_use]
    pub const fn surface(&self) -> &Surface {
        &self.surf
    }
}

fn pill(c: &mut Canvas<'_>, vol: (u8, bool), filled: f32) {
    let r = Rect::new(ROOM, ROOM, SIZE.0, SIZE.1);
    c.shadow(r, 16.0, 16.0, 40.0, Rgba::css(0, 0, 0, 0.4));
    c.ring(r.inset(-1.0), 17.0, 1.0, Rgba::css(0, 0, 0, 0.5));
    c.erase(r, 16.0);
    c.fill(r, 16.0, if style::light() { TINT.alpha(1.0) } else { TINT }); // paper is opaque (`--pAdd`)
    c.ring(r, 16.0, 1.0, Rgba::white(0.1));
    let (icon, ink) = if silent(vol) { (T3, T2) } else { (T1, T1) };
    speaker(c, (r.x + 18.0 + 9.0, r.cy()), 18.0, 1.9, vol, icon);
    let words = words(vol);
    let w = c.measure(&words, NUM).ceil().max(38.0);
    c.text(&words, Rect::new(r.x + r.w - 18.0 - w - 1.0, r.y, w + 1.0, r.h), NUM, ink, Align::End);
    let x = r.x + 18.0 + 18.0 + 14.0;
    track(c, Rect::new(x, r.cy() - 2.0, r.x + r.w - 18.0 - w - 14.0 - x, 4.0), filled, T1);
}

/// The level's track, 4 px high.
pub fn track(c: &mut Canvas<'_>, r: Rect, filled: f32, ink: Rgba) {
    c.fill(r, 2.0, Rgba::white(0.16));
    if filled > 0.0 {
        c.fill(Rect { w: r.w * filled, ..r }, 2.0, ink);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the window

struct Host {
    osd: Osd,
    gfx: Gfx,
    wnd: HWND,
    shown: bool,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    HOST.with(|h| h.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn make(scale: f32) -> Option<Host> {
    let mut gfx = Gfx::new(scale).ok()?;
    gfx.set_layout_budget(super::SMALL_LAYOUTS);
    let name = winrust_common::wide("topbar_osd");
    // SAFETY: window creation with a live, NUL-terminated class name.
    let wnd = unsafe {
        let hi = GetModuleHandleW(std::ptr::null());
        super::panel::register_class(hi, &name, Some(proc), false);
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | super::gfx::window_ex_through(), name.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hi, std::ptr::null())
    };
    if wnd.is_null() {
        return None;
    }
    super::gfx::through(super::panel::whwnd(wnd));
    Some(Host { osd: Osd::new(), gfx, wnd, shown: false })
}

/// Shows the volume with the pill's corner at `at` (see [`place`]). False when there is no window to show it in.
pub fn show(vol: (u8, bool), at: (i32, i32), scale: f32) -> bool {
    if with(|_| ()).is_none() {
        HOST.set(make(scale));
    }
    with(|h| {
        if h.osd.scale != scale {
            h.gfx.set_scale(scale);
        }
        let t = anim::now_ms();
        h.osd.show(vol, at, scale, t);
        h.frame(t);
    })
    .is_some()
}

impl Host {
    fn frame(&mut self, t: u64) {
        let (rect, up, alpha) = self.osd.frame(&mut self.gfx, t);
        if up {
            let _ = self.osd.surface().present(super::panel::whwnd(self.wnd), rect.0, rect.1, alpha);
            super::gfx::commit();
        }
        // SAFETY: plain calls on our own window; none of them activates it. The timer is a one-shot for the end of the rest.
        unsafe {
            if self.shown != up {
                self.shown = up;
                if up { SetWindowPos(self.wnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) } else { ShowWindow(self.wnd, SW_HIDE) };
            }
            crate::pacing::set(self.wnd as isize, up && self.osd.busy(t));
            match self.osd.wake() {
                Some(at) => _ = SetTimer(self.wnd, 1, at.saturating_sub(t).max(1) as u32, None),
                None => _ = KillTimer(self.wnd, 1),
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == crate::pacing::FRAME {
        if crate::pacing::received(hwnd as isize) {
            with(|h| h.frame(anim::now_ms()));
        }
        return 0;
    }
    if msg == WM_TIMER && wp == 1 {
        with(|h| h.frame(anim::now_ms()));
        return 0;
    }
    // SAFETY: the default procedure of our own window.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_stands_over_a_bar_at_the_bottom_and_over_the_edge_without_one() {
        // the mockup's 1440 x 900 with its 54 px bar: 12 + 4 over it
        assert_eq!(place((0, 0, 1440, 900), Some(846), 1.0), (596, 846 - 16 - 52));
        assert_eq!(place((0, 0, 1440, 900), None, 1.0), (596, 900 - 48 - 52));
        // the monitor to the left, at 150 %
        assert_eq!(place((-1920, 0, 1920, 1080), None, 1.5), (-1920 + (1920 - 372) / 2, 1080 - 72 - 78));
    }

    #[test]
    fn muted_is_a_word_and_an_empty_track_and_nothing_at_all_is_a_number() {
        assert_eq!([(40, false), (100, false), (0, true), (40, true)].map(level), [0.4, 1.0, 0.0, 0.0]);
        assert_eq!((words((40, false)), words((0, true))), ("40%".into(), "0%".into()));
        assert_eq!(words((40, true)), "Без звука"); // (the tests speak Russian)
    }

    #[test]
    fn it_leaves_a_while_after_the_last_key_and_waits_without_frames() {
        // SAFETY: COM for WIC on this test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        let mut g = Gfx::new(1.0).unwrap();
        let mut o = Osd::new();
        assert!(!o.frame(&mut g, 1000).1, "nothing before the first key");
        o.show((40, false), (0, 0), 1.0, 1000);
        o.show((44, false), (0, 0), 1.0, 2000);
        assert_eq!(o.wake(), Some(3200), "the second key started the time again");
        assert!(!o.busy(2500) && o.frame(&mut g, 2500) == ((-60, -60, 368, 172), true, 255), "at rest: one timer, no frames");
        o.frame(&mut g, 3200);
        assert!(!o.frame(&mut g, 3500).1 && o.wake().is_none() && !o.busy(3500), "gone, and nothing is left running");
    }
}
