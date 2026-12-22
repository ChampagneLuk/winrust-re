//! The key combinations of WinRust's actions, and the ones the person chose instead: `%APPDATA%\WinRust\shortcuts.txt`, a line an
//! action (`term = Ctrl+Alt+M`, `clip = none`, `#` comments), only for what differs from the default. The Shortcuts page of Settings
//! writes it; the bar's keyboard hook, reshell and rs-shell go by it.
//!
//! The file is the user's own and may hold anything, while the bar that reads it often runs elevated: a line can only move one of
//! [`ACTIONS`] to a combination that may be moved to ([`refuse`]). Whatever else it says is as if the line were not there, so a broken
//! file is the defaults, and Win, Alt+Tab and Ctrl+Shift+Esc always do what they do.
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::GENERIC_WRITE,
    Storage::FileSystem::{DELETE, FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle},
};

/// A combination: a virtual key with these or-ed in (the bits of the bar's capture key, topbar's `shotcfg`).
pub const CTRL: u32 = 0x100;
pub const SHIFT: u32 = 0x200;
pub const ALT: u32 = 0x400;
pub const WIN: u32 = 0x800;
/// Not a combination: the action has no key.
pub const NONE: u32 = u32::MAX;
/// Not said in the file: the default.
const UNSET: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Start,
    Search,
    AltTab,
    TaskView,
    Desktop,
    Minimize,
    Solo,
    SnapLeft,
    SnapRight,
    NextDisplay,
    Tile,
    Centre,
    Clipboard,
    Emoji,
    Quick,
    Run,
    Shot,
    Screen,
    Record,
    Files,
    TaskManager,
    Terminal,
    Disk,
    Settings,
}

pub struct Action {
    pub act: Act,
    /// Its name in the file.
    pub id: &'static str,
    /// The default combination; 0: it has none.
    pub key: u32,
    /// Another combination that does the same as long as the default stands.
    pub also: u32,
    /// Its default is Explorer's own while Explorer's taskbar runs.
    pub explorers: bool,
}

const fn a(act: Act, id: &'static str, key: u32, also: u32, explorers: bool) -> Action {
    Action { act, id, key, also, explorers }
}

/// Every action, in the order of the page (and of [`Act`]).
pub const ACTIONS: [Action; 24] = [
    a(Act::Start, "start", 0x5B, 0, false),
    a(Act::Search, "search", ALT | 0x20, 0, false),
    a(Act::AltTab, "alttab", ALT | 0x09, 0, false),
    a(Act::TaskView, "taskview", WIN | 0x09, 0, true),
    a(Act::Desktop, "desk", WIN | 0x44, 0, false),
    a(Act::Minimize, "min", WIN | 0x4D, 0, true),
    a(Act::Solo, "solo", WIN | 0x24, 0, true),
    a(Act::SnapLeft, "tile-left", WIN | 0x25, 0, true),
    a(Act::SnapRight, "tile-right", WIN | 0x27, 0, true),
    a(Act::NextDisplay, "next-display", WIN | SHIFT | 0x27, 0, true),
    a(Act::Tile, "tile", CTRL | ALT | 0x57, 0, false),
    a(Act::Centre, "notifications", WIN | 0x4E, 0, true),
    a(Act::Clipboard, "clip", WIN | 0x56, 0, true),
    a(Act::Emoji, "emoji", WIN | 0xBE, WIN | 0xBA, true),
    a(Act::Quick, "system-menu", WIN | 0x58, 0, false),
    a(Act::Run, "run", WIN | 0x52, 0, false),
    a(Act::Shot, "shot", WIN | SHIFT | 0x53, 0, false),
    a(Act::Screen, "screen", 0x2C, 0, false),
    a(Act::Record, "record", WIN | SHIFT | 0x52, 0, false),
    a(Act::Files, "files", WIN | 0x45, 0, false),
    a(Act::TaskManager, "taskmgr", CTRL | SHIFT | 0x1B, 0, false),
    a(Act::Terminal, "term", WIN | 0x54, CTRL | ALT | 0x54, false),
    a(Act::Disk, "disk", 0, 0, false),
    a(Act::Settings, "settings", WIN | 0x49, 0, false),
];

