//! The search box (the magnifier on the bar), as in the Obsidian mockup: 640 wide, 150 down from the top of the screen over a
//! dimmed screen, a big field, and under it what the query finds in groups: apps, commands, files and Windows settings (what was
//! opened last while the field is empty). Arrows pick, Enter opens, Ctrl+Shift+Enter opens as administrator, Esc clears and then
//! closes. It comes in with `srBoxIn` over `srIn`'s scrim and goes with `srOut`.
//!
//! Apps come from the same engine as the Start menu (`crate::apps`), files from the rust-search service when it runs, commands
//! and settings are the machine's own tools and Settings pages.

use std::sync::Mutex;

use winrust_common::{search::say, style::pal};

use super::anim::{EASE, POP};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::panel::{Along, Button, Content, Cx, Dir, Entry, Exit, Frame, Id, Look, Mods, Origin, Place, Pose, Scrim, Shadow};
use crate::apps::{self, App};

const W: f32 = 640.0;
const PAD: f32 = 8.0;
const TOP: f32 = 150.0;
const HEAD: f32 = 56.0;
const ROW: f32 = 48.0;
/// A group's caption: padding 8 and 4 around a 12 px line.
const CAPTION: f32 = 26.5;
/// The rule under the field with its margins (4 above, 8 below).
const RULE: f32 = 13.0;
/// The key hints at the bottom: 8 above, a 1 px rule and 40.
const FOOT: f32 = 49.0;
/// How many rows of each kind the mockup lists.
const PER_GROUP: usize = 3;
/// How many files are looked up on the disk at a time: what the first answer keeps, and what the long list grows by.
const PAGE: usize = 24;
/// The long list of files under the field: its caption with the way back (4 above, 40 high), and where its rows begin.
const BACK_ROW: f32 = PAD + HEAD + 4.0;
const LIST_TOP: f32 = BACK_ROW + 40.0;
/// The line under the last row: loading, the end.
const LIST_FOOT: f32 = 40.0;
/// The most rows the long list shows at once; a low screen has fewer, so that the box ends above a bar at the bottom.
const LIST_ROWS: usize = 9;
const BAR: f32 = 54.0;

const INK: Rgba = Rgba::css(236, 238, 244, 1.0);
const MUTED: Rgba = Rgba::css(163, 169, 184, 1.0);
const DIM: Rgba = Rgba::css(138, 144, 162, 1.0);
const PLACEHOLDER: Rgba = Rgba::css(117, 117, 117, 1.0);

const TERMINAL: &str = "M4 5h16v14H4zM7.5 10l3 2.5-3 2.5M13 15h4";
const FILE: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5";
const BACKWARD: &str = "M15 6l-6 6 6 6";
const FORWARD: &str = "M9 6l6 6-6 6";

/// What a row shows on its tile: a line icon, or the shell's picture of a file or app.
#[derive(Clone)]
pub(super) enum Glyph {
    Path(&'static str),
    Shell(String),
    App(Vec<u16>),
}

/// What a row does.
#[derive(Clone)]
pub(super) enum Run {
    App(App),
    /// A command as typed or listed (`control`, `%appdata%`).
    Cmd(String),
    Open(String),
    Uri(&'static str),
    NightLight,
    Bluetooth,
    /// "Show all": the long list of files in place of the groups.
    All,
}

#[derive(Clone)]
pub(super) struct Row {
    pub(super) name: String,
    pub(super) sub: String,
    pub(super) action: &'static str,
    pub(super) glyph: Glyph,
    pub(super) run: Run,
}

pub(super) struct Group {
    pub(super) title: &'static str,
    pub(super) rows: Vec<Row>,
}

/// A file the service found.
#[derive(Clone)]
struct FileHit {
    path: String,
    dir: bool,
    /// A pinned file whose name the query matches but which is no longer on the disk: a grey row that offers to forget it.
    gone: bool,
}

/// What the file search last answered.
struct Found {
    /// The query it answered (lower case), then `\u{1}`, a state and the number of files, so a list that grew counts as a new
    /// answer. The states: `m` there are more files to load, `l` they are being loaded, `d` that was all, `x` the service did not
    /// answer; of a content search `r` it is reading, `n` only names could be searched, `d` and `x` as above.
    tag: String,
    hits: Vec<FileHit>,
    /// Names the service gave after those, ranked, not looked up on the disk yet.
    rest: Vec<String>,
    /// The drives that have a further page, each with its place.
    more: winrust_common::search::More,
}

impl Found {
    const fn new(tag: String, hits: Vec<FileHit>) -> Self {
        Self { tag, hits, rest: Vec::new(), more: Vec::new() }
    }

