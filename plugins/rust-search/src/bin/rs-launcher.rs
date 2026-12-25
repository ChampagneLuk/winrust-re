// Alt+Space opens a search card; results come from the `rs --serve` services (one pipe per drive).
// Type to search, Up/Down (or mouse) to pick, Enter to open, Ctrl+Enter to show in Explorer, Esc to close.
// `rs-launcher --autostart` registers it to start at logon.
//
// Everything is drawn by hand into one back buffer (GDI+ for the anti-aliased shapes, GDI for ClearType
// text), so the window can animate: fade + slide on show, a selection highlight that glides between
// rows, and a height that eases as results come and go.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "../regsweep.rs"]
mod regsweep;
#[path = "../run.rs"]
mod run;
#[path = "rs-launcher/clip.rs"]
mod clip;
#[path = "rs-launcher/edit.rs"]
mod edit;
#[path = "rs-launcher/menu.rs"]
mod menu;
#[path = "rs-launcher/paint.rs"]
mod paint;
#[path = "rs-launcher/purge.rs"]
mod purge;
#[path = "rs-launcher/render.rs"]
mod render;
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::*,
        GdiPlus::{
            FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipFillPath,
            GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, GpBrush, GpGraphics, GpPath, GpSolidFill, SmoothingModeAntiAlias,
        },
    },
    Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOERRORUI, FOF_SILENT, SHFILEINFOW, SHFILEOPSTRUCTW, SHFileOperationW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
            ShellExecuteW,
        },
        WindowsAndMessaging::*,
    },
};

type Rgb = (u8, u8, u8);
// Colours of the WinRust style the topbar gear picks (normal, terminal, dock, tiling): the same palette as the bar.
use winrust_common::style::{pal, ui_face};
use menu::*;
use paint::*;
use purge::*;
fn cr(c: u32) -> Rgb {
    (c as u8, (c >> 8) as u8, (c >> 16) as u8)
}
fn mixc(a: u32, b: u32, t: f32) -> u32 {
    let ch = |sh: u32| (((a >> sh) & 255) as f32 + ((((b >> sh) & 255) as f32) - ((a >> sh) & 255) as f32) * t) as u32;
    ch(0) | ch(8) << 8 | ch(16) << 16
}
fn c_bg() -> Rgb {
    cr(pal().bg)
}
fn c_border() -> Rgb {
    cr(pal().line)
}
fn c_sel() -> Rgb {
    cr(pal().active)
}
/// The selected text of the input (Ctrl+A).
fn c_hl() -> Rgb {
    cr(mixc(pal().bg, pal().accent, 0.4))
}
fn c_accent() -> Rgb {
    cr(pal().accent)
}
fn c_text() -> Rgb {
    cr(pal().text)
}
fn c_dim() -> Rgb {
    cr(pal().dim)
}
fn c_faint() -> Rgb {
    cr(mixc(pal().dim, pal().bg, 0.4))
}
fn c_menu_bg() -> Rgb {
    cr(mixc(pal().bg, pal().line, 0.5))
}
fn c_menu_hot() -> Rgb {
    cr(pal().active)
}

// logical pixels; multiplied by the screen scale when used
const W: i32 = 680;
const INPUT_H: i32 = 64;
const ROW_H: i32 = 52;
const PAD: i32 = 8;
const FOOT_H: i32 = 34;
const MAX_ROWS: usize = 7; // fewer on a low screen: `rows_that_fit`
const RADIUS: i32 = 14;

const T_DEBOUNCE: usize = 1;
const T_ANIM: usize = 2;
const T_CARET: usize = 3;

const F_INPUT: usize = 0;
const F_NAME: usize = 1;
const F_PATH: usize = 2;
const F_ICON: usize = 3;
const F_HINT: usize = 4;

/// What the search is doing, for the words under the rows or in their place.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Doing {
    #[default]
    Done,
    /// The answer to what was typed is not there yet.
    Asking,
    /// A content search reads files; its rows come as they are found.
    Reading,
    /// The next page of the drives that have one is asked for.
    Paging,
    /// No service answered.
    Silent,
}

#[derive(Default)]
struct St {
    scale: f32,
    round_with_region: bool, // DWM could not round the corners (Windows 10): clip with a region instead
    fonts: [isize; 5],
    text: Vec<u16>,
    results: Vec<String>,
    more: winrust_common::search::More, // drives with names past the rows shown, and where each goes on
    doing: Doing,
    fit: usize, // rows shown at once
    top: usize, // first visible result
    sel: usize,
    sel_f: f32, // animated selection row, relative to `top`
    height: f32,
    th: f32, // target height
    alpha: f32,
    ta: f32, // target alpha
    slide: f32,
    x: i32,
    y: i32,
    last: Option<Instant>,
    caret: bool,
    all: bool, // Ctrl+A: the whole input is selected (edit.rs)
    mouse: (i32, i32),
    icons: HashMap<String, isize>,
    rename: Option<String>, // full path being renamed in the input box
    saved: Vec<u16>,        // the search text to restore when the rename ends
    busy: bool,             // a dialog is up: losing focus must not close the card
    menu: Option<MenuSt>,
    purge: Option<Purge>,
    run: bool,              // Run mode (Win+R through the topbar): rows are commands, Enter starts the selected one
    run_src: Vec<run::Src>, // where each row of `results` comes from, in Run mode
    programs: Vec<String>,  // what Run can start by name (PATH, App Paths, installed apps): read when Run mode opens
    apps: Vec<(String, String)>, // the installed apps and what opens each (run::apps)
    ime: Option<(i32, i32, i32)>, // (caret x, composition y, candidate y) for the TSF fallback, see `place_ime`
}
thread_local!(static ST: RefCell<St> = RefCell::new(St::default()));

