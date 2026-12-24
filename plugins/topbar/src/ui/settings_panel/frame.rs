//! The frame of the settings panel: the sections on the left with WinRust:RE at their foot, the head with "Defaults", the tabs
//! of a section, "Related" under a page, and what the search found.
use std::sync::OnceLock;

use winrust_common::glass;

use super::*;

/// A section: its picture and its pages (more than one: tabs).
pub(super) struct Sec {
    pub(super) ico: &'static [u8],
    pub(super) pages: &'static [Page],
}

/// The sections in the order of the column; the last one is the card at its foot.
pub(super) const SECS: [Sec; 8] = [
    Sec { ico: glass::PAINT, pages: &[Page::Look, Page::Glass, Page::Templates] },
    Sec { ico: glass::TOPBAR, pages: &[Page::Layout, Page::Items, Page::AppButtons, Page::Displays] },
    Sec { ico: glass::N_START, pages: &[Page::Start] },
    Sec { ico: glass::N_ISL, pages: &[Page::Island] },
    Sec { ico: glass::N_WIN, pages: &[Page::Windows] },
    Sec { ico: glass::N_KEYS, pages: &[Page::Keys, Page::Shot] },
    Sec { ico: glass::CONTROL, pages: &[Page::System, Page::Lang] },
    Sec { ico: glass::APP, pages: &[Page::Upd, Page::Help] },
];
const ABOUT: usize = SECS.len() - 1;

/// The page a page without a tab belongs under.
pub(super) const fn parent(page: Page) -> Option<Page> {
    match page {
        Page::Calendar => Some(Page::Items),
        Page::Reset | Page::Rollback => Some(Page::Help),
        _ => None,
    }
}

pub(super) fn is_tab(page: Page) -> bool {
    parent(page).is_none()
}

/// The section of a page.
pub(super) fn section(page: Page) -> usize {
    let page = parent(page).unwrap_or(page);
    SECS.iter().position(|s| s.pages.contains(&page)).unwrap_or(0)
}

/// A section's name and the line under it.
pub(super) fn section_name(n: usize) -> (&'static str, &'static str) {
    match n {
        0 => (t!("Оформление", "Appearance", ja: "外観", pt: "Aparência", zh: "外观"), t!("Тема, стекло, шаблоны", "Theme, glass, templates", ja: "テーマ、ガラス、テンプレート", pt: "Tema, vidro, modelos", zh: "主题、玻璃、模板")),
        1 => (t!("Панель", "Bar", ja: "バー", pt: "Barra", zh: "任务栏"), t!("Место, значки, дисплеи", "Place, icons, displays", ja: "位置、アイコン、画面", pt: "Posição, ícones, telas", zh: "位置、图标、显示器")),
        2 => (t!("Пуск", "Start", ja: "スタート", pt: "Iniciar", zh: "开始"), t!("Размер и папки", "Size and folders", ja: "サイズとフォルダー", pt: "Tamanho e pastas", zh: "大小和文件夹")),
        3 => ("Dynamic Island", t!("Часы, музыка, батарея", "Clock, music, battery", ja: "時計、音楽、電池", pt: "Relógio, música, bateria", zh: "时钟、音乐、电池")),
        4 => (t!("Окна и Alt+Tab", "Windows and Alt+Tab", ja: "ウィンドウと Alt+Tab", pt: "Janelas e Alt+Tab", zh: "窗口与 Alt+Tab"), t!("Привязка и переключение", "Snapping and switching", ja: "スナップと切り替え", pt: "Encaixe e alternância", zh: "贴靠与切换")),
        5 => (t!("Клавиши и снимки", "Keys and screenshots", ja: "キーと画面の撮影", pt: "Teclas e capturas", zh: "按键与截图"), t!("Сочетания, PrtSc, папка", "Shortcuts, PrtSc, folder", ja: "ショートカット、PrtSc", pt: "Atalhos, PrtSc, pasta", zh: "快捷键、PrtSc、文件夹")),
        6 => (t!("Система", "System", ja: "システム", pt: "Sistema", zh: "系统"), t!("Части Windows и язык", "Windows parts, language", ja: "Windows の機能、言語", pt: "Partes do Windows, idioma", zh: "Windows 组件、语言")),
        _ => ("WinRust:RE", ""),
    }
}

