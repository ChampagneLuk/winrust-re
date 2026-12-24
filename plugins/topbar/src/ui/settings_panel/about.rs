//! WinRust:RE itself: the updates, and the questions before everything is reset or removed.
use super::*;

impl SettingsPanel {
    pub(super) fn upd_page(&self, b: &mut B, m: Measure<'_>, y: f32) -> f32 {
        // the hero: padding 20 18 18, the logo row 56, the check row 34 after 16
        b.put(0, Rect::new(X0, y, CW, 144.0), K::Hero { when: self.when_text() });
        b.put(CHECK_NOW, hero_button(Rect::new(X0, y, CW, 144.0)), K::Hit);
        let mut y = y + 152.0;
        // the card of switches: the updater and the signatures
        let auto = (self.info.auto)();
        let t1 = t!("Обновлять автоматически", "Install updates automatically");
        let s1 = wrap(m, t!("Раз в день, файлы заменяются на месте", "Once a day, files are swapped in place"), SMALL, CW - 118.0);
        let h1 = 12.0 + 17.5 + 2.0 + 16.2 * s1.len() as f32 + 12.0;
        let t2 = t!("Обновления подписаны", "Updates are signed");
        let s2 = wrap(m, t!("Перед установкой релиз сверяется с ключом WinRust", "Each release is checked against the WinRust key before it is installed"), SMALL, CW - 70.0);
        let h2 = 12.0 + 17.5 + 2.0 + 16.2 * s2.len() as f32 + 12.0;
        b.put(0, Rect::new(X0, y, CW, h1 + 1.0 + h2), K::Card);
        b.put(if auto.is_some() { AUTO_UPDATE } else { 0 }, Rect::new(X0, y, CW, h1), K::UpdToggle { label: t1.to_string(), sub: s1, on: auto });
        b.put(0, Rect::new(X0 + 56.0, y + h1, CW - 70.0, 1.0), K::Rule(Rgba::white(0.06)));
        b.put(0, Rect::new(X0, y + h1 + 1.0, CW, h2), K::Signed { label: t2.to_string(), sub: s2 });
        y += h1 + 1.0 + h2 + 8.0;
        // what's new
        let news = [
            (NEWS_POWER, t!("Перезагрузка и выключение", "Restart and Shut down"), t!("Кнопки у часов, с подтверждением", "Next to the clock, with a confirmation")),
            (NEWS_SLIDERS, t!("Новые быстрые настройки", "More quick settings"), t!("Точка доступа, ночной свет, проецирование, плеер", "Mobile hotspot, Night light, Project and a media card")),
            (NEWS_CLIP, t!("История буфера Win+V", "Win+V clipboard history"), t!("И магнит окон к краям экрана", "Plus an optional window magnet")),
            (NEWS_FOLDER, "rust-explorer", t!("«Сначала папки» отключается, размеры папок в фоне", "Folders first can be turned off, sizes fill in the background")),
        ];
        let rows: Vec<(&str, &str, Vec<String>)> = news.iter().map(|&(i, t, s)| (i, t, wrap(m, s, SMALL, CW - 64.0))).collect();
        let total: f32 = 14.0 + 20.0 + 6.0 + rows.iter().enumerate().map(|(i, r)| 16.0 + 18.2 + 1.0 + 16.8 * r.2.len() as f32 + if i > 0 { 1.0 } else { 0.0 }).sum::<f32>() + 6.0;
        b.put(0, Rect::new(X0, y, CW, total), K::Card);
        b.put(0, Rect::new(X0 + 14.0, y + 14.0, CW - 28.0, 20.0), K::NewsHead);
        let mut iy = y + 14.0 + 20.0 + 6.0;
        for (i, (icon, title, sub)) in rows.into_iter().enumerate() {
            let h = 16.0 + 18.2 + 1.0 + 16.8 * sub.len() as f32 + if i > 0 { 1.0 } else { 0.0 };
            b.put(0, Rect::new(X0 + 14.0, iy, CW - 28.0, h), K::News { icon, title: title.to_string(), sub, first: i == 0 });
            iy += h;
        }
        y + total
    }

    pub(super) fn when_text(&self) -> String {
        match self.upd {
            Upd::Busy(_) => t!("Связываюсь с GitHub…", "Contacting GitHub…").to_string(),
            Upd::Done(_) => t!("Проверка запущена", "The check was started").to_string(),
            Upd::Idle => t!("Релизы на GitHub", "Releases on GitHub").to_string(),
        }
    }

    /// "Reset everything?" and "Remove every plugin?": the badge, the question and the two buttons in the middle of the page.
    pub(super) fn confirm_page(b: &mut B, y: f32, icon: &'static str, reset: bool) -> f32 {
        let y = y + 56.0;
        let mid = X0 + CW / 2.0;
        b.put(0, Rect::new(mid - 24.0, y, 48.0, 48.0), K::Badge(icon));
        let (q, sub) = if reset {
            (t!("Сбросить всё?", "Reset everything?", ja: "すべてをリセットしますか?", pt: "Restaurar tudo?", zh: "全部重置？"), t!("Тема, цвета, панель. Шаблоны останутся", "Theme, colors, bar. Templates stay", ja: "テーマ、色、バー。テンプレートは残ります", pt: "Tema, cores, barra. Os modelos permanecem", zh: "主题、颜色、任务栏。模板保留"))
        } else {
            (t!("Удалить все плагины?", "Remove every plugin?"), t!("Исходные настройки Windows вернутся на место", "The original Windows settings are put back"))
        };
        b.put(0, Rect::new(X0, y + 60.0, CW, 20.0), K::Text { s: q.to_string(), font: Font::new(16.0, 600), ink: Tone::Ink, align: Align::Center });
        b.put(0, Rect::new(X0, y + 86.0, CW, 16.0), K::Text { s: sub.to_string(), font: BODY, ink: Tone::Soft, align: Align::Center });
        let cancel = t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消");
        let yes = if reset { t!("Да, сбросить", "Yes, reset", ja: "はい、リセットします", pt: "Sim, restaurar", zh: "是，重置") } else { t!("Да, удалить", "Yes, remove") };
        b.put(if reset { CANCEL } else { UNDO }, Rect::new(mid - 182.0, y + 120.0, 178.0, 40.0), K::Button { label: cancel.to_string(), red: false });
        b.put(if reset { YES } else { REMOVE_YES }, Rect::new(mid + 4.0, y + 120.0, 178.0, 40.0), K::Button { label: yes.to_string(), red: true });
        y + 160.0
    }
}

/// The button of the hero card `r`.
pub(super) fn hero_button(r: Rect) -> Rect {
    Rect::new(r.x + r.w - 18.0 - 118.5, r.y + 92.0, 118.5, 34.0)
}
