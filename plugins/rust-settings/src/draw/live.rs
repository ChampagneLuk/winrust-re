//! The live wallpapers of the Personalization page: the card (`.lwh` of the board) and a line of the list of videos (`.lvr`).

use super::*;
use crate::live::{Card, Item, Want};
use std::sync::Arc;

/// The picture of the card, and the room round it.
const PIC: (f32, f32) = (232.0, 145.0);
const PAD: f32 = 14.0;
pub(super) const CARD_H: f32 = PIC.1 + 2.0 * PAD;

const TITLE: Font = Font::new(15.0, 600);
const SUB: Font = Font::new(12.5, 400);

/// The thumbnails as pictures of the device, made once each (again after a lost device).
pub(super) type Pictures = Vec<(Arc<crate::wall::Thumb>, Picture)>;

pub(super) fn picture<'a>(c: &mut Canvas<'_>, pics: &'a mut Pictures, t: &Arc<crate::wall::Thumb>) -> Option<&'a Picture> {
    let at = pics.iter().position(|(k, p)| Arc::ptr_eq(k, t) && c.is_current(p));
    let i = match at {
        Some(i) => i,
        None => {
            pics.retain(|(k, _)| !Arc::ptr_eq(k, t));
            if pics.len() >= 64 {
                pics.drain(..32); // the first ones: scrolled away long ago
            }
            pics.push((t.clone(), c.pixels(&t.px, t.w as i32, t.h as i32)?));
            pics.len() - 1
        }
    };
    Some(&pics[i].1)
}

/// `p` over the box `r`, cut to it (`background-size: cover`).
fn cover(c: &mut Canvas<'_>, p: &Picture, t: &crate::wall::Thumb, r: Rect, radius: f32) {
    let k = (r.w / t.w as f32).max(r.h / t.h as f32);
    let (w, h) = (t.w as f32 * k, t.h as f32 * k);
    c.masked(r, radius, Xf::NONE, |c| c.picture_in(p, Rect::new(r.cx() - w / 2.0, r.cy() - h / 2.0, w, h), 0.0, 1.0, Sample::Smooth));
}

impl Settings {
    /// The picture of `w`; one nobody has asked for yet is asked for after the frame (`Settings::draw`).
    fn live_thumb(&mut self, w: Want) -> Option<Arc<crate::wall::Thumb>> {
        os().live_thumb(&w).unwrap_or_else(|()| {
            self.live_want.push(w);
            None
        })
    }

    pub(super) fn paint_live_card(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, ex: Rect, card: &Card) {
        let p = Rect::new(ex.x + PAD, ex.y + PAD, PIC.0, PIC.1);
        let thumb = match (&card.pic, &card.still) {
            (Some(file), _) => self.live_thumb((file.clone(), true)),
            (None, Some((_, t))) => t.clone(),
            _ => None,
        };
        match (thumb.as_ref().and_then(|t| picture(c, &mut self.wall_pics, t).map(|p| (p, t))), &card.still) {
            (Some((pic, t)), _) => cover(c, pic, t, p, 12.0),
            (None, Some((fill, _))) => paint_fill(c, p, 12.0, *fill),
            _ => c.fill(p, 12.0, look::ui::WELL),
        }
        c.ring(p, 12.0, 1.0, ink(0.12));
        if !card.pause.is_empty() {
            let w = (c.measure(&card.pause, SMALL).ceil() + 16.0).min(p.w - 16.0);
            let b = Rect::new(p.x + 8.0, p.y + p.h - 32.0, w, 24.0);
            c.fill(b, 7.0, Rgba::css(10, 12, 18, 0.68)); // on a picture, so the same in both themes
            c.text_fit(&card.pause, Rect::new(b.x + 8.0, b.y, b.w - 16.0, b.h), SMALL, look::rgb(0xf1f2f5), Align::Start);
        }
        // the words from the top, the buttons at the bottom
        let x = p.x + p.w + 16.0;
        let w = ex.x + ex.w - PAD - x;
        let bottom = p.y + p.h - 2.0 - 30.0;
        let n = c.lines(&card.title, TITLE, w).min(3);
        let y = p.y + 2.0;
        c.text_wrapped(&card.title, Rect::new(x, y, w, n as f32 * 19.5), TITLE, T1, 19.5, n);
        let y = y + n as f32 * 19.5 + 4.0;
        let room = (((bottom - 6.0 - y) / 18.0).floor() as usize).max(1);
        c.text_wrapped(&card.sub, Rect::new(x, y, w, room as f32 * 18.0), SUB, T3, 18.0, room);
        let add = if card.adding { t!("Копируем…", "Copying…", ja: "コピー中…", pt: "Copiando…", zh: "正在复制…") } else { t!("Добавить видео…", "Add video…", ja: "動画を追加…", pt: "Adicionar vídeo…", zh: "添加视频…") };
        let mut bx = x;
        for (id, label, busy, shown) in [(ID_LIVE_ADD, add, card.adding, true), (ID_LIVE_OFF, t!("Выключить", "Turn off", ja: "オフにする", pt: "Desativar", zh: "关闭"), false, card.off)] {
            if shown {
                let b = RBtn { label: label.into(), kind: BKind::Quiet, busy, dis: busy };
                let bw = btn_width(c, &b);
                self.row_button(c, f, id, Rect::new(bx, bottom, bw, 30.0), &b);
                bx += bw + 8.0;
            }
        }
    }

