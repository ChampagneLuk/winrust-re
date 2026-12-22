//! A device with a battery of its own (a mouse, a headset, a pad) as the bar, its card and the Bluetooth page of quick settings
//! show it: the icon of its kind, the little battery, and the card over the bar's button (`.bttip`) that lists them all. Reading
//! them is `crate::devbat`'s.

use super::anim::EASE;
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::panel::{Along, Button, Content, Cx, Entry, Frame, Id, Look, Origin, Place, Pose, Shadow};

/// What a device is, for its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Headphones,
    Speaker,
    Mouse,
    Keyboard,
    Pad,
    Other,
}

impl Kind {
    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Headphones => "M4 14v-2a8 8 0 0 1 16 0v2M4 14h3v6H5a1 1 0 0 1-1-1zM20 14h-3v6h2a1 1 0 0 0 1-1z",
            Self::Speaker => "M7 3h10a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM12 17.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 7h.01",
            Self::Mouse => "M12 3a6 6 0 0 1 6 6v6a6 6 0 0 1-12 0V9a6 6 0 0 1 6-6zM12 7v3",
            Self::Keyboard => "M4 7h16a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM7 10.5h.01M10.5 10.5h.01M14 10.5h.01M17 10.5h.01M8.5 13.8h7",
            Self::Pad => "M8 7h8a5 5 0 0 1 4.9 6l-.7 3.3a2.3 2.3 0 0 1-4 1L14.8 15.5H9.2L7.8 17.3a2.3 2.3 0 0 1-4-1L3.1 13A5 5 0 0 1 8 7zM8.5 9.8v3M7 11.3h3M15.3 10.3h.01M16.8 12.3h.01",
            Self::Other => "M7 7l10 10-5 4V3l5 4L7 17",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Dev {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub connected: bool,
    /// It plays or records sound, so Windows can be asked to connect it and to let it go (a mouse connects by itself).
    pub audio: bool,
    /// Percent; none for one that does not say.
    pub charge: Option<u8>,
}

impl Dev {
    /// 15 % and less, as for the PC's own battery.
    #[must_use]
    pub fn low(&self) -> bool {
        self.charge.is_some_and(|c| c <= 15)
    }
}

/// The colour of a low charge (`--dangerT`); the number beside it says the same to who does not see it.
pub const LOW: Rgba = Rgba::pair(0xff8a8f, 0xc8333a);
/// The width of [`gauge`] without its nub.
pub const GAUGE_W: f32 = 18.0;

/// The little battery (`.btbat`): 18 x 9 with its left edge at `x`, filled for `pct` (never under 8 %, which still shows).
pub fn gauge(c: &mut Canvas<'_>, x: f32, cy: f32, pct: u8, ink: Rgba) {
    let (ink, y) = (ink.fade(0.85), cy - 4.5);
    c.ring(Rect::new(x, y, GAUGE_W, 9.0), 3.0, 1.0, ink);
    c.fill(Rect::new(x + 2.5, y + 2.5, 13.0 * f32::from(pct.clamp(8, 100)) / 100.0, 4.0), 1.0, ink);
    c.fill(Rect::new(x + 18.5, y + 3.0, 1.5, 3.0), 0.75, ink);
}

const NAME: Font = Font::new(12.0, 400);
const ROW: f32 = 28.0;
const T1: Rgba = Rgba::css(236, 238, 244, 1.0);

/// The card over the bar's button: every device with its charge.
pub struct Card {
    read: fn() -> Vec<Dev>,
    devs: Vec<Dev>,
    gap: f32,
    open: fn(),
    w: f32,
}

impl Card {
    #[must_use]
    pub fn new(read: fn() -> Vec<Dev>, gap: f32, open: fn()) -> Self {
        Self { devs: read(), read, gap, open, w: 216.0 }
    }

    fn height(&self) -> f32 {
        16.0 + (ROW + 2.0) * self.devs.len().max(1) as f32 - 2.0
    }
}

impl Content for Card {
    fn id(&self) -> Id {
        Id::Preview
    }

