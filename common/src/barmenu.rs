//! The right-click menu of the bar as the person arranged it: `%APPDATA%\WinRust\bar-menu.txt`, an item a line in the menu's order
//! (its name), `-` where a rule stands, and `keys = 0` when the menu shows no shortcuts. WinRust Settings writes it, the bar reads it
//! when the menu opens.
//!
//! The file is the user's own and may hold anything, while the bar that reads it often runs elevated: a line can only name one of the
//! items of [`ALL`], each of which does what the bar has always done, so nothing of the file is ever run or opened. A file with a line
//! that is not ours, an item twice or no "Bar settings" (the way back to the editor) is damaged, and the menu is the default one.
use crate::{
    keys::{self, Act},
    t,
};

/// What a row of the menu does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Cascade,
    Stack,
    SideBySide,
    Desktop,
    BarSettings,
    WindowsSettings,
    Personalize,
    Opacity,
    Lock,
    TaskManager,
    Terminal,
    Disk,
    Cleaner,
    Eject,
    Shot,
    Record,
    Purge,
    CloseBar,
}

use Item::*;

/// Every item, in the order in which the editor lists the ones that are not in the menu.
pub const ALL: [Item; 18] = [Cascade, Stack, SideBySide, Desktop, BarSettings, WindowsSettings, Personalize, Opacity, Lock, TaskManager, Terminal, Disk, Cleaner, Eject, Shot, Record, Purge, CloseBar];

