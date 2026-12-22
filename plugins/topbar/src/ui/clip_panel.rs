//! The clipboard history (Win+V), as the owner's board draws it: a 356 px card at the pointer with a head (the count, "Clear all",
//! the cross) and a list of cards, the newest first: a text of up to three lines, a link, code in a fixed-width face, or a
//! picture's preview, each with a caption and its two buttons (pin, remove). A click or Enter pastes into the window that was in
//! front (see `crate::hist::paste`); a right click opens the card's menu; the middle button and Delete remove; P pins; the
//! arrows move the selection; Esc closes the menu, then the card. With nothing copied yet the card says how to copy.

use std::cell::Cell;

use winrust_common::{t, tf};
use winrust_ui::widgets::look::{self, MENU_SOLID, RED, T1, T2, T3};

use super::anim::EASE;
use super::gfx::{Align, Canvas, Font, Gfx, Picture, Rect, Rgba};
use super::panel::{Along, Button, Content, Cx, Dir, Entry as Rise, Exit, Frame, Id, Look, Mods, Origin, Place, Pose, Shadow};
use crate::hist::{self, Body, Entry, Kind};

const W: f32 = 356.0;
const HEAD: f32 = 64.0;
/// The tallest the card gets (the list scrolls then), and its height with nothing in it.
const MAX_H: f32 = 474.0;
const EMPTY_H: f32 = 232.0;
/// A card is 328 wide; its text has 276 of it (12 before, then 8, the 26 px buttons and 6).
const CARD_W: f32 = 328.0;
const TEXT_W: f32 = 276.0;
const IMAGE_H: f32 = 108.0;
const MENU_W: f32 = 200.0;
const MENU_H: f32 = 104.0;

const CLEAR: i32 = 1;
const CLOSE: i32 = 2;
const MENU_OUT: i32 = 3;
const MENU: i32 = 10; // + row: paste, pin, remove
const ITEM: i32 = 1000; // + 4 * card, + 1 its pin, + 2 its cross

const ICON: &str = "M8 5h8a2.5 2.5 0 0 1 2.5 2.5v11A2.5 2.5 0 0 1 16 21H8a2.5 2.5 0 0 1-2.5-2.5v-11A2.5 2.5 0 0 1 8 5zM9 5V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v1M9 11h6M9 15h4";
const CROSS: &str = "M6 6l12 12M18 6L6 18";
const PIN: &str = "M9 3.5h6l-1 5.5 3.5 3v2H6.5v-2L10 9zM12 14v6.5";
const LINK: &str = "M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1";
const CODE: &str = "M8.5 8l-4 4 4 4M15.5 8l4 4-4 4";
const TEXT: &str = "M5 6.5h14M5 11h14M5 15.5h9";
const IMAGE: &str = "M6 4.5h12a2.5 2.5 0 0 1 2.5 2.5v10a2.5 2.5 0 0 1-2.5 2.5H6A2.5 2.5 0 0 1 3.5 17V7A2.5 2.5 0 0 1 6 4.5zM3.5 16l5-5 4 4 2.5-2.5 5.5 5.5";
const PASTE: &str = "M9 4h6v3H9zM7 5.5H5.5V20h13V5.5H17M9 13l3 3 3-3M12 9v7";
const BIN: &str = "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13";

const BODY: Font = Font::new(13.0, 400);
const KBD: Font = Font::new(11.5, 500);

/// What is laid out once per card: its height, and its text as the card shows it.
struct Row {
    h: f32,
    kind: Kind,
    text: String,
    /// The lines of code (a fixed-width face is wrapped by us).
    mono: Vec<String>,
}

/// `s` in lines of at most `per` characters, broken at spaces where there are any, at most three; what is left ends in an ellipsis.
pub(crate) fn wrap(s: &str, per: usize) -> Vec<String> {
    let per = per.max(4);
    let mut lines: Vec<String> = vec![String::new()];
    for word in s.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let cur = lines.last_mut().unwrap();
            let used = cur.chars().count();
            let room = per - used.min(per);
            let need = word.len() + usize::from(used > 0);
            if need <= room {
                if used > 0 {
                    cur.push(' ');
                }
                cur.extend(word.iter());
                break;
            }
            if used == 0 {
                // a word longer than a line is cut (`word-break: break-word`)
                cur.extend(word.drain(..per));
            }
            lines.push(String::new());
        }
    }
    if lines.len() > 3 {
        lines.truncate(3);
        let last = &mut lines[2];
        *last = last.chars().take(per - 1).collect::<String>() + "…";
    }
    lines
}

