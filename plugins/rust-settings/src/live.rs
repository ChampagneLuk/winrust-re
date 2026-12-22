//! Live wallpapers, on the Personalization page: the card with what plays, how it plays, and the list of videos. The videos are the user's own
//! (`Videos\WinRust Wallpapers`; "Add video…" copies a file there); rs-wallpaper.exe beside this exe plays them behind the icons and follows
//! `winrust_common::live_wallpaper`'s file, which this page writes. Nothing plays until a video is clicked.
//!
//! The first half is the page, made of a [`State`] that comes through `os()` (so the renders and the tests have their own); the second is the
//! real system. Folders and pictures are read on worker threads.
//!
//! With Wallpaper Engine on the PC it plays everything instead (engine.rs), and has the settings of how: the rows for them are gone, and its
//! subscriptions are a second list.
use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use winrust_common::live_wallpaper::{self, EXTS, Live, Now};

use crate::{
    Cmd, Extra, Fill, Group, Line, Op, Row,
    os::{Note, Ping, os},
    sys,
    wall::{self, Thumb},
};

mod engine;

/// A video of the list. `id` is its path (a wallpaper of Wallpaper Engine's: of its project.json).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Video {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// The file its picture is made of.
    pub pic: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disp {
    pub w: i32,
    pub h: i32,
    pub main: bool,
}

/// What the group shows.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub displays: Vec<Disp>,
    pub own: Vec<Video>,
    pub live: Live,
    /// The id of what plays on each display, and what the player says of it (None: it does not run, or says nothing yet).
    pub on: Vec<Option<String>>,
    pub now: Vec<Option<Now>>,
    /// A video is being copied into the folder.
    pub adding: bool,
    /// The subscriptions of Wallpaper Engine; None: it is not installed.
    pub engine: Option<Subs>,
    /// Wallpaper Engine shows what `on` says (else rs-wallpaper does).
    pub by_engine: bool,
    /// What Wallpaper Engine shows and neither list has (its own examples, a folder of the user's).
    pub others: Vec<Video>,
    /// Wallpaper Engine is being started to play this.
    pub starting: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Subs {
    Reading,
    List(Vec<Video>),
}

impl State {
    /// Every video there is to pick.
    fn all(&self) -> impl Iterator<Item = &Video> {
        let subs = if let Some(Subs::List(v)) = &self.engine { v.as_slice() } else { &[] };
        self.own.iter().chain(subs)
    }
}

/// A setting of the group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    /// Which display the rows and the list act on (a choice of this window, not a setting).
    Screen,
    Fit,
    Volume,
    Speed,
}

const VOLUMES: [u32; 5] = [0, 25, 50, 75, 100];
const SPEEDS: [u32; 6] = [50, 75, 100, 125, 150, 200];

thread_local! { static PICK: Cell<usize> = const { Cell::new(0) } } // the display the group acts on; past the last one: all of them

/// The display the group acts on; None: all of them.
#[must_use]
pub fn target(st: &State) -> Option<usize> {
    // a display that was unplugged: the first one again, not "all"
    let n = st.displays.len();
    match PICK.get() {
        i if i < n => Some(i),
        i if i == n && n > 1 => None,
        _ => Some(0),
    }
}

pub fn pick(i: usize) {
    PICK.set(i);
}

fn display_word() -> &'static str {
    t!("Экран", "Display", ja: "ディスプレイ", pt: "Tela", zh: "显示器")
}

/// "Display 1 — 2560 × 1440 (main)", …, "All displays".
fn screens(st: &State) -> Vec<String> {
    let main = t!("основной", "main", ja: "メイン", pt: "principal", zh: "主");
    let mut v: Vec<String> = st.displays.iter().enumerate().map(|(i, d)| format!("{} {} \u{2014} {} \u{d7} {}{}", display_word(), i + 1, d.w, d.h, if d.main { format!(" ({main})") } else { String::new() })).collect();
    v.push(t!("Все экраны", "All displays", ja: "すべてのディスプレイ", pt: "Todas as telas", zh: "所有显示器").into());
    v
}

