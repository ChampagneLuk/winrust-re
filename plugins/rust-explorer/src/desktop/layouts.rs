//! Desktop icon layouts (upstream #876): "Save layout" keeps where the icons stand, "Restore saved layout" puts them back on those
//! cells, and "Undo restore" puts them where they stood before the last restore. The saves are files of their own in
//! `%LOCALAPPDATA%\WinRust\IconLayouts`, apart from the places file (`desktop-icons.txt`) the desktop keeps by itself.
//!
//! ponytail: upstream also keeps a ring of 20 automatic copies of the places file and backs it up before every "arrange"; this is the
//! manual part and the undo. Add the ring when icons are lost to something other than a restore.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::{collections::HashSet, io::{self, Write}, sync::atomic::AtomicUsize, time::{SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

const SAVE: i32 = 90;
const UNDO: i32 = 91;
/// The ids of the saved layouts in the menu: `FIRST` and up.
const FIRST: i32 = 1000;
/// How many saved layouts the menu lists, the newest first.
const LISTED: usize = 20;
const MAX: u64 = 8 * 1024 * 1024;

fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid icon layout")
}

/// A layout's text is the places file's: `x TAB y TAB name` lines, every one whole. The names (by letter case, as the desktop matches
/// them) are told apart; how many icons it has a place for is what is returned.
fn validate(text: &str) -> io::Result<usize> {
    if text.len() as u64 > MAX || !text.ends_with('\n') || text.contains(['\0', '\r']) {
        return Err(bad());
    }
    let mut names = HashSet::new();
    for row in text.lines() {
        let mut f = row.splitn(3, '\t');
        let (x, y, name) = (f.next().and_then(|s| s.parse::<i32>().ok()), f.next().and_then(|s| s.parse::<i32>().ok()), f.next());
        let (Some(x), Some(y), Some(name)) = (x, y, name) else { return Err(bad()) };
        // ponytail: two icons on one cell are not refused (upstream refuses them): the layout puts the second on a free cell
        if name.is_empty() || x.unsigned_abs() > 1_000_000 || y.unsigned_abs() > 1_000_000 || !names.insert(name.to_lowercase()) {
            return Err(bad());
        }
    }
    if names.is_empty() { Err(bad()) } else { Ok(names.len()) }
}

fn unique() -> String {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    format!("{}-{}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id(), SERIAL.fetch_add(1, Relaxed))
}

/// Writes a file whole or not at all: beside it first, then over it.
fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or_else(bad)?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".layout-{}.tmp", unique()));
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let written = f.write_all(data).and_then(|()| f.sync_all());
    drop(f);
    let done = written.and_then(|()| fs::rename(&tmp, path));
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

fn stamp() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: fills a struct of ours.
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// A layout kept: when, the places, and how many icons it holds. The file is a CRC of what follows, the date, then the places, so that a
/// file that was cut short or edited is never taken for a layout.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    date: String,
    data: String,
    count: usize,
}

impl Kept {
    fn new(data: &str) -> io::Result<Self> {
        Ok(Self { date: stamp(), data: data.to_owned(), count: validate(data)? })
    }

    fn encode(&self) -> String {
        let body = format!("{}\n{}", self.date, self.data);
        format!("{:08x}\n{body}", crate::zipx::deflate::crc32(0, body.as_bytes()))
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let (crc, body) = std::str::from_utf8(bytes).map_err(|_| bad())?.split_once('\n').ok_or_else(bad)?;
        if crc != format!("{:08x}", crate::zipx::deflate::crc32(0, body.as_bytes())) {
            return Err(bad());
        }
        let (date, data) = body.split_once('\n').ok_or_else(bad)?;
        if date.len() != 19 || !date.bytes().all(|b| b.is_ascii_digit() || b"- :".contains(&b)) {
            return Err(bad());
        }
        Ok(Self { date: date.to_owned(), data: data.to_owned(), count: validate(data)? })
    }
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::metadata(path) {
        Ok(m) if m.is_file() && m.len() <= MAX + 128 => fs::read(path).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        _ => Err(bad()),
    }
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn local() -> io::Result<Self> {
        let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(bad)?;
        Ok(Self { root: local.join(r"WinRust\IconLayouts") })
    }

