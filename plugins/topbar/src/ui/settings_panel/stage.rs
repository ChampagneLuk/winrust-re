//! The pictures over the rows: what the bar, the island, the windows or Start look like with the settings as they are. Some
//! parts can be pressed: a button of the bar on "What is on the bar", an edge of the screen on "Position", a size of Start.
use winrust_common::glass;

use super::frame::art;
use super::*;
use crate::ui::gfx::Xf;

/// A part of a picture.
#[derive(Clone)]
pub(super) enum P {
    /// The card and the bar of "What is on the bar".
    Strip { bar: Rect },
    /// One of its buttons, by its place in `STRIP`'s order; `on`: it is on the bar.
    Button { n: usize, on: bool },
    /// What is always there: an app, a gap, the time.
    App(&'static [u8]),
    Gap,
    Time,
    /// The screen with the bar where it is, and an edge it can go to.
    Place,
    Edge(usize),
    Apps,
    Island(usize),
    Windows(usize),
    /// A size of Start as a screen, and the words under it.
    Start { compact: bool, on: bool },
    StartName { compact: bool, on: bool },
}

/// How high a screen with Start on it is.
const START_H: f32 = 218.0;
const SMALL_BOLD: Font = Font::new(11.0, 600);
/// The buttons of the bar's picture in the order of their ids: what stands there (a word, or an icon) and what it is called.
fn strip_button(n: usize) -> (&'static str, &'static str, &'static str) {
    match n {
        0 => ("", SEARCH, t!("Поиск", "Search", ja: "検索", pt: "Pesquisa", zh: "搜索")),
        1 => ("", "M3.5 8.5h11v9h-11zM8 5.5h11v9", t!("Представление задач", "Task view", ja: "タスク ビュー", pt: "Visão de tarefas", zh: "任务视图")),
        2 => ("CPU", "", t!("Процессор", "Processor", ja: "プロセッサ", pt: "Processador", zh: "处理器")),
        3 => ("RAM", "", t!("Память", "Memory", ja: "メモリ", pt: "Memória", zh: "内存")),
        4 => ("GPU", "", t!("Видеокарта", "Graphics card", ja: "グラフィックス", pt: "Placa de vídeo", zh: "显卡")),
        5 => ("", "M7 4v15M3.5 15.5L7 19l3.5-3.5M17 20V5M13.5 8.5L17 5l3.5 3.5", t!("Сеть", "Network", ja: "ネットワーク", pt: "Rede", zh: "网络")),
        6 => ("", "M6 14l6-6 6 6", t!("Скрытые значки", "Hidden icons", ja: "隠れているアイコン", pt: "Ícones ocultos", zh: "隐藏的图标")),
        7 => (if lang() == Lang::Ru { "RUS" } else { "ENG" }, "", t!("Язык ввода", "Input language", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言")),
        8 => ("", "M4 12a8 8 0 1 0 2.5-5.8M4 4v5h5", t!("Перезагрузка", "Restart", ja: "再起動", pt: "Reiniciar", zh: "重启")),
        9 => ("", NEWS_POWER, t!("Выключение", "Shut down", ja: "シャットダウン", pt: "Desligar", zh: "关机")),
        10 => ("", "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z", t!("Гибернация", "Hibernate", ja: "休止状態", pt: "Hibernar", zh: "休眠")),
        11 => ("", TRASH, t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站")),
        _ => ("", icons::GEAR, t!("Настройки панели", "Bar settings", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置")),
    }
}

/// Bottom, left, right: the order of `SIDE` and `GHOST`.
const SIDES: [Side; 3] = [Side::Bottom, Side::Left, Side::Right];

impl P {
    pub(super) fn tip(&self) -> Option<String> {
        match self {
            Self::Button { n, on } => {
                let what = if *on { t!("убрать", "remove", ja: "削除", pt: "remover", zh: "移除") } else { t!("добавить", "add", ja: "追加", pt: "adicionar", zh: "添加") };
                Some(format!("{} · {what}", strip_button(*n).2))
            }
            Self::Edge(0) => Some(t!("Панель снизу", "Bar at the bottom", ja: "バーを下に", pt: "Barra embaixo", zh: "任务栏在底部").to_string()),
            Self::Edge(1) => Some(t!("Панель слева", "Bar on the left", ja: "バーを左に", pt: "Barra à esquerda", zh: "任务栏在左侧").to_string()),
            Self::Edge(_) => Some(t!("Панель справа", "Bar on the right", ja: "バーを右に", pt: "Barra à direita", zh: "任务栏在右侧").to_string()),
            _ => None,
        }
    }
}

/// The settings behind the buttons of the bar's picture, in the order of their ids (`STRIP + n`).
pub(super) fn strip_flags() -> [&'static style::Flag; 13] {
    use style::{CPU_WIDGET, GPU_WIDGET, NET_WIDGET, RAM_WIDGET, SHOW_GEAR, SHOW_HIBERNATE, SHOW_INPUT_LANGUAGE, SHOW_RECYCLE, SHOW_RESTART, SHOW_SEARCH, SHOW_SHUTDOWN, SHOW_TASKVIEW, SHOW_TRAY};
    [&SHOW_SEARCH, &SHOW_TASKVIEW, &CPU_WIDGET, &RAM_WIDGET, &GPU_WIDGET, &NET_WIDGET, &SHOW_TRAY, &SHOW_INPUT_LANGUAGE, &SHOW_RESTART, &SHOW_SHUTDOWN, &SHOW_HIBERNATE, &SHOW_RECYCLE, &SHOW_GEAR]
}

impl SettingsPanel {
    /// The picture of the page at `y`; returns where what is under it begins (`y` itself: the page has none).
    pub(super) fn stage(&self, b: &mut B, m: Measure<'_>, y: f32) -> f32 {
        match self.page {
            Page::Glass => {
                let (on, why) = (style::GLASS.get(), (self.info.glass)());
                b.put(0, Rect::new(X0, y, CW, 140.0), K::GlassPreview { on, flat: on && why.is_some() });
                y + 152.0
            }
            Page::Layout => {
                let r = Rect::new(X0, y, CW, 156.0);
                b.put(0, r, K::Stage(P::Place));
                for (n, &side) in SIDES.iter().enumerate() {
                    if side != style::side() {
                        b.put(GHOST + n as i32, ghost(r, side), K::Stage(P::Edge(n)));
                    }
                }
                y + 168.0
            }
            Page::Items => self.strip(b, m, y) + 12.0,
            Page::AppButtons => {
                b.put(0, Rect::new(X0, y, CW, 128.0), K::Stage(P::Apps));
                y + 140.0
            }
            Page::Displays if !self.displays.is_empty() => self.pictures(b, y) + 8.0,
            Page::Island | Page::Windows => {
                let island = self.page == Page::Island;
                let w = (CW - 20.0) / 3.0;
                b.op = if island && !style::ISLAND.get() { 0.42 } else { 1.0 };
                for n in 0..3 {
                    let r = Rect::new(X0 + n as f32 * (w + 10.0), y, w, 104.0);
                    b.put(0, r, K::Stage(if island { P::Island(n) } else { P::Windows(n) }));
                    b.put(0, Rect::new(r.x, y + 111.0, w, 15.0), K::Text { s: caption(island, n).to_string(), font: SMALL, ink: Tone::Dim, align: Align::Center });
                }
                b.op = 1.0;
                y + 138.0
            }
            _ => y,
        }
    }

    /// Why there is no glass, over the rows of its page (nothing when it is there, or off); returns the y under it.
    pub(super) fn glass_note(&self, b: &mut B, y: f32) -> f32 {
        let Some(sub) = (self.info.glass)().filter(|_| style::GLASS.get()).and_then(glass_note) else { return y };
        b.put(0, Rect::new(X0 + 4.0, y + 4.0, CW - 8.0, 44.0), K::GlassNote { title: t!("Стекло недоступно", "Glass is unavailable", ja: "ガラスを使用できません", pt: "Vidro indisponível", zh: "玻璃不可用"), sub });
        y + 60.0
    }

    /// The bar as it is now, with every button it can have: the ones that are off are dim and come back with a click.
    pub(super) fn strip(&self, b: &mut B, m: Measure<'_>, y: f32) -> f32 {
        const APPS: [&[u8]; 3] = [glass::EXPLORER, glass::STORE, glass::MUSIC];
        let card = Rect::new(X0, y, CW, 97.0);
        let bar = Rect::new(X0 + 12.0, y + 16.0, CW - 24.0, 44.0);
        b.put(0, card, K::Stage(P::Strip { bar }));
        let on = |n: usize| if n == 0 { Self::search_now() > 0 } else { strip_flags()[n].get() };
        // the groups with a thin line between them; a computer that can not hibernate has no button for that
        let groups: [&[usize]; 6] = [&[12, 0, 1], &[], &[2, 3, 4, 5], &[6, 7], &[8, 9, 10, 11], &[]];
        let mut parts: Vec<(i32, f32, P)> = Vec::new();
        for (g, buttons) in groups.into_iter().enumerate() {
            if g > 0 {
                parts.push((0, 9.0, P::Gap));
            }
            parts.extend(buttons.iter().filter(|&&n| n != 10 || self.sys.hibernate).map(|&n| (STRIP + n as i32, (m(strip_button(n).0, SMALL_BOLD).ceil() + 8.0).max(27.0), P::Button { n, on: on(n) })));
            match g {
                1 => parts.extend(APPS.map(|a| (0, 27.0, P::App(a)))),
                5 => parts.push((0, m("03:57", SMALL_BOLD.tabular()).ceil() + 8.0, P::Time)),
                _ => {}
            }
        }
        let all = parts.iter().map(|p| p.1 + 1.0).sum::<f32>() - 1.0;
        let gap = 1.0 + ((bar.w - 8.0 - all) / (parts.len() - 1) as f32).min(0.0); // (squeezed when a font is wide)
        let mut x = bar.cx() - (all + (gap - 1.0) * (parts.len() - 1) as f32) / 2.0;
        for (id, w, p) in parts {
            b.put(id, Rect::new(x, bar.cy() - 15.0, w, 30.0), K::Stage(p));
            x += w + gap;
        }
        let words = t!("Нажмите на значок, чтобы убрать его с панели или вернуть", "Click an icon to take it off the bar or put it back", ja: "アイコンをクリックして削除・追加", pt: "Clique em um ícone para remover ou devolver", zh: "点击图标可移除或放回");
        b.put(0, Rect::new(card.x + 12.0, y + 70.0, card.w - 24.0, 15.0), K::Text { s: words.to_string(), font: SMALL, ink: Tone::Dim, align: Align::Center });
        y + card.h
    }

    /// The two sizes of Start as screens side by side, each with its name; returns the height of the row.
    pub(super) fn start_pictures(b: &mut B, y: f32) -> f32 {
        let (x, w) = (X0 + 11.0, (CW - 22.0 - 10.0) / 2.0);
        b.text(Rect::new(x + 4.0, y + 10.0, 300.0, 16.0), super::pages::start_size_name(), BODY, Tone::Ink);
        for k in 0..2 {
            let (compact, r) = (k == 1, Rect::new(x + k as f32 * (w + 10.0), y + 35.0, w, START_H));
            let on = compact == style::START_COMPACT.get();
            // the words are a part of the same button
            b.put(0, r, K::Stage(P::Start { compact, on }));
            b.put(START_SIZE + k, Rect::new(r.x, r.y, w, START_H + 24.0), K::Stage(P::StartName { compact, on }));
        }
        35.0 + START_H + 24.0 + 12.0
    }
}

/// What the three little pictures of the island and the windows show, as the settings are.
fn caption(island: bool, n: usize) -> &'static str {
    let (stick, snap, here) = (crate::stick(), crate::drag_snap(), style::alttab_per_monitor());
    match (island, n) {
        (true, 0) => t!("Ничего не происходит", "Nothing going on", ja: "何もないとき", pt: "Nada acontecendo", zh: "空闲时"),
        (true, 1) => t!("Играет музыка", "Music is playing", ja: "音楽の再生中", pt: "Tocando música", zh: "播放音乐时"),
        (true, _) => t!("Окно развёрнуто", "Window is maximized", ja: "ウィンドウ最大化時", pt: "Janela maximizada", zh: "窗口最大化时"),
        (_, 0) if stick => t!("Окна прилипают", "Windows stick together", ja: "吸着する", pt: "Janelas grudam", zh: "窗口吸附"),
        (_, 0) => t!("Окна сами по себе", "Windows stay apart", ja: "吸着しない", pt: "Janelas soltas", zh: "窗口不吸附"),
        (_, 1) if snap => t!("У края: половина экрана", "At the edge: half the screen", ja: "端で半分に", pt: "Na borda: meia tela", zh: "边缘：半屏"),
        (_, 1) => t!("У края: просто окно", "At the edge: just a window", ja: "端でもそのまま", pt: "Na borda: só a janela", zh: "边缘：保持原样"),
        _ if here => t!("Alt+Tab: этот монитор", "Alt+Tab: this monitor", ja: "Alt+Tab: このモニター", pt: "Alt+Tab: este monitor", zh: "Alt+Tab：此显示器"),
        _ => t!("Alt+Tab: все окна", "Alt+Tab: every window", ja: "Alt+Tab: すべて", pt: "Alt+Tab: todas as janelas", zh: "Alt+Tab：所有窗口"),
    }
}

/// The dashed edge of the picture `r` where the bar would be on `side`.
fn ghost(r: Rect, side: Side) -> Rect {
    match side {
        Side::Bottom => Rect::new(r.x + 36.0, r.y + r.h - 26.0, r.w - 72.0, 20.0),
        Side::Left => Rect::new(r.x + 6.0, r.y + 14.0, 20.0, r.h - 28.0),
        Side::Right => Rect::new(r.x + r.w - 26.0, r.y + 14.0, 20.0, r.h - 28.0),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// painting

const fn lit(rgb: u32, a: f32) -> Rgba {
    Rgba::new(((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, a)
}

const NIGHT: Rgba = lit(0x05_0506, 1.0);
const SKY: Rgba = lit(0x62_a0ea, 1.0);

pub(super) fn draw(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, p: &P, d: &Dc<'_>) {
    let r = it.r;
    match p {
        P::Strip { bar } => {
            c.fill(r, 14.0, Rgba::white(0.035));
            c.fill(*bar, 11.0, if style::light() { Rgba::colorref(pal().bg) } else { lit(0x0c_0d11, 0.75) });
            c.ring(*bar, 11.0, 1.0, Rgba::white(0.1));
        }
        P::Button { n, on } => {
            let hot = f.hover(it.id, 140, EASE);
            let live = f.tween(it.id, 3, f32::from(*on), 160, EASE);
            let (word, icon, _) = strip_button(*n);
            c.fill(r, 7.0, Rgba::white(0.12 * hot));
            c.faded((0.6 + 0.4 * live).max(hot), |c| {
                let ink = look::T4.mix(INK, live.max(hot));
                c.ring(r, 7.0, 1.0, Rgba::white(0.16 * (1.0 - live)));
                if icon.is_empty() {
                    c.text(word, r, SMALL_BOLD, ink, Align::Center);
                } else {
                    c.icon(icon, (r.cx(), r.cy()), 15.0, 1.9, ink, 0.0);
                }
            });
        }
        P::App(ico) => art(c, ico, Rect::new(r.cx() - 9.0, r.cy() - 9.0, 18.0, 18.0), 1.0),
        P::Gap => c.fill(Rect::new(r.cx() - 0.5, r.cy() - 9.0, 1.0, 18.0), 0.0, Rgba::white(0.14)),
        P::Time => c.text("03:57", r, SMALL_BOLD.tabular(), DIM, Align::Center),
        P::Place => draw_place(c, f, r, d),
        P::Edge(n) => {
            let hot = f.hover(it.id, 140, EASE);
            // (an edge at a side goes behind a bar that is as long as the bottom one)
            let behind = *n > 0 && style::side() == Side::Bottom && style::style() != Style::Dock && !style::FIT_CONTENT.get() && style::autohide_mode() != style::AutoHide::Always;
            let high = if behind { r.h + 14.0 - bar_thick() - bar_edge() } else { r.h + 1.0 };
            c.clipped(Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, high + 1.0), |c| c.faded(0.75 + 0.25 * hot, |c| {
                c.fill(r, 8.0, lit(0x08_0a10, 0.34).mix(d.accent.fade(0.38), hot));
                c.dashed_round(r, 8.0, 1.0, 3.0, 3.0, Rgba::pure_white(0.34).mix(d.accent, hot));
                let arrow = ["M12 6v11M7.5 12.5L12 17l4.5-4.5", "M18 12H7M11.5 7.5L7 12l4.5 4.5", "M6 12h11M12.5 7.5L17 12l-4.5 4.5"][*n];
                c.icon(arrow, (r.cx(), r.cy()), 13.0, 2.4, Rgba::pure_white(0.9), 0.0);
            }));
        }
        P::Apps => draw_apps(c, f, r, d),
        P::Island(n) => draw_island(c, r, *n, d),
        P::Windows(n) => draw_windows(c, r, *n, d),
        P::Start { compact, on } => draw_start(c, f, r, *compact, *on, d),
        P::StartName { compact, on } => {
            // the ring of the picture lies over it, and with it the radio button and the name
            let hot = f.hover(it.id, 140, EASE);
            let pic = Rect::new(r.x, r.y, r.w, START_H);
            if *on {
                c.ring(pic, 12.0, 2.0, d.accent);
            } else {
                c.ring(pic, 12.0, 1.0 + hot, Rgba::white(0.14 + 0.14 * hot));
            }
            let dot = Rect::new(r.x + 3.0, r.y + r.h - 17.0, 14.0, 14.0);
            if *on {
                c.ring(dot, 7.0, 4.5, d.accent);
            } else {
                c.ring(dot, 7.0, 1.5, Rgba::white(0.32));
            }
            let name = super::pages::start_sizes()[usize::from(*compact)];
            c.text_fit(name, Rect::new(r.x + 25.0, dot.y - 1.0, r.w - 30.0, 16.0), Font::new(12.5, 500), if *on { INK } else { SOFT.mix(INK, hot) }, Align::Start);
        }
    }
}

/// A window of the pictures: its fill, a strip of a title, and three dots.
fn window(c: &mut Canvas<'_>, r: Rect, rad: f32) {
    c.outside(r, rad, |c| c.shadow(r, rad, 8.0, 20.0, Rgba::new(0.0, 0.0, 0.0, 0.34)));
    c.fill(r, rad, if style::light() { lit(0xf4_f5f8, 1.0) } else { lit(0x26_2932, 1.0) });
    c.clipped(Rect::new(r.x, r.y, r.w, 15.0), |c| c.fill(Rect::new(r.x, r.y, r.w, 40.0), rad, Rgba::white(0.07)));
    for k in 0..3 {
        c.circle(r.x + r.w - 7.0 - 1.4 - 6.4 * k as f32, r.y + 7.5, 1.4, Rgba::white(0.5));
    }
    c.ring(r, rad, 0.5, Rgba::white(0.24));
}

/// The pointer: 13 px, its tip at `(x, y)`.
fn pointer(c: &mut Canvas<'_>, x: f32, y: f32) {
    const ARROW: &str = "M5 2.5l14 10.5-6.5 1L9 20.5z";
    let at = (x + 6.5 - 5.0 * 13.0 / 24.0, y + 6.5 - 2.5 * 13.0 / 24.0);
    c.icon(ARROW, at, 13.0, 3.2, lit(0x11_1111, 1.0), 0.0);
    c.glyph(ARROW, at, 13.0, Rgba::pure_white(1.0));
}

/// Start as four squares of the accent.
fn squares(c: &mut Canvas<'_>, r: Rect, accent: Rgba) {
    let s = (r.w - 1.0) / 2.0;
    for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        c.fill(Rect::new(r.x + i * (s + 1.0), r.y + j * (s + 1.0), s, s), 1.0, accent);
    }
}

/// The fill of the bar in the pictures: the theme's own, never so clear that the picture loses it.
fn bar_fill() -> Rgba {
    Rgba::colorref(pal().bg).alpha((f32::from(style::bar_opacity()) / 100.0).max(0.3))
}

/// How thick the bar is on the picture of its place, and how far it stands from the edge.
fn bar_thick() -> f32 {
    match style::bar_size() {
        style::TINY => 16.0,
        0 => 20.0,
        1 => 24.0,
        _ => 30.0,
    }
}

fn bar_edge() -> f32 {
    if style::style() == Style::Classic { 0.0 } else { 6.0 }
}

/// The screen with a window and the bar: its edge, size, style, what is on the left, whether it hides or lies over windows.
fn draw_place(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, d: &Dc<'_>) {
    const APPS: [&[u8]; 5] = [glass::EXPLORER, glass::STORE, glass::NOTEPAD, glass::MUSIC, glass::PHOTO];
    let (side, st) = (style::side(), style::style());
    let (dock, bottom) = (st == Style::Dock, side == Side::Bottom);
    let (thick, edge) = (bar_thick(), bar_edge());
    let icon = thick - 10.0;
    let (gap, pad) = (7.0, 9.0);
    let run = 6.0 * icon + 5.0 * gap; // Start and five apps
    let clock = Font::new(9.0, 500).tabular();
    let time = if bottom { c.measure("03:57", clock).ceil() } else { 0.0 };
    // as long as its contents (the dock, "Fit width to content"), or the whole edge
    let short = dock || bottom && style::FIT_CONTENT.get();
    let (along, across) = if bottom { (r.w, r.h) } else { (r.h, r.w) };
    let long = if short { run + 2.0 * pad + if bottom { 11.0 + time } else { -4.0 } } else { along - 2.0 * edge };
    let from = (along - long) / 2.0;
    // a bar that always hides leaves 3 px at its edge
    let hides = style::autohide_mode() == style::AutoHide::Always;
    let near = if hides { 3.0 - thick } else { edge };
    let mut slide = |slot: u8, to: f32| f.tween(PREVIEW, slot, to, 300, SNAP);
    let (from, long, near, thick) = (slide(0, from), slide(1, long), slide(2, near), slide(3, thick));
    let bar = match side {
        Side::Bottom => Rect::new(r.x + from, r.y + across - near - thick, long, thick),
        Side::Left => Rect::new(r.x + near, r.y + from, thick, long),
        Side::Right => Rect::new(r.x + across - near - thick, r.y + from, thick, long),
    };
    let taken = if hides || style::BAR_OVER.get() && !style::autohide() { 0.0 } else { thick + edge };
    let taken = f.tween(PREVIEW, 4, taken, 300, SNAP);
    wallpaper(c, r, 14.0, d.walls.and_then(|w| w.preview.as_ref()), 1.0, false);
    c.masked(r, 14.0, Xf::NONE, |c| {
        let (l, ri, bo) = match side {
            Side::Bottom => (34.0, 34.0, taken + 10.0),
            Side::Left => (taken + 10.0, 34.0, 34.0),
            Side::Right => (34.0, taken + 10.0, 34.0),
        };
        window(c, Rect::new(r.x + l, r.y + 12.0, r.w - l - ri, r.h - 12.0 - bo), 7.0);
        let rad = match st {
            Style::Classic => 0.0,
            Style::Floating => 7.0,
            Style::Dock => 9.0,
        };
        c.fill(bar, rad, bar_fill());
        c.ring(bar, rad, 0.5, Rgba::white(0.24));
        // what stands on it: Start (alone in the corner, when it is set so), the apps, the time at the end
        let left = !dock && (style::align_left() && bottom);
        let apart = !dock && style::start_left();
        let end = if bottom && short { 11.0 + time } else { 0.0 };
        let mut at = if left || short && !dock { pad } else { ((if bottom { bar.w } else { bar.h }) - run - end) / 2.0 };
        if apart && !left {
            at += (icon + gap) / 2.0;
        }
        let spot = |at: f32| if bottom { Rect::new(bar.x + at, bar.cy() - icon / 2.0, icon, icon) } else { Rect::new(bar.cx() - icon / 2.0, bar.y + at, icon, icon) };
        let start = if apart { pad } else { at };
        if !apart || left {
            at += icon + gap;
        }
        squares(c, spot(start).inset(icon * 0.1), d.accent);
        for ico in APPS {
            art(c, ico, spot(at), 1.0);
            at += icon + gap;
        }
        if bottom {
            c.text("03:57", Rect::new(bar.x + bar.w - 10.0 - time, bar.y, time + 2.0, bar.h), clock, SOFT, Align::Start);
        }
    });
    c.ring(r, 14.0, 1.0, Rgba::white(0.12));
}

/// Six app buttons on the bar: the size, the gap, the marks, what a program that wants attention does, and an icon under the
/// pointer.
fn draw_apps(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, d: &Dc<'_>) {
    use style::DockIcon;
    const APPS: [&[u8]; 6] = [glass::STORE, glass::EXPLORER, glass::NOTEPAD, glass::MUSIC, glass::MAIL, glass::CALENDAR];
    let (st, on) = (style::style(), style::GLASS.get());
    let icon = match style::app_icon() {
        _ if on && st == Style::Dock => match style::dock_icon() {
            DockIcon::S => 24.0,
            DockIcon::M => 30.0,
            DockIcon::L => 34.0,
            DockIcon::Xl => 38.0,
        },
        0 => 28.0,
        px => f32::from(px),
    };
    let icon = f.tween(PREVIEW, 10, icon, 200, SNAP);
    let gap = [0.0, 2.0, 4.0, 8.0, 12.0][style::ICON_GAPS.iter().position(|&g| g == style::icon_gap()).unwrap_or(2)];
    let gap = f.tween(PREVIEW, 11, gap, 200, SNAP);
    let (bw, bh) = (icon + 14.0, icon + 24.0);
    let run = 6.0 * bw + 5.0 * gap;
    let (bar, rad) = match st {
        Style::Classic => (Rect::new(r.x, r.y + r.h - bh, r.w, bh), 0.0),
        Style::Floating => (Rect::new(r.x + 10.0, r.y + r.h - 10.0 - bh, r.w - 20.0, bh), 12.0),
        Style::Dock => (Rect::new(r.cx() - run / 2.0 - 6.0, r.y + r.h - 10.0 - bh, run + 12.0, bh), 15.0),
    };
    wallpaper(c, r, 14.0, d.walls.and_then(|w| w.preview.as_ref()), 1.0, false);
    c.masked(r, 14.0, Xf::NONE, |c| {
        c.fill(bar, rad, bar_fill());
        c.ring(bar, rad, 0.5, Rgba::white(0.2));
        let mark = style::mark();
        for (i, ico) in APPS.into_iter().enumerate() {
            let b = Rect::new(bar.cx() - run / 2.0 + i as f32 * (bw + gap), bar.y, bw, bh);
            let plate = Rect::new(b.x, b.y + 5.0, b.w, b.h - 10.0);
            if i == 1 {
                c.fill(plate, 9.0, Rgba::white(0.1));
            }
            if i == 5 && !style::ATTENTION_DOT.get() {
                c.fill(plate, 9.0, lit(0xff_a348, 0.34));
            }
            let mut spot = Rect::new(b.cx() - icon / 2.0, b.cy() - icon / 2.0, icon, icon);
            if i == 2 && on {
                if style::DOCK_LIFT.get() {
                    let big = icon * 1.2;
                    spot = Rect::new(b.cx() - big / 2.0, spot.y + icon - big - 5.0, big, big);
                }
                if style::DOCK_LABEL.get() {
                    let (name, font) = (t!("Блокнот", "Notepad", ja: "メモ帳", pt: "Bloco de notas", zh: "记事本"), Font::new(11.5, 500));
                    let w = c.measure(name, font).ceil() + 18.0;
                    let chip = Rect::new(b.cx() - w / 2.0, bar.y - 10.0 - 24.0, w, 24.0);
                    c.fill(chip, 8.0, lit(0x14_161d, 0.9));
                    c.text(name, chip, font, Rgba::pure_white(0.95), Align::Center);
                }
            }
            art(c, ico, spot, 1.0);
            // the marks of the programs that run: a long one under the current, short ones under the rest
            let wide = match i {
                1 => 16.0,
                2.. => 7.0,
                _ => 0.0,
            };
            let wide = if mark == style::Mark::Dot && wide > 0.0 { 3.0 } else { wide };
            if wide > 0.0 && mark != style::Mark::None {
                c.fill(Rect::new(b.cx() - wide / 2.0, b.y + b.h - 6.0, wide, 3.0), 1.5, if i == 1 { d.accent } else { Rgba::white(0.5) });
            }
            if i == 4 && style::DISCORD_COUNT.get() {
                let n = Rect::new(b.x + b.w - 16.0, b.y + 4.0, 15.0, 15.0);
                c.fill(n, 7.5, lit(0xe5_484d, 1.0));
                c.text("3", n, Font::new(9.5, 600), Rgba::pure_white(1.0), Align::Center);
            }
            if i == 5 && style::ATTENTION_DOT.get() {
                c.circle(b.x + b.w - 9.0, b.y + 11.0, 4.0, lit(0xff_a348, 1.0));
            }
        }
    });
    c.ring(r, 14.0, 1.0, Rgba::white(0.12));
}

/// The frame of a little picture: the wallpaper dimmed, what `draw` puts on it, and the ring.
fn picture(c: &mut Canvas<'_>, r: Rect, d: &Dc<'_>, draw: impl FnOnce(&mut Canvas<'_>)) {
    wallpaper(c, r, 11.0, d.walls.and_then(|w| w.card.as_ref()), 0.55, false);
    c.masked(r, 11.0, Xf::NONE, draw);
    c.ring(r, 11.0, 1.0, Rgba::white(0.12));
}

/// The island in `r`'s middle at the top, as its settings make it: with nothing going on (0), with music (1), over a maximized
/// window (2).
fn draw_island(c: &mut Canvas<'_>, r: Rect, n: usize, d: &Dc<'_>) {
    let notch = style::ISLAND_NOTCH.get();
    let (thin, max) = (style::ISLAND_THIN.get(), style::island_max());
    picture(c, r, d, |c| {
        let w = if n < 2 {
            Rect::new(r.x + 26.0, r.y + 44.0, r.w - 52.0, r.h - 32.0)
        } else {
            let room = if max == style::IslandMax::Room { if notch { 26.0 } else { 35.0 } } else { 0.0 };
            Rect::new(r.x, r.y + room, r.w, r.h - room + 12.0)
        };
        window(c, w, if n < 2 { 7.0 } else { 0.0 });
        let line = if n == 2 { max == style::IslandMax::Line } else { n == 0 && thin };
        if line {
            let l = Rect::new(r.cx() - 22.0, r.y + if notch { 0.0 } else { 5.0 }, 44.0, 4.0);
            c.fill(l, 2.0, NIGHT);
            c.ring(l, 2.0, 0.5, Rgba::pure_white(0.16));
            return;
        }
        let font = Font::new(9.5, 500).tabular();
        let words = match n {
            0 if style::ISLAND_PC.get() => "14:05 · CPU 12% · 48%",
            0 => "14:05 · 82%",
            _ => "Nightcall",
        };
        let tw = c.measure(words, font).ceil();
        let music = n > 0;
        let (h, wide) = if music { (23.0, 20.0 + 12.0 + 6.0 + tw + 6.0 + 9.0) } else { (21.0, 20.0 + tw) };
        let p = Rect::new(r.cx() - wide / 2.0, r.y + if notch { 0.0 } else { 7.0 }, wide, h);
        let rad = if notch { 10.0 } else { h / 2.0 };
        c.shadow(p, rad, 2.0, 8.0, Rgba::new(0.0, 0.0, 0.0, 0.4));
        if notch {
            c.fill(Rect::new(p.x, p.y - 12.0, p.w, p.h + 12.0), rad, NIGHT); // square at the top, where the screen ends
        } else {
            c.fill(p, rad, NIGHT);
        }
        let mut x = p.x + 10.0;
        if music {
            c.gradient_diagonal(Rect::new(x, p.cy() - 6.0, 12.0, 12.0), 3.0, lit(0xc0_a5f5, 1.0), SKY);
            x += 18.0;
        }
        c.text(words, Rect::new(x, p.y, tw + 2.0, p.h), font, Rgba::pure_white(1.0), Align::Start);
        if music {
            for (k, high) in [5.0, 8.0, 4.0].into_iter().enumerate() {
                c.fill(Rect::new(x + tw + 6.0 + 3.5 * k as f32, p.cy() + 4.0 - high, 2.0, high), 1.0, SKY);
            }
        }
    });
}

/// Windows that stick together (0), a window at the edge of the screen (1), Alt+Tab (2).
fn draw_windows(c: &mut Canvas<'_>, r: Rect, n: usize, d: &Dc<'_>) {
    const APPS: [&[u8]; 3] = [glass::EXPLORER, glass::MUSIC, glass::NOTEPAD];
    picture(c, r, d, |c| match n {
        0 if crate::stick() => {
            let (a, b) = (Rect::new(r.cx() - 70.0, r.y + 18.0, 70.0, 68.0), Rect::new(r.cx(), r.y + 18.0, 70.0, 68.0));
            window(c, a, 3.0);
            window(c, b, 3.0);
            c.fill(Rect::new(r.cx() - 1.0, r.y + 18.0, 2.0, 68.0), 1.0, d.accent);
        }
        0 => {
            window(c, Rect::new(r.x + 12.0, r.y + 14.0, 70.0, 62.0), 7.0);
            window(c, Rect::new(r.x + 90.0, r.y + 28.0, 70.0, 62.0), 7.0);
        }
        1 => {
            if crate::drag_snap() {
                let zone = Rect::new(r.x + r.w - 86.0, r.y + 6.0, 80.0, r.h - 12.0);
                c.fill(zone, 7.0, d.accent.fade(0.3));
                c.ring(zone, 7.0, 1.5, d.accent);
            }
            window(c, Rect::new(r.x + r.w - 62.0, r.y + 28.0, 84.0, 56.0), 7.0);
            pointer(c, r.x + r.w - 16.0, r.y + 32.0);
        }
        _ => {
            let here = style::alttab_per_monitor();
            let count = if here { 2 } else { 3 };
            let w = 16.0 + count as f32 * 34.0 + (count - 1) as f32 * 6.0;
            let plate = Rect::new(r.cx() - w / 2.0, r.cy() - 26.0, w, 52.0);
            c.shadow(plate, 9.0, 6.0, 16.0, Rgba::new(0.0, 0.0, 0.0, 0.4));
            c.fill(plate, 9.0, lit(0x0e_0f15, 0.9));
            c.ring(plate, 9.0, 0.5, Rgba::pure_white(0.2));
            let hover = style::ALTTAB_HOVER.get();
            for (k, ico) in APPS.into_iter().take(count).enumerate() {
                let t = Rect::new(plate.x + 8.0 + k as f32 * 40.0, plate.y + 8.0, 34.0, 36.0);
                c.fill(t, 5.0, lit(0x2a_2d38, 1.0));
                art(c, ico, Rect::new(t.cx() - 9.0, t.cy() - 9.0, 18.0, 18.0), 1.0);
                if k == usize::from(hover) {
                    c.ring(t.inset(-2.0), 7.0, 2.0, d.accent);
                }
            }
            pointer(c, plate.x + 8.0 + 40.0 + 20.0, plate.y + 34.0);
        }
    });
}

/// A size of Start as a screen: the whole of it under the menu, or a card over the bar with the windows still there.
fn draw_start(c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, compact: bool, on: bool, d: &Dc<'_>) {
    const APPS: [&[u8]; 24] = [
        glass::PEOPLE, glass::EXPLORER, glass::NETWORK, glass::RECORDER, glass::PHONE, glass::TIPS, glass::SETTINGS, glass::PHOTO, glass::VIDEO, glass::CALC, glass::NOTEPAD, glass::TM,
        glass::STORE, glass::CALENDAR, glass::CAMERA, glass::PAINT, glass::MAPS, glass::WEATHER, glass::CLOCK, glass::MAIL, glass::MUSIC, glass::SNIP, glass::MAGNIFIER, glass::TERM,
    ];
    const DOTS: [u32; 4] = [0xff_d166, 0x7d_d3fc, 0x86_efac, 0xf9_a8d4];
    // with the folders some of the apps are in them
    let folders = style::START_FOLDERS.get();
    let mut tiles: Vec<Option<&'static [u8]>> = APPS.iter().take(if folders { 13 } else { 24 }).map(|&a| Some(a)).collect();
    if folders {
        for at in [3, 8, 13] {
            tiles.insert(at, None);
        }
    }
    let lift = f.tween(START_SIZE + i32::from(compact), 5, f32::from(on), 200, EASE);
    let white = Rgba::pure_white;
    let draw = |c: &mut Canvas<'_>, x: f32, y: f32, across: usize, side: f32, gap: f32| {
        for (i, tile) in tiles.iter().enumerate() {
            let t = Rect::new(x + (i % across) as f32 * (side + gap), y + (i / across) as f32 * (side + gap), side, side);
            match tile {
                Some(ico) => art(c, ico, t, 1.0),
                None => {
                    c.fill(t, side * 0.28, white(0.24));
                    for (k, hex) in DOTS.into_iter().enumerate() {
                        let (dx, dy) = ((k % 2) as f32 - 0.5, (k / 2) as f32 - 0.5);
                        c.circle(t.cx() + dx * side * 0.39, t.cy() + dy * side * 0.33, side * 0.16, lit(hex, 1.0));
                    }
                }
            }
        }
    };
    wallpaper(c, r, 12.0, d.walls.and_then(|w| w.screen.as_ref()), 0.8 + 0.05 * lift, false);
    c.masked(r, 12.0, Xf::NONE, |c| {
        let bar = Rect::new(r.x, r.y + r.h - 11.0, r.w, 11.0);
        if compact {
            for (w, hex) in [(Rect::new(r.x + 14.0, r.y + 18.0, 112.0, 100.0), 0x20_222b), (Rect::new(r.x + r.w - 130.0, r.y + 32.0, 116.0, 112.0), 0x28_2b36)] {
                c.fill(w, 6.0, lit(hex, 1.0));
                c.ring(w, 6.0, 0.5, white(0.16));
            }
            let card = Rect::new(r.cx() - 73.0, r.y + r.h - 17.0 - 172.0, 146.0, 172.0);
            c.shadow(card, 10.0, 6.0, 16.0, Rgba::new(0.0, 0.0, 0.0, 0.5));
            c.fill(card, 10.0, lit(0x1b_1d27, 1.0));
            c.ring(card, 10.0, 0.5, white(0.26));
            c.fill(Rect::new(card.x + 9.0, card.y + 9.0, card.w - 18.0, 10.0), 4.0, white(0.26));
            draw(c, card.cx() - (6.0 * 15.0 + 5.0 * 7.6) / 2.0, card.y + 33.0, 6, 15.0, 7.6);
            let w = (card.w - 18.0) * 0.48;
            for x in [card.x + 9.0, card.x + card.w - 9.0 - w] {
                c.fill(Rect::new(x, card.y + card.h - 24.0, w, 15.0), 0.0, white(0.14));
            }
        } else {
            c.fill(Rect::new(r.x, r.y, r.w, r.h - 11.0), 0.0, lit(0x08_0a12, 0.74));
            c.fill(Rect::new(r.cx() - 48.0, r.y + 24.0, 96.0, 11.0), 5.0, white(0.3));
            draw(c, r.cx() - (8.0 * 19.0 + 7.0 * 10.0) / 2.0, r.y + 54.0, 8, 19.0, 10.0);
            for k in 0..4 {
                c.fill(Rect::new(r.cx() - 75.0 + k as f32 * 38.5, r.y + r.h - 43.0, 34.5, 11.0), 0.0, white(0.18));
            }
        }
        c.fill(bar, 0.0, lit(0x10_1118, 0.92));
    });
}
