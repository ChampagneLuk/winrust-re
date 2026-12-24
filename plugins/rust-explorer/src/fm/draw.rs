//! Painting: the caption with the tabs, the toolbar, the sidebar, the table (or the tiles), the status line, the preview, the empty states.
//! Every size is the design's (Explorer.v2.html), in DIPs.
use std::path::Path;

use winrust_common::{t, tf};
use winrust_ui::{
    anim::EASE,
    frame::{Cursor, Frame, Id},
    gfx::{Align, Canvas, Font, Picture, Rect, Rgba, Xf},
    widgets::{
        caption::window_buttons,
        field::{FieldStyle, field_with},
        list::{ListLook, columns, grid_grouped, list_grouped},
        scroll::scroll,
    },
};

use super::{
    backend::{BinItem, DriveInfo},
    clipcue::Mark,
    look::{self, BAR, BODY, BODY_M, DriveKind, IconKind, SIDE, SMALL, T1, T2, T3, T4, WELL, WIN, accent, ink},
    model::*,
    text,
};
use crate::Row;

pub const CAPTION_H: f32 = 46.0;
pub const TOOLBAR_H: f32 = 52.0;
/// The toolbar is 52 high and has a hairline under it (1): the body starts at 99.
pub const TOP: f32 = CAPTION_H + TOOLBAR_H + 1.0;
pub const SIDE_W: f32 = 216.0;
/// How narrow and how wide the sidebar may be dragged; the content keeps at least 320 DIPs of the window.
pub const SIDE_MIN: f32 = 140.0;
pub const SIDE_MAX: f32 = 480.0;

/// The width the sidebar really has in a window `w` wide.
#[must_use]
pub fn clamp_side(side: f32, w: f32) -> f32 {
    side.clamp(SIDE_MIN, SIDE_MAX.min(w - 320.0).max(SIDE_MIN))
}
/// The line between two groups of the sidebar with the space round it.
const SIDE_LINE_H: f32 = 20.0;
/// A browser puts the 12 px text of a 28 high heading on the lower of the two pixels its middle falls between.
const HEAD_DY: f32 = 0.5;
/// The preview pane: 264 wide and a hairline (1) on its left.
pub const PV_W: f32 = 265.0;
pub const PV_INNER: f32 = 264.0;
/// The table's header is 34 high and a hairline (1) under it; the status line 30 and a hairline (1) over it.
pub const HEAD_H: f32 = 35.0;
pub const STATUS_H: f32 = 31.0;
pub const ROW_H: f32 = 36.0;
pub const GROUP_H: f32 = 32.0;
pub const INFO_H: f32 = 37.0;

const SEARCH_IC: &str = "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4";
const CHEVRON: &str = "M9 6l6 6-6 6";
const CLOSE_X: &str = "M6 6l12 12M18 6L6 18";
/// The sidebar's folding heading points down when it is open.
const FOLD: &str = "M6 9l6 6 6-6";
/// "Unpin" at the end of a pinned folder.
const UNPIN: &str = "M9 4h6l-1 6 3 3H7l3-3zM12 13v7";
const PLUS: &str = "M12 5v14M5 12h14";
/// The Recycle Bin's glyph (the design's `I.bin`).
const BIN_IC: &str = "M4 7h16M6.5 7l1 13h9l1-13M9 7V4.5h6V7";

/// The sidebar's stroke icon of a place.
fn place_glyph(k: IconKind) -> &'static str {
    use look::Special::*;
    match k {
        IconKind::Home => "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
        IconKind::Folder(Some(Desktop)) => "M3 5h18v11H3zM8 20h8M12 16v4",
        IconKind::Folder(Some(Downloads)) => "M12 4v11M7 10.5l5 5 5-5M5 20h14",
        IconKind::Folder(Some(Documents)) => "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5",
        IconKind::Folder(Some(Pictures)) => "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.5 9.5h.01",
        IconKind::Folder(Some(Music)) => "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
        IconKind::Folder(Some(Videos)) => "M4 6h12v12H4zM16 10l5-3v10l-5-3",
        _ => "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    }
}

fn drive_glyph(k: DriveKind) -> &'static str {
    match k {
        DriveKind::Ssd | DriveKind::Hdd => "M3 14h18v5H3zM3 14l2.5-8h13L21 14M17 16.5h.01",
        DriveKind::Usb => "M9 3h6v5H9zM7 8h10v11a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2zM10.5 5.5h.01M13.5 5.5h.01",
        DriveKind::Net => "M4 4h16v8H4zM12 12v4M5 20h14M12 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
    }
}

fn kind_text(k: DriveKind) -> String {
    match k {
        DriveKind::Ssd => t!("Локальный диск · SSD", "Local disk \u{00B7} SSD", ja: "ローカル ディスク · SSD", pt: "Disco local · SSD", zh: "本地磁盘 · SSD").into(),
        DriveKind::Hdd => t!("Локальный диск · HDD", "Local disk \u{00B7} HDD", ja: "ローカル ディスク · HDD", pt: "Disco local · HDD", zh: "本地磁盘 · HDD").into(),
        DriveKind::Usb => t!("USB-накопитель", "USB drive", ja: "USB ドライブ", pt: "Unidade USB", zh: "USB 驱动器").into(),
        DriveKind::Net => t!("Сетевой диск", "Network drive", ja: "ネットワーク ドライブ", pt: "Unidade de rede", zh: "网络驱动器").into(),
    }
}

/// A back-and-front icon without its glyph (the tabs and the address pill).
fn plates_icon(c: &mut Canvas<'_>, kind: IconKind, centre: (f32, f32), size: f32) {
    let p = look::plates(kind);
    c.glyph(p.back, centre, size, p.c1);
    c.glyph(p.front, centre, size, p.c2);
}

/// An icon of a row from what it is.
fn row_kind(rows: &[Row], drives: &[DriveInfo], bin: &[BinItem], places: &super::backend::Places, dir: &Path, pc: bool, i: usize) -> IconKind {
    let Some(r) = rows.get(i) else { return IconKind::File("") };
    if pc {
        return drives.get(i).map_or(IconKind::Folder(None), |d| IconKind::Drive(d.kind));
    }
    // an item of the bin is what it was called when it was deleted
    if let Some(b) = bin.get(i) {
        return if b.dir { IconKind::Folder(None) } else { IconKind::File(look::ext_of(&b.name())) };
    }
    if r.dir {
        let p = dir.join(&r.name);
        let special = places.quick.iter().find(|q| q.path == p).and_then(|q| match q.icon {
            IconKind::Folder(s) => s,
            _ => None,
        });
        return IconKind::Folder(special);
    }
    IconKind::File(look::ext_of(&r.name))
}

/// The one picture of a thumbnail, made on this device (again after the device was lost).
fn picture_of<'a>(c: &mut Canvas<'_>, thumbs: &'a mut super::thumbcache::Lru<Thumb>, p: &Path) -> Option<&'a Picture> {
    let t = thumbs.get_mut(p)?;
    if t.pic.as_ref().is_none_or(|pic| c.picture_stale(pic)) {
        t.pic = c.pixels(&t.px, t.w, t.h);
    }
    t.pic.as_ref()
}

/// A thumbnail in the box `r`: a photograph covers it with rounded corners and a hairline (`object-fit: cover`); the icon of a program
/// is drawn whole, as it is.
fn show(c: &mut Canvas<'_>, pic: &Picture, icon: bool, r: Rect, radius: f32) {
    if icon {
        c.picture_in(pic, r, 0.0, 1.0, winrust_ui::gfx::Sample::Smooth);
    } else {
        cover(c, pic, r, radius);
        c.ring(r, radius, 1.0, ink(0.12));
    }
}

/// A picture covering `r` with rounded corners (`object-fit: cover`).
fn cover(c: &mut Canvas<'_>, pic: &Picture, r: Rect, radius: f32) {
    let k = (r.w / pic.w).max(r.h / pic.h);
    let (w, h) = (pic.w * k, pic.h * k);
    let dst = Rect::new(r.cx() - w / 2.0, r.cy() - h / 2.0, w, h);
    c.masked(r, radius, Xf::NONE, |c| c.picture_in(pic, dst, 0.0, 1.0, winrust_ui::gfx::Sample::Smooth));
}

/// Draws a row or a tile by what the clipboard says of its file (#681): `Cut` dims everything in it, `Copied` puts a thin outline round it.
fn cued(c: &mut Canvas<'_>, mark: Mark, rect: Rect, radius: f32, body: impl FnOnce(&mut Canvas<'_>)) {
    match mark {
        Mark::None => body(c),
        Mark::Copied => {
            c.ring(rect, radius, 1.0, accent().alpha(0.55));
            body(c);
        }
        Mark::Cut => c.faded(0.45, body),
    }
}

/// A date heading ("Today  12") of the list or the icons, in the box `rect` the widget gives it.
fn head_text(c: &mut Canvas<'_>, rect: Rect, label: &str, count: usize) {
    let font = Font::new(12.0, 600);
    let lw = c.measure(label, font).ceil();
    c.text(label, Rect::new(rect.x + 14.0, rect.y + 10.0, lw + 2.0, 15.0), font, T2, Align::Start);
    c.text(&count.to_string(), Rect::new(rect.x + 14.0 + lw + 8.0, rect.y + 10.0, 60.0, 15.0), Font::new(12.0, 400), T3, Align::Start);
}

/// What a toolbar button looks like: its icon, hint and ink, and the plate it keeps while it is on.
struct Tool {
    icon: &'static str,
    size: f32,
    stroke: f32,
    tip: &'static str,
    ink: Rgba,
    plate: f32,
}