// Keep borrows short: window messages re-enter the proc, so never call Win32 from inside `f`.
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R {
    ST.with(|s| f(&mut s.borrow_mut()))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn rgb(c: Rgb) -> u32 {
    c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16
}
fn argb(c: Rgb) -> u32 {
    0xff00_0000 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}


fn is_app(path: &str) -> bool {
    let l = path.to_lowercase();
    l.ends_with(".lnk") && l.contains("\\start menu\\programs\\")
}

/// (title, subtitle) for a result row.
fn labels(path: &str) -> (String, String) {
    use winrust_common::t;
    let (dir, file) = path.rsplit_once('\\').unwrap_or(("", path));
    if is_app(path) {
        (
            file.trim_end_matches(".lnk").trim_end_matches(".LNK").to_string(),
            t!("Приложение", "Application", ja: "アプリケーション", pt: "Aplicativo", zh: "应用").into(),
        )
    } else {
        (file.to_string(), dir.to_string())
    }
}

/// (title, subtitle) for a Run mode row.
fn run_labels(line: &str, src: Option<run::Src>) -> (String, String) {
    use winrust_common::t;
    let desc = |i: usize| {
        t!(run::KNOWN[i].1, run::KNOWN[i].2, ja: run::KNOWN[i].3, pt: run::KNOWN[i].4, zh: run::KNOWN[i].5)
    };
    let known = run::describe(line).map(desc); // a typed or recent command we know gets its description too
    match src {
        Some(run::Src::Typed) => (line.to_string(), known.unwrap_or(t!("Выполнить", "Run", ja: "実行", pt: "Executar", zh: "运行")).into()),
        Some(run::Src::Folder) => {
            let (dir, name) = line.trim_end_matches('\\').rsplit_once('\\').unwrap_or(("", line));
            (format!("{name}{}", if line.ends_with('\\') { "\\" } else { "" }), dir.to_string())
        }
        Some(run::Src::Known(i)) => (line.to_string(), desc(i).into()),
        Some(run::Src::Program) => (line.to_string(), t!("Программа", "Program", ja: "プログラム", pt: "Programa", zh: "程序").into()),
        _ => (line.to_string(), known.map_or(t!("Недавнее", "Recent", ja: "最近", pt: "Recentes", zh: "最近").into(), |d| format!("{}  \u{00B7}  {d}", t!("Недавнее", "Recent", ja: "最近", pt: "Recentes", zh: "最近")))),
    }
}

/// How many rows fit between the card's top `y` and the bottom of the work area (pixels), its foot counted.
fn rows_that_fit(y: i32, bottom: i32, scale: f32) -> usize {
    let room = (bottom - y) as f32 / scale - (INPUT_H + PAD + FOOT_H + 8) as f32;
    ((room / ROW_H as f32).max(0.0) as usize).clamp(3, MAX_ROWS)
}

fn target_height(s: &St) -> f32 {
    let p = |v: i32| v as f32 * s.scale;
    let rows = s.results.len().clamp(1, s.fit.max(1)) as i32;
    let base = if s.text.is_empty() && s.results.is_empty() { p(INPUT_H) } else { p(INPUT_H + PAD + rows * ROW_H + if s.results.is_empty() { PAD } else { FOOT_H }) };
    if s.purge.is_some() {
        p(INPUT_H + PAD + PANEL_H)
    } else if let Some(m) = &s.menu {
        base.max(p(INPUT_H + PAD + MENU_PAD * 2 + m.len as i32 * MENU_ITEM_H + 6))
    } else {
        base
    }
}

unsafe fn start_anim(h: HWND) {
    SetTimer(h, T_ANIM, 15, None);
}

const WM_PROGRAMS: u32 = WM_APP + 11;
type Programs = (Vec<String>, Vec<(String, String)>);
static PROGRAMS: std::sync::Mutex<Option<Programs>> = std::sync::Mutex::new(None);

/// Reads what Run can start by name (PATH, App Paths) on a thread of its own: a slow folder on PATH (a network share) must never
/// delay the card. The suggestions use the previous list until this one is in; at most one scan runs, across reopens.
fn refresh_programs(h: HWND) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) {
        return;
    }
    let hw = h as isize;
    let started = std::thread::Builder::new().spawn(move || {
        let (mut names, apps) = (run::programs(), run::apps());
        names.extend(apps.iter().map(|a| a.0.clone())); // suggested like any program, after the ones with a command
        names.sort_by_cached_key(|s| s.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        *PROGRAMS.lock().unwrap() = Some((names, apps));
        BUSY.store(false, Relaxed);
        unsafe { PostMessageW(hw as HWND, WM_PROGRAMS, 0, 0) };
    });
    if started.is_err() {
        BUSY.store(false, Relaxed);
    }
}

unsafe fn show(h: HWND, run: bool) {
    let (x, y, bottom) = {
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let w = st(|s| (W as f32 * s.scale) as i32);
        (mi.rcWork.left + (mi.rcWork.right - mi.rcWork.left - w) / 2, mi.rcWork.top + (mi.rcWork.bottom - mi.rcWork.top) / 5, mi.rcWork.bottom)
    };
    QUERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst); // an answer still in flight from before the card was closed is stale
    st(|s| {
        s.text.clear();
        s.all = false;
        (s.more, s.doing, s.fit) = (vec![], Doing::Done, rows_that_fit(y, bottom, s.scale));
        s.run = run;
        // Run mode opens on the recent history; search starts empty
        (s.results, s.run_src) = if run { run::suggest("", &run::history(), &[]).into_iter().unzip() } else { (vec![], vec![]) };
        (s.rename, s.menu) = (None, None);
        if matches!(s.purge, Some(Purge::Confirm { .. })) {
            s.purge = None;
        }
        (s.top, s.sel, s.sel_f, s.caret) = (0, 0, 0.0, true);
        s.th = target_height(s);
        (s.height, s.alpha, s.ta, s.slide, s.x, s.y, s.last) = (s.th, 0.0, 1.0, 16.0 * s.scale, x, y, None);
    });
    let (w, hgt, slide) = st(|s| ((W as f32 * s.scale) as i32, s.height as i32, s.slide as i32));
    SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
    SetWindowPos(h, HWND_TOPMOST, x, y + slide, w, hgt, SWP_SHOWWINDOW);
    winrust_common::fg::force(h); // a plain SetForegroundWindow may be refused: the card shows, typing goes elsewhere (#72)
    place_ime(h); // before the first keystroke: an IME turned on inside the card must not fall back to (0, 0)
    SetTimer(h, T_CARET, 530, None);
    start_anim(h);
    if run {
        refresh_programs(h); // new installs show up a moment after the card
    }
}

