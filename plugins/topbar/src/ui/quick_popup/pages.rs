//! The VPN's own row under the tiles (`.qvpn`), and two pages the first one leads to: the night light's strength (`.nls`) and
//! the volume mixer (`.mxr`), each under the Bluetooth page's head: back, the title with a line under it, a switch.
use super::*;
use windows::Win32::UI::WindowsAndMessaging::HICON;

/// The VPN this machine can switch.
pub struct Vpn {
    pub name: String,
    pub status: String,
    pub state: VpnState,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VpnState {
    Off,
    Busy,
    On,
    /// The last attempt did not connect.
    Failed,
}

/// The night light of WinRust Settings: on or off, and which of its strengths it has (0 the weakest) or comes back to.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Night {
    pub on: bool,
    pub step: usize,
}

/// How many strengths there are.
pub const NIGHT_N: usize = 5;

/// A program with a sound of its own.
#[derive(Clone)]
pub struct MixApp {
    /// What the host knows it by.
    pub key: String,
    pub name: String,
    pub icon: HICON,
    /// Percent.
    pub vol: i32,
    pub muted: bool,
}

pub(super) const VPN_H: f32 = 52.0;
const HEAD: f32 = 40.0;
const TOP: f32 = PAD + HEAD + GAP;
const MIX_ROW: f32 = 48.0;
/// The list of programs scrolls from here on, as the Bluetooth devices do.
const MIX_VIEW: f32 = 456.0;
const NIGHT_CARD: f32 = 100.0;
const NOTHING: f32 = 36.0 + 18.2 + 40.0;
const BACK_ICON: &str = "M15 6l-6 6 6 6";
const VPN: &str = "M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6zM9.5 11.5V10a2.5 2.5 0 0 1 5 0v1.5M8.5 11.5h7v4h-7z";
/// "Could not connect" (`color-mix(in oklab, #d9962a 78%, var(--t1))`).
const WARN: Rgba = Rgba::pair(0xdfaa5b, 0xab7a2a);
const SUB: Font = Font::new(12.0, 400);

/// The strength as the page and the tile say it: the steps are a fifth of the way each.
#[must_use]
pub fn percent(step: usize) -> i32 {
    (100 * (step + 1) / NIGHT_N) as i32
}

impl QuickPanel {
    fn page_back() -> Rect {
        Rect::new(PAD, PAD + HEAD / 2.0 - 18.0, 36.0, 36.0)
    }

    fn page_switch() -> Rect {
        Rect::new(PAD + INNER - 6.0 - 36.0, PAD + HEAD / 2.0 - 10.0, 36.0, 20.0)
    }

    fn page_head(c: &mut Canvas<'_>, f: &mut Frame<'_>, title: &str, sub: &str, switch: Option<bool>) {
        let r = Self::page_back();
        c.fill(r, 10.0, Rgba::white(0.1 * f.hover(BACK, 160, EASE)));
        c.icon(BACK_ICON, (r.cx(), r.cy()), 16.0, 2.2, INK, 0.0);
        let (x, w) = (PAD + 36.0 + 8.0, INNER - 44.0 - if switch.is_some() { 50.0 } else { 0.0 });
        c.text_fit(title, Rect::new(x, PAD + 2.5, w, 17.0), Font::new(14.0, 600), INK, Align::Start);
        c.text_fit(sub, Rect::new(x, PAD + 21.5, w, 16.2), SUB, DIM2, Align::Start);
        if let Some(on) = switch {
            let accent = Rgba::colorref(pal().accent);
            let sw = Self::page_switch();
            let (t, knob) = (f.tween(SWITCH, 1, f32::from(on), 200, EASE), f.tween(SWITCH, 2, f32::from(on), 200, SPRING));
            c.fill(sw, 10.0, Rgba::white(0.16).mix(accent.accent_fill(), t));
            c.circle(sw.x + 10.0 + 16.0 * knob, sw.cy(), 8.0, Rgba::pure_white(1.0).mix(ON_ACCENT, t));
        }
    }

