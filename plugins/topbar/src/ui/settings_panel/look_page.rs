//! The look: the theme, the colours, the saved templates and the language.
use super::*;

impl SettingsPanel {
    /// The three themes, then the rows, then the colours two in a row.
    pub(super) fn look_page(&self, b: &mut B, m: Measure<'_>, mut y: f32) -> f32 {
        let cw = CARD.0;
        for (i, &s) in style::ALL.iter().enumerate() {
            b.put(THEME + i as i32, Rect::new(X0 + i as f32 * (cw + 8.0), y, cw, 92.0 + 6.0 + 15.0), K::Theme(s));
        }
        y += 92.0 + 6.0 + 15.0 + 14.0;
        y = Self::groups(b, m, y, &self.rows(Page::Look));
        self.colors(b, m, y)
    }

    pub(super) fn colors(&self, b: &mut B, m: Measure<'_>, mut y: f32) -> f32 {
        b.text(Rect::new(X0 + 10.0, y + 18.0, CW - 20.0, 15.0), t!("Цвета (точка справа: изменён вами)", "Colors (dot on the right: changed by you)", ja: "色 (右の点: 変更済み)", pt: "Cores (ponto à direita: alterada por você)", zh: "颜色（右侧圆点：已由你更改）"), LABEL, Tone::Dim);
        y += 18.0 + 15.0 + 7.0;
        let card = b.items.len();
        b.put(0, Rect::new(X0, y, CW, 0.0), K::Grp);
        let (x, w) = (X0 + 4.0, CW - 8.0);
        let half = (w - 2.0) / 2.0;
        let mut ry = y + 4.0;
        let mut col = 0;
        for i in 0..7 {
            let open = self.open == Some(i);
            // the open one has the whole line to itself
            if open && col == 1 {
                (col, ry) = (0, ry + 42.0);
            }
            let r = Rect::new(x + col as f32 * (half + 2.0), ry, if open { w } else { half }, 40.0);
            b.put(COLOR_ROW + i as i32, r, K::ColorRow { i, open });
            if open {
                // `.chips`: 2 px from the row, 42 from the left, 6 apart
                let (mut cx, mut cy) = (x + 42.0, ry + 42.0);
                for (k, &hex) in CHIPS.iter().enumerate() {
                    b.put(CHIP + (i * 20 + k) as i32, Rect::new(cx, cy, 24.0, 24.0), K::Chip { i, hex: chip(hex) });
                    cx += 30.0;
                }
                let theme = t!("Как в теме", "Theme", ja: "テーマ", pt: "Tema", zh: "主题");
                let tw = m(theme, Font::new(11.0, 400)).ceil() + 16.0;
                if cx + tw > x + w - 10.0 {
                    (cx, cy) = (x + 42.0, cy + 30.0);
                }
                b.put(CHIP + (i * 20 + 12) as i32, Rect::new(cx, cy, tw, 24.0), K::ChipReset(theme));
                ry = cy + 24.0 + 12.0 + 2.0;
                col = 0;
            } else if col == 1 {
                (col, ry) = (0, ry + 42.0);
            } else {
                col = 1;
            }
        }
        if col == 1 {
            ry += 42.0;
        }
        if style::custom_colors().is_some() {
            b.put(RESET_COLORS, Rect::new(x, ry, w, 42.0), K::Row(Row::new(RESET, t!("Вернуть цвета темы", "Back to the theme's colors", ja: "テーマの色に戻す", pt: "Voltar às cores do tema", zh: "恢复主题颜色")).danger()));
            ry += 44.0;
        }
        b.items[card].r.h = ry + 2.0 - y;
        ry + 2.0
    }