impl Fm {
    /// One frame.
    pub fn paint(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let (w, h) = f.size;
        self.geo.tabs.clear();
        self.geo.crumbs.clear();
        self.geo.places.clear();
        self.geo.rows.clear();
        self.geo.size = (w, h);
        self.menu_open = f.menu_open();
        c.fill(Rect::new(0.0, 0.0, w, h), 0.0, WIN);

        // the preview pane opens and closes by width (its content keeps its size and is cut)
        let pv_t = f.tween(ID_PV_BODY, 0, f32::from(self.pv && w >= 700.0), 320, EASE);
        let pv_w = (PV_W * pv_t).round();
        let body_h = h - TOP;
        let side_w = clamp_side(self.side_w, w);
        let content = Rect::new(side_w, TOP, (w - side_w - pv_w).max(100.0), body_h);
        self.geo.content = content;
        self.content(c, f, content);
        if pv_w > 0.5 {
            self.preview(c, f, Rect::new(w - pv_w, TOP, pv_w, body_h));
        }
        self.sidebar(c, f, Rect::new(0.0, TOP, side_w, body_h));
        // the grip on the sidebar's right edge: drag it to make the sidebar wider or narrower (#777)
        let grip = f.item(ID_SIDE_GRIP, Rect::new(side_w - 3.0, TOP, 6.0, body_h));
        f.cursor(Cursor::SizeWE);
        c.fill(Rect::new(side_w - 1.0, TOP, 1.0, body_h), 0.0, accent().alpha(0.6 * grip.hover.max(f32::from(self.side_grab))));
        self.caption(c, f, w);
        self.toolbar(c, f, w);
        self.tear_hint(c, f);
        self.demo_ids(c, f);
    }

    /// The invisible item a render clicks to open the menu a state of the design shows.
    fn demo_ids(&mut self, _c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        if self.hook != Hook::None {
            f.item(ID_DEMO, Rect::new(0.0, 0.0, 1.0, 1.0));
        }
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the caption: tabs

    /// While a tab is off the strip: the little window it becomes, under the pointer, and what letting go does.
    fn tear_hint(&self, c: &mut Canvas<'_>, f: &Frame<'_>) {
        let (Some(i), true) = (self.tab_drag, self.tab_out) else { return };
        let dir = if i == self.active { &self.dir } else { let Some(d) = self.tabs.get(i) else { return }; d };
        const W: f32 = 240.0;
        const H: f32 = 142.0;
        // (the pointer may be far outside the window: the picture stays at its edge)
        let x = (self.tab_at.0 - 60.0).clamp(8.0, (f.size.0 - W - 8.0).max(8.0));
        let y = (self.tab_at.1 - 16.0).clamp(8.0, (f.size.1 - H - 10.0 - 28.0 - 8.0).max(8.0));
        let r = Rect::new(x, y, W, H);
        c.outside(r, 12.0, |c| c.shadow(r, 12.0, 24.0, 60.0, Rgba::css(0, 0, 0, 0.5)));
        c.masked(r, 12.0, Xf::NONE, |c| {
            c.fill(r, 0.0, WIN);
            c.fill(Rect::new(x, y, W, 38.0), 0.0, BAR);
            c.fill(Rect::new(x, y + 38.0, 56.0, H - 38.0), 0.0, SIDE);
            c.fill(Rect::new(x + 55.0, y + 38.0, 1.0, H - 38.0), 0.0, ink(0.05));
            // the tab
            let label = self.label_of(dir);
            let font = Font::new(13.0, 600);
            let lw = c.measure(&label, font).ceil().min(W - 10.0 - 45.0);
            let tab = Rect::new(x + 5.0, y + 5.0, 9.0 + 16.0 + 8.0 + lw + 12.0, 28.0);
            c.fill(tab, 8.0, ink(0.10));
            plates_icon(c, self.icon_of_dir(dir), (tab.x + 17.0, tab.cy()), 16.0);
            c.text_fit(&label, Rect::new(tab.x + 33.0, tab.y, lw + 1.0, tab.h), font, T1, Align::Start);
            // its rows
            for (k, part) in [0.70, 0.54, 0.62, 0.40].into_iter().enumerate() {
                c.fill(Rect::new(x + 56.0 + 14.0, y + 38.0 + 14.0 + 18.0 * k as f32, (W - 56.0 - 28.0) * part, 8.0), 4.0, ink(0.09));
            }
        });
        c.ring(r.inset(-1.0), 13.0, 1.0, Rgba::css(0, 0, 0, 0.5));
        c.ring(r, 12.0, 1.0, ink(0.12));
        let label = t!("Отпустите, чтобы открыть в своём окне", "Release to open in its own window", ja: "放すと別のウィンドウで開きます", pt: "Solte para abrir em outra janela", zh: "松开即可在新窗口中打开");
        let w = c.measure(label, SMALL).ceil() + 24.0;
        let r = Rect::new(x.min(f.size.0 - w - 8.0), y + H + 10.0, w, 28.0);
        c.outside(r, 8.0, |c| c.shadow(r, 8.0, 8.0, 24.0, Rgba::css(0, 0, 0, 0.35)));
        c.fill(r, 8.0, winrust_ui::widgets::look::MENU_SOLID);
        c.ring(r, 8.0, 1.0, ink(0.10));
        c.text(label, r, SMALL, T1, Align::Center);
    }

    fn caption(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, w: f32) {
        let bar = Rect::new(0.0, 0.0, w, CAPTION_H);
        c.fill(bar, 0.0, BAR);
        let btns_x = window_buttons(c, f, bar);
        let x0 = 10.0;
        let avail = (btns_x - 8.0 - x0 - 30.0 - 2.0).max(60.0);
        let n = self.tabs.len();
        let labels: Vec<String> = self.tabs.iter().enumerate().map(|(i, p)| if i == self.active { self.label_of(&self.dir.clone()) } else { self.label_of(p) }).collect();
        let kinds: Vec<IconKind> = self.tabs.iter().enumerate().map(|(i, p)| if i == self.active { self.icon_of_dir(&self.dir.clone()) } else { self.icon_of_dir(p) }).collect();
        let natural: Vec<f32> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let font = Font::new(13.0, if i == self.active { 600 } else { 500 });
                (10.0 + 16.0 + 8.0 + c.measure(l, font) + 8.0 + 22.0 + 4.0).min(220.0)
            })
            .collect();
        let total: f32 = natural.iter().sum::<f32>() + 2.0 * n.saturating_sub(1) as f32;
        let k = if total > avail { (avail - 2.0 * n.saturating_sub(1) as f32) / natural.iter().sum::<f32>() } else { 1.0 };
        let mut x = x0;
        for i in 0..n {
            let tw = (natural[i] * k).max(44.0);
            let r = Rect::new(x, 7.0, tw, 32.0);
            self.geo.tabs.push(r);
            let on = i == self.active;
            let hot = f.item(ID_TAB + i as Id, r);
            let xr = Rect::new(r.x + r.w - 4.0 - 22.0, r.cy() - 11.0, 22.0, 22.0);
            let xhot = f.item(ID_TAB_X + i as Id, xr);
            f.hand();
            let hv = hot.hover.max(xhot.hover);
            let bg = if on { ink(0.10) } else { ink(0.06 * hv) };
            c.fill(r, 9.0, bg);
            if matches!(&self.drop_hl, Some(DropAt::Tab(k, _)) if *k == i) {
                // files dragged over the tab would go into its folder
                c.fill(r, 9.0, accent().alpha(0.14));
                c.ring(r, 9.0, 1.5, accent());
            }
            let dragging = self.tab_drag == Some(i);
            if dragging && !self.tab_out {
                c.ring(r, 9.0, 1.0, accent().alpha(0.5));
            }
            plates_icon(c, kinds[i], (r.x + 10.0 + 8.0, r.cy()), 16.0);
            let label_w = (tw - 10.0 - 16.0 - 8.0 - 8.0 - 22.0 - 4.0).max(0.0);
            let font = Font::new(13.0, if on { 600 } else { 500 });
            c.text_fit(&labels[i], Rect::new(r.x + 34.0, r.y, label_w, r.h), font, if on { T1 } else { T2 }, Align::Start);
            // the close button shows on the tab that is open and under the pointer
            let show = if on { 1.0 } else { hv };
            if show > 0.0 {
                c.fill(xr, 6.0, ink(0.12 * xhot.hover * show));
                c.icon(CLOSE_X, (xr.cx(), xr.cy()), 10.0, 2.8, T3.fade(show), 0.0);
            }
            if dragging && self.tab_out {
                // off the strip it is on its way out: 40 % of it is left here
                c.fill(r, 9.0, BAR.alpha(0.6));
                c.ring(r, 9.0, 1.0, ink(0.2));
            }
            if hot.focus {
                c.ring(r.inset(-1.0), 10.0, 2.0, look_ring());
            }
            f.tip_hint(&labels[i]);
            x += tw + 2.0;
        }
        let r = Rect::new(x, 8.0, 30.0, 30.0);
        let hot = f.item(ID_NEWTAB, r);
        f.hand();
        f.tip(t!("Новая вкладка (Ctrl+T)", "New tab (Ctrl+T)", ja: "新しいタブ (Ctrl+T)", pt: "Nova guia (Ctrl+T)", zh: "新标签页 (Ctrl+T)"));
        c.transformed(r.cx(), r.cy(), 1.0 - 0.06 * hot.press, 0.0, 0.0, |c| {
            c.fill(r, 8.0, ink(0.08 * hot.hover));
            c.icon(PLUS, (r.cx(), r.cy()), 14.0, 2.4, T2, 0.0);
        });
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the toolbar

    /// A square toolbar button.
    fn tool_button(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, t: Tool) {
        let hot = f.item(id, r);
        f.hand();
        f.tip(t.tip);
        c.transformed(r.cx(), r.cy(), 1.0 - 0.06 * hot.press, 0.0, 0.0, |c| {
            c.fill(r, 9.0, ink(t.plate.max(0.08 * hot.hover)));
            c.icon(t.icon, (r.cx(), r.cy()), t.size, t.stroke, t.ink, 0.0);
        });
        if hot.focus {
            c.ring(r.inset(-1.0), 10.0, 2.0, look_ring());
        }
    }