    // ---- the VPN's row ----

    pub(super) fn draw_vpn(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, accent: Rgba) {
        let Some(v) = self.st.vpn.as_ref().filter(|_| r.h > 1.0) else { return };
        let on = f.tween(VPN_ROW, 1, f32::from(v.state == VpnState::On), 200, EASE);
        let hot = f.hover(VPN_ROW, 250, EASE);
        c.faded(r.h / VPN_H, |c| {
            c.clipped(r, |c| {
                let r = Rect::new(r.x, r.y, r.w, VPN_H);
                c.fill(r, 16.0, Rgba::white(0.07 + 0.025 * hot).mix(accent.accent_fill(), on));
                let ink = INK.mix(ON_ACCENT, on);
                let on_chip = if style::light() { Rgba::pure_white(0.2) } else { Rgba::css(11, 18, 32, 0.14) };
                let chip = (r.x + 11.0 + 16.0, r.cy());
                c.circle(chip.0, chip.1, 16.0, Rgba::white(0.09).mix(on_chip, on));
                c.icon(VPN, chip, 17.0, 1.9, ink, 0.0);
                let busy = v.state == VpnState::Busy;
                let w = r.w - 55.0 - 14.0 - if busy { 26.0 } else { 0.0 };
                c.text_fit(&v.name, Rect::new(r.x + 55.0, r.cy() - 15.5, w, 15.6), Font::new(13.0, 600), ink, Align::Start);
                c.text_fit(&v.status, Rect::new(r.x + 55.0, r.cy() + 1.1, w, 14.4), SUB.tabular(), if v.state == VpnState::Failed { WARN } else { ink.fade(0.82) }, Align::Start);
                if busy {
                    let at = (r.x + r.w - 14.0 - 7.0, r.cy());
                    c.ring(Rect::new(at.0 - 7.0, at.1 - 7.0, 14.0, 14.0), 7.0, 2.0, Rgba::white(0.18));
                    c.arc(at, 7.0, -90.0 + (f.now % 800) as f32 / 800.0 * 360.0, 90.0, 2.0, INK);
                }
            });
        });
    }

    // ---- the night light's strength ----

    fn night_track() -> Rect {
        Rect::new(PAD + 12.0, TOP + 12.0 + 16.0 + 12.0, INNER - 24.0, 28.0)
    }

    pub(super) fn night_height() -> f32 {
        TOP + NIGHT_CARD + PAD
    }

    pub(super) fn draw_night(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let n = self.night;
        // it is switched by hand: no hours are kept for it
        let sub = if n.on { t!("Пока не выключите", "Until you turn it off", ja: "オフにするまで", pt: "Até você desligar", zh: "直到您关闭") } else { t!("Выключен", "Off", ja: "オフ", pt: "Desligada", zh: "已关闭") };
        Self::page_head(c, f, label(7), sub, Some(n.on));
        let card = Rect::new(PAD, TOP, INNER, NIGHT_CARD);
        c.fill(card, 14.0, Rgba::white(0.06));
        let row = Rect::new(card.x + 12.0, card.y + 12.0, card.w - 24.0, 16.0);
        c.text(t!("Сила", "Strength", ja: "強さ", pt: "Intensidade", zh: "强度"), row, Font::new(13.0, 500), INK, Align::Start);
        c.text(&format!("{}%", percent(n.step)), row, Font::new(13.0, 500).tabular(), DIM, Align::End);
        let t = Self::night_track();
        // `.nls`: from cool to warm, the same in both styles
        c.gradient_angle(t, 14.0, 90.0, &[(0.0, Rgba::hex(0xdfe8f5)), (0.45, Rgba::hex(0xffe3b8)), (1.0, Rgba::hex(0xffb35c))]);
        c.ring(t, 14.0, 1.0, Rgba::new(0.0, 0.0, 0.0, 0.12));
        let v = f.tween(NIGHT_V, 1, percent(n.step) as f32 / 100.0, 160, EASE_OUT);
        let grow = 1.0 + 0.08 * f.hover(NIGHT_V, 250, SPRING);
        let knob = Rect::new(t.x + (t.w - 24.0) * v, t.y + 2.0, 24.0, 24.0);
        c.transformed(knob.cx(), knob.cy(), grow, 0.0, 0.0, |c| {
            c.shadow(knob, 12.0, 1.0, 4.0, Rgba::new(0.0, 0.0, 0.0, 0.4));
            c.circle(knob.cx(), knob.cy(), 12.0, Rgba::pure_white(1.0));
            c.ring(knob, 12.0, 0.5, Rgba::new(0.0, 0.0, 0.0, 0.2));
        });
        let ends = Rect::new(t.x, t.y + 28.0 + 6.0, t.w, 14.0);
        c.text(t!("Холоднее", "Cooler", ja: "寒色", pt: "Mais fria", zh: "更冷"), ends, Font::new(11.5, 400), DIM2, Align::Start);
        c.text(t!("Теплее", "Warmer", ja: "暖色", pt: "Mais quente", zh: "更暖"), ends, Font::new(11.5, 400), DIM2, Align::End);
    }