impl Item {
    /// Its name in the file.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Cascade => "cascade",
            Stack => "stacked",
            SideBySide => "side-by-side",
            Desktop => "desktop",
            BarSettings => "bar-settings",
            WindowsSettings => "windows-settings",
            Personalize => "personalization",
            Opacity => "opacity",
            Lock => "lock",
            TaskManager => "task-manager",
            Terminal => "terminal",
            Disk => "disk",
            Cleaner => "cleaner",
            Eject => "eject",
            Shot => "screenshot",
            Record => "recording",
            Purge => "bloat",
            CloseBar => "close",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Cascade => t!("Окна каскадом", "Cascade windows", ja: "重ねて表示", pt: "Janelas em cascata", zh: "层叠窗口"),
            Stack => t!("Окна стопкой", "Show windows stacked", ja: "上下に並べて表示", pt: "Janelas empilhadas", zh: "堆叠显示窗口"),
            SideBySide => t!("Окна рядом", "Show windows side by side", ja: "左右に並べて表示", pt: "Janelas lado a lado", zh: "并排显示窗口"),
            Desktop => t!("Показать рабочий стол", "Show the desktop", ja: "デスクトップを表示", pt: "Mostrar a área de trabalho", zh: "显示桌面"),
            BarSettings => t!("Настройки панели", "Bar settings", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置"),
            WindowsSettings => t!("Параметры Windows", "Windows Settings", ja: "Windows の設定", pt: "Configurações do Windows", zh: "Windows 设置"),
            Personalize => t!("Персонализация", "Personalization", ja: "個人用設定", pt: "Personalização", zh: "个性化"),
            Opacity => t!("Непрозрачность панели", "Bar opacity", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度"),
            Lock => t!("Заблокировать панель", "Lock the taskbar", ja: "タスク バーを固定", pt: "Bloquear a barra", zh: "锁定任务栏"),
            TaskManager => t!("Диспетчер задач", "Task Manager", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器"),
            Terminal => t!("Терминал", "Terminal", ja: "ターミナル", pt: "Terminal", zh: "终端"),
            Disk => "WinRust Disk",
            Cleaner => t!("Чистильщик диска", "Disk cleaner", ja: "ディスク クリーナー", pt: "Limpeza de disco", zh: "磁盘清理"),
            Eject => t!("Безопасное извлечение устройств", "Safely remove hardware", ja: "ハードウェアの安全な取り外し", pt: "Remover hardware com segurança", zh: "安全删除硬件"),
            Shot => t!("Скриншот", "Screenshot", ja: "スクリーンショット", pt: "Captura de tela", zh: "屏幕截图"),
            Record => t!("Запись экрана", "Screen recording", ja: "画面録画", pt: "Gravação de tela", zh: "屏幕录制"),
            Purge => t!("Удалить мусор Windows", "Remove Windows bloat", ja: "不要な Windows アプリを削除", pt: "Remover bloat do Windows", zh: "移除 Windows 冗余"),
            CloseBar => t!("Закрыть панель", "Close the bar", ja: "バーを閉じる", pt: "Fechar a barra", zh: "关闭任务栏"),
        }
    }

    /// The word under the picture of the four that stand as tiles; the others are always rows.
    #[must_use]
    pub fn tile(self) -> Option<&'static str> {
        Some(match self {
            Cascade => t!("Каскад", "Cascade", ja: "重ねる", pt: "Cascata", zh: "层叠"),
            Stack => t!("Стопка", "Stacked", ja: "上下", pt: "Pilha", zh: "堆叠"),
            SideBySide => t!("Рядом", "Side by side", ja: "左右", pt: "Lado a lado", zh: "并排"),
            Desktop => t!("Стол", "Desktop", ja: "デスクトップ", pt: "Área", zh: "桌面"),
            _ => return None,
        })
    }

    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Cascade => "M4 4h10v9H4zM8 13v3h10V7h-4M12 16v3h9v-9h-3",
            Stack => "M4 4.5h16v6.5H4zM4 13h16v6.5H4z",
            SideBySide => "M4 4.5h7V19H4zM13 4.5h7V19h-7z",
            Desktop => "M3 5h18v11H3zM8 20h8M12 8.5v4M10 11l2 2 2-2",
            BarSettings => "M4 7h10M18 7h2M4 17h2M10 17h10M14 5v4M6 15v4",
            WindowsSettings => "M4 5h7v7H4zM13 5h7v7h-7zM4 14h7v6H4zM13 14h7v6h-7z",
            Personalize => "M18 3l3 3-9 9-4 1 1-4zM4 21c0-2 1.5-4 4-4",
            Opacity => "M12 3c4 4.5 6 7.5 6 11a6 6 0 0 1-12 0c0-3.5 2-6.5 6-11z",
            Lock => "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
            TaskManager => "M3 12h4l2.5-6 5 12L17 12h4",
            Terminal => "M4 5h16v14H4zM7.5 10l3 2.5-3 2.5M13 15h4",
            Disk => "M12 3a9 9 0 1 0 9 9h-9zM15 3.5A9 9 0 0 1 20.5 9H15z",
            Cleaner => "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
            Eject => "M12 4l7 9H5zM5 17h14v3H5z",
            Shot => "M8 4H4v4M16 4h4v4M8 20H4v-4M16 20h4v-4M12 14.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z",
            Record => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
            Purge => "M4 20l8-8M13 5l6 6-3 3-6-6zM5 14l5 5",
            CloseBar => "M7 7l10 10M17 7L7 17",
        }
    }

    /// The combination that does the same, as the Shortcuts page has it (0: none).
    #[must_use]
    pub fn combo(self, k: &keys::Keys) -> u32 {
        let act = match self {
            WindowsSettings => Act::Settings,
            TaskManager => Act::TaskManager,
            Terminal => Act::Terminal,
            Disk => Act::Disk,
            Shot => Act::Shot,
            Record => Act::Record,
            _ => return 0,
        };
        match k.of(act) {
            keys::NONE => 0,
            c => c,
        }
    }

    /// The program behind it is installed: without it the bar leaves the row out.
    #[must_use]
    pub fn here(self) -> bool {
        match self {
            Terminal => crate::terminal::exe().is_some(),
            Disk => crate::disk::exe_in(&crate::system::program_files()).is_some(),
            Cleaner => crate::installed(r"rtaskmgr\rs-du.exe").is_some(),
            Purge => crate::installed(r"purge\purge.exe").is_some(),
            _ => true,
        }
    }
}

/// A row: the item, and whether a rule stands over it (never over the first).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row {
    pub item: Item,
    pub rule: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Menu {
    pub rows: Vec<Row>,
    /// The rows say their shortcuts.
    pub keys: bool,
}

/// The rows of `groups`, a rule between two of them.
fn grouped(groups: &[&[Item]]) -> Vec<Row> {
    groups.iter().enumerate().flat_map(|(k, g)| g.iter().enumerate().map(move |(i, &item)| Row { item, rule: i == 0 && k > 0 })).collect()
}