/// The values of a setting and the current one.
#[must_use]
pub fn choices(s: Set) -> (Vec<String>, Option<usize>) {
    let st = os().live_state();
    let steps = |all: &[u32], now: u32| (all.iter().map(|v| format!("{v}%")).collect(), all.iter().position(|v| *v == now));
    match s {
        Set::Screen => (screens(&st), Some(target(&st).unwrap_or(st.displays.len()))),
        Set::Fit => (vec![t!("Заполнить", "Fill", ja: "画面に合わせる", pt: "Preencher", zh: "填充").into(), t!("Целиком", "Fit", ja: "全体を表示", pt: "Ajustar", zh: "适应").into()], Some(usize::from(st.live.fit))),
        Set::Volume => steps(&VOLUMES, st.live.volume),
        Set::Speed => steps(&SPEEDS, st.live.speed),
    }
}

/// Whether entry `i` is what a fresh install has (the list says so).
#[must_use]
pub fn is_default(s: Set, i: usize) -> bool {
    match s {
        Set::Volume => VOLUMES.get(i) == Some(&Live::default().volume),
        Set::Speed => SPEEDS.get(i) == Some(&Live::default().speed),
        Set::Screen | Set::Fit => false,
    }
}

/// Entry `i` of `choices`. False when it could not be saved.
pub fn choose(s: Set, i: usize) -> bool {
    if s == Set::Screen {
        pick(i);
        return true;
    }
    let mut l = os().live_state().live;
    match s {
        Set::Volume => l.volume = VOLUMES.get(i).copied().unwrap_or(l.volume),
        Set::Speed => l.speed = SPEEDS.get(i).copied().unwrap_or(l.speed),
        _ => l.fit = i == 1,
    }
    os().live_set(l)
}

#[must_use]
pub fn pause_on() -> Option<bool> {
    Some(os().live_state().live.pause)
}

/// The card at the top of the group.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// What plays: the file its picture is made of.
    pub pic: Option<PathBuf>,
    /// Nothing plays: the wallpaper as the tiles above have it.
    pub still: Option<(Fill, Option<Arc<Thumb>>)>,
    pub title: String,
    pub sub: String,
    /// Why it stands still, on the picture.
    pub pause: String,
    /// "Turn off" is offered.
    pub off: bool,
    pub adding: bool,
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub v: Video,
    pub on: bool,
    /// The displays that show it when the one picked does not ("Display 2").
    pub elsewhere: String,
    /// Wallpaper Engine is being started for it.
    pub starting: bool,
}

fn pause_text(n: Now) -> &'static str {
    match n {
        Now::Window => t!("Пауза \u{b7} закрыто окном", "Paused \u{b7} a window covers it", ja: "一時停止 \u{b7} ウィンドウの下です", pt: "Pausado \u{b7} coberto por uma janela", zh: "已暂停 \u{b7} 被窗口遮住"),
        Now::Game => t!("Пауза \u{b7} профиль «Игра»", "Paused \u{b7} the Game profile is on", ja: "一時停止 \u{b7} ゲーム プロファイル", pt: "Pausado \u{b7} perfil Jogo ativo", zh: "已暂停 \u{b7} 游戏配置已开启"),
        Now::Saver => t!("Пауза \u{b7} экономия заряда", "Paused \u{b7} saving the battery", ja: "一時停止 \u{b7} バッテリー節約中", pt: "Pausado \u{b7} economia de bateria", zh: "已暂停 \u{b7} 节电模式"),
        Now::Playing | Now::Failed => "",
    }
}