    fn undo_file(&self) -> PathBuf {
        self.root.join("undo.layout")
    }

    fn save(&self, data: &str) -> io::Result<()> {
        atomic(&self.root.join(format!("save-{}.layout", unique())), Kept::new(data)?.encode().as_bytes())
    }

    /// The saved layouts, newest first (the ones that cannot be read are not there).
    fn saved(&self) -> io::Result<Vec<Kept>> {
        let mut v = Vec::new();
        if !self.root.try_exists()? {
            return Ok(v);
        }
        for item in fs::read_dir(&self.root)? {
            let item = item?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("save-") && name.ends_with(".layout") && let Ok(Some(raw)) = read(&item.path()) && let Ok(k) = Kept::decode(&raw) {
                v.push(k);
            }
        }
        v.sort_by(|a, b| b.date.cmp(&a.date));
        Ok(v)
    }

    fn undo(&self) -> Option<Kept> {
        read(&self.undo_file()).ok().flatten().and_then(|raw| Kept::decode(&raw).ok())
    }

    /// Keeps where the icons stand now as the layout "Undo restore" goes back to.
    fn remember_for_undo(&self, visible: &str) -> io::Result<()> {
        atomic(&self.undo_file(), Kept::new(visible)?.encode().as_bytes())
    }
}

fn report(h: HWND, e: &io::Error) {
    warn(h, &format!("{}\n{e}", t!("Не удалось сохранить или восстановить расположение значков.", "Could not save or restore the icon layout.")));
}

/// The "Icon layout" rows of the desktop's menu. The saved layouts it lists are the ones it will restore, as they were when it opened:
/// the desktop can refresh while the menu is up.
#[derive(Default)]
pub struct Menu {
    choices: Vec<Kept>,
    undo: Option<Kept>,
}

impl Menu {
    pub unsafe fn append(&mut self, parent: HMENU) {
        let m = CreatePopupMenu();
        menu::item(m, SAVE as usize, "\u{E74E}", t!("Сохранить расположение", "Save layout"), false);
        let saved = Store::local().and_then(|s| {
            self.undo = s.undo();
            s.saved()
        });
        let title = t!("Восстановить сохранённое", "Restore saved layout");
        match saved {
            Ok(list) if !list.is_empty() => {
                let sub = CreatePopupMenu();
                for k in list.into_iter().take(LISTED) {
                    menu::item(sub, FIRST as usize + self.choices.len(), "\u{E8B5}", &format!("{}   ({})", k.date, k.count), false);
                    self.choices.push(k);
                }
                menu::submenu(m, "\u{E8B5}", title, sub);
            }
            Ok(_) => menu::item_off(m, "\u{E8B5}", title),
            Err(_) => menu::item_off(m, "", t!("История недоступна", "History unavailable")),
        }
        let undo = t!("Отменить восстановление", "Undo restore");
        if self.undo.is_some() { menu::item(m, UNDO as usize, "\u{E7A7}", undo, false) } else { menu::item_off(m, "\u{E7A7}", undo) }
        menu::submenu(parent, "\u{E8A9}", t!("Расположение значков", "Icon layout"), m);
    }