impl Default for Menu {
    /// The menu as it has always been; what Windows 10 had is in the editor's "Not in the menu".
    fn default() -> Self {
        Self { rows: grouped(&[&[BarSettings, WindowsSettings, Personalize, Opacity], &[TaskManager, Terminal, Disk, Cleaner], &[Shot, Record, Purge], &[CloseBar]]), keys: true }
    }
}

impl Menu {
    /// "The order as in Windows 10".
    #[must_use]
    pub fn windows10() -> Vec<Row> {
        grouped(&[&[Cascade, Stack, SideBySide, Desktop], &[TaskManager], &[Lock, BarSettings, WindowsSettings]])
    }

    /// What a file says; the default menu for an empty one and for one that is not whole (see the head of this file).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        Self::whole(text).unwrap_or_default()
    }

    fn whole(text: &str) -> Option<Self> {
        let (mut rows, mut keys, mut rule) = (Vec::<Row>::new(), true, false);
        for l in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()) {
            if l == "-" {
                rule = true;
            } else if let Some(v) = l.strip_prefix("keys").and_then(|v| v.trim_start().strip_prefix('=')) {
                keys = match v.trim() {
                    "0" => false,
                    "1" => true,
                    _ => return None,
                };
            } else {
                let item = ALL.into_iter().find(|i| i.id() == l).filter(|i| !rows.iter().any(|r| r.item == *i))?;
                rows.push(Row { item, rule: std::mem::take(&mut rule) && !rows.is_empty() });
            }
        }
        rows.iter().any(|r| r.item == BarSettings).then_some(Self { rows, keys })
    }

    /// The file's text for this menu.
    #[must_use]
    pub fn text(&self) -> String {
        let mut s = String::new();
        if !self.keys {
            s.push_str("keys = 0\r\n");
        }
        for r in &self.rows {
            if r.rule {
                s.push_str("-\r\n");
            }
            s.push_str(r.item.id());
            s.push_str("\r\n");
        }
        s
    }

    /// The menu as the file has it now.
    #[must_use]
    pub fn read() -> Self {
        Self::parse(&text())
    }

    /// The rows the bar shows: without the items `here` says no to; a rule over one of those goes to the row that follows.
    #[must_use]
    pub fn shown(&self, here: impl Fn(Item) -> bool) -> Vec<Row> {
        let (mut v, mut rule) = (Vec::<Row>::new(), false);
        for r in &self.rows {
            rule |= r.rule;
            if here(r.item) {
                v.push(Row { item: r.item, rule: std::mem::take(&mut rule) && !v.is_empty() });
            }
        }
        v
    }

    /// The items that are not in the menu.
    #[must_use]
    pub fn out(&self) -> Vec<Item> {
        ALL.into_iter().filter(|i| !self.rows.iter().any(|r| r.item == *i)).collect()
    }

    /// Row `i` leaves the menu; "Bar settings" stays, it is the way back to the editor. A rule over it passes to the next row.
    pub fn remove(&mut self, i: usize) {
        if self.rows.get(i).is_none_or(|r| r.item == BarSettings) {
            return;
        }
        let gone = self.rows.remove(i);
        if let Some(next) = self.rows.get_mut(i) {
            next.rule |= gone.rule;
        }
        self.tidy();
    }

    /// An item comes back, as the last row.
    pub fn put_back(&mut self, item: Item) {
        if !self.rows.iter().any(|r| r.item == item) {
            self.rows.push(Row { item, rule: false });
        }
    }

    /// Row `i` goes before the row that is `to` now (`rows.len()`: to the end), with the rule over it. Where it is then.
    pub fn shift(&mut self, i: usize, to: usize) -> usize {
        if i >= self.rows.len() {
            return i;
        }
        let r = self.rows.remove(i);
        let at = (if to > i { to - 1 } else { to }).min(self.rows.len());
        self.rows.insert(at, r);
        self.tidy();
        at
    }

    /// The rule over row `i` comes or goes.
    pub fn flip_rule(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i) {
            r.rule = !r.rule;
        }
        self.tidy();
    }

    fn tidy(&mut self) {
        if let Some(r) = self.rows.first_mut() {
            r.rule = false;
        }
    }
}

