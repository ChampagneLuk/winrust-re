//! The Bluetooth page (the mockup's `.btp`): back, the title with a note under it, refresh and the switch; the connected devices on
//! cards of their own, the paired ones and the ones on a cable or a dongle as rows; the way into Windows' settings. The panel is as
//! tall as the page needs, the list scrolls from 456 on.
use super::*;
use crate::ui::devs::{self, Dev};
use crate::ui::gfx::Xf;
use crate::ui::settings_panel::wrap;

const HEAD_X: f32 = PAD + 36.0 + 8.0;
const BIG: f32 = 60.0;
const ROW: f32 = 48.0;
const LABEL: f32 = 21.0;
const VIEW: f32 = 456.0;
/// How long a refresh is seen to go on.
const SCAN: u64 = 1500;
const REFRESH: &str = "M20 12a8 8 0 1 1-2.5-5.8M20 4v5h-5";
const BACK_ICON: &str = "M15 6l-6 6 6 6";
/// A failure under the title (`color-mix(in oklab, #d9962a 78%, var(--t1))`).
const WARN: Rgba = Rgba::pair(0xdfaa5b, 0xab7a2a);
const SUB: Font = Font::new(12.0, 400);
const TEXT: Font = Font::new(13.0, 400);
/// The busy line runs with `cubic-bezier(.4,0,.6,1)`.
const RUN: CubicBezier = CubicBezier::new(0.4, 0.0, 0.6, 1.0);

/// Everything the page shows.
#[derive(Default)]
pub struct Bt {
    pub on: bool,
    /// The devices have been read once.
    pub loaded: bool,
    /// The connected ones first.
    pub paired: Vec<Dev>,
    /// The ones with a charge that are not on Bluetooth.
    pub other: Vec<Dev>,
    /// The device that is being connected (true) or disconnected.
    pub busy: Option<(String, bool)>,
    /// A line under the title, and whether it says that something failed.
    pub note: Option<(String, bool)>,
}

/// The item under the pointer or the keys when a new list comes: a device's row is followed to where the device is now (or is
/// let go when it left), so that Enter never acts on the one that took its place.
pub(super) fn same_device(hover: Option<i32>, old: &[Dev], new: &[Dev]) -> Option<i32> {
    let Some(id) = hover.filter(|id| (BT_DEV..BT_DEV + LISTED).contains(id)) else { return hover };
    let key = &old.get((id - BT_DEV) as usize)?.key;
    new.iter().position(|d| d.key == *key).map(|i| BT_DEV + i as i32)
}

/// A block of the list, from the top of its content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Block {
    /// The card of a connected device: its place in `Bt::paired`.
    Big(usize),
    Label(bool),
    /// The card around `n` rows.
    Card(usize),
    /// A row of the paired (false) or the other (true) devices.
    Row(bool, usize),
}

impl QuickPanel {
    pub(super) fn bt_loading(&self) -> bool {
        self.bt.on && (!self.bt.loaded || self.scan.is_some())
    }

    /// The line under the title: the radio is off, the devices are being read, or what came of the last action.
    fn bt_sub(&self) -> Option<(&str, Rgba)> {
        if !self.bt.on {
            Some((t!("Выключен", "Turned off", ja: "オフ", pt: "Desativado", zh: "已关闭"), DIM2))
        } else if self.bt_loading() {
            Some((t!("Поиск устройств…", "Looking for devices…", ja: "デバイスを検索中…", pt: "Procurando dispositivos…", zh: "正在查找设备…"), DIM2))
        } else {
            self.bt.note.as_ref().map(|(s, bad)| (s.as_str(), if *bad { WARN } else { DIM2 }))
        }
    }