unsafe fn hide(h: HWND) {
    QUERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst); // stops a content search nobody waits for
    winrust_common::content::release(); // its cache is hundreds of MB: not kept while the card is hidden
    st(|s| s.ta = 0.0);
    start_anim(h);
}

fn ease(v: &mut f32, target: f32, k: f32, eps: f32, moving: &mut bool) {
    *v += (target - *v) * k;
    if (*v - target).abs() < eps {
        *v = target;
    } else {
        *moving = true;
    }
}

unsafe fn step(h: HWND) {
    let (alpha, x, y, w, hgt, moving, gone, region) = st(|s| {
        let now = Instant::now();
        let dt = s.last.map_or(0.016, |l| (now - l).as_secs_f32()).min(0.05);
        s.last = Some(now);
        // with nothing moving every value is at its end on the first tick
        let still = winrust_common::style::anim() == winrust_common::style::Anim::Off;
        let (k, ks) = if still { (1.0, 1.0) } else { (1.0 - (-dt * 20.0).exp(), 1.0 - (-dt * 32.0).exp()) };
        let mut moving = false;
        let want_row = (s.sel - s.top) as f32;
        ease(&mut s.alpha, s.ta, k, 0.004, &mut moving);
        ease(&mut s.height, s.th, k, 0.6, &mut moving);
        ease(&mut s.slide, 0.0, k, 0.6, &mut moving);
        ease(&mut s.sel_f, want_row, ks, 0.01, &mut moving);
        let gone = s.ta == 0.0 && s.alpha == 0.0;
        (s.alpha, s.x, s.y + s.slide as i32, (W as f32 * s.scale) as i32, s.height.round() as i32, moving, gone, s.round_with_region)
    });
    SetLayeredWindowAttributes(h, 0, (alpha * 255.0).round() as u8, LWA_ALPHA);
    // no z-order change: show() put the card on top, and raising it every frame covered the IME candidate list (#138)
    SetWindowPos(h, null_mut(), x, y, w, hgt, SWP_NOACTIVATE | SWP_NOZORDER);
    if region {
        let r = (RADIUS as f32 * st(|s| s.scale)) as i32 * 2;
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, w + 1, hgt + 1, r, r), 1);
    }
    InvalidateRect(h, null(), 0);
    if gone {
        ShowWindow(h, SW_HIDE);
        KillTimer(h, T_ANIM);
        KillTimer(h, T_CARET);
    } else if !moving {
        KillTimer(h, T_ANIM);
    }
}

// The pipe query runs on a worker thread: a service that is slow or stuck must never freeze the card
// (Windows killed the launcher once for exactly that). Only the newest query's answer is applied.
const WM_RESULTS: u32 = WM_APP + 8;
static QUERY_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ANSWER: std::sync::Mutex<Option<Answer>> = std::sync::Mutex::new(None);

struct Answer {
    seq: u64,
    rows: Vec<String>,
    more: winrust_common::search::More,
    doing: Doing, // what goes on after it
    append: bool, // a further page: its rows go under the ones shown
}

/// Hands rows to the window, unless the user has typed past them.
fn post_answer(hw: isize, seq: u64, rows: Vec<String>, more: winrust_common::search::More, doing: Doing, append: bool) {
    let mut a = ANSWER.lock().unwrap();
    if QUERY_SEQ.load(std::sync::atomic::Ordering::SeqCst) == seq {
        *a = Some(Answer { seq, rows, more, doing, append });
        unsafe { PostMessageW(hw as HWND, WM_RESULTS, 0, 0) };
    }
}

unsafe fn refresh(h: HWND) {
    use std::sync::atomic::Ordering::SeqCst;
    let q = st(|s| String::from_utf16_lossy(&s.text));
    let seq = QUERY_SEQ.fetch_add(1, SeqCst) + 1;
    if q.trim().is_empty() {
        return apply_results(h, vec![]);
    }
    let hw = h as isize;
    if q.trim_start().starts_with(winrust_common::content::PREFIX) {
        return search_text(hw, seq, q);
    }
    std::thread::spawn(move || {
        let (rows, more, answered) = winrust_common::search::ask_all_paged(&q);
        post_answer(hw, seq, rows, more, if answered { Doing::Done } else { Doing::Silent }, false);
    });
}

/// The selection near the last row: the next page of every drive that has one is asked for, off the UI thread.
fn next_page(h: HWND) {
    let Some((q, more)) = st(|s| {
        let near = s.doing != Doing::Paging && !s.more.is_empty() && s.rename.is_none() && s.sel + MAX_ROWS >= s.results.len();
        near.then(|| {
            s.doing = Doing::Paging;
            (String::from_utf16_lossy(&s.text), s.more.clone())
        })
    }) else {
        return;
    };
    let (hw, seq) = (h as isize, QUERY_SEQ.load(std::sync::atomic::Ordering::SeqCst));
    std::thread::spawn(move || {
        let (rows, more, answered) = winrust_common::search::ask_all_next(&q, &more);
        post_answer(hw, seq, rows, more, if answered { Doing::Done } else { Doing::Silent }, true);
    });
}

/// Asks again when no service answered and there is nothing to show: Enter or a click on the words that say so.
unsafe fn ask_again(h: HWND) -> bool {
    let again = st(|s| s.results.is_empty() && s.doing == Doing::Silent && s.rename.is_none());
    if again {
        st(|s| s.doing = Doing::Asking);
        refresh(h);
        InvalidateRect(h, null(), 0);
    }
    again
}

