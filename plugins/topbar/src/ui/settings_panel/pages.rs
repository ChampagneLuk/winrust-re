//! The rows of the pages of switches, as the machine and the settings are now, and what the search finds among them.
use super::*;

/// The pages made of rows, in the order the search goes through them.
pub(super) const ROWS: [Page; 11] = [Page::Look, Page::Glass, Page::Layout, Page::Items, Page::AppButtons, Page::Displays, Page::Start, Page::Island, Page::Windows, Page::Keys, Page::System];

/// A row about the glass that waits for it (it can be set all the same).
fn with_glass(live: bool, r: R) -> R {
    if live { r } else { R::Soft(Box::new(r)) }
}

fn needs_glass() -> &'static str {
    t!("Работает, когда включено стекло", "Works when glass is on", ja: "ガラスがオンのとき有効", pt: "Funciona com o vidro ligado", zh: "开启玻璃时生效")
}

/// The greyed row of something that can not be changed now.
fn off(r: R) -> R {
    match r {
        R::Sw { label, sub, kbd, on, .. } => R::Sw { id: 0, label, sub, kbd, on },
        R::Seg { base, label, opts, cur } => R::SegOff { base, label, opts, cur },
        r => r,
    }
}

impl SettingsPanel {
    /// The rows of a page.
    pub(super) fn rows(&self, page: Page) -> Vec<Grp> {
        match page {
            Page::Look => Self::look_rows(),
            Page::Glass => vec![grp("", Self::glass_rows(style::GLASS.get(), style::GLASS.get() && (self.info.glass)().is_some()))],
            Page::Layout => Self::layout_rows(),
            Page::Items => self.items_rows(),
            Page::AppButtons => Self::button_rows(),
            Page::Displays => self.display_groups(),
            Page::Start => vec![grp("", vec![R::StartSize, 
                        sw(
                            START_FOLD,
                            t!("Папки из «Пуска» Windows", "Folders from the Windows Start menu", ja: "Windows のスタート メニューのフォルダー", pt: "Pastas do menu Iniciar do Windows", zh: "Windows“开始”菜单中的文件夹"),
                            t!("Приложения стоят в тех же папках, что и в Windows", "Apps stand in the same folders as in Windows", ja: "アプリを Windows と同じフォルダーに表示", pt: "Os apps ficam nas mesmas pastas do Windows", zh: "应用按 Windows 中的文件夹排列"),
                            style::START_FOLDERS.get(),
                        ),
            ])],
            Page::Island => Self::island_rows(),
            Page::Windows => self.window_rows(),
            Page::Keys => vec![grp("", self.key_rows())],
            Page::System => vec![grp("", self.system_rows())],
            Page::Help => Self::help_rows(),
            _ => Vec::new(),
        }
    }