    pub(super) fn hit_night(x: f32, y: f32) -> Option<i32> {
        let t = Self::night_track();
        [(Self::page_back(), BACK), (Self::page_switch().inset(-8.0), SWITCH), (Rect::new(t.x, t.y - 6.0, t.w, t.h + 12.0), NIGHT_V)].into_iter().find(|(r, _)| r.contains(x, y)).map(|(_, id)| id)
    }

    /// The knob is at `x`: the nearest strength. The screen follows when it is let go.
    pub(super) fn night_drag(&mut self, x: f32) {
        let t = Self::night_track();
        let v = ((x - t.x - 12.0) / (t.w - 24.0)).clamp(0.0, 1.0);
        self.night.step = ((v * NIGHT_N as f32).round() as usize).clamp(1, NIGHT_N) - 1;
    }

    /// One strength up or down (the wheel, the arrows), at once.
    pub(super) fn night_by(&mut self, up: bool) {
        let to = if up { (self.night.step + 1).min(NIGHT_N - 1) } else { self.night.step.saturating_sub(1) };
        if to != self.night.step || !self.night.on {
            self.night.step = to;
            self.night_apply();
        }
    }

    /// A strength that was chosen is meant to be seen: it switches the light on.
    pub(super) fn night_apply(&mut self) {
        self.night.on = true;
        self.host.night_set(Some(self.night.step));
    }

    // ---- the volume mixer ----

    fn mix_view(&self) -> (Rect, f32) {
        let all = MIX_ROW * self.mix.len() as f32;
        let h = all.min(MIX_VIEW);
        (Rect::new(PAD, TOP, INNER, h), all - h)
    }

    pub(super) fn mix_height(&self) -> f32 {
        TOP + if self.mix.is_empty() { NOTHING } else { self.mix_view().0.h } + PAD
    }

    /// Row `i` where it is seen now.
    fn mix_row(&self, i: usize) -> Rect {
        Rect::new(PAD, TOP + MIX_ROW * i as f32 - self.bt_scroll.get(), INNER, MIX_ROW)
    }

    fn mix_icon(r: Rect) -> Rect {
        Rect::new(r.x + 12.0, r.cy() - 18.0, 36.0, 36.0)
    }

    /// The slider of a row: 4 high, its knob 14.
    fn mix_track(r: Rect) -> Rect {
        Rect::new(r.x + 60.0, r.cy() + 9.0, r.w - 60.0 - 68.0, 4.0)
    }