/// What a page is called on its tab.
pub(super) fn tab_name(page: Page) -> &'static str {
    match page {
        Page::Look => t!("Тема и цвета", "Theme and colors", ja: "テーマと色", pt: "Tema e cores", zh: "主题和颜色"),
        Page::Glass => t!("Стекло", "Glass", ja: "ガラス", pt: "Vidro", zh: "玻璃"),
        Page::Templates => t!("Шаблоны", "Templates", ja: "テンプレート", pt: "Modelos", zh: "模板"),
        Page::Layout => t!("Положение", "Position", ja: "位置", pt: "Posição", zh: "位置"),
        Page::Items => t!("Что показывать", "What to show", ja: "表示内容", pt: "O que mostrar", zh: "显示内容"),
        Page::AppButtons => t!("Кнопки", "Buttons", ja: "ボタン", pt: "Botões", zh: "按钮"),
        Page::Displays => t!("Дисплеи", "Displays", ja: "ディスプレイ", pt: "Monitores", zh: "显示器"),
        Page::Keys => t!("Горячие клавиши", "Keyboard shortcuts", ja: "ショートカット キー", pt: "Atalhos de teclado", zh: "键盘快捷键"),
        Page::Shot => shot_page::title(),
        Page::System => t!("Части Windows", "Windows parts", ja: "Windows の機能", pt: "Partes do Windows", zh: "Windows 组件"),
        Page::Lang => t!("Язык", "Language", ja: "言語", pt: "Idioma", zh: "语言"),
        Page::Upd => updates_name(),
        Page::Help => t!("Помощь и сброс", "Help and reset", ja: "ヘルプとリセット", pt: "Ajuda e redefinição", zh: "帮助与重置"),
        _ => title(page),
    }
}

/// A page's full name: over the page when its section has no tabs, and over what the search found on it.
pub(super) fn title(page: Page) -> &'static str {
    match page {
        Page::Layout => t!("Положение и размер", "Position and size", ja: "位置とサイズ", pt: "Posição e tamanho", zh: "位置和大小"),
        Page::Items => t!("Что на панели", "What is on the bar", ja: "バーの内容", pt: "O que há na barra", zh: "任务栏内容"),
        Page::AppButtons => t!("Кнопки приложений", "App buttons", ja: "アプリ ボタン", pt: "Botões de apps", zh: "应用按钮"),
        Page::Start | Page::Island | Page::Windows => section_name(section(page)).0,
        Page::Calendar => cal_page::title(),
        Page::Reset => t!("Сброс", "Reset", ja: "リセット", pt: "Redefinir", zh: "重置"),
        Page::Rollback => t!("Удаление", "Uninstall", ja: "アンインストール", pt: "Desinstalar", zh: "卸载"),
        _ => tab_name(page),
    }
}

pub(super) fn sub(page: Page) -> &'static str {
    match page {
        Page::Look => t!("Как выглядят панель и программы WinRust:RE", "How the bar and the WinRust:RE programs look", ja: "バーと WinRust:RE アプリの見た目", pt: "Como a barra e os programas ficam", zh: "任务栏和 WinRust:RE 程序的外观"),
        Page::Glass => t!("Прозрачная панель с размытым фоном", "A see-through bar with a blurred backdrop", ja: "背景をぼかした半透明のバー", pt: "Barra translúcida com fundo desfocado", zh: "背景模糊的半透明任务栏"),
        Page::Templates => t!("Свои наборы на любое настроение", "Your own looks for any mood", ja: "気分に合わせたオリジナルの外観", pt: "Suas próprias aparências para qualquer humor", zh: "随心保存自己的外观"),
        Page::Layout => t!("Где стоит панель и сколько места занимает", "Where the bar sits and how much room it takes", ja: "バーの場所と占める広さ", pt: "Onde a barra fica e quanto espaço ocupa", zh: "任务栏的位置和占用空间"),
        Page::Items => t!("Кнопки, датчики, трей и часы", "Buttons, meters, tray and clock", ja: "ボタン、メーター、トレイ、時計", pt: "Botões, medidores, bandeja e relógio", zh: "按钮、监测、托盘和时钟"),
        Page::AppButtons => t!("Размер, метки и что делает щелчок", "Size, indicators and what a click does", ja: "サイズ、表示、クリック動作", pt: "Tamanho, indicadores e o que o clique faz", zh: "大小、指示和点击行为"),
        Page::Displays => t!("Панели на нескольких мониторах", "Bars on more than one monitor", ja: "複数モニターのバー", pt: "Barras em mais de um monitor", zh: "多显示器上的任务栏"),
        Page::Start => t!("Размер меню и папки в нём", "Size of the menu and its folders", ja: "メニューのサイズとフォルダー", pt: "Tamanho do menu e suas pastas", zh: "菜单大小和文件夹"),
        Page::Island => t!("Часы, музыка и батарея вверху экрана", "Clock, music and battery at the top of the screen", ja: "画面上部の時計・音楽・バッテリー", pt: "Relógio, música e bateria no topo da tela", zh: "屏幕顶部的时钟、音乐和电池"),
        Page::Windows => t!("Как окна встают и переключаются", "How windows snap and switch", ja: "スナップと切り替え", pt: "Como as janelas encaixam e alternam", zh: "窗口的吸附与切换"),
        Page::Keys => t!("Какие сочетания WinRust:RE берёт на себя", "Which shortcuts WinRust:RE takes over", ja: "WinRust:RE が受け持つショートカット", pt: "Quais atalhos o WinRust:RE assume", zh: "WinRust:RE 接管哪些快捷键"),
        Page::Shot => t!("Клавиша, папка, формат и загрузка", "Key, folder, format and upload", ja: "キー、フォルダー、形式、アップロード", pt: "Tecla, pasta, formato e upload", zh: "按键、文件夹、格式和上传"),
        Page::System => t!("Что WinRust:RE заменяет. При удалении всё вернётся", "What WinRust:RE replaces. Removing it puts everything back", ja: "WinRust:RE を削除すると元に戻ります", pt: "Volta ao que era ao remover o WinRust:RE", zh: "卸载 WinRust:RE 后恢复原样"),
        Page::Lang => t!("Меняется сразу, без перезапуска", "Changes at once, no restart", ja: "すぐに変わります", pt: "Muda na hora, sem reiniciar", zh: "立即生效"),
        Page::Help => t!("Если что-то пошло не так", "When something goes wrong", ja: "問題が起きたとき", pt: "Quando algo dá errado", zh: "出现问题时"),
        Page::Calendar => t!("События рядом с часами", "Events next to the clock", ja: "時計の横に予定", pt: "Eventos ao lado do relógio", zh: "时钟旁的日程"),
        Page::Upd | Page::Reset | Page::Rollback => "",
    }
}

