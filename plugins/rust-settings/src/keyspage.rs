//! The Shortcuts page: every action of WinRust with its combination, whether it is the default or the person's own, and what stands
//! in its way. What a combination may be, what the file says and who owns what is `winrust_common::keys`, which the bar's keyboard
//! hook goes by too; what a click or a pressed key does here is app/keys.rs, how a line looks is draw/keys.rs.
use winrust_common::keys::{self, ACTIONS, ALT, Act, CTRL, Keys, NONE, No, SHIFT, WIN};

use crate::{Extra, GAct, Group, Line, Op, Row, Tone, os::os};

/// What the machine adds to the file: who has the defaults now, and what the bar's own settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    /// Explorer's taskbar runs: it has its own keys.
    pub explorer: bool,
    /// The bar takes the capture keys (its Screenshots page), and PrtScn beside Explorer too.
    pub capture: bool,
    pub always: bool,
    /// The capture key chosen on that page; 0: PrtScn.
    pub shot_key: u32,
    /// Another screenshot tool runs, and PrtScn is left to it.
    pub other_capture: bool,
    /// The bar's own switch took Alt+Space from the search.
    pub search_off: bool,
    /// The helper that has Win+E, Win+D and Win+I beside Explorer runs.
    pub reshell: bool,
    /// WinRust's file manager stands for Explorer; its terminal is installed.
    pub manager: bool,
    pub terminal: bool,
    /// The bar's own choice for Win+I: Windows' Settings.
    pub win_i_windows: bool,
}

impl Env {
    /// WinRust as the shell, everything installed: every default is ours.
    pub const OURS: Env = Env { explorer: false, capture: true, always: false, shot_key: 0, other_capture: false, search_off: false, reshell: true, manager: true, terminal: true, win_i_windows: false };

    /// What the bar's own settings say of `act` where the page has said nothing.
    #[must_use]
    pub fn elsewhere(&self, act: Act) -> Option<u32> {
        match act {
            Act::Screen if self.shot_key != 0 => Some(self.shot_key),
            Act::Search if self.search_off => Some(NONE),
            _ => None,
        }
    }

    /// The default of `act` is done by Windows now, not by us.
    fn windows(&self, act: Act) -> bool {
        match act {
            Act::Shot => !self.capture,
            Act::Screen => !self.capture || (self.explorer && !self.always),
            Act::Terminal => self.explorer && !self.terminal,
            Act::Files => self.explorer && !(self.reshell && self.manager),
            Act::Desktop | Act::Settings => self.explorer && !self.reshell,
            a => self.explorer && a.action().explorers,
        }
    }
}

/// The keys as they are: the file's, and under it what the bar's own settings say.
#[must_use]
pub fn keys_of(text: &str, env: &Env) -> Keys {
    let mut k = Keys::parse(text);
    for a in &ACTIONS {
        if let Some(c) = env.elsewhere(a.act) {
            k = k.or(a.act, c);
        }
    }
    k
}

/// How the caps of a line are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Plain,
    /// Somebody else has the combination.
    Warn,
    /// Windows does it now.
    Dim,
}