    /// A video: its picture, its name (in the accent when it plays here), what kind it is; at the right where else it plays, and the tick.
    pub(super) fn paint_video(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, flat: usize, r: Rect, it: &Item) {
        let hot = f.focusable(row_id(flat, P_BODY), r);
        f.hand();
        c.fill(r, 0.0, ink(0.04 * hot.hover));
        let t = Rect::new(r.x + 12.0, r.cy() - 18.0, 64.0, 36.0);
        c.fill(t, 8.0, look::ui::WELL);
        let thumb = it.v.pic.as_ref().and_then(|p| self.live_thumb((p.clone(), false)));
        if let Some((p, px)) = thumb.as_ref().and_then(|t| picture(c, &mut self.wall_pics, t).map(|p| (p, t))) {
            cover(c, p, px, t, 8.0);
        }
        c.ring(t, 8.0, 1.0, ink(0.1));
        let mut right = r.x + r.w - 16.0;
        if it.on {
            c.icon(look::CHECK, (right - 8.0, r.cy()), 16.0, 2.4, acc(), 0.0);
            right -= 16.0 + 12.0;
        }
        if it.starting {
            let text = t!("Запускаем Wallpaper Engine…", "Starting Wallpaper Engine…", ja: "Wallpaper Engine を起動しています…", pt: "Iniciando o Wallpaper Engine…", zh: "正在启动 Wallpaper Engine…");
            let w = c.measure(text, SMALL).ceil();
            c.text(text, Rect::new(right - w, r.y, w, r.h), SMALL, T2, Align::End);
            spinner(c, f, (right - w - 8.0 - 6.5, r.cy()), 13.0, acc());
            right -= w + 8.0 + 13.0 + 12.0;
        } else if !it.elsewhere.is_empty() {
            let w = c.measure(&it.elsewhere, SMALL).ceil();
            c.text(&it.elsewhere, Rect::new(right - w, r.y, w, r.h), SMALL, T3, Align::End);
            right -= w + 12.0;
        }
        let x = t.x + t.w + 12.0;
        let w = (right - x).max(0.0);
        c.text_fit(&it.v.name, Rect::new(x, r.cy() - 17.0, w, 17.0), BODY_M, if it.on { acc().accent_text() } else { T1 }, Align::Start);
        c.text_fit(&it.v.kind, Rect::new(x, r.cy() + 2.0, w, 15.0), SMALL, T3, Align::Start);
        if hot.focus {
            c.ring(r.inset(3.0), 9.0, 2.0, winrust_ui::widgets::look::focus_ring().fade(0.9)); // inside: the card is clipped at its edge
        }
    }
}