    fn toolbar(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, w: f32) {
        let bar = Rect::new(0.0, CAPTION_H, w, TOOLBAR_H);
        c.fill(bar, 0.0, BAR);
        c.fill(Rect::new(0.0, CAPTION_H + TOOLBAR_H - 1.0, w, 1.0), 0.0, Rgba::css(0, 0, 0, 0.35));
        let y = CAPTION_H + (TOOLBAR_H - 34.0) / 2.0;
        // the three arrows and Refresh
        let nav = [
            (ID_BACK, "M15 5l-7 7 7 7", self.can_back(), t!("Назад (Alt+←)", "Back (Alt+Left)", ja: "戻る (Alt+←)", pt: "Voltar (Alt+←)", zh: "后退 (Alt+←)")),
            (ID_FWD, "M9 5l7 7-7 7", self.can_forward(), t!("Вперёд (Alt+→)", "Forward (Alt+Right)", ja: "進む (Alt+→)", pt: "Avançar (Alt+→)", zh: "前进 (Alt+→)")),
            (ID_UP, "M12 19V5M6 11l6-6 6 6", self.can_up(), t!("Вверх (Alt+↑)", "Up one level (Alt+Up)", ja: "上へ (Alt+↑)", pt: "Subir (Alt+↑)", zh: "上一级 (Alt+↑)")),
            (ID_REFRESH, "M20 12a8 8 0 1 1-2.5-5.8M20 4v5h-5", true, t!("Обновить (F5)", "Refresh (F5)", ja: "最新の情報に更新 (F5)", pt: "Atualizar (F5)", zh: "刷新 (F5)")),
        ];
        for (i, (id, d, on, tip)) in nav.into_iter().enumerate() {
            let r = Rect::new(10.0 + i as f32 * 38.0, y, 34.0, 34.0);
            Self::tool_button(c, f, id, r, Tool { icon: d, size: 17.0, stroke: 2.0, tip, ink: if on { T1 } else { T4 }, plate: 0.0 });
        }
        // the right end, from the right: More, the preview, the view switch, the search box
        let more = Rect::new(w - 10.0 - 34.0, y, 34.0, 34.0);
        self.geo.more = more;
        Self::tool_button(c, f, ID_MORE, more, Tool { icon: "M6 12h.01M12 12h.01M18 12h.01", size: 18.0, stroke: 3.0, tip: t!("Сортировка, группировка и другое", "Sort, group and more", ja: "並べ替え、グループ化など", pt: "Classificar, agrupar e mais", zh: "排序、分组等"), ink: T2, plate: 0.0 });
        let pv = Rect::new(more.x - 4.0 - 34.0, y, 34.0, 34.0);
        Self::tool_button(c, f, ID_PV, pv, Tool { icon: "M4 5h16v14H4zM14 5v14", size: 17.0, stroke: 2.0, tip: t!("Панель просмотра (Пробел)", "Preview pane (Space)", ja: "プレビュー ウィンドウ (Space)", pt: "Painel de visualização (Espaço)", zh: "预览窗格 (空格)"), ink: if self.pv { T1 } else { T2 }, plate: if self.pv { 0.1 } else { 0.0 } });
        let seg = Rect::new(pv.x - 8.0 - 68.0, y, 68.0, 34.0);
        c.fill(seg, 10.0, WELL);
        let views = [
            (View::List, "M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01", t!("Список", "List", ja: "リスト", pt: "Lista", zh: "列表")),
            (View::Icons, "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z", t!("Крупные значки (Ctrl+M)", "Large icons (Ctrl+M)", ja: "大きいアイコン (Ctrl+M)", pt: "Ícones grandes (Ctrl+M)", zh: "大图标 (Ctrl+M)")),
        ];
        for (i, (v, d, tip)) in views.into_iter().enumerate() {
            let b = Rect::new(seg.x + 2.0 + i as f32 * 32.0, y + 2.0, 32.0, 30.0);
            f.item(ID_VIEW + i as Id, b);
            f.hand();
            f.tip(tip);
            let on = f.tween(ID_VIEW + i as Id, 2, f32::from(self.view == v), 200, EASE);
            c.fill(b, 8.0, ink(0.12 * on));
            c.icon(d, (b.cx(), b.cy()), 16.0, 2.0, T3.mix(T1, on), 0.0);
        }
        // the search box grows when it has the focus or text
        let focused = f.focused(ID_SEARCH);
        // the box grows with the focus or text, but never takes the address pill under 120
        let room = (seg.x - 10.0 - (10.0 + 4.0 * 38.0 + 6.0) - 4.0 - 6.0 - 120.0).max(160.0);
        let sw = f.tween(ID_SEARCH, 7, if focused || !self.srch.text.is_empty() { 300.0_f32 } else { 220.0 }.min(room), 300, EASE);
        let sr = Rect::new(seg.x - 6.0 - 4.0 - sw, y, sw, 34.0);
        let ph = tf!("Поиск: {}", "Search {}", ja: "{} を検索", pt: "Pesquisar {}", zh: "搜索 {}", self.label_of(&self.dir));
        field_with(c, f, ID_SEARCH, sr, &mut self.srch, &ph, &FieldStyle::SEARCH);
        // the address pill takes the rest
        let ax = 10.0 + 4.0 * 38.0 + 6.0;
        let ar = Rect::new(ax, y, (sr.x - 4.0 - 6.0 - ax).max(80.0), 34.0);
        self.address(c, f, ar);
    }

    fn address(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        let pill = f.item(ID_ADDR_PILL, r);
        f.cursor(winrust_ui::frame::Cursor::IBeam);
        let editing = self.addr_edit;
        c.fill(r, 10.0, WELL);
        let ring = if editing { accent().alpha(0.70) } else { ink(0.06) };
        c.ring(r, 10.0, 1.0, ring);
        let _ = pill;
        if editing {
            let inner = Rect::new(r.x + 6.0, r.y, r.w - 12.0, r.h);
            let style = FieldStyle { font: Font::new(12.5, 400), bare: true, pad: 6.0, ..FieldStyle::INPUT };
            if self.addr_bad {
                let shake = ((f.now / 40) % 2) as f32 * 4.0 - 2.0;
                c.transformed(inner.cx(), inner.cy(), 1.0, shake, 0.0, |c| {
                    field_with(c, f, ID_ADDR, inner, &mut self.addr, "", &style);
                });
            } else {
                field_with(c, f, ID_ADDR, inner, &mut self.addr, "", &style);
            }
            return;
        }
        // the folder's icon, then the parts of the path
        let inner = Rect::new(r.x + 6.0, r.y, r.w - 12.0, r.h);
        let kind = self.icon_of_dir(&self.dir.clone());
        plates_icon(c, kind, (inner.x + 2.0 + 7.5, r.cy()), 15.0);
        let parts = self.crumb_list();
        let font_of = |last: bool| Font::new(13.0, if last { 600 } else { 500 });
        let widths: Vec<f32> = parts.iter().enumerate().map(|(i, (l, _))| (c.measure(l, font_of(i + 1 == parts.len())).ceil() + 14.0).min(180.0)).collect();
        // from the right: as many parts as fit, the rest folded into "…" that goes to the first one left out
        let start_x = inner.x + 2.0 + 15.0 + 4.0 + 2.0;
        let room = inner.x + inner.w - start_x;
        let mut used = 0.0;
        let mut first = parts.len();
        for i in (0..parts.len()).rev() {
            let need = widths[i] + if i + 1 < parts.len() { 2.0 + 12.0 + 2.0 } else { 0.0 };
            if used + need > room - if i > 0 { 28.0 } else { 0.0 } && first < parts.len() {
                break;
            }
            used += need;
            first = i;
        }
        let mut x = start_x;
        c.clipped(inner, |c| {
            if first > 0 {
                let b = Rect::new(x, r.cy() - 13.0, 26.0, 26.0);
                f.item(ID_CRUMB + first as Id - 1, b);
                f.hand();
                c.text("\u{2026}", b, BODY_M, T2, Align::Center);
                x += 26.0 + 2.0 + 12.0 + 2.0;
                c.icon(CHEVRON, (x - 2.0 - 6.0, r.cy()), 12.0, 2.4, T4, 0.0);
                self.geo.crumbs.push((ID_CRUMB + first as Id - 1, b, parts[first - 1].1.clone()));
            }
            for i in first..parts.len() {
                let last = i + 1 == parts.len();
                let b = Rect::new(x, r.cy() - 13.0, widths[i], 26.0);
                let hot = f.item(ID_CRUMB + i as Id, b);
                if !last {
                    f.hand();
                }
                let drop = matches!(&self.drop_hl, Some(DropAt::Place(p)) if *p == parts[i].1) && !last;
                if drop {
                    c.fill(b, 7.0, accent().alpha(0.14));
                    c.ring(b, 7.0, 1.5, accent());
                } else if !last {
                    c.fill(b, 7.0, ink(0.08 * hot.hover));
                }
                let col = if last { T1 } else { T2.mix(T1, hot.hover) };
                c.text_fit(&parts[i].0, Rect::new(b.x + 7.0, b.y, b.w - 14.0, b.h), font_of(last), col, Align::Start);
                self.geo.crumbs.push((ID_CRUMB + i as Id, b, parts[i].1.clone()));
                x += widths[i];
                if !last {
                    c.icon(CHEVRON, (x + 2.0 + 6.0, r.cy()), 12.0, 2.4, T4, 0.0);
                    x += 2.0 + 12.0 + 2.0;
                }
            }
        });
    }