#[must_use]
pub fn name(act: Act) -> &'static str {
    match act {
        Act::Start => t!("Открыть «Пуск»", "Open Start", ja: "スタートを開く", pt: "Abrir o Iniciar", zh: "打开“开始”"),
        Act::Search => t!("Поиск и запуск", "Search and run", ja: "検索と実行", pt: "Pesquisar e executar", zh: "搜索和运行"),
        Act::AltTab => t!("Переключение окон", "Switch windows", ja: "ウィンドウの切り替え", pt: "Alternar janelas", zh: "切换窗口"),
        Act::TaskView => t!("Представление задач", "Task view", ja: "タスク ビュー", pt: "Visão de tarefas", zh: "任务视图"),
        Act::Desktop => t!("Показать рабочий стол", "Show the desktop", ja: "デスクトップを表示", pt: "Mostrar a área de trabalho", zh: "显示桌面"),
        Act::Minimize => t!("Свернуть все окна", "Minimise every window", ja: "すべてのウィンドウを最小化", pt: "Minimizar todas as janelas", zh: "最小化所有窗口"),
        Act::Solo => t!("Свернуть все, кроме этого окна", "Minimise all but this window", ja: "このウィンドウ以外を最小化", pt: "Minimizar todas menos esta janela", zh: "最小化除此窗口外的所有窗口"),
        Act::SnapLeft => t!("Окно в левую половину", "Snap window left", ja: "ウィンドウを左に寄せる", pt: "Encaixar a janela à esquerda", zh: "窗口贴靠到左侧"),
        Act::SnapRight => t!("Окно в правую половину", "Snap window right", ja: "ウィンドウを右に寄せる", pt: "Encaixar a janela à direita", zh: "窗口贴靠到右侧"),
        Act::NextDisplay => t!("Окно на следующий дисплей", "Move window to the next display", ja: "ウィンドウを次のディスプレイへ", pt: "Mover a janela para o próximo monitor", zh: "将窗口移到下一个显示器"),
        Act::Tile => t!("Разложить открытые окна", "Tile the open windows", ja: "開いているウィンドウを並べる", pt: "Organizar as janelas abertas lado a lado", zh: "平铺打开的窗口"),
        Act::Centre => t!("Уведомления и календарь", "Notifications and calendar", ja: "通知とカレンダー", pt: "Notificações e calendário", zh: "通知和日历"),
        Act::Clipboard => t!("История буфера обмена", "Clipboard history", ja: "クリップボードの履歴", pt: "Histórico da área de transferência", zh: "剪贴板历史记录"),
        Act::Emoji => t!("Эмодзи и символы", "Emoji and symbols", ja: "絵文字と記号", pt: "Emoji e símbolos", zh: "表情符号和符号"),
        Act::Quick => t!("Системное меню", "System menu", ja: "システム メニュー", pt: "Menu do sistema", zh: "系统菜单"),
        Act::Run => t!("Выполнить", "Run", ja: "ファイル名を指定して実行", pt: "Executar", zh: "运行"),
        Act::Shot => t!("Снимок области", "Screenshot of an area", ja: "範囲のスクリーンショット", pt: "Captura de uma área", zh: "区域截图"),
        Act::Screen => t!("Снимок всего экрана", "Screenshot of the whole screen", ja: "画面全体のスクリーンショット", pt: "Captura da tela inteira", zh: "全屏截图"),
        Act::Record => t!("Начать или остановить запись", "Start or stop recording", ja: "録画の開始または停止", pt: "Iniciar ou parar a gravação", zh: "开始或停止录制"),
        Act::Files => t!("Файловый менеджер", "File manager", ja: "ファイル マネージャー", pt: "Gerenciador de arquivos", zh: "文件管理器"),
        Act::TaskManager => t!("Диспетчер задач", "Task Manager", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器"),
        Act::Terminal => t!("Терминал", "Terminal", ja: "ターミナル", pt: "Terminal", zh: "终端"),
        Act::Disk => t!("Карта диска", "Disk map", ja: "ディスク マップ", pt: "Mapa do disco", zh: "磁盘地图"),
        Act::Settings => t!("Параметры", "Settings", ja: "設定", pt: "Configurações", zh: "设置"),
    }
}