/// How long ago, for a caption: "just now", "4 min", "2 h", "3 d".
pub(crate) fn age(secs: u64) -> String {
    match secs {
        0..60 => t!("только что", "just now", ja: "たった今", pt: "agora", zh: "刚刚").to_string(),
        60..3600 => tf!("{} мин", "{} min", ja: "{} 分", pt: "{} min", zh: "{} 分钟", secs / 60),
        3600..86400 => tf!("{} ч", "{} h", ja: "{} 時間", pt: "{} h", zh: "{} 小时", secs / 3600),
        _ => tf!("{} д", "{} d", ja: "{} 日", pt: "{} d", zh: "{} 天", secs / 86400),
    }
}

/// A picture's preview on its card, DIPs: inside 240 × 64, never enlarged (the board's `min(240/w, 64/h, 1)`).
pub(crate) fn thumb_size(w: u32, h: u32) -> (f32, f32) {
    let k = (240.0 / w as f32).min(64.0 / h as f32).min(1.0);
    ((w as f32 * k).max(1.0), (h as f32 * k).max(1.0))
}

/// Where the card opens, device pixels: its middle under the pointer and 14 px below it, 8 px inside the work area.
pub(crate) fn place((px, py): (i32, i32), (w, h): (i32, i32), work: [i32; 4], s: f32) -> (i32, i32) {
    let d = |v: f32| (v * s).round() as i32;
    let (lo_x, lo_y) = (work[0] + d(8.0), work[1] + d(8.0));
    ((px - w / 2).clamp(lo_x, (work[2] - w - d(8.0)).max(lo_x)), (py + d(14.0)).clamp(lo_y, (work[3] - h - d(8.0)).max(lo_y)))
}

pub struct ClipPanel {
    items: Vec<Entry>,
    rows: Vec<Row>,
    pics: Vec<Option<Picture>>,
    /// The pointer when Win+V was pressed, the work area of its monitor (device pixels) and the scale.
    pt: (i32, i32),
    work: [i32; 4],
    scale: f32,
    at: (i32, i32),
    /// The window that was in front: the pick is pasted into it.
    target: isize,
    /// The clock when it opened, seconds of Unix time: the ages are told from it.
    now: u64,
    sel: Cell<usize>,
    moved: Cell<bool>,
    scroll: f32,
    /// The open menu: its card and its top left corner.
    menu: Option<(usize, f32, f32)>,
    /// The last point `hit` was asked about: where a right click opens the menu.
    last: Cell<(f32, f32)>,
    cell: (f32, f32),
    clear_w: Cell<f32>,
    open_h: f32,
}

impl ClipPanel {
    pub fn new(items: Vec<Entry>, now: u64, pt: (i32, i32), work: [i32; 4], scale: f32, target: isize) -> Self {
        let pics = items.iter().map(|_| None).collect();
        Self { items, rows: Vec::new(), pics, pt, work, scale, at: pt, target, now, sel: Cell::new(0), moved: Cell::new(false), scroll: 0.0, menu: None, last: Cell::new((0.0, 0.0)), cell: (7.0, 16.0), clear_w: Cell::new(80.0), open_h: EMPTY_H }
    }

    /// For a picture of a state: the selected card, the list scrolled to it, and the menu on card `menu` at a point of the box.
    #[must_use]
    pub fn in_state(mut self, sel: usize, menu: Option<(usize, f32, f32)>) -> Self {
        self.sel.set(sel);
        self.moved.set(true);
        self.menu = menu;
        self
    }

    fn list_h(&self) -> f32 {
        self.rows.iter().map(|r| r.h + 8.0).sum::<f32>() - 8.0 + 20.0
    }

    fn height(&self) -> f32 {
        if self.items.is_empty() { EMPTY_H } else { (HEAD + self.list_h()).min(MAX_H) }
    }

    fn max_scroll(&self) -> f32 {
        (HEAD + self.list_h() - self.height()).max(0.0)
    }

    /// Card `i` in the box (it may be scrolled out of the list's view).
    fn card(&self, i: usize) -> Rect {
        let y: f32 = self.rows[..i].iter().map(|r| r.h + 8.0).sum();
        Rect::new(14.0, HEAD + 6.0 + y - self.scroll, CARD_W, self.rows[i].h)
    }