    pub(super) fn templates_page(&self, b: &mut B, m: Measure<'_>, mut y: f32) -> f32 {
        b.text(Rect::new(X0 + 10.0, y, CW - 20.0, 15.0), t!("Мои шаблоны", "My templates", ja: "マイ テンプレート", pt: "Meus modelos", zh: "我的模板"), LABEL, Tone::Dim);
        y += 22.0;
        if self.themes.is_empty() {
            b.put(0, Rect::new(X0, y, CW, 64.0), K::Note(t!("Пока пусто: настройте вид и сохраните", "None yet: set up a look and save it", ja: "まだありません: 外観を設定して保存してください", pt: "Nenhum ainda: monte uma aparência e salve", zh: "暂无：设置好外观后保存").to_string()));
            y += 64.0 + 8.0;
        } else {
            let card = b.items.len();
            let top = y;
            b.put(0, Rect::new(X0, y, CW, 0.0), K::Grp);
            let (x, w) = (X0 + 4.0, CW - 8.0);
            y += 4.0;
            for (i, th) in self.themes.iter().enumerate().take(MAX_TEMPLATES) {
                let sub = format!("{} · {}%", style_name(th.style), th.opacity);
                match &self.ren {
                    // `.tpli`: 36 high in the row, 8 px from its sides
                    Some((n, text)) if *n == i => b.put(NAME_FIELD, Rect::new(x + 8.0, y + 6.0, w - 16.0, 36.0), K::Name(text.clone())),
                    _ => {
                        let r = Rect::new(x, y, w, 48.0);
                        b.put(TEMPLATE + i as i32, r, K::Template { name: th.name.clone(), sub, th: i, arm: self.arm.is_some_and(|a| a.0 == i) });
                        // `.tpla`: rename, save to a file, delete; 28 square, 2 apart, 8 from the row's end
                        for k in 0..3 {
                            b.put(TPL_ACT + (i * 3) as i32 + k, tpl_act(r, k), K::Hit);
                        }
                    }
                }
                y += 50.0;
            }
            y += 2.0;
            b.items[card].r.h = y - top;
            y += 8.0;
        }
        // what there is to do with the list, on a card of its own
        b.put(0, Rect::new(X0, y, CW, 4.0 + 42.0 + 2.0 + 42.0 + 4.0), K::Grp);
        let (x, w) = (X0 + 4.0, CW - 8.0);
        b.put(SAVE, Rect::new(x, y + 4.0, w, 42.0), K::Action { icon: PLUS, label: t!("Сохранить текущий вид как шаблон", "Save the current look as a template", ja: "現在の外観をテンプレートとして保存", pt: "Salvar a aparência atual como modelo", zh: "将当前外观保存为模板").to_string(), ink: Tone::Accent, h: 42.0 });
        b.put(IMPORT, Rect::new(x, y + 48.0, w, 42.0), K::Action { icon: FROM_FILE, label: t!("Добавить из файла…", "Add from a file…", ja: "ファイルから追加…", pt: "Adicionar de um arquivo…", zh: "从文件添加…").to_string(), ink: Tone::Ink, h: 42.0 });
        y += 94.0;
        // Follow Windows: a template for the light mode and one for the dark; with both chosen the bar wears the one of its mode
        if !self.themes.is_empty() {
            let val = |name: &str| {
                let saved = self.themes.iter().any(|t| t.name == name);
                Val::Text(if saved { name.to_string() } else { t!("Выбрать…", "Choose…", ja: "選択…", pt: "Escolher…", zh: "选择…").to_string() })
            };
            let mut rows = vec![
                R::Link(FOLLOW, Row::new(SUN, t!("Светлый", "Light", ja: "ライト", pt: "Claro", zh: "浅色")).val(val(&self.follow.light))),
                R::Link(FOLLOW_DARK, Row::new(MOON, t!("Тёмный", "Dark", ja: "ダーク", pt: "Escuro", zh: "深色")).val(val(&self.follow.dark))),
            ];
            if self.follow.any() {
                rows.push(R::Link(FIXED, Row::new(RESET, t!("Использовать постоянный вид", "Use the fixed look", ja: "固定の外観を使う", pt: "Usar a aparência fixa", zh: "使用固定外观"))));
            }
            let title = t!("Как в Windows", "Follow Windows", ja: "Windows に合わせる", pt: "Seguir o Windows", zh: "跟随 Windows");
            b.text(Rect::new(X0 + 10.0, y + 18.0, CW - 20.0, 15.0), title, LABEL, Tone::Dim);
            y = Self::groups(b, m, y + 18.0 + 15.0 + 7.0, &[grp("", rows)]);
        }
        y
    }

    pub(super) fn lang_page(b: &mut B, y: f32) -> f32 {
        let cur = lang();
        let all = [(Lang::En, "EN"), (Lang::Ru, "RU"), (Lang::Ja, "JA"), (Lang::Pt, "PT"), (Lang::Zh, "ZH")];
        let h = 4.0 + all.len() as f32 * 46.0 + 2.0;
        b.put(0, Rect::new(X0, y, CW, h), K::Grp);
        for (i, (l, code)) in all.into_iter().enumerate() {
            b.put(LANG + i as i32, Rect::new(X0 + 4.0, y + 4.0 + i as f32 * 46.0, CW - 8.0, 44.0), K::LangRow { code, name: l.name(), on: l == cur });
        }
        y + h
    }
}