/// Why a pressed combination was not taken.
#[must_use]
pub fn no_text(no: No, combo: u32) -> String {
    let why = match no {
        No::Bare => return t!("Добавьте Ctrl, Alt, Shift или Win, чтобы не мешать обычному набору", "Add Ctrl, Alt, Shift or Win so normal typing still works", ja: "通常の入力を妨げないように Ctrl、Alt、Shift、Win のいずれかを加えてください", pt: "Adicione Ctrl, Alt, Shift ou Win para a digitação normal continuar funcionando", zh: "请加上 Ctrl、Alt、Shift 或 Win，以免影响正常输入").into(),
        No::ShiftTypes => return t!("Добавьте Ctrl, Alt или Win: с одним Shift это обычный набор", "Add Ctrl, Alt or Win: with Shift alone it is normal typing", ja: "Ctrl、Alt、Win のいずれかを加えてください: Shift だけでは通常の入力です", pt: "Adicione Ctrl, Alt ou Win: só com Shift é digitação normal", zh: "请加上 Ctrl、Alt 或 Win：仅有 Shift 属于正常输入").into(),
        No::Unknown => return t!("Эту клавишу назначить нельзя", "This key can\u{2019}t be assigned", ja: "このキーは割り当てられません", pt: "Esta tecla não pode ser atribuída", zh: "无法分配此键").into(),
        No::Media => return t!("Клавишу громкости или мультимедиа назначить нельзя", "A volume or media key can\u{2019}t be assigned", ja: "音量キーやメディア キーは割り当てられません", pt: "Uma tecla de volume ou de mídia não pode ser atribuída", zh: "无法分配音量键或媒体键").into(),
        No::Lock => t!("Windows блокирует этим сочетанием ПК", "Windows locks the PC with it", ja: "Windows が PC のロックに使います", pt: "o Windows bloqueia o PC com ela", zh: "Windows 用它锁定电脑"),
        No::SecurityScreen => t!("Windows держит его для экрана безопасности", "Windows keeps it for the security screen", ja: "Windows がセキュリティ画面用に確保しています", pt: "o Windows a reserva para a tela de segurança", zh: "Windows 将其保留给安全屏幕"),
        No::Switcher => t!("оно переключает окна", "it switches windows", ja: "ウィンドウの切り替えに使います", pt: "ela alterna as janelas", zh: "它用于切换窗口"),
        No::Closes => t!("оно закрывает окна", "it closes windows", ja: "ウィンドウを閉じるのに使います", pt: "ela fecha as janelas", zh: "它用于关闭窗口"),
        No::Language => t!("оно меняет язык ввода", "it changes the input language", ja: "入力言語の切り替えに使います", pt: "ela muda o idioma de entrada", zh: "它用于切换输入语言"),
        No::BarApps => t!("оно открывает приложения на панели", "it opens the apps on the bar", ja: "バーのアプリを開くのに使います", pt: "ela abre os apps da barra", zh: "它用于打开任务栏上的应用"),
        No::Desktops => t!("оно управляет виртуальными столами", "it controls virtual desktops", ja: "仮想デスクトップの操作に使います", pt: "ela controla as áreas de trabalho virtuais", zh: "它用于控制虚拟桌面"),
        No::WayOut => t!("оно всегда открывает диспетчер задач", "it always opens Task Manager", ja: "常にタスク マネージャーを開きます", pt: "ela sempre abre o Gerenciador de Tarefas", zh: "它始终打开任务管理器"),
    };
    let k = keys::shown(combo);
    tf!("{} назначить нельзя · {}", "{} can\u{2019}t be assigned \u{b7} {}", ja: "{} は割り当てられません · {}", pt: "{} não pode ser atribuída · {}", zh: "无法分配 {} · {}", k, why)
}

#[must_use]
pub fn taken_text(combo: u32, by: Act) -> String {
    tf!("{} уже занято действием «{}»", "{} is already used by \u{201c}{}\u{201d}", ja: "{} は「{}」で使用中です", pt: "{} já é usado por \u{201c}{}\u{201d}", zh: "{} 已被“{}”使用", keys::shown(combo), name(by))
}

/// Reset cannot give the default back: another action has it.
#[must_use]
pub fn default_taken_text(combo: u32, by: Act) -> String {
    tf!("{} теперь у действия «{}» · сначала измените его", "{} is now used by \u{201c}{}\u{201d} \u{b7} change that one first", ja: "{} は現在「{}」で使用中です · 先にそちらを変更してください", pt: "{} agora é usado por \u{201c}{}\u{201d} · mude essa ação primeiro", zh: "{} 现在由“{}”使用 · 请先更改该操作", keys::shown(combo), name(by))
}

#[must_use]
pub fn press_text() -> &'static str {
    t!("Нажмите новые клавиши · Esc — отмена", "Press the new keys \u{b7} Esc to cancel", ja: "新しいキーを押してください · Esc でキャンセル", pt: "Pressione as novas teclas · Esc cancela", zh: "请按下新的按键 · 按 Esc 取消")
}

/// What a button of a line does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    /// Waits for a combination ("Change", or "Set" where there is none).
    Record,
    Reset,
    Disable,
    Cancel,
}

/// The buttons of a line, left to right: of the one that waits for a combination (`rec`), or of any other.
#[must_use]
pub fn buttons(act: Act, combo: u32, moved: bool, rec: bool) -> Vec<Do> {
    match (act.fixed(), rec) {
        (true, _) => vec![],
        (_, true) if combo != NONE && act.can_be_off() => vec![Do::Disable, Do::Cancel],
        (_, true) => vec![Do::Cancel],
        (_, false) if moved => vec![Do::Reset, Do::Record],
        _ => vec![Do::Record],
    }
}