/// `text:phrase [*.ext] [C:\folder]`: the files that hold the phrase. Reading files takes seconds (minutes the first time over
/// cold files), so the matches are shown as they are found, and a query typed past or a card closed stops the reading.
fn search_text(hw: isize, seq: u64, q: String) {
    use std::sync::atomic::Ordering::SeqCst;
    let Some(query) = winrust_common::content::parse(&q) else { return unsafe { apply_results(hw as HWND, vec![]) } };
    std::thread::spawn(move || {
        let post = |res: Vec<String>, doing: Doing| post_answer(hw, seq, res, vec![], doing, false);
        post(vec![], Doing::Reading);
        let res = winrust_common::content::search(&query, || QUERY_SEQ.load(SeqCst) == seq, |sofar| post(sofar.to_vec(), Doing::Reading));
        let doing = if res.is_some() { Doing::Done } else { Doing::Silent };
        post(res.unwrap_or_default(), doing);
    });
}

unsafe fn apply_results(h: HWND, res: Vec<String>) {
    st(|s| {
        // a content search adds rows under the old ones: the selection must not jump back
        let grown = !s.results.is_empty() && res.starts_with(&s.results);
        s.results = res;
        (s.more, s.doing) = (vec![], Doing::Done);
        if !grown {
            s.menu = None;
            (s.top, s.sel, s.sel_f) = (0, 0, 0.0);
        }
        s.th = target_height(s);
    });
    start_anim(h);
}

unsafe fn open(h: HWND, reveal: bool) {
    if ask_again(h) {
        return;
    }
    if st(|s| s.run) {
        let Some(line) = st(|s| s.results.get(s.sel).cloned()) else { return };
        return run_selected(h, &line, reveal && GetKeyState(VK_SHIFT as i32) < 0); // Ctrl+Shift+Enter: as administrator
    }
    let Some(p) = st(|s| if s.rename.is_some() { None } else { s.results.get(s.sel).cloned() }) else { return };
    AllowSetForegroundWindow(ASFW_ANY); // while we are still in front: what opens may take the foreground (#272)
    hide(h);
    if reveal {
        winrust_common::reveal(&p);
    } else {
        // what is opened from here ranks higher in every search next time (#960); the file is replaced off the UI thread
        let key = winrust_common::usage::key(&p);
        std::thread::spawn(move || winrust_common::usage::bump(&key));
        open_path(p);
    }
}

/// Opens a search result off the UI thread: without Explorer as the shell the folder verb could hang for half a minute
/// and end in "class not registered", the launcher frozen meanwhile (#255). Folders go to our file manager when it is
/// installed; the rest (and folders without it) through the shell, on a thread of their own.
fn open_path(p: String) {
    use windows_sys::Win32::{
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
    };
    std::thread::spawn(move || unsafe {
        if std::path::Path::new(&p).is_dir()
            && let Some(fm) = winrust_common::installed(r"rust-explorer\rust-explorer.exe")
            && std::process::Command::new(fm).arg(&p).spawn().is_ok()
        {
            return;
        }
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0; // shell handlers want an STA
        let file = wide(&p);
        let mut ei: SHELLEXECUTEINFOW = zeroed();
        ei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        ei.fMask = SEE_MASK_NOASYNC; // this thread ends right after: the shell must finish before it does
        // Null verb invokes the default shell association (`cplopen` for `.cpl`, which has no `open` verb).
        ei.lpVerb = null();
        ei.lpFile = file.as_ptr();
        ei.nShow = SW_SHOWNORMAL;
        ShellExecuteExW(&mut ei);
        if com {
            CoUninitialize();
        }
    });
}

/// Run mode: starts the selected row (the typed text unless another row was picked), from the user's folder
/// like the Windows Run box. Only what started goes into the history.
unsafe fn run_selected(h: HWND, line: &str, admin: bool) {
    let (mut file, mut args) = run::split_cmd(&run::expand(line), |p| std::path::Path::new(p).exists());
    // a whole line of several words that is an installed app's name is that app: "Git Bash" is not `git` with "Bash"
    if let Some(row) = line.trim().contains(' ').then(|| st(|s| run::app_row(line, &s.apps).map(String::from))).flatten() {
        (file, args) = (row, String::new());
    }
    if admin && !run::can_admin(&file) {
        return; // a URL, a folder, a document or a Store app has nothing to elevate: the card stays
    }
    AllowSetForegroundWindow(ASFW_ANY); // what starts may come to the front (#272)
    hide(h);
    let store = file.starts_with(run::APPS_FOLDER) && file.contains('!');
    if store {
        let line = line.to_string();
        std::thread::spawn(move || {
            if run::activate(&file[run::APPS_FOLDER.len()..]) {
                run::remember(&line);
            } else {
                not_found(&file);
            }
        });
        return;
    }
    let Err(error) = start(&file, &args, admin, 0) else { return run::remember(line) };
    if error == ERROR_CANCELLED {
    } else if error == ERROR_FILE_NOT_FOUND {
        // no command of that name: perhaps an installed app has it, the whole line, exactly (#1315). The list is read anew,
        // off the window's thread.
        let line = line.to_string();
        std::thread::spawn(move || {
            let apps = run::apps();
            let started = run::app_row(&line, &apps).is_some_and(|row| match row.strip_prefix(run::APPS_FOLDER) {
                Some(id) => !admin && run::activate(id),
                None => unsafe { start_on_thread(row, admin) },
            });
            if started {
                run::remember(&line);
            } else {
                not_found(&file);
            }
        });
    } else if admin {
        // elevation failed for a reason of its own (not "the name is wrong"): say what Windows says
        note(&format!("{file}\n{}", std::io::Error::from_raw_os_error(error as i32)), MB_ICONERROR);
    } else {
        not_found(&file);
    }
}