    fn look(&self) -> Look {
        Look::glass(14.0, 0.97, Shadow { dy: 16.0, blur: 40.0, color: Rgba::css(0, 0, 0, 0.45) })
    }

    fn entry(&self) -> Entry {
        Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: 0.0, k: 1.0, clip: None }, dur: 140, ease: EASE, origin: Origin::Frac(0.5, 1.0) }
    }

    fn place(&self) -> Place {
        Place { along: Along::End(0.0), gap: self.gap }
    }

    fn size(&mut self, g: &mut Gfx) -> (f32, f32) {
        // the name has what the icon, the battery, the number and the gaps between them leave
        let name = self.devs.iter().map(|d| g.measure(&d.name, NAME)).fold(0.0, f32::max).ceil();
        self.w = (28.0 + 16.0 + 8.0 + name + 8.0 + GAUGE_W + 8.0 + 32.0).clamp(216.0, 340.0);
        (self.w, self.height())
    }

    fn resized(&mut self, g: &mut Gfx, _now: u64) -> Option<(f32, f32)> {
        let devs = (self.read)();
        if devs == self.devs {
            return None;
        }
        self.devs = devs;
        Some(self.size(g))
    }

    fn activates(&self) -> bool {
        false
    }

    /// (a reading may come in while it is up)
    fn pulse(&self) -> u32 {
        1000
    }

    fn draw(&mut self, c: &mut Canvas<'_>, _f: &mut Frame<'_>) {
        for (i, d) in self.devs.iter().enumerate() {
            let (y, ink) = (8.0 + (ROW + 2.0) * i as f32, if d.low() { LOW } else { T1 });
            let (r, pct) = (Rect::new(14.0, y, self.w - 28.0, ROW), d.charge.unwrap_or(0));
            c.icon(d.kind.icon(), (r.x + 8.0, r.cy()), 16.0, 1.8, ink, 0.0);
            let end = r.x + r.w - 32.0 - 8.0 - GAUGE_W;
            c.text_fit(&d.name, Rect::new(r.x + 24.0, r.y, end - 8.0 - r.x - 24.0, r.h), NAME, ink, Align::Start);
            gauge(c, end, r.cy(), pct, ink);
            c.text(&format!("{pct}%"), r, NAME.tabular(), ink, Align::End);
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        (x >= 0.0 && y >= 0.0 && x < self.w && y < self.height()).then_some(0)
    }

    fn click(&mut self, _id: i32, b: Button, cx: &mut Cx) {
        // the card is part of its button
        if b == Button::Left {
            cx.close_then(self.open);
        }
    }
}

/// The mockup's devices for the pictures: a low mouse, a headset, and two that are not on Bluetooth.
#[must_use]
pub fn demo() -> Vec<Dev> {
    [("WH-1000XM5", Kind::Headphones, 80), ("MX Master 3S", Kind::Mouse, 12), ("DualSense", Kind::Pad, 45), ("Arctis Nova 7", Kind::Headphones, 60)]
        .map(|(name, kind, pct)| Dev { key: name.into(), name: name.into(), kind, connected: true, audio: kind == Kind::Headphones, charge: Some(pct) })
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_has_a_row_for_each_device_and_never_takes_the_focus() {
        // SAFETY: COM for WIC on the test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        let mut g = Gfx::new(1.0).unwrap();
        let mut card = Card::new(demo, 7.0, || {});
        assert_eq!(card.size(&mut g), (216.0, 16.0 + 4.0 * 28.0 + 3.0 * 2.0));
        assert!(!card.activates() && card.id() == Id::Preview && card.resized(&mut g, 0).is_none());
        let mut cx = Cx::default();
        card.click(0, Button::Left, &mut cx);
        assert!(cx.close && cx.then.is_some());
    }

    #[test]
    fn low_is_fifteen_percent_and_less_and_an_unknown_charge_is_not_low() {
        let d = |charge| Dev { charge, ..demo().remove(0) };
        assert_eq!([Some(0), Some(15), Some(16), None].map(|c| d(c).low()), [true, true, false, false]);
    }
}