/// Two ids are one video: Windows does not tell paths apart by letter case.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The groups between "Desktop background" and "Appearance".
#[must_use]
pub fn rows() -> Vec<Group> {
    let st = os().live_state();
    let one = st.displays.len() < 2;
    let pick = target(&st);
    let cur = match pick {
        Some(i) => st.on.get(i).and_then(Option::as_ref),
        None => st.on.iter().flatten().next(),
    };
    // a video whose file is gone from the folder still plays, or is what the file asks for: named after the file
    let cur = cur.map(|id| st.all().chain(&st.others).find(|v| same(&v.id, id)).cloned().unwrap_or_else(|| video(Path::new(id))));
    let now = cur.as_ref().and_then(|c| st.on.iter().zip(&st.now).enumerate().find(|(i, (on, _))| pick.is_none_or(|p| p == *i) && on.as_ref().is_some_and(|o| same(o, &c.id))).and_then(|(_, (_, n))| *n));
    let place = match pick {
        None => t!("на всех экранах", "on all displays", ja: "すべてのディスプレイ", pt: "em todas as telas", zh: "所有显示器").to_string(),
        Some(i) => tf!("на экране {}", "on Display {}", ja: "ディスプレイ {}", pt: "na tela {}", zh: "显示器 {}", i + 1),
    };
    let (title, sub) = match &cur {
        Some(v) if now == Some(Now::Failed) => (v.name.clone(), t!("Windows не может воспроизвести этот файл: на экране обычная картинка", "Windows cannot play this file: the display shows its picture", ja: "Windows はこのファイルを再生できません。ディスプレイには画像が表示されています", pt: "O Windows não consegue reproduzir este arquivo: a tela mostra a imagem", zh: "Windows 无法播放此文件：显示器显示的是图片").into()),
        Some(v) => (v.name.clone(), format!("{} \u{b7} {place}", v.kind)),
        None if st.all().next().is_none() => (
            t!("Видео за значками рабочего стола", "Video behind the desktop icons", ja: "デスクトップ アイコンの後ろの動画", pt: "Vídeo atrás dos ícones da área de trabalho", zh: "桌面图标后面的视频").into(),
            t!("Добавьте файл mp4, m4v, mov или wmv. Он идёт по кругу без звука и встаёт на паузу под развёрнутым окном", "Add an mp4, m4v, mov or wmv file. It loops silently and pauses under a maximized window", ja: "mp4、m4v、mov、wmv ファイルを追加してください。音を出さずに繰り返し再生され、最大化したウィンドウの下では一時停止します", pt: "Adicione um arquivo mp4, m4v, mov ou wmv. Ele se repete sem som e pausa sob uma janela maximizada", zh: "添加 mp4、m4v、mov 或 wmv 文件。它会静音循环播放，并在最大化的窗口下暂停").into(),
        ),
        None => (
            match pick {
                None => t!("На всех экранах обычная картинка", "A still picture on all displays", ja: "すべてのディスプレイに静止画", pt: "Uma imagem parada em todas as telas", zh: "所有显示器显示静态图片").into(),
                Some(i) => tf!("На экране {} обычная картинка", "A still picture on Display {}", ja: "ディスプレイ {} は静止画", pt: "Uma imagem parada na tela {}", zh: "显示器 {} 显示静态图片", i + 1),
            },
            t!("Выберите видео ниже, и оно начнёт играть", "Pick a video below to play it there", ja: "下の動画を選ぶと再生されます", pt: "Escolha um vídeo abaixo para reproduzi-lo ali", zh: "在下方选择一个视频即可播放").into(),
        ),
    };
    let still = cur.is_none().then(|| os().wallpapers().into_iter().find(|w| w.on).map(|w| (w.fill, w.pic))).flatten();
    let card = Card { pic: cur.as_ref().and_then(|v| v.pic.clone()), still, title, sub, pause: now.map_or("", pause_text).into(), off: cur.is_some(), adding: st.adding };

    let mut rows = Vec::new();
    let row = |label: &str, s: Set| Line::new(Row::Cycle(label.into(), String::new, Op::Live(s))).key(format!("live-{s:?}"));
    if !one && st.all().next().is_some() {
        rows.push(row(display_word(), Set::Screen));
    }
    if st.engine.is_some() {
        let open = t!("Открыть Wallpaper Engine", "Open Wallpaper Engine", ja: "Wallpaper Engine を開く", pt: "Abrir o Wallpaper Engine", zh: "打开 Wallpaper Engine");
        rows.push(Line::new(Row::Item(t!("Громкость, скорость и размер", "Volume, speed and size", ja: "音量、速度、サイズ", pt: "Volume, velocidade e tamanho", zh: "音量、速度和大小").into(), open.into(), Cmd::LiveEngine)).key("live-engine").subtitle(t!("Настраиваются в самом Wallpaper Engine", "Set in Wallpaper Engine itself", ja: "Wallpaper Engine 側で設定します", pt: "Definidos no próprio Wallpaper Engine", zh: "在 Wallpaper Engine 中设置")));
    } else if !st.own.is_empty() {
        rows.push(row(t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"), Set::Fit));
        rows.push(row(t!("Громкость", "Volume", ja: "音量", pt: "Volume", zh: "音量"), Set::Volume));
        rows.push(row(t!("Скорость", "Speed", ja: "速度", pt: "Velocidade", zh: "速度"), Set::Speed));
        rows.push(Line::new(Row::Switch(t!("Пауза в играх и полноэкранных приложениях", "Pause in games and full-screen apps", ja: "ゲームと全画面アプリでは一時停止", pt: "Pausar em jogos e apps em tela cheia", zh: "在游戏和全屏应用中暂停").into(), pause_on, Op::LivePause)).key("live-pause"));
    }
    let plays = st.on.iter().zip(&st.now).any(|(on, now)| on.is_some() && now.is_some_and(|n| n != Now::Failed));
    let note = match (plays, st.by_engine) {
        (false, _) => "",
        (true, true) => t!("Играет Wallpaper Engine", "Wallpaper Engine is playing", ja: "Wallpaper Engine が再生中", pt: "O Wallpaper Engine está reproduzindo", zh: "Wallpaper Engine 正在播放"),
        (true, false) => t!("Играет WinRust", "WinRust is playing", ja: "WinRust が再生中", pt: "O WinRust está reproduzindo", zh: "WinRust 正在播放"),
    };
    let mut gs = vec![Group::new(t!("Живые обои", "Live wallpapers", ja: "ライブ壁紙", pt: "Planos de fundo animados", zh: "动态壁纸")).note(note).extra(Extra::Live(Box::new(card))).rows(rows)];
    if !st.own.is_empty() {
        gs.push(Group::new(t!("Ваши видео", "Your videos", ja: "自分の動画", pt: "Seus vídeos", zh: "你的视频")).note(st.own.len().to_string()).rows(lines(&st, &st.own)));
    }
    let g = Group::new("Wallpaper Engine");
    gs.extend(st.engine.as_ref().map(|subs| match subs {
        Subs::Reading => g.empty(t!("Ищем обои Wallpaper Engine…", "Looking for Wallpaper Engine wallpapers…", ja: "Wallpaper Engine の壁紙を探しています…", pt: "Procurando papéis de parede do Wallpaper Engine…", zh: "正在查找 Wallpaper Engine 壁纸…")),
        Subs::List(v) if v.is_empty() => g.empty(t!("Здесь пока пусто. Подпишитесь на обои в Мастерской Steam, и они появятся в этом списке", "Nothing here yet. Subscribe to wallpapers in the Steam Workshop and they show up in this list", ja: "まだ何もありません。Steam ワークショップで壁紙をサブスクライブすると、この一覧に表示されます", pt: "Nada aqui ainda. Assine papéis de parede na Oficina Steam e eles aparecem nesta lista", zh: "这里还没有内容。在 Steam 创意工坊订阅壁纸后，它们会显示在此列表中")),
        Subs::List(v) => g.note(tf!("подписок: {}", "{} subscribed", ja: "{} 件をサブスクライブ中", pt: "{} assinados", zh: "已订阅 {} 个", v.len())).rows(lines(&st, v)),
    }));
    gs
}

/// The lines of the list `all`.
fn lines(st: &State, all: &[Video]) -> Vec<Line> {
    all.iter()
        .map(|v| {
            let at: Vec<usize> = st.on.iter().enumerate().filter(|(_, o)| o.as_ref().is_some_and(|o| same(o, &v.id))).map(|(i, _)| i).collect();
            let on = target(st).map_or(!at.is_empty(), |i| at.contains(&i));
            let elsewhere = if on { String::new() } else { at.iter().map(|i| format!("{} {}", display_word(), i + 1)).collect::<Vec<_>>().join(", ") };
            let starting = st.starting.as_ref().is_some_and(|s| same(s, &v.id));
            let mut l = Line::new(Row::Video(Box::new(Item { v: v.clone(), on, elsewhere, starting }))).key(format!("live:{}", v.id)).subtitle(v.kind.clone());
            l.h = Some(56.0);
            l
        })
        .collect()
}

/// The video in the file `p`, named after it.
fn video(p: &Path) -> Video {
    let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    Video { id: p.to_string_lossy().into_owned(), name: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), kind: format!("{} \u{b7} {ext}", t!("Видео", "Video", ja: "動画", pt: "Vídeo", zh: "视频")), pic: Some(p.to_path_buf()) }
}

// ---------------------------------------------------------------------------------------------------------------------
// the pictures of the list and the card

/// A picture to be made: of which file, and whether for the card (else for a line).
pub type Want = (PathBuf, bool);

/// Twice the size they are drawn in, which is sharp up to 200 %.
const fn thumb_size(card: bool) -> (u32, u32) {
    if card { (464, 290) } else { (128, 72) }
}

/// None: being made; Some(None): there is none.
type Pics = HashMap<Want, Option<Option<Arc<Thumb>>>>;

fn pics() -> &'static Mutex<Pics> {
    static P: std::sync::OnceLock<Mutex<Pics>> = std::sync::OnceLock::new();
    P.get_or_init(Mutex::default)
}