    pub(super) fn draw_mix(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        Self::page_head(c, f, mixer_name(), t!("Каждая программа отдельно", "Each app on its own", ja: "アプリごとに調整", pt: "Cada app separadamente", zh: "分别调节每个应用"), None);
        if self.mix.is_empty() {
            let card = Rect::new(PAD, TOP, INNER, NOTHING);
            c.fill(card, 14.0, Rgba::white(0.04));
            c.text(t!("Сейчас ничего не звучит", "Nothing is making sound right now", ja: "音を出しているアプリはありません", pt: "Nada está emitindo som agora", zh: "目前没有应用发出声音"), Rect::new(card.x, card.y + 36.0, card.w, 18.2), Font::new(13.0, 400), DIM, Align::Center);
            return;
        }
        let accent = Rgba::colorref(pal().accent);
        let (view, over) = self.mix_view();
        self.bt_scroll.set(self.bt_scroll.get().clamp(0.0, over));
        c.fill(view, 14.0, Rgba::white(0.06));
        c.clipped(view, |c| {
            for (i, a) in self.mix.iter().enumerate() {
                let r = self.mix_row(i);
                if r.y > view.y + view.h || r.y + r.h < view.y {
                    continue;
                }
                if i > 0 {
                    c.fill(Rect::new(r.x, r.y - 1.0, r.w, 1.0), 0.0, Rgba::white(0.06));
                }
                let (mute, vol) = (MIX_MUTE + i as i32, MIX_VOL + i as i32);
                let b = Self::mix_icon(r);
                c.fill(b, 10.0, Rgba::white(0.08 * f.hover(mute, 140, EASE)));
                let off = f.tween(mute, 1, f32::from(a.muted), 200, EASE);
                c.hicon(a.icon, Rect::new(b.cx() - 13.0, b.cy() - 13.0, 26.0, 26.0), 1.0 - 0.6 * off);
                if a.muted {
                    // `.mxi .x`: a cross at the icon's corner, in a ring of the panel's colour
                    let x = Rect::new(b.x + b.w - 16.0, b.y + b.h - 16.0, 16.0, 16.0);
                    c.circle(x.cx(), x.cy(), 10.0, Rgba::pair(0x1b1c22, 0xeeeff1));
                    c.circle(x.cx(), x.cy(), 8.0, Rgba::hex(0x5b6070));
                    c.icon("M7 7l10 10M17 7L7 17", (x.cx(), x.cy()), 9.0, 2.8, Rgba::pure_white(1.0), 0.0);
                }
                let t = Self::mix_track(r);
                c.text_fit(&a.name, Rect::new(t.x, r.cy() - 17.0, t.w, 16.0), Font::new(13.0, 500), INK, Align::Start);
                let v = draw::slid(f, vol, if a.muted { 0.0 } else { a.vol as f32 / 100.0 }, self.grip);
                c.fill(t, 2.0, Rgba::white(0.14));
                c.fill(Rect::new(t.x, t.y, t.w * v, t.h), 2.0, accent.accent_fill());
                let knob = Rect::new(t.x + t.w * v - 7.0, t.cy() - 7.0, 14.0, 14.0);
                let grow = 1.0 + 0.12 * f.hover(vol, 250, SPRING);
                c.transformed(knob.cx(), knob.cy(), grow, 0.0, 0.0, |c| {
                    c.shadow(knob, 7.0, 1.0, 3.0, Rgba::new(0.0, 0.0, 0.0, 0.4));
                    c.circle(knob.cx(), knob.cy(), 7.0, Rgba::pure_white(1.0));
                });
                let num = if a.muted { t!("Без звука", "Muted", ja: "ミュート", pt: "Mudo", zh: "静音").to_string() } else { format!("{}%", a.vol) };
                c.text(&num, Rect::new(r.x + r.w - 12.0 - 60.0, r.y, 60.0, r.h), SUB.tabular(), DIM, Align::End);
            }
        });
        if over > 0.0 {
            let h = view.h * view.h / (view.h + over);
            c.fill(Rect::new(W - 6.0, view.y + (view.h - h) * self.bt_scroll.get() / over, 3.0, h), 1.5, Rgba::white(0.18));
        }
    }