impl Act {
    #[must_use]
    pub fn action(self) -> &'static Action {
        const ALL: &[Action; 24] = &ACTIONS;
        &ALL[self as usize]
    }

    /// Its key is not the person's to change.
    #[must_use]
    pub const fn fixed(self) -> bool {
        matches!(self, Act::Start | Act::AltTab)
    }

    /// Ctrl+Shift+Esc is the way out of a PC that hangs, and Windows' own: the task manager may get another key, never none.
    #[must_use]
    pub const fn can_be_off(self) -> bool {
        !self.fixed() && !matches!(self, Act::TaskManager)
    }
}

/// The line of the file (not an action's) that says what Win+I opens: `win-i = windows` or `winrust`.
pub const WIN_I: &str = "win-i";

// ---------- a combination in words ----------

/// Keys with a name: how the file writes them, and the cap on the page where that is another.
const NAMES: [(u32, &str, &str); 46] = [
    (0x08, "Backspace", ""),
    (0x09, "Tab", ""),
    (0x0D, "Enter", ""),
    (0x13, "Pause", ""),
    (0x1B, "Esc", ""),
    (0x20, "Space", ""),
    (0x21, "PgUp", ""),
    (0x22, "PgDn", ""),
    (0x23, "End", ""),
    (0x24, "Home", ""),
    (0x25, "Left", "\u{2190}"),
    (0x26, "Up", "\u{2191}"),
    (0x27, "Right", "\u{2192}"),
    (0x28, "Down", "\u{2193}"),
    (0x2C, "PrtScn", ""),
    (0x2D, "Insert", ""),
    (0x2E, "Delete", ""),
    (0x5B, "Win", ""),
    (0x60, "Num0", "Num 0"),
    (0x61, "Num1", "Num 1"),
    (0x62, "Num2", "Num 2"),
    (0x63, "Num3", "Num 3"),
    (0x64, "Num4", "Num 4"),
    (0x65, "Num5", "Num 5"),
    (0x66, "Num6", "Num 6"),
    (0x67, "Num7", "Num 7"),
    (0x68, "Num8", "Num 8"),
    (0x69, "Num9", "Num 9"),
    (0x6A, "NumMultiply", "Num *"),
    (0x6B, "NumAdd", "Num +"),
    (0x6D, "NumSubtract", "Num -"),
    (0x6E, "NumDecimal", "Num ."),
    (0x6F, "NumDivide", "Num /"),
    (0x91, "ScrollLock", ""),
    (0xBA, ";", ""),
    (0xBB, "=", ""),
    (0xBC, ",", ""),
    (0xBD, "-", ""),
    (0xBE, ".", ""),
    (0xBF, "/", ""),
    (0xC0, "`", ""),
    (0xDB, "[", ""),
    (0xDC, "\\", ""),
    (0xDD, "]", ""),
    (0xDE, "'", ""),
    (0xE2, "<", ""),
];

const MODS: [(u32, &str); 4] = [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];

/// The key itself, as the file writes it (`cap`: as the page shows it); None for one that has no name here.
fn key_name(vk: u32, cap: bool) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some(char::from(vk as u8).to_string()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => NAMES.iter().find(|n| n.0 == vk).map(|n| if cap && !n.2.is_empty() { n.2 } else { n.1 }.to_string()),
    }
}

/// The caps of a combination: Win, Ctrl, Alt, Shift, then the key. Empty for no combination.
#[must_use]
pub fn caps(combo: u32) -> Vec<String> {
    if combo == 0 || combo == NONE {
        return Vec::new();
    }
    let mut v: Vec<String> = MODS.iter().filter(|m| combo & m.0 != 0).map(|m| m.1.to_string()).collect();
    v.extend(key_name(combo & 0xFF, true));
    v
}

/// `Win + Shift + S`.
#[must_use]
pub fn shown(combo: u32) -> String {
    caps(combo).join(" + ")
}