    /// The names are in: what is left of them and whether a service `answered` give the state.
    fn settle(&mut self, q: &str, answered: bool) {
        let state = match (self.rest.is_empty() && self.more.is_empty(), answered) {
            (_, false) => 'x',
            (true, _) => 'd',
            _ => 'm',
        };
        self.tag = tag(q, state, self.hits.len());
    }
}

fn tag(q: &str, state: char, n: usize) -> String {
    format!("{q}\u{1}{state}{n}")
}

static FILES: Mutex<Found> = Mutex::new(Found::new(String::new(), Vec::new()));
/// Counts the searches: an answer that comes after something else was typed is dropped (see `publish`).
static FILE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The pinned paths (upstream's `search-pins.txt`), as of the last answer or the last change from the row menu.
static PINS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The files of an answer in the order the box lists them: the service's ranking, pins whose file name holds every word first
/// (upstream's rule), the pins that are gone before them. `meta` says whether a path is there and a folder. The first `keep` of
/// them, and the names after those, not looked up yet.
fn arrange(q: &str, mut paths: Vec<String>, pins: &[String], keep: usize, meta: impl Fn(&str) -> Option<bool>, uses: impl Fn(&str) -> u32) -> (Vec<FileHit>, Vec<String>) {
    use winrust_common::search::{pin_first, sort_paths_by};
    sort_paths_by(&mut paths, q, uses); // among equally good names the ones opened more often lead
    pin_first(&mut paths, q, pins, |p| meta(p).is_some());
    let mut matching = Vec::new();
    pin_first(&mut matching, q, pins, |_| true);
    let mut hits: Vec<FileHit> = matching.into_iter().filter(|p| meta(p).is_none()).map(|path| FileHit { path, dir: false, gone: true }).take(keep).collect();
    let room = keep - hits.len();
    hits.extend(look_up(&mut paths, room, &meta));
    (hits, paths)
}

/// Takes names off the front of `rest` until `n` of them are found on the disk. Every name is a look at the disk, so hundreds of
/// them come a page at a time.
fn look_up(rest: &mut Vec<String>, n: usize, meta: impl Fn(&str) -> Option<bool>) -> Vec<FileHit> {
    let mut names = std::mem::take(rest).into_iter();
    let hits = names
        .by_ref()
        // the shortcuts of the Start menu are the apps above, not files
        .filter(|p| !(p.to_lowercase().ends_with(".lnk") && p.to_lowercase().contains(r"\start menu\")))
        .filter_map(|p| Some(FileHit { dir: meta(&p)?, path: p, gone: false }))
        .take(n)
        .collect();
    *rest = names.collect();
    hits
}

/// Whether a path is there, and a folder.
fn on_disk(p: &str) -> Option<bool> {
    std::fs::metadata(p).ok().map(|m| m.is_dir())
}

/// Puts an answer of search `gen_` in `FILES` and has the panel repainted, unless something else was typed since.
fn publish(gen_: u32, put: impl FnOnce(&mut Found)) {
    let mut f = FILES.lock().unwrap();
    if FILE_GEN.load(std::sync::atomic::Ordering::Relaxed) == gen_ {
        put(&mut f);
        drop(f);
        super::panel::refresh();
    }
}

/// Asks the rust-search service (when it runs) for files, off the UI thread and after a short pause, so typing does not queue
/// a search per letter; the panel repaints when the answer is in.
pub(super) fn ask_files(q: &str) {
    use std::sync::atomic::Ordering::Relaxed;
    let q = q.trim().to_string();
    let gen_ = FILE_GEN.fetch_add(1, Relaxed) + 1;
    stop_text(); // a content search nobody waits for any more
    if q.to_lowercase().starts_with(winrust_common::content::PREFIX) {
        *FILES.lock().unwrap() = Found::new(String::new(), Vec::new());
        if winrust_common::content::parse(&q).is_some() {
            ask_text(q, gen_);
        }
        return;
    }
    if q.chars().count() < 2 {
        *FILES.lock().unwrap() = Found::new(String::new(), Vec::new());
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        if FILE_GEN.load(Relaxed) != gen_ {
            return;
        }
        let pins = winrust_common::search::pins();
        let (paths, more, answered) = winrust_common::search::ask_all_paged(&q);
        let (hits, rest) = arrange(&q, paths, &pins, PAGE, on_disk, winrust_common::usage::count);
        *PINS.lock().unwrap() = pins;
        publish(gen_, |f| {
            *f = Found { tag: String::new(), hits, rest, more };
            f.settle(&q.to_lowercase(), answered);
        });
    });
}

/// Loads the next files of the answer to `q` (lower case), off the UI thread: the names that are left of the pages asked for, then
/// the next page of every drive that has one. They go under the rows that are there, in the service's order. `again`: also after
/// a service that did not answer.
fn load_more(q: &str, again: bool) {
    use {std::sync::atomic::Ordering::Relaxed, winrust_common::search};
    let (mut rest, mut more, shown) = {
        let mut f = FILES.lock().unwrap();
        if !answers(&f.tag, q) || !matches!((state_of(&f.tag), again), (Some('m'), _) | (Some('x'), true)) {
            return;
        }
        f.tag = tag(q, 'l', f.hits.len());
        (std::mem::take(&mut f.rest), f.more.clone(), f.hits.iter().map(|h| h.path.clone()).collect::<Vec<_>>())
    };
    let (q, gen_) = (q.to_string(), FILE_GEN.load(Relaxed));
    std::thread::spawn(move || {
        let (mut hits, mut answered) = (look_up(&mut rest, PAGE, on_disk), true);
        while hits.len() < PAGE && rest.is_empty() && !more.is_empty() && answered && FILE_GEN.load(Relaxed) == gen_ {
            let page;
            (page, more, answered) = search::ask_all_next(&q, &more);
            rest = search::fresh(shown.iter().map(String::as_str).chain(hits.iter().map(|h| h.path.as_str())), page);
            let room = PAGE - hits.len();
            hits.extend(look_up(&mut rest, room, on_disk));
        }
        publish(gen_, |f| {
            f.hits.append(&mut hits);
            (f.rest, f.more) = (rest, more);
            f.settle(&q, answered);
        });
    });
}

/// The content search (`text:phrase *.rs C:\folder`, see `winrust_common::content`) runs as `rs.exe` of the search plugin, never in
/// this process: it reads and parses the user's files, and a parser that panics must not take the bar down (the bar aborts on a
/// panic). Its answer stands in `FILES` too, growing as files are read.
static TEXT_CHILD: Mutex<Option<winrust_common::proc::Started>> = Mutex::new(None);
/// A content search is cut off after this long, with what it has found.
const TEXT_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);

/// Ends the content search that runs, if one does.
fn stop_text() {
    let child = TEXT_CHILD.lock().unwrap().take();
    if let Some(c) = child {
        c.kill();
        c.wait();
    }
}

/// Is `stored` (what `FILES` was last set for) the answer to `q`?
fn answers(stored: &str, q: &str) -> bool {
    stored.strip_prefix(q).is_some_and(|rest| rest.is_empty() || rest.starts_with('\u{1}'))
}

/// The state in a `tag`; None when it has none (the renderer's made-up files).
fn state_of(stored: &str) -> Option<char> {
    stored.split_once('\u{1}').and_then(|(_, tag)| tag.chars().next())
}

/// What the search of `q` (lower case) is doing when the last answer is `stored`: the state of that answer; while there is none yet
/// `r` for a content search and `p` for names. One letter is not asked for at all.
fn status(q: &str, stored: &str) -> char {
    match state_of(stored) {
        _ if !is_text(q) && q.chars().count() < 2 => 'd',
        s if answers(stored, q) => s.unwrap_or('d'),
        _ if is_text(q) => 'r',
        _ => 'p',
    }
}

/// Is `q` (lower case) a search inside files?
fn is_text(q: &str) -> bool {
    q.starts_with(winrust_common::content::PREFIX)
}

fn ask_text(q: String, gen_: u32) {
    use std::{io::BufRead, sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
    std::thread::spawn(move || {
        // reading files is dear: typing on must not start one search per letter
        std::thread::sleep(Duration::from_millis(400));
        if FILE_GEN.load(Relaxed) != gen_ {
            return;
        }
        let key = q.to_lowercase();
        let put = |state: char, hits: &[FileHit]| publish(gen_, |f| *f = Found::new(tag(&key, state, hits.len()), hits.to_vec()));
        let rs = winrust_common::system::program_files().join(r"rs-search\rs.exe");
        if !rs.is_file() {
            return put('x', &[]);
        }
        // never with the bar's own admin rights: it parses files other people made. When the user's token cannot be had, only the
        // names are searched
        let Some((child, out)) = winrust_common::launch::reading(&rs, &[&q]) else {
            let phrase = winrust_common::content::parse(&q).map_or_else(String::new, |x| x.phrase);
            let names = winrust_common::search::ask_all(&phrase).into_iter().take(PAGE).map(|path| FileHit { dir: std::path::Path::new(&path).is_dir(), path, gone: false });
            return put('n', &names.collect::<Vec<_>>());
        };
        *TEXT_CHILD.lock().unwrap() = Some(child);
        put('r', &[]);
        std::thread::spawn(move || {
            std::thread::sleep(TEXT_LIMIT);
            if FILE_GEN.load(Relaxed) == gen_ {
                stop_text(); // what it found so far stays
            }
        });
        let (mut hits, mut shown) = (Vec::<FileHit>::new(), Instant::now());
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if FILE_GEN.load(Relaxed) != gen_ {
                return; // typed on: the new search has killed this one
            }
            if !line.is_empty() && !hits.iter().any(|h| h.path == line) {
                hits.push(FileHit { path: line, dir: false, gone: false });
                if shown.elapsed() >= Duration::from_millis(150) {
                    put('r', &hits);
                    shown = Instant::now();
                }
            }
        }
        if FILE_GEN.load(Relaxed) != gen_ {
            return;
        }
        let child = TEXT_CHILD.lock().unwrap().take();
        let code = child.map(|c| {
            c.wait();
            c.exit_code()
        });
        // exit code 1 and nothing found: the service of the drive is not running (or is too old to list files)
        put(if code == Some(1) && hits.is_empty() { 'x' } else { 'd' }, &hits);
    });
}

/// How a content search is typed.
const HOW: &str = r"text:phrase *.rs C:\folder";

/// Said when `rs.exe` could not be started without admin rights.
fn names_only() -> &'static str {
    t!("Внутри файлов искать не вышло: только имена", "Could not search inside files: names only", ja: "ファイル内は検索できません。名前のみです", pt: "Não foi possível pesquisar dentro dos arquivos: só nomes", zh: "无法搜索文件内容，仅按名称搜索")
}

/// The title and the line under it that a panel shows in place of "nothing found" for a content search that is reading, found
/// nothing, or has no phrase yet (`q`: the lower-case query).
pub(super) fn text_note(q: &str) -> Option<(&'static str, &'static str)> {
    let state = status(q, &FILES.lock().unwrap().tag);
    text_note_in(q, state)
}

fn text_note_in(q: &str, state: char) -> Option<(&'static str, &'static str)> {
    if !is_text(q) {
        return None;
    }
    if winrust_common::content::parse(q).is_none() {
        return Some((t!("Введите текст для поиска в файлах", "Type the text to find inside files", ja: "ファイル内で探すテキストを入力", pt: "Digite o texto a procurar nos arquivos", zh: "输入要在文件中查找的文字"), HOW));
    }
    Some(match state {
        'x' => (say::silent(), ""),
        'd' => (say::nothing(), HOW),
        'n' => (names_only(), ""),
        _ => (say::reading(), ""),
    })
}

/// The file search has answered something other than what `seen` was built from: the list is due again.
pub(super) fn files_changed(seen: &str) -> bool {
    FILES.lock().unwrap().tag != seen
}

/// The files the service has answered for `q` so far, as (path, is it a folder), and the query its last answer belongs to. The
/// Start launcher lists them in its own cards (see `start_panel::results`).
pub(super) fn files(q: &str) -> (Vec<(String, bool)>, String) {
    let f = FILES.lock().unwrap();
    (if answers(&f.tag, q) { f.hits.iter().filter(|h| !h.gone).map(|h| (h.path.clone(), h.dir)).collect() } else { Vec::new() }, f.tag.clone())
}

/// Makes up what the file search answered for `q` (the renderer of previews: the service is not asked).
pub(crate) fn set_files(q: &str, files: Vec<(String, bool)>) {
    *FILES.lock().unwrap() = Found::new(q.trim().to_lowercase(), files.into_iter().map(|(path, dir)| FileHit { path, dir, gone: false }).collect());
}

/// The same with made-up pins, `gone` of them no longer on the disk (the renderer of previews).
pub(crate) fn set_files_pinned(q: &str, files: Vec<(String, bool)>, pins: Vec<String>, gone: &[String]) {
    let q = q.trim().to_lowercase();
    let meta = |p: &str| if gone.iter().any(|g| g.eq_ignore_ascii_case(p)) { None } else { Some(files.iter().find(|f| f.0.eq_ignore_ascii_case(p)).is_some_and(|f| f.1)) };
    let (hits, _) = arrange(&q, files.iter().map(|f| f.0.clone()).collect(), &pins, PAGE, meta, |_| 0);
    *PINS.lock().unwrap() = pins;
    *FILES.lock().unwrap() = Found::new(q, hits);
}

/// Pins or unpins `path` (or forgets a pin that is gone) and lists the files loaded so far again in the new order. The hits of a
/// content search keep theirs.
fn toggle_pin(path: &str) {
    let _ = winrust_common::search::toggle_pin(path);
    let pins = winrust_common::search::pins();
    let mut f = FILES.lock().unwrap();
    let q = f.tag.split('\u{1}').next().unwrap_or("").to_string();
    if !is_text(&q) {
        let had: std::collections::HashMap<String, bool> = f.hits.iter().filter(|h| !h.gone).map(|h| (h.path.to_lowercase(), h.dir)).collect();
        let meta = |p: &str| had.get(&p.to_lowercase()).copied().or_else(|| on_disk(p));
        let paths = f.hits.iter().filter(|h| !h.gone).map(|h| h.path.clone()).collect();
        f.hits = arrange(&q, paths, &pins, usize::MAX, meta, winrust_common::usage::count).0;
    }
    drop(f);
    *PINS.lock().unwrap() = pins;
}

/// "Pinned" in the row's second line.
fn pinned_word() -> &'static str {
    t!("Закреплено", "Pinned", ja: "ピン留め済み", pt: "Fixado", zh: "已置顶")
}

/// The row of a file: its name, its folder, whether it is pinned or gone.
fn file_row(h: FileHit, pins: &[String]) -> Row {
    let name = std::path::Path::new(&h.path).file_name().map_or_else(|| h.path.clone(), |n| n.to_string_lossy().to_string());
    let sub = if h.gone {
        format!("{} · {}", pinned_word(), t!("перемещён или удалён", "moved or deleted", ja: "移動または削除されました", pt: "movido ou excluído", zh: "已移动或删除"))
    } else if winrust_common::search::is_pinned(pins, &h.path) {
        format!("{} · {}", pinned_word(), parent_of(&h.path))
    } else {
        parent_of(&h.path)
    };
    Row { name, sub, action: t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开"), glyph: Glyph::Shell(h.path.clone()), run: Run::Open(h.path) }
}

/// Drops from the end what does not fit under the field. "Show all" is the last of its rows to go: without it the other files
/// could not be reached on a low screen.
fn fit(groups: &mut Vec<Group>, max_rows: usize) {
    let all = groups.iter().position(|g| g.rows.last().is_some_and(|r| matches!(r.run, Run::All)));
    let mut left = max_rows;
    for (i, g) in groups.iter_mut().enumerate() {
        let n = left.saturating_sub(usize::from(all.is_some_and(|a| i < a)));
        if Some(i) == all && g.rows.len() > n && n > 0 {
            g.rows.drain(n - 1..g.rows.len() - 1);
        }
        g.rows.truncate(n);
        left -= g.rows.len();
    }
    groups.retain(|g| !g.rows.is_empty());
}

/// What a typed query finds, in the groups the box lists: apps, commands, files (what the service has answered for this very
/// query so far) and Windows settings, `PER_GROUP` of each and `max_rows` in all; and the query the files belong to. (The Start
/// launcher has its own list, see `start_panel::results`; it shares the files and the Settings pages with this one.)
fn find(q: &str, max_rows: usize) -> (Vec<Group>, String) {
    let sub_app = t!("Приложение", "App", ja: "アプリ", pt: "App", zh: "应用");
    let open = t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开");
    let mut groups: Vec<Group> = Vec::new();
    let found = apps::search(q).into_iter().take(PER_GROUP);
    let rows = found.map(|a| Row { name: a.name.clone(), sub: if apps::steam_id(&a.path).is_some() { apps::steam_game_label() } else { sub_app }.to_string(), action: open, glyph: Glyph::App(a.path.clone()), run: Run::App(a) }).collect();
    groups.push(Group { title: t!("Приложения", "Apps", ja: "アプリ", pt: "Aplicativos", zh: "应用"), rows });
    groups.push(Group { title: t!("Команды", "Commands", ja: "コマンド", pt: "Comandos", zh: "命令"), rows: commands(q).into_iter().take(PER_GROUP).collect() });
    let (seen, files) = {
        let f = FILES.lock().unwrap();
        (f.tag.clone(), if answers(&f.tag, q) { f.hits.clone() } else { Vec::new() })
    };
    let pins = PINS.lock().unwrap().clone();
    let more = files.len() > PER_GROUP || (!files.is_empty() && matches!(state_of(&seen), Some('m' | 'l')));
    let mut rows: Vec<Row> = files.into_iter().take(PER_GROUP).map(|h| file_row(h, &pins)).collect();
    if more {
        // how many there are is not known: the service only says that there are more
        rows.push(Row { name: t!("Показать все", "Show all", ja: "すべて表示", pt: "Mostrar tudo", zh: "显示全部").into(), sub: String::new(), action: "", glyph: Glyph::Path(FORWARD), run: Run::All });
    }
    groups.push(Group { title: files_word(), rows });
    groups.push(Group { title: t!("Параметры", "Settings", ja: "設定", pt: "Configurações", zh: "设置"), rows: settings(q) });
    fit(&mut groups, max_rows);
    (groups, seen)
}

fn files_word() -> &'static str {
    t!("Файлы", "Files", ja: "ファイル", pt: "Arquivos", zh: "文件")
}

/// Does what a row is for. True when it pressed a switch (night light, Bluetooth): its row reads the new state a moment later.
pub(super) fn run_row(row: Row, admin: bool, cx: &mut Cx) -> bool {
    match row.run {
        Run::NightLight => {
            let on = crate::quick::night_light().unwrap_or(false);
            if !crate::quick::set_night_light(!on) {
                cx.close_then(|| open_str("ms-settings:nightlight"));
            }
            true
        }
        Run::Bluetooth => match crate::quick::bluetooth() {
            Some(on) => {
                crate::quick::set(false, !on);
                true
            }
            None => {
                cx.close_then(|| open_str("ms-settings:bluetooth"));
                false
            }
        },
        Run::App(a) => {
            cx.close_then(move || if admin && apps::is_file(&a) { apps::launch_admin(&a) } else { apps::launch(&a) });
            false
        }
        Run::All => false, // the box's own: see `act`
        Run::Cmd(c) => {
            cx.close_then(move || run_command(&c, admin));
            false
        }
        Run::Open(p) => {
            cx.close_then(move || {
                winrust_common::usage::bump(&winrust_common::usage::key(&p)); // search ranks what is opened more often higher
                open_str(&p);
            });
            false
        }
        Run::Uri(u) => {
            cx.close_then(move || open_str(u));
            false
        }
    }
}

/// Runs what was typed as a command, the way the Run box does (nothing was found, or the user chose to run it).
pub(super) fn run_typed(query: &str, admin: bool, cx: &mut Cx) {
    let c = query.trim().to_string();
    if !c.is_empty() {
        cx.close_then(move || run_command(&c, admin));
    }
}

/// A choice of a file row's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Open,
    Reveal,
    Copy,
    Pin,
    Unpin,
    /// "Remove from pinned": the pin of a file that is gone.
    Forget,
}

impl Act {
    fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::Open => ("M14 4h6v6M20 4l-9 9M18 14v6H4V6h6", t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开")),
            Self::Reveal => ("M3 6h6l2 2h10v11H3z", t!("Показать в папке", "Show in folder", ja: "フォルダーに表示", pt: "Mostrar na pasta", zh: "在文件夹中显示")),
            Self::Copy => ("M8 8h12v12H8zM4 16V4h12", t!("Копировать путь", "Copy path", ja: "パスをコピー", pt: "Copiar caminho", zh: "复制路径")),
            Self::Pin => (PIN, t!("Закрепить вверху поиска", "Pin to top of search", ja: "検索の先頭にピン留め", pt: "Fixar no topo da busca", zh: "在搜索中置顶")),
            Self::Unpin => (UNPIN, t!("Открепить в поиске", "Unpin from search", ja: "検索のピン留めを外す", pt: "Desafixar da busca", zh: "取消搜索置顶")),
            Self::Forget => (UNPIN, t!("Убрать из закреплённых", "Remove from pinned", ja: "ピン留めから削除", pt: "Remover dos fixados", zh: "从置顶中移除")),
        }
    }
}