    /// Does what the row `id` of the menu says.
    pub fn run(&self, h: HWND, id: i32) {
        let list = ST.with_borrow(|st| st.list);
        // "Arrange automatically" lays the icons out by the sort order, whatever a layout says
        if view().auto {
            return warn(h, t!("Сначала выключите автоматическое упорядочивание значков.", "Turn off arranging icons automatically first."));
        }
        let (visible, _) = desk::snapshot(list);
        if visible.is_empty() {
            return;
        }
        let done = Store::local().and_then(|s| {
            if id == SAVE {
                return s.save(&visible);
            }
            let chosen = if id == UNDO { self.undo.as_ref() } else { self.choices.get((id - FIRST) as usize) }.ok_or_else(bad)?;
            if desk::matching(&chosen.data) == 0 {
                return Err(io::Error::other(t!("Нет совпадающих значков.", "No matching icons on this desktop.")));
            }
            s.remember_for_undo(&visible)?;
            desk::apply_layout(list, &chosen.data);
            Ok(())
        });
        match done {
            Err(e) => report(h, &e),
            Ok(()) if id == SAVE => {
                // SAFETY: a message box of this thread's window.
                unsafe { MessageBoxW(h, w(t!("Расположение значков сохранено.", "Icon layout saved.")).as_ptr(), w("WinRust Explorer").as_ptr(), MB_OK | MB_ICONINFORMATION) };
            }
            Ok(()) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(unsafe_op_in_unsafe_fn)]
use super::*;

    const A: &str = "-200\t300\t\u{3b1}\n0\t0\tB\n";
    const B: &str = "100\t0\tB\n0\t100\t\u{3b1}\n";

    /// A store in a folder of the test's own: a test never touches the real layouts or the real places file.
    fn isolated(test: impl FnOnce(&Store)) {
        let dir = env::temp_dir().join(format!("layout-test-{}", unique()));
        fs::create_dir(&dir).unwrap();
        test(&Store { root: dir.join("local") });
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_whole_unambiguous_layouts_are_taken() {
        assert_eq!(validate(A).unwrap(), 2);
        assert_eq!(validate("1\t2\tname\twith tab\n").unwrap(), 1, "a name may hold a tab");
        for no in ["", "\n", "1\t2\tname", "1\t2\n", "x\t2\tname\n", "1\t2\t\n", "1\t2\tA\n3\t4\ta\n", "1\t2\tA\r\n", "9999999\t2\tA\n", "1\t2\tA\0\n"] {
            assert!(validate(no).is_err(), "{no:?}");
        }
    }

    #[test]
    fn a_kept_layout_round_trips_and_a_damaged_one_is_not_a_layout() {
        let k = Kept::new(A).unwrap();
        assert_eq!(Kept::decode(k.encode().as_bytes()).unwrap(), k);
        assert_eq!(k.count, 2);
        let mut cut = k.encode();
        cut.truncate(cut.len() - 4);
        assert!(Kept::decode(cut.as_bytes()).is_err());
        assert!(Kept::decode(k.encode().replace("-200", "-201").as_bytes()).is_err(), "the CRC says it was edited");
        assert!(Kept::decode(b"").is_err());
    }

    #[test]
    fn saves_are_listed_newest_first_and_the_undo_is_kept_apart() {
        isolated(|s| {
            assert!(s.saved().unwrap().is_empty(), "no folder yet is no history, no error");
            assert!(s.undo().is_none());
            s.save(A).unwrap();
            // a file that is no layout in the folder is left out
            fs::write(s.root.join("save-garbage.layout"), "nonsense").unwrap();
            // the date is to the second: a later save is newer once the clock has moved
            let mut older = Kept::new(B).unwrap();
            older.date = "2000-01-01 00:00:00".into();
            atomic(&s.root.join("save-old.layout"), older.encode().as_bytes()).unwrap();
            let list = s.saved().unwrap();
            assert_eq!(list.iter().map(|k| k.data.as_str()).collect::<Vec<_>>(), [A, B]);
            s.remember_for_undo(B).unwrap();
            assert_eq!(s.undo().unwrap().data, B);
            assert_eq!(s.saved().unwrap().len(), 2, "the undo is no saved layout");
            assert!(s.save("not a layout").is_err());
        });
    }
}