/// The picture of `w` when it is there; Err: nobody has asked for it yet.
#[allow(clippy::result_unit_err)] // not a failure: the window then asks
pub fn thumb(w: &Want) -> Result<Option<Arc<Thumb>>, ()> {
    pics().lock().map_or(Ok(None), |p| p.get(w).map(|t| t.clone().flatten()).ok_or(()))
}

/// Makes the pictures `want` off the window's thread; `done` says they are there.
pub fn thumbs(want: Vec<Want>, done: Ping) {
    if let Ok(mut p) = pics().lock() {
        // hundreds of lines may be scrolled through: the ones out of sight are made again when they come back
        if p.len() > 400 {
            p.retain(|_, t| t.is_none());
        }
        p.extend(want.iter().map(|w| (w.clone(), None)));
    }
    std::thread::spawn(move || {
        for w in want {
            let t = wall::decode(&w.0, thumb_size(w.1)).map(Arc::new);
            if let Ok(mut p) = pics().lock() {
                p.insert(w, Some(t));
            }
        }
        done();
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// the real system

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// What the workers read and do.
struct Seen {
    own: Vec<Video>,
    /// Wallpaper Engine's program, and its subscriptions once they have been read.
    engine: Option<PathBuf>,
    subs: Option<Vec<Video>>,
    /// What it shows on each of its displays.
    shows: Vec<Option<Video>>,
    starting: Option<String>,
}

static SEEN: Mutex<Seen> = Mutex::new(Seen { own: Vec::new(), engine: None, subs: None, shows: Vec::new(), starting: None });
static READING: AtomicBool = AtomicBool::new(false);
static ADDING: AtomicBool = AtomicBool::new(false);

/// `f` on what the workers know.
fn seen<R>(f: impl FnOnce(&mut Seen) -> R) -> R {
    f(&mut SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}
/// `Videos\WinRust Wallpapers`, wherever the user keeps Videos.
fn own_dir() -> Option<PathBuf> {
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
    };
    // SAFETY: a plain query; the text it returns is freed here.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        Some(dir?.join("WinRust Wallpapers"))
    }
}

/// The videos in `dir`, by name.
fn own(dir: &Path) -> Vec<Video> {
    let mut v: Vec<Video> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| live_wallpaper::is_video(p) && p.is_file()).take(1000).map(|p| video(&p)).collect();
    v.sort_by_key(|v| v.name.to_lowercase());
    v
}

#[must_use]
pub fn state() -> State {
    let displays = live_wallpaper::displays();
    let live = Live::load();
    seen(|s| {
        let mut st = State {
            displays: displays.iter().map(|d| Disp { w: d.rect.2 - d.rect.0, h: d.rect.3 - d.rect.1, main: d.primary }).collect(),
            own: s.own.clone(),
            engine: s.engine.as_ref().map(|_| s.subs.clone().map_or(Subs::Reading, Subs::List)),
            starting: s.starting.clone(),
            adding: ADDING.load(Relaxed),
            ..State::default()
        };
        // our player may still play what was chosen before Wallpaper Engine was installed
        if s.engine.is_some() && !live.active() {
            let on: Vec<Option<Video>> = displays.iter().map(|d| s.shows.get(d.nth).cloned().flatten()).collect();
            st.by_engine = true;
            st.on = on.iter().map(|v| v.as_ref().map(|v| v.id.clone())).collect();
            st.now = on.iter().map(|v| v.as_ref().map(|_| Now::Playing)).collect();
            st.others = on.into_iter().flatten().collect();
        } else {
            let says = live_wallpaper::status().unwrap_or_default();
            st.on = displays.iter().map(|d| live.video_for(&d.key).map(str::to_string)).collect();
            st.now = displays.iter().map(|d| says.iter().find(|s| s.0 == d.key).map(|s| s.1)).collect();
        }
        st.live = live;
        st
    })
}

/// Reads again off the window's thread; `done` says there is something to show. The page has opened (`opened`): the subscriptions too, else only
/// what changes by itself: the folder of videos, and what Wallpaper Engine shows. One reading at a time.
pub fn refresh(opened: bool, done: Ping) {
    if READING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        // SAFETY: COM for this thread's JSON parser (WinRT); it ends with the thread.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let v = own_dir().map(|d| own(&d)).unwrap_or_default();
        seen(|s| s.own = v);
        if opened {
            let libs = winrust_common::steam::root().map(|r| engine::libraries(&r)).unwrap_or_default();
            let exe = engine::find(&libs);
            seen(|s| s.engine.clone_from(&exe)); // "Looking for…" from here on, until the list is there
            let subs = exe.map(|e| engine::subscriptions(&libs, &e));
            seen(|s| s.subs = subs);
        }
        if let Some(exe) = seen(|s| s.engine.clone()) {
            let shows = engine::shows(&exe);
            seen(|s| s.shows = shows);
        }
        READING.store(false, Relaxed);
        done();
    });
}
/// Saves `l`, and keeps the player's autostart as long as something is chosen.
fn save(l: &Live) -> bool {
    let run = player().filter(|_| l.active()).map(|p| format!("\"{}\"", p.display())).unwrap_or_default();
    let ok = l.save().is_ok();
    ok && sys::set_hkcu_string(RUN, live_wallpaper::RUN_NAME, &run)
}