const PIN: &str = "M15 3l6 6-3 1-4 4 .5 4.5L13 20l-4-4-5 5M9 16l-5 5";
const UNPIN: &str = "M3 3l18 18M15 3l6 6-3 1-1 1M9.5 9.5L6 11l7 7 1.5-3.5";
/// The rows of the open row menu are `MENU + i`; a point elsewhere while it is open is `MENU_OUT` (a click there closes it). The
/// rows of the lists are numbered from 0 and a long list may have thousands.
const MENU: i32 = 1 << 24;
const MENU_OUT: i32 = MENU - 1;
/// The long list's way back and its "Try again".
const BACK: i32 = MENU - 2;
const RETRY: i32 = MENU - 3;
const MENU_W: f32 = 236.0;
const VK_APPS: u32 = 0x5D;

/// The menu of a file row (right click on it, or the menu key on the selected one): `None` in `items` is a rule.
struct RowMenu {
    path: String,
    at: (f32, f32),
    items: Vec<Option<Act>>,
}

pub struct SearchPanel {
    menu: Option<RowMenu>,
    /// Where the pointer was last asked about: the menu opens there.
    ptr: std::cell::Cell<(f32, f32)>,
    query: String,
    focus_all: bool,
    groups: Vec<Group>,
    /// Where the rows are, in the order of `flat()`.
    rects: Vec<Rect>,
    captions: Vec<(f32, &'static str)>,
    /// The long list of files is shown in place of the groups: the user asked for it (`all`), or the query is a content search,
    /// which finds nothing but files.
    long: bool,
    all: bool,
    /// Its files, what the search is doing (see `Found::tag`), and what it says instead of rows, with "Try again" or not.
    hits: Vec<FileHit>,
    state: char,
    note: Option<(&'static str, &'static str, bool)>,
    scroll: f32,
    /// The height of its window now, and the most the screen has room for.
    view_h: f32,
    view_max: f32,
    /// "Try again" where it was last drawn.
    retry: Option<Rect>,
    /// The row Enter opens.
    sel: usize,
    last_hover: Option<i32>,
    /// The height of the box now, and the most it can be.
    height: f32,
    max_rows: usize,
    run_row: Option<f32>,
    foot_y: f32,
    files_seen: String,
    /// A toggle was pressed: its row reads the new state a moment later.
    reread_at: u64,
    recent_files: Vec<apps::Recent>,
}

impl Drop for SearchPanel {
    fn drop(&mut self) {
        stop_text(); // the box is closed: nobody waits for what a content search would find
    }
}

impl SearchPanel {
    /// `screen_h` is the screen's height in DIPs: the list never reaches below it.
    #[must_use]
    pub fn new(screen_h: f32) -> Self {
        crate::quick::refresh(); // the Bluetooth row reads it
        *PINS.lock().unwrap() = winrust_common::search::pins();
        let mut p = Self::blank(screen_h);
        p.recent_files = apps::recent(PER_GROUP);
        p.rebuild();
        p
    }

    fn blank(screen_h: f32) -> Self {
        // the room a full list needs: four captions and as many rows as fit above the bottom edge
        let fixed = PAD + HEAD + RULE + 4.0 * CAPTION + PAD + FOOT + PAD;
        let max_rows = (((screen_h - TOP - 8.0 - fixed) / ROW).floor() as usize).clamp(3, 4 * PER_GROUP + 1);
        let long_rows = (((screen_h - BAR - TOP - 8.0 - LIST_TOP - FOOT - PAD) / ROW).floor() as usize).clamp(3, LIST_ROWS);
        Self {
            long: false,
            all: false,
            hits: Vec::new(),
            state: 'd',
            note: None,
            scroll: 0.0,
            view_h: 3.0 * ROW,
            view_max: long_rows as f32 * ROW,
            retry: None,
            menu: None,
            ptr: std::cell::Cell::new((0.0, 0.0)),
            query: String::new(),
            focus_all: false,
            groups: Vec::new(),
            rects: Vec::new(),
            captions: Vec::new(),
            sel: 0,
            last_hover: None,
            height: 0.0,
            max_rows,
            run_row: None,
            foot_y: 0.0,
            files_seen: String::new(),
            reread_at: 0,
            recent_files: Vec::new(),
        }
    }

    /// The same panel with the files it would show made up (the renderer of previews).
    #[must_use]
    pub fn with_query(screen_h: f32, query: &str, files: Vec<(String, bool)>, recent: Vec<apps::Recent>) -> Self {
        let mut p = Self::blank(screen_h);
        p.query = query.to_string();
        p.recent_files = recent;
        set_files(query, files);
        p.rebuild();
        p
    }

    /// A state of the design's "Search · more files" on made-up files (the renderer of previews): `all` the groups with "Show all",
    /// `long`, `load`, `icons` (new rows whose icons are not there yet), `end`, `silent`, `cut` (the service fell silent after some
    /// files), `wait` (the first answer to a changed query), `none`, `text`.
    #[must_use]
    pub fn demo(screen_h: f32, state: &str) -> Self {
        let query = match state {
            "end" => "planner",
            "none" => "qwerty",
            "text" => "text: plan",
            _ => "plan",
        };
        let files = [
            r"C:\Users\Alice\Documents\Plan 2027.docx", r"C:\Projects\WinRust\docs\plan.md", r"C:\Users\Alice\Documents\Plans", r"C:\Projects\WinRust\docs\design-specs\port-plan-v0.8.8.md",
            r"C:\Users\Alice\Documents\Finance\Plan budget.xlsx", r"C:\Users\Alice\Downloads\floorplan-01.png", r"C:\Users\Alice\Downloads\House floorplan.pdf", r"C:\Projects\duet\sprint-plan.md",
            r"C:\Users\Alice\Documents\Travel\Plan trip October.docx", r"C:\Projects\WinRust\plugins\rust-search\src\query\planner\planner.rs", r"C:\Projects\WinRust\release-plan.toml",
            r"D:\Archive\2024\Courses\Materials for the second semester\Presentations and handouts\Week 07\Drafts\lesson-plan.pptx",
        ];
        let (n, st) = match state {
            "load" => (7, 'l'),
            "icons" => (9, 'd'),
            "text" => (5, 'r'),
            "silent" => (0, 'x'),
            "cut" => (12, 'x'),
            "none" => (0, 'd'),
            _ => (12, 'd'),
        };
        let hits: Vec<FileHit> = files.iter().filter(|p| state != "end" || p.contains("planner")).take(n).map(|p| FileHit { path: p.to_string(), dir: false, gone: false }).collect();
        // (the icons asked for here are there when the list is drawn; the others never come)
        apps::hold_images();
        hits.iter().take(if state == "icons" { 6 } else { n }).for_each(|h| _ = apps::image(&h.path));
        let mut p = Self::blank(screen_h);
        p.query = query.to_string();
        p.all = state != "all";
        *FILES.lock().unwrap() = Found::new(tag(query, st, hits.len()), hits);
        p.rebuild();
        if state == "wait" {
            p.query = "plan 2027".to_string();
            p.rebuild();
        }
        if state == "cut" {
            p.sel = n - 1;
            p.reveal();
        }
        p
    }

    /// The list made again from the files set since (the renderer of previews), with the menu of row `i` open at the right half of
    /// the row (none for a row that is not there).
    #[must_use]
    pub fn with_menu(mut self, i: usize) -> Self {
        self.rebuild();
        if let Some(r) = self.rect(i) {
            self.sel = i;
            self.open_menu(i, (r.x + r.w - MENU_W - 40.0, r.cy()));
        }
        self
    }

    /// Opens the menu of row `i` at `at`: a file's (open, its folder, copy the path, the pin), or the forgetting of a pin that is gone.
    fn open_menu(&mut self, i: usize, at: (f32, f32)) {
        let Some(Run::Open(path)) = self.row(i).map(|r| r.run) else { return };
        let gone = self.gone(i);
        let pinned = winrust_common::search::is_pinned(&PINS.lock().unwrap(), &path);
        let items = if gone { vec![Some(Act::Forget)] } else { vec![Some(Act::Open), Some(Act::Reveal), Some(Act::Copy), None, Some(if pinned { Act::Unpin } else { Act::Pin })] };
        self.menu = Some(RowMenu { path, at, items });
    }

    /// The menu's box: at the pointer, kept inside the panel.
    fn menu_rect(&self, m: &RowMenu) -> Rect {
        let h = 12.0 + m.items.iter().map(|i| if i.is_some() { 36.0 } else { 11.0 }).sum::<f32>();
        let x = m.at.0.min(W - MENU_W - 8.0).max(8.0);
        let y = m.at.1.min(self.height - h - 8.0).max(8.0);
        Rect::new(x.round(), y.round(), MENU_W, h)
    }