fn defaults_name() -> &'static str {
    t!("По умолчанию", "Defaults", ja: "既定に戻す", pt: "Padrão", zh: "恢复默认")
}

fn undo_name() -> &'static str {
    t!("Отменить сброс", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤消")
}

fn close_name() -> &'static str {
    t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭")
}

const RESTORE: &str = "M4 12a8 8 0 1 0 2.5-5.8M4 4v5h5";
const TAKE_BACK: &str = "M9 7L4.5 11.5 9 16M5 11.5h9a5 5 0 0 1 0 10h-2";
const CLOSE_X: &str = "M6 6l12 12M18 6L6 18";
const TAB_FONT: Font = Font::new(12.5, 500);
/// Where the column's list begins, and the foot card's height and distance from the bottom.
const LIST: f32 = 98.0;
const FOOT_CARD: (f32, f32) = (56.0, 10.0);

/// What a page leads to under its rows.
pub(super) fn links(page: Page) -> &'static [Page] {
    match page {
        Page::Start => &[Page::Layout, Page::Items, Page::Displays],
        Page::Island => &[Page::Calendar, Page::Look],
        Page::Windows => &[Page::Keys, Page::AppButtons, Page::Displays],
        Page::Glass => &[Page::Look, Page::AppButtons, Page::Layout],
        Page::System => &[Page::Keys, Page::Help],
        Page::Keys => &[Page::Displays, Page::Windows],
        _ => &[],
    }
}

/// The words of a link: the setting that is over there.
fn link_name(from: Page, to: Page) -> &'static str {
    match (from, to) {
        (Page::Start, Page::Layout) => t!("Кнопка «Пуск» слева", "Start button on the left", ja: "スタートボタンを左に配置", pt: "Botão Iniciar à esquerda", zh: "开始按钮靠左"),
        (Page::Start, Page::Items) => t!("Поиск на панели", "Search on the bar", ja: "バーの検索", pt: "Pesquisa na barra", zh: "任务栏上的搜索"),
        (Page::Start, _) => t!("На других мониторах", "On other monitors", ja: "ほかのモニター", pt: "Nos outros monitores", zh: "其他显示器上"),
        (Page::Island, Page::Look) => t!("Движение интерфейса", "Interface motion", ja: "インターフェイスの動き", pt: "Movimento da interface", zh: "界面动效"),
        (Page::Windows, Page::AppButtons) => t!("Клик по кнопке", "Clicking a button", ja: "ボタンのクリック", pt: "Clique no botão", zh: "单击按钮"),
        (Page::Windows | Page::Keys, Page::Displays) => t!("Win+D на мониторах", "Win+D on monitors", ja: "モニターごとの Win+D", pt: "Win+D nos monitores", zh: "显示器上的 Win+D"),
        (Page::Keys, _) => "Alt+Tab",
        (Page::Glass, Page::Look) => t!("Непрозрачность панели", "Bar opacity", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度"),
        (Page::Glass, Page::AppButtons) => t!("Подъём значков", "Lift on hover", ja: "アイコンの持ち上げ", pt: "Elevação dos ícones", zh: "图标抬起"),
        (Page::Glass, _) => t!("Над полным экраном", "Over full screen", ja: "全画面ウィンドウの上", pt: "Sobre janela em tela cheia", zh: "全屏窗口上方"),
        (Page::System, Page::Help) => t!("Удалить WinRust:RE", "Uninstall WinRust:RE", ja: "WinRust:RE をアンインストール", pt: "Desinstalar o WinRust:RE", zh: "卸载 WinRust:RE"),
        _ => title(to),
    }
}