/// A setting of how the videos play. The player reads the file twice a second.
pub fn set(l: &Live) -> bool {
    l.save().is_ok()
}

/// The player beside this exe.
fn player() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|e| e.with_file_name(live_wallpaper::PLAYER)).filter(|p| p.is_file())
}

/// Plays the video `id` on the display `on` (None: on all of them), or takes away what plays there (`id` None). `done` runs when it is so, `said`
/// has why not. Wallpaper Engine is asked on a worker thread: it may have to be started first.
pub fn play(on: Option<usize>, id: Option<&str>, said: Note, done: Ping) {
    match seen(|s| s.engine.clone()) {
        // what our player still plays is ours to turn off
        Some(exe) if id.is_some() || !Live::load().active() => ask_engine(exe, on, id, said, done),
        _ => match ours(on, id) {
            Ok(()) => done(),
            Err(e) => said(e),
        },
    }
}
fn ask_engine(exe: PathBuf, on: Option<usize>, id: Option<&str>, said: Note, done: Ping) {
    let v = id.map(|id| seen(|s| s.own.iter().chain(s.subs.iter().flatten()).find(|v| same(&v.id, id)).cloned()).unwrap_or_else(|| video(Path::new(id))));
    let busy = seen(|s| {
        let busy = s.starting.is_some();
        if !busy {
            s.starting = v.as_ref().map(|v| v.id.clone());
        }
        busy
    });
    if busy {
        return; // it is being started: one wish at a time
    }
    let to: Vec<usize> = live_wallpaper::displays().iter().enumerate().filter(|(i, _)| on.is_none_or(|o| o == *i)).map(|(_, d)| d.nth).collect();
    std::thread::spawn(move || {
        // SAFETY: as in `refresh`.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let ok = engine::play(&exe, &to, v.as_ref());
        if ok {
            off(); // our own player steps aside, only now that the other one plays
        }
        let shows = engine::shows(&exe);
        seen(|s| (s.starting, s.shows) = (None, shows));
        if ok { done() } else { said(silent()) }
    });
}