    /// The parts of the path: This PC for a drive, then one part for each folder.
    pub(super) fn crumb_list(&self) -> Vec<(String, std::path::PathBuf)> {
        let mut v = Vec::new();
        if self.at_pc() {
            v.push((self.label_of(&pc_dir()), pc_dir()));
            return v;
        }
        if self.at_bin() {
            v.push((self.label_of(&bin_dir()), bin_dir()));
            return v;
        }
        // `\\server` has no share, so it is no path with a prefix to take apart: This PC, then the server
        if let Some(server) = crate::files::unc_server(&self.dir) {
            let name = format!(r"\\{server}");
            return vec![(self.label_of(&pc_dir()), pc_dir()), (name, self.dir.clone())];
        }
        let mut acc = std::path::PathBuf::new();
        let mut first = true;
        for comp in self.dir.components() {
            acc.push(comp.as_os_str());
            match comp {
                std::path::Component::RootDir => {}
                std::path::Component::Prefix(p) => {
                    acc.push("\\");
                    if first {
                        v.push((self.label_of(&pc_dir()), pc_dir()));
                    }
                    // a share sits under its server: `\\server` is a step of its own, where the shares are listed (#764)
                    if let std::path::Prefix::UNC(server, _) = p.kind() {
                        let name = format!(r"\\{}", server.to_string_lossy());
                        v.push((name.clone(), std::path::PathBuf::from(name)));
                    }
                    let root = acc.clone();
                    let label = self.places.drives.iter().find(|d| d.root == root).map_or_else(|| p.as_os_str().to_string_lossy().into_owned(), |d| d.label.clone());
                    v.push((label, root));
                }
                _ => v.push((comp.as_os_str().to_string_lossy().into_owned(), acc.clone())),
            }
            first = false;
        }
        v
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the sidebar

    fn sidebar(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        c.fill(r, 0.0, SIDE);
        c.fill(Rect::new(r.x + r.w - 1.0, r.y, 1.0, r.h), 0.0, ink(0.05));
        let nd = self.places.drives.len();
        let (own, listed) = self.own_pins();
        let stock = self.places.quick.len() - own;
        // a heading and a row have 1 under them, a line between two groups has 9 over it and 10 under it
        let pins_h = if own > 0 { SIDE_LINE_H + 29.0 + listed.len() as f32 * 33.0 } else { 0.0 };
        let content_h = 10.0 + 29.0 + stock as f32 * 33.0 + pins_h + SIDE_LINE_H + 33.0 + nd as f32 * 54.0 + 33.0 + SIDE_LINE_H + 33.0 + 10.0;
        let mut side = std::mem::take(&mut self.side);
        let pc_cur = self.at_pc() && !self.searching();
        let bin_cur = self.at_bin();
        let (dir, searching) = (self.dir.clone(), self.searching());
        let hl = self.drop_hl.clone();
        let mut places_geo: Vec<(Rect, std::path::PathBuf)> = Vec::new();
        let mut unpin = None;
        if let Some((_, since)) = self.pin_new.as_mut().filter(|n| n.1 == 0) {
            *since = f.now;
        }
        scroll(c, f, ID_SIDE, r, &mut side, content_h, |c, f, v| {
            let x = r.x + 8.0;
            let wd = r.w - 16.0 - 1.0;
            let mut y = 10.0;
            c.text_fit(t!("Быстрый доступ", "Quick access", ja: "クイック アクセス", pt: "Acesso rápido", zh: "快速访问"), Rect::new(x + 10.0, v.at(y) + HEAD_DY, wd - 20.0, 28.0), Font::new(12.0, 500), T3, Align::Start);
            y += 29.0;
            let line = |c: &mut Canvas<'_>, y: &mut f32| {
                c.fill(Rect::new(x + 10.0, v.at(*y + 9.0), wd - 20.0, 1.0), 0.0, ink(0.09));
                *y += SIDE_LINE_H;
            };
            let mut row = |c: &mut Canvas<'_>, f: &mut Frame<'_>, y: &mut f32, i: usize| {
                let b = Rect::new(x, v.at(*y), wd, 32.0);
                *y += 33.0;
                if self.place_row(c, f, i, b) {
                    unpin = Some(i);
                }
                places_geo.push((b, self.places.quick[i].path.clone()));
            };
            for i in 0..stock {
                row(c, f, &mut y, i);
            }
            // the user's own pins: a group that folds, and is not there when there are none
            if own > 0 {
                line(c, &mut y);
                self.pins_head(c, f, own, Rect::new(x, v.at(y), wd, 28.0));
                y += 29.0;
                for &i in &listed {
                    row(c, f, &mut y, i);
                }
            }
            line(c, &mut y);
            let b = Rect::new(x, v.at(y), wd, 32.0);
            y += 33.0;
            let hot = f.item(ID_PC, b);
            f.hand();
            plate(c, b, pc_cur, hot.hover, false);
            c.icon("M3 4h18v12H3zM8 20h8M12 16v4", (b.x + 10.0 + 8.0, b.cy()), 16.0, 1.9, if pc_cur { accent() } else { T3 }, 0.0);
            c.text_fit(&self.label_of(&pc_dir()), Rect::new(b.x + 36.0, b.y, b.w - 46.0, b.h), BODY_M, if pc_cur { T1 } else { T2 }, Align::Start);
            for (i, d) in self.places.drives.iter().enumerate() {
                let b = Rect::new(x, v.at(y), wd, 53.0);
                y += 54.0;
                let cur = dir == d.root && !searching;
                let hot = f.item(ID_DRIVE + i as Id, b);
                f.hand();
                f.tip(format!("{} \u{00B7} {}", tf!("{} из {}", "{} of {}", ja: "{} / {}", pt: "{} de {}", zh: "{} / {}", text::free_text(d.free), text::gb(d.total)), d.fs));
                let drop = matches!(&hl, Some(DropAt::Place(q)) if *q == d.root);
                plate(c, b, cur, hot.hover, drop);
                let icol = if cur { accent() } else { T3 };
                c.icon(drive_glyph(d.kind), (b.x + 10.0 + 8.0, b.y + 8.0 + 8.0), 16.0, 1.9, icol, 0.0);
                let name_w = b.w - 36.0 - 10.0 - if d.removable { 16.0 } else { 0.0 };
                c.text_fit(&d.label, Rect::new(b.x + 36.0, b.y + 7.0, name_w, 18.0), BODY_M, if cur { T1 } else { T2 }, Align::Start);
                if d.removable {
                    let eb = Rect::new(b.x + b.w - 10.0 - 22.0 + 6.0, b.y + 7.0 - 2.0, 22.0, 22.0);
                    let eh = f.item(ID_EJECT + i as Id, eb);
                    f.hand();
                    f.tip(t!("Извлечь", "Eject", ja: "取り出し", pt: "Ejetar", zh: "弹出"));
                    c.fill(eb, 6.0, ink(0.08 * eh.hover));
                    c.icon("M5 14h14L12 6zM5 18.5h14", (eb.cx(), eb.cy()), 13.0, 2.2, T2, 0.0);
                }
                // the bar of how full it is, and the free space
                let used = d.used_pct();
                let free = text::free_text(d.free);
                let fw = c.measure(&free, Font::new(11.5, 400).tabular()).ceil();
                let by = b.y + 7.0 + 18.0 + 6.0;
                let track = Rect::new(b.x + 36.0, by + 5.5, b.w - 36.0 - 10.0 - 8.0 - fw, 3.0);
                c.fill(track, 2.0, ink(0.10));
                let fill_w = f.tween(ID_DRIVE + i as Id, 8, track.w * used as f32 / 100.0, 500, EASE);
                c.fill(Rect::new(track.x, track.y, fill_w, 3.0), 2.0, look::bar_colour(used));
                c.text(&free, Rect::new(track.x + track.w + 8.0, by, fw + 2.0, 14.0), Font::new(11.5, 400).tabular(), look::free_colour(used, T3), Align::End);
                places_geo.push((b, d.root.clone()));
            }
            // "Map network drive…" ends the drives: Windows' own dialog (#23)
            let b = Rect::new(x, v.at(y), wd, 32.0);
            y += 33.0;
            let hot = f.item(ID_MAPDRIVE, b);
            f.hand();
            let map = t!("Подключить сетевой диск…", "Map network drive…", ja: "ネットワーク ドライブの割り当て…", pt: "Mapear unidade de rede…", zh: "映射网络驱动器…");
            f.tip(map); // the pane is narrow: the whole of it when it does not fit
            plate(c, b, false, hot.hover, false);
            c.icon(PLUS, (b.x + 10.0 + 8.0, b.cy()), 16.0, 1.9, T3, 0.0);
            c.text_fit(map, Rect::new(b.x + 36.0, b.y, b.w - 46.0, b.h), BODY_M, T2, Align::Start);
            // the Recycle Bin closes the list
            line(c, &mut y);
            let b = Rect::new(x, v.at(y), wd, 32.0);
            let hot = f.item(ID_BIN, b);
            f.hand();
            plate(c, b, bin_cur, hot.hover, false);
            c.icon(BIN_IC, (b.x + 10.0 + 8.0, b.cy()), 16.0, 1.9, if bin_cur { accent() } else { T3 }, 0.0);
            c.text_fit(&self.label_of(&bin_dir()), Rect::new(b.x + 36.0, b.y, b.w - 46.0, b.h), BODY_M, if bin_cur { T1 } else { T2 }, Align::Start);
        });
        self.side = side;
        self.geo.places = places_geo;
        self.geo.unpin = unpin;
    }