    pub(super) fn hit_mix(&self, x: f32, y: f32) -> Option<i32> {
        if Self::page_back().contains(x, y) {
            return Some(BACK);
        }
        let view = self.mix_view().0;
        if !view.contains(x, y) {
            return None;
        }
        let i = ((y - view.y + self.bt_scroll.get()) / MIX_ROW) as usize;
        let r = self.mix_row(i);
        let t = Self::mix_track(r);
        if Self::mix_icon(r).contains(x, y) {
            Some(MIX_MUTE + i as i32)
        } else if Rect::new(t.x - 7.0, t.y - 12.0, t.w + 14.0, t.h + 24.0).contains(x, y) {
            Some(MIX_VOL + i as i32)
        } else {
            None
        }
    }

    pub(super) fn mix_wheel(&self, up: bool) {
        let over = self.mix_view().1;
        self.bt_scroll.set((self.bt_scroll.get() + if up { -MIX_ROW } else { MIX_ROW }).clamp(0.0, over));
    }

    /// The row of `id` comes into sight when the arrows get to it.
    pub(super) fn mix_show(&self, id: i32) {
        let i = if id >= MIX_VOL { id - MIX_VOL } else { id - MIX_MUTE };
        if i >= 0 {
            let (view, over) = self.mix_view();
            let y = MIX_ROW * i as f32;
            self.bt_scroll.set(self.bt_scroll.get().clamp((y + MIX_ROW - view.h).min(y), y).clamp(0.0, over));
        }
    }

    pub(super) fn mix_order(&self) -> Vec<i32> {
        std::iter::once(BACK).chain((0..self.mix.len() as i32).flat_map(|i| [MIX_MUTE + i, MIX_VOL + i])).collect()
    }

    /// Program `i` at `vol` percent; a level set by hand is heard.
    pub(super) fn mix_set(&mut self, i: usize, vol: i32) {
        if let Some(a) = self.mix.get_mut(i) {
            (a.vol, a.muted) = (vol.clamp(0, 100), false);
            self.host.mix_set(&a.key, a.vol);
        }
    }

    pub(super) fn mix_drag(&mut self, i: usize, x: f32) {
        let t = Self::mix_track(self.mix_row(i));
        if let Some(v) = self.gripped(MIX_VOL + i as i32, ((x - t.x) / t.w).clamp(0.0, 1.0)) {
            self.mix_set(i, v);
        }
    }

    /// The pointer holds slider `id` at `at` (0..1): the percent to set, `None` while it is the one set already. Setting it asks
    /// the sound service several things, too much for every move of the mouse.
    pub(super) fn gripped(&mut self, id: i32, at: f32) -> Option<i32> {
        let percent = |v: f32| (v * 100.0).round() as i32;
        let was = self.grip.replace((id, at));
        (was.is_none_or(|(i, v)| i != id || percent(v) != percent(at))).then_some(percent(at))
    }

    pub(super) fn mix_mute(&mut self, i: usize) {
        if let Some(a) = self.mix.get_mut(i) {
            a.muted = !a.muted;
            self.host.mix_mute(&a.key, a.muted);
        }
    }

    /// Left and right on a slider the arrow keys got to.
    pub(super) fn slider_key(&mut self, right: bool) -> bool {
        match (self.page, self.focus.get()) {
            (Page::Night, Some(NIGHT_V)) => self.night_by(right),
            (Page::Mix, Some(id)) if (MIX_VOL..MIX_VOL + LISTED).contains(&id) => {
                let i = (id - MIX_VOL) as usize;
                let Some(v) = self.mix.get(i).map(|a| a.vol) else { return false };
                self.mix_set(i, v + if right { 5 } else { -5 });
            }
            _ => return false,
        }
        true
    }
}

pub(super) fn mixer_name() -> &'static str {
    t!("Микшер громкости", "Volume mixer", ja: "音量ミキサー", pt: "Mixer de volume", zh: "音量合成器")
}
