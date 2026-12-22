//! The windows of the pictures pinned on top: each shows one picture, is dragged, resized by its edges and with the wheel, and goes
//! with a right click, a double click, its x or Esc. One copy of the pixels is kept in memory for as long as it is up; the renderer's
//! own copy only while the pointer is on it.
use super::*;
use crate::ui::anim::{self, EASE, Transition};
use model::{Grip, Pinned};
use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW;

/// The window class of the pinned pictures; that of their shadows starts with it.
pub(super) const CLASS: &str = "topbar_snip_pin";
const SHADE_CLASS: &str = "topbar_snip_pin_shade";
/// `0 16px 40px`: how far the shadow reaches, DIPs.
const SHADE_ROOM: f32 = 80.0;
/// A picture of more pixels than this has no shadow: it covers most of a screen, and the shadow would be another picture of its size.
const SHADE_MOST: i64 = 1920 * 1200;

pub(super) struct PinWin {
    view: View,
    shade: Option<View>,
    pin: Pinned,
    /// The picture as it was taken: `pin`'s own size.
    px: Vec<u32>,
    natural: (i32, i32),
    hover: Transition,
    close_hot: bool,
    /// What it is held by, where the pointer took it and where it was then.
    held: Option<(Grip, (i32, i32), IRect)>,
    clicked: (u64, (i32, i32)),
    /// What the window shows has to be painted again, or only put in its place.
    dirty: bool,
    moved: bool,
}

impl PinWin {
    pub(super) unsafe fn new(px: Vec<u32>, at: IRect, mon: Mon) -> Option<Self> {
        let view = View::new(mon, 0, CLASS, 0, true)?;
        SetWindowTextW(view.hwnd, wide(model::pinned_title()).as_ptr());
        Some(Self { view, shade: None, pin: Pinned::new(at, mon), px, natural: (at.w(), at.h()), hover: Transition::new(0.0), close_hot: false, held: None, clicked: (0, (0, 0)), dirty: true, moved: true })
    }

    pub(super) fn busy(&self, t: u64) -> bool {
        self.hover.running(t) || self.dirty || self.moved
    }

    /// Paints what changed and puts the windows where the picture is; true while something moves.
    pub(super) fn frame(&mut self, t: u64) -> bool {
        let fading = self.hover.running(t);
        if !self.dirty && !self.moved && !fading {
            return false;
        }
        let k = self.pin.mon.scale;
        let room = (model::PIN_ROOM * k).round() as i32;
        let win = self.pin.at.grown(room);
        if self.dirty || fading || !self.view.surf.is_current() {
            let (hover, hot, pin) = (self.hover.value(t), f32::from(self.close_hot), self.pin);
            let (px, (w, h), pic) = (&self.px, self.natural, &mut self.view.pic);
            let painted = self.view.gfx.paint(&mut self.view.surf, win.w(), win.h(), |c| {
                if pic.as_ref().is_none_or(|p| !c.is_current(p)) {
                    *pic = c.pixels(px, w, h);
                }
                model::paint_pinned(c, &pin, pic.as_ref(), hover, hot);
            });
            self.dirty = painted.is_err(); // a device that was just lost: once more on the new one
            self.shadow(k);
        }
        self.moved = false;
        if let Some(s) = &self.shade {
            let room = (SHADE_ROOM * k).round() as i32;
            let _ = s.surf.present(ui::panel::whwnd(s.hwnd), self.pin.at.l - room, self.pin.at.t - room, 255);
        }
        let _ = self.view.surf.present(ui::panel::whwnd(self.view.hwnd), win.l, win.t, 255);
        gfx::commit();
        if !self.view.shown {
            self.view.shown = true;
            // SAFETY: showing our own windows without activating them, the shadow under the picture.
            unsafe {
                if let Some(s) = &self.shade {
                    show(s.hwnd, false);
                }
                show(self.view.hwnd, false);
            }
        }
        let moves = self.hover.running(t) || self.dirty;
        if !moves && self.hover.target() < 0.5 {
            self.view.pic = None; // at rest the surface is enough
        }
        moves
    }

    /// The shadow in a window of its own under the picture's, which lets the mouse through.
    fn shadow(&mut self, k: f32) {
        let (w, h) = (self.pin.at.w(), self.pin.at.h());
        if i64::from(w) * i64::from(h) > SHADE_MOST {
            self.shade = None;
            return;
        }
        let room = (SHADE_ROOM * k).round() as i32;
        let size = (w + 2 * room, h + 2 * room);
        if self.shade.as_ref().is_some_and(|s| s.surf.size() == size && s.surf.is_current()) {
            return;
        }
        if self.shade.is_none() {
            self.shade = View::new(self.pin.mon, 0, SHADE_CLASS, WS_EX_NOACTIVATE, false);
            if self.view.shown
                && let Some(s) = &self.shade
            {
                // SAFETY: our own windows: the shadow comes up again under a picture that is on the screen already.
                unsafe {
                    show(s.hwnd, false);
                    show(self.view.hwnd, false);
                }
            }
        }
        if let Some(s) = &mut self.shade {
            let r = ui::gfx::Rect::new(room as f32 / k, room as f32 / k, w as f32 / k, h as f32 / k);
            let _ = s.gfx.paint(&mut s.surf, size.0, size.1, |c| c.outside(r, 4.0, |c| c.shadow(r, 4.0, 16.0, 40.0, ui::gfx::Rgba::new(0.0, 0.0, 0.0, 0.45))));
        }
    }