    fn pin_r(c: Rect) -> Rect {
        Rect::new(c.x + CARD_W - 32.0, c.y + 10.0, 26.0, 26.0)
    }

    fn del_r(c: Rect) -> Rect {
        Rect::new(c.x + CARD_W - 32.0, c.y + 38.0, 26.0, 26.0)
    }

    const CLOSE_R: Rect = Rect::new(W - 36.0, 24.0, 26.0, 26.0);

    fn clear_label() -> &'static str {
        t!("Очистить", "Clear all", ja: "すべて消去", pt: "Limpar", zh: "全部清除")
    }

    /// "Clear all": as wide as its word, 10 px before the cross. Its width is measured in `size`.
    fn clear_r(&self) -> Rect {
        Rect::new(W - 46.0 - self.clear_w.get(), 24.0, self.clear_w.get(), 26.0)
    }

    fn all_pinned(&self) -> bool {
        self.items.iter().all(|e| e.pinned)
    }

    /// The menu's box, kept inside the card.
    fn menu_r(&self) -> Option<Rect> {
        let (_, x, y) = self.menu?;
        Some(Rect::new(x.min(140.0).max(4.0), y.min(self.height() - MENU_H - 4.0).max(4.0), MENU_W, MENU_H))
    }

    /// Scrolls the list so that the selected card is whole in it.
    fn reveal(&mut self) {
        let Some(i) = Some(self.sel.get()).filter(|&i| i < self.rows.len()) else { return };
        let c = self.card(i);
        let (top, bottom) = (HEAD + 6.0, self.height() - 14.0);
        if c.y < top {
            self.scroll -= top - c.y;
        } else if c.y + c.h > bottom {
            self.scroll += c.y + c.h - bottom;
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    fn paste(&mut self, i: usize, cx: &mut Cx) {
        let Some(body) = self.items.get(i).map(|e| e.body.clone()) else { return };
        let target = self.target;
        // SAFETY: the window was the foreground one when the card opened; `paste` checks that it is still there.
        cx.close_then(move || unsafe { hist::paste(target, &body) });
    }

    fn pin(&mut self, i: usize) {
        let Some(e) = self.items.get_mut(i) else { return };
        e.pinned = !e.pinned;
        let id = e.id;
        hist::with(|h| h.pin(id));
    }

    fn remove(&mut self, i: usize) {
        if i >= self.items.len() {
            return;
        }
        let id = self.items.remove(i).id;
        self.rows.remove(i);
        self.pics.remove(i);
        hist::with(|h| h.remove(id));
        self.sel.set(self.sel.get().min(self.items.len().saturating_sub(1)));
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    fn clear(&mut self) {
        hist::with(hist::History::clear);
        let keep: Vec<bool> = self.items.iter().map(|e| e.pinned).collect();
        let mut k = keep.iter();
        self.items.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        self.rows.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        self.pics.retain(|_| *k.next().unwrap());
        self.sel.set(0);
        self.scroll = 0.0;
    }

    fn caption(&self, e: &Entry, kind: Kind) -> String {
        let mut s = match &e.body {
            Body::Image(i) => format!("{} · {}×{}", t!("Изображение", "Image", ja: "画像", pt: "Imagem", zh: "图片"), i.w, i.h),
            Body::Text(text) => match kind {
                Kind::Link => format!("{} · {}", t!("Ссылка", "Link", ja: "リンク", pt: "Link", zh: "链接"), hist::host(text)),
                Kind::Code => t!("Код", "Code", ja: "コード", pt: "Código", zh: "代码").to_string(),
                Kind::Text => t!("Текст", "Text", ja: "テキスト", pt: "Texto", zh: "文本").to_string(),
            },
        };
        s += " · ";
        if e.pinned {
            s += t!("закреплено", "pinned", ja: "固定", pt: "fixado", zh: "已固定");
        } else {
            s += &age(self.now.saturating_sub(e.at));
        }
        s
    }

    fn draw_head(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        c.fill(Rect::new(W / 2.0 - 18.0, 6.0, 36.0, 3.0), 1.5, Rgba::white(0.18));
        c.fill(Rect::new(14.0, 21.0, 32.0, 32.0), 9.0, Rgba::white(0.07));
        c.icon(ICON, (30.0, 37.0), 16.0, 1.8, T2, 0.0);
        let n = self.items.len();
        let right = if n > 0 { self.clear_r().x } else { Self::CLOSE_R.x } - 10.0;
        c.text_fit(t!("Буфер обмена", "Clipboard", ja: "クリップボード", pt: "Área de transferência", zh: "剪贴板"), Rect::new(56.0, 19.0, right - 56.0, 19.0), Font::new(14.0, 600), T1, Align::Start);
        let meta = if n == 0 {
            t!("Только в памяти", "Kept in memory only", ja: "メモリのみ", pt: "Só na memória", zh: "仅保存在内存中").to_string()
        } else {
            let mut m = tf!("{} из 25", "{} of 25", ja: "{} / 25", pt: "{} de 25", zh: "{} / 25", n);
            let p = self.items.iter().filter(|e| e.pinned).count();
            if p > 0 {
                m += &tf!(" · {} закр.", " · {} pinned", ja: " · {} 固定", pt: " · {} fixados", zh: " · {} 个已固定", p);
            }
            m
        };
        c.text_fit(&meta, Rect::new(56.0, 39.0, right - 56.0, 16.0), Font::new(11.5, 400), T3, Align::Start);
        if n > 0 {
            let (r, off) = (self.clear_r(), self.all_pinned());
            let h = if off { 0.0 } else { f.hover(CLEAR, 140, EASE) };
            c.faded(if off { 0.4 } else { 1.0 }, |c| {
                c.fill(r, 7.0, Rgba::white(0.08 + 0.06 * h));
                c.text(Self::clear_label(), r, Font::new(12.0, 500), T1, Align::Center);
            });
        }
        let h = f.hover(CLOSE, 140, EASE);
        c.fill(Self::CLOSE_R, 7.0, Rgba::white(0.1 * h));
        c.icon(CROSS, (Self::CLOSE_R.cx(), Self::CLOSE_R.cy()), 12.0, 2.4, T2.mix(T1, h), 0.0);
    }

    fn draw_card(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, i: usize, accent: Rgba) {
        let r = self.card(i);
        let base = ITEM + 4 * i as i32;
        let over = f.hover.is_some_and(|h| h > base && h < base + 4);
        let hot = if over { 1.0 } else { f.hover(base, 140, EASE) };
        let sel = self.sel.get() == i;
        c.fill(r, 10.0, Rgba::white(0.05 + 0.04 * hot));
        if sel {
            c.ring(r, 10.0, 2.0, accent);
        }
        let e = &self.items[i];
        let row = &self.rows[i];
        let x = r.x + 12.0;
        let (icon, meta_y) = match &e.body {
            Body::Image(img) => {
                let (tw, th) = thumb_size(img.w, img.h);
                let tr = Rect::new(x, r.y + 10.0, tw, th);
                // the preview at exactly the pixels it takes, so that a brush can round its corners
                let (pw, ph) = ((tw * self.scale).round().max(1.0) as usize, (th * self.scale).round().max(1.0) as usize);
                if self.pics[i].as_ref().is_none_or(|p| !c.is_current(p)) {
                    // ponytail: nearest pixels of the kept preview (itself averaged); a filtered resample if previews look rough at 100 %
                    let px: Vec<u32> = (0..pw * ph).map(|k| img.thumb[(k / pw * img.th as usize / ph) * img.tw as usize + (k % pw * img.tw as usize / pw)]).collect();
                    self.pics[i] = c.pixels(&px, pw as i32, ph as i32);
                }
                c.fill(tr, 6.0, Rgba::css(0, 0, 0, 0.3));
                if let Some(p) = &self.pics[i] {
                    c.picture_cover(p, tr, 6.0, 1.0);
                }
                c.ring(tr.inset(-1.0), 7.0, 1.0, Rgba::white(0.08));
                (IMAGE, tr.y + th + 6.0)
            }
            Body::Text(_) => {
                let lines = if row.kind == Kind::Code {
                    for (k, line) in row.mono.iter().enumerate() {
                        c.mono_text(line, x, r.y + 10.0 + 18.0 * k as f32 + (18.0 - self.cell.1) / 2.0, self.cell, 12.0, false, false, T1);
                    }
                    row.mono.len()
                } else {
                    c.text_wrapped(&row.text, Rect::new(x, r.y + 10.0, TEXT_W, 54.0), BODY, T1, 18.0, 3);
                    c.lines(&row.text, BODY, TEXT_W).min(3)
                };
                let icon = match row.kind {
                    Kind::Link => LINK,
                    Kind::Code => CODE,
                    Kind::Text => TEXT,
                };
                (icon, r.y + 10.0 + 18.0 * lines as f32 + 4.0)
            }
        };
        c.icon(icon, (x + 6.0, meta_y + 7.0), 12.0, 2.0, T3, 0.0);
        let cap = self.caption(e, row.kind);
        c.text_fit(&cap, Rect::new(x + 17.0, meta_y - 1.0, TEXT_W - 17.0, 16.0), Font::new(11.0, 400), T3, Align::Start);

        // the buttons: there when the card is under the pointer or selected; a pin that is on is always there
        let shown = if sel { 1.0 } else { hot };
        let pinned = e.pinned;
        let (pr, dr) = (Self::pin_r(r), Self::del_r(r));
        let hp = f.hover(base + 1, 140, EASE);
        c.faded(if pinned { 1.0 } else { shown }, |c| {
            c.fill(pr, 6.0, Rgba::white(0.1 * hp));
            let ink = if pinned { accent } else { T3.mix(T1, hp) };
            if pinned {
                c.glyph(PIN, (pr.cx(), pr.cy()), 14.0, ink);
            }
            c.icon(PIN, (pr.cx(), pr.cy()), 14.0, 1.9, ink, 0.0);
        });
        let hd = f.hover(base + 2, 140, EASE);
        c.faded(shown.max(hd), |c| {
            c.fill(dr, 6.0, Rgba::css(229, 72, 77, 0.16 * hd));
            c.icon(CROSS, (dr.cx(), dr.cy()), 12.0, 2.4, T3.mix(RED, hd), 0.0);
        });
    }

    /// With nothing copied: a little stack of cards, "Nothing here yet" and how to copy, with the keys as key caps.
    fn draw_empty(&self, c: &mut Canvas<'_>) {
        enum Bit {
            Word(&'static str),
            Key(&'static str),
        }
        let bits = [
            Bit::Word(t!("Скопируйте текст", "Copy some text with", ja: "テキストをコピー", pt: "Copie um texto com", zh: "复制文本：")),
            Bit::Key("Ctrl"),
            Bit::Key("C"),
            Bit::Word(t!("или сделайте снимок", "or save an image with", ja: "または画像を保存", pt: "ou salve uma imagem com", zh: "或保存图片：")),
            Bit::Key("Win"),
            Bit::Key("Shift"),
            Bit::Key("S"),
        ];
        let font = Font::new(12.0, 400);
        let width = |c: &mut Canvas<'_>, b: &Bit| match b {
            Bit::Word(s) => c.measure(s, font).ceil(),
            Bit::Key(k) => c.measure(k, KBD).ceil() + 12.0,
        };
        // `flex-wrap` in 280 px: 6 px between the bits, 4 between the lines, every line centred
        let mut lines: Vec<(Vec<(usize, f32)>, f32)> = vec![(Vec::new(), 0.0)];
        for (i, b) in bits.iter().enumerate() {
            let w = width(c, b);
            let (line, used) = lines.last_mut().unwrap();
            if !line.is_empty() && *used + 6.0 + w > 280.0 {
                lines.push((vec![(i, w)], w));
            } else {
                *used += w + if line.is_empty() { 0.0 } else { 6.0 };
                line.push((i, w));
            }
        }
        let hint_h = lines.len() as f32 * 22.0 + (lines.len() - 1) as f32 * 4.0;
        // the column (the stack, 14 px, the title, 8 px, the hint) in the middle of what is under the head, 24 px kept below
        let total = 52.0 + 14.0 + 19.0 + 8.0 + hint_h;
        let mut y = HEAD + (EMPTY_H - HEAD - 24.0 - total) / 2.0;
        let sx = W / 2.0 - 38.0;
        for (top, k, o) in [(0.0, 0.82, 0.5), (7.0, 0.91, 0.75)] {
            let b = Rect::new(sx + 8.0 + 30.0 * (1.0 - k), y + top + 18.0 * (1.0 - k), 60.0 * k, 36.0 * k);
            c.faded(o, |c| {
                c.fill(b, 8.0 * k, Rgba::white(0.06));
                c.ring(b, 8.0 * k, 1.0, Rgba::white(0.08));
            });
        }
        let front = Rect::new(sx, y + 16.0, 76.0, 36.0);
        c.fill(front, 8.0, Rgba::css(30, 31, 38, 1.0));
        c.ring(front, 8.0, 1.0, Rgba::white(0.08));
        c.fill(Rect::new(sx + 12.0, y + 27.5, 52.0, 4.0), 2.0, Rgba::white(0.16));
        c.fill(Rect::new(sx + 12.0, y + 36.5, 37.4, 4.0), 2.0, Rgba::white(0.16));
        y += 52.0 + 14.0;
        c.text(t!("Буфер обмена пуст", "Nothing here yet", ja: "まだ何もありません", pt: "Nada aqui ainda", zh: "还没有内容"), Rect::new(24.0, y, W - 48.0, 19.0), Font::new(14.0, 600), T1, Align::Center);
        y += 19.0 + 8.0;
        for (line, used) in &lines {
            let mut x = (W - used) / 2.0;
            for &(i, w) in line {
                let r = Rect::new(x, y, w, 22.0);
                match bits[i] {
                    Bit::Word(s) => c.text(s, Rect::new(x, y, w + 2.0, 22.0), font, T2, Align::Start),
                    Bit::Key(k) => key_cap(c, k, r),
                }
                x += w + 6.0;
            }
            y += 26.0;
        }
    }

    fn draw_menu(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let (Some(m), Some((i, ..))) = (self.menu_r(), self.menu) else { return };
        let Some(e) = self.items.get(i) else { return };
        c.shadow(m, 10.0, 10.0, 28.0, Rgba::css(0, 0, 0, 0.45));
        c.fill(m.inset(-1.0), 11.0, Rgba::white(0.1));
        c.fill(m, 10.0, Rgba::css(30, 31, 38, 1.0));
        let rows = [
            (PASTE, t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴"), "Enter", T1),
            (PIN, pin_label(e.pinned), "P", T1),
            (BIN, remove_label(), "Del", RED),
        ];
        for (k, (icon, label, key, ink)) in rows.into_iter().enumerate() {
            let r = Rect::new(m.x + 4.0, m.y + 4.0 + 32.0 * k as f32, MENU_W - 8.0, 32.0);
            c.fill(r, 7.0, Rgba::white(0.08 * f.hover(MENU + k as i32, 120, EASE)));
            c.icon(icon, (r.x + 15.5, r.cy()), 15.0, 1.9, ink, 0.0);
            let kw = c.measure(key, KBD).ceil() + 12.0;
            c.text_fit(label, Rect::new(r.x + 33.0, r.y, r.w - 33.0 - kw - 16.0, r.h), BODY, ink, Align::Start);
            key_cap(c, key, Rect::new(r.x + r.w - 8.0 - kw, r.cy() - 11.0, kw, 22.0));
        }
    }
}

fn pin_label(pinned: bool) -> &'static str {
    if pinned { t!("Открепить", "Unpin", ja: "固定を解除", pt: "Desafixar", zh: "取消固定") } else { t!("Закрепить", "Pin", ja: "固定", pt: "Fixar", zh: "固定") }
}

fn remove_label() -> &'static str {
    t!("Удалить", "Remove", ja: "削除", pt: "Remover", zh: "删除")
}

/// A key cap (`.bkb`), as the settings panel draws its shortcuts.
fn key_cap(c: &mut Canvas<'_>, k: &str, key: Rect) {
    c.fill(key, 6.0, Rgba::white(0.07));
    c.clipped(Rect::new(key.x, key.y + key.h - 1.0, key.w, 1.0), |c| c.fill(key, 6.0, Rgba::white(0.12)));
    c.ring(key, 6.0, 1.0, Rgba::white(0.07));
    c.text(k, key, KBD, T2, Align::Center);
}

impl Content for ClipPanel {
    fn id(&self) -> Id {
        Id::Clip
    }

    /// `.cbp`: the solid menu paint, radius 14, a hairline of ink around it, `0 18px 48px rgba(0,0,0,.45)`.
    fn look(&self) -> Look {
        let mut l = Look::dense(14.0, Shadow { dy: 18.0, blur: 48.0, color: Rgba::css(0, 0, 0, 0.45) });
        l.tint = MENU_SOLID;
        l.ring_out = Rgba::white(0.09);
        l.ring_in = Rgba::TRANSPARENT;
        l
    }

    fn place(&self) -> Place {
        Place { along: Along::Abs(self.at.0, self.at.1), gap: 0.0 }
    }

    /// `cbIn`: from 6 px up at .98, transparent, in .22 s.
    fn entry(&self) -> Rise {
        Rise { from: Pose { opacity: 0.0, dx: 0.0, dy: -6.0, k: 0.98, clip: None }, dur: 220, ease: EASE, origin: Origin::Frac(0.5, 0.0) }
    }

    fn exit(&self) -> Exit {
        Exit { to: Pose { opacity: 0.0, ..Pose::REST }, dur: 140, ease: EASE, origin: Origin::Frac(0.5, 0.0) }
    }

    fn size(&mut self, g: &mut Gfx) -> (f32, f32) {
        self.cell = g.mono_cell(12.0, 1.0);
        let per = (TEXT_W / self.cell.0).floor() as usize;
        self.rows = self
            .items
            .iter()
            .map(|e| match &e.body {
                Body::Image(_) => Row { h: IMAGE_H, kind: Kind::Text, text: String::new(), mono: Vec::new() },
                Body::Text(s) => {
                    let (kind, text) = (hist::kind(s), hist::preview(s));
                    let mono = if kind == Kind::Code { wrap(&text, per) } else { Vec::new() };
                    let lines = if kind == Kind::Code { mono.len() } else { g.lines(&text, BODY, TEXT_W).min(3) };
                    // 10 above and below, the lines of 18, 4, the caption's 14
                    Row { h: (38.0 + 18.0 * lines as f32).max(76.0), kind, text, mono }
                }
            })
            .collect();
        self.clear_w.set(g.measure(Self::clear_label(), Font::new(12.0, 500)).ceil() + 20.0);
        self.open_h = self.height();
        let s = self.scale;
        self.at = place(self.pt, ((W * s).round() as i32, (self.open_h * s).round() as i32), self.work, s);
        // the window is made for the tallest the card can become while it is open: removing the last entry shows the empty card
        (W, self.open_h.max(EMPTY_H))
    }

    fn extent(&self) -> Option<f32> {
        Some(self.height())
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        if self.moved.replace(false) {
            self.reveal();
        }
        let accent = look::accent();
        self.draw_head(c, f);
        if self.items.is_empty() {
            return self.draw_empty(c);
        }
        let view = Rect::new(0.0, HEAD, W, self.height() - HEAD);
        for i in 0..self.items.len() {
            let r = self.card(i);
            if r.y + r.h > view.y && r.y < view.y + view.h {
                c.clipped(view, |c| self.draw_card(c, f, i, accent));
            }
        }
        let max = self.max_scroll();
        if max > 0.0 {
            let (track, all) = (view.h - 12.0, HEAD + self.list_h());
            let len = (track * self.height() / all).max(24.0);
            c.fill(Rect::new(W - 7.0, view.y + 6.0 + (track - len) * self.scroll / max, 3.0, len), 1.5, Rgba::white(0.18));
        }
        self.draw_menu(c, f);
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        self.last.set((x, y));
        if let Some(m) = self.menu_r() {
            let k = ((y - m.y - 4.0) / 32.0).floor();
            return Some(if m.inset(4.0).contains(x, y) && (0.0..3.0).contains(&k) { MENU + k as i32 } else { MENU_OUT });
        }
        if Self::CLOSE_R.contains(x, y) {
            return Some(CLOSE);
        }
        if self.items.is_empty() || y > self.height() {
            return None;
        }
        if self.clear_r().contains(x, y) {
            return Some(CLEAR);
        }
        if y < HEAD {
            return None;
        }
        (0..self.items.len()).find(|&i| self.card(i).contains(x, y)).map(|i| {
            let c = self.card(i);
            ITEM + 4 * i as i32 + if Self::pin_r(c).contains(x, y) { 1 } else if Self::del_r(c).contains(x, y) { 2 } else { 0 }
        })
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        let menu = self.menu.take();
        match id {
            CLOSE => cx.close(),
            CLEAR if !self.all_pinned() && b == Button::Left => self.clear(),
            MENU..=12 => match (menu, id - MENU) {
                (Some((i, ..)), 0) => self.paste(i, cx),
                (Some((i, ..)), 1) => self.pin(i),
                (Some((i, ..)), _) => self.remove(i),
                _ => {}
            },
            id if id >= ITEM => {
                let (i, part) = (((id - ITEM) / 4) as usize, (id - ITEM) % 4);
                match (b, part) {
                    (Button::Middle, _) | (Button::Left, 2) => self.remove(i),
                    (Button::Left, 1) => self.pin(i),
                    (Button::Left, _) => self.paste(i, cx),
                    (Button::Right, _) => {
                        self.sel.set(i);
                        let (x, y) = self.last.get();
                        self.menu = Some((i, x, y));
                    }
                }
            }
            _ => {}
        }
    }

    fn enter(&mut self, _hover: Option<i32>, _mods: Mods, cx: &mut Cx) {
        self.menu = None;
        self.paste(self.sel.get(), cx);
    }

    /// Delete removes the selected card, P pins it.
    fn key(&mut self, vk: u32, _cx: &mut Cx) -> bool {
        match vk {
            0x2E => self.remove(self.sel.get()),
            0x50 => self.pin(self.sel.get()),
            _ => return false,
        }
        self.menu = None;
        true
    }

    /// Up and down, without wrapping round.
    fn nav(&self, _from: Option<i32>, dir: Dir) -> Option<i32> {
        let n = self.items.len();
        if n == 0 || self.menu.is_some() {
            return None;
        }
        let s = self.sel.get();
        let i = match dir {
            Dir::Up | Dir::Left => s.saturating_sub(1),
            Dir::Down | Dir::Right => (s + 1).min(n - 1),
            Dir::First => 0,
            Dir::Last => n - 1,
        };
        self.sel.set(i);
        self.moved.set(true);
        Some(ITEM + 4 * i as i32)
    }

    fn wheel(&mut self, _x: f32, _y: f32, up: bool) {
        self.menu = None;
        self.scroll = (self.scroll + if up { -72.0 } else { 72.0 }).clamp(0.0, self.max_scroll());
    }

    fn escape(&mut self) -> bool {
        self.menu.take().is_some()
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        let s = |s: &str| s.to_string();
        match id {
            CLOSE => Some((s(t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭")), Self::CLOSE_R)),
            CLEAR => {
                let tip = if self.all_pinned() {
                    t!("Всё закреплено", "Everything is pinned", ja: "すべて固定済み", pt: "Tudo fixado", zh: "全部已固定")
                } else {
                    t!("Закреплённые останутся", "Pinned items stay", ja: "固定した項目は残ります", pt: "Os fixados ficam", zh: "已固定的会保留")
                };
                Some((s(tip), self.clear_r()))
            }
            id if id >= ITEM && (id - ITEM) % 4 > 0 => {
                let i = ((id - ITEM) / 4) as usize;
                let (e, c) = (self.items.get(i)?, self.card(i));
                Some(if (id - ITEM) % 4 == 1 { (s(pin_label(e.pinned)), Self::pin_r(c)) } else { (s(remove_label()), Self::del_r(c)) })
            }
            _ => None,
        }
    }

    fn tip_at_item(&self, _id: i32) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_wraps_at_spaces_into_three_lines_at_most() {
        assert_eq!(wrap("cargo build --release -p topbar", 40), ["cargo build --release -p topbar"]);
        assert_eq!(wrap("cargo build --release", 12), ["cargo build", "--release"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        let long = wrap(&"word ".repeat(30), 10);
        assert_eq!(long.len(), 3);
        assert!(long[2].ends_with('…') && long[2].chars().count() <= 10);
    }

    #[test]
    fn the_card_opens_under_the_pointer_inside_the_work_area() {
        let work = [0, 0, 1440, 852];
        assert_eq!(place((700, 300), (356, 366), work, 1.0), (522, 314), "its middle under the pointer, 14 px below");
        assert_eq!(place((1420, 640), (356, 366), work, 1.0), (1076, 478), "at the right and bottom edges it stays 8 px inside");
        assert_eq!(place((3, 2), (356, 366), work, 1.0), (8, 16));
        assert_eq!(place((2000, 500), (712, 464), [1440, 0, 4000, 1400], 2.0), (1644, 528), "on a second monitor at 200 %");
    }

    #[test]
    fn a_preview_fits_240_by_64_and_is_never_enlarged() {
        assert_eq!(thumb_size(1920, 1080), (1920.0 * 64.0 / 1080.0, 64.0));
        assert_eq!(thumb_size(1080, 1920), (36.0, 64.0));
        assert_eq!(thumb_size(48, 48), (48.0, 48.0));
        assert_eq!(thumb_size(4000, 100), (240.0, 6.0));
    }

    #[test]
    fn ages_read_as_minutes_hours_and_days() {
        // the words follow the language (which other tests switch): the numbers are what is checked
        let n = |s: u64| age(s).chars().filter(char::is_ascii_digit).collect::<String>();
        assert_eq!([n(5), n(60), n(250), n(3600), n(7300), n(200_000)], ["", "1", "4", "1", "2", "2"]);
    }
}
