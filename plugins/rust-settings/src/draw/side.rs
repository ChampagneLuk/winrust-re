//! What stands round a page: the column of sections, the title with the window's buttons, the tabs of the section, and the links under
//! the page. The pieces are `winrust_ui::widgets::sections`, which the settings of the bar share.

use super::*;
use crate::{
    app::{ID_DEF, ID_REL, ID_TAB},
    sections as sect,
};
use winrust_ui::widgets::sections::{self as frame, Foot, Section, Tab};

/// The first section, from the top of the window.
const FIRST: f32 = 100.0;

/// The mockup's words under the name at the foot of the column: what Windows Update waits for, or the PC's name.
fn foot_sub() -> String {
    use crate::wu::Phase;
    let (st, extra) = (os().wu_state(), os().wu_extra());
    match st.phase {
        Phase::Checking => t!("Ищем обновления", "Checking for updates", ja: "更新を確認しています", pt: "Procurando atualizações", zh: "正在检查更新").into(),
        Phase::Downloading | Phase::Installing => t!("Обновления устанавливаются", "Installing updates", ja: "更新をインストール中", pt: "Instalando atualizações", zh: "正在安装更新").into(),
        Phase::Idle if st.failed.is_some() => t!("Обновление не установилось", "An update failed", ja: "更新に失敗しました", pt: "Uma atualização falhou", zh: "有更新安装失败").into(),
        Phase::Idle if extra.restart => t!("Перезагрузите, чтобы закончить", "Restart to finish updates", ja: "再起動して更新を完了", pt: "Reinicie para concluir", zh: "重启以完成更新").into(),
        Phase::Idle if st.found.as_ref().is_some_and(|f| f.iter().any(|u| !u.optional)) => t!("Есть обновления", "Updates are ready", ja: "更新があります", pt: "Há atualizações", zh: "有可用更新").into(),
        Phase::Idle => os().computer_name(),
    }
}

impl Settings {
    pub(crate) fn searching(&self) -> bool {
        !self.q.text.trim().is_empty()
    }