fn file() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join(r"WinRust\bar-menu.txt"))
}

/// The file's text; empty without one, and for one that is no text or too long for ours.
#[must_use]
pub fn text() -> String {
    keys::text_of(file())
}

/// Writes the file whole.
pub fn save(text: &str) -> std::io::Result<()> {
    keys::save_as(file(), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(m: &Menu) -> Vec<Item> {
        m.rows.iter().map(|r| r.item).collect()
    }

    #[test]
    fn a_menu_reads_back_as_it_was_written() {
        let mut m = Menu { rows: Menu::windows10(), keys: false };
        assert_eq!(Menu::parse(&m.text()), m);
        m.put_back(Eject);
        m.flip_rule(m.rows.len() - 1);
        assert_eq!(Menu::parse(&m.text()), m);
        assert_eq!(Menu::parse(""), Menu::default(), "no file");
        assert_eq!(Menu::parse(&Menu::default().text()), Menu::default());
        assert_eq!(ALL.map(Item::id).iter().collect::<std::collections::HashSet<_>>().len(), ALL.len());
    }

    #[test]
    fn a_damaged_or_hostile_file_is_the_default_menu() {
        let whole = "bar-settings\n-\ntask-manager\n";
        assert_eq!(items(&Menu::parse(whole)), [BarSettings, TaskManager]);
        for bad in [
            "task-manager\nclose\n",                                     // no way back to the editor
            "bar-settings\ntask-manager\ntask-manager\n",                // twice
            "bar-settings\nC:\\Users\\me\\evil.exe\n",                   // nothing but our own items
            "bar-settings\ncmd /c calc\n",
            "bar-settings\nkeys = maybe\n",
            "bar-settings\n\0\0\0",
            "BAR-SETTINGS\n",
        ] {
            assert_eq!(Menu::parse(bad), Menu::default(), "{bad:?}");
        }
        assert_eq!(items(&Menu::parse(&format!("\u{feff}-\n\n{whole}-\n-\n"))), [BarSettings, TaskManager], "blank lines and rules with nothing between them do no harm");
        assert!(!Menu::parse("-\nbar-settings\n").rows[0].rule);
    }

    #[test]
    fn bar_settings_never_leaves_the_menu() {
        let mut m = Menu::default();
        for _ in 0..3 {
            (0..m.rows.len()).rev().for_each(|i| m.remove(i));
        }
        assert_eq!(items(&m), [BarSettings]);
        m.remove(7);
        assert_eq!(m.out().len(), ALL.len() - 1);
        assert_eq!(Menu::parse(&m.text()), m);
    }

    #[test]
    fn a_rule_stays_between_the_sections_when_the_row_under_it_goes() {
        let mut m = Menu::default();
        let tm = m.rows.iter().position(|r| r.item == TaskManager).unwrap();
        m.remove(tm);
        assert_eq!(m.rows[tm], Row { item: Terminal, rule: true });
        // on a bar without the terminal and the disk programs the section starts with what is there
        let shown = m.shown(|i| !matches!(i, Terminal | Disk));
        assert!(shown.contains(&Row { item: Cleaner, rule: true }));
        assert_eq!(m.shown(|i| i == CloseBar), [Row { item: CloseBar, rule: false }], "and no rule over the first row");
    }

    #[test]
    fn a_row_moves_to_where_it_is_dropped() {
        let mut m = Menu { rows: grouped(&[&[Cascade, BarSettings, Lock, CloseBar]]), keys: true };
        assert_eq!(m.shift(0, 2), 1, "before Lock");
        assert_eq!(items(&m), [BarSettings, Cascade, Lock, CloseBar]);
        assert_eq!(m.shift(1, 4), 3, "past the last");
        assert_eq!(items(&m), [BarSettings, Lock, CloseBar, Cascade]);
        assert_eq!(m.shift(3, 0), 0);
        m.flip_rule(0);
        assert!(!m.rows[0].rule, "no rule over the first row");
        m.flip_rule(1);
        assert_eq!(m.shift(1, 0), 0);
        assert!(!m.rows[0].rule && !m.rows[1].rule);
    }
}