    pub(super) fn look_rows() -> Vec<Grp> {
        let opacity = t!("Непрозрачность панели", "Bar opacity", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度");
        vec![
            grp("", vec![
                R::Mode,
                R::Accents,
                R::Seg { base: ANIM, label: t!("Движение интерфейса", "Interface motion", ja: "インターフェイスの動き", pt: "Movimento da interface", zh: "界面动效"), opts: vec![t!("Полные", "Full", ja: "フル", pt: "Completas", zh: "完整"), t!("Короткие", "Reduced", ja: "控えめ", pt: "Reduzidas", zh: "精简"), t!("Выкл.", "Off", ja: "オフ", pt: "Desl.", zh: "关闭")], cur: style::anim_choice() as usize },
            ]),
            grp(opacity, vec![R::Seg {
                base: OPACITY,
                label: opacity,
                opts: vec!["100%", "85%", "70%", "55%", "40%", "20%", "0%"],
                cur: OPACITIES.iter().position(|&v| v == style::bar_opacity()).unwrap_or(1),
            }]),
        ]
    }

    /// The glass: density and the lit edge are greyed out while it is off or solid (`flat`), the tint while it is off.
    pub(super) fn glass_rows(on: bool, flat: bool) -> Vec<R> {
        use style::{GLASS_BATTERY, GLASS_RIM, GlassDensity, GlassTint};
        let seg = |live: bool, r: R| if live { r } else { off(r) };
        vec![
            sw(
                GLASS_ON + 1,
                t!("Стекло", "Glass", ja: "ガラス", pt: "Vidro", zh: "玻璃"),
                t!("Фон за панелью размывается, край подсвечен. Для всех трёх стилей", "Blurs what is behind the bar, with a lit edge. Works with all three styles", ja: "バーの背後をぼかし、縁を明るく。3 つのスタイルすべて", pt: "Desfoca o fundo da barra, com borda iluminada. Nos três estilos", zh: "模糊任务栏背后，边缘发光。三种样式均可"),
                on,
            ),
            seg(on && !flat, R::Seg {
                base: GLASS_DENSITY,
                label: t!("Плотность", "Density", ja: "密度", pt: "Densidade", zh: "密度"),
                opts: GlassDensity::ALL.iter().map(|&d| density_name(d)).collect(),
                cur: GlassDensity::ALL.iter().position(|&v| v == style::glass_density()).unwrap_or(0),
            }),
            seg(on, R::Seg {
                base: GLASS_TINT,
                label: t!("Оттенок", "Tint", ja: "色合い", pt: "Tom", zh: "色调"),
                opts: vec![t!("Как у панели", "Bar colour", ja: "バーの色", pt: "Cor da barra", zh: "任务栏颜色"), t!("Светлый", "Light", ja: "ライト", pt: "Claro", zh: "浅色"), t!("Тёмный", "Dark", ja: "ダーク", pt: "Escuro", zh: "深色")],
                cur: GlassTint::ALL.iter().position(|&v| v == style::glass_tint()).unwrap_or(0),
            }),
            sw(if on && !flat { GLASS_FLAG } else { 0 }, t!("Светлая кромка", "Lit edge", ja: "明るい縁", pt: "Borda iluminada", zh: "亮边"), t!("Тонкий блик по верху и низу", "A thin highlight along the top and bottom", ja: "上下に細いハイライト", pt: "Um brilho fino em cima e embaixo", zh: "上下细高光"), GLASS_RIM.get()),
            sw(GLASS_FLAG + 1, t!("На батарее — без размытия", "No blur on battery", ja: "バッテリー時はぼかしなし", pt: "Sem desfoque na bateria", zh: "使用电池时不模糊"), t!("Док становится сплошным, форма та же", "The dock turns solid, same shape", ja: "ドックは同じ形の単色に", pt: "O dock fica sólido, mesma forma", zh: "停靠栏变为纯色，形状不变"), GLASS_BATTERY.get()),
        ]
    }

    pub(super) fn layout_rows() -> Vec<Grp> {
        let (side, size) = (style::side(), style::bar_size());
        let dock = style::style() == Style::Dock;
        let left_off = dock || side != Side::Bottom;
        let left_sub = if !left_off {
            ""
        } else if side != Side::Bottom {
            t!("Только когда панель снизу", "Only when the bar is at the bottom", ja: "バーが下にあるときのみ", pt: "Só com a barra embaixo", zh: "仅当任务栏在底部时")
        } else {
            t!("В доке кнопки всегда по центру", "The dock keeps buttons centered", ja: "ドックではボタンは常に中央", pt: "No dock os botões ficam no centro", zh: "停靠模式下按钮始终居中")
        };
        let start_sub = if dock { t!("В доке Пуск всегда среди кнопок", "The dock keeps Start among the buttons", ja: "ドックではスタートはボタンの間", pt: "No dock o Iniciar fica entre os botões", zh: "停靠模式下开始按钮在按钮之间") } else { "" };
        let sides = [Side::Bottom, Side::Left, Side::Right];
        vec![
            grp("", vec![
                    R::Seg { base: SIDE, label: t!("Положение", "Position", ja: "位置", pt: "Posição", zh: "位置"), opts: sides.iter().map(|&s| side_name(s)).collect(), cur: sides.iter().position(|&s| s == side).unwrap_or(0) },
                    R::Seg { base: SIZE, label: t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"), opts: style::BAR_SIZES.map(size_name).to_vec(), cur: style::BAR_SIZES.iter().position(|&v| v == size).unwrap_or(2) },
                    sw(if left_off { 0 } else { BEHAVIOR + 1 }, t!("Кнопки слева, как в Windows 10", "Buttons on the left, like Windows 10", ja: "ボタンを左に配置 (Windows 10 風)", pt: "Botões à esquerda, como no Windows 10", zh: "按钮靠左，如同 Windows 10"), left_sub, style::align_left() && !left_off),
                    sw(if dock { 0 } else { BEHAVIOR + 2 }, t!("Кнопка «Пуск» слева", "Start button on the left", ja: "スタートボタンを左に配置", pt: "Botão Iniciar à esquerda", zh: "开始按钮靠左"), start_sub, style::start_left() && !dock),
                    // (a vertical bar has no "+N": its buttons shrink as they did)
                    sw(
                        if dock || side != Side::Bottom { 0 } else { FIT },
                        t!("Длина по содержимому", "Fit width to content", ja: "コンテンツに合わせた幅", pt: "Largura pelo conteúdo", zh: "按内容调整宽度"),
                        t!("Для классической и плавающей панели. Не уже 240 px", "For classic and floating bars. At least 240 px", ja: "クラシックとフローティング。最小 240 px", pt: "Barras clássica e flutuante. Mínimo 240 px", zh: "经典和浮动任务栏。至少 240 px"),
                        style::FIT_CONTENT.get() && !dock && side == Side::Bottom,
                    ),
            ]),
            grp(t!("Место на экране", "Room on the screen", ja: "画面のスペース", pt: "Espaço na tela", zh: "屏幕空间"), vec![
                    R::Seg {
                        base: AUTOHIDE,
                        label: t!("Скрывать автоматически", "Hide automatically", ja: "自動的に隠す", pt: "Ocultar automaticamente", zh: "自动隐藏"),
                        opts: vec![t!("Нет", "Off", ja: "オフ", pt: "Não", zh: "关闭"), t!("Под окнами", "Under windows", ja: "ウィンドウの下", pt: "Sob janelas", zh: "被窗口遮挡时"), t!("Всегда", "Always", ja: "常に", pt: "Sempre", zh: "始终")],
                        cur: style::AutoHide::ALL.iter().position(|&m| m == style::autohide_mode()).unwrap_or(0),
                    },
                    // a bar that hides takes no room as it is
                    sw(
                        if style::autohide() { 0 } else { BAR_OVER },
                        t!("Не отнимать место у окон", "Do not take space from windows", ja: "ウィンドウの領域を取らない", pt: "Não tirar espaço das janelas", zh: "不占用窗口空间"),
                        t!("Панель лежит поверх развёрнутых окон", "The bar lies on top of maximized windows", ja: "最大化したウィンドウの上にバーを重ねます", pt: "A barra fica sobre as janelas maximizadas", zh: "任务栏覆盖在最大化窗口上"),
                        style::BAR_OVER.get() && !style::autohide(),
                    ),
                with_glass(style::GLASS.get(), R::Seg {
                    base: DOCK_FULL,
                    label: t!("Поверх полноэкранного окна", "Over a full-screen window", ja: "全画面ウィンドウの上", pt: "Sobre janela em tela cheia", zh: "全屏窗口上方"),
                    opts: vec![t!("Язычок", "Tab", ja: "タブ", pt: "Aba", zh: "小标签"), t!("Скрыт", "Hidden", ja: "非表示", pt: "Oculto", zh: "隐藏"), t!("Поверх", "On top", ja: "最前面", pt: "Por cima", zh: "置顶")],
                    cur: style::DockFull::ALL.iter().position(|&v| v == style::dock_full()).unwrap_or(0),
                }),
            ]),
        ]
    }

    /// Whether the bar has a search button now and which: 0 none, 1 the button, 2 the field (which only a glass bar draws).
    pub(super) fn search_now() -> usize {
        let glass = style::GLASS.get();
        match style::dock_search() {
            _ if !style::SHOW_SEARCH.get() => 0,
            style::DockSearch::Off if glass => 0,
            style::DockSearch::Field if glass => 2,
            _ => 1,
        }
    }

    pub(super) fn items_rows(&self) -> Vec<Grp> {
        use style::{CPU_WIDGET, LOAD_GRAPH, RAM_WIDGET};
        let s = self.sys;
        let (cpu, ram, gpu) = (CPU_WIDGET.get(), RAM_WIDGET.get(), style::GPU_WIDGET.get());
        let any = cpu || ram || gpu;
        // the field is the glass bar's: without glass the row has the two that work
        let mut search = vec![t!("Нет", "None", ja: "なし", pt: "Nenhum", zh: "无"), t!("Значок", "Icon", ja: "アイコン", pt: "Ícone", zh: "图标"), t!("Поле", "Field", ja: "フィールド", pt: "Campo", zh: "搜索框")];
        search.truncate(if style::GLASS.get() { 3 } else { 2 });
        vec![
            grp(t!("Рядом с «Пуском»", "Next to Start", ja: "スタートの横", pt: "Ao lado do Iniciar", zh: "“开始”旁边"), vec![
                R::Seg { base: DOCK_SEARCH, label: t!("Поиск", "Search", ja: "検索", pt: "Pesquisa", zh: "搜索"), opts: search, cur: Self::search_now() },
                sw(BEHAVIOR + 14, t!("Представление задач", "Task view", ja: "タスク ビュー", pt: "Visão de tarefas", zh: "任务视图"), "", style::SHOW_TASKVIEW.get()),
                sw(BEHAVIOR + 12, t!("Настройки панели", "Bar settings", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置"), "", style::SHOW_GEAR.get()),
            ]),
            grp(t!("Нагрузка ПК", "PC load", ja: "PC の負荷", pt: "Carga do PC", zh: "电脑负载"), vec![
                sw(BEHAVIOR + 8, t!("Процессор", "Processor", ja: "プロセッサ", pt: "Processador", zh: "处理器"), "", cpu),
                sw(BEHAVIOR + 9, t!("Память", "Memory", ja: "メモリ", pt: "Memória", zh: "内存"), "", ram),
                sw(GPU, t!("Видеокарта", "Graphics card", ja: "グラフィックス", pt: "Placa de vídeo", zh: "显卡"), "", gpu),
                sw(NET, t!("Сеть", "Network", ja: "ネットワーク", pt: "Rede", zh: "网络"), t!("Загрузка и отдача, раз в секунду", "Download and upload, every second", ja: "ダウンロードとアップロード、毎秒", pt: "Download e upload, a cada segundo", zh: "下载和上传，每秒"), style::NET_WIDGET.get()),
                sw(
                    if any { BEHAVIOR + 10 } else { 0 },
                    t!("График за последнюю минуту", "Graph of the last minute", ja: "直近 1 分のグラフ", pt: "Gráfico do último minuto", zh: "最近一分钟的图表"),
                    if any {
                        t!("Вместо кольца-индикатора", "Instead of the ring gauge", ja: "リング ゲージの代わりに", pt: "Em vez do anel", zh: "代替环形指示")
                    } else {
                        t!("Сначала включите процессор, память или видеокарту", "Turn on processor, memory or graphics card first", ja: "先にプロセッサ、メモリ、グラフィックスのいずれかをオンに", pt: "Ative processador, memória ou placa de vídeo primeiro", zh: "请先开启处理器、内存或显卡")
                    },
                    any && LOAD_GRAPH.get(),
                ),
            ]),
            grp(t!("Трей", "Tray", ja: "トレイ", pt: "Bandeja", zh: "托盘"), vec![
                sw(SHOW_TRAY, t!("Скрытые значки", "Hidden icons", ja: "隠れているアイコン", pt: "Ícones ocultos", zh: "隐藏的图标"), "", style::SHOW_TRAY.get()),
                sw(BEHAVIOR + 15, t!("Язык ввода", "Input language", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言"), "", style::SHOW_INPUT_LANGUAGE.get()),
                R::Seg {
                    base: DEV_BATTERY,
                    label: t!("Заряд устройств на панели", "Device battery on the bar", ja: "バーのデバイス残量", pt: "Bateria dos dispositivos na barra", zh: "任务栏上的设备电量"),
                    opts: vec![t!("Когда мало", "When low", ja: "残量低下時", pt: "Quando baixa", zh: "电量低时"), t!("Всегда", "Always", ja: "常に", pt: "Sempre", zh: "始终"), t!("Нет", "Never", ja: "なし", pt: "Nunca", zh: "从不")],
                    cur: style::device_battery() as usize,
                },
                R::Seg {
                    base: TRAY_PX,
                    label: t!("Значки трея", "Tray icons", ja: "トレイ アイコン", pt: "Ícones da bandeja", zh: "托盘图标"),
                    opts: vec![t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动"), "16", "20", "22", "24"],
                    cur: style::TRAY_ICON_SIZES.iter().position(|&s| s == style::tray_icon()).unwrap_or(0),
                },
                sw(TRAY_DOT, t!("Точка на значке в трее", "Dot on the tray icon", ja: "トレイ アイコンにもドット", pt: "Ponto no ícone da bandeja", zh: "在托盘图标上显示圆点"), t!("Для программ, у которых нет кнопки на панели", "For apps without a button on the bar", ja: "バーにボタンがないアプリ向け", pt: "Para apps sem botão na barra", zh: "用于任务栏上没有按钮的应用"), style::TRAY_DOT.get()),
            ]),
            grp(t!("Часы", "Clock", ja: "時計", pt: "Relógio", zh: "时钟"), vec![
                sw(CLOCK_SEC, t!("Секунды", "Seconds", ja: "秒", pt: "Segundos", zh: "秒"), "", style::CLOCK_SECONDS.get()),
                R::Link(GO_CAL, {
                let n = crate::calendars::with(|b| b.cals.len());
                let row = Row { sub: cal_page::link_sub(), ..Row::new(cal_page::CAL_ICON, cal_page::title()) };
                if n == 0 { row.chevron() } else { row.val(Val::Text(n.to_string())) }
                }),
            ]),
            grp(t!("Питание и корзина", "Power and Recycle Bin", ja: "電源とごみ箱", pt: "Energia e Lixeira", zh: "电源和回收站"), vec![
                sw(BEHAVIOR + 16, t!("Перезагрузка", "Restart", ja: "再起動", pt: "Reiniciar", zh: "重启"), "", style::SHOW_RESTART.get()),
                sw(BEHAVIOR + 17, t!("Выключение", "Shut down", ja: "シャットダウン", pt: "Desligar", zh: "关机"), "", style::SHOW_SHUTDOWN.get()),
                sw(if s.hibernate { HIBERNATE } else { 0 }, t!("Гибернация", "Hibernate", ja: "休止状態", pt: "Hibernar", zh: "休眠"), if s.hibernate { "" } else { t!("На этом компьютере гибернация выключена", "Hibernation is off on this PC", ja: "この PC では休止状態がオフです", pt: "A hibernação está desativada neste PC", zh: "此电脑已关闭休眠") }, s.hibernate && style::SHOW_HIBERNATE.get()),
                sw(RECYCLE, t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站"), "", style::SHOW_RECYCLE.get()),
            ]),
        ]
    }

    pub(super) fn button_rows() -> Vec<Grp> {
        use style::{DOCK_LABEL, DOCK_LIFT, DockIcon, PREVIEW_ON_CLICK};
        let glass = style::GLASS.get();
        // on the glass dock the icons have sizes of their own
        let size = if glass && style::style() == Style::Dock {
            R::Seg { base: DOCK_ICON, label: t!("Значки программ", "App icons", ja: "アプリのアイコン", pt: "Ícones dos aplicativos", zh: "应用图标"), opts: vec!["S · 32", "M · 40", "L · 46", "XL · 52"], cur: DockIcon::ALL.iter().position(|&v| v == style::dock_icon()).unwrap_or(1) }
        } else {
            R::Seg {
                base: APP_ICON,
                label: t!("Значки программ", "App icons", ja: "アプリのアイコン", pt: "Ícones dos aplicativos", zh: "应用图标"),
                opts: vec![t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动"), "16", "20", "24", "28", "32"],
                cur: style::APP_ICON_SIZES.iter().position(|&s| s == style::app_icon()).unwrap_or(0),
            }
        };
        let side = style::side();
        vec![
            grp(t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"), vec![
                size,
                R::Seg {
                    base: ICON_GAP,
                    label: t!("Расстояние между значками", "Space between icons", ja: "アイコンの間隔", pt: "Espaço entre ícones", zh: "图标间距"),
                    opts: vec![t!("Минимум", "Tightest", ja: "最小", pt: "Mínimo", zh: "最紧"), t!("Плотно", "Tight", ja: "狭い", pt: "Apertado", zh: "紧凑"), t!("Обычно", "Normal", ja: "標準", pt: "Normal", zh: "正常"), t!("Широко", "Wide", ja: "広い", pt: "Largo", zh: "宽"), t!("Максимум", "Widest", ja: "最大", pt: "Máximo", zh: "最宽")],
                    cur: style::ICON_GAPS.iter().position(|&g| g == style::icon_gap()).unwrap_or(2),
                },
                sw(
                    if side != Side::Bottom { 0 } else { SHRINK },
                    t!("Уменьшать значки, когда не помещаются", "Shrink icons when they do not fit", ja: "収まらないときはアイコンを縮小", pt: "Reduzir ícones quando não couberem", zh: "放不下时缩小图标"),
                    t!("Что не влезло и после этого, уходит под «+N»", "Whatever still does not fit goes under +N", ja: "それでも収まらない分は「+N」へ", pt: "O que ainda não couber vai para +N", zh: "仍放不下的收进“+N”"),
                    style::SHRINK_ICONS.get() && side == Side::Bottom,
                ),
            ]),
            grp(t!("Метки", "Indicators", ja: "表示", pt: "Indicadores", zh: "指示"), vec![
                R::Seg {
                    base: MARK,
                    label: t!("Метка запущенной программы", "Running app indicator", ja: "実行中インジケーター", pt: "Indicador de app aberto", zh: "运行指示"),
                    opts: vec![t!("Полоска", "Line", ja: "ライン", pt: "Linha", zh: "线条"), t!("Точки", "Dots", ja: "ドット", pt: "Pontos", zh: "圆点"), t!("Нет", "None", ja: "なし", pt: "Nenhum", zh: "无")],
                    cur: style::mark() as usize,
                },
                sw(DISCORD, t!("Число непрочитанных у Discord", "Discord unread count", ja: "Discord の未読数", pt: "Não lidas do Discord", zh: "Discord 未读数"), t!("Красный значок в углу кнопки", "A red badge in the corner of the button", ja: "ボタンの角に赤いバッジ", pt: "Selo vermelho no canto do botão", zh: "按钮角上的红色徽标"), style::DISCORD_COUNT.get()),
                sw(ATT_DOT, t!("Точка, когда программа просит внимания", "Dot when an app needs attention", ja: "注意が必要なときにドット", pt: "Ponto quando um app pede atenção", zh: "应用需要注意时显示圆点"), t!("Вместо заливки всей кнопки", "Instead of filling the whole button", ja: "ボタン全体の塗りの代わりに", pt: "Em vez de preencher o botão", zh: "代替整个按钮高亮"), style::ATTENTION_DOT.get()),
            ]),
            grp(t!("При наведении", "On hover", ja: "ホバー時", pt: "Ao passar o mouse", zh: "悬停时"), vec![
                sw(GLASS_FLAG + 2, t!("Приподнимать при наведении", "Lift on hover", ja: "ホバーで持ち上げる", pt: "Elevar ao passar o mouse", zh: "悬停时抬起"), t!("Соседи тоже чуть растут", "Neighbours grow a little too", ja: "隣も少し大きく", pt: "Os vizinhos crescem um pouco", zh: "相邻图标也略微放大"), DOCK_LIFT.get()),
                with_glass(glass, sw(GLASS_FLAG + 3, t!("Название над значком", "Name above the icon", ja: "アイコンの上に名前", pt: "Nome acima do ícone", zh: "图标上方显示名称"), t!("Вместо всплывающей подсказки", "Instead of the tooltip", ja: "ツールチップの代わり", pt: "Em vez da dica", zh: "代替工具提示"), DOCK_LABEL.get())),
            ]),
            grp(t!("Клик по кнопке", "Clicking a button", ja: "ボタンのクリック", pt: "Clique no botão", zh: "单击按钮"), vec![
                R::Seg {
                    base: GROUP_CLICK,
                    label: t!("Если окон несколько", "When an app has several windows", ja: "ウィンドウが複数のとき", pt: "Quando o app tem várias janelas", zh: "应用有多个窗口时"),
                    opts: vec![t!("Выбор окна", "Pick a window", ja: "ウィンドウを選択", pt: "Escolher janela", zh: "选择窗口"), t!("Свернуть", "Minimize", ja: "最小化", pt: "Minimizar", zh: "最小化"), t!("По кругу", "Next window", ja: "次のウィンドウ", pt: "Próxima janela", zh: "下一个窗口")],
                    cur: style::group_click() as usize,
                },
                sw(BEHAVIOR + 6, t!("Клик показывает превью, если окон несколько", "A click shows previews when an app has several windows", ja: "複数ウィンドウのときはクリックでプレビュー", pt: "Clique mostra prévias com várias janelas", zh: "有多个窗口时单击显示预览"), "", PREVIEW_ON_CLICK.get()),
                sw(MIDDLE_NEW, t!("Средний клик открывает новое окно", "Middle click opens a new window", ja: "中クリックで新しいウィンドウ", pt: "Clique do meio abre nova janela", zh: "中键单击打开新窗口"), t!("Вместо закрытия окна", "Instead of closing the window", ja: "ウィンドウを閉じる代わりに", pt: "Em vez de fechar a janela", zh: "代替关闭窗口"), style::MIDDLE_NEW.get()),
                sw(BEHAVIOR + 18, t!("Своя кнопка у каждого окна", "A button for every window", ja: "ウィンドウごとにボタンを表示", pt: "Um botão para cada janela", zh: "每个窗口都有自己的按钮"), "", style::NEVER_COMBINE.get()),
                sw(BEHAVIOR + 19, t!("«Завершить процесс» в меню приложения", "“End process” in the app menu", ja: "アプリのメニューに「プロセスを終了」", pt: "Finalizar processo no menu do app", zh: "应用菜单中的“结束进程”"), "", style::SHOW_KILL.get()),
            ]),
        ]
    }

    /// The bars of several monitors (#691): which display has the main bar, whether every one has a bar, where the app buttons
    /// are, what the other bars hold, and a switch for each display. With one display there is nothing to choose.
    pub(super) fn display_groups(&self) -> Vec<Grp> {
        let tray = style::TRAY_OTHER_MONITORS.get();
        let same = style::other_bars() == style::OtherBars::Same;
        let (many, others) = (self.displays.len() > 1, self.displays.iter().filter(|d| !d.main && d.on).count());
        // without another bar the rows about the other bars wait, greyed
        let lone = !style::bar_on_all_displays() || others == 0;
        let seg = |base: i32, label: &'static str, opts: Vec<&'static str>, cur: usize| if lone { R::SegOff { base, label, opts, cur } } else { R::Seg { base, label, opts, cur } };
        let here = |id: i32| if lone { 0 } else { id };
        if !many {
            return vec![grp("", vec![R::Link(0, Row { sub: t!("Здесь появятся его настройки", "Its settings will show up here", ja: "その設定がここに表示されます", pt: "As configurações dele aparecem aqui", zh: "其设置将显示在这里"), ..Row::new(DISPLAYS_ICON, t!("Подключите второй монитор", "Connect a second monitor", ja: "2 台目のモニターを接続してください", pt: "Conecte um segundo monitor", zh: "请连接第二台显示器")) })])];
        }
        vec![
                Grp {
                    title: "",
                    link: 0,
                    rows: self.host_row().into_iter().chain([
                        sw(SHOW_ALL, t!("Панель на всех дисплеях", "Bar on every display", ja: "すべてのディスプレイにバーを表示", pt: "Barra em todos os monitores", zh: "所有显示器都有任务栏"), "", style::bar_on_all_displays()),
                        seg(
                            APPS_ON,
                            t!("Кнопки приложений", "App buttons", ja: "アプリのボタン", pt: "Botões de apps", zh: "应用按钮"),
                            vec![t!("На всех панелях", "On every bar", ja: "すべてのバー", pt: "Em todas as barras", zh: "所有任务栏"), t!("Где окно", "Where the window is", ja: "ウィンドウのある画面", pt: "Onde a janela está", zh: "窗口所在的显示器")],
                            style::apps_on() as usize,
                        ),
                        seg(
                            OTHER_BARS,
                            t!("Остальные панели", "Other bars", ja: "ほかのバー", pt: "Outras barras", zh: "其他任务栏"),
                            vec![t!("Как в Windows 11", "As in Windows 11", ja: "Windows 11 と同じ", pt: "Como no Windows 11", zh: "如 Windows 11"), t!("Как главная", "Like the main one", ja: "メインと同じ", pt: "Como a principal", zh: "与主任务栏相同")],
                            style::other_bars() as usize,
                        ),
                        R::Seg {
                            base: WIN_D,
                            label: t!("Win+D сворачивает окна", "Win+D minimizes windows", ja: "Win+D で最小化するウィンドウ", pt: "Win+D minimiza janelas", zh: "Win+D 最小化窗口"),
                            opts: vec![t!("Всех мониторов", "On all monitors", ja: "すべてのモニター", pt: "Em todos os monitores", zh: "所有显示器"), t!("Только основного", "On the main one", ja: "メインのみ", pt: "Só no principal", zh: "仅主显示器")],
                            cur: usize::from(style::DESKTOP_PRIMARY.get()),
                        },
                    ]).collect(),
                },
                Grp {
                    title: t!("На других мониторах", "On the other monitors", ja: "ほかのモニター", pt: "Nos outros monitores", zh: "其他显示器上"),
                    link: 0,
                    rows: vec![
                        sw(here(SECOND_START), t!("Кнопка «Пуск»", "Start button", ja: "スタートボタン", pt: "Botão Iniciar", zh: "开始按钮"), "", style::SECOND_START.get()),
                        sw(here(SECOND_PINS), t!("Закреплённые приложения без окон", "Pinned apps without windows", ja: "ウィンドウのないピン留めアプリ", pt: "Apps fixados sem janelas", zh: "没有窗口的固定应用"), "", style::SECOND_PINS.get()),
                        sw(here(SECOND_CLOCK), t!("Часы", "Clock", ja: "時計", pt: "Relógio", zh: "时钟"), "", style::SECOND_CLOCK.get()),
                        // on bars that are the same as the main one the tray is there unless switched off; on the others it is
                        // the chosen icons, when switched on
                        if same {
                            sw(here(BEHAVIOR + 11), t!("Значки трея на других мониторах", "Tray icons on other monitors", ja: "ほかのモニターにトレイ アイコン", pt: "Ícones da bandeja em outros monitores", zh: "在其他显示器显示托盘图标"), "", style::SECOND_TRAY.get())
                        } else {
                            sw(
                                here(BEHAVIOR + 11),
                                t!("Значки трея на других мониторах", "Tray icons on other monitors", ja: "ほかのモニターにトレイ アイコン", pt: "Ícones da bandeja em outros monitores", zh: "在其他显示器显示托盘图标"),
                                t!("Выбранные значки — в меню «⌃» на втором мониторе", "Pick the icons from the “⌃” menu on the second monitor", ja: "2 台目のモニターの「⌃」メニューで選択", pt: "Escolha os ícones no menu “⌃” do segundo monitor", zh: "在第二台显示器的“⌃”菜单中选择图标"),
                                tray,
                            )
                        },
                    ],
                },
                grp(t!("Панель на дисплее", "Bar on a display", ja: "ディスプレイごとのバー", pt: "Barra em um monitor", zh: "显示器上的任务栏"), self.display_rows()),
        ]
    }

    pub(super) fn island_rows() -> Vec<Grp> {
        let on = style::ISLAND.get();
        let live = |rows: Vec<R>| if on { rows } else { rows.into_iter().map(off).collect() };
        vec![
            grp("", vec![
                sw(
                    ISLAND,
                    t!("Показывать вверху экрана", "Show at the top of the screen", ja: "画面上部に表示", pt: "Mostrar no topo da tela", zh: "在屏幕顶部显示"),
                    t!("Часы, музыка и батарея. Раскрывается, если задержать курсор; щелчок закрепляет, правый щелчок открывает меню", "Clock, music and battery. Rest the pointer to expand, click pins, right-click opens a menu", ja: "時計・音楽・バッテリー。カーソルを止めると展開、クリックで固定、右クリックでメニュー", pt: "Relógio, música e bateria. Parar o cursor expande, clique fixa, botão direito abre um menu", zh: "时钟、音乐和电池。停住指针展开，单击固定，右键打开菜单"),
                    style::ISLAND.get(),
                ),
            ]),
            grp(t!("Вид", "Look", ja: "外観", pt: "Aparência", zh: "外观"), live(vec![
                R::Seg {
                    base: ISLAND_SHAPE,
                    label: t!("Форма", "Shape", ja: "形", pt: "Forma", zh: "形状"),
                    opts: vec![t!("Остров", "Island", ja: "アイランド", pt: "Ilha", zh: "灵动岛"), t!("Вырез", "Notch", ja: "ノッチ", pt: "Entalhe", zh: "刘海")],
                    cur: usize::from(style::ISLAND_NOTCH.get()),
                },
                sw(ISLAND_FOLD, t!("Сворачивать в тонкую линию", "Fold to a thin line", ja: "細い線に折りたたむ", pt: "Recolher em linha fina", zh: "收起为细线"), t!("Когда ничего не происходит", "When nothing is happening", ja: "何も起きていないとき", pt: "Quando nada está acontecendo", zh: "空闲时"), style::ISLAND_THIN.get()),
                sw(ISLAND_PC, t!("Показывать процессор, память и сеть", "Show the processor, memory and network", ja: "プロセッサ、メモリ、ネットワークを表示", pt: "Mostrar processador, memória e rede", zh: "显示处理器、内存和网络"), t!("Пока играет музыка, показания видны в раскрытом острове", "While music plays, open the island to see them", ja: "音楽の再生中は展開すると表示されます", pt: "Com música tocando, abra a ilha para ver", zh: "播放音乐时展开后可见"), style::ISLAND_PC.get()),
            ])),
            grp(t!("Поведение", "Behaviour", ja: "動作", pt: "Comportamento", zh: "行为"), live(vec![
                R::Seg {
                    base: ISLAND_DELAY,
                    label: t!("Задержка перед раскрытием", "Delay before it opens", ja: "展開までの時間", pt: "Atraso antes de abrir", zh: "展开前的延迟"),
                    opts: vec![t!("Короткая", "Short", ja: "短い", pt: "Curto", zh: "短"), t!("Обычная", "Normal", ja: "標準", pt: "Normal", zh: "正常"), t!("Длинная", "Long", ja: "長い", pt: "Longo", zh: "长")],
                    cur: style::island_delay() as usize,
                },
                R::Seg {
                    base: ISLAND_MAX,
                    label: t!("Когда окно развёрнуто", "When a window is maximized", ja: "ウィンドウ最大化時", pt: "Com janela maximizada", zh: "窗口最大化时"),
                    opts: vec![t!("Линия", "Line", ja: "線", pt: "Linha", zh: "细线"), t!("Место сверху", "Make room", ja: "上を空ける", pt: "Abrir espaço", zh: "留出空间"), t!("Поверх", "On top", ja: "前面", pt: "Por cima", zh: "置顶")],
                    cur: style::island_max() as usize,
                },
                sw(ISLAND_FULL, t!("Показывать и над полноэкранными приложениями", "Show over full-screen apps too", ja: "全画面アプリの上にも表示", pt: "Mostrar também sobre apps em tela cheia", zh: "全屏应用上方也显示"), "", style::ISLAND_FULL.get()),
                sw(ISLAND_KEEP, t!("Не сворачивать при воспроизведении", "Stay open while music plays", ja: "再生中は折りたたまない", pt: "Não recolher durante a reprodução", zh: "播放时不收起"), "", style::ISLAND_KEEP.get()),
            ])),
        ]
    }

    pub(super) fn window_rows(&self) -> Vec<Grp> {
        let tile = Row { val: Val::Text("Ctrl+Alt+W".to_string()), check: self.tiled, ..Row::new(TILE_ICON, t!("Разложить окна плиткой", "Tile the windows", ja: "ウィンドウを並べて表示", pt: "Lado a lado", zh: "平铺窗口")) };
        vec![
            grp(t!("Расстановка", "Arranging", ja: "配置", pt: "Organização", zh: "排列"), vec![
                sw(BEHAVIOR + 4, t!("Окна прилипают к краям и друг к другу", "Windows stick to edges and each other", ja: "ウィンドウを端やほかのウィンドウに吸着", pt: "Janelas grudam nas bordas e umas nas outras", zh: "窗口吸附到屏幕边缘和其他窗口"), "", crate::stick()),
                sw(DRAG_SNAP, t!("Привязка к краю при перетаскивании", "Snap to the screen edge when dragging", ja: "ドラッグ時に画面端へスナップ", pt: "Encaixar na borda ao arrastar", zh: "拖动时吸附屏幕边缘"), t!("Подсветка показывает, куда встанет окно", "A highlight shows where the window will land", ja: "移動先がハイライトされます", pt: "Um destaque mostra onde a janela vai parar", zh: "高亮显示窗口将停靠的位置"), crate::drag_snap()),
                R::Link(TILE, tile),
            ]),
            grp("Alt+Tab", vec![
                sw(BEHAVIOR + 3, t!("Только окна этого монитора", "Only windows on this monitor", ja: "このモニターのウィンドウのみ", pt: "Só janelas deste monitor", zh: "仅此显示器上的窗口"), "", style::alttab_per_monitor()),
                sw(BEHAVIOR + 5, t!("Выбирать окно наведением мыши", "Pointing at a window selects it", ja: "ポインターを合わせて選択", pt: "Apontar seleciona a janela", zh: "鼠标指向即选中窗口"), "", style::ALTTAB_HOVER.get()),
            ]),
        ]
    }

    pub(super) fn key_rows(&self) -> Vec<R> {
        let s = self.sys;
        // what the installer set up is shown as the machine has it (`id` 0); Alt+Space is the bar's own
        // the combinations as they are now; an action without one is off (the search shows the one its switch brings back)
        let has = |a| s.keys.of(a) != keys::NONE;
        let caps = |a| if has(a) { keys::caps(s.keys.of(a)) } else { vec!["\u{2014}".to_string()] };
        let (search, clip, emoji) = (s.search_on(), s.clipboard && has(keys::Act::Clipboard), has(keys::Act::Emoji));
        let search_caps = keys::caps(if has(keys::Act::Search) { s.keys.of(keys::Act::Search) } else { keys::Act::Search.action().key });
        vec![
            R::Sw { id: ALT_SPACE, label: t!("Поиск WinRust:RE", "WinRust:RE search", ja: "WinRust:RE 検索", pt: "Pesquisa do WinRust:RE", zh: "WinRust:RE 搜索"), sub: "", kbd: search_caps, on: search },
            R::Sw { id: 0, label: t!("Диспетчер задач WinRust:RE", "WinRust:RE Task Manager", ja: "WinRust:RE タスク マネージャー", pt: "Gerenciador de Tarefas do WinRust:RE", zh: "WinRust:RE 任务管理器"), sub: "", kbd: caps(keys::Act::TaskManager), on: s.taskmgr_key },
            R::Sw {
                id: 0,
                label: t!("История буфера обмена", "Clipboard history", ja: "クリップボードの履歴", pt: "Histórico da área de transferência", zh: "剪贴板历史记录"),
                sub: t!("Текст и изображения, хранятся в памяти. Когда Проводник не оболочка", "Text and images, kept in memory. When Explorer is not the shell", ja: "テキストと画像をメモリに保持。エクスプローラーがシェルでないとき", pt: "Texto e imagens, mantidos na memória. Quando o Explorer não é o shell", zh: "文本和图片，保存在内存中。资源管理器不是外壳时"),
                kbd: caps(keys::Act::Clipboard),
                on: clip,
            },
            // the bar's own emoji picker (#581): always there while Explorer is not the shell, as upstream's cannot be turned off
            R::Sw { id: 0, label: t!("Эмодзи и символы", "Emoji and symbols", ja: "絵文字と記号", pt: "Emoji e símbolos", zh: "表情符号和符号"), sub: t!("Окно у курсора, рядом история буфера", "Opens at the cursor, next to clipboard history", ja: "カーソル位置に表示、クリップボード履歴と一緒に", pt: "Abre no cursor, junto ao histórico", zh: "在光标处打开，旁边是剪贴板历史"), kbd: caps(keys::Act::Emoji), on: emoji },
                R::Seg {
                    base: WIN_I,
                    label: t!("Win+I открывает", "Win+I opens", ja: "Win+I で開くもの", pt: "Win+I abre", zh: "Win+I 打开"),
                    opts: vec![t!("Настройки WinRust", "WinRust Settings", ja: "WinRust の設定", pt: "Config. do WinRust", zh: "WinRust 设置"), t!("Параметры Windows", "Windows Settings", ja: "Windows の設定", pt: "Config. do Windows", zh: "Windows 设置")],
                    cur: usize::from(if cfg!(test) { style::WIN_I_WINDOWS.get() } else { winrust_common::keys::win_i_windows() }),
                },
        ]
    }

    pub(super) fn system_rows(&self) -> Vec<R> {
        let s = self.sys;
        vec![
                sw(0, t!("WinRust:RE вместо Проводника как оболочка", "WinRust:RE replaces Explorer as the shell", ja: "エクスプローラーの代わりに WinRust:RE をシェルにする", pt: "WinRust:RE substitui o Explorer como shell", zh: "WinRust:RE 代替资源管理器作为外壳"), t!("Применится после повторного входа", "Applies after you sign in again", ja: "次回のサインイン後に適用", pt: "Vale após entrar novamente", zh: "重新登录后生效"), s.shell),
                sw(0, t!("Скрыть панель задач Windows", "Hide the Windows taskbar", ja: "Windows のタスク バーを隠す", pt: "Ocultar a barra de tarefas do Windows", zh: "隐藏 Windows 任务栏"), "", s.taskbar_hidden),
                sw(0, t!("Отключить поиск Windows (WSearch)", "Turn off Windows Search (WSearch)", ja: "Windows Search (WSearch) をオフにする", pt: "Desativar a Pesquisa do Windows (WSearch)", zh: "关闭 Windows 搜索 (WSearch)"), t!("При удалении всё вернётся как было", "Put back when WinRust is removed", ja: "WinRust の削除時に元に戻ります", pt: "Volta ao normal ao remover o WinRust", zh: "卸载 WinRust 时恢复"), s.wsearch_off.unwrap_or(false)),
                sw(0, t!("Диспетчер задач остаётся в трее при закрытии", "Task Manager stays in the tray when closed", ja: "タスク マネージャーを閉じてもトレイに残す", pt: "O Gerenciador de Tarefas fica na bandeja ao fechar", zh: "关闭任务管理器时保留在托盘"), "", s.tray.unwrap_or(false)),
        ]
    }

    pub(super) fn help_rows() -> Vec<Grp> {
        let log = Row { sub: "%ProgramData%\\plugin-launcher\\install.log", ..Row::new(FILE, t!("Открыть журнал установки", "Open the install log", ja: "インストール ログを開く", pt: "Abrir o log de instalação", zh: "打开安装日志")).chevron() };
        vec![
            grp("", vec![R::Link(OPEN_LOG, log), R::Link(RESTART, Row::new(REFRESH, t!("Перезапустить панель", "Restart the bar", ja: "バーを再起動", pt: "Reiniciar a barra", zh: "重启任务栏")))]),
            grp("", vec![
                R::Link(GO_RESET, Row::new(RESET, t!("Сбросить всё по умолчанию…", "Reset everything to defaults…", ja: "すべて初期設定に戻す…", pt: "Restaurar tudo ao padrão…", zh: "将所有设置恢复默认…")).chevron().danger()),
                R::Link(REMOVE, Row::new(TRASH, t!("Удалить WinRust:RE…", "Uninstall WinRust:RE…", ja: "WinRust:RE をアンインストール…", pt: "Desinstalar o WinRust:RE…", zh: "卸载 WinRust:RE…")).chevron().danger()),
            ]),
        ]
    }

    /// The displays that are not the primary one, in the order the page lists them: what the main bar's row offers after it.
    pub(super) fn other_displays(&self) -> impl Iterator<Item = &Display> {
        self.displays.iter().filter(|d| !d.primary)
    }

    /// Which display hosts the main bar (#1049): the primary one, or another by its number. Nothing with one display. (With the
    /// chosen one unplugged the bar is on the primary one, and so says the row; the choice is kept.)
    pub(super) fn host_row(&self) -> Option<R> {
        if self.displays.len() < 2 {
            return None;
        }
        let primary = t!("Основной", "Main display", ja: "メイン", pt: "Principal", zh: "主显示器");
        let opts = std::iter::once(primary).chain(self.other_displays().take(5).map(|d| leak(&format!("{} {}", display_word(), d.number)))).collect();
        let cur = self.other_displays().position(|d| d.main).map_or(0, |i| i + 1);
        Some(R::Seg { base: BAR_HOST, label: t!("Главная панель на дисплее", "Main bar on", ja: "メイン バーの表示先", pt: "Barra principal em", zh: "主任务栏所在显示器"), opts, cur })
    }

    /// A switch for each display: a bar on it, or none (#691). The main display always has its bar, so its switch is greyed;
    /// without "Show the bar on all displays" the others' are too. Nothing with one display.
    pub(super) fn display_rows(&self) -> Vec<R> {
        if self.displays.len() < 2 {
            return Vec::new();
        }
        let all = style::bar_on_all_displays();
        self.displays
            .iter()
            .enumerate()
            .take(8)
            .map(|(i, d)| R::Sw {
                id: if d.main || !all { 0 } else { BAR_MON + i as i32 },
                label: leak(&format!("{} {}", display_word(), d.name)),
                sub: if d.main {
                    t!("Здесь главная панель, она есть всегда", "The main bar is here, so it always stays", ja: "メイン バーはここ: 常に表示されます", pt: "A barra principal está aqui: sempre ligada", zh: "主任务栏在此：始终显示")
                } else if !all {
                    t!("Сначала включите «Панель на всех дисплеях»", "Turn on “Bar on every display” first", ja: "先に「すべてのディスプレイにバーを表示」をオンに", pt: "Ative antes “Mostrar a barra em todos os monitores”", zh: "请先开启“在所有显示器上显示任务栏”")
                } else {
                    ""
                },
                kbd: Vec::new(),
                on: d.main || d.on,
            })
            .collect()
    }

    /// What the search finds for `q` (lower case): the rows of every page whose label, second line, shortcut, options, group
    /// or page name has it, under the name of their page, then the pages it leads to.
    pub(super) fn found(&self, q: &str) -> Vec<Grp> {
        let has = |parts: &[&str]| parts.join(" ").to_lowercase().contains(q);
        let mut out: Vec<Grp> = Vec::new();
        for page in ROWS {
            let (name, tab) = (frame::title(page), frame::tab_name(page));
            let sec = frame::section(page);
            let mut rows = Vec::new();
            for g in self.rows(page) {
                rows.extend(g.rows.into_iter().filter(|r| {
                    let r = if let R::Soft(r) = r { r } else { r };
                    match r {
                        R::Sw { label, sub, kbd, .. } => has(&[label, sub, name, tab, g.title, &kbd.join("+")]),
                        R::Seg { label, opts, .. } | R::SegOff { label, opts, .. } => has(&[label, name, tab, g.title, &opts.join(" ")]),
                        R::Link(_, row) => has(&[&row.label, row.sub, name, tab, g.title]),
                        R::Mode => has(&[mode_name(), name, tab, t!("светлое тёмное авто", "light dark auto", ja: "ライト ダーク 自動", pt: "claro escuro automático", zh: "浅色 深色 自动")]),
                        R::Accents => has(&[accent_name(), name, tab]),
                        R::StartSize => has(&[start_size_name(), name, &start_sizes().join(" ")]),
                        R::Soft(_) => false,
                    }
                }));
            }
            if !rows.is_empty() {
                // "section › page" where the section has more than one
                let title = if frame::SECS[sec].pages.len() > 1 { leak(&format!("{} › {name}", frame::section_name(sec).0)) } else { name };
                out.push(Grp { title, link: FOUND + page as i32, rows });
            }
        }
        let version = format!("v{}", self.info.version);
        let n = self.themes.len();
        let pages = [
            // (its rows are found by themselves; the theme and the colours are not rows)
            (GO_LOOK, PALETTE, frame::tab_name(Page::Look), String::new(), t!("тема цвет фон текст", "theme colors background text", ja: "テーマ 色 背景 文字", pt: "tema cores fundo texto", zh: "主题 颜色 背景 文字")),
            (GO_TEMPLATES, GRID, frame::tab_name(Page::Templates), if n > 0 { n.to_string() } else { String::new() }, t!("Свои наборы на любое настроение", "Your own looks for any mood", ja: "気分に合わせたオリジナルの外観", pt: "Suas próprias aparências para qualquer humor", zh: "随心保存自己的外观")),
            (GO_SHOT, shot_page_icon(), shot_page::title(), self.shot.summary(), t!("папка формат загрузка PrtSc", "folder format upload PrtSc", ja: "フォルダー 形式 アップロード PrtSc", pt: "pasta formato upload PrtSc", zh: "文件夹 格式 上传 PrtSc")),
            (GO_CAL, cal_page::CAL_ICON, cal_page::title(), String::new(), "ical iCloud Google"),
            (GO_LANG, GLOBE, frame::tab_name(Page::Lang), lang().name().to_string(), ""),
            (GO_UPD, DOWNLOAD, updates_name(), version, ""),
            (GO_RESET, RESET, frame::title(Page::Reset), String::new(), t!("Сбросить всё по умолчанию…", "Reset everything to defaults…", ja: "すべて初期設定に戻す…", pt: "Restaurar tudo ao padrão…", zh: "将所有设置恢复默认…")),
            (REMOVE, TRASH, frame::title(Page::Rollback), String::new(), "WinRust:RE"),
        ];
        let already = |id: i32| out.iter().any(|g| g.rows.iter().any(|r| matches!(r, R::Link(i, _) if *i == id)) || id == GO_LOOK && g.link == FOUND + Page::Look as i32);
        let rows: Vec<R> = pages.into_iter().filter(|(id, _, label, val, extra)| has(&[label, val, extra]) && !already(*id)).map(|(id, icon, label, val, _)| R::Link(id, Row::new(icon, label).val(Val::Text(val)))).collect();
        if !rows.is_empty() {
            out.push(grp(t!("Разделы", "Pages", ja: "ページ", pt: "Páginas", zh: "页面"), rows));
        }
        out
    }

    /// How wide a segmented control is beside its label, by its longest word; `None`: it gets a line of its own under it.
    pub(super) fn beside(m: Measure<'_>, label: &str, opts: &[&str], room: f32) -> Option<f32> {
        let long = opts.iter().map(|o| o.chars().count()).max().unwrap_or(1) as f32;
        let wide = opts.iter().map(|o| m(o, LABEL)).fold(0.0, f32::max);
        let w = opts.len() as f32 * (long * 6.9 + 22.0).round().max(48.0).max(wide.ceil() + 14.0) + 6.0;
        (w <= 336.0 && m(label, BODY) <= room - w - 14.0).then_some(w)
    }

    /// Groups from `y` down (`.bgt`, `.bgrp`): a title, then a card with the rows 4 px inside it and 2 px apart; two cards with
    /// no title between them stand 8 px apart. Returns the y under the last card.
    pub(super) fn groups(b: &mut B, m: Measure<'_>, mut y: f32, groups: &[Grp]) -> f32 {
        for (i, g) in groups.iter().enumerate() {
            if !g.title.is_empty() {
                let r = Rect::new(X0 + 10.0, y + if i == 0 { 0.0 } else { 18.0 }, CW - 20.0, 15.0);
                if g.link == 0 {
                    b.text(r, g.title, LABEL, Tone::Dim);
                } else {
                    b.put(g.link, r, K::GroupLink(g.title));
                }
                y = r.y + 15.0 + 7.0;
            } else if i > 0 {
                y += 8.0;
            }
            let card = b.items.len();
            b.put(0, Rect::new(X0, y, CW, 0.0), K::Grp);
            let mut ry = y + 4.0;
            for r in &g.rows {
                ry += Self::put_row(b, m, r, ry, g.title, "") + 2.0;
            }
            b.items[card].r.h = ry + 2.0 - y;
            y = ry + 2.0;
        }
        y
    }

    /// One row at `y` (a control under a title that is its own label has the row to itself; `note` is a word under the label);
    /// returns its height.
    pub(super) fn put_row(b: &mut B, m: Measure<'_>, row: &R, y: f32, title: &str, note: &'static str) -> f32 {
        let (x, w) = (X0 + 4.0, CW - 8.0);
        match row {
            R::Soft(r) => {
                b.op = 0.62;
                let h = Self::put_row(b, m, r, y, title, needs_glass());
                b.op = 1.0;
                h
            }
            R::Sw { id, label, sub, kbd, on } => {
                // the label has what the switch and the keys leave: 10 px padding, 10 px gaps, 3 px between the keys
                let sub = if note.is_empty() { sub } else { note };
                let keys: f32 = kbd.iter().map(|k| m(k, KBD) + 12.0 + 3.0).sum::<f32>() + if kbd.is_empty() { 0.0 } else { 7.0 };
                let tw = w - 20.0 - 10.0 - 36.0 - keys;
                let label = wrap(m, label, BODY, tw);
                let sub = if sub.is_empty() { vec![] } else { wrap(m, sub, SMALL, tw) };
                let h = (14.0 + 17.55 * label.len() as f32 + if sub.is_empty() { 0.0 } else { 2.0 + 16.2 * sub.len() as f32 }).max(42.0);
                b.put(*id, Rect::new(x, y, w, h), K::Switch { label, sub, kbd: kbd.clone(), on: *on, off: *id == 0 });
                h
            }
            R::Seg { base, label, opts, cur } | R::SegOff { base, label, opts, cur } => {
                let live = matches!(row, R::Seg { .. });
                let ink = if live { Tone::Ink } else { Tone::Faint };
                let control = |b: &mut B, r: Rect| {
                    let labels = opts.iter().map(ToString::to_string).collect();
                    if live {
                        Self::seg(b, *base, r, labels, *cur);
                    } else {
                        b.put(0, r, K::Seg { labels, cur: *cur, base: -*base });
                    }
                };
                if *label == title {
                    control(b, Rect::new(x, y, w, 34.0));
                    return 34.0;
                }
                let beside = Self::beside(m, label, opts, w - 17.0);
                let h = if note.is_empty() { 44.0 } else { 48.0 };
                let ly = if beside.is_none() { y + 9.0 } else if note.is_empty() { y + 14.0 } else { y + 7.0 };
                b.text(Rect::new(x + 10.0, ly, w - 20.0, 16.0), *label, BODY, ink);
                if !note.is_empty() {
                    b.text(Rect::new(x + 10.0, ly + 18.0, w - 20.0, 15.0), note, SMALL, Tone::Dim);
                }
                match beside {
                    Some(cw) => {
                        control(b, Rect::new(x + w - 7.0 - cw, y + (h - 34.0) / 2.0, cw, 34.0));
                        h
                    }
                    None => {
                        let top = if note.is_empty() { 33.0 } else { 51.0 };
                        control(b, Rect::new(x + 7.0, y + top, w - 14.0, 34.0));
                        top + 41.0
                    }
                }
            }
            R::Link(id, row) => {
                let h = if row.sub.is_empty() { 42.0 } else { 44.0 };
                b.put(*id, Rect::new(x, y, w, h), K::Row(row.clone()));
                h
            }
            R::Mode => {
                b.text(Rect::new(x + 10.0, y + 14.0, 260.0, 16.0), mode_name(), MEDIUM, Tone::Ink);
                let ap = Rect::new(x + w - 7.0 - APPEARANCE_W, y + 6.0, APPEARANCE_W, 32.0);
                b.put(0, ap, K::Appearance);
                for k in 0..3 {
                    b.put(APPEARANCE + k, Rect::new(ap.x + 2.0 + k as f32 * AP_W, ap.y + 2.0, AP_W, 28.0), K::Hit);
                }
                44.0
            }
            R::Accents => {
                b.text(Rect::new(x + 10.0, y + 14.0, 260.0, 16.0), accent_name(), MEDIUM, Tone::Ink);
                for (i, a) in Accent::ALL.iter().enumerate() {
                    b.put(ACCENT + i as i32, Rect::new(x + w - 7.0 - 158.0 + i as f32 * 32.0, y + 7.0, 30.0, 30.0), K::Dot(*a));
                }
                44.0
            }
            // on its page two pictures; where the search found it a plain control
            R::StartSize if title.is_empty() => Self::start_pictures(b, y),
            R::StartSize => Self::put_row(b, m, &R::Seg { base: START_SIZE, label: start_size_name(), opts: start_sizes().to_vec(), cur: style::START_COMPACT.get() as usize }, y, title, note),
        }
    }

    /// A segmented control in `r` (34 high) and the hit areas of its options.
    pub(super) fn seg(b: &mut B, base: i32, r: Rect, labels: Vec<String>, cur: usize) {
        let n = labels.len();
        let w = (r.w - 6.0) / n as f32;
        b.put(0, r, K::Seg { labels, cur, base });
        for k in 0..n {
            b.put(base + k as i32, Rect::new(r.x + 3.0 + k as f32 * w, r.y + 3.0, w, 28.0), K::Hit);
        }
    }

    /// The displays as little screens side by side (`.dspb`, `.dspm`), the widest 132 px, and what stands on each: a click on one
    /// that is not the main bar's gives it a bar or takes it. Returns the y under the card.
    pub(super) fn pictures(&self, b: &mut B, y: f32) -> f32 {
        let list = &self.displays[..self.displays.len().min(6)];
        let wide: f32 = list.iter().map(|d| d.size.0 as f32).sum();
        let most = list.iter().map(|d| d.size.0).max().unwrap_or(0) as f32;
        if most <= 0.0 {
            return y;
        }
        let n = list.len() as f32;
        let k = (132.0 / most).min((CW - 24.0 - 16.0 * (n - 1.0)) / wide);
        let high = list.iter().map(|d| d.size.1 as f32 * k).fold(0.0, f32::max).round();
        let card = Rect::new(X0, y, CW, 16.0 + high + 8.0 + 15.0 + 12.0);
        b.put(0, card, K::MonCard);
        let mut x = card.cx() - (wide * k + 16.0 * (n - 1.0)) / 2.0;
        let all = style::bar_on_all_displays();
        for (i, d) in list.iter().enumerate() {
            let (w, h) = ((d.size.0 as f32 * k).round(), (d.size.1 as f32 * k).round());
            // the picture and the words under it are one button (the words may be wider than a narrow screen)
            b.put(if d.main { 0 } else { MON_PIC + i as i32 }, Rect::new(x, y + 16.0 + high - h, w, h + 8.0 + 15.0), K::Mon { number: d.number, main: d.main, bar: d.main || all && d.on });
            x += w + 16.0;
        }
        y + card.h + 4.0
    }

}

fn mode_name() -> &'static str {
    t!("Оформление", "Appearance", ja: "外観", pt: "Aparência", zh: "外观")
}

fn accent_name() -> &'static str {
    t!("Акцент", "Accent", ja: "アクセント", pt: "Destaque", zh: "强调色")
}

pub(super) fn start_size_name() -> &'static str {
    t!("Размер «Пуска»", "Start size", ja: "スタートのサイズ", pt: "Tamanho do Iniciar", zh: "“开始”大小")
}

/// The sizes of Start, in the order of `START_SIZE`.
pub(super) fn start_sizes() -> [&'static str; 2] {
    [t!("Во весь экран", "Full screen", ja: "全画面", pt: "Tela inteira", zh: "全屏"), t!("Компактный", "Compact", ja: "コンパクト", pt: "Compacto", zh: "紧凑")]
}