#[must_use]
pub fn button_label(b: Do, combo: u32) -> &'static str {
    match b {
        Do::Record if combo == NONE => t!("Задать", "Set", ja: "設定", pt: "Definir", zh: "设置"),
        Do::Record => t!("Изменить", "Change", ja: "変更", pt: "Alterar", zh: "更改"),
        Do::Reset => t!("Сбросить", "Reset", ja: "リセット", pt: "Redefinir", zh: "重置"),
        Do::Disable => t!("Отключить", "Disable", ja: "無効にする", pt: "Desativar", zh: "禁用"),
        Do::Cancel => t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消"),
    }
}

fn works_too(combo: u32) -> String {
    tf!("{} тоже работает", "{} works too", ja: "{} も使えます", pt: "{} também funciona", zh: "{} 也可用", keys::shown(combo))
}

/// The line of `act`: its caps, what it says under its name, and how loud.
fn line(act: Act, k: &Keys, env: &Env) -> Line {
    let (combo, moved, default) = (k.of(act), k.moved(act), act.action().key);
    let twin = k.owner(act, combo).filter(|_| !act.fixed());
    let windows = !moved && env.windows(act);
    let app = !moved && act == Act::Screen && env.other_capture && !windows;
    let (sub, tone, look) = if let Some(o) = twin {
        (tf!("Уже занято действием «{}»", "Already used by \u{201c}{}\u{201d}", ja: "「{}」で使用中です", pt: "Já é usado por \u{201c}{}\u{201d}", zh: "已被“{}”使用", name(o)), Tone::Warn, Look::Warn)
    } else if windows {
        (t!("Сейчас это делает Windows", "Windows handles this now", ja: "現在は Windows が処理しています", pt: "O Windows cuida disso agora", zh: "目前由 Windows 处理").to_string(), Tone::Dim, Look::Dim)
    } else if app {
        (t!("Занято другой программой", "Taken by another program", ja: "別のプログラムが使用中です", pt: "Em uso por outro programa", zh: "已被其他程序占用").to_string(), Tone::Warn, Look::Warn)
    } else if moved && act == Act::TaskManager {
        (works_too(default), Tone::Dim, Look::Plain) // Windows' own key: nothing takes it away
    } else if moved {
        let was = if default == 0 { t!("не задано", "not set", ja: "未設定", pt: "não definido", zh: "未设置").to_string() } else { keys::shown(default) };
        let s = if combo == NONE { tf!("Было {}", "Was {}", ja: "以前: {}", pt: "Era {}", zh: "原为 {}", was) } else { tf!("Изменено · было {}", "Changed \u{b7} was {}", ja: "変更済み · 以前: {}", pt: "Alterado · era {}", zh: "已更改 · 原为 {}", was) };
        (s, Tone::Dim, Look::Plain)
    } else if act == Act::Terminal && env.terminal {
        (works_too(act.action().also), Tone::Dim, Look::Plain)
    } else {
        (String::new(), Tone::Dim, Look::Plain)
    };
    let mut l = Line::new(Row::Key(name(act).into(), act, look)).key(format!("sc:{}", act.action().id)).subtitle(sub).tone(tone);
    l.opts = keys::caps(combo);
    (l.cur, l.on) = (Some(combo as usize), Some(moved));
    l.val = if act.fixed() {
        t!("Не меняется", "Fixed", ja: "固定", pt: "Fixo", zh: "固定").into()
    } else if combo != NONE {
        String::new()
    } else if moved {
        t!("Отключено", "Disabled", ja: "無効", pt: "Desativado", zh: "已禁用").into()
    } else {
        t!("Не задано", "Not set", ja: "未設定", pt: "Não definido", zh: "未设置").into()
    };
    l
}

/// The key of `self.armed` while "Reset all" waits for its second click, and how long it waits.
pub const RESET_ALL: &str = "sc:all";
pub const RESET_MS: u64 = 4000;

/// What Win+I opens, as the page and the bar say it.
#[must_use]
pub fn win_i_windows() -> bool {
    let o = os();
    Keys::parse(&o.keys_text()).win_i_windows.unwrap_or(o.keys_env().win_i_windows)
}