    /// The pages of the open section, when there is more than one and no search is on: its tabs.
    fn tab_pages(&self) -> &'static [usize] {
        let p = sect::pages_of(sect::of(self.page));
        if self.searching() || p.len() < 2 { &[] } else { p }
    }

    /// Where the page starts: under the title, or under the tabs.
    pub(super) fn body_top(&self) -> f32 {
        if self.tab_pages().is_empty() { HEAD_H } else { HEAD_H + frame::TAB_H + 14.0 }
    }

    pub(super) fn paint_sidebar(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, h: f32) {
        c.fill(Rect::new(0.0, 0.0, SIDE_W, h), 0.0, SIDE);
        c.fill(Rect::new(SIDE_W - 1.0, 0.0, 1.0, h), 0.0, ink(0.06));
        // the program's name, and the way back
        c.icon(look::GEAR, (29.0, 28.0), 18.0, 1.8, T2, 0.0);
        c.text(t!("Параметры", "Settings", ja: "設定", pt: "Configurações", zh: "设置"), Rect::new(48.0, 15.0, 150.0, 28.0), Font::new(14.0, 600), T1, Align::Start);
        let b = Rect::new(SIDE_W - 11.0 - 6.0 - 28.0, 14.0, 28.0, 28.0);
        let can = !self.hist.is_empty();
        let hot = f.focusable(ID_BACK, b);
        if can {
            f.hand();
            c.fill(b, 8.0, ink(0.08 * hot.hover));
        }
        c.icon(look::CHEVRON_LEFT, (b.cx(), b.cy()), 16.0, 2.2, if can { T1 } else { T4 }, 0.0);
        f.tip(t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回"));
        if hot.focus {
            c.ring(b.inset(-3.0), 11.0, 2.0, winrust_ui::widgets::look::focus_ring().fade(0.9));
        }
        // the search box
        let s = Rect::new(10.0, 54.0, SIDE_W - 21.0, 34.0);
        let ring = f.tween(ID_SEARCH, 8, f32::from(self.searching()), 160, EASE);
        field_with(c, f, ID_SEARCH, s, &mut self.q, t!("Поиск", "Search", ja: "検索", pt: "Pesquisar", zh: "搜索"), &style_search());
        if ring > 0.0 {
            c.ring(s, 9.0, 1.0, acc_at(0.6 * ring));
        }
        // the sections: as the design has them, closer in a lower window
        let cur = (!self.searching()).then(|| sect::of(self.page));
        let foot = Rect::new(10.0, h - 10.0 - frame::FOOT_H, SIDE_W - 21.0, frame::FOOT_H);
        let pitch = ((foot.y - 8.0 - FIRST) / sect::PC as f32).clamp(30.0, frame::PITCH);
        for i in 0..sect::PC {
            let Some(art) = sect::art(i) else { continue };
            let dot = sect::pages_of(i).iter().any(|&p| self.changed[p]);
            let r = Rect::new(10.0, FIRST + pitch * i as f32, SIDE_W - 21.0, pitch - 2.0);
            frame::section(c, f, ID_NAV + i as Id, r, &Section { art, name: sect::name(i), sub: sect::sub(i), on: cur == Some(i), dot });
            if dot {
                f.tip(format!("{} \u{b7} {}", sect::name(i), t!("изменено вами", "changed by you", ja: "変更済み", pt: "alterado por você", zh: "已由你更改")));
            }
        }
        frame::foot(c, f, ID_NAV + sect::PC as Id, foot, &Foot { name: &os().user_name(), sub: &foot_sub(), count: self.wu_badge, on: cur == Some(sect::PC) });
    }

    pub(super) fn paint_header(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, w: f32) {
        // the window's buttons, as `winBtns` of every mockup
        let x0 = w - 12.0 - 94.0;
        for (i, (id, d)) in [(WIN_MIN, "M6 12h12"), (WIN_MAX, if f.maximized() { "M8.5 8.5h9v9h-9zM6 15V6h9" } else { "M6.5 6.5h11v11h-11z" }), (WIN_CLOSE, "M7 7l10 10M17 7L7 17")].into_iter().enumerate() {
            let r = Rect::new(x0 + i as f32 * 34.0, HEAD_H / 2.0 - 13.0, 26.0, 26.0);
            let hot = f.item(id, r);
            f.hand();
            let glide = f.tween(id, 2, f32::from(f.hover == Some(id)), 280, SPRING);
            let (bg, fg) = if id == WIN_CLOSE { (ink(0.07).mix(Rgba::css(229, 72, 77, 0.22), hot.hover), T2.mix(RED, hot.hover)) } else { (ink(0.07 + 0.09 * hot.hover), T2.mix(T1, hot.hover)) };
            c.transformed(r.cx(), r.cy(), 1.0 - 0.14 * hot.press, 0.0, 0.0, |c| {
                c.fill(r, 13.0, bg);
                let (dy, k, turn) = match id {
                    WIN_MIN => (2.0 * glide, 1.0, 0.0),
                    WIN_MAX => (0.0, 1.0 + 0.2 * glide, 0.0),
                    _ => (0.0, 1.0, 90.0 * glide),
                };
                c.icon(d, (r.cx(), r.cy() + dy), 12.0 * k, 2.4, fg, turn);
            });
        }
        // "Defaults" while something on the page was changed, "Undo" after it was put back
        let mut right = x0 - 12.0;
        if let Some(back) = self.reset_shows() {
            let (icon, label, tip) = if back {
                (look::UNDO, t!("Отменить", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤消"), t!("Вернуть ваши настройки", "Bring your settings back", ja: "変更前の設定に戻します", pt: "Trazer suas configurações de volta", zh: "恢复你的设置"))
            } else {
                (look::DEFAULTS, t!("По умолчанию", "Defaults", ja: "既定に戻す", pt: "Padrões", zh: "恢复默认"), t!("Вернуть на этой странице значения по умолчанию", "Put this page back to its defaults", ja: "このページを既定値に戻します", pt: "Voltar esta página aos padrões", zh: "将此页恢复为默认值"))
            };
            let bw = frame::action_width(c, label);
            let r = Rect::new(x0 - 18.0 - bw, HEAD_H / 2.0 - 15.0, bw, frame::ACTION_H);
            frame::action(c, f, ID_DEF, r, icon, label, tip);
            right = r.x - 12.0;
        }
        let x = SIDE_W + ((w - SIDE_W) / 2.0 - VIEW_W / 2.0).max(32.0);
        let (name, about) = if self.searching() { (t!("Поиск", "Search", ja: "検索", pt: "Pesquisar", zh: "搜索"), "") } else { (sect::name(sect::of(self.page)), sect::about(self.page)) };
        frame::title(c, Rect::new(x, 0.0, (right - x).max(0.0), HEAD_H), name, about);
        // the pages of the section
        let pages = self.tab_pages();
        let tabs: Vec<Tab<'_>> = pages.iter().map(|&p| Tab { icon: look::NAV[p], label: crate::page_title(p), on: p == self.page, dot: self.changed[p] }).collect();
        if !tabs.is_empty() {
            frame::tabs(c, f, ID_TAB, Rect::new(x, HEAD_H, VIEW_W.min(w - SIDE_W - 64.0), frame::TAB_H), &tabs);
        }
    }

    /// The link under the page: where people go next.
    pub(super) fn paint_related(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, x: f32, y: f32) {
        let Some((_, label)) = sect::related(self.page) else { return };
        c.text(t!("Похожее", "Related", ja: "関連", pt: "Relacionado", zh: "相关"), Rect::new(x + 4.0, y, 300.0, 15.0), Font::new(12.0, 500), T3, Align::Start);
        let w = frame::link_width(c, label);
        frame::link(c, f, ID_REL, Rect::new(x + 4.0, y + 23.0, w, frame::LINK_H), label);
    }
}

/// The height of the block of `paint_related`.
pub(super) const REL_H: f32 = 23.0 + frame::LINK_H;