/// As the file writes it (`Win+Shift+S`, `none`).
#[must_use]
pub fn written(combo: u32) -> String {
    if combo == NONE {
        return "none".into();
    }
    let mut v: Vec<String> = MODS.iter().filter(|m| combo & m.0 != 0).map(|m| m.1.to_string()).collect();
    v.extend(key_name(combo & 0xFF, false));
    v.join("+")
}

/// The combination a line of the file names. None when it is not one.
fn read_combo(s: &str) -> Option<u32> {
    let mut combo = 0;
    let mut parts = s.split('+').map(str::trim).peekable();
    while let Some(p) = parts.next() {
        if parts.peek().is_some() {
            combo |= MODS.iter().find(|m| m.1.eq_ignore_ascii_case(p))?.0;
        } else {
            combo |= (0x08..0xE3).find(|&vk| key_name(vk, false).is_some_and(|n| n.eq_ignore_ascii_case(p)))?;
        }
    }
    Some(combo)
}

// ---------- what may be chosen ----------

/// Why a combination is not one to choose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum No {
    /// It types: it needs Ctrl, Alt, Shift or Win.
    Bare,
    /// Shift alone types too (Shift+A is "A").
    ShiftTypes,
    /// Win+L.
    Lock,
    /// Ctrl+Alt+Delete.
    SecurityScreen,
    /// Alt+Tab.
    Switcher,
    /// Alt+F4.
    Closes,
    /// Win+Space.
    Language,
    /// Win+1..9.
    BarApps,
    /// Win+Ctrl+arrows, D, F4, 1..3.
    Desktops,
    /// A volume or media key.
    Media,
    /// Ctrl+Shift+Esc for anything but the task manager.
    WayOut,
    /// A key this file has no name for.
    Unknown,
}

/// Whether `combo` may be chosen for `act`, and why not.
#[must_use]
pub fn refuse(act: Act, combo: u32) -> Option<No> {
    let (vk, mods) = (combo & 0xFF, combo & !0xFF);
    if (0xA6..=0xB7).contains(&vk) {
        return Some(No::Media);
    }
    if key_name(vk, false).is_none() || vk == 0x5B || mods & !(CTRL | ALT | SHIFT | WIN) != 0 {
        return Some(No::Unknown);
    }
    let silent = matches!(vk, 0x2C | 0x13 | 0x91 | 0x70..=0x87); // PrtScn, Pause, Scroll Lock, F1-F24 type nothing
    if mods & !SHIFT == 0 && !silent {
        return Some(if mods == 0 { No::Bare } else { No::ShiftTypes });
    }
    match (mods, vk) {
        (WIN, 0x4C) => Some(No::Lock),
        (m, 0x2E) if m & (CTRL | ALT) == CTRL | ALT => Some(No::SecurityScreen),
        (m, 0x09) if m & !SHIFT == ALT => Some(No::Switcher),
        (ALT, 0x73) => Some(No::Closes),
        (m, 0x20) if m & !SHIFT == WIN => Some(No::Language),
        (WIN, 0x31..=0x39) => Some(No::BarApps),
        (m, 0x25 | 0x27) if m & !SHIFT == WIN | CTRL => Some(No::Desktops),
        (m, 0x44 | 0x73 | 0x31..=0x33) if m == WIN | CTRL => Some(No::Desktops),
        (m, 0x1B) if m == CTRL | SHIFT && act != Act::TaskManager => Some(No::WayOut),
        _ => None,
    }
}

// ---------- the file ----------

/// What the file says, action by action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keys {
    set: [u32; ACTIONS.len()],
    /// What Win+I opens, when the page has said it: Windows' Settings or ours.
    pub win_i_windows: Option<bool>,
}

/// What a key press is to these keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// The person's own key of this action (or the default of one that nothing else handles).
    Run(Act),
    /// The default of an action that has another key now, or none: the press belongs to whoever else wants it.
    Free,
    /// Nothing of ours to decide: the defaults do as they do.
    Default,
}

impl Default for Keys {
    fn default() -> Self {
        Keys::DEFAULT
    }
}