#[must_use]
pub fn silent() -> String {
    t!("Wallpaper Engine не отвечает", "Wallpaper Engine does not respond", ja: "Wallpaper Engine が応答しません", pt: "O Wallpaper Engine não responde", zh: "Wallpaper Engine 没有响应").into()
}

/// Wallpaper Engine's own window. False when it could not be started.
pub fn open_engine() -> bool {
    seen(|s| s.engine.clone()).is_some_and(|e| engine::open(&e))
}
/// The same through our own player.
fn ours(on: Option<usize>, id: Option<&str>) -> Result<(), String> {
    let player = player();
    if id.is_some() && player.is_none() {
        return Err(t!("Нет rs-wallpaper.exe: переустановите «Параметры» через WinRust", "rs-wallpaper.exe is missing: reinstall Settings with WinRust", ja: "rs-wallpaper.exe がありません。WinRust で設定を再インストールしてください", pt: "Falta rs-wallpaper.exe: reinstale as Configurações pelo WinRust", zh: "缺少 rs-wallpaper.exe：请用 WinRust 重新安装“设置”").into());
    }
    if id.is_some_and(|p| !live_wallpaper::allowed(p)) {
        return Err(t!("Видео должно лежать на диске этого ПК", "The video must be on a drive of this PC", ja: "動画はこの PC のドライブに置いてください", pt: "O vídeo precisa estar em uma unidade deste PC", zh: "视频必须位于此电脑的驱动器上").into());
    }
    let mut l = Live::load();
    let displays = live_wallpaper::displays();
    match on.map(|i| displays.get(i)) {
        Some(None) => return Ok(()), // unplugged since the list was drawn
        Some(Some(d)) => l.set_video(Some(&d.key), id.unwrap_or_default()),
        None => l.set_video(None, id.unwrap_or_default()),
    }
    if !save(&l) {
        return Err(t!("Не удалось сохранить выбор", "Could not save the choice", ja: "選択を保存できませんでした", pt: "Não foi possível salvar a escolha", zh: "无法保存选择").into());
    }
    if let Some(p) = player.filter(|_| id.is_some()) {
        // a second one ends at once: the running one follows the file. With the user's own rights, also from an elevated window
        winrust_common::launch::start_with_args(&p.to_string_lossy(), "");
    }
    Ok(())
}

