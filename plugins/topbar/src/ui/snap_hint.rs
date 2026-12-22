//! The snap hint: while a window is dragged with the pointer on a screen edge, a plate shows where a drop would put it (the
//! design board's `.snaph`). The plate is the target `snap::snap_target` gives, drawn 8 DIPs inside it with a radius of 16: the
//! accent at 46 % over `rgba(10,12,18,.35)`, a 2 DIP border inside (the accent half way to white) and a 1 px dark line outside.
//! No text, no icon, no animation.
//!
//! It comes up once the same target has held for 150 ms (a pointer that only crosses the line between two monitors shows
//! nothing), goes at once when the pointer leaves the edge, the button is released, Esc ends the drag or the window is gone, and
//! a drag longer than two minutes is given up. The window never takes the focus or the mouse and stands right under the dragged
//! window. The drop asks the same `snap_target`, so the plate is what happens.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GUI_INMOVESIZE, GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, IsHungAppWindow, IsWindow, IsWindowVisible,
    KillTimer, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetTimer, SetWindowPos, ShowWindow, WM_TIMER, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use winrust_common::style::pal;

use super::gfx::{Canvas, Gfx, Rect, Rgba, Surface};
use crate::snap::Target;

/// How long the pointer rests on an edge before the plate shows, ms.
pub const DWELL_MS: u64 = 150;
/// A drag that lasts longer is given up: a plate must never stay on the screen.
const CAP_MS: u64 = 120_000;
const TICK_MS: u32 = 16;
/// The plate stands this far inside the target, DIPs.
const INSET: f32 = 8.0;
const RADIUS: f32 = 16.0;

/// What to show while a drag goes on: the target, once it has been the same for [`DWELL_MS`].
#[derive(Default)]
pub struct Dwell {
    target: Option<Target>,
    since: u64,
}

impl Dwell {
    /// `target` is what a drop would do at `now`. Another target (the other edge, another monitor) starts the wait again; none
    /// shows nothing at once.
    pub fn step(&mut self, target: Option<Target>, now: u64) -> Option<Target> {
        if target != self.target {
            self.target = target;
            self.since = now;
        }
        self.target.filter(|_| now.saturating_sub(self.since) >= DWELL_MS)
    }
}

/// `color-mix(in srgb, accent 46%, rgba(10,12,18,.35))`: CSS mixes premultiplied, so the result is 64.9 % opaque.
fn fill(accent: Rgba) -> Rgba {
    let (ka, kd) = (0.46, 0.54 * 0.35);
    let a = ka + kd;
    let ch = |acc: f32, dark: f32| (ka * acc + kd * dark / 255.0) / a;
    Rgba::new(ch(accent.r, 10.0), ch(accent.g, 12.0), ch(accent.b, 18.0), a)
}