impl Keys {
    pub const DEFAULT: Keys = Keys { set: [UNSET; ACTIONS.len()], win_i_windows: None };

    /// The keys the text says; a line that says nothing we know leaves its action's default.
    #[must_use]
    pub fn parse(text: &str) -> Keys {
        let mut k = Keys::DEFAULT;
        for (id, v) in text.lines().filter_map(line) {
            if id == WIN_I {
                k.win_i_windows = match v {
                    "windows" => Some(true),
                    "winrust" => Some(false),
                    _ => None,
                };
            } else if let Some(a) = ACTIONS.iter().find(|a| a.id == id && !a.act.fixed()) {
                let combo = if v.eq_ignore_ascii_case("none") { a.act.can_be_off().then_some(NONE) } else { read_combo(v).filter(|&c| refuse(a.act, c).is_none()) };
                k.set[a.act as usize] = combo.unwrap_or(UNSET);
            }
        }
        k
    }

    /// The keys as the file has them now; the defaults without one, or with one that is no text of ours.
    #[must_use]
    pub fn read() -> Keys {
        Keys::parse(&text())
    }

    /// The same keys with `combo` for `act` where the file says nothing about it.
    #[must_use]
    pub fn or(mut self, act: Act, combo: u32) -> Keys {
        if self.set[act as usize] == UNSET {
            self.set[act as usize] = combo;
        }
        self
    }

    /// The same keys with nothing said about `act`.
    #[must_use]
    pub fn without(mut self, act: Act) -> Keys {
        self.set[act as usize] = UNSET;
        self
    }

    /// What the file says about `act`: a combination, [`NONE`], or nothing.
    #[must_use]
    pub fn said(&self, act: Act) -> Option<u32> {
        Some(self.set[act as usize]).filter(|&c| c != UNSET)
    }

    /// The combination of `act` now ([`NONE`]: it has none).
    #[must_use]
    pub fn of(&self, act: Act) -> u32 {
        self.said(act).unwrap_or(match act.action().key {
            0 => NONE,
            k => k,
        })
    }

    /// `act` does not have its default.
    #[must_use]
    pub fn moved(&self, act: Act) -> bool {
        self.said(act).is_some_and(|c| c != act.action().key)
    }

    /// What the press of `vk` with `mods` is. `explorer`: Explorer's taskbar runs.
    #[must_use]
    pub fn hit(&self, vk: u32, mods: u32, explorer: bool) -> Hit {
        let combo = vk | mods;
        if let Some(a) = ACTIONS.iter().find(|a| self.moved(a.act) && self.set[a.act as usize] == combo) {
            return Hit::Run(a.act);
        }
        match ACTIONS.iter().find(|a| combo == a.key || (a.also != 0 && combo == a.also)) {
            Some(a) if self.moved(a.act) => Hit::Free,
            // the bar had no key for these three before the page came
            Some(a) if combo == a.key && (a.act == Act::Terminal || (!explorer && matches!(a.act, Act::TaskView | Act::Centre))) => Hit::Run(a.act),
            _ => Hit::Default,
        }
    }

    /// The press is not for the code that handles the defaults: the person gave the combination to another action, or took it away.
    #[must_use]
    pub fn not_default(&self, vk: u32, mods: u32) -> bool {
        match self.hit(vk, mods, true) {
            Hit::Run(a) => self.moved(a),
            Hit::Free => true,
            Hit::Default => false,
        }
    }

    /// The action other than `act` that has `combo`, a default's second key included: a combination has one owner.
    #[must_use]
    pub fn owner(&self, act: Act, combo: u32) -> Option<Act> {
        if combo == NONE {
            return None;
        }
        ACTIONS.iter().find(|a| a.act != act && (self.of(a.act) == combo || (a.also == combo && !self.moved(a.act)))).map(|a| a.act)
    }
}

/// `id = value` of a line that says something.
fn line(l: &str) -> Option<(&str, &str)> {
    let l = l.trim_start_matches('\u{feff}').trim();
    let (id, v) = l.split_once('=').filter(|_| !l.starts_with('#'))?;
    Some((id.trim(), v.trim()))
}