    fn menu_rows(&self) -> Vec<(usize, Rect)> {
        let Some(m) = &self.menu else { return Vec::new() };
        let b = self.menu_rect(m);
        let mut y = b.y + 6.0;
        m.items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let h = if it.is_some() { 36.0 } else { 11.0 };
                y += h;
                (i, Rect::new(b.x + 6.0, y - h, b.w - 12.0, h))
            })
            .collect()
    }

    fn menu_act(&mut self, a: Act, cx: &mut Cx) {
        let Some(m) = self.menu.take() else { return };
        let p = m.path;
        match a {
            Act::Open => _ = run_row(Row { name: String::new(), sub: String::new(), action: "", glyph: Glyph::Path(FILE), run: Run::Open(p) }, false, cx),
            Act::Reveal => cx.close_then(move || winrust_common::reveal(&p)),
            Act::Copy => {
                // SAFETY: the bar's own window owns the clipboard for the moment of the write.
                if unsafe { crate::hist::set_text(crate::BAR.load(std::sync::atomic::Ordering::Relaxed) as _, &p) } {
                    crate::alarms_live::say(t!("Путь скопирован", "Path copied", ja: "パスをコピーしました", pt: "Caminho copiado", zh: "已复制路径"));
                }
            }
            Act::Pin | Act::Unpin | Act::Forget => {
                toggle_pin(&p);
                self.rebuild();
                // the long list stays with the file, wherever it stands now
                self.sel = self.hits.iter().position(|h| h.path == p).unwrap_or(0);
                self.reveal();
            }
        }
    }

    fn draw_menu(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let Some(m) = &self.menu else { return };
        let b = self.menu_rect(m);
        c.shadow(b, 14.0, 20.0, 50.0, Rgba::new(0.0, 0.0, 0.0, 0.5));
        c.ring(b.inset(-1.0), 15.0, 1.0, Rgba::new(0.0, 0.0, 0.0, 0.5));
        c.fill(b, 14.0, Rgba::css(16, 17, 24, 0.96));
        c.ring(b, 14.0, 1.0, Rgba::white(0.1));
        for (i, r) in self.menu_rows() {
            let Some(a) = m.items[i] else {
                c.fill(Rect::new(r.x + 2.0, r.y + 5.0, r.w - 4.0, 1.0), 0.0, Rgba::white(0.08));
                continue;
            };
            let hot = f.hover(MENU + i as i32, 120, EASE);
            c.fill(r, 9.0, Rgba::white(0.09 * hot));
            let (icon, label) = a.look();
            c.icon(icon, (r.x + 18.0, r.cy()), 16.0, 1.9, MUTED, 0.0);
            c.text_fit(label, Rect::new(r.x + 36.0, r.y, r.w - 46.0, r.h), Font::new(13.0, 400), INK, Align::Start);
        }
    }

    fn flat(&self) -> impl Iterator<Item = &Row> {
        self.groups.iter().flat_map(|g| g.rows.iter())
    }

    fn row_count(&self) -> usize {
        if self.long { self.hits.len() } else { self.groups.iter().map(|g| g.rows.len()).sum() }
    }

    /// Row `i` of the list that is shown.
    fn row(&self, i: usize) -> Option<Row> {
        if self.long {
            return self.hits.get(i).map(|h| file_row(h.clone(), &PINS.lock().unwrap()));
        }
        self.flat().nth(i).cloned()
    }

    /// Where row `i` is; in the long list also above or below its window.
    fn rect(&self, i: usize) -> Option<Rect> {
        if !self.long {
            return self.rects.get(i).copied();
        }
        let w = W - 2.0 * PAD - if self.scroll_max() > 0.0 { 8.0 } else { 0.0 }; // room for the scroll bar
        (i < self.hits.len()).then(|| Rect::new(PAD, LIST_TOP + i as f32 * ROW - self.scroll, w, ROW))
    }

    /// Row `i` is a pinned file that is no longer on the disk.
    fn gone(&self, i: usize) -> bool {
        if self.long {
            return self.hits.get(i).is_some_and(|h| h.gone);
        }
        matches!(self.flat().nth(i).map(|r| &r.run), Some(Run::Open(p)) if FILES.lock().unwrap().hits.iter().any(|h| h.gone && h.path == *p))
    }

    // -- the long list

    /// The window its rows scroll in.
    fn view(&self) -> Rect {
        Rect::new(PAD, LIST_TOP, W - 2.0 * PAD, self.view_h)
    }

    fn scroll_max(&self) -> f32 {
        (self.hits.len() as f32 * ROW + LIST_FOOT - self.view_h).max(0.0)
    }

    /// Scrolls until the selected row is whole in the window; the last one brings the line under it along.
    fn reveal(&mut self) {
        let y = self.sel as f32 * ROW;
        let foot = if self.sel + 1 >= self.hits.len() { LIST_FOOT } else { 0.0 };
        self.scroll = self.scroll.min(y).max(y + ROW + foot - self.view_h).clamp(0.0, self.scroll_max());
    }

    /// The end of what is loaded is near: the window is two rows from it, or the selection three.
    fn wants_more(&self) -> bool {
        self.long && self.state == 'm' && (self.scroll > self.scroll_max() - 2.0 * ROW || self.sel + 4 > self.hits.len())
    }

    /// Takes over what was found for `q` so far. The rows of a further page stand under those that were there, so the selection and
    /// the scroll stay as they are; the answer to another query leaves the list empty.
    fn list(&mut self, q: &str, f: &Found) {
        self.files_seen.clone_from(&f.tag);
        if answers(&f.tag, q) {
            self.hits.clone_from(&f.hits);
        } else {
            self.hits.clear();
        }
        self.state = status(q, &f.tag);
        self.note = match self.state {
            _ if !self.hits.is_empty() => None,
            'r' if winrust_common::content::parse(q).is_some() => None,
            s if is_text(q) => text_note_in(q, s).map(|(what, how)| (what, how, s == 'x')),
            'x' => Some((say::silent(), "", true)),
            'd' => Some((say::nothing(), say::part_of_name(), false)),
            _ => None,
        };
    }

    /// Asks again after the service did not answer: for the next files when there are some already, else from the start.
    fn ask_again(&mut self) {
        let more = !FILES.lock().unwrap().more.is_empty();
        if more {
            load_more(&self.q(), true);
        } else {
            *FILES.lock().unwrap() = Found::new(String::new(), Vec::new());
            ask_files(&self.query);
        }
        self.rebuild();
    }

    /// The way back from the long list: to the groups, with "Show all" selected. A content search has none: its text goes.
    fn back(&mut self) {
        if !self.all || is_text(&self.q()) {
            return self.clear();
        }
        self.all = false;
        self.rebuild();
        let all = self.flat().position(|r| matches!(r.run, Run::All));
        self.sel = all.unwrap_or(0);
    }

    fn clear(&mut self) {
        self.focus_all = false;
        self.query.clear();
        self.sel = 0;
        ask_files("");
        self.rebuild();
    }

    /// The line under the last row, and whether the search is still at it.
    fn foot(&self) -> (&'static str, bool) {
        match self.state {
            'l' => (say::loading(), true),
            'r' => (say::reading(), true),
            'p' => ("", true),
            'x' => (say::silent(), false),
            'n' => (names_only(), false),
            // a content search stops at so many files: whether there are more is not known
            'd' if is_text(&self.q()) && self.hits.len() >= winrust_common::content::LIMIT => ("", false),
            'd' => (say::end(), false),
            _ => ("", false),
        }
    }

    fn draw_long(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        c.fill(Rect::new(PAD, BACK_ROW, W - 2.0 * PAD, 1.0), 0.0, Rgba::white(0.07));
        let b = back_rect();
        c.fill(b, 9.0, Rgba::white(0.1 * f.hover(BACK, 250, EASE)));
        c.icon(BACKWARD, (b.cx(), b.cy()), 16.0, 2.2, INK, 0.0);
        let title = if is_text(&self.q()) { t!("Внутри файлов", "Inside files", ja: "ファイルの中", pt: "Dentro dos arquivos", zh: "文件内容") } else { files_word() };
        c.text(title, Rect::new(b.x + b.w + 4.0, b.y, 400.0, b.h), Font::new(13.0, 600), INK, Align::Start);
        self.retry = None;
        let again = say::again();
        let button = |c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect| {
            c.fill(r, 9.0, Rgba::white(0.08 + 0.05 * f.hover(RETRY, 140, EASE)));
            c.text(again, r, Font::new(13.0, 500), INK, Align::Center);
        };
        let bw = (c.measure(again, Font::new(13.0, 500)) + 28.0).ceil();
        if let Some((what, sub, retry)) = self.note {
            let y = LIST_TOP + 48.0;
            c.text(what, Rect::new(PAD + 24.0, y, W - 2.0 * PAD - 48.0, 18.6), Font::new(14.0, 500), INK, Align::Center);
            c.text(sub, Rect::new(PAD + 24.0, y + 22.6, W - 2.0 * PAD - 48.0, 17.3), Font::new(13.0, 400), DIM, Align::Center);
            if retry {
                let r = Rect::new(((W - bw) / 2.0).round(), y + 40.0, bw, 32.0);
                button(c, f, r);
                self.retry = Some(r);
            }
            return;
        }
        let (view, n) = (self.view(), self.hits.len());
        c.clipped(view, |c| {
            let first = (self.scroll / ROW) as usize;
            for i in first..n.min(first + (self.view_h / ROW) as usize + 2) {
                if let (Some(row), Some(r)) = (self.row(i), self.rect(i)) {
                    self.draw_row(c, f, i, &row, r);
                }
            }
            // under the last row; alone in the window while the first answer is waited for
            let y = if self.state == 'p' { view.cy() - LIST_FOOT / 2.0 } else { view.y + n as f32 * ROW - self.scroll };
            let ((what, busy), font) = (self.foot(), Font::new(12.0, 400));
            let retry = self.state == 'x';
            let tw = c.measure(what, font).ceil();
            let lead = if busy { 14.0 + if what.is_empty() { 0.0 } else { 8.0 } } else { 0.0 };
            let mut x = view.cx() - (lead + tw + if retry { 12.0 + bw } else { 0.0 }) / 2.0;
            if busy {
                let r = Rect::new(x, y + 13.0, 14.0, 14.0);
                c.ring(r, 7.0, 2.0, Rgba::white(0.2));
                let turn = if f.still() { 0.0 } else { (f.now % 800) as f32 / 800.0 * 360.0 };
                c.arc((r.cx(), r.cy()), 7.0, turn - 90.0, 90.0, 2.0, INK);
            }
            x += lead;
            c.text(what, Rect::new(x, y, tw + 2.0, LIST_FOOT), font, DIM, Align::Start);
            if retry {
                let r = Rect::new(x + tw + 12.0, y + 6.0, bw, 28.0);
                button(c, f, r);
                self.retry = Some(r);
            }
        });
        super::file_menu::scrollbar(c, view, self.scroll, n as f32 * ROW + LIST_FOOT);
    }

    fn q(&self) -> String {
        self.query.trim().to_lowercase()
    }

    /// Finds what the query asks for and lays the rows out.
    fn rebuild(&mut self) {
        let q = self.q();
        let open = t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开");
        let mut groups: Vec<Group> = Vec::new();
        self.all &= !q.is_empty(); // an emptied field starts over with the groups
        self.long = self.all || is_text(&q);
        self.hits.clear();
        if self.long {
            self.list(&q, &FILES.lock().unwrap());
        } else if q.is_empty() {
            let cmds = recent_commands();
            if !cmds.is_empty() {
                groups.push(Group { title: t!("Недавние команды", "Recent commands", ja: "最近のコマンド", pt: "Comandos recentes", zh: "最近的命令"), rows: cmds });
            } else {
                let rows = commands("").into_iter().take(PER_GROUP).collect();
                groups.push(Group { title: t!("Команды", "Commands", ja: "コマンド", pt: "Comandos", zh: "命令"), rows });
            }
            let rows = self
                .recent_files
                .iter()
                .map(|r| Row { name: r.name.clone(), sub: parent_of(&r.path), action: open, glyph: Glyph::Shell(r.path.clone()), run: Run::Open(r.path.clone()) })
                .collect();
            groups.push(Group { title: t!("Недавние файлы", "Recent files", ja: "最近使ったファイル", pt: "Arquivos recentes", zh: "最近的文件"), rows });
            fit(&mut groups, self.max_rows);
        } else {
            (groups, self.files_seen) = find(&q, self.max_rows);
        }
        self.groups = groups;
        self.sel = self.sel.min(self.row_count().saturating_sub(1));
        self.layout();
    }

    fn layout(&mut self) {
        self.rects.clear();
        self.captions.clear();
        let mut y = PAD + HEAD;
        self.run_row = None;
        if self.long {
            y = LIST_TOP
                + match self.note {
                    Some((.., retry)) => if retry { 48.0 + 18.6 + 8.0 + 12.0 + 32.0 + 52.0 } else { 48.0 + 18.6 + 4.0 + 17.3 + 52.0 },
                    None => {
                        // (while the first answer to what was typed is waited for the window keeps its height)
                        if self.state != 'p' {
                            self.view_h = (self.hits.len() as f32 * ROW + LIST_FOOT).min(self.view_max);
                        }
                        self.view_h
                    }
                };
            self.scroll = self.scroll.clamp(0.0, self.scroll_max());
        } else if self.row_count() > 0 {
            y += RULE;
            for g in &self.groups {
                self.captions.push((y, g.title));
                y += CAPTION;
                for _ in &g.rows {
                    self.rects.push(Rect::new(PAD, y, W - 2.0 * PAD, ROW));
                    y += ROW;
                }
            }
        } else if !self.q().is_empty() {
            // nothing found: a row to run what was typed (margin 8 above, 4 below)
            self.run_row = Some(y + 8.0);
            y += 8.0 + ROW + 4.0;
        }
        self.foot_y = y + 8.0;
        self.height = self.foot_y + FOOT - 8.0 + PAD;
    }

    fn max_height(&self) -> f32 {
        let groups = PAD + HEAD + RULE + 4.0 * CAPTION + self.max_rows as f32 * ROW + PAD + FOOT + PAD;
        groups.max(LIST_TOP + self.view_max + FOOT + PAD)
    }

    /// What Enter does with the selected row, or with what was typed when nothing was found.
    fn act(&mut self, idx: Option<usize>, admin: bool, cx: &mut Cx) {
        let row = idx.and_then(|i| self.row(i));
        // a pinned file that is gone has nothing to open: its row offers to forget the pin instead
        if let Some((i, r)) = idx.filter(|&i| self.gone(i)).and_then(|i| Some((i, self.rect(i)?))) {
            return self.open_menu(i, (r.x + r.w - MENU_W - 40.0, r.cy()));
        }
        match row {
            Some(Row { run: Run::All, .. }) => {
                (self.all, self.sel, self.scroll) = (true, 0, 0.0);
                self.rebuild();
            }
            Some(row) => {
                if run_row(row, admin, cx) {
                    self.reread_at = reread_time();
                }
            }
            None => run_typed(&self.query, admin, cx),
        }
    }

    fn draw_row(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, i: usize, row: &Row, r: Rect) {
        let sel = i == self.sel;
        let t = f.tween(i as i32, 3, f32::from(sel), 120, EASE);
        c.fill(r, 12.0, Rgba::white(0.09 * t));
        let tile = Rect::new(r.x + 12.0, r.cy() - 16.0, 32.0, 32.0);
        // a built-in app is the design's line glyph on the soft tile, like a command
        let builtin = if let Glyph::App(p) = &row.glyph { apps::glyph(p) } else { None };
        let mut waiting = false; // the icon is being loaded: a faint tile stands in its place
        let image = match &row.glyph {
            Glyph::Path(_) => None,
            Glyph::App(_) if builtin.is_some() => None,
            Glyph::App(p) => Some(apps::icon(p)),
            Glyph::Shell(p) if self.long => {
                let got = apps::image_soon(p);
                waiting = got.is_none();
                got.flatten().map(|i| i.icon)
            }
            Glyph::Shell(p) => apps::image(p).map(|i| i.icon),
        };
        let all = matches!(row.run, Run::All);
        if let Some(ic) = image {
            c.hicon(ic, Rect::new(tile.cx() - 15.0, tile.cy() - 15.0, 30.0, 30.0), 1.0);
        } else if waiting {
            c.fill(tile, 9.0, Rgba::white(0.05));
        } else {
            c.fill(tile, 9.0, Rgba::white(if all { 0.0 } else { 0.08 }));
            let g = match row.glyph {
                Glyph::Path(d) => d,
                _ => builtin.unwrap_or(FILE),
            };
            c.icon(g, (tile.cx(), tile.cy()), 18.0, 1.8, INK, 0.0);
        }
        let tx = tile.x + 32.0 + 12.0;
        let tw = r.x + r.w - 12.0 - 70.0 - tx;
        // a pinned file wears a pin at the row's end; one that is gone from the disk is grey
        let (pinned, gone) = match &row.run {
            Run::Open(p) => (winrust_common::search::is_pinned(&PINS.lock().unwrap(), p), self.gone(i)),
            _ => (false, false),
        };
        let name = if all { Rect::new(tx, r.y, tw, r.h) } else { Rect::new(tx, r.cy() - 16.0, tw, 15.7) };
        c.text_fit(&row.name, name, Font::new(13.0, 500), if gone { DIM } else { INK }, Align::Start);
        c.text_fit(&row.sub, Rect::new(tx, r.cy() + 0.5, tw, 14.5), Font::new(12.0, 400), DIM, Align::Start);
        if pinned && !sel {
            c.icon(PIN, (r.x + r.w - 12.0 - 8.0, r.cy()), 14.0, 1.8, DIM, 0.0);
        }
        if sel && !gone {
            c.text(row.action, Rect::new(r.x + r.w - 12.0 - 80.0, r.y, 80.0, r.h), Font::new(12.0, 400), MUTED, Align::End);
        }
    }

    fn draw_foot(&self, c: &mut Canvas<'_>) {
        let y = self.foot_y;
        c.fill(Rect::new(PAD, y, W - 2.0 * PAD, 1.0), 0.0, Rgba::white(0.06));
        let cy = y + 1.0 + 20.0;
        let (kf, tf) = (Font::new(11.0, 500), Font::new(12.0, 400));
        let mut x = PAD + 12.0;
        let key = |c: &mut Canvas<'_>, x: &mut f32, s: &str| {
            let w = c.measure(s, kf) + 12.0;
            kbd(c, Rect::new(*x, cy - 8.65, w, 17.3), s);
            *x += w;
        };
        let hint = |c: &mut Canvas<'_>, x: &mut f32, s: &str| {
            let w = c.measure(s, tf);
            c.text(s, Rect::new(*x, cy - 8.0, w + 2.0, 16.0), tf, DIM, Align::Start);
            *x += w + 16.0;
        };
        key(c, &mut x, "\u{2191}\u{2193}");
        x += 6.0;
        hint(c, &mut x, t!("выбрать", "select", ja: "選択", pt: "selecionar", zh: "选择"));
        key(c, &mut x, "Enter");
        x += 6.0;
        hint(c, &mut x, t!("открыть", "open", ja: "開く", pt: "abrir", zh: "打开"));
        for (n, k) in ["Ctrl", "Shift", "Enter"].into_iter().enumerate() {
            key(c, &mut x, k);
            x += if n < 2 { 3.0 } else { 6.0 };
        }
        hint(c, &mut x, t!("от имени администратора", "as administrator", ja: "管理者として", pt: "como administrador", zh: "以管理员身份"));
        // Esc at the right end
        let label = if self.long { t!("назад", "back", ja: "戻る", pt: "voltar", zh: "返回") } else { t!("закрыть", "close", ja: "閉じる", pt: "fechar", zh: "关闭") };
        let (lw, kw) = (c.measure(label, tf), c.measure("Esc", kf) + 12.0);
        let rx = W - PAD - 12.0;
        c.text(label, Rect::new(rx - lw, cy - 8.0, lw + 2.0, 16.0), tf, DIM, Align::Start);
        kbd(c, Rect::new(rx - lw - 6.0 - kw, cy - 8.65, kw, 17.3), "Esc");
    }
}