    fn over_close(&mut self, p: (i32, i32)) -> bool {
        let k = self.pin.mon.scale;
        let g = &mut self.view.gfx;
        let (_, close) = self.pin.chip(&mut |s, f| g.measure(s, f));
        close.contains((p.0 - self.pin.at.l) as f32 / k, (p.1 - self.pin.at.t) as f32 / k)
    }

    fn point(&mut self, on: bool, t: u64) {
        let (d, _) = anim::timing(i18n::style::anim(), 140, 0);
        self.dirty |= self.hover.set(f32::from(on), t, d, 0, EASE);
    }

    fn moved_to(&mut self, p: (i32, i32), t: u64) {
        self.point(true, t);
        let hot = self.held.is_none() && self.over_close(p);
        self.dirty |= std::mem::replace(&mut self.close_hot, hot) != hot;
        if let Some((grip, from, orig)) = self.held {
            let was = self.pin.at;
            self.pin.drag(orig, grip, (p.0 - from.0, p.1 - from.1));
            self.moved |= was != self.pin.at;
            self.dirty |= (was.w(), was.h()) != (self.pin.at.w(), self.pin.at.h());
        }
    }

    /// The button went down: true when the picture is to go (its x, or the second click of a double one).
    fn pressed(&mut self, p: (i32, i32), t: u64) -> bool {
        let (at, last) = std::mem::replace(&mut self.clicked, (t, p));
        if self.over_close(p) || (t.saturating_sub(at) < 500 && (p.0 - last.0).abs() < 5 && (p.1 - last.1).abs() < 5) {
            return true;
        }
        self.held = self.pin.grip_at(p).map(|g| (g, p, self.pin.at));
        false
    }

    /// Let go: it may be on a monitor of another scale now, and its ring and chip are that one's.
    fn released(&mut self) {
        self.held = None;
        // SAFETY: a plain query of the monitors.
        let mons = unsafe { monitors() };
        let at = self.pin.at;
        if let Some(m) = mons.get(model::mon_at(&mons, ((at.l + at.r) / 2, (at.t + at.b) / 2))).filter(|m| **m != self.pin.mon) {
            self.pin.mon = *m;
            self.view.gfx.set_scale(m.scale);
            if let Some(s) = &mut self.shade {
                s.gfx.set_scale(m.scale);
            }
            self.view.pic = None; // its size in DIPs is the scale's
            self.dirty = true;
        }
    }

    /// The keyboard while the window has it: the arrows move the picture (with Shift by one pixel), + and - resize it.
    fn key(&mut self, vk: u32, fine: bool) {
        let step = if fine { 1 } else { (10.0 * self.pin.mon.scale) as i32 };
        let at = self.pin.at;
        match vk {
            0x25 => self.pin.drag(at, Grip::Move, (-step, 0)),
            0x26 => self.pin.drag(at, Grip::Move, (0, -step)),
            0x27 => self.pin.drag(at, Grip::Move, (step, 0)),
            0x28 => self.pin.drag(at, Grip::Move, (0, step)),
            0xBB | 0x6B => self.zoomed(1.0, (at.l, at.t)),
            0xBD | 0x6D => self.zoomed(-1.0, (at.l, at.t)),
            _ => return,
        }
        self.moved = true;
    }

    pub(super) fn zoomed(&mut self, notches: f32, p: (i32, i32)) {
        self.pin.wheel(notches, p);
        (self.dirty, self.moved) = (true, true);
    }
}

impl Host {
    /// Runs `f` on the pinned picture of `hwnd`; true from it takes the picture away.
    unsafe fn with_pin(&mut self, hwnd: HWND, f: impl FnOnce(&mut PinWin, u64) -> bool) {
        let Some(i) = self.pins.iter().position(|p| p.view.hwnd == hwnd) else { return };
        if f(&mut self.pins[i], now()) {
            self.pins.remove(i);
            gfx::trim();
        } else {
            self.request();
        }
    }
}

pub(super) unsafe extern "system" fn pin_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_SETCURSOR => {
            let p = cursor_pos();
            let c = with(|h| {
                let pin = h.pins.iter_mut().find(|x| x.view.hwnd == hwnd)?;
                let grip = pin.held.map(|h| h.0).or_else(|| pin.pin.grip_at(p));
                Some(if pin.held.is_none() && pin.over_close(p) { IDC_ARROW } else { grip_cursor(grip?) })
            });
            SetCursor(LoadCursorW(null_mut(), c.flatten().unwrap_or(IDC_ARROW)));
            return 1;
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let p = cursor_pos();
            with(|h| h.with_pin(hwnd, |x, t| {
                x.moved_to(p, t);
                false
            }));
        }
        0x02A3 => _ = with(|h| h.with_pin(hwnd, |x, t| { // WM_MOUSELEAVE
            x.point(x.held.is_some(), t);
            false
        })),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            let p = cursor_pos();
            with(|h| h.with_pin(hwnd, |x, t| x.pressed(p, t)));
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with(|h| h.with_pin(hwnd, |x, _| {
                x.released();
                false
            }));
        }
        WM_RBUTTONUP => _ = with(|h| h.with_pin(hwnd, |_, _| true)),
        0x020A => { // WM_MOUSEWHEEL
            let p = cursor_pos();
            with(|h| h.with_pin(hwnd, |x, _| {
                x.zoomed(f32::from((wp >> 16) as i16) / 120.0, p);
                false
            }));
        }
        WM_KEYDOWN => {
            let fine = GetKeyState(i32::from(VK_SHIFT)) < 0;
            with(|h| h.with_pin(hwnd, |x, _| {
                x.key(wp as u32, fine);
                wp as u32 == u32::from(VK_ESCAPE)
            }));
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}