    /// The heading of the user's own pins: their number, and a chevron that shows with the pointer, the focus, and while the group is
    /// folded.
    fn pins_head(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, n: usize, b: Rect) {
        let hot = f.focusable(ID_PINS, b);
        f.hand();
        if hot.focus {
            c.ring(b.inset(-1.0), 9.0, 2.0, look_ring());
        }
        let col = T3.mix(T1, hot.hover);
        let font = Font::new(12.0, 500);
        let label = t!("Закреплённые", "Pinned", ja: "ピン留め", pt: "Fixadas", zh: "已固定");
        let n = n.to_string();
        let nw = c.measure(&n, font.tabular()).ceil();
        let room = b.w - 20.0 - 6.0 - nw - 6.0 - 12.0;
        let lw = c.measure(label, font).min(room);
        c.text_fit(label, Rect::new(b.x + 10.0, b.y + HEAD_DY, lw + 1.0, b.h), font, col, Align::Start);
        c.text(&n, Rect::new(b.x + 10.0 + lw + 6.0, b.y + HEAD_DY, nw + 2.0, b.h), font.tabular(), T4, Align::Start);
        let turn = f.tween(ID_PINS, 2, if self.pins_folded { -90.0 } else { 0.0 }, 200, EASE);
        let seen = f.tween(ID_PINS, 3, f32::from(self.pins_folded || hot.focus || f.hover == Some(ID_PINS)), 160, EASE);
        c.icon(FOLD, (b.x + b.w - 10.0 - 6.0, b.cy()), 12.0, 2.4, col.fade(seen), turn);
    }