impl SettingsPanel {
    /// The column of the sections.
    pub(super) fn sections(&self, b: &mut B) {
        let h = self.size.1;
        b.put(0, Rect::new(0.0, 0.0, NAV, h), K::NavBg);
        b.put(0, Rect::new(18.0, 14.0, NAV - 28.0, 28.0), K::NavTitle);
        b.put(SEARCH_FIELD, Rect::new(10.0, 52.0, NAV - 20.0, 36.0), K::Search { q: self.query.clone(), focus: self.search_focus, all: self.search_all });
        if !self.query.is_empty() {
            b.put(CLEAR, Rect::new(NAV - 40.0, 58.0, 24.0, 24.0), K::Hit);
        }
        // while the search shows what it found no section is the current one
        let here = self.wanted().is_empty().then(|| section(self.page));
        let foot = Rect::new(10.0, h - FOOT_CARD.0 - FOOT_CARD.1, NAV - 20.0, FOOT_CARD.0);
        // 52 px a row (50 and a gap); a low screen has them closer, and below 46 without the second line
        let step = ((foot.y - 8.0 - LIST) / ABOUT as f32).clamp(20.0, 52.0);
        for (n, sec) in SECS[..ABOUT].iter().enumerate() {
            let r = Rect::new(10.0, LIST + n as f32 * step, NAV - 20.0, step - 2.0);
            b.put(SECT + n as i32, r, K::Nav { n, on: here == Some(n), dot: sec.pages.iter().any(|&p| self.changed(p)), small: step < 46.0 });
        }
        let state = match self.upd {
            Upd::Busy(_) => t!("проверяю обновления", "checking for updates", ja: "更新を確認中", pt: "procurando atualizações", zh: "正在检查更新"),
            Upd::Done(_) => t!("проверка запущена", "check started", ja: "確認を開始しました", pt: "verificação iniciada", zh: "已开始检查"),
            Upd::Idle => t!("обновления", "updates and help", ja: "更新とヘルプ", pt: "atualizações", zh: "更新和帮助"),
        };
        b.put(SECT + ABOUT as i32, foot, K::About { sub: format!("{} · {state}", self.info.version), on: here == Some(ABOUT) });
    }