/// A picture was chosen as the wallpaper: it must not stay hidden behind a video.
pub fn off() {
    let mut l = Live::load();
    if l.active() {
        l.set_video(None, "");
        save(&l);
    }
}

/// The two files hold the same bytes.
fn same_bytes(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::io::{BufRead, BufReader};
    let (a, b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (BufReader::with_capacity(1 << 20, a), BufReader::with_capacity(1 << 20, b));
    loop {
        let (x, y) = (a.fill_buf()?, b.fill_buf()?);
        let n = x.len().min(y.len());
        if n == 0 || x[..n] != y[..n] {
            return Ok(x.len() == y.len() && n == 0);
        }
        a.consume(n);
        b.consume(n);
    }
}

/// Copies `src` into `dir` (the original may be moved or deleted later). A file that is there already is used when it is the same one, else the
/// copy gets a number. The copy has another name until it is whole, so the list never shows half a video.
fn keep(src: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    if src.parent() == Some(dir) {
        return Ok(src.to_path_buf());
    }
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = (src.file_stem().unwrap_or_default().to_string_lossy(), src.extension().unwrap_or_default().to_string_lossy());
    let mut n = 1;
    loop {
        let dst = dir.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") });
        if !dst.exists() {
            let part = dir.join(format!("{stem}.{}.part", std::process::id()));
            return std::fs::copy(src, &part).and_then(|_| std::fs::rename(&part, &dst)).map(|()| dst).inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            });
        }
        if same_bytes(src, &dst)? {
            return Ok(dst);
        }
        n += 1;
    }
}