/// The page, with `q` in its search box (an action's name, or keys).
pub(crate) fn keys_rows(q: &str) -> Vec<Group> {
    let env = os().keys_env();
    let k = keys_of(&os().keys_text(), &env);
    let ql = q.trim().to_lowercase();
    let hits = |a: Act| ql.is_empty() || format!("{} {}", name(a), keys::shown(k.of(a))).to_lowercase().contains(&ql);
    let lists: [(&str, &[keys::Action]); 3] = [
        (t!("Панель и окна", "Bar and windows", ja: "バーとウィンドウ", pt: "Barra e janelas", zh: "任务栏和窗口"), &ACTIONS[..Act::Shot as usize]),
        (t!("Снимки и запись", "Screenshots and recording", ja: "スクリーンショットと録画", pt: "Capturas e gravação", zh: "截图和录制"), &ACTIONS[Act::Shot as usize..Act::Files as usize]),
        (t!("Приложения", "Apps", ja: "アプリ", pt: "Apps", zh: "应用"), &ACTIONS[Act::Files as usize..]),
    ];
    let mut gs: Vec<Group> = lists.into_iter().map(|(title, list)| Group::new(title).rows(list.iter().map(|a| a.act).filter(|&a| hits(a)).map(|a| line(a, &k, &env)).collect())).filter(|g| !g.rows.is_empty()).collect();
    let found: usize = gs.iter().map(|g| g.rows.len()).sum();
    if ql.is_empty()
        && k.of(Act::Settings) != NONE
        && let Some(g) = gs.last_mut()
    {
        let label = tf!("{} открывает", "{} opens", ja: "{} で開くもの", pt: "{} abre", zh: "{} 打开", keys::shown(k.of(Act::Settings)).replace(" + ", "+"));
        g.rows.push(Line::new(Row::Cycle(label, String::new, Op::WinI)).key("sc:win-i"));
    }
    let count = if ql.is_empty() { String::new() } else { tf!("Найдено: {}", "{} found", ja: "{} 件", pt: "{} encontrados", zh: "找到 {} 个", found) };
    let mut top = Group::new("").extra(Extra::Search(count));
    if ACTIONS.iter().any(|a| k.moved(a.act)) {
        top = top.act(t!("Сбросить все", "Reset all", ja: "すべてリセット", pt: "Redefinir tudo", zh: "全部重置"), false, GAct::KeysReset);
    }
    if found == 0 {
        top = top.empty(tf!("Нет сочетаний по запросу «{}»", "No shortcut matches \u{201c}{}\u{201d}", ja: "「{}」に一致するショートカットはありません", pt: "Nenhum atalho corresponde a \u{201c}{}\u{201d}", zh: "没有与“{}”匹配的快捷键", q.trim()));
    }
    gs.insert(0, top);
    gs
}

// ---------- waiting for a combination ----------

/// What is done with a key while the window waits for a combination.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// It goes on to whoever has it.
    Pass,
    /// It is ours and says nothing yet (Ctrl on its way to a combination, a key repeat, a release).
    Take,
    /// The combination.
    Combo(u32),
}

/// What is held down while the window waits: Windows and the bar are not told of these keys, so it is counted here.
#[derive(Default)]
pub struct Rec {
    down: Vec<u32>,
    /// The waiting is over: what is still held is taken until it is let go (its key repeat would type into the window).
    over: bool,
}

const fn modifier(vk: u32) -> u32 {
    match vk {
        0x11 | 0xA2 | 0xA3 => CTRL,
        0x10 | 0xA0 | 0xA1 => SHIFT,
        0x12 | 0xA4 | 0xA5 => ALT,
        0x5B | 0x5C => WIN,
        _ => 0,
    }
}

impl Rec {
    pub fn end(&mut self) {
        self.over = true;
    }

    /// Nothing is held and nothing is waited for: the hook can go.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.over && self.down.is_empty()
    }

    pub fn key(&mut self, vk: u32, down: bool) -> Press {
        let held = self.down.iter().position(|&k| k == vk);
        match (down, held) {
            (false, Some(i)) => {
                self.down.remove(i);
                return Press::Take;
            }
            (true, Some(_)) => return Press::Take,
            (false, None) => return Press::Pass, // it went down before the waiting began (the Enter that began it)
            _ if self.over => return Press::Pass,
            _ => {}
        }
        let mods = self.down.iter().fold(0, |m, &k| m | modifier(k));
        if vk == 0xE8 || vk == 0xFF || page_key(vk | mods) {
            return Press::Pass;
        }
        self.down.push(vk);
        if modifier(vk) != 0 { Press::Take } else { Press::Combo(vk | mods) }
    }
}