/// The text with `id = value` in place of what it said about `id`; None takes the line away. Every other line stays.
#[must_use]
pub fn with(text: &str, id: &str, value: Option<&str>) -> String {
    let mut out: String = text.lines().filter(|l| line(l).is_none_or(|(k, _)| k != id)).map(|l| format!("{l}\r\n")).collect();
    if let Some(v) = value {
        out += &format!("{id} = {v}\r\n");
    }
    out
}

/// The text without anything the page can set (its comments stay).
#[must_use]
pub fn without_keys(text: &str) -> String {
    text.lines().filter(|l| line(l).is_none_or(|(k, _)| !ACTIONS.iter().any(|a| a.id == k))).map(|l| format!("{l}\r\n")).collect()
}

/// Where the file is under %APPDATA%.
const FILE: &str = r"WinRust\shortcuts.txt";

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(FILE))
}

/// A file of ours is a few lines: more is not ours, and is not read into an elevated program.
const MOST: u64 = 16 * 1024;

fn read_text(r: impl Read) -> String {
    let mut b = Vec::new();
    match r.take(MOST + 1).read_to_end(&mut b) {
        Ok(n) if n as u64 <= MOST => String::from_utf8(b).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The file's text; empty without one, and for one that is no text or too long.
#[must_use]
pub fn text() -> String {
    text_of(file())
}

/// The text of a file of ours in the user's own folder (`%APPDATA%\WinRust`); empty as [`text`] says.
pub(crate) fn text_of(file: Option<PathBuf>) -> String {
    file.and_then(|f| crate::trust::plain(&f, OpenOptions::new().read(true)).ok()).map_or_else(String::new, read_text)
}

/// Writes the file whole. The bar does it too, elevated, in a folder of the user's: a link there is not followed.
pub fn save(text: &str) -> io::Result<()> {
    save_as(file(), &parsed(text))
}

/// Only what the parser reads goes back: comments, empty lines and the lines of the names it knows.
fn parsed(text: &str) -> String {
    let known = |l: &&str| {
        let t = l.trim_start_matches('\u{feff}').trim();
        t.is_empty() || t.starts_with('#') || line(l).is_some_and(|(k, _)| k == WIN_I || ACTIONS.iter().any(|a| a.id == k))
    };
    text.lines().filter(known).map(|l| format!("{l}\r\n")).collect()
}

/// [`save`] for another file of the same folder.
pub(crate) fn save_as(file: Option<PathBuf>, text: &str) -> io::Result<()> {
    let path = file.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no APPDATA"))?;
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    let (mut f, made) = match crate::trust::plain(&path, OpenOptions::new().write(true)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (OpenOptions::new().write(true).access_mode(GENERIC_WRITE | DELETE).create_new(true).open(&path)?, true),
        r => (r?, false),
    };
    // a junction in place of WinRust leads the write wherever it likes: nothing is written there, and what was just made goes again
    let appdata = path.parent().and_then(Path::parent);
    if !appdata.is_some_and(|a| path.strip_prefix(a).is_ok_and(|rest| crate::trust::lands_at(&f, a, rest))) {
        if made {
            let gone = FILE_DISPOSITION_INFO { DeleteFile: true };
            // SAFETY: a struct of the size given, on a handle opened with DELETE.
            unsafe { SetFileInformationByHandle(f.as_raw_handle() as _, FileDispositionInfo, (&raw const gone).cast(), size_of::<FILE_DISPOSITION_INFO>() as u32) };
        }
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    f.set_len(0)?;
    f.write_all(text.as_bytes())
}

/// The bar's own settings changed the same thing (its switch of Alt+Space, its capture key, its choice for Win+I): what the page
/// said about it no longer counts.
pub fn forget(id: &str) {
    let t = text();
    if t.lines().any(|l| line(l).is_some_and(|(k, _)| k == id)) {
        let _ = save(&with(&t, id, None));
        refresh();
    }
}

/// Win+I opens Windows' own Settings (the page's choice, else the bar's switch).
#[must_use]
pub fn win_i_windows() -> bool {
    Keys::read().win_i_windows.unwrap_or_else(|| crate::style::WIN_I_WINDOWS.get())
}

/// A program that takes PrtScn for itself: while one runs, the bar leaves that key to it.
#[must_use]
pub fn takes_prtscn(exe: &str) -> bool {
    ["ShareX.exe", "Greenshot.exe", "Snipaste.exe", "PicPick.exe"].iter().any(|t| exe.eq_ignore_ascii_case(t))
}

// ---------- for a keyboard hook, which must not read a file ----------

static NOW: [AtomicU32; ACTIONS.len()] = [const { AtomicU32::new(UNSET) }; ACTIONS.len()];
static WIN_I_NOW: AtomicU8 = AtomicU8::new(0);
static STAMP: AtomicU64 = AtomicU64::new(u64::MAX);

/// Looks whether the file changed and reads it then; true when the keys are others now. From a timer, not from the hook.
pub fn refresh() -> bool {
    let stamp = file().and_then(|f| f.metadata().ok()).map_or(0, |m| {
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(1, |d| d.as_nanos() as u64);
        t.rotate_left(7) ^ m.len()
    });
    if STAMP.swap(stamp, Relaxed) == stamp {
        return false;
    }
    let (k, before) = (Keys::read(), now());
    for (n, s) in NOW.iter().zip(k.set) {
        n.store(s, Relaxed);
    }
    WIN_I_NOW.store(match k.win_i_windows { None => 0, Some(false) => 1, Some(true) => 2 }, Relaxed);
    k != before
}

/// The keys as [`refresh`] read them last.
#[must_use]
pub fn now() -> Keys {
    Keys { set: std::array::from_fn(|i| NOW[i].load(Relaxed)), win_i_windows: [None, Some(false), Some(true)][usize::from(WIN_I_NOW.load(Relaxed)).min(2)] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_the_order_of_the_enum_and_its_defaults_may_be_chosen() {
        for (i, x) in ACTIONS.iter().enumerate() {
            assert_eq!(x.act as usize, i, "{}", x.id);
            assert!(x.id != WIN_I && ACTIONS.iter().filter(|y| y.id == x.id).count() == 1);
            for k in [x.key, x.also].into_iter().filter(|&k| k != 0 && !x.act.fixed()) {
                assert_eq!(refuse(x.act, k), None, "{}", x.id);
                assert_eq!(read_combo(&written(k)), Some(k), "{}", written(k));
                assert_eq!(ACTIONS.iter().filter(|y| y.key == k || y.also == k).count(), 1, "{} has one owner", written(k));
            }
        }
    }

    #[test]
    fn a_combination_reads_back_and_shows_its_caps() {
        assert_eq!(shown(WIN | SHIFT | 0x27), "Win + Shift + \u{2192}");
        assert_eq!(written(CTRL | ALT | 0x6B), "Ctrl+Alt+NumAdd");
        assert_eq!(shown(CTRL | ALT | 0x6B), "Ctrl + Alt + Num +");
        for k in [WIN | 0xBB, CTRL | 0xDC, ALT | 0x70, 0x87, WIN | CTRL | ALT | SHIFT | 0x5A, CTRL | 0x60] {
            assert_eq!(read_combo(&written(k)), Some(k));
        }
        assert_eq!(read_combo(" ctrl + ALT + t "), Some(CTRL | ALT | 0x54), "typed by hand");
        assert_eq!((read_combo(""), read_combo("Ctrl+"), read_combo("Hyper+T"), read_combo("Ctrl+Fn")), (None, None, None, None));
        assert!(caps(NONE).is_empty() && caps(0).is_empty() && shown(NONE).is_empty());
    }

    #[test]
    fn what_windows_needs_and_what_types_cannot_be_chosen() {
        let no = |s: &str| refuse(Act::Desktop, read_combo(s).unwrap());
        assert_eq!((no("A"), no("Esc"), no("Shift+A"), no("Shift+Space")), (Some(No::Bare), Some(No::Bare), Some(No::ShiftTypes), Some(No::ShiftTypes)));
        assert_eq!((no("Win+L"), no("Ctrl+Alt+Delete"), no("Alt+Tab"), no("Alt+Shift+Tab"), no("Alt+F4")), (Some(No::Lock), Some(No::SecurityScreen), Some(No::Switcher), Some(No::Switcher), Some(No::Closes)));
        assert_eq!((no("Win+Space"), no("Win+Shift+Space"), no("Win+1"), no("Win+9")), (Some(No::Language), Some(No::Language), Some(No::BarApps), Some(No::BarApps)));
        for s in ["Win+Ctrl+Left", "Win+Ctrl+Shift+Right", "Win+Ctrl+D", "Win+Ctrl+F4", "Win+Ctrl+2"] {
            assert_eq!(no(s), Some(No::Desktops), "{s}");
        }
        assert_eq!(refuse(Act::Desktop, 0xAF), Some(No::Media));
        assert_eq!(refuse(Act::Desktop, 0xE5), Some(No::Unknown));
        assert_eq!(refuse(Act::Desktop, WIN | 0x5B), Some(No::Unknown));
        assert_eq!((no("Ctrl+Shift+Esc"), refuse(Act::TaskManager, CTRL | SHIFT | 0x1B)), (Some(No::WayOut), None));
        for s in ["F5", "PrtScn", "Shift+F3", "Win+Shift+1", "Ctrl+Alt+T", "Win+Ctrl+Up", "Win+0"] {
            assert_eq!(no(s), None, "{s}");
        }
    }

    #[test]
    fn a_broken_or_hostile_file_is_the_defaults() {
        for t in ["", "\0\0\0", "term", "= Ctrl+T", "term =", "term = A", "term = Shift+Q", "term = Win+L", "term = rm -rf", "nonsense = Ctrl+T", "# term = none", "start = none", "start = Ctrl+S", "alttab = none", "taskmgr = none", "disk = Ctrl+Shift+Esc", "desk = Ctrl+Alt+Delete", "win-i = C:\\evil.exe"] {
            assert_eq!(Keys::parse(t), Keys::DEFAULT, "{t:?}");
        }
        // one bad line does not take the good ones with it
        let k = Keys::parse("term = Win+L\r\nclip = Ctrl+Alt+V\r\n");
        assert_eq!((k.of(Act::Terminal), k.of(Act::Clipboard)), (WIN | 0x54, CTRL | ALT | 0x56));
        // no text, or more than a file of ours ever holds
        assert_eq!(read_text(&[0xFF, 0xFE, 0x41][..]), "");
        assert_eq!(read_text("term = none\n".repeat(5000).as_bytes()), "");
        assert_eq!(read_text(&b"term = none"[..]), "term = none");
    }

    #[test]
    fn whatever_the_file_says_the_ways_out_stay() {
        // every action on every key a file could try for the ways out
        let hostile: String = ACTIONS.iter().map(|x| format!("{} = Ctrl+Shift+Esc\n{} = Alt+Tab\n{} = Ctrl+Alt+Delete\n", x.id, x.id, x.id)).collect();
        for t in [hostile, ACTIONS.iter().map(|x| format!("{} = none\n", x.id)).collect()] {
            let k = Keys::parse(&t);
            for combo in [CTRL | SHIFT | 0x1B, ALT | 0x09, CTRL | ALT | 0x2E, WIN | 0x4C] {
                assert_eq!(k.hit(combo & 0xFF, combo & !0xFF, false), Hit::Default, "{}", written(combo));
            }
            assert_eq!(k.of(Act::Start), 0x5B);
            assert_eq!(k.hit(0x41, 0, false), Hit::Default, "letters type");
        }
    }

    #[test]
    fn a_moved_action_answers_its_new_key_and_lets_the_old_one_go() {
        let k = Keys::parse("clip = Ctrl+Alt+V\nterm = none\ndisk = Win+X\n");
        assert_eq!(k.hit(0x56, CTRL | ALT, true), Hit::Run(Act::Clipboard), "one's own key works under Explorer too");
        assert_eq!(k.hit(0x56, WIN, false), Hit::Free);
        assert_eq!((k.hit(0x54, WIN, false), k.hit(0x54, CTRL | ALT, false)), (Hit::Free, Hit::Free), "the second key of the default goes with it");
        assert_eq!(k.hit(0x58, WIN, false), Hit::Run(Act::Disk), "one's own choice is before a default");
        assert_eq!(k.hit(0x44, WIN, false), Hit::Default);
        assert!(k.not_default(0x58, WIN) && k.not_default(0x54, WIN) && !k.not_default(0x44, WIN) && !k.not_default(0x41, 0));
        let d = Keys::DEFAULT;
        assert_eq!((d.hit(0x54, WIN, true), d.hit(0x09, WIN, true), d.hit(0x09, WIN, false)), (Hit::Run(Act::Terminal), Hit::Default, Hit::Run(Act::TaskView)));
        assert!(!d.not_default(0x54, WIN), "Win+T is a default");
        // said, but the same as the default: nothing moves
        let same = Keys::parse("search = Alt+Space");
        assert_eq!((same.moved(Act::Search), same.said(Act::Search), same.hit(0x20, ALT, false)), (false, Some(ALT | 0x20), Hit::Default));
    }

    #[test]
    fn a_combination_has_one_owner() {
        let k = Keys::parse("disk = Win+E\nfiles = Win+F\n");
        assert_eq!(k.owner(Act::Files, WIN | 0x45), Some(Act::Disk));
        assert_eq!(k.owner(Act::Disk, WIN | 0x45), None);
        assert_eq!(k.owner(Act::Disk, CTRL | ALT | 0x54), Some(Act::Terminal), "the second key of the terminal");
        assert_eq!(Keys::parse("term = none").owner(Act::Disk, CTRL | ALT | 0x54), None);
        assert_eq!(Keys::DEFAULT.owner(Act::Disk, NONE), None, "no key is nobody's");
    }

    // only on folders of a temp folder
    #[test]
    fn a_junction_in_the_folder_does_not_lead_the_write_elsewhere() {
        let d = std::env::temp_dir().join(format!("winrust-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (appdata, elsewhere) = (d.join("appdata"), d.join("elsewhere"));
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_eq!(parsed("# mine\r\n@echo off\r\nterm = none\r\n\r\nfoo = bar\r\n"), "# mine\r\nterm = none\r\n\r\n");
        let save = |text: &str| save_as(Some(appdata.join(FILE)), text);
        save("term = none\r\n").unwrap(); // a plain folder is written
        assert_eq!(std::fs::read_to_string(appdata.join(FILE)).unwrap(), "term = none\r\n");
        std::fs::remove_dir_all(appdata.join("WinRust")).unwrap();
        let link = appdata.join("WinRust");
        let o = crate::system::tool("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&elsewhere).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let target = elsewhere.join("shortcuts.txt");
        assert_eq!(save("term = none\r\n").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert!(!target.exists(), "no file is left where the junction led");
        std::fs::write(&target, "theirs").unwrap();
        assert!(save("term = none\r\n").is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "theirs");
        std::fs::remove_dir(&link).unwrap(); // the junction first: nothing below is reached through it
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_line_is_replaced_and_the_rest_of_the_file_stays() {
        let t = "# mine\r\nterm = none\r\nclip = Ctrl+Alt+V\r\n";
        assert_eq!(with(t, "term", Some("Ctrl+Alt+M")), "# mine\r\nclip = Ctrl+Alt+V\r\nterm = Ctrl+Alt+M\r\n");
        assert_eq!(with(t, "term", None), "# mine\r\nclip = Ctrl+Alt+V\r\n");
        assert_eq!(without_keys(&with(t, WIN_I, Some("windows"))), "# mine\r\nwin-i = windows\r\n");
        assert_eq!(Keys::parse("win-i = windows").win_i_windows, Some(true));
    }
}