/// Paints the plate for a target of `w` × `h` device pixels on a monitor of `dpi`.
pub fn paint(g: &mut Gfx, surf: &mut Surface, (w, h): (i32, i32), dpi: u32) {
    let s = dpi.max(96) as f32 / 96.0;
    g.set_scale(s);
    let accent = Rgba::colorref(pal().accent);
    let r = Rect::new(INSET, INSET, w as f32 / s - 2.0 * INSET, h as f32 / s - 2.0 * INSET);
    let _ = g.paint(surf, w, h, |c: &mut Canvas<'_>| {
        c.ring(r.inset(-1.0), RADIUS + 1.0, 1.0, Rgba::css(0, 0, 0, 0.35));
        c.fill(r, RADIUS, fill(accent));
        c.ring(r, RADIUS, 2.0, Rgba::new((accent.r + 1.0) / 2.0, (accent.g + 1.0) / 2.0, (accent.b + 1.0) / 2.0, 1.0));
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// the window

struct Host {
    gfx: Gfx,
    surf: Surface,
    wnd: HWND,
    /// The window that is dragged and when its drag began.
    drag: Option<(HWND, u64)>,
    dwell: Dwell,
    shown: Option<Target>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    HOST.with(|h| h.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

/// Creates the plate's window: click-through, never active, not in Alt+Tab.
pub fn init(hi: HINSTANCE, scale: f32) -> bool {
    let Ok(mut gfx) = Gfx::new(scale) else { return false };
    gfx.set_layout_budget(super::SMALL_LAYOUTS);
    let name: Vec<u16> = "topbar_snap_hint\0".encode_utf16().collect();
    super::panel::register_class(hi, &name, Some(proc), false);
    // SAFETY: window creation with a live, NUL-terminated class name.
    let wnd = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | super::gfx::window_ex_through(), name.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hi, std::ptr::null())
    };
    if wnd.is_null() {
        return false;
    }
    super::gfx::through(super::panel::whwnd(wnd));
    HOST.set(Some(Host { gfx, surf: Surface::composed(), wnd, drag: None, dwell: Dwell::default(), shown: None }));
    true
}

/// A window began to be moved or resized (EVENT_SYSTEM_MOVESIZESTART): the hint watches it until the drag ends.
pub fn drag_started(w: HWND) {
    if !crate::snap::drag_snap() {
        return; // no snap, no hint (the magnet alone shows nothing)
    }
    with(|h| {
        h.drag = Some((w, super::anim::now_ms()));
        h.dwell = Dwell::default();
        // SAFETY: a timer on our own window.
        unsafe { SetTimer(h.wnd, 1, TICK_MS, None) };
    });
}

/// The drag ended (the button came up, Esc): nothing is left on the screen, before the window is put in its place.
pub fn drag_ended() {
    with(Host::stop);
}

/// The dragged window is still there and still inside its move loop.
unsafe fn dragging(w: HWND) -> bool {
    if IsWindow(w) == 0 || IsWindowVisible(w) == 0 || IsHungAppWindow(w) != 0 {
        return false;
    }
    let mut gui: GUITHREADINFO = zeroed();
    gui.cbSize = size_of::<GUITHREADINFO>() as u32;
    GetGUIThreadInfo(GetWindowThreadProcessId(w, std::ptr::null_mut()), &mut gui) != 0 && gui.flags & GUI_INMOVESIZE != 0
}

impl Host {
    fn stop(&mut self) {
        self.drag = None;
        self.dwell = Dwell::default();
        // SAFETY: our own window and its timer.
        unsafe { KillTimer(self.wnd, 1) };
        self.hide();
    }

    fn hide(&mut self) {
        if self.shown.take().is_some() {
            // SAFETY: hiding our own window.
            unsafe { ShowWindow(self.wnd, SW_HIDE) };
            self.surf.free(); // a plate is as large as the screen: its picture is not kept between drags
        }
    }

    fn tick(&mut self) {
        let Some((w, began)) = self.drag else { return self.stop() };
        let now = super::anim::now_ms();
        // SAFETY: plain queries of a window that may be gone (each of them answers for a dead handle).
        if now.saturating_sub(began) > CAP_MS || !unsafe { dragging(w) } {
            return self.stop();
        }
        // SAFETY: as above; the same question the drop asks.
        let show = self.dwell.step(unsafe { crate::snap::snap_target(w) }, now);
        if show == self.shown {
            return; // the same plate: nothing to draw
        }
        let Some(t) = show else { return self.hide() };
        let [l, top, r, b] = t.rect;
        paint(&mut self.gfx, &mut self.surf, (r - l, b - top), t.dpi);
        let _ = self.surf.present(super::panel::whwnd(self.wnd), l, top, 255);
        super::gfx::commit();
        // SAFETY: our own window goes right under the dragged one, without the focus.
        unsafe { SetWindowPos(self.wnd, w, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        self.shown = Some(t);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TIMER && wp == 1 {
        with(Host::tick);
        return 0;
    }
    // SAFETY: the default procedure of our own window.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snap::Edge;

    const LEFT: Target = Target { edge: Edge::Left, rect: [0, 0, 960, 1040], dpi: 96 };
    const TOP: Target = Target { edge: Edge::Top, rect: [0, 0, 1920, 1040], dpi: 96 };

    #[test]
    fn the_plate_waits_150_ms_and_goes_at_once() {
        let mut d = Dwell::default();
        assert_eq!(d.step(Some(LEFT), 1000), None, "the pointer has only just reached the edge");
        assert_eq!(d.step(Some(LEFT), 1149), None);
        assert_eq!(d.step(Some(LEFT), 1150), Some(LEFT));
        assert_eq!(d.step(None, 1160), None, "off the edge: gone in the same tick");
        assert_eq!(d.step(Some(LEFT), 1170), None, "back on it: the wait starts again");
        assert_eq!(d.step(Some(LEFT), 1320), Some(LEFT));
    }

    #[test]
    fn another_target_or_monitor_starts_the_wait_again() {
        let mut d = Dwell::default();
        d.step(Some(LEFT), 0);
        assert_eq!(d.step(Some(LEFT), 200), Some(LEFT));
        assert_eq!(d.step(Some(TOP), 210), None, "into the corner: the old plate is gone, the new one waits");
        assert_eq!(d.step(Some(TOP), 360), Some(TOP));
        let other = Target { rect: [1920, 0, 2460, 1880], dpi: 144, ..LEFT };
        assert_eq!(d.step(Some(other), 370), None, "the left edge of the next monitor is another target");
        assert_eq!(d.step(Some(other), 520), Some(other));
    }

    #[test]
    fn the_fill_is_the_boards_colour_mix() {
        // color-mix(in srgb, #60a5fa 46%, rgba(10,12,18,.35)) = rgba(71, 120, 182, .649)
        let f = fill(Rgba::hex(0x60a5fa));
        let b = |v: f32| (v * 255.0).round() as i32;
        assert!((f.a - 0.649).abs() < 0.001);
        assert_eq!((b(f.r), b(f.g), b(f.b)), (71, 120, 182));
    }
}