/// Tab, Enter and Space, alone or with Shift, stay the page's while a line waits: they cannot be chosen anyway, and so Cancel and
/// Disable are in reach without a mouse.
#[must_use]
pub const fn page_key(combo: u32) -> bool {
    combo & !0xFF & !SHIFT == 0 && matches!(combo & 0xFF, 0x09 | 0x0D | 0x20)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: u32 = 0x44;

    #[test]
    fn a_combination_is_taken_whole_and_nothing_of_it_reaches_windows() {
        let mut r = Rec::default();
        assert_eq!(r.key(0x0D, false), Press::Pass, "the Enter that pressed \"Change\" comes up");
        assert_eq!((r.key(0x5B, true), r.key(0xA0, true), r.key(D, true)), (Press::Take, Press::Take, Press::Combo(WIN | SHIFT | D)));
        assert_eq!(r.key(D, true), Press::Take, "the key repeat");
        r.end();
        assert!(!r.idle(), "three keys are still down");
        assert_eq!((r.key(D, true), r.key(D, false), r.key(0x41, true)), (Press::Take, Press::Take, Press::Pass), "another key is typed again");
        assert_eq!((r.key(0xA0, false), r.key(0x5B, false)), (Press::Take, Press::Take), "a lone Win up would open Start");
        assert!(r.idle());
    }

    #[test]
    fn the_buttons_stay_in_reach_of_the_keyboard_and_a_modifier_let_go_no_longer_counts() {
        let mut r = Rec::default();
        assert_eq!((r.key(0x09, true), r.key(0x0D, true), r.key(0x20, true)), (Press::Pass, Press::Pass, Press::Pass));
        assert_eq!((r.key(0xA2, true), r.key(0x20, true)), (Press::Take, Press::Combo(CTRL | 0x20)));
        r.key(0x20, false);
        r.key(0xA2, false);
        assert_eq!(r.key(D, true), Press::Combo(D), "refused, but said");
        assert_eq!(r.key(0x1B, true), Press::Combo(0x1B));
    }

    #[test]
    fn who_has_a_default_now() {
        let e = Env::OURS;
        assert!(ACTIONS.iter().all(|a| !e.windows(a.act)));
        let x = Env { explorer: true, ..e };
        let by: Vec<&str> = ACTIONS.iter().filter(|a| x.windows(a.act)).map(|a| a.id).collect();
        assert_eq!(by, ["taskview", "min", "solo", "tile-left", "tile-right", "next-display", "notifications", "clip", "emoji", "screen"]);
        assert!(!Env { always: true, ..x }.windows(Act::Screen));
        assert!(Env { reshell: false, ..x }.windows(Act::Desktop) && Env { manager: false, ..x }.windows(Act::Files) && Env { terminal: false, ..x }.windows(Act::Terminal));
        assert!(Env { capture: false, ..e }.windows(Act::Shot), "the bar lets the capture keys go");
    }

    #[test]
    fn the_bars_own_settings_count_until_the_page_says_something() {
        let e = Env { shot_key: CTRL | 0x70, search_off: true, ..Env::OURS };
        let k = keys_of("", &e);
        assert_eq!((k.of(Act::Screen), k.of(Act::Search)), (CTRL | 0x70, NONE));
        let k = keys_of("screen = PrtScn\nsearch = Alt+Space\n", &e);
        assert_eq!((k.moved(Act::Screen), k.moved(Act::Search)), (false, false));
    }

    #[test]
    fn a_line_has_the_buttons_of_its_state() {
        assert_eq!(buttons(Act::Start, 0x5B, false, false), []);
        assert_eq!(buttons(Act::Desktop, WIN | D, false, false), [Do::Record]);
        assert_eq!(buttons(Act::Desktop, CTRL | D, true, false), [Do::Reset, Do::Record]);
        assert_eq!(buttons(Act::Desktop, WIN | D, false, true), [Do::Disable, Do::Cancel]);
        assert_eq!(buttons(Act::Disk, NONE, false, true), [Do::Cancel]);
        assert_eq!(buttons(Act::TaskManager, CTRL | SHIFT | 0x1B, false, true), [Do::Cancel], "the way out is never off");
    }
}