    /// The head of the page and the tabs of its section; returns where the page begins.
    pub(super) fn head(&self, b: &mut B, m: Measure<'_>) -> f32 {
        let q = self.wanted();
        let pages = SECS[section(self.page)].pages;
        let back = !is_tab(self.page) && q.is_empty();
        let tabs = pages.len() > 1 && !back && q.is_empty();
        let (name, sub) = if !q.is_empty() {
            let any = !self.found(&q).is_empty();
            (t!("Поиск", "Search", ja: "検索", pt: "Pesquisa", zh: "搜索"), if any { t!("Можно менять прямо здесь", "You can change things right here", ja: "ここで変更できます", pt: "Dá para mudar aqui mesmo", zh: "可直接在此更改") } else { "" })
        } else if tabs {
            (section_name(section(self.page)).0, sub(self.page))
        } else {
            (title(self.page), sub(self.page))
        };
        let x = if back {
            b.put(BACK, Rect::new(NAV + 14.0, 19.0, 32.0, 32.0), K::IconBtn { icon: BACK_ARROW, size: 17.0, stroke: 2.2 });
            NAV + 56.0
        } else {
            NAV + 24.0
        };
        // "Defaults" while something of the page is changed, "Undo" right after it
        let reset = if !q.is_empty() {
            None
        } else if self.changed(self.page) {
            Some((DEFAULTS, RESTORE, defaults_name()))
        } else if self.before.as_ref().is_some_and(|s| s.page == self.page) {
            Some((UNDO_RESET, TAKE_BACK, undo_name()))
        } else {
            None
        };
        let mut right = W - 46.0;
        let mut btn = None;
        if let Some((id, icon, label)) = reset {
            let w = 11.0 + 14.0 + 7.0 + m(label, LABEL).ceil() + 12.0;
            right -= 10.0 + w;
            btn = Some((id, Rect::new(right, 19.0, w, 32.0), K::HeadBtn { icon, label }));
        }
        b.put(0, Rect::new(x, 14.0, right - 12.0 - x, 42.0), K::Head { title: name, sub });
        if let Some((id, r, k)) = btn {
            b.put(id, r, k);
        }
        b.put(CLOSE, Rect::new(W - 46.0, 19.0, 32.0, 32.0), K::IconBtn { icon: CLOSE_X, size: 14.0, stroke: 2.4 });
        if !tabs {
            return 67.0;
        }
        // `.bstb`: 34 high, 4 px apart; without their icons when the words of a language need the room
        let wide = |m: Measure<'_>, icon: bool, p: Page| 13.0 + if icon { 20.0 } else { 0.0 } + m(tab_name(p), TAB_FONT).ceil() + 13.0 + if self.changed(p) { 13.0 } else { 0.0 };
        let all: f32 = pages.iter().map(|&p| wide(m, true, p) + 4.0).sum();
        let icon = all - 4.0 <= CW;
        let mut x = X0;
        for (i, &page) in pages.iter().enumerate() {
            let w = wide(m, icon, page);
            b.put(TAB + i as i32, Rect::new(x, 67.0, w, 34.0), K::Tab { page, on: page == self.page, dot: self.changed(page), icon });
            x += w + 4.0;
        }
        115.0
    }

    /// The name of a button of the frame, for the pointer resting on it.
    pub(super) fn frame_tip(&self, id: i32) -> Option<String> {
        let changed = t!("есть ваши изменения", "changed by you", ja: "変更あり", pt: "alterado por você", zh: "有更改");
        let dotted = |name: &str, dot: bool| dot.then(|| format!("{name} · {changed}"));
        match id {
            BACK => Some(t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "返回").to_string()),
            CLOSE => Some(close_name().to_string()),
            DEFAULTS => Some(t!("Вернуть этот раздел к настройкам по умолчанию", "Put this page back to its defaults", ja: "このページを既定に戻す", pt: "Voltar esta página ao padrão", zh: "将此页恢复默认").to_string()),
            UNDO_RESET => Some(t!("Вернуть ваши настройки", "Bring your settings back", ja: "設定を復元", pt: "Trazer suas configurações de volta", zh: "恢复您的设置").to_string()),
            _ => self.items.iter().find(|it| it.id == id).and_then(|it| match &it.k {
                K::Nav { n, dot, .. } => dotted(section_name(*n).0, *dot),
                K::Tab { page, dot, .. } => dotted(tab_name(*page), *dot),
                K::Stage(p) => p.tip(),
                _ => None,
            }),
        }
    }

    /// "Related" under the rows of a page; returns the y under it.
    pub(super) fn related(b: &mut B, m: Measure<'_>, page: Page, y: f32) -> f32 {
        let to = links(page);
        if to.is_empty() {
            return y;
        }
        b.text(Rect::new(X0 + 10.0, y + 18.0, CW - 20.0, 15.0), t!("Рядом по теме", "Related", ja: "関連", pt: "Relacionado", zh: "相关"), LABEL, Tone::Dim);
        let (mut x, mut y) = (X0 + 10.0, y + 18.0 + 15.0 + 8.0);
        for (i, &p) in to.iter().enumerate() {
            let name = link_name(page, p);
            let w = 11.0 + m(name, LABEL).ceil() + 6.0 + 11.0 + 9.0;
            if x + w > X0 + CW && x > X0 + 10.0 {
                (x, y) = (X0 + 10.0, y + 36.0);
            }
            b.put(REL + i as i32, Rect::new(x, y, w, 30.0), K::Rel(name));
            x += w + 6.0;
        }
        y + 30.0
    }

    /// What the search shows from `y` down; returns the y under it.
    pub(super) fn results(&self, b: &mut B, m: Measure<'_>, q: &str, y: f32) -> f32 {
        let found = self.found(q);
        if !found.is_empty() {
            return Self::groups(b, m, y, &found);
        }
        let none = tf!("Ничего не нашлось по запросу «{}». Попробуйте другое слово.", "No setting matches “{}”. Try another word.", ja: "「{}」に一致する設定はありません。別の言葉をお試しください。", pt: "Nenhuma configuração corresponde a “{}”. Tente outra palavra.", zh: "没有与“{}”匹配的设置。请换个词试试。", self.query.trim());
        let mut y = y + 90.0;
        for line in wrap(m, &none, BODY, CW - 80.0) {
            b.put(0, Rect::new(X0 + 40.0, y, CW - 80.0, 19.5), K::Text { s: line, font: BODY, ink: Tone::Dim, align: Align::Center });
            y += 19.5;
        }
        y + 40.0
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// painting

/// The outline of a rounded rectangle and of a circle in the icons' 24 × 24 box.
fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (a, b) = (w - 2.0 * r, h - 2.0 * r);
    format!("M{} {y}h{a}a{r} {r} 0 0 1 {r} {r}v{b}a{r} {r} 0 0 1 -{r} {r}h-{a}a{r} {r} 0 0 1 -{r} -{r}v-{b}a{r} {r} 0 0 1 {r} -{r}z", x + r)
}