/// Starts `file` from the user's folder; the Windows error when it did not start.
unsafe fn start(file: &str, args: &str, admin: bool, flags: u32) -> Result<(), u32> {
    use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW, ShellExecuteExW};
    let verb = admin.then(|| wide("runas"));
    let (file_w, args_w, dir_w) = (wide(file), wide(args), wide(&std::env::var("USERPROFILE").unwrap_or_default()));
    let mut ei: SHELLEXECUTEINFOW = zeroed();
    ei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    ei.fMask = SEE_MASK_FLAG_NO_UI | flags;
    // Null verb invokes the default shell association (`cplopen` for `.cpl`, which has no `open` verb).
    ei.lpVerb = verb.as_ref().map_or(null(), |v| v.as_ptr());
    ei.lpFile = file_w.as_ptr();
    ei.lpParameters = if args.is_empty() { null() } else { args_w.as_ptr() };
    ei.lpDirectory = dir_w.as_ptr();
    ei.nShow = SW_SHOWNORMAL;
    if ShellExecuteExW(&mut ei) != 0 { Ok(()) } else { Err(GetLastError()) }
}

/// `start` on a thread that ends right after: an STA for the shell's handlers, and the shell finishes before it returns.
unsafe fn start_on_thread(file: &str, admin: bool) -> bool {
    use windows_sys::Win32::{
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::Shell::SEE_MASK_NOASYNC,
    };
    let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
    let started = start(file, "", admin, SEE_MASK_NOASYNC).is_ok();
    if com {
        CoUninitialize();
    }
    started
}

fn not_found(file: &str) {
    note(&winrust_common::tf!("Не удалось найти «{}». Проверьте имя и попробуйте ещё раз.", "Windows cannot find '{}'. Make sure you typed the name correctly, and then try again.", ja: "Windows が '{}' を見つけられません。名前が正しいか確認して、もう一度お試しください。", pt: "O Windows não encontrou '{}'. Verifique se digitou o nome corretamente e tente novamente.", zh: "Windows 找不到“{}”。请检查名称拼写是否正确，然后重试。", file), MB_ICONERROR);
}
fn move_sel(delta: isize) {
    st(|s| {
        if s.results.is_empty() || s.rename.is_some() {
            return;
        }
        s.sel = (s.sel as isize + delta).clamp(0, s.results.len() as isize - 1) as usize;
        if s.sel >= s.top + s.fit {
            s.top = s.sel + 1 - s.fit;
        }
        if s.sel < s.top {
            s.top = s.sel;
        }
    });
}

fn row_at(y: i32) -> Option<usize> {
    st(|s| {
        let rel = y as f32 - (INPUT_H + PAD) as f32 * s.scale;
        let row = (rel / (ROW_H as f32 * s.scale)).floor();
        (s.purge.is_none() && rel >= 0.0 && (row as usize) < s.fit && s.top + (row as usize) < s.results.len()).then(|| s.top + row as usize)
    })
}

unsafe fn on_char(h: HWND, c: u16) {
    if c >= 0x20 && c != 0x7f && st(|s| s.menu.is_none() && s.purge.is_none()) {
        st(|s| edit::type_char(&mut s.text, &mut s.all, c));
        text_changed(h);
    }
}

unsafe fn backspace(h: HWND, word: bool) {
    st(|s| {
        edit::backspace(&mut s.text, &mut s.all, word);
        s.caret = true;
    });
    text_changed(h);
}

unsafe fn text_changed(h: HWND) {
    st(|s| {
        s.all = false;
        if s.rename.is_none() {
            s.more.clear(); // the further pages were of the older words
        }
        // the answer on its way is dropped below
        s.doing = if s.run || s.rename.is_some() || s.text.is_empty() { Doing::Done } else { Doing::Asking };
    });
    QUERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst); // any answer still in flight is for older text
    if st(|s| s.rename.is_some()) {
        // editing a file name: the results must stay put
    } else if st(|s| s.run) {
        // Run mode: history and folder entries are local and quick, no service to ask
        let (res, src): (Vec<_>, Vec<_>) = st(|s| run::suggest(&String::from_utf16_lossy(&s.text), &run::history(), &s.programs)).into_iter().unzip();
        apply_results(h, res);
        st(|s| s.run_src = src);
    } else if st(|s| s.text.is_empty()) {
        KillTimer(h, T_DEBOUNCE);
        st(|s| {
            s.results.clear();
            (s.top, s.sel, s.sel_f) = (0, 0, 0.0);
            s.th = target_height(s);
        });
        start_anim(h);
    } else {
        SetTimer(h, T_DEBOUNCE, 70, None); // wait for a pause in typing before asking
    }
    ime_follow(h); // the caret moved with the text: keep the candidate list under it
    InvalidateRect(h, null(), 0);
}

