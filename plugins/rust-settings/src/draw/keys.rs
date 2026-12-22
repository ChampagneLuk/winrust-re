//! A line of the Shortcuts page: the caps of its combination, its buttons, and the look of the one that waits for a key.

use super::*;
use crate::keyspage::{self, Look};
use winrust_common::keys::Act;

const CAP: Font = Font::new(12.0, 500);
const CAP_GAP: f32 = 4.0;

fn cap_width(c: &mut Canvas<'_>, cap: &str) -> f32 {
    c.measure(cap, CAP).ceil() + 14.0
}

pub(super) fn caps_width(c: &mut Canvas<'_>, caps: &[String]) -> f32 {
    caps.iter().map(|k| cap_width(c, k)).sum::<f32>() + CAP_GAP * caps.len().saturating_sub(1) as f32
}

/// The keys as caps: amber when somebody else has them, faint when Windows does it now.
pub(super) fn paint_caps(c: &mut Canvas<'_>, caps: &[String], look: Look, x: f32, cy: f32) {
    c.faded(if look == Look::Dim { 0.5 } else { 1.0 }, |c| {
        let mut x = x;
        for k in caps {
            let r = Rect::new(x, cy - 12.0, cap_width(c, k), 24.0);
            if look == Look::Warn {
                c.fill(r, 6.0, AMBER.alpha(0.10));
                c.ring(r, 6.0, 1.0, AMBER.alpha(0.5));
                c.text(k, r, CAP, AMBER, Align::Center);
            } else {
                c.fill(r, 6.0, ink(0.07));
                c.ring(r, 6.0, 1.0, ink(0.08));
                c.fill(Rect::new(r.x + 5.0, r.y + r.h - 1.0, r.w - 10.0, 1.0), 0.0, ink(0.12)); // the cap's lower edge
                c.text(k, r, CAP, T1, Align::Center);
            }
            x += r.w + CAP_GAP;
        }
    });
}

impl Settings {
    /// What stands at the right of the line of `act`.
    pub(super) fn key_items(&self, act: Act, look: Look, l: &Line) -> Vec<RItem> {
        let rec = self.rec.is_some_and(|(a, _)| a == act);
        let mut v = Vec::new();
        if !rec && !l.opts.is_empty() {
            v.push(RItem::Caps(l.opts.clone(), look));
        }
        if !rec && !l.val.is_empty() {
            v.push(RItem::Val(l.val.clone()));
        }
        let combo = l.cur.unwrap_or(0) as u32;
        let btns: Vec<RBtn> = self.key_buttons(act, l).into_iter().map(|b| RBtn { label: keyspage::button_label(b, combo).into(), kind: if b == keyspage::Do::Cancel { BKind::Primary } else { BKind::Quiet }, busy: false, dis: false }).collect();
        if !btns.is_empty() {
            v.push(RItem::Btns(btns));
        }
        v
    }

    /// What the line of `act` says instead of the model's text: that it waits, or why it did not take what was pressed.
    pub(super) fn key_sub(&self, act: Act) -> Option<(String, Tone)> {
        if let Some((_, e)) = self.rec_err.as_ref().filter(|(a, _)| *a == act) {
            return Some((e.clone(), Tone::Warn));
        }
        self.rec.filter(|(a, _)| *a == act).map(|_| (keyspage::press_text().into(), Tone::Accent))
    }

    /// Under the line that waits: the accent's tint and a bar at its left that breathes; amber and still once something was refused.
    pub(super) fn paint_key_row(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, act: Act, r: Rect) {
        if self.rec.is_none_or(|(a, _)| a != act) {
            return;
        }
        if self.rec_err.is_some() {
            c.fill(r, 0.0, AMBER.alpha(0.08));
            return;
        }
        c.fill(r, 0.0, acc_at(0.08));
        let k = 0.5 + 0.5 * ((f.now % 1200) as f32 / 1200.0 * std::f32::consts::TAU).cos();
        c.fill(Rect::new(r.x, r.y, 3.0, r.h), 0.0, acc_at(k));
        f.due(f.now + 33);
    }
}