fn ci(x: f32, y: f32, r: f32) -> String {
    format!("M{} {y}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0z", x - r, d = 2.0 * r)
}

/// A tab's icon: the lines, and the part that is filled softly (`tabIc`).
fn tab_icon(page: Page) -> (&'static str, &'static str) {
    static ICONS: OnceLock<Vec<(Page, &'static str, &'static str)>> = OnceLock::new();
    let all = ICONS.get_or_init(|| {
        const PAL: &str = "M12 3.5a8.5 8.5 0 1 0 0 17c1.3 0 2.1-.9 2.1-2 0-1.5-1.3-1.8-1.3-3 0-1 .8-1.7 1.8-1.7h2.2a3.7 3.7 0 0 0 3.7-3.7C20.5 6.4 16.7 3.5 12 3.5z";
        const DROP: &str = "M12 3.2s6.3 6.2 6.3 11a6.3 6.3 0 0 1-12.6 0c0-4.8 6.3-11 6.3-11z";
        const PUZ: &str = "M9.5 6.3V5.6a2.1 2.1 0 1 1 4.2 0v.7H17a1.7 1.7 0 0 1 1.7 1.7v3h.5a2.1 2.1 0 1 1 0 4.2h-.5v3.3a1.7 1.7 0 0 1-1.7 1.7H6a1.7 1.7 0 0 1-1.7-1.7v-3.3H5a2.1 2.1 0 1 0 0-4.2h-.7V8A1.7 1.7 0 0 1 6 6.3z";
        const LENS: &str = "M12 3.5c2.4 2.5 3.5 5.3 3.5 8.5s-1.1 6-3.5 8.5c-2.4-2.5-3.5-5.3-3.5-8.5s1.1-6 3.5-8.5z";
        let s = str::to_string;
        let ring = ci(12.0, 12.0, 8.5);
        [
            (Page::Look, s(PAL) + "M7.7 12h.01M9.7 8.2h.01M14.2 7.8h.01", s(PAL)),
            (Page::Glass, s(DROP) + "M9 14.7a3.2 3.2 0 0 0 2.7 3", s("M5.8 13h12.4l.1 1.2a6.3 6.3 0 0 1-12.6 0z")),
            (Page::Templates, rr(4.0, 3.5, 16.0, 17.0, 3.0) + "M9 3.5v8l3-2.2 3 2.2v-8", s("M9 3.5h6v8l-3-2.2-3 2.2z")),
            (Page::Layout, rr(3.0, 4.5, 18.0, 15.0, 3.0) + "M3 14.8h18", s("M3 14.8h18v1.7a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z")),
            (Page::Items, s("M11 6.2h9M11 12h9M11 17.8h9M3.7 6.3l1.5 1.5 2.8-3M3.7 12.1l1.5 1.5 2.8-3") + &ci(5.8, 17.8, 1.5), String::new()),
            (Page::AppButtons, rr(5.0, 3.5, 14.0, 13.0, 3.6) + "M9.3 20.5h5.4", rr(5.0, 3.5, 14.0, 13.0, 3.6)),
            (Page::Displays, rr(2.5, 4.0, 13.5, 10.0, 2.2) + "M6.5 18h5.5M9.25 14v4M18.5 8.5h.8a2.2 2.2 0 0 1 2.2 2.2v7a2.2 2.2 0 0 1-2.2 2.2h-3.3", rr(2.5, 4.0, 13.5, 10.0, 2.2)),
            (Page::Keys, rr(2.5, 6.0, 19.0, 12.0, 2.6) + "M6.5 10h.01M10.2 10h.01M13.8 10h.01M17.5 10h.01M8.5 14.2h7", rr(2.5, 6.0, 19.0, 12.0, 2.6)),
            (Page::Shot, s("M4 8.5V7a3 3 0 0 1 3-3h1.5M15.5 4H17a3 3 0 0 1 3 3v1.5M20 15.5V17a3 3 0 0 1-3 3h-1.5M8.5 20H7a3 3 0 0 1-3-3v-1.5") + &ci(12.0, 12.0, 3.4), ci(12.0, 12.0, 3.4)),
            (Page::System, s(PUZ), s(PUZ)),
            (Page::Lang, ring.clone() + "M3.5 12h17" + LENS, s(LENS)),
            (Page::Upd, ring.clone() + "M12 7.8v7.7M8.7 12.3l3.3 3.3 3.3-3.3", ring.clone()),
            (Page::Help, ring.clone() + &ci(12.0, 12.0, 3.4) + "M6 6l3.6 3.6M18 6l-3.6 3.6M6 18l3.6-3.6M18 18l-3.6-3.6", ring + &ci(12.0, 12.0, 3.4)),
        ]
        .into_iter()
        .map(|(p, line, fill)| (p, &*line.leak(), &*fill.leak()))
        .collect()
    });
    all.iter().find(|i| i.0 == page).map_or(("", ""), |i| (i.1, i.2))
}