/// The fonts of the current WinRust style.
unsafe fn make_fonts() {
    let scale = st(|s| s.scale);
    let font = |px: i32, weight: i32, face: &str| {
        CreateFontW(-((px as f32 * scale).round() as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, wide(face).as_ptr()) as isize
    };
    let face = ui_face();
    let fonts = [font(22, 400, face), font(16, 600, face), font(13, 400, face), font(20, 400, winrust_common::style::icon_face()), font(12, 400, face)];
    for f in st(|s| std::mem::replace(&mut s.fonts, fonts)) {
        if f != 0 {
            DeleteObject(f as _);
        }
    }
}

/// Fonts and frame of the current WinRust style: at start, and again when the topbar broadcasts a style change.
unsafe fn apply_style(main: HWND) {
    make_fonts();
    // Windows 11: rounded corners, dark frame, border colour. Windows 10 rejects the corner attribute: round with a region.
    let (round, dark, border) = (2i32, 1i32, rgb(c_border()) as i32);
    let hr = DwmSetWindowAttribute(main, 33, &round as *const _ as _, 4);
    DwmSetWindowAttribute(main, 20, &dark as *const _ as _, 4);
    DwmSetWindowAttribute(main, 34, &border as *const _ as _, 4);
    st(|s| s.round_with_region = hr != 0);
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == winrust_common::style::msg() {
        winrust_common::style::reload();
        apply_style(h);
        InvalidateRect(h, null(), 0);
        return 0;
    }
    match m {
        WM_HOTKEY => {
            // id 1: our Alt+Space; 2: the topbar asks for Run mode (Win+R). The same key again closes, the other switches.
            let run = wp == 2;
            // the search has another key, or none (the Shortcuts page of the settings): this old card does not come in its place
            if wp == 1 && winrust_common::keys::Keys::read().moved(winrust_common::keys::Act::Search) {
                return 0;
            }
            if IsWindowVisible(h) != 0 && st(|s| s.ta > 0.0 && s.run == run) { hide(h) } else { show(h, run) }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xffff) as u32 == WA_INACTIVE && st(|s| s.ta > 0.0 && !s.busy && !matches!(s.purge, Some(Purge::Scanning(_) | Purge::Working(_)))) {
                hide(h);
            }
            0
        }
        WM_TIMER => {
            match wp {
                T_DEBOUNCE => {
                    KillTimer(h, T_DEBOUNCE);
                    refresh(h);
                }
                T_ANIM => step(h),
                T_CARET => {
                    st(|s| s.caret = !s.caret);
                    InvalidateRect(h, null(), 0);
                }
                _ => {}
            }
            0
        }
        WM_CHAR => {
            on_char(h, wp as u16);
            0
        }
        WM_PURGE => {
            let p = *Box::from_raw(lp as *mut Purge);
            set_purge(h, Some(p));
            0
        }
        WM_KEYDOWN => {
            // a held Enter must not start the command again, nor open a second elevation prompt after a cancelled one
            if wp == VK_RETURN as usize && lp & (1 << 30) != 0 && st(|s| s.run) {
                return 0;
            }
            if st(|s| s.purge.is_some()) {
                let idle = st(|s| matches!(s.purge, Some(Purge::Confirm { .. } | Purge::Done { .. })));
                match wp as u16 {
                    VK_ESCAPE if idle => close_purge(h),
                    VK_ESCAPE => hide(h), // the work goes on; its result is shown on the next open
                    VK_RETURN => purge_press(h, st(|s| match &s.purge {
                        Some(Purge::Confirm { hot, .. } | Purge::Done { hot, .. }) => *hot,
                        _ => 0,
                    })),
                    VK_LEFT | VK_RIGHT | VK_TAB => {
                        let n = st(|s| purge_buttons(s).len());
                        st(|s| {
                            if let Some(Purge::Confirm { hot, .. } | Purge::Done { hot, .. }) = s.purge.as_mut() {
                                *hot = if n > 1 { 1 - *hot } else { 0 };
                            }
                        });
                        InvalidateRect(h, null(), 0);
                    }
                    _ => {}
                }
                return 0;
            }
            if st(|s| s.menu.is_some()) {
                match wp as u16 {
                    VK_ESCAPE => close_menu(h),
                    VK_RETURN => {
                        // Ctrl+Shift+Enter over a Run row's menu is the second action, wherever the highlight is
                        let admin = st(|s| s.run && s.menu.as_ref().is_some_and(|m| m.len > 1)) && GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_SHIFT as i32) < 0;
                        run_menu(h, if admin { 1 } else { st(|s| s.menu.as_ref().map_or(0, |m| m.hot)) });
                    }
                    k @ (VK_UP | VK_DOWN) => {
                        st(|s| {
                            if let Some(m) = s.menu.as_mut() {
                                m.hot = if k == VK_DOWN { (m.hot + 1) % m.len } else { (m.hot + m.len - 1) % m.len };
                            }
                        });
                        InvalidateRect(h, null(), 0);
                    }
                    _ => {}
                }
                return 0;
            }
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            match wp as u16 {
                VK_ESCAPE => {
                    if st(|s| s.rename.is_some()) { end_rename(h, None) } else { hide(h) }
                }
                VK_RETURN => {
                    if st(|s| s.rename.is_some()) { finish_rename(h) } else { open(h, ctrl) }
                }
                VK_DOWN => {
                    move_sel(1);
                    next_page(h);
                }
                VK_UP => move_sel(-1),
                VK_NEXT => {
                    move_sel(st(|s| s.fit) as isize);
                    next_page(h);
                }
                VK_PRIOR => move_sel(-(st(|s| s.fit) as isize)),
                VK_BACK => backspace(h, ctrl),
                // the field has one selection, all of it (#289): Ctrl+A, then typing, Delete, Ctrl+X or Ctrl+V replace it
                0x41 if ctrl => {
                    st(|s| edit::select_all(&s.text, &mut s.all));
                    InvalidateRect(h, null(), 0);
                }
                VK_DELETE => {
                    if st(|s| edit::delete(&mut s.text, &mut s.all)) {
                        text_changed(h);
                    }
                }
                0x43 if ctrl => {
                    if let Some(t) = st(|s| edit::copy(&s.text)) {
                        clip::set(h, &t);
                    }
                }
                0x58 if ctrl => {
                    // the field is emptied only when the clipboard really took the text
                    if let Some(t) = st(|s| edit::copy(&s.text))
                        && clip::set(h, &t)
                    {
                        st(|s| edit::clear(&mut s.text, &mut s.all));
                        text_changed(h);
                    }
                }
                0x56 if ctrl => {
                    let t = clip::get(h);
                    if st(|s| edit::paste(&mut s.text, &mut s.all, &t)) {
                        text_changed(h);
                    }
                }
                VK_TAB if st(|s| s.run) => {
                    // completes the input with the selected row (a folder row ends in \, so its entries show next)
                    if let Some(r) = st(|s| s.results.get(s.sel).cloned()) {
                        st(|s| (s.text, s.caret) = (r.encode_utf16().collect(), true));
                        text_changed(h);
                    }
                }
                _ => return 0,
            }
            start_anim(h);
            0
        }
        WM_MOUSEMOVE => {
            // Windows also sends this when the content under a *still* cursor changes (window appears,
            // rows move), and a resting hand jitters: only a real movement (>= 8 px) may take the
            // selection away from the keyboard.
            let pos = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
            if st(|s| s.purge.is_some()) {
                if let Some(i) = purge_hit(pos.0, pos.1) {
                    let changed = st(|s| match s.purge.as_mut() {
                        Some(Purge::Confirm { hot, .. } | Purge::Done { hot, .. }) => std::mem::replace(hot, i) != i,
                        _ => false,
                    });
                    if changed {
                        InvalidateRect(h, null(), 0);
                    }
                }
                return 0;
            }
            if let Some(hit) = menu_hit(pos.0, pos.1) {
                if let Some(i) = hit
                    && st(|s| s.menu.as_mut().is_some_and(|m| std::mem::replace(&mut m.hot, i) != i))
                {
                    InvalidateRect(h, null(), 0);
                }
                return 0;
            }
            let moved = st(|s| {
                let far = (pos.0 - s.mouse.0).abs() + (pos.1 - s.mouse.1).abs() >= 8;
                if far {
                    s.mouse = pos;
                }
                far
            });
            if let Some(i) = moved.then(|| row_at(pos.1)).flatten()
                && st(|s| std::mem::replace(&mut s.sel, i)) != i
            {
                start_anim(h);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if st(|s| s.menu.is_some() || s.purge.is_some()) {
                return 0;
            }
            move_sel(if ((wp >> 16) as i16) > 0 { -1 } else { 1 });
            next_page(h);
            start_anim(h);
            0
        }
        WM_LBUTTONUP => {
            if st(|s| s.purge.is_some()) {
                if let Some(i) = purge_hit((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32) {
                    purge_press(h, i);
                }
                return 0;
            }
            match menu_hit((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32) {
                Some(Some(i)) => return { run_menu(h, i); 0 },
                Some(None) => return { close_menu(h); 0 },
                None => {}
            }
            let y = ((lp >> 16) & 0xffff) as i16 as i32;
            if let Some(i) = row_at(y) {
                st(|s| s.sel = i);
                open(h, false);
            } else if y > st(|s| (INPUT_H as f32 * s.scale) as i32) {
                ask_again(h);
            }
            0
        }
        WM_RBUTTONUP => {
            let (x, y) = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
            match row_at(y) {
                Some(i) if st(|s| s.rename.is_none() && s.purge.is_none()) => open_menu(h, i, x, y),
                _ => close_menu(h),
            }
            0
        }
        WM_PROGRAMS => {
            let names = PROGRAMS.lock().unwrap().take();
            if let Some((names, apps)) = names {
                let update = st(|s| {
                    (s.programs, s.apps) = (names, apps);
                    // never move a selection or change the command under an open menu
                    s.run && s.ta > 0.0 && s.menu.is_none() && s.sel == 0 && !s.all && !s.text.is_empty()
                });
                if update {
                    text_changed(h);
                }
            }
            0
        }
        WM_RESULTS => {
            let a = ANSWER.lock().unwrap().take();
            // drop answers to queries the user has typed past, or that arrive after the card closed
            if let Some(a) = a
                && a.seq == QUERY_SEQ.load(std::sync::atomic::Ordering::SeqCst)
                && st(|s| s.ta > 0.0 && s.rename.is_none() && !s.run) // Run mode never asks the service
            {
                if a.append {
                    st(|s| {
                        // under the rows that are there: the selection stays
                        let new = winrust_common::search::fresh(s.results.iter().map(String::as_str), a.rows);
                        s.results.extend(new);
                        s.th = target_height(s);
                    });
                    start_anim(h);
                } else {
                    apply_results(h, a.rows);
                }
                st(|s| (s.more, s.doing) = (a.more, a.doing));
            }
            0
        }
        // g::force could not take the foreground from outside and asks the card to do it from its own message loop
        m if m == winrust_common::fg::WM_FORCE => {
            winrust_common::fg::take_foreground(h);
            0
        }
        WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION => {
            place_ime(h);
            DefWindowProcW(h, m, wp, lp)
        }
        // the input method changed (another IME or layout, or the IME was switched on again): the old position went with it, so state it
        // once more (after upstream #411). Without it the candidate list of the newly picked IME opened at the screen's top-left corner.
        WM_INPUTLANGCHANGE | WM_IME_SETCONTEXT | WM_SETFOCUS => {
            ime_follow(h);
            DefWindowProcW(h, m, wp, lp)
        }
        // a TSF input method asks the window where its composition and its candidate list go instead of being told
        WM_IME_REQUEST => {
            let r = ime_request(wp, lp);
            if r != 0 { r } else { DefWindowProcW(h, m, wp, lp) }
        }
        WM_ICONS => {
            let done = std::mem::take(&mut *ICONS_DONE.lock().unwrap());
            st(|s| {
                for (p, i) in done {
                    if let Some(old) = s.icons.insert(p, i).filter(|o| *o != 0 && *o != i) {
                        DestroyIcon(old as _);
                    }
                }
            });
            InvalidateRect(h, null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(h);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn kill_search_host() {
    winrust_common::proc::pids("SearchHost.exe").into_iter().for_each(winrust_common::proc::kill);
}

/// Ends SearchHost the moment it opens a window (a WinEvent, no polling: a process snapshot costs ~9 ms, every 2 s that was
/// the launcher's whole idle CPU). A full look every 30 s catches one that never makes a window.
fn search_host_guard() {
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    unsafe extern "system" fn created(_: HWINEVENTHOOK, _: u32, w: HWND, id: i32, child: i32, _: u32, _: u32) {
        thread_local! { static LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; } // one app opens many windows in a row
        let mut pid = 0u32;
        if id != 0 || child != 0 || unsafe { GetWindowThreadProcessId(w, &mut pid) } == 0 || pid == 0 || LAST.replace(pid) == pid {
            return;
        }
        if winrust_common::proc::exe_name(pid).is_some_and(|n| n.eq_ignore_ascii_case("SearchHost.exe")) {
            winrust_common::proc::kill(pid);
        }
    }
    kill_search_host();
    unsafe {
        // EVENT_OBJECT_CREATE, out of context (delivered in this thread's GetMessageW), not for our own windows
        SetWinEventHook(0x8000, 0x8000, null_mut(), Some(created), 0, 0, 0x0002);
        SetTimer(null_mut(), 0, 30_000, None);
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_TIMER {
                kill_search_host();
            }
        }
    }
}

/// "Ctrl+Alt+Space" → (MOD_CONTROL | MOD_ALT, VK_SPACE). At least one modifier: a bare key would be taken from every app.
fn combo(s: &str) -> Option<(u32, u32)> {
    let (mut mods, mut vk) = (0, None);
    for p in s.split('+').map(str::trim) {
        match p.to_ascii_lowercase().as_str() {
            "win" => mods |= 8,
            "ctrl" | "control" => mods |= 2,
            "alt" => mods |= 1,
            "shift" => mods |= 4,
            k if vk.is_none() => vk = Some(combo_key(k)?),
            _ => return None,
        }
    }
    (mods != 0).then_some(())?;
    Some((mods, vk?))
}

fn combo_key(k: &str) -> Option<u32> {
    let b = k.as_bytes();
    if b.len() == 1 && b[0].is_ascii_alphanumeric() {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    Some(match k {
        "space" => 0x20,
        "enter" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "home" => 0x24,
        "end" => 0x23,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        _ => return None,
    })
}

#[test]
fn a_low_screen_has_fewer_rows_and_the_card_ends_above_its_bottom() {
    // (work area, scale, rows): 1080p, 1366x768 at 100 % and at 150 %, less a bar of 54
    for (h, scale, rows) in [(1026, 1.0, 7), (714, 1.0, 7), (687, 1.5, 4)] {
        let y = h / 5;
        assert_eq!(rows_that_fit(y, h, scale), rows, "{h} at {scale}");
        assert!(y as f32 + (INPUT_H + PAD + rows as i32 * ROW_H + FOOT_H) as f32 * scale <= h as f32);
    }
    assert_eq!(rows_that_fit(500, 100, 1.0), 3);
}

#[test]
fn the_foot_says_what_the_search_is_doing_and_only_then_how_much_there_is() {
    use winrust_common::search::say;
    let s = |doing, n: usize, more: bool, sel: usize| foot_words(doing, n, 7, more, sel);
    assert_eq!(s(Doing::Done, 5, false, 0), "", "all rows are in view");
    assert_eq!(s(Doing::Done, 100, true, 0), format!("{} +", results_text(100)));
    assert_eq!(s(Doing::Paging, 100, true, 95), say::loading());
    assert_eq!(s(Doing::Silent, 100, true, 99), say::silent());
    assert_eq!(s(Doing::Reading, 2, false, 0), say::reading());
    assert_eq!(s(Doing::Done, 100, false, 99), say::end());
    assert_eq!(s(Doing::Done, 100, false, 98), results_text(100));
}

#[test]
fn combo_parses_the_hotkey_file() {
    assert_eq!(combo("Ctrl+Alt+Space"), Some((3, 0x20)));
    assert_eq!(combo("Win+F2"), Some((8, 0x71)));
    assert_eq!(combo("Space"), None);
    assert_eq!(combo("off"), None);
}

fn main() {
    if winrust_common::extract::serve_filter() {
        return; // started to read one document for a content search
    }
    if std::env::args().nth(1).as_deref() == Some("--autostart") {
        let exe = std::env::current_exe().unwrap();
        let ok = winrust_common::system::tool("reg")
            .args(winrust_common::reg::user_args(&["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]))
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        std::process::exit(if ok { 0 } else { 1 });
    }
    if std::env::args().nth(1).as_deref() == Some("--render") {
        return unsafe { render::run(&std::env::args().skip(2).collect::<Vec<_>>()) };
    }
    unsafe {
        SetProcessDPIAware();
        winrust_common::style::follow_windows_animations();
        let dc = GetDC(null_mut());
        let scale = GetDeviceCaps(dc, LOGPIXELSX as i32) as f32 / 96.0;
        ReleaseDC(null_mut(), dc);

        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, zeroed());
        input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &input, null_mut());

        let hi = GetModuleHandleW(null());
        let cls = wide("rs_launcher");
        RegisterClassW(&WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hi,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        });
        let main = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, cls.as_ptr(), wide("rs launcher").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
        if main.is_null() {
            let msg = wide(&format!("cannot create window (error {})", GetLastError()));
            MessageBoxW(null_mut(), msg.as_ptr(), wide("rs launcher").as_ptr(), MB_ICONERROR);
            return;
        }

        st(|s| s.scale = scale);
        apply_style(main);

        // %APPDATA%\launcher-hotkey.txt: a combo ("Ctrl+Alt+Space") or "off"; missing or unreadable = Alt+Space (#500)
        let want = std::fs::read_to_string(std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("launcher-hotkey.txt")).unwrap_or_default();
        let off = want.trim().eq_ignore_ascii_case("off");
        let (hk_mods, hk_vk) = combo(want.trim()).unwrap_or((MOD_ALT, VK_SPACE as u32));
        if !off && RegisterHotKey(main, 1, hk_mods | MOD_NOREPEAT, hk_vk) == 0 {
            MessageBoxW(null_mut(), wide(winrust_common::t!("Alt+Space занят (запускатель уже работает?)", "Alt+Space is taken (is the launcher already running?)", ja: "Alt+Space は使用中です（ランチャーが既に実行中では？）", pt: "Alt+Space está em uso (o iniciador já está em execução?)", zh: "Alt+Space 已被占用（启动器是否已在运行？）")).as_ptr(), wide("rs launcher").as_ptr(), MB_ICONERROR);
            return;
        }
        // SearchHost is started by svchost as a packaged app, which ignores the IFEO block the installer sets: end it whenever it appears.
        // Only when the installer's block is present (an uninstalled / unblocked setup must get its search back).
        let blocked = winrust_common::reg::exists(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe", Some("Debugger"));
        if blocked {
            std::thread::spawn(search_host_guard);
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