    fn bt_empty(&self) -> Option<&'static str> {
        if !self.bt.on {
            Some(t!("Включите Bluetooth, чтобы увидеть устройства", "Turn Bluetooth on to see devices", ja: "Bluetooth をオンにするとデバイスが表示されます", pt: "Ative o Bluetooth para ver os dispositivos", zh: "打开蓝牙以查看设备"))
        } else if self.bt.paired.is_empty() && !self.bt_loading() {
            Some(t!("Нет сопряжённых устройств", "No paired devices", ja: "ペアリング済みのデバイスはありません", pt: "Nenhum dispositivo pareado", zh: "没有已配对的设备"))
        } else {
            None
        }
    }

    /// Measures what decides the page's height: how many lines the note and the empty page's words take.
    pub(super) fn bt_measure(&mut self, g: &mut Gfx) {
        let sub = self.bt_sub().map(|(s, _)| s.to_string());
        self.bt_lines = (sub.map_or(0, |s| g.lines(&s, SUB, self.bt_title_w()).min(3)), self.bt_empty().map_or(0, |s| wrap(&mut |s, f| g.measure(s, f), s, TEXT, INNER - 64.0).len()));
    }

    // ---- the rectangles ----

    fn bt_title_w(&self) -> f32 {
        let end = if self.bt.on { Self::bt_refresh_x() } else { Self::bt_switch(0.0).x - 8.0 };
        end - 4.0 - HEAD_X
    }

    fn bt_refresh_x() -> f32 {
        Self::bt_switch(0.0).x - 8.0 - 4.0 - 36.0
    }

    fn bt_head_h(&self) -> f32 {
        (17.0 + if self.bt_lines.0 > 0 { 2.0 + 16.2 * self.bt_lines.0 as f32 } else { 0.0 }).max(40.0)
    }

    fn bt_switch(cy: f32) -> Rect {
        Rect::new(PAD + INNER - 6.0 - 36.0, cy - 10.0, 36.0, 20.0)
    }

    /// The square buttons of the head: back, and refresh while the radio is on.
    pub(super) fn bt_button(&self, id: i32) -> Rect {
        Rect::new(if id == BACK { PAD } else { Self::bt_refresh_x() }, PAD + self.bt_head_h() / 2.0 - 18.0, 36.0, 36.0)
    }

    /// The blocks of the list and the height of all of it.
    fn bt_blocks(&self) -> (Vec<(Block, Rect)>, f32) {
        let (mut out, mut y) = (Vec::new(), 0.0);
        let mut put = |b: Block, h: f32, step: f32| {
            out.push((b, Rect::new(PAD, y, INNER, h)));
            y += step;
        };
        let con = if self.bt.on && !self.bt_loading() { self.bt.paired.iter().filter(|d| d.connected).count() } else { 0 };
        let rows = if self.bt.on && !self.bt_loading() { self.bt.paired.len() - con } else { 0 };
        for i in 0..con {
            put(Block::Big(i), BIG, BIG + GAP);
        }
        for (other, from, n) in [(false, con, rows), (true, 0, if self.bt_loading() { 0 } else { self.bt.other.len() })] {
            if n > 0 {
                put(Block::Label(other), LABEL, LABEL + GAP);
                put(Block::Card(n), ROW * n as f32, 0.0);
                for i in 0..n {
                    put(Block::Row(other, from + i), ROW, if i + 1 == n { ROW + GAP } else { ROW });
                }
            }
        }
        (out, (y - GAP).max(0.0))
    }

    /// The card that says there is nothing to list, or stands for the devices while they are read: its height.
    fn bt_card_h(&self) -> f32 {
        if self.bt_loading() {
            4.0 * ROW
        } else if self.bt_empty().is_some() {
            36.0 + 44.0 + 12.0 + 18.2 * self.bt_lines.1.max(1) as f32 + 40.0
        } else {
            0.0
        }
    }

    /// Where the list is seen, and how far it goes on under that.
    fn bt_view(&self) -> (Rect, f32) {
        let card = self.bt_card_h();
        let y = PAD + self.bt_head_h() + GAP + if card > 0.0 { card + GAP } else { 0.0 };
        let all = self.bt_blocks().1;
        let h = all.min(VIEW - if card > 0.0 { card + GAP } else { 0.0 });
        (Rect::new(PAD, y, INNER, h), all - h)
    }

    pub(super) fn bt_height(&self) -> f32 {
        let (view, _) = self.bt_view();
        view.y + if view.h > 0.0 { view.h + GAP } else { 0.0 } + 40.0 + PAD
    }

    fn bt_foot(&self) -> Rect {
        Rect::new(PAD, self.bt_height() - PAD - 40.0, INNER, 40.0)
    }

    /// A row answers a click: a headset connects and goes, a mouse that is away gets the line that says it comes by itself.
    fn bt_clicks(&self, i: usize) -> bool {
        self.bt.paired.get(i).is_some_and(|d| d.audio || !d.connected)
    }

    pub(super) fn hit_bt(&self, x: f32, y: f32) -> Option<i32> {
        let cy = PAD + self.bt_head_h() / 2.0;
        if self.bt_button(BACK).contains(x, y) {
            return Some(BACK);
        }
        if self.bt.on && self.bt_button(RESCAN).contains(x, y) {
            return Some(RESCAN);
        }
        let sw = Self::bt_switch(cy);
        if Rect::new(sw.x - 8.0, sw.y - 8.0, 50.0, 36.0).contains(x, y) {
            return Some(SWITCH);
        }
        if self.bt_foot().contains(x, y) {
            return Some(BT_SET);
        }
        let (view, _) = self.bt_view();
        if !view.contains(x, y) {
            return None;
        }
        let at = y - view.y + self.bt_scroll.get();
        self.bt_blocks().0.into_iter().find_map(|(b, r)| match b {
            Block::Big(i) | Block::Row(false, i) if r.contains(x, at) && self.bt_clicks(i) => Some(BT_DEV + i as i32),
            _ => None,
        })
    }

    /// What the arrow keys walk. A row out of sight comes into it when they get there.
    pub(super) fn bt_order(&self) -> Vec<i32> {
        let mut v = vec![BACK];
        v.extend(self.bt.on.then_some(RESCAN));
        v.push(SWITCH);
        v.extend(self.bt_blocks().0.iter().filter_map(|(b, _)| match b {
            Block::Big(i) | Block::Row(false, i) if self.bt_clicks(*i) => Some(BT_DEV + *i as i32),
            _ => None,
        }));
        v.push(BT_SET);
        v
    }

    pub(super) fn bt_show(&self, id: i32) {
        let (view, over) = self.bt_view();
        if let Some((_, r)) = self.bt_blocks().0.into_iter().find(|(b, _)| matches!(b, Block::Big(i) | Block::Row(false, i) if BT_DEV + *i as i32 == id)) {
            let at = self.bt_scroll.get();
            self.bt_scroll.set(at.clamp(r.y + r.h - view.h, r.y).clamp(0.0, over.max(0.0)));
        }
    }

    pub(super) fn bt_wheel(&self, up: bool) {
        let (_, over) = self.bt_view();
        self.bt_scroll.set((self.bt_scroll.get() + if up { -ROW } else { ROW }).clamp(0.0, over.max(0.0)));
    }

    // ---- the drawing ----

    pub(super) fn draw_bt(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let accent = Rgba::colorref(pal().accent);
        let (head, cy) = (self.bt_head_h(), PAD + self.bt_head_h() / 2.0);
        for (id, icon, w) in [(BACK, BACK_ICON, 2.2), (RESCAN, REFRESH, 1.9)] {
            if id == RESCAN && !self.bt.on {
                continue;
            }
            let r = self.bt_button(id);
            c.fill(r, 10.0, Rgba::white(0.1 * f.hover(id, 160, EASE)));
            let turn = if id == RESCAN && self.bt_loading() && style::anim() == style::Anim::Full { (f.now % 900) as f32 / 900.0 * 360.0 } else { 0.0 };
            c.icon(icon, (r.cx(), r.cy()), 16.0, w, INK, turn);
        }
        // the title and the note under it, in the middle of the head together
        let lines = self.bt_lines.0;
        let sub_h = if lines > 0 { 2.0 + 16.2 * lines as f32 } else { 0.0 };
        let top = PAD + (head - 17.0 - sub_h) / 2.0;
        c.text(label(1), Rect::new(HEAD_X, top, self.bt_title_w(), 17.0), Font::new(14.0, 600), INK, Align::Start);
        if let Some((s, ink)) = self.bt_sub() {
            c.text_wrapped(s, Rect::new(HEAD_X, top + 19.0, self.bt_title_w(), 16.2 * lines as f32), SUB, ink, 16.2, lines.max(1));
        }
        let sw = Self::bt_switch(cy);
        let on = f.tween(SWITCH, 1, f32::from(self.bt.on), 200, EASE);
        let knob = f.tween(SWITCH, 2, f32::from(self.bt.on), 200, SPRING);
        c.fill(sw, 10.0, Rgba::white(0.16).mix(accent.accent_fill(), on));
        c.circle(sw.x + 10.0 + 16.0 * knob, sw.cy(), 8.0, Rgba::pure_white(1.0).mix(ON_ACCENT, on));

        // nothing to list, or not yet
        let card = Rect::new(PAD, PAD + head + GAP, INNER, self.bt_card_h());
        if self.bt_loading() {
            c.fill(card, 14.0, Rgba::white(0.06));
            for (i, w) in [0.46, 0.62, 0.38, 0.54].into_iter().enumerate() {
                let y = card.y + ROW * i as f32;
                if i > 0 {
                    c.fill(Rect::new(card.x, y - 1.0, card.w, 1.0), 0.0, Rgba::white(0.06));
                }
                c.fill(Rect::new(card.x + 12.0, y + 8.0, 32.0, 32.0), 10.0, Rgba::white(0.07));
                c.fill(Rect::new(card.x + 56.0, y + ROW / 2.0 - 4.5, (card.w - 68.0) * w, 9.0), 5.0, Rgba::white(0.08));
            }
        } else if let Some(words) = self.bt_empty() {
            c.fill(card, 14.0, Rgba::white(0.04));
            let plate = Rect::new(card.cx() - 22.0, card.y + 36.0, 44.0, 44.0);
            c.fill(plate, 14.0, Rgba::white(0.07));
            c.icon(BLUETOOTH, (plate.cx(), plate.cy()), 22.0, 1.8, DIM2, 0.0);
            for (i, line) in wrap(&mut |s, f| c.measure(s, f), words, TEXT, INNER - 64.0).iter().enumerate() {
                c.text(line, Rect::new(card.x, plate.y + 56.0 + 18.2 * i as f32, card.w, 18.2), TEXT, DIM, Align::Center);
            }
        }

        // the devices
        let (view, over) = self.bt_view();
        let at = self.bt_scroll.get().clamp(0.0, over.max(0.0));
        self.bt_scroll.set(at);
        if view.h > 0.0 {
            c.clipped(view, |c| {
                let mut card = view; // the one the row is on: what lights up or runs in it is cut to its corners
                for (b, r) in self.bt_blocks().0 {
                    let r = r.shift(0.0, view.y - at);
                    if matches!(b, Block::Big(_) | Block::Card(_)) {
                        card = r;
                    }
                    if r.y > view.y + view.h || r.y + r.h < view.y {
                        continue;
                    }
                    match b {
                        Block::Label(other) => {
                            let s = if other { t!("Другие устройства", "Other devices", ja: "その他のデバイス", pt: "Outros dispositivos", zh: "其他设备") } else { t!("Сопряжённые устройства", "Paired devices", ja: "ペアリング済み", pt: "Dispositivos pareados", zh: "已配对的设备") };
                            c.text(s, Rect::new(r.x + 12.0, r.y + 6.0, r.w - 24.0, 15.0), Font::new(12.0, 500), DIM2, Align::Start);
                        }
                        Block::Card(_) => c.fill(r, 14.0, Rgba::white(0.06)),
                        Block::Big(i) => {
                            c.fill(r, 14.0, Rgba::white(0.06));
                            self.bt_row(c, f, (r, card), &self.bt.paired[i], Some(BT_DEV + i as i32), accent);
                        }
                        Block::Row(other, i) => {
                            let (list, first) = if other { (&self.bt.other, i == 0) } else { (&self.bt.paired, i == 0 || self.bt.paired[i - 1].connected) };
                            if !first {
                                c.fill(Rect::new(r.x, r.y - 1.0, r.w, 1.0), 0.0, Rgba::white(0.06));
                            }
                            self.bt_row(c, f, (r, card), &list[i], (!other).then_some(BT_DEV + i as i32), accent);
                        }
                    }
                }
            });
            if over > 0.0 {
                let h = view.h * view.h / (view.h + over);
                c.fill(Rect::new(W - 6.0, view.y + (view.h - h) * at / over, 3.0, h), 1.5, Rgba::white(0.18));
            }
        }

        // the way into Windows' settings
        let r = self.bt_foot();
        c.fill(r, 12.0, Rgba::white(0.1 * f.hover(BT_SET, 160, EASE)));
        c.text(t!("Параметры Bluetooth", "Bluetooth settings", ja: "Bluetooth の設定", pt: "Configurações de Bluetooth", zh: "蓝牙设置"), Rect::new(r.x + 12.0, r.y, r.w - 50.0, r.h), TEXT, DIM, Align::Start);
        c.icon(CHEVRON_RIGHT, (r.x + r.w - 12.0 - 7.0, r.cy()), 14.0, 2.2, DIM, 0.0);
    }

    /// One device: the icon on its plate, the name, how it is and its charge, what a click does, and a running line while it does it.
    fn bt_row(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, (r, card): (Rect, Rect), d: &Dev, id: Option<i32>, accent: Rgba) {
        let busy = self.bt.busy.as_ref().filter(|b| id.is_some() && b.0 == d.key).map(|b| b.1);
        let id = id.filter(|id| self.bt_clicks((id - BT_DEV) as usize));
        let hot = id.map_or(0.0, |id| f.hover(id, 140, EASE));
        if hot > 0.0 {
            c.masked(card, 14.0, Xf::NONE, |c| c.fill(r, 0.0, Rgba::white(0.06 * hot)));
        }
        let plate = Rect::new(r.x + 12.0, r.cy() - 16.0, 32.0, 32.0);
        let (back, ink) = if d.connected { (accent.alpha(0.24), accent.mix(INK, 0.3)) } else { (Rgba::white(0.08), DIM) };
        c.fill(plate, 10.0, back);
        c.icon(d.kind.icon(), (plate.cx(), plate.cy()), 18.0, 1.8, ink, 0.0);

        let verb = match (busy, d.audio && id.is_some(), d.connected) {
            (None, true, true) => t!("Отключиться", "Disconnect", ja: "切断", pt: "Desconectar", zh: "断开"),
            (None, true, false) => t!("Подключить", "Connect", ja: "接続", pt: "Conectar", zh: "连接"),
            _ => "",
        };
        let vf = Font::new(12.0, 500);
        let vw = if verb.is_empty() { 0.0 } else { c.measure(verb, vf).ceil() + 24.0 };
        let (x, room) = (r.x + 56.0, r.w - 68.0 - if vw > 0.0 { vw + 12.0 } else { 0.0 });
        c.text_fit(&d.name, Rect::new(x, r.cy() - 17.0, room, 16.0), Font::new(13.0, 500), INK, Align::Start);
        let state = match (busy, d.connected) {
            (Some(true), _) => t!("Подключение…", "Connecting…", ja: "接続中…", pt: "Conectando…", zh: "正在连接…"),
            (Some(false), _) => t!("Отключение…", "Disconnecting…", ja: "切断中…", pt: "Desconectando…", zh: "正在断开…"),
            (None, true) => t!("Подключено", "Connected", ja: "接続済み", pt: "Conectado", zh: "已连接"),
            (None, false) => t!("Сопряжено", "Paired", ja: "ペアリング済み", pt: "Pareado", zh: "已配对"),
        };
        let line = Rect::new(x, r.cy() + 1.0, room, 15.0);
        c.text(state, line, SUB, DIM2, Align::Start);
        if let Some(pct) = d.charge.filter(|_| busy.is_none()) {
            let ink = if d.low() { devs::LOW } else { DIM2 };
            let mut x = x + c.measure(state, SUB) + 5.0;
            c.text("·", Rect::new(x, line.y, 10.0, line.h), SUB, ink, Align::Start);
            x += c.measure("·", SUB) + 5.0;
            devs::gauge(c, x, line.cy(), pct, ink);
            c.text(&format!("{pct}%"), Rect::new(x + devs::GAUGE_W + 5.0, line.y, 60.0, line.h), SUB.tabular(), ink, Align::Start);
        }
        if vw > 0.0 {
            let b = Rect::new(r.x + r.w - 12.0 - vw, r.cy() - 14.0, vw, 28.0);
            c.faded(hot, |c| {
                c.fill(b, 8.0, Rgba::white(0.1));
                c.text(verb, b, vf, INK, Align::Center);
            });
        }
        if busy.is_some() {
            // `.btline`: a runner of 36 % of the width, from out of the left to out of the right in 1.3 s
            let track = Rect::new(r.x, r.y + r.h - 2.0, r.w, 2.0);
            let w = 0.36 * r.w;
            let x = r.x + w * anim::lerp(-1.0, 2.8, RUN.ease((f.now % 1300) as f32 / 1300.0));
            c.masked(card, 14.0, Xf::NONE, |c| {
                c.fill(track, 0.0, Rgba::white(0.08));
                c.fill(Rect::new(x, track.y, w, 2.0), 1.0, accent);
            });
        }
    }

    /// The refresh button's time is over.
    pub(super) fn bt_scanned(&self, t0: u64, now: u64) -> bool {
        now.saturating_sub(t0) >= SCAN
    }
}