/// One of the project's own app icons in `r`; its handle is made once for a size and kept.
pub(super) fn art(c: &mut Canvas<'_>, ico: &'static [u8], r: Rect, op: f32) {
    use windows::Win32::UI::WindowsAndMessaging::HICON;
    thread_local!(static KEPT: std::cell::RefCell<Vec<(usize, i32, isize)>> = const { std::cell::RefCell::new(Vec::new()) });
    let key = (ico.as_ptr() as usize, (r.w * c.scale()).round() as i32);
    let icon = KEPT.with_borrow_mut(|k| match k.iter().find(|i| (i.0, i.1) == key) {
        Some(i) => i.2,
        None => {
            let icon = glass::hicon(ico, key.1);
            k.push((key.0, key.1, icon));
            icon
        }
    });
    c.hicon(HICON(icon as *mut _), r, op);
}

/// The parts of the frame.
pub(super) fn draw(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, d: &Dc<'_>) {
    let r = it.r;
    match &it.k {
        K::NavBg => {
            c.fill(r, 0.0, Rgba::white(0.03));
            c.fill(Rect::new(r.x + r.w, r.y, 1.0, r.h), 0.0, Rgba::white(0.07));
        }
        K::NavTitle => {
            c.icon(icons::GEAR, (r.x + 9.0, r.cy()), 18.0, 1.8, SOFT, 0.0);
            c.text_fit(t!("Настройки панели", "Bar settings", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置"), Rect::new(r.x + 28.0, r.y, r.w - 28.0, r.h), Font::new(14.0, 600), INK, Align::Start);
        }
        K::Nav { n, on, dot, small } => {
            let hot = f.hover(it.id, 140, EASE);
            row_plate(c, r, 12.0, *on, 0.0, 0.05, hot, d.accent);
            let side = if *small { (r.h - 6.0).min(22.0) } else { 28.0 };
            art(c, SECS[*n].ico, Rect::new(r.x + 10.0 + (28.0 - side) / 2.0, r.cy() - side / 2.0, side, side), 1.0);
            let (name, sub) = section_name(*n);
            let w = r.w - 50.0 - if *dot { 22.0 } else { 8.0 };
            if *small {
                c.text_fit(name, Rect::new(r.x + 50.0, r.y, w, r.h), MEDIUM, INK, Align::Start);
            } else {
                c.text_fit(name, Rect::new(r.x + 50.0, r.cy() - 16.0, w, 16.0), MEDIUM, INK, Align::Start);
                c.text_fit(sub, Rect::new(r.x + 50.0, r.cy() + 1.5, w, 14.0), Font::new(11.5, 400), DIM, Align::Start);
            }
            if *dot {
                c.circle(r.x + r.w - 13.0, r.cy(), 3.0, d.accent);
            }
        }
        K::About { sub, on } => {
            let hot = f.hover(it.id, 140, EASE);
            row_plate(c, r, 14.0, *on, 0.045, 0.08, hot, d.accent);
            art(c, SECS[ABOUT].ico, Rect::new(r.x + 10.0, r.cy() - 15.0, 30.0, 30.0), 1.0);
            c.text_fit("WinRust:RE", Rect::new(r.x + 52.0, r.cy() - 16.0, r.w - 60.0, 16.0), MEDIUM, INK, Align::Start);
            c.text_fit(sub, Rect::new(r.x + 52.0, r.cy() + 1.5, r.w - 60.0, 14.0), Font::new(11.5, 400), DIM, Align::Start);
        }
        K::Head { title, sub } => {
            let big = Font::new(17.0, 600).tracking(-0.01);
            if sub.is_empty() {
                c.text_fit(title, Rect::new(r.x, r.cy() - 11.0, r.w, 22.0), big, INK, Align::Start);
            } else {
                c.text_fit(title, Rect::new(r.x, r.y + 1.0, r.w, 22.0), big, INK, Align::Start);
                c.text_fit(sub, Rect::new(r.x, r.y + 24.0, r.w, 16.0), Font::new(12.5, 400), DIM, Align::Start);
            }
        }
        K::HeadBtn { icon, label } => {
            let hot = f.hover(it.id, 140, EASE);
            c.fill(r, 9.0, Rgba::white(0.06).mix(Rgba::white(0.12), hot));
            let ink = SOFT.mix(INK, hot);
            c.icon(icon, (r.x + 18.0, r.cy()), 14.0, 2.2, ink, 0.0);
            c.text(label, Rect::new(r.x + 32.0, r.y, r.w - 40.0, r.h), LABEL, ink, Align::Start);
        }
        K::IconBtn { icon, size, stroke } => {
            let hot = f.hover(it.id, 140, EASE);
            c.fill(r, 9.0, Rgba::white(0.08 * hot));
            c.icon(icon, (r.cx(), r.cy()), *size, *stroke, SOFT.mix(INK, hot), 0.0);
        }
        K::Tab { page, on, dot, icon } => {
            let hot = f.hover(it.id, 140, EASE);
            let sel = f32::from(*on);
            c.fill(r, 10.0, Rgba::white(0.045).mix(Rgba::white(0.09), hot).mix(d.accent.fade(0.22), sel));
            let mut x = r.x + 13.0;
            if *icon {
                let (line, fill) = tab_icon(*page);
                let ink = if *on { d.accent.accent_text() } else { SOFT.mix(INK, hot) };
                let at = (r.x + 18.0, r.cy());
                if !fill.is_empty() {
                    c.glyph(fill, at, 16.0, ink.fade(0.26));
                }
                c.icon(line, at, 16.0, 1.8, ink, 0.0);
                x = r.x + 33.0;
            }
            c.text(tab_name(*page), Rect::new(x, r.y, r.w, r.h), TAB_FONT, if *on { INK } else { SOFT.mix(INK, hot) }, Align::Start);
            if *dot {
                c.circle(r.x + r.w - 15.0, r.cy(), 3.0, d.accent);
            }
        }
        K::GroupLink(s) => {
            let ink = SOFT.mix(INK, f.hover(it.id, 140, EASE));
            let w = c.measure(s, LABEL).ceil().min(r.w - 18.0);
            c.text_fit(s, Rect::new(r.x, r.y, w + 1.0, r.h), LABEL, ink, Align::Start);
            c.icon(CHEVRON, (r.x + w + 11.0, r.cy()), 12.0, 2.4, ink, 0.0);
        }
        K::Rel(s) => {
            let hot = f.hover(it.id, 140, EASE);
            let ink = SOFT.mix(INK, hot);
            c.fill(r, 9.0, Rgba::white(0.05).mix(Rgba::white(0.1), hot));
            c.text(s, Rect::new(r.x + 11.0, r.y, r.w - 26.0, r.h), LABEL, ink, Align::Start);
            c.icon(CHEVRON, (r.x + r.w - 9.0 - 5.5, r.cy()), 11.0, 2.4, ink, 0.0);
        }
        _ => {}
    }
}

/// The plate of a section: `rest` and `lit` of the ink, or the accent on the current one.
#[allow(clippy::too_many_arguments)]
fn row_plate(c: &mut Canvas<'_>, r: Rect, rad: f32, on: bool, rest: f32, lit: f32, hot: f32, accent: Rgba) {
    c.fill(r, rad, if on { accent.fade(0.17 + 0.05 * hot) } else { Rgba::white(rest).mix(Rgba::white(lit), hot) });
}