/// "Add video…": the system's file dialog, then (off the window's thread: a film takes a while) a copy in the folder, which plays on `on`.
/// `said` has what went wrong; `done` runs when there is something else to show.
pub fn add(owner: isize, on: Option<usize>, started: Ping, said: Note, done: Ping) {
    let filter = format!("{}\0*.mp4;*.m4v;*.mov;*.wmv\0\0", t!("Видео", "Video", ja: "動画", pt: "Vídeo", zh: "视频"));
    if ADDING.load(Relaxed) {
        return; // one at a time: the button says so
    }
    let Some(src) = sys::open_file(owner as _, &filter) else { return };
    ADDING.store(true, Relaxed);
    started();
    std::thread::spawn(move || {
        let r = add_file(Path::new(&src));
        ADDING.store(false, Relaxed);
        match r {
            Ok(file) => {
                let v = own_dir().map(|d| own(&d)).unwrap_or_default();
                seen(|s| s.own = v);
                play(on, Some(&file.to_string_lossy()), said, done);
            }
            Err(e) => said(e),
        }
    });
}
fn add_file(src: &Path) -> Result<PathBuf, String> {
    if !live_wallpaper::is_video(src) {
        return Err(tf!("Нужно видео: {}", "A video is needed: {}", ja: "動画が必要です: {}", pt: "É preciso um vídeo: {}", zh: "需要视频文件：{}", EXTS.join(", ")));
    }
    let dir = own_dir().ok_or_else(|| t!("Папка «Видео» не найдена", "The Videos folder was not found", ja: "ビデオ フォルダーが見つかりません", pt: "A pasta Vídeos não foi encontrada", zh: "找不到“视频”文件夹").to_string())?;
    keep(src, &dir).map_err(|e| tf!("Видео не скопировано: {}", "The video was not copied: {}", ja: "動画をコピーできませんでした: {}", pt: "O vídeo não foi copiado: {}", zh: "视频未能复制：{}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_kept_once_and_the_list_is_by_name() {
        let base = std::env::temp_dir().join(format!("winrust-own-{}", std::process::id()));
        let (from, to) = (base.join("from"), base.join("to"));
        std::fs::create_dir_all(&from).unwrap();
        let src = from.join("Rain.MP4");
        std::fs::write(&src, b"a").unwrap();
        let first = keep(&src, &to).unwrap();
        assert_eq!(keep(&src, &to).unwrap(), first, "the same file: no second copy");
        assert_eq!(keep(&first, &to).unwrap(), first, "picked from the folder itself");
        std::fs::write(&src, b"b").unwrap();
        assert!(keep(&src, &to).unwrap().ends_with("Rain (2).MP4"));
        std::fs::write(to.join("note.txt"), b"x").unwrap();
        std::fs::write(to.join("another.77.part"), b"x").unwrap();
        std::fs::write(to.join("aurora.wmv"), b"x").unwrap();
        assert_eq!(own(&to).iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["aurora", "Rain", "Rain (2)"]);
        assert!(own(&base.join("nowhere")).is_empty());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn files_are_compared_to_their_ends() {
        let dir = std::env::temp_dir().join(format!("winrust-same-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        let mut long = vec![7u8; (2 << 20) + 5];
        std::fs::write(&a, &long).unwrap();
        std::fs::write(&b, &long).unwrap();
        assert!(same_bytes(&a, &b).unwrap());
        *long.last_mut().unwrap() = 8;
        std::fs::write(&b, &long).unwrap();
        assert!(!same_bytes(&a, &b).unwrap(), "the last byte differs");
        std::fs::write(&b, &long[1..]).unwrap();
        assert!(!same_bytes(&a, &b).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