/// The button that leads back from the long list.
const fn back_rect() -> Rect {
    Rect::new(PAD + 8.0, BACK_ROW + 4.0, 32.0, 32.0)
}

/// When a switch that was just pressed should be read again.
pub(super) fn reread_time() -> u64 {
    // SAFETY: a plain clock read.
    unsafe { crate::now_ms() + 400 }
}

pub(super) fn parent_of(path: &str) -> String {
    std::path::Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| path.to_string())
}

fn kbd(c: &mut Canvas<'_>, r: Rect, key: &str) {
    c.fill(r, 4.0, Rgba::white(0.08));
    c.inset_edge(r, 4.0, -1.0, Rgba::white(0.1));
    c.text(key, r, Font::new(11.0, 500), MUTED, Align::Center);
}

fn open_str(what: &str) {
    // SAFETY: `open` hands the path to the shell.
    unsafe { crate::open(&crate::wide(what)) };
}

/// The program and the arguments of what was typed (`exists`: whether a path is there), as the Run box splits it: a quoted program
/// ends at its closing quote; a target with a scheme ("ms-settings:", a URL) or one that exists whole is not split; otherwise the
/// shortest start that is a program (with or without ".exe") is it, so `C:\Program Files\x\y.exe /s` works unquoted; else the first word.
fn split_command(cmd: &str, exists: impl Fn(&str) -> bool) -> (String, String) {
    let s = cmd.trim();
    if let Some(rest) = s.strip_prefix('"') {
        return match rest.split_once('"') {
            Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
            None => (rest.to_string(), String::new()),
        };
    }
    let scheme = s.split_once(':').is_some_and(|(k, _)| k.len() > 1 && k.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    if scheme || exists(s) {
        return (s.to_string(), String::new());
    }
    let spaces: Vec<usize> = s.match_indices(' ').map(|(i, _)| i).collect();
    for &i in &spaces {
        if exists(&s[..i]) || exists(&format!("{}.exe", &s[..i])) {
            return (s[..i].to_string(), s[i + 1..].trim().to_string());
        }
    }
    match spaces.first() {
        Some(&i) => (s[..i].to_string(), s[i + 1..].trim().to_string()),
        None => (s.to_string(), String::new()),
    }
}

/// How a typed command is started.
#[derive(Debug, PartialEq, Eq)]
enum Start {
    /// Handed to the bar's `open`, which starts everything with the user's normal token.
    Open(String),
    /// A program with arguments, with the user's normal token (the bar itself may run elevated, and must not pass that on).
    User(String, Vec<String>),
    /// Asked for by name (Ctrl+Shift+Enter): elevated, through the UAC prompt.
    Admin(String, String),
}

/// Elevation is only ever what the user asked for: a command with arguments is no reason for it.
fn start_of(target: String, args: &str, admin: bool) -> Start {
    if admin {
        Start::Admin(target, args.to_string())
    } else if args.is_empty() {
        Start::Open(target)
    } else {
        Start::User(target, split_args(args))
    }
}

/// The arguments of a typed command one by one: split at spaces, a part in double quotes kept whole (without the quotes).
fn split_args(args: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for ch in args.chars() {
        match ch {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// Runs a command the way the Run box does: environment variables expanded, a bare name looked up on PATH, the arguments passed on.
fn run_command(cmd: &str, admin: bool) {
    let (exe, args) = split_command(&crate::expand_env(cmd), |p| std::path::Path::new(p).exists());
    // SAFETY: a lookup on PATH.
    let target = unsafe { crate::resolve_cmd(&exe) };
    match start_of(target, &args, admin) {
        // SAFETY: `open` hands the path to the shell with the user's token.
        Start::Open(target) => unsafe { crate::open(&crate::wide(&target)) },
        Start::User(target, argv) => {
            use winrust_common::proc::spawn_as_user;
            // not a program the system can start by itself (a script, a document): through `cmd /c start`, still as the user.
            // When neither can be given the user's token, nothing starts: never with the bar's own.
            if spawn_as_user(std::path::Path::new(&target), &argv).is_err() {
                let cmd = winrust_common::system::tool_path("cmd");
                let line: Vec<String> = ["/c", "start", ""].into_iter().map(str::to_string).chain([target.clone()]).chain(argv.iter().cloned()).collect();
                // no process of ours with normal rights to start it under (UAC is off, or neither runs): the session's own token
                if spawn_as_user(&cmd, &line).is_err() {
                    winrust_common::launch::start_in_session(&target, &argv);
                }
            }
        }
        Start::Admin(target, args) => {
            let params = crate::wide(&args);
            // SAFETY: a shell call with NUL-terminated strings.
            unsafe { crate::ShellExecuteW(crate::null_mut(), crate::wide("runas").as_ptr(), crate::wide(&target).as_ptr(), if args.is_empty() { crate::null() } else { params.as_ptr() }, crate::null(), crate::SW_SHOWNORMAL) };
        }
    }
}

/// The tools the mockup lists, with what they are in the user's language.
fn commands(q: &str) -> Vec<Row> {
    let list: [(&str, &str, &'static str); 7] = [
        ("control", t!("Панель управления", "Control Panel", ja: "コントロール パネル", pt: "Painel de Controle", zh: "控制面板"), "M4 7h10M18 7h2M4 17h2M10 17h10M14 5v4M6 15v4"),
        ("taskmgr", t!("Диспетчер задач", "Task Manager", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器"), ""),
        ("regedit", t!("Редактор реестра", "Registry Editor", ja: "レジストリ エディター", pt: "Editor do Registro", zh: "注册表编辑器"), "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5"),
        ("powershell", "Windows PowerShell", TERMINAL),
        ("cmd", t!("Командная строка", "Command Prompt", ja: "コマンド プロンプト", pt: "Prompt de Comando", zh: "命令提示符"), TERMINAL),
        ("%appdata%", t!("Папка AppData (Roaming)", "AppData folder (Roaming)", ja: "AppData フォルダー (Roaming)", pt: "Pasta AppData (Roaming)", zh: "AppData 文件夹 (Roaming)"), ""),
        ("msconfig", t!("Конфигурация системы, загрузка", "System Configuration, boot", ja: "システム構成、ブート", pt: "Configuração do Sistema, inicialização", zh: "系统配置、启动"), super::icons::GEAR),
    ];
    let run = t!("Запустить", "Run", ja: "実行", pt: "Executar", zh: "运行");
    list.into_iter()
        .filter(|(name, sub, _)| q.is_empty() || format!("{name} {sub}").to_lowercase().contains(q))
        .map(|(name, sub, d)| {
            // the tools with a real icon of their own show it
            let glyph = if d.is_empty() { // SAFETY: a path lookup.
            Glyph::Shell(unsafe { crate::resolve_cmd(name) }) } else { Glyph::Path(d) };
            Row { name: name.to_string(), sub: sub.to_string(), action: run, glyph, run: Run::Cmd(name.to_string()) }
        })
        .collect()
}

/// What the user typed in the Run box last (Windows keeps it under `RunMRU`), newest first.
fn recent_commands() -> Vec<Row> {
    let run = t!("Запустить", "Run", ja: "実行", pt: "Executar", zh: "运行");
    let cmd_sub = t!("Команда", "Command", ja: "コマンド", pt: "Comando", zh: "命令");
    apps::run_history(PER_GROUP)
        .into_iter()
        .map(|c| Row { glyph: Glyph::Path(TERMINAL), name: c.clone(), sub: cmd_sub.to_string(), action: run, run: Run::Cmd(c) })
        .collect()
}

/// The Settings pages the search knows: the name in the five languages, the address and the line icon.
pub(super) const PAGES: [(&str, &str, &str, &str, &str, &str, &str); 14] = [
    ("Дисплей", "Display", "ディスプレイ", "Tela", "显示", "ms-settings:display", "M3 5h18v11H3zM8 20h8M12 16v4"),
    ("Звук", "Sound", "サウンド", "Som", "声音", "ms-settings:sound", "M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4 4 0 0 1 0 6"),
    ("Ночной свет", "Night light", "夜間モード", "Luz noturna", "夜间模式", "ms-settings:nightlight", "M20.5 14.2A8.5 8.5 0 0 1 9.8 3.5a8.5 8.5 0 1 0 10.7 10.7z"),
    ("Bluetooth", "Bluetooth", "Bluetooth", "Bluetooth", "蓝牙", "ms-settings:bluetooth", "M7 7l10 10-5 4V3l5 4L7 17"),
    ("Wi‑Fi", "Wi-Fi", "Wi‑Fi", "Wi‑Fi", "Wi‑Fi", "ms-settings:network-wifi", "M3 9.5a13 13 0 0 1 18 0M6 13a8.5 8.5 0 0 1 12 0M9 16.5a4 4 0 0 1 6 0M12 19.5h.01"),
    ("Персонализация", "Personalization", "個人用設定", "Personalização", "个性化", "ms-settings:personalization", "M12 21a9 9 0 1 1 9-9c0 2-1.5 3-3 3h-2a2 2 0 0 0-1.5 3.3A2 2 0 0 1 12 21zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01"),
    ("Приложения", "Apps", "アプリ", "Aplicativos", "应用", "ms-settings:appsfeatures", "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z"),
    ("Язык и клавиатура", "Language and keyboard", "言語とキーボード", "Idioma e teclado", "语言和键盘", "ms-settings:regionlanguage", "M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8"),
    ("Дата и время", "Date and time", "日付と時刻", "Data e hora", "日期和时间", "ms-settings:dateandtime", "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4"),
    ("Питание и батарея", "Power and battery", "電源とバッテリー", "Energia e bateria", "电源和电池", "ms-settings:powersleep", "M12 3v9M6.3 6.8a8 8 0 1 0 11.4 0"),
    ("Центр обновления Windows", "Windows Update", "Windows Update", "Windows Update", "Windows 更新", "ms-settings:windowsupdate", "M4 12a8 8 0 1 0 2.5-5.8M4 4v5h5"),
    ("Конфиденциальность", "Privacy", "プライバシー", "Privacidade", "隐私", "ms-settings:privacy", "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3"),
    ("Память", "Storage", "記憶域", "Armazenamento", "存储", "ms-settings:storagesense", "M4 6h16v5H4zM4 13h16v5H4zM7.5 8.5h.01M7.5 15.5h.01"),
    ("О системе", "About", "バージョン情報", "Sobre", "关于", "ms-settings:about", "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8h.01"),
];

/// The Windows Settings pages (and the two switches) that match the query.
fn settings(q: &str) -> Vec<Row> {
    let generic = t!("Параметры Windows", "Windows Settings", ja: "Windows の設定", pt: "Configurações do Windows", zh: "Windows 设置");
    let (open, toggle) = (t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开"), t!("Переключить", "Toggle", ja: "切り替え", pt: "Alternar", zh: "切换"));
    let onoff = |s: Option<bool>| match s {
        Some(true) => t!("Вкл.", "On", ja: "オン", pt: "Ligado", zh: "开").to_string(),
        Some(false) => t!("Выкл.", "Off", ja: "オフ", pt: "Desligado", zh: "关").to_string(),
        None => generic.to_string(),
    };
    PAGES
        .into_iter()
        .filter(|p| [p.0, p.1, p.2, p.3, p.4].iter().any(|n| n.to_lowercase().contains(q)))
        .take(PER_GROUP)
        .map(|(ru, en, ja, pt, zh, uri, d)| {
            let name = t!(ru, en, ja: ja, pt: pt, zh: zh);
            let (sub, action, run) = match uri {
                "ms-settings:nightlight" => (onoff(crate::quick::night_light()), toggle, Run::NightLight),
                "ms-settings:bluetooth" => (onoff(crate::quick::bluetooth()), toggle, Run::Bluetooth),
                "ms-settings:sound" => (format!("{} {}%", t!("Громкость", "Volume", ja: "音量", pt: "Volume", zh: "音量"), crate::VOL.get().0.max(0)), open, Run::Uri(uri)),
                _ => (generic.to_string(), open, Run::Uri(uri)),
            };
            Row { name: name.to_string(), sub, action, glyph: Glyph::Path(d), run }
        })
        .collect()
}

impl Content for SearchPanel {
    fn id(&self) -> Id {
        Id::Search
    }

    fn look(&self) -> Look {
        Look::glass(22.0, 0.82, Shadow { dy: 40.0, blur: 100.0, color: Rgba::css(0, 0, 0, 0.6) }).dimming(Scrim { color: Rgba::css(5, 7, 12, 0.35), fade_in: 160, fade_out: 180 })
    }

    fn place(&self) -> Place {
        Place { along: Along::Top(TOP), gap: 12.0 }
    }

    /// `srBoxIn`: from 18 px up, at .95, transparent, in .3 s.
    fn entry(&self) -> Entry {
        Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: -18.0, k: 0.95, clip: None }, dur: 300, ease: POP, origin: Origin::Frac(0.5, 0.5) }
    }

    /// `srOut`: it fades in .18 s.
    fn exit(&self) -> Exit {
        Exit { to: Pose { opacity: 0.0, ..Pose::REST }, dur: 180, ease: EASE, origin: Origin::Frac(0.5, 0.5) }
    }

    fn size(&mut self, _g: &mut Gfx) -> (f32, f32) {
        (W, self.max_height())
    }

    fn extent(&self) -> Option<f32> {
        Some(self.height)
    }

    fn typing(&self) -> bool {
        true
    }

    /// The caret blinks all the while the box is open: a frame every 106 ms (a fifth of the blink) shows it, and finds what the
    /// service answered meanwhile; a frame on every tick of the screen for that would repaint the box 360 times a second.
    /// While something is loaded its spinner turns, 30 times a second.
    fn pulse(&self) -> u32 {
        if self.long && matches!(self.state, 'l' | 'r' | 'p') { 33 } else { 106 }
    }

    /// A switch of the list is waiting for its re-read.
    fn animating(&self, _now: u64) -> bool {
        self.reread_at != 0
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        // the files the service found since the last frame, a switch that settled
        let answered = files_changed(&self.files_seen) && !self.q().is_empty();
        let settled = self.reread_at != 0 && f.now >= self.reread_at;
        if settled {
            self.reread_at = 0;
        }
        if answered || settled {
            self.rebuild();
        }
        if self.wants_more() {
            load_more(&self.q(), false);
            self.rebuild();
        }
        if f.hover != self.last_hover {
            self.last_hover = f.hover;
            if let Some(h) = f.hover.filter(|&h| (h as usize) < self.row_count()) {
                self.sel = h as usize;
            }
        }
        let accent = Rgba::colorref(pal().accent);

        // the field: the magnifier in the accent, the text at 20 px, the two keys that open WinRust's own search
        c.icon(super::icons::SEARCH, (PAD + 16.0 + 11.0, PAD + HEAD / 2.0), 22.0, 2.0, accent, 0.0);
        let kf = Font::new(11.0, 500);
        let mut x = W - PAD - 12.0;
        for key in ["Space", "Alt"] {
            let w = c.measure(key, kf) + 12.0;
            x -= w;
            kbd(c, Rect::new(x, PAD + HEAD / 2.0 - 8.65, w, 17.3), key);
            x -= 4.0;
        }
        let tx = PAD + 16.0 + 22.0 + 14.0;
        let field = Rect::new(tx, PAD + 6.0, x - 8.0 - tx, 44.0);
        let font = Font::new(20.0, 400);
        if self.query.is_empty() {
            c.text_fit(t!("Поиск приложений, файлов, параметров и команд", "Search apps, files, settings or run a command", ja: "アプリ、ファイル、設定を検索、またはコマンドを実行", pt: "Pesquisar apps, arquivos, configurações ou executar um comando", zh: "搜索应用、文件、设置或运行命令"), field, font, PLACEHOLDER, Align::Start);
        } else {
            if self.focus_all {
                let w = c.measure(&self.query, font).min(field.w);
                c.fill(Rect::new(tx, field.cy() - 12.0, w, 24.0), 2.0, accent.alpha(0.45));
            }
            c.text_fit(&self.query, field, font, INK, Align::Start);
        }
        if (f.now / 530).is_multiple_of(2) {
            let w = c.measure(&self.query, font).min(field.w);
            c.fill(Rect::new(tx + w, field.cy() - 12.0, 1.0, 24.0), 0.0, accent);
        }

        if self.long {
            self.draw_long(c, f);
        } else if self.row_count() > 0 {
            c.fill(Rect::new(PAD + 8.0, PAD + HEAD + 4.0, W - 2.0 * PAD - 16.0, 1.0), 0.0, Rgba::white(0.07));
            for &(y, title) in &self.captions {
                c.text(title, Rect::new(PAD + 12.0, y + 8.0, 300.0, 14.5), Font::new(12.0, 500), DIM, Align::Start);
            }
            let rows: Vec<Row> = self.flat().cloned().collect();
            for (i, row) in rows.iter().enumerate() {
                self.draw_row(c, f, i, row, self.rects[i]);
            }
        } else if let Some(y) = self.run_row {
            let r = Rect::new(PAD, y, W - 2.0 * PAD, ROW);
            c.fill(r, 12.0, Rgba::white(0.09));
            let tile = Rect::new(r.x + 12.0, r.cy() - 16.0, 32.0, 32.0);
            c.fill(tile, 9.0, Rgba::white(0.08));
            c.icon(TERMINAL, (tile.cx(), tile.cy()), 18.0, 1.8, INK, 0.0);
            let tx = tile.x + 44.0;
            let name = tf!("Запустить «{}»", "Run “{}”", ja: "「{}」を実行", pt: "Executar “{}”", zh: "运行“{}”", self.query.trim());
            c.text_fit(&name, Rect::new(tx, r.cy() - 16.0, r.w - 44.0 - 12.0 - 70.0 - 12.0, 15.7), Font::new(13.0, 500), INK, Align::Start);
            c.text(t!("Команда", "Command", ja: "コマンド", pt: "Comando", zh: "命令"), Rect::new(tx, r.cy() + 0.5, 200.0, 14.5), Font::new(12.0, 400), DIM, Align::Start);
            c.text("Enter", Rect::new(r.x + r.w - 12.0 - 80.0, r.y, 80.0, r.h), Font::new(12.0, 400), MUTED, Align::End);
        }
        self.draw_foot(c);
        self.draw_menu(c, f);
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        self.ptr.set((x, y));
        if self.menu.is_some() {
            let on = self.menu_rows().into_iter().find(|(i, r)| r.contains(x, y) && self.menu.as_ref().is_some_and(|m| m.items[*i].is_some()));
            return Some(on.map_or(MENU_OUT, |(i, _)| MENU + i as i32));
        }
        if self.long {
            if back_rect().contains(x, y) {
                return Some(BACK);
            }
            let inside = self.note.is_some() || self.view().contains(x, y);
            if self.retry.is_some_and(|r| inside && r.contains(x, y)) {
                return Some(RETRY);
            }
            let i = ((y - LIST_TOP + self.scroll) / ROW).floor();
            return (inside && i >= 0.0).then_some(i as usize).filter(|&i| self.rect(i).is_some_and(|r| r.contains(x, y))).map(|i| i as i32);
        }
        self.rects.iter().position(|r| r.contains(x, y)).map(|i| i as i32)
    }

    fn wheel(&mut self, x: f32, y: f32, up: bool) {
        if !self.long || self.menu.is_some() {
            return;
        }
        self.scroll = (self.scroll + if up { -2.0 * ROW } else { 2.0 * ROW }).clamp(0.0, self.scroll_max());
        // the row that came under the pointer is the one it is on
        if let Some(i) = self.hit(x, y).filter(|&i| i < RETRY) {
            self.sel = i as usize;
        }
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if id >= MENU {
            if let Some(a) = self.menu.as_ref().and_then(|m| m.items.get((id - MENU) as usize).copied().flatten()) {
                self.menu_act(a, cx);
            }
        } else if id == MENU_OUT {
            self.menu = None;
        } else if id == BACK {
            self.back();
        } else if id == RETRY {
            self.ask_again();
        } else if b == Button::Right {
            self.sel = id as usize;
            self.open_menu(id as usize, self.ptr.get());
        } else {
            self.act(Some(id as usize), false, cx);
        }
    }

    /// The menu key opens the selected row's menu. The long list takes the keys that walk it itself: the pointer may rest on a row
    /// that has scrolled away.
    fn key(&mut self, vk: u32, _cx: &mut Cx) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_END, VK_HOME, VK_NEXT, VK_PRIOR, VK_TAB, VK_UP};
        if self.menu.is_some() {
            return false;
        }
        if vk == VK_APPS {
            if self.long {
                self.reveal();
            }
            if let Some(r) = self.rect(self.sel) {
                self.open_menu(self.sel, (r.x + r.w - MENU_W - 40.0, r.cy()));
            }
            return true;
        }
        if !self.long {
            return false;
        }
        let (last, page) = (self.hits.len().saturating_sub(1), (self.view_h / ROW).max(1.0) as usize);
        let to = match vk as u16 {
            VK_UP => self.sel.saturating_sub(1),
            // on past the end where the service fell silent: it is asked again
            VK_DOWN | VK_TAB | VK_NEXT if self.sel >= last && self.state == 'x' => {
                self.ask_again();
                return true;
            }
            VK_DOWN | VK_TAB => self.sel + 1,
            VK_PRIOR => self.sel.saturating_sub(page),
            VK_NEXT => self.sel + page,
            VK_HOME => 0,
            VK_END => last,
            _ => return false,
        };
        self.sel = to.min(last);
        self.reveal();
        true
    }

    fn enter(&mut self, hover: Option<i32>, mods: Mods, cx: &mut Cx) {
        if self.menu.is_some() {
            match hover.filter(|&h| h >= MENU) {
                Some(h) => self.click(h, Button::Left, cx),
                None => self.menu = None,
            }
            return;
        }
        if self.long && self.hits.is_empty() {
            if self.state == 'x' {
                self.ask_again();
            }
            return; // there is nothing to open, and what looks for files is no command to run
        }
        let admin = mods.ctrl && mods.shift;
        let idx = (self.row_count() > 0).then_some(self.sel);
        self.act(idx, admin, cx);
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        if let Some(m) = &self.menu {
            // the keys walk the menu's rows, the rules skipped
            let rows: Vec<i32> = m.items.iter().enumerate().filter(|(_, a)| a.is_some()).map(|(i, _)| MENU + i as i32).collect();
            let at = from.and_then(|h| rows.iter().position(|&r| r == h));
            let k = match (dir, at) {
                (Dir::Up | Dir::Left, Some(k)) => k.saturating_sub(1),
                (Dir::Down | Dir::Right, Some(k)) => (k + 1).min(rows.len() - 1),
                (Dir::Last, _) => rows.len() - 1,
                _ => 0,
            };
            return rows.get(k).copied();
        }
        let n = self.row_count();
        if n == 0 || self.long {
            return None;
        }
        let i = match dir {
            Dir::Up | Dir::Left => self.sel.saturating_sub(1),
            Dir::Down | Dir::Right => (self.sel + 1).min(n - 1),
            Dir::First => 0,
            Dir::Last => n - 1,
        };
        Some(i as i32)
    }

    fn text(&mut self, ch: char, _cx: &mut Cx) {
        self.menu = None;
        let all = std::mem::replace(&mut self.focus_all, false);
        let mut q = std::mem::take(&mut self.query);
        match ch {
            '\u{1}' => self.focus_all = !q.is_empty(),
            '\u{7f}' => {
                if all {
                    q.clear();
                } else {
                    let end = q.trim_end().len();
                    q.truncate(q[..end].rfind(' ').map_or(0, |i| i + 1));
                }
            }
            '\u{8}' => {
                if all {
                    q.clear();
                } else {
                    q.pop();
                }
            }
            ch => {
                if all {
                    q.clear();
                }
                q.push(ch);
            }
        }
        self.query = q;
        (self.sel, self.scroll) = (0, 0.0);
        apps::find_loose_exes(&self.query);
        ask_files(&self.query);
        self.rebuild();
    }

    fn escape(&mut self) -> bool {
        if self.menu.take().is_some() {
            return true;
        }
        if self.query.is_empty() {
            return false;
        }
        if self.long { self.back() } else { self.clear() }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_file_comes_first_and_a_pinned_file_that_is_gone_shows_as_gone() {
        let files = vec![r"D:\Docs\Budget 2027.xlsx".to_string(),r"C:\a\Plan 2027.docx".to_string()];
        let pins = vec![r"D:\Docs\Budget 2027.xlsx".to_string(), r"E:\Old\Taxes 2027.pdf".to_string(), r"E:\Old\Other.pdf".to_string()];
        let there = |p: &str| (!p.starts_with('E')).then_some(false);
        let (hits, rest) = arrange("2027", files, &pins, PAGE, there, |_| 0);
        assert!(rest.is_empty());
        let got: Vec<(&str, bool)> = hits.iter().map(|h| (h.path.as_str(), h.gone)).collect();
        // the gone pin first (its name matches), then the pinned file, then the rest as ranked; a pin that does not match stays out
        assert_eq!(got, [(r"E:\Old\Taxes 2027.pdf", true), (r"D:\Docs\Budget 2027.xlsx", false), (r"C:\a\Plan 2027.docx", false)]);
    }

    #[test]
    fn a_content_search_is_the_long_list_and_a_growing_list_is_a_new_answer() {
        assert!(answers("text:needle", "text:needle") && answers("text:needle\u{1}r2", "text:needle"));
        assert!(!answers("text:needle2\u{1}r2", "text:needle") && !answers("", "text:needle"), "another query's answer is not this one's");
        assert_eq!((state_of("text:a\u{1}d3"), state_of("text:a")), (Some('d'), None));
        let on = |tag: &str, files: &[&str]| listed("text:needle", tag, files);
        // reading, nothing yet: only the line that says so; then the files above it
        let p = on("", &[]);
        assert!(p.note.is_none() && p.foot() == (say::reading(), true) && p.row_count() == 0);
        let p = on("text:needle\u{1}r2", &[r"C:\a\x.txt", r"C:\b\y.docx"]);
        assert!(p.foot() == (say::reading(), true) && matches!(p.row(1), Some(Row { run: Run::Open(p), .. }) if p == r"C:\b\y.docx"));
        assert_eq!(on("text:needle\u{1}d1", &[r"C:\a\x.txt"]).foot(), (say::end(), false));
        // none found: how to type one; no service: "Try again" and no such hint
        assert_eq!(on("text:needle\u{1}d0", &[]).note, Some((say::nothing(), HOW, false)));
        assert_eq!(on("text:needle\u{1}x0", &[]).note, Some((say::silent(), "", true)));
        // rs.exe could not be started without admin rights: the names found, and a line that says so
        assert_eq!(on("text:needle\u{1}n1", &[r"C:\a\needle.txt"]).foot().0, names_only());
        // no phrase yet: how to type one, in the box and in Start
        assert_eq!(listed("text:", "", &[]).note.map(|n| (n.1, n.2)), Some((HOW, false)));
        assert_eq!(text_note("text:").map(|n| n.1), Some(HOW));
        assert_eq!(text_note("notes"), None);
    }

    /// The long list of `query` when the last answer is `tag` with `files`. (`FILES` itself is every test's.)
    fn listed(query: &str, tag: &str, files: &[&str]) -> SearchPanel {
        let mut p = SearchPanel::blank(900.0);
        (p.query, p.long, p.all) = (query.into(), true, true);
        p.list(query, &Found::new(tag.into(), files.iter().map(|f| FileHit { path: f.to_string(), dir: false, gone: false }).collect()));
        p.layout();
        p
    }

    fn names(n: usize) -> Vec<String> {
        (0..n).map(|i| format!(r"C:\plans\plan {i}.txt")).collect()
    }

    #[test]
    fn the_selection_and_the_scroll_stay_where_they_are_when_a_page_is_added() {
        let (files, more) = (names(48), 'm');
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let mut p = listed("plan", &tag("plan", more, 24), &files[..24]);
        assert!(!p.wants_more() && p.view_h == 9.0 * ROW, "nine rows on this screen, the end is far");
        let press = |p: &mut SearchPanel, vk: u16| assert!(p.key(u32::from(vk), &mut Cx::default()));
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_END, VK_HOME, VK_NEXT, VK_UP};
        press(&mut p, VK_NEXT);
        press(&mut p, VK_NEXT);
        press(&mut p, VK_DOWN);
        press(&mut p, VK_DOWN);
        press(&mut p, VK_DOWN);
        assert!(p.sel == 21 && p.wants_more(), "three rows from the end the next page is due");
        let (sel, scroll) = (p.sel, p.scroll);
        // while it loads, and when it is there
        for (state, n) in [('l', 24), ('d', 48)] {
            let hits = files[..n].iter().map(|f| FileHit { path: f.to_string(), dir: false, gone: false }).collect();
            p.list("plan", &Found::new(tag("plan", state, n), hits));
            p.layout();
            assert!((p.sel, p.scroll, p.wants_more()) == (sel, scroll, false));
        }
        press(&mut p, VK_END);
        assert!(p.sel == 47 && p.scroll == p.scroll_max(), "the line that says it is the end shows too");
        press(&mut p, VK_UP);
        press(&mut p, VK_HOME);
        assert!(p.sel == 0 && p.scroll == 0.0);
        // the wheel turns under a pointer that rests: the row that came under it is the selected one
        p.wheel(100.0, LIST_TOP + 10.0, false);
        assert_eq!((p.sel, p.scroll), (2, 2.0 * ROW));
        assert_eq!(p.hit(100.0, LIST_TOP + 10.0), Some(2));
        assert_eq!(p.hit(100.0, LIST_TOP + p.view_h + 4.0), None, "a row that is scrolled out cannot be clicked");
    }

    #[test]
    fn an_older_querys_answer_never_stands_in_a_newer_ones_list() {
        // an answer that comes late is not put at all
        publish(FILE_GEN.load(std::sync::atomic::Ordering::Relaxed).wrapping_add(1000), |_| panic!("put"));
        // and what is stored for another query is not listed: the list waits, at the height it had
        let mut p = listed("plan", "plan\u{1}m2", &[r"C:\plan.txt", r"C:\plan 2.txt"]);
        let h = p.view_h;
        p.query = "plan 2".into();
        p.list("plan 2", &Found::new("plan\u{1}m2".into(), vec![FileHit { path: r"C:\plan.txt".into(), dir: false, gone: false }]));
        p.layout();
        assert!((p.row_count(), p.state, p.view_h) == (0, 'p', h) && !p.wants_more());
    }

    #[test]
    fn the_long_list_says_when_the_service_is_silent_and_when_nothing_is_found() {
        assert_eq!(listed("plan", "plan\u{1}x0", &[]).note, Some((say::silent(), "", true)));
        assert_eq!(listed("plan", "plan\u{1}d0", &[]).note, Some((say::nothing(), say::part_of_name(), false)));
        assert_eq!(listed("p", "", &[]).note, Some((say::nothing(), say::part_of_name(), false)), "one letter is not asked for");
        // the files that are there stay when only the next page did not come
        let p = listed("plan", "plan\u{1}x1", &[r"C:\plan.txt"]);
        assert!(p.note.is_none() && p.foot() == (say::silent(), false) && p.row_count() == 1);
    }

    #[test]
    fn an_answer_is_looked_up_a_page_at_a_time() {
        let mut rest = names(60);
        let looked = std::cell::Cell::new(0);
        let there = |p: &str| {
            looked.set(looked.get() + 1);
            (!p.contains("plan 3.")).then_some(false)
        };
        let hits = look_up(&mut rest, PAGE, there);
        assert_eq!((hits.len(), looked.get(), rest.len()), (24, 25, 35), "one name was gone, the next took its place");
        let mut f = Found { tag: String::new(), hits, rest, more: Vec::new() };
        f.settle("plan", true);
        assert_eq!(f.tag, "plan\u{1}m24");
        f.rest.clear();
        f.settle("plan", true);
        assert_eq!(f.tag, "plan\u{1}d24");
        f.settle("plan", false);
        assert_eq!(f.tag, "plan\u{1}x24");
    }

    #[test]
    fn show_all_stays_when_the_other_rows_do_not_fit() {
        let row = |run: Run| Row { name: String::new(), sub: String::new(), action: "", glyph: Glyph::Path(FILE), run };
        let rows = |n: usize| (0..n).map(|_| row(Run::Cmd("x".into()))).collect::<Vec<_>>();
        let files = |n: usize| rows(n).into_iter().chain([row(Run::All)]).collect::<Vec<_>>();
        let shown = |max: usize| {
            let mut g = vec![Group { title: "apps", rows: rows(3) }, Group { title: "files", rows: files(3) }, Group { title: "settings", rows: rows(3) }];
            fit(&mut g, max);
            let all = g.iter().any(|g| matches!(g.rows.last(), Some(Row { run: Run::All, .. })));
            (g.iter().map(|g| g.rows.len()).collect::<Vec<_>>(), all)
        };
        assert_eq!(shown(13), (vec![3, 4, 3], true));
        assert_eq!(shown(8), (vec![3, 4, 1], true));
        assert_eq!(shown(5), (vec![3, 2], true));
        assert_eq!(shown(3), (vec![2, 1], true));
    }

    #[test]
    fn a_typed_command_is_split_into_the_program_and_its_arguments() {
        let there = |p: &str| matches!(p, r"C:\Program Files\x\y.exe" | r"C:\a b\c");
        let sp = |s: &str| split_command(s, there);
        assert_eq!(sp(r"notepad C:\a.txt"), ("notepad".into(), r"C:\a.txt".into()));
        assert_eq!(sp("cmd"), ("cmd".into(), String::new()));
        assert_eq!(sp(r#""C:\Program Files\x\y.exe" /s -q"#), (r"C:\Program Files\x\y.exe".into(), "/s -q".into()));
        assert_eq!(sp(r"C:\Program Files\x\y.exe /s"), (r"C:\Program Files\x\y.exe".into(), "/s".into()));
        assert_eq!(sp(r"C:\a b\c"), (r"C:\a b\c".into(), String::new()), "an existing path is whole");
        assert_eq!(sp("ms-settings:network-wifi"), ("ms-settings:network-wifi".into(), String::new()));
        assert_eq!(sp("https://example.test/a b"), ("https://example.test/a b".into(), String::new()));
        assert_eq!(sp("  ping  -n 1 localhost "), ("ping".into(), "-n 1 localhost".into()));
    }

    #[test]
    fn an_empty_field_lists_commands_and_recent_files_and_a_miss_offers_to_run_what_was_typed() {
        let mut p = SearchPanel::with_query(900.0, "", Vec::new(), Vec::new());
        assert!(p.row_count() >= 1, "the commands are listed");
        p.query = "zzzzqq nothing".into();
        *FILES.lock().unwrap() = Found::new(String::new(), Vec::new());
        p.rebuild();
        assert_eq!(p.row_count(), 0);
        assert!(p.run_row.is_some(), "a row to run the typed command");
    }

    #[test]
    fn the_list_never_reaches_below_the_screen() {
        let p = SearchPanel::with_query(900.0, "", Vec::new(), Vec::new());
        assert!(TOP + p.max_height() <= 900.0, "{}", p.max_height());
        assert_eq!(p.max_rows, 10);
        // the long list: nine rows, fewer on a low screen (1366x768 at 150 % is 512 high)
        for (screen, rows) in [(1080.0, 9.0), (900.0, 9.0), (768.0, 8.0), (680.0, 6.0), (512.0, 3.0)] {
            let mut p = SearchPanel::blank(screen);
            (p.query, p.long) = ("plan".into(), true);
            p.list("plan", &Found::new("plan".into(), names(40).into_iter().map(|path| FileHit { path, dir: false, gone: false }).collect()));
            p.layout();
            assert_eq!(p.view_h, rows * ROW, "{screen}");
            assert!(TOP + p.height <= screen && p.height <= p.max_height(), "{screen}: {}", p.height);
        }
    }

    #[test]
    fn a_typed_command_is_elevated_only_when_asked_and_its_arguments_are_passed_one_by_one() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // with arguments and no Ctrl+Shift: the user's own token, never the shell's "open" with the bar's
        assert_eq!(start_of("ping.exe".into(), "1.1.1.1 -n 3", false), Start::User("ping.exe".into(), s(&["1.1.1.1", "-n", "3"])));
        assert_eq!(start_of("cmd.exe".into(), "", false), Start::Open("cmd.exe".into()));
        assert_eq!(start_of("cmd.exe".into(), "/k dir", true), Start::Admin("cmd.exe".into(), "/k dir".into()));
        assert_eq!(start_of("cmd.exe".into(), "", true), Start::Admin("cmd.exe".into(), String::new()));
        assert_eq!(split_args(r#"-a  "C:\My Files\a b.txt" x"y z" """#), s(&["-a", r"C:\My Files\a b.txt", "xy z", ""]));
        assert_eq!(split_args("   "), Vec::<String>::new());
    }

    #[test]
    fn settings_match_in_any_language() {
        let names = |q: &str| settings(q).into_iter().map(|r| r.name).collect::<Vec<_>>();
        assert_eq!(names("bluetooth").len(), 1);
        assert!(!names("night").is_empty() && !names("ночной").is_empty());
        assert!(names("qqqq").is_empty());
    }
}