    /// One row of Quick access or of the pins under it, in the box `b`. True when its "Unpin" can be seen.
    fn place_row(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, i: usize, b: Rect) -> bool {
        let p = &self.places.quick[i];
        let (own, cur) = (p.own(), self.place_cur(i));
        let (id, un) = (ID_PLACE + i as Id, ID_UNPIN + i as Id);
        let hot = if own { f.focusable(id, b) } else { f.item(id, b) };
        f.hand();
        if own {
            f.tip(p.path.to_string_lossy().into_owned());
        }
        let held = self.pin_press.filter(|_| self.pin_moved).map(|p| p.0);
        // the button stands over the end of the row
        let ub = Rect::new(b.x + b.w - 28.0, b.y + 4.0, 24.0, 24.0);
        let uh = if own { f.focusable(un, ub) } else { Default::default() };
        let seen = own && held.is_none() && (uh.focus || f.hover == Some(id) || f.hover == Some(un));
        // the folder that was pinned last slides in
        let t = match &self.pin_new {
            Some((q, since)) if *q == p.path && !f.still() => (f.now.saturating_sub(*since) as f32 / 300.0).min(1.0),
            _ => 1.0,
        };
        if t < 1.0 {
            f.due(f.now + 8);
        }
        let e = EASE.ease(t);
        c.faded(e, |c| {
            c.transformed(b.cx(), b.cy(), 1.0, -8.0 * (1.0 - e), 0.0, |c| {
                plate(c, b, cur, hot.hover, matches!(&self.drop_hl, Some(DropAt::Place(q)) if *q == p.path));
                if held == Some(i) {
                    c.ring(b, 8.0, 1.0, accent().alpha(0.5)); // the pin in the hand
                }
                let col = if cur { T1 } else { T2 };
                if own {
                    plates_icon(c, IconKind::Folder(None), (b.x + 18.5, b.cy() + 0.5), 17.0);
                    c.text_fit(&p.title, Rect::new(b.x + 36.5, b.y, b.w - 36.5 - if seen { 32.0 } else { 10.0 }, b.h), BODY_M, col, Align::Start);
                } else {
                    c.icon(place_glyph(p.icon), (b.x + 10.0 + 8.0, b.cy()), 16.0, 1.9, if cur { accent() } else { T3 }, 0.0);
                    c.text_fit(&p.title, Rect::new(b.x + 10.0 + 16.0 + 10.0, b.y, b.w - 46.0, b.h), BODY_M, col, Align::Start);
                }
            });
        });
        if hot.focus {
            c.ring(b.inset(-1.0), 9.0, 2.0, look_ring());
        }
        if own {
            f.hand();
            f.tip(t!("Открепить", "Unpin", ja: "ピン留めを解除", pt: "Desafixar", zh: "取消固定"));
            let k = f.tween(un, 2, f32::from(seen), 140, EASE);
            c.fill(ub, 6.0, ink(0.12 * uh.hover * k));
            c.icon(UNPIN, (ub.cx(), ub.cy()), 14.0, 2.0, T2.mix(T1, uh.hover).fade(k), 0.0);
            if uh.focus {
                c.ring(ub.inset(-1.0), 7.0, 2.0, look_ring());
            }
        }
        // the gap the pin in the hand would land in: a line in the accent colour between two rows of its group
        if let (Some(gap), Some(k)) = (self.pin_gap, held) {
            let g = self.pin_group(k);
            if gap == i && g.contains(&i) {
                c.fill(Rect::new(b.x + 6.0, b.y - 1.5, b.w - 12.0, 2.0), 1.0, accent());
            } else if gap == i + 1 && gap == g.end {
                c.fill(Rect::new(b.x + 6.0, b.y + b.h + 0.5, b.w - 12.0, 2.0), 1.0, accent());
            }
        }
        seen
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the content: header, rows or tiles, status, empty

    fn content(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        // a click on empty space is the content's (its menu, clearing the selection)
        f.item(ID_CONTENT, r);
        let mut y = r.y;
        if self.searching() {
            c.fill(Rect::new(r.x, y + INFO_H - 1.0, r.w, 1.0), 0.0, ink(0.05));
            c.icon(SEARCH_IC, (r.x + 20.0 + 6.5, y + INFO_H / 2.0), 13.0, 2.2, T3, 0.0);
            // where to look: chips at the right end of the line, the one the results are of lit
            let mut x = r.x + r.w - 12.0;
            for (i, (s, label)) in self.scopes().into_iter().enumerate().rev() {
                let font = Font::new(12.0, 500);
                let cw = c.measure(&label, font).ceil() + 20.0;
                x -= cw;
                let b = Rect::new(x, y + (INFO_H - 1.0 - 26.0) / 2.0, cw, 26.0);
                let hot = f.focusable(ID_SCOPE + i as Id, b);
                f.hand();
                let on = self.looked == Some(s);
                c.fill(b, 7.0, ink(if on { 0.10 } else { 0.06 * hot.hover }));
                c.text(&label, b, font, if on { T1 } else { T2 }, Align::Center);
                if hot.focus {
                    c.ring(b.inset(-1.0), 8.0, 2.0, look_ring());
                }
                x -= 2.0;
            }
            let room = (x - (r.x + 41.0) - 8.0).max(0.0);
            c.text_fit(&self.search_info, Rect::new(r.x + 20.0 + 13.0 + 8.0, y, room, INFO_H), SMALL, T3, Align::Start);
            y += INFO_H;
        }
        let status_y = r.y + r.h - STATUS_H;
        let panel_h = self.job_panel(c, f, r, status_y);
        let area = Rect::new(r.x, y, r.w, status_y - panel_h - y);
        // what slides in when the folder changes
        if self.nav_fresh {
            self.nav_fresh = false;
            self.nav_at = f.now;
        }
        let age = f.now.saturating_sub(self.nav_at) as f32;
        let t = if self.nav_at == 0 || f.still() { 1.0 } else { (age / 260.0).clamp(0.0, 1.0) };
        let e = EASE.ease(t);
        if t < 1.0 {
            f.due(f.now + 8);
        }
        // a narrow window keeps the name readable and the size in sight: the third column goes (the widths of the user come back after)
        let fixed: f32 = self.cols.cols[1..].iter().map(|k| k.w).sum();
        let kept = (self.view == View::List && !self.at_pc() && r.w - 28.0 - fixed < self.cols.cols[0].min).then(|| {
            let k = &mut self.cols;
            let kept = (k.cols[1].w, k.cols[2].w, k.cols[3].w, std::mem::take(&mut k.cols[2].title), k.sort);
            (k.cols[1].w, k.cols[2].w, k.cols[3].w) = (kept.0.min(136.0), 0.0, kept.2.min(80.0));
            k.sort = k.sort.filter(|s| s.0 != 2);
            kept
        });
        let list_area = if self.view == View::List {
            let head = Rect::new(area.x, area.y, area.w, HEAD_H);
            columns(c, f, ID_COLS, head, &self.cols, 14.0);
            Rect::new(area.x, area.y + HEAD_H, area.w, area.h - HEAD_H)
        } else {
            area
        };
        let (dx, op) = (14.0 * (1.0 - e), e);
        c.faded(op, |c| {
            c.transformed(list_area.cx(), list_area.cy(), 1.0, dx, 0.0, |c| {
                if self.view == View::List {
                    self.rows_list(c, f, list_area);
                } else {
                    self.tiles(c, f, list_area);
                }
            });
        });
        if let Some((a, b, d, title, sort)) = kept {
            let k = &mut self.cols;
            (k.cols[1].w, k.cols[2].w, k.cols[3].w, k.cols[2].title, k.sort) = (a, b, d, title, sort);
        }
        if self.rows.is_empty() {
            // the box the mockup centres it in: under the header (34) and the search line (36), 30 above the window's bottom
            let top = r.y + if self.view == View::List { 34.0 } else { 0.0 } + if self.searching() { 36.0 } else { 0.0 };
            self.empty_state(c, f, Rect::new(r.x, top, r.w, r.y + r.h - 30.0 - panel_h - top));
        }
        self.paint_status(c, f, Rect::new(r.x, status_y, r.w, STATUS_H));
    }

    fn rows_list(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        let mut list = std::mem::take(&mut self.list);
        self.geo.list = r;
        self.geo.rows_per_page = (((r.h - 16.0) / (ROW_H + 1.0)).floor() as usize).max(1);
        let lay = self.cols.layout(r.w - 28.0);
        let heads = self.headings();
        let head_info: Vec<(String, usize)> = self.heads.iter().map(|h| (h.label.clone(), h.count)).collect();
        let n = self.rows.len();
        let pc = self.at_pc();
        let hits = self.searching();
        let single = list.sel.len() == 1;
        let hl_row = match &self.drop_hl {
            Some(DropAt::Row(i, _) | DropAt::Program(i, _)) => Some(*i),
            _ => None,
        };
        let clock = self.clock;
        let size_cols = self.cols.cols.len();
        let _ = size_cols;
        let mut want: Vec<usize> = Vec::new();
        let mut vis: Vec<(Rect, usize)> = Vec::new();
        let dir = self.dir.clone();
        {
            let Fm { rows, drives, bin, places, thumbs, ren, launch, clip, .. } = self;
            let starting = launch.starting(f.now);
            let kinds = |i: usize| row_kind(rows, drives, bin, places, &dir, pc, i);
            list_grouped(
                c,
                f,
                ID_LIST,
                r,
                &mut list,
                n,
                ROW_H,
                GROUP_H,
                &heads,
                &ListLook::ROWS,
                |c, _f, k, rect| head_text(c, rect, &head_info[k].0, head_info[k].1),
                |c, f, i, rect, st| {
                  let mark = if clip.is_empty() { Mark::None } else { clip.mark(&dir.join(&rows[i].name)) };
                  cued(c, mark, rect, 8.0, |c| {
                    let row = &rows[i];
                    let x0 = rect.x + 6.0;
                    vis.push((rect, i));
                    // something was asked to start: the pointer over the rows is the arrow with the little wheel, and the row being started waits
                    if starting {
                        f.cursor(Cursor::Working);
                    }
                    let waiting = starting && launch.is_starting(&dir.join(&row.name), f.now);
                    if waiting {
                        c.ring(rect, 8.0, 1.5, accent().alpha(0.8));
                    }
                    if hl_row == Some(i) {
                        c.fill(rect, 8.0, accent().alpha(0.14));
                        c.ring(rect, 8.0, 1.5, accent());
                    } else if st.selected && single {
                        c.ring(rect, 8.0, 1.0, accent().alpha(0.45));
                    }
                    // the name cell: icon, name
                    let ic = (x0 + 8.0 + 11.0, rect.cy());
                    let path = dir.join(&row.name);
                    let mut shown = false;
                    if !pc && !row.dir {
                        if thumbs.contains_key(&path) {
                            let is_icon = thumbs.get(&path).is_some_and(|t| t.icon);
                            if let Some(pic) = picture_of(c, thumbs, &path) {
                                show(c, pic, is_icon, Rect::new(ic.0 - 11.0, ic.1 - 11.0, 22.0, 22.0), 4.0);
                                shown = true;
                            }
                        } else {
                            want.push(i);
                        }
                    }
                    if !shown {
                        look::icon(c, kinds(i), ic, 22.0, 1.6, false);
                    }
                    let name_x = x0 + 8.0 + 22.0 + 10.0;
                    let name_w = (lay[0].1 - 8.0 - 22.0 - 10.0 - 8.0).max(10.0);
                    let name = if pc {
                        drives.get(i).map_or_else(String::new, |d| d.label.clone())
                    } else if let Some(b) = bin.get(i) {
                        b.name()
                    } else if hits {
                        display_name(&std::path::Path::new(&row.name).file_name().map_or_else(|| row.name.clone(), |n| n.to_string_lossy().into_owned()), row.dir).to_string()
                    } else {
                        display_name(&row.name, row.dir).to_string()
                    };
                    let renaming = ren.as_ref().is_some_and(|rn| rn.name == row.name) && !pc && st.cursor;
                    if renaming {
                        if let Some(rn) = ren.as_mut() {
                            let b = Rect::new(name_x - 6.0, rect.cy() - 13.0, name_w + 6.0, 26.0);
                            let shake = if rn.bad > 0 { (((f.now / 40) % 2) as f32 * 8.0 - 4.0) * f32::from(f.now % 480 < 240) } else { 0.0 };
                            c.transformed(b.cx(), b.cy(), 1.0, shake, 0.0, |c| {
                                c.fill(b, 6.0, WELL);
                                c.ring(b, 6.0, 1.5, accent());
                                let st = FieldStyle { font: BODY_M, bare: true, pad: 6.0, ..FieldStyle::INPUT };
                                field_with(c, f, ID_REN, b, &mut rn.field, "", &st);
                            });
                        }
                    } else {
                        c.text_fit(&name, Rect::new(name_x, rect.y, name_w, rect.h), BODY_M, if waiting { T3 } else { T1 }, Align::Start);
                    }
                    // the date (or the free space), the type, the size
                    let tab = BODY.tabular();
                    let (cx1, cw1) = (x0 + lay[1].0, lay[1].1);
                    if let Some(d) = drives.get(i).filter(|_| pc) {
                        let used = d.used_pct();
                        let free = text::free_text(d.free);
                        let fw = c.measure(&free, tab).ceil();
                        let track = Rect::new(cx1 + 8.0, rect.cy() - 2.0, (cw1 - 16.0 - 10.0 - fw).max(20.0), 4.0);
                        c.fill(track, 2.0, ink(0.10));
                        c.fill(Rect::new(track.x, track.y, track.w * used as f32 / 100.0, 4.0), 2.0, look::bar_colour(used));
                        c.text(&free, Rect::new(track.x + track.w + 10.0, rect.y, fw + 2.0, rect.h), tab, look::free_colour(used, T2), Align::Start);
                    } else {
                        // (of an item of the bin: when it was deleted)
                        c.text_fit(&text::date(row.time, clock), Rect::new(cx1 + 8.0, rect.y, cw1 - 16.0, rect.h), tab, T2, Align::Start);
                    }
                    let (cx2, cw2) = (x0 + lay[2].0, lay[2].1);
                    let third = if pc {
                        drives.get(i).map_or_else(String::new, |d| kind_text(d.kind))
                    } else if let Some(b) = bin.get(i) {
                        b.from() // where it was deleted from
                    } else if hits {
                        let p = std::path::Path::new(&row.name).parent().map(Path::to_path_buf).unwrap_or_default();
                        let nm = p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
                        format!("{nm} \u{00B7} {}", p.display())
                    } else {
                        text::kind(&row.name, row.dir)
                    };
                    if cw2 > 16.0 {
                        c.text_fit(&third, Rect::new(cx2 + 8.0, rect.y, cw2 - 16.0, rect.h), BODY, T3, Align::Start);
                    }
                    let (cx3, cw3) = (x0 + lay[3].0, lay[3].1);
                    let size = if pc {
                        drives.get(i).map_or_else(String::new, |d| text::gb(d.total))
                    } else if row.dir && row.size == 0 {
                        String::new()
                    } else {
                        crate::size_text(row.size)
                    };
                    c.text_fit(&size, Rect::new(cx3 + 8.0, rect.y, cw3 - 16.0, rect.h), tab, T2, Align::End);
                  });
                },
            );
        }
        self.list = list;
        self.geo.rows = vis;
        for i in want {
            self.want_picture(i, 64);
        }
    }

    fn tiles(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        let mut list = std::mem::take(&mut self.list);
        self.geo.list = r;
        let n = self.rows.len();
        let pc = self.at_pc();
        let hits = self.searching();
        let dir = self.dir.clone();
        let hl_row = match &self.drop_hl {
            Some(DropAt::Row(i, _) | DropAt::Program(i, _)) => Some(*i),
            _ => None,
        };
        let mut want: Vec<usize> = Vec::new();
        let mut vis: Vec<(Rect, usize)> = Vec::new();
        let single = list.sel.len() == 1;
        // the size of the tiles (Ctrl+wheel): the icon and the picture grow with it, the type of the name does not
        let size = &super::zoom::TILES[self.tile];
        let (k, pad, radius) = (size.k, size.pad, size.radius);
        let look = ListLook { gap: size.gap, radius, ..ListLook::TILES };
        let heads = self.headings();
        let head_info: Vec<(String, usize)> = self.heads.iter().map(|h| (h.label.clone(), h.count)).collect();
        let cols = {
            let Fm { rows, drives, bin, places, thumbs, ren, launch, clip, .. } = self;
            let starting = launch.starting(f.now);
            grid_grouped(c, f, ID_LIST, r, &mut list, n, size.w, size.h, GROUP_H, &heads, &look, size.line_gap, |c, _f, k, rect| head_text(c, rect, &head_info[k].0, head_info[k].1), |c, f, i, rect, st| {
              let mark = if clip.is_empty() { Mark::None } else { clip.mark(&dir.join(&rows[i].name)) };
              cued(c, mark, rect, radius, |c| {
                let row = &rows[i];
                vis.push((rect, i));
                if starting {
                    f.cursor(Cursor::Working);
                    if launch.is_starting(&dir.join(&row.name), f.now) {
                        c.ring(rect, radius, 1.5, accent().alpha(0.8));
                    }
                }
                if hl_row == Some(i) {
                    c.fill(rect, radius, accent().alpha(0.14));
                    c.ring(rect, radius, 1.5, accent());
                } else if st.selected && single {
                    c.ring(rect, radius, 1.0, accent().alpha(0.45));
                }
                // the icon lifts a little under the pointer
                let lift = -2.0 * st.hover;
                let path = dir.join(&row.name);
                let name = if pc {
                    drives.get(i).map_or_else(String::new, |d| d.label.clone())
                } else if let Some(b) = bin.get(i) {
                    b.name()
                } else if hits {
                    display_name(&std::path::Path::new(&row.name).file_name().map_or_else(|| row.name.clone(), |n| n.to_string_lossy().into_owned()), row.dir).to_string()
                } else {
                    display_name(&row.name, row.dir).to_string()
                };
                let renaming = ren.as_ref().is_some_and(|rn| rn.name == row.name) && !pc && st.cursor;
                let nfont = Font::new(12.0, 500);
                let name_lines = if renaming || size.beside { 1 } else { c.lines(&name, nfont, rect.w - 2.0 * pad).clamp(1, 2) };
                let has_pic = !pc && !row.dir && thumbs.contains_key(&path);
                let pic_h = if has_pic { 54.0 * k } else { 56.0 * k };
                let name_h = if renaming { 22.0 } else { name_lines as f32 * 15.6 };
                let block = pic_h + if size.beside { 0.0 } else { size.inner + name_h + if pc { size.inner + 3.0 } else { 0.0 } };
                let top = rect.y + ((rect.h - block) / 2.0).max(4.0);
                // the icon stands over the name, or before it
                let pic_w = if has_pic && thumbs.get(&path).is_some_and(|t| !t.icon) { 72.0 * k } else { 56.0 * k };
                let mid = if size.beside { rect.x + pad + pic_w / 2.0 } else { rect.cx() };
                let centre = (mid, top + 28.0 * k + lift);
                let mut shown = false;
                if !pc && !row.dir {
                    if thumbs.contains_key(&path) {
                        let is_icon = thumbs.get(&path).is_some_and(|t| t.icon);
                        if let Some(pic) = picture_of(c, thumbs, &path) {
                            if is_icon {
                                show(c, pic, true, Rect::new(mid - 28.0 * k, top + lift, 56.0 * k, 56.0 * k), 0.0);
                            } else {
                                let b = Rect::new(mid - 36.0 * k, top + lift, 72.0 * k, 54.0 * k);
                                c.shadow(b, 6.0 * k, 4.0 * k, 12.0 * k, Rgba::css(0, 0, 0, 0.3));
                                show(c, pic, false, b, 6.0 * k);
                            }
                            shown = true;
                        }
                    } else {
                        want.push(i);
                    }
                }
                if !shown {
                    look::icon(c, row_kind(rows, drives, bin, places, &dir, pc, i), centre, 56.0 * k, 1.25, !size.beside);
                }
                // the box of the name
                let nx = if size.beside { rect.x + pad + pic_w + size.inner } else { rect.x + pad };
                let tw = rect.x + rect.w - pad - nx;
                let ty = if size.beside { rect.cy() - name_h / 2.0 } else { top + pic_h + size.inner };
                if renaming {
                    if let Some(rn) = ren.as_mut() {
                        let b = Rect::new(nx, ty, tw, 22.0);
                        c.fill(b, 5.0, WELL);
                        c.ring(b, 5.0, 1.5, accent());
                        let st = FieldStyle { font: Font::new(12.0, 500), bare: true, pad: 4.0, ..FieldStyle::INPUT };
                        field_with(c, f, ID_REN, b, &mut rn.field, "", &st);
                    }
                } else {
                    if name_lines <= 1 {
                        c.text_fit(&name, Rect::new(nx, ty, tw, 15.6), nfont, T1, if size.beside { Align::Start } else { Align::Center });
                    } else {
                        c.text_wrapped_centred(&name, Rect::new(nx, ty, tw, 31.2), nfont, T1, 15.6, 2);
                    }
                }
                if let Some(d) = drives.get(i).filter(|_| pc && !size.beside) {
                    let tr = Rect::new(rect.cx() - rect.w * 0.4, ty + name_h + size.inner, rect.w * 0.8, 3.0);
                    c.fill(tr, 2.0, ink(0.10));
                    c.fill(Rect::new(tr.x, tr.y, tr.w * d.used_pct() as f32 / 100.0, 3.0), 2.0, look::bar_colour(d.used_pct()));
                }
              });
            })
        };
        let _ = cols;
        self.list = list;
        self.geo.lines_per_page = (((r.h - 12.0) / (size.h + size.line_gap)).floor() as usize).max(1);
        self.geo.rows = vis;
        for i in want {
            self.want_picture(i, super::zoom::thumb_px(self.tile));
        }
    }

    fn empty_state(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        let (title, sub, btn, kind): (String, String, Option<&str>, IconKind) = if self.at_bin() && self.bin_wait && self.bin_all.is_empty() {
            (
                t!("Чтение…", "Reading\u{2026}", ja: "読み込んでいます…", pt: "Lendo\u{2026}", zh: "正在读取…").into(),
                t!("Открываем Корзину", "Opening the Recycle Bin", ja: "ごみ箱を開いています", pt: "Abrindo a Lixeira", zh: "正在打开回收站").into(),
                None,
                IconKind::Bin,
            )
        } else if self.at_bin() && !self.bin_filtering() {
            (
                t!("Корзина пуста", "Recycle Bin is empty", ja: "ごみ箱は空です", pt: "A Lixeira está vazia", zh: "回收站为空").into(),
                t!("Удалённые файлы ждут здесь, пока не исчезнут насовсем", "Deleted files wait here before they are gone for good", ja: "削除したファイルは、完全に消えるまでここに残ります", pt: "Os arquivos excluídos esperam aqui antes de sumir de vez", zh: "删除的文件会先留在这里，之后才会彻底消失").into(),
                None,
                IconKind::Bin,
            )
        } else if self.at_bin() {
            (
                t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到").into(),
                tf!("В корзине нет ничего с «{}»", "Nothing in the Recycle Bin matches \u{201C}{}\u{201D}", ja: "ごみ箱に「{}」に一致する項目はありません", pt: "Nada na Lixeira corresponde a \u{201C}{}\u{201D}", zh: "回收站中没有与「{}」匹配的项目", self.bin_filter),
                Some(t!("Очистить поиск", "Clear search", ja: "検索をクリア", pt: "Limpar pesquisa", zh: "清除搜索")),
                IconKind::Bin,
            )
        } else if self.search_wait {
            (
                t!("Поиск…", "Searching\u{2026}", ja: "検索しています…", pt: "Procurando\u{2026}", zh: "正在搜索…").into(),
                self.looking_text(),
                None,
                IconKind::Folder(None),
            )
        } else if self.searching() {
            (
                t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到").into(),
                self.nowhere_text(),
                Some(t!("Очистить поиск", "Clear search", ja: "検索をクリア", pt: "Limpar pesquisa", zh: "清除搜索")),
                IconKind::Folder(None),
            )
        } else {
            (
                t!("Эта папка пуста", "This folder is empty", ja: "このフォルダーは空です", pt: "Esta pasta está vazia", zh: "此文件夹为空").into(),
                t!("Перетащите сюда файлы или создайте новое", "Drop files here or create something new", ja: "ここにファイルをドロップするか、新規作成してください", pt: "Solte arquivos aqui ou crie algo novo", zh: "将文件拖到此处或新建").into(),
                if self.in_zip() || self.at_pc() { None } else { Some(t!("Новая папка", "New folder", ja: "新しいフォルダー", pt: "Nova pasta", zh: "新建文件夹")) },
                self.icon_of_dir(&self.dir.clone()),
            )
        };
        // centred in the box, as a column: the icon, the title, the line under it, the button
        let btn_h = if btn.is_some() { 6.0 + 10.0 + 32.0 } else { 0.0 };
        let total = 56.0 + 10.0 + 19.0 + 10.0 + 16.0 + btn_h;
        let y0 = r.y + (r.h - total) / 2.0;
        c.faded(0.55, |c| plates_icon(c, kind, (r.cx(), y0 + 28.0), 56.0));
        // something is being read: a ring turns before the title
        let turn = if self.search_wait || (self.at_bin() && self.bin_wait) { 14.0 + 10.0 } else { 0.0 };
        let tf = Font::new(15.0, 600);
        c.text(&title, Rect::new(r.x + turn, y0 + 56.0 + 10.0, r.w - turn, 19.0), tf, T1, Align::Center);
        if turn > 0.0 {
            let at = (r.cx() + turn / 2.0 - c.measure(&title, tf) / 2.0 - 10.0 - 7.0, y0 + 56.0 + 10.0 + 9.5);
            c.ring(Rect::new(at.0 - 7.0, at.1 - 7.0, 14.0, 14.0), 7.0, 2.0, ink(0.18));
            c.arc(at, 6.0, 225.0 + if f.still() { 0.0 } else { (f.now % 800) as f32 * 0.45 }, 90.0, 2.0, accent());
            if !f.still() {
                f.due(f.now + 16);
            }
        }
        c.text_fit(&sub, Rect::new(r.x + 20.0, y0 + 56.0 + 10.0 + 19.0 + 10.0, r.w - 40.0, 16.0), BODY, T3, Align::Center);
        if let Some(label) = btn {
            let w = c.measure(label, BODY_M).ceil() + 28.0;
            let b = Rect::new(r.cx() - w / 2.0, y0 + 56.0 + 10.0 + 19.0 + 10.0 + 16.0 + 16.0, w, 32.0);
            let hot = f.focusable(ID_EMPTY_BTN, b);
            f.hand();
            c.transformed(b.cx(), b.cy(), 1.0 - 0.03 * hot.press, 0.0, 0.0, |c| {
                c.fill(b, 9.0, ink(0.08 + 0.04 * hot.hover));
                c.text(label, b, BODY_M, T1, Align::Center);
            });
        }
    }

    fn paint_status(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        c.fill(Rect::new(r.x, r.y, r.w, 1.0), 0.0, ink(0.05));
        let r = Rect::new(r.x, r.y + 1.0, r.w, r.h - 1.0); // the text and the job are centred under the hairline
        let right = self.job_row(c, f, r);
        self.launch_shown = self.launch.starting(f.now);
        if self.launch_shown {
            let s = tf!("Запуск «{}»…", "Starting \u{201C}{}\u{201D}\u{2026}", ja: "「{}」を起動しています…", pt: "Iniciando \u{201C}{}\u{201D}\u{2026}", zh: "正在启动「{}」…", self.launch_name);
            c.text_fit(&s, Rect::new(r.x + 20.0, r.y, (right - r.x - 20.0).max(40.0), r.h), SMALL.tabular(), accent(), Align::Start);
            return;
        }
        let s = self.status();
        c.text_fit(&s, Rect::new(r.x + 20.0, r.y, (right - r.x - 20.0).max(40.0), r.h), SMALL.tabular(), T3, Align::Start);
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the preview

    fn preview(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) {
        c.fill(r, 0.0, SIDE);
        c.fill(Rect::new(r.x, r.y, 1.0, r.h), 0.0, ink(0.05));
        let full = Rect::new(r.x + r.w - PV_INNER, r.y, PV_INNER, r.h); // laid out at its own width, cut by the pane
        let one = self.one();
        c.clipped(r, |c| {
            let Some(i) = one else {
                let (t1, t2) = if self.list.sel.len() > 1 {
                    let bytes: u64 = self.list.sel.iter().filter_map(|&k| self.rows.get(k)).filter(|x| !x.dir).map(|x| x.size).sum();
                    (tf!("Выбрано: {}", "{} items selected", ja: "{} 個選択", pt: "{} itens selecionados", zh: "已选择 {} 项", self.list.sel.len()), tf!("Всего {}", "{} in total", ja: "合計 {}", pt: "{} no total", zh: "共 {}", crate::size_text(bytes)))
                } else {
                    let sub = if !self.rows.is_empty() { t!("Выберите файл, чтобы увидеть его здесь", "Select a file to see it here", ja: "ファイルを選択するとここに表示されます", pt: "Selecione um arquivo para vê-lo aqui", zh: "选择文件即可在此查看").into() } else if self.searching() || self.at_bin() { String::new() } else { t!("Пустая папка", "Empty folder", ja: "空のフォルダー", pt: "Pasta vazia", zh: "空文件夹").into() };
                    (self.label_of(&self.dir.clone()), sub)
                };
                c.text_fit(&t1, Rect::new(full.x + 18.0, r.cy() - 14.0, full.w - 36.0, 20.0), BODY_M, T2, Align::Center);
                c.text_fit(&t2, Rect::new(full.x + 18.0, r.cy() + 6.0, full.w - 36.0, 18.0), SMALL, T3, Align::Center);
                return;
            };
            let x = full.x + 18.0;
            let wd = full.w - 36.0;
            let mut y = r.y + 20.0;
            // the picture: a thumbnail, or the big icon
            let box_ = Rect::new(x, y, wd, 150.0);
            c.fill(box_, 12.0, ink(0.035));
            let path = self.row_path(i);
            let row_dir = self.rows[i].dir;
            let pc = self.at_pc();
            let kind = row_kind(&self.rows, &self.drives, &self.bin, &self.places, &self.dir, pc, i);
            let mut shown = false;
            if !pc && !row_dir {
                if self.thumbs.contains_key(&path) {
                    let is_icon = self.thumbs.get(&path).is_some_and(|t| t.icon);
                    if let Some(pic) = picture_of(c, &mut self.thumbs, &path) {
                        if is_icon {
                            show(c, pic, true, Rect::new(box_.cx() - 42.0, box_.cy() - 42.0, 84.0, 84.0), 0.0);
                        } else {
                            cover(c, pic, box_, 12.0);
                        }
                        shown = true;
                    }
                } else {
                    self.want_picture(i, 256);
                }
            }
            if !shown {
                look::icon(c, kind, (box_.cx(), box_.cy()), 84.0, 1.1, true);
            }
            y += 150.0 + 14.0;
            let name = self.shown_name(i);
            let nf = Font::new(15.0, 600);
            let lines = c.lines(&name, nf, wd).clamp(1, 3);
            let nh = lines as f32 * 19.5;
            c.text_wrapped(&name, Rect::new(x, y, wd, nh), nf, T1, 19.5, 3);
            y += nh + 3.0;
            let kind_s = if let Some(d) = self.drive(i) { kind_text(d.kind) } else if self.at_bin() { text::kind(&name, row_dir) } else { text::kind(&self.rows[i].name, row_dir) };
            c.text_fit(&kind_s, Rect::new(x, y, wd, 16.0), BODY, T3, Align::Start);
            y += 16.0 + 14.0;
            // the facts
            c.fill(Rect::new(x, y, wd, 1.0), 0.0, ink(0.06));
            y += 1.0 + 12.0;
            let facts = self.fact_rows(i);
            for (k, v) in facts {
                let kw = c.measure(&k, SMALL).ceil();
                c.text(&k, Rect::new(x, y, kw + 2.0, 15.0), SMALL, T3, Align::Start);
                c.text_fit(&v, Rect::new(x + kw + 12.0, y, (wd - kw - 12.0).max(10.0), 15.0), SMALL.tabular(), T1, Align::End);
                y += 15.0 + 8.0;
            }
            y += 14.0 - 8.0;
            // Open, and the "more" button
            let ob = Rect::new(x, y, wd - 32.0 - 6.0, 32.0);
            let hot = f.focusable(ID_PV_OPEN, ob);
            f.hand();
            c.transformed(ob.cx(), ob.cy(), 1.0 - 0.03 * hot.press, 0.0, 0.0, |c| {
                c.fill(ob, 9.0, ink(0.10 + 0.04 * hot.hover));
                let label = if self.at_bin() { t!("Восстановить", "Restore", ja: "元に戻す", pt: "Restaurar", zh: "还原") } else { t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开") };
                c.text(label, ob, BODY_M, T1, Align::Center);
            });
            let mb = Rect::new(ob.x + ob.w + 6.0, y, 32.0, 32.0);
            let mh = f.item(ID_PV_MORE, mb);
            f.hand();
            c.transformed(mb.cx(), mb.cy(), 1.0 - 0.03 * mh.press, 0.0, 0.0, |c| {
                c.fill(mb, 9.0, ink(0.08 + 0.04 * mh.hover));
                c.icon("M6 12h.01M12 12h.01M18 12h.01", (mb.cx(), mb.cy()), 16.0, 3.0, T2, 0.0);
            });
        });
    }

    /// The facts of the preview: what the design lists for a drive, a folder, a file.
    fn fact_rows(&mut self, i: usize) -> Vec<(String, String)> {
        let clock = self.clock;
        let mut v: Vec<(String, String)> = Vec::new();
        if let Some(d) = self.drive(i).cloned() {
            let used = d.total.saturating_sub(d.free);
            v.push((t!("Занято", "Used", ja: "使用済み", pt: "Usado", zh: "已用").into(), format!("{} \u{00B7} {}%", text::gb(used), d.used_pct())));
            v.push((t!("Свободно", "Free", ja: "空き", pt: "Livre", zh: "可用").into(), text::gb(d.free)));
            v.push((t!("Ёмкость", "Capacity", ja: "容量", pt: "Capacidade", zh: "容量").into(), text::gb(d.total)));
            v.push((t!("Файловая система", "File system", ja: "ファイル システム", pt: "Sistema de arquivos", zh: "文件系统").into(), d.fs));
            return v;
        }
        if self.at_bin() {
            return self.bin_facts(i);
        }
        let (row_dir, size, time, name) = {
            let r = &self.rows[i];
            (r.dir, r.size, r.time, r.name.clone())
        };
        let facts = self.facts_of(i);
        if row_dir {
            if let Some((d, n, more)) = facts.contains {
                let plus = if more { "+" } else { "" };
                let s = match (d, n) {
                    (0, 0) => t!("Пусто", "Empty", ja: "空", pt: "Vazio", zh: "空").to_string(),
                    (d, 0) => format!("{}{plus}", text::folders(d)),
                    (0, n) => format!("{}{plus}", text::files(n)),
                    (d, n) => format!("{}, {}{plus}", text::folders(d), text::files(n)),
                };
                v.push((t!("Содержит", "Contains", ja: "内容", pt: "Contém", zh: "包含").into(), s));
            }
            let total = if size > 0 { size } else { facts.size.unwrap_or(0) };
            if total > 0 {
                v.push((t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小").into(), crate::size_text(total)));
            }
        } else {
            v.push((t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小").into(), crate::size_text(size)));
        }
        v.push((t!("Изменён", "Modified", ja: "更新日時", pt: "Modificado", zh: "修改时间").into(), text::long_date(time, clock)));
        if let Some((w, h)) = facts.dims {
            v.push((t!("Размеры", "Dimensions", ja: "大きさ", pt: "Dimensões", zh: "尺寸").into(), format!("{w} \u{00D7} {h}")));
        }
        let place = if self.searching() { std::path::Path::new(&name).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() } else { self.dir.to_string_lossy().into_owned() };
        v.push((t!("Где", "Where", ja: "場所", pt: "Onde", zh: "位置").into(), place));
        v
    }
}

/// The plate of a place or a drive: the accent's tint when it is where we are, a faint one under the pointer, a ring when something is
/// about to be dropped on it.
fn plate(c: &mut Canvas<'_>, b: Rect, cur: bool, hover: f32, drop: bool) {
    if drop {
        c.fill(b, 8.0, accent().alpha(0.14));
        c.ring(b, 8.0, 1.5, accent());
    } else if cur {
        c.fill(b, 8.0, accent().alpha(0.16));
    } else {
        c.fill(b, 8.0, ink(0.05 * hover));
    }
}

/// The focus ring of the design.
pub(super) fn look_ring() -> Rgba {
    winrust_ui::widgets::look::focus_ring().fade(0.9)
}

/// Frame helper: a hint over an item (used for a tab's full name).
trait TipHint {
    fn tip_hint(&mut self, s: &str);
}

impl TipHint for Frame<'_> {
    fn tip_hint(&mut self, s: &str) {
        self.tip(s.to_string());
    }
}

