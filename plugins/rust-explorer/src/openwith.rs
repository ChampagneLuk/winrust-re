//! "Open with" > "Choose another app": the window "Choose an app" (the board FileMenu; `docs/design-specs/open-with.md`).
//! Windows' own picker (`openas`, OpenWith.exe) needs explorer.exe, which does not run beside this shell, so that row of the bar's
//! menu comes here instead ([`start`], from `shellmenu`). The window is a process of its own (`rust-explorer --open-with <file>`):
//! the desktop, which is no `winrust-ui` window, has it too. It runs as the file manager does, with the user's own rights, and so
//! does what it starts (a program that wants more asks through Windows' own prompt; nothing here elevates).
//!
//! The choice is for this once: nothing here writes an association (no `UserChoice`, no "always"). The list (the apps of the file's
//! type, then every other app Windows knows for it and the desktop programs of the Start menu) and the icons are gathered on a
//! worker; the machine is behind `fm::backend::Backend` (`Do::Apps`, `Do::OpenWith`, `Do::BrowseApp`), so the tests and `--render`
//! run on the made-up one. After upstream c7ff5dea (`openwith.rs`, `appchooser.rs`).
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use winrust_common::{t, tf};
use winrust_ui::{
    anim::now_ms,
    core::App,
    frame::{Button, Cx, Frame, Id, Mods},
    gfx::{Align, Canvas, Font, Picture, Rect, Rgba, Sample},
    widgets::{
        field::{self, FieldStyle},
        field_model::{Ev, TextField},
        look::{self, T1, T2, T3},
        scroll::{bar_down, bar_drag, bar_id, bar_up, scroll, wheel},
        scroll_model::Scroll,
    },
};

use crate::fm::backend::{Backend, Do};

/// A program that can open the file: one Windows knows for the type (started through its handler, a Store app too), or, with
/// `program`, a desktop program of the Start menu (`exe` gets the file as its argument).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    /// The program's path; what Windows calls a Store app otherwise.
    pub exe: String,
    /// The file whose picture is its icon ("" for none).
    pub icon: String,
    pub program: bool,
}

impl AppEntry {
    /// What its icon is kept under.
    fn key(&self) -> String {
        if self.exe.is_empty() { self.name.to_lowercase() } else { self.exe.to_lowercase() }
    }
}

/// The worker's lists (`MSG_APPS`, wp = `Box<AppsMsg>`): the apps of the file's type first (`default`: the first of them is the one
/// Windows opens the type with), then, with `other`, all the rest.
pub struct AppsMsg {
    pub other: bool,
    pub default: bool,
    pub apps: Vec<AppEntry>,
}

/// An app's icon (`MSG_APP_ICON`, wp = `Box<IconMsg>`): premultiplied BGRA, or no pixels when it has none.
pub struct IconMsg {
    pub key: String,
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

pub const MSG_APPS: u32 = 0x8000 + 30;
pub const MSG_APP_ICON: u32 = 0x8000 + 31;
/// `WM_COPYDATA` tag: the text of a toast for the window that asked for the chooser (UTF-16, no NUL).
pub const COPY_SAY: usize = 0x5753_4159;

// ---------------------------------------------------------------------------------------------------------------------
// the pure parts

/// Whether `target`, which a Start menu shortcut or a handler called `name` points to, is an app to offer: a program (.exe), not
/// an uninstaller, an installer or the Windows installer's launcher. (Help and web shortcuts point to no .exe.)
#[must_use]
pub fn is_app_target(name: &str, target: &str) -> bool {
    let target = target.to_lowercase();
    let Some(stem) = target.rsplit(['\\', '/']).next().and_then(|f| f.strip_suffix(".exe")) else { return false };
    !(stem.starts_with("unins") || stem.contains("uninstall") || matches!(stem, "setup" | "install" | "installer" | "msiexec") || name.to_lowercase().contains("uninstall"))
}

/// `apps` in their order without the nameless ones and without twins: the same name, or the same program under two names, comes
/// once, and not at all when `known` (the list shown above) has it.
#[must_use]
pub fn unique(apps: Vec<AppEntry>, known: &[AppEntry]) -> Vec<AppEntry> {
    let low = |s: &str| s.trim().to_lowercase();
    let mut out: Vec<AppEntry> = Vec::new();
    for a in apps {
        let twin = |b: &AppEntry| low(&b.name) == low(&a.name) || (!a.exe.is_empty() && low(&b.exe) == low(&a.exe));
        if !a.name.trim().is_empty() && !known.iter().chain(&out).any(twin) {
            out.push(a);
        }
    }
    out
}

/// The file as the argument of a program picked by hand: quoted (a path may hold spaces). `None` for a path that cannot be quoted
/// (a real one holds no `"`): nothing is started with a command line that says something else.
#[must_use]
pub fn file_arg(file: &Path) -> Option<String> {
    let s = file.to_string_lossy();
    (!s.is_empty() && !s.contains('"') && !s.ends_with('\\')).then(|| format!("\"{s}\""))
}

pub fn could_not_start(name: &str) -> String {
    tf!("Не удалось запустить {}", "Could not start {}", ja: "{} を起動できませんでした", pt: "Não foi possível iniciar {}", zh: "无法启动 {}", name)
}

fn title() -> &'static str {
    t!("Выберите приложение", "Choose an app", ja: "アプリを選択", pt: "Escolha um aplicativo", zh: "选择应用")
}

// ---------------------------------------------------------------------------------------------------------------------
// the window

/// The card of the board (`.owc`): 380 x 520, the header 68 high, the search box, the list down to the footer of 48.
const SIZE: (f32, f32) = (380.0, 520.0);
const HEAD: f32 = 68.0;
const LIST_TOP: f32 = 110.0;
const FOOT: f32 = 48.0;
const ROW: f32 = 42.0;
const GROUP: f32 = 28.0;
const LOAD: f32 = 40.0;
/// `--menuSolid` of the board.
const CARD: Rgba = Rgba::pair(0x1c1d23, 0xf7f7f9);
const SEARCH: FieldStyle = FieldStyle { bare: true, pad: 12.0, ..FieldStyle::SEARCH };
/// The tiles of apps that have no picture of their own (the board's).
const TILES: [u32; 8] = [0x10b981, 0x2c8be6, 0x7c5cff, 0xf0a63c, 0x3b82f6, 0x6aa84f, 0xf58220, 0x5b6170];

pub const ID_Q: Id = 1;
const ID_CLEAR: Id = ID_Q + 1;
pub const ID_CLOSE: Id = 3;
pub const ID_BROWSE: Id = 4;
const ID_LIST: Id = 10;
pub const ID_ROW: Id = 100;

const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_UP: u32 = 0x26;
const VK_DOWN: u32 = 0x28;

#[derive(Default)]
struct Icon {
    w: i32,
    h: i32,
    px: Vec<u32>,
    pic: Option<Picture>,
}

pub struct Chooser {
    be: Arc<dyn Backend>,
    hwnd: isize,
    pub file: PathBuf,
    /// The apps of the file's type, and all the others.
    pub rec: Vec<AppEntry>,
    pub other: Vec<AppEntry>,
    /// The first of `rec` is what Windows opens the type with.
    pub default: bool,
    /// The others are still being gathered.
    pub loading: bool,
    pub q: TextField,
    /// The picked row, counted through what the search leaves.
    pub sel: usize,
    scroll: Scroll,
    icons: HashMap<String, Icon>,
    /// The picked row is brought into view at the next frame (a key moved it).
    reveal: bool,
    /// An app was chosen (or Browse): nothing more is started from this window.
    pub done: bool,
}

/// Where row `i` of the list starts in its content, `rec` of the rows being the apps of the type (each group has a heading).
fn row_top(i: usize, rec: usize) -> f32 {
    let group = |k: usize| if k > 0 { GROUP + k as f32 * ROW } else { 0.0 };
    2.0 + if i < rec { GROUP + i as f32 * ROW } else { group(rec) + GROUP + (i - rec) as f32 * ROW }
}

/// `s` in lines no wider than `w` (the words kept whole when they fit; a text without spaces is cut where it must be).
fn wrap(c: &mut Canvas<'_>, s: &str, f: Font, w: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in s.split_inclusive(' ') {
        let last = lines.last_mut().unwrap();
        if last.is_empty() || c.measure(&format!("{last}{word}"), f) <= w {
            last.push_str(word);
        } else {
            lines.push(word.to_string());
        }
        // one word wider than the line (Japanese and Chinese have no spaces): character by character
        while c.measure(lines.last().unwrap(), f) > w {
            let last = lines.last_mut().unwrap();
            if last.chars().count() < 2 {
                break;
            }
            let mut n = last.chars().count() - 1;
            while n > 1 && c.measure(&last.chars().take(n).collect::<String>(), f) > w {
                n -= 1;
            }
            let rest: String = last.chars().skip(n).collect();
            *last = last.chars().take(n).collect();
            lines.push(rest);
        }
    }
    lines
}

impl Chooser {
    #[must_use]
    pub fn new(be: Arc<dyn Backend>, file: PathBuf) -> Self {
        Self { be, hwnd: 0, file, rec: Vec::new(), other: Vec::new(), default: false, loading: true, q: TextField::new(), sel: 0, scroll: Scroll::default(), icons: HashMap::new(), reveal: false, done: false }
    }

    /// What the search leaves (a part of the name, in any case): the apps of the type, then the others; and how many are the first.
    #[must_use]
    pub fn shown(&self) -> (Vec<&AppEntry>, usize) {
        let q = self.q.text.trim().to_lowercase();
        let hit = |a: &&AppEntry| q.is_empty() || a.name.to_lowercase().contains(&q);
        let rec: Vec<&AppEntry> = self.rec.iter().filter(hit).collect();
        let n = rec.len();
        (rec.into_iter().chain(self.other.iter().filter(hit)).collect(), n)
    }

    /// The worker's list came.
    pub fn got(&mut self, m: AppsMsg) {
        if m.other {
            self.other = m.apps;
            self.loading = false;
        } else {
            self.rec = m.apps;
            self.default = m.default;
        }
    }

    fn searched(&mut self) {
        self.sel = 0;
        self.reveal = true;
    }

    /// Row `i` of what is shown opens the file, once, and the window goes.
    fn choose(&mut self, i: usize, cx: &mut Cx) {
        if self.done {
            return;
        }
        let Some(app) = self.shown().0.get(i).map(|a| (*a).clone()) else { return };
        self.done = true;
        self.be.run(self.hwnd, Do::OpenWith { app, file: self.file.clone() });
        cx.close_window();
    }

    fn ext(&self) -> String {
        self.file.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase())
    }

    fn paint(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let (w, h) = f.size;
        let ink = Rgba::white;
        let ext = self.ext();
        c.fill(Rect::new(0.0, 0.0, w, h), 0.0, CARD);

        // the header: the file's type on a sheet, the title, what the choice is for, the close button
        let tag = Rect::new(16.0, 16.0, 36.0, 40.0);
        c.fill(tag, 6.0, ink(0.08));
        c.ring(tag, 6.0, 1.0, ink(0.08));
        c.text(&ext.to_uppercase().chars().take(4).collect::<String>(), Rect::new(tag.x, tag.y + 22.0, tag.w, 12.0), Font::new(9.5, 600).tracking(0.02), T2, Align::Center);
        let name = self.file.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let sub = tf!("{} · только на этот раз", "{} · this time only, the default stays", ja: "{} · 今回のみ、既定は変わりません", pt: "{} · só desta vez, o padrão não muda", zh: "{} · 仅此一次，默认应用不变", name);
        c.text_fit(title(), Rect::new(64.0, 18.5, w - 116.0, 18.0), Font::new(15.0, 600), T1, Align::Start);
        c.text_fit(&sub, Rect::new(64.0, 38.5, w - 116.0, 15.0), Font::new(12.0, 400), T3, Align::Start);
        let x = Rect::new(w - 40.0, 16.0, 28.0, 28.0);
        let hot = f.item(ID_CLOSE, x);
        f.tip(t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭"));
        c.fill(x, 8.0, ink(0.075 * hot.hover + 0.045 * hot.press));
        c.icon("M6 6l12 12M18 6L6 18", (x.cx(), x.cy()), 12.0, 2.4, if hot.hover > 0.5 { T1 } else { T2 }, 0.0);

        // the search box
        let fr = Rect::new(12.0, HEAD, w - 24.0, 36.0);
        c.fill(fr, 10.0, ink(0.07));
        c.ring(fr, 10.0, 1.0, ink(0.08));
        field::field_with(c, f, ID_Q, fr, &mut self.q, t!("Поиск приложений", "Search apps", ja: "アプリを検索", pt: "Pesquisar aplicativos", zh: "搜索应用"), &SEARCH);
        if f.focused(ID_Q) {
            c.ring(fr, 10.0, 1.5, look::accent());
        }

        // the list: the apps of the type under their heading, then the others under theirs
        let q = self.q.text.trim().to_string();
        let (rows, nrec): (Vec<(String, String)>, usize) = {
            let (s, n) = self.shown();
            (s.iter().map(|a| (a.name.clone(), a.key())).collect(), n)
        };
        let n = rows.len();
        self.sel = self.sel.min(n.saturating_sub(1));
        let (loading, sel, default) = (self.loading, self.sel, self.default && q.is_empty());
        let lr = Rect::new(0.0, LIST_TOP, w, h - LIST_TOP - FOOT);
        let small = Font::new(12.0, 400);
        if n == 0 && !loading {
            let (x0, top) = (38.0, lr.y + 50.0);
            let body = if q.is_empty() {
                t!("Найдите приложение на этом компьютере.", "Browse for the app on this PC.", ja: "この PC でアプリを探してください。", pt: "Procure o aplicativo neste PC.", zh: "请在这台电脑上查找应用。").to_string()
            } else {
                tf!("По запросу «{}» ничего нет. Попробуйте другое название или найдите приложение на диске.", "Nothing matches \u{201C}{}\u{201D}. Try another name, or browse for the app.", ja: "「{}」に一致するものはありません。別の名前を試すか、アプリを参照してください。", pt: "Nada corresponde a \u{201C}{}\u{201D}. Tente outro nome ou procure o aplicativo.", zh: "没有与「{}」匹配的项。请尝试其他名称，或浏览查找应用。", q)
            };
            c.text(t!("Приложения не найдены", "No apps found", ja: "アプリが見つかりません", pt: "Nenhum aplicativo encontrado", zh: "未找到应用"), Rect::new(x0, top, w - 2.0 * x0, 17.0), Font::new(12.0, 500), T1, Align::Center);
            for (k, line) in wrap(c, &body, small, w - 2.0 * x0).iter().enumerate().take(5) {
                c.text(line.trim(), Rect::new(x0, top + 23.0 + k as f32 * 17.0, w - 2.0 * x0, 17.0), small, T3, Align::Center);
            }
        } else {
            let group = |k: usize| if k > 0 { GROUP + k as f32 * ROW } else { 0.0 };
            let content = 2.0 + group(nrec) + group(n - nrec) + if loading { LOAD } else { 0.0 } + 6.0;
            if std::mem::take(&mut self.reveal) && n > 0 {
                self.scroll.set_extent(content, lr.h);
                // the first row of a group comes into view with its heading, the last one with the list's end
                let top = row_top(sel, nrec);
                let y0 = if sel == 0 { 0.0 } else if sel == nrec { top - GROUP } else { top };
                let y1 = if sel + 1 == n { content } else { top + ROW };
                self.scroll.ensure_visible(y0, y1 - y0, f.now);
            }
            let icons = &mut self.icons;
            scroll(c, f, ID_LIST, lr, &mut self.scroll, content, |c, f, v| {
                let mut y = 2.0;
                for (i, (name, key)) in rows.iter().enumerate() {
                    if (i == 0 && nrec > 0) || i == nrec {
                        let label = if i < nrec {
                            tf!("Для файлов .{}", "For .{} files", ja: ".{} ファイル用", pt: "Para arquivos .{}", zh: "用于 .{} 文件", ext)
                        } else {
                            t!("Другие приложения", "Other apps", ja: "その他のアプリ", pt: "Outros aplicativos", zh: "其他应用").to_string()
                        };
                        c.text(&label, Rect::new(16.0, v.at(y) + 10.0, w - 32.0, 14.0), small, T3, Align::Start);
                        y += GROUP;
                    }
                    // the bar of a list that scrolls has its own strip (the board's rows end before it)
                    let r = Rect::new(6.0, v.at(y), w - 12.0 - if content > lr.h { 8.0 } else { 0.0 }, ROW);
                    y += ROW;
                    if r.y + r.h < lr.y || r.y > lr.y + lr.h {
                        continue;
                    }
                    let hot = f.item(ID_ROW + i as Id, r);
                    if name.chars().count() > 34 {
                        f.tip(name.clone());
                    }
                    if i == sel {
                        c.fill(r, 9.0, look::accent().alpha(0.18));
                        c.ring(r, 9.0, 1.0, look::accent().alpha(0.4));
                    } else {
                        c.fill(r, 9.0, ink(0.075 * hot.hover + 0.045 * hot.press));
                    }
                    let ir = Rect::new(r.x + 10.0, r.cy() - 12.0, 24.0, 24.0);
                    match icons.get_mut(key) {
                        Some(ic) if !ic.px.is_empty() => {
                            if ic.pic.as_ref().is_none_or(|p| c.picture_stale(p)) {
                                ic.pic = c.pixels(&ic.px, ic.w, ic.h);
                            }
                            if let Some(p) = &ic.pic {
                                c.picture_in(p, ir, 0.0, 1.0, Sample::Smooth);
                            }
                        }
                        // no picture of its own: its first letter on a tile
                        Some(_) => {
                            let bg = TILES[name.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(usize::from(b))) % TILES.len()];
                            c.fill(ir, 6.0, Rgba::new((bg >> 16) as f32 / 255.0, ((bg >> 8) & 255) as f32 / 255.0, (bg & 255) as f32 / 255.0, 1.0));
                            c.text(&name.trim().chars().take(1).collect::<String>().to_uppercase(), ir, Font::new(11.0, 700), Rgba::pure_white(1.0), Align::Center);
                        }
                        // the worker has not come to it yet
                        None => c.fill(ir, 6.0, ink(0.06)),
                    }
                    let (bf, bt) = (Font::new(11.0, 400), t!("По умолчанию", "Default", ja: "既定", pt: "Padrão", zh: "默认"));
                    let bw = if default && i == 0 && nrec > 0 { c.measure(bt, bf) + 14.0 } else { 0.0 };
                    let nx = ir.x + 36.0;
                    c.text_fit(name, Rect::new(nx, r.y, r.x + r.w - 10.0 - nx - if bw > 0.0 { bw + 12.0 } else { 0.0 }, ROW), look::BODY, T1, Align::Start);
                    if bw > 0.0 {
                        let b = Rect::new(r.x + r.w - 10.0 - bw, r.cy() - 10.0, bw, 20.0);
                        c.fill(b, 5.0, ink(0.08));
                        c.text(bt, b, bf, T2, Align::Center);
                    }
                }
                if loading {
                    let cy = v.at(y) + LOAD / 2.0;
                    c.arc((24.0, cy), 5.0, (f.now % 800) as f32 * 0.45, 270.0, 2.0, T3);
                    c.text(t!("Загрузка других приложений…", "Loading other apps…", ja: "他のアプリを読み込み中…", pt: "Carregando outros aplicativos…", zh: "正在加载其他应用…"), Rect::new(40.0, cy - 10.0, w - 60.0, 20.0), small, T3, Align::Start);
                    f.due(f.now + 16);
                }
            });
        }

        // the footer: a program picked by hand, and what Enter does
        let fy = h - FOOT;
        c.fill(Rect::new(0.0, fy, w, 1.0), 0.0, ink(0.07));
        let (label, lf) = (t!("Найти приложение на этом компьютере…", "Browse for an app on this PC…", ja: "この PC でアプリを探す…", pt: "Procurar um aplicativo neste PC…", zh: "在这台电脑上查找应用…"), Font::new(13.0, 500));
        let lw = c.measure(label, lf);
        let link = Rect::new(8.0, fy + 8.0, (lw + 39.0).min(w - 16.0), 32.0);
        let hot = f.item(ID_BROWSE, link);
        c.fill(link, 8.0, ink(0.075 * hot.hover + 0.045 * hot.press));
        c.icon("M3.5 6.5h6l2 2h9v10h-17z", (link.x + 15.5, link.cy()), 15.0, 1.9, T2, 0.0);
        c.text_fit(label, Rect::new(link.x + 31.0, link.y, link.w - 35.0, 32.0), lf, T1, Align::Start);
        // "Enter open" where the link leaves it room (the Russian link does not)
        let (kf, of, open) = (Font::new(10.5, 400), Font::new(11.5, 400), t!("открыть", "open", ja: "開く", pt: "abrir", zh: "打开"));
        let (kw, ow) = ((c.measure("Enter", kf) + 10.0).max(18.0), c.measure(open, of));
        let kx = w - 12.0 - ow - 4.0 - kw;
        if kx >= link.x + link.w + 8.0 {
            let k = Rect::new(kx, fy + 15.0, kw, 18.0);
            c.fill(k, 4.0, ink(0.08));
            c.fill(Rect::new(k.x + 2.0, k.y + 17.0, kw - 4.0, 1.0), 0.0, ink(0.12));
            c.text("Enter", k, kf, T2, Align::Center);
            c.text(open, Rect::new(kx + kw + 4.0, fy, ow + 2.0, FOOT), of, T3, Align::Start);
        }
        c.ring(Rect::new(0.0, 0.0, w, h), winrust_ui::core::RADIUS, 1.0, ink(0.1));
    }
}

impl App for Chooser {
    fn title(&self) -> String {
        title().to_string()
    }

    fn min_size(&self) -> (f32, f32) {
        SIZE
    }

    fn fixed_size(&self) -> Option<(f32, f32)> {
        Some(SIZE)
    }

    fn caption_height(&self) -> f32 {
        HEAD
    }

    fn start(&mut self, hwnd: isize) {
        self.hwnd = hwnd;
        self.be.run(hwnd, Do::Apps(self.file.clone()));
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        self.paint(c, f);
    }

    fn activate(&mut self, on: bool, cx: &mut Cx) {
        // the search box has the keyboard from the start. The window stays when another one comes to the front (as Windows' own
        // picker does): the bar gives the keyboard back to the window whose menu it drew, and that must not put this one away
        if on {
            cx.focus(ID_Q);
        }
    }

    fn click(&mut self, id: Id, b: Button, _x: f32, _y: f32, cx: &mut Cx) {
        if b != Button::Left {
            return;
        }
        match id {
            ID_CLOSE => cx.close_window(),
            ID_BROWSE if !self.done => {
                self.done = true;
                self.be.run(self.hwnd, Do::BrowseApp(self.file.clone()));
                cx.close_window();
            }
            ID_CLEAR => {
                self.q.set_text("");
                self.searched();
                cx.focus(ID_Q);
            }
            i if i >= ID_ROW => self.choose((i - ID_ROW) as usize, cx),
            _ => {}
        }
        cx.invalidate();
    }

    fn down(&mut self, id: Id, _b: Button, x: f32, y: f32, cx: &mut Cx) {
        if id == ID_Q {
            self.q.mouse_down(x, cx.mods.shift, now_ms());
        } else if id == bar_id(ID_LIST) {
            bar_down(&mut self.scroll, y, now_ms());
        }
        cx.invalidate();
    }

    fn drag(&mut self, id: Id, x: f32, y: f32, cx: &mut Cx) {
        if id == ID_Q {
            self.q.mouse_drag(x, now_ms());
        } else if id == bar_id(ID_LIST) {
            bar_drag(&mut self.scroll, y, now_ms());
        }
        cx.invalidate();
    }

    fn release(&mut self, _id: Id, _cx: &mut Cx) {
        self.q.mouse_up();
        bar_up(&mut self.scroll);
    }

    fn wheel(&mut self, _id: Option<Id>, _dx: f32, dy: f32, _m: Mods, cx: &mut Cx) {
        wheel(&mut self.scroll, cx.pointer, dy, ROW, now_ms());
        cx.invalidate();
    }

    /// The keys are the list's and the search box's whatever has the focus: the window is one search.
    fn key(&mut self, vk: u32, m: Mods, cx: &mut Cx) -> bool {
        let last = self.shown().0.len().saturating_sub(1) as i64;
        let step = match vk {
            VK_DOWN => 1,
            VK_UP => -1,
            VK_NEXT => 8,
            VK_PRIOR => -8,
            VK_END => last,
            VK_HOME => -last,
            _ => 0,
        };
        cx.invalidate();
        if step != 0 {
            self.sel = (self.sel as i64 + step).clamp(0, last) as usize;
            self.reveal = true;
            return true;
        }
        match vk {
            VK_RETURN => self.choose(self.sel, cx),
            VK_ESCAPE => cx.close_window(),
            _ => {
                let ev = field::key(&mut self.q, cx, vk, m, now_ms());
                if ev == Ev::Edited {
                    self.searched();
                }
                return ev.used();
            }
        }
        true
    }

    fn text(&mut self, s: &str, cx: &mut Cx) {
        if s.chars().any(char::is_control) {
            return;
        }
        field::text(&mut self.q, s, now_ms());
        self.searched();
        cx.invalidate();
    }

    fn message(&mut self, msg: u32, wp: usize, _lp: isize, cx: &mut Cx) {
        match msg {
            // SAFETY: `wp` is the `Box<AppsMsg>` the worker posted for this window, taken back exactly once.
            MSG_APPS => self.got(unsafe { *Box::from_raw(wp as *mut AppsMsg) }),
            MSG_APP_ICON => {
                // SAFETY: `wp` is the `Box<IconMsg>` the worker posted for this window, taken back exactly once.
                let m = unsafe { *Box::from_raw(wp as *mut IconMsg) };
                self.icons.insert(m.key, Icon { w: m.w, h: m.h, px: m.px, pic: None });
            }
            _ => {}
        }
        cx.invalidate();
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the states of the board (`--render <png> state=open-with..`)

/// The window's states on the board ("Open with · choose an app"); the toast of an app that did not start is the file manager's
/// (`open-with-failed`), and the submenu with "Choose another app" is the bar's (`topbar --render-panel <png> filemenu state=openwith`).
pub const STATES: [&str; 5] = ["open-with", "open-with-loading", "open-with-search", "open-with-none", "open-with-scrolled"];

/// The window in a state of the board, on the made-up machine; `None` for a state that is not the window's.
#[must_use]
pub fn demo(state: &str) -> Option<Chooser> {
    if !STATES.contains(&state) {
        return None;
    }
    let apps = |names: &[&str]| names.iter().map(|n| AppEntry { name: (*n).into(), ..AppEntry::default() }).collect::<Vec<_>>();
    let mut c = Chooser::new(Arc::new(crate::fm::demo::Fake::default()), PathBuf::from(r"C:\Users\Alex\Documents\notes.txt"));
    c.got(AppsMsg { other: false, default: true, apps: apps(&["Notepad", "Visual Studio Code", "Cursor", "Microsoft Edge"]) });
    if state != "open-with-loading" {
        c.got(AppsMsg { other: true, default: false, apps: apps(&["7-Zip File Manager", "GIMP 2.10", "Krita", "LibreOffice Writer", "Microsoft Word", "Notepad++", "Obsidian", "Paint", "Sublime Text", "Terminal", "Typora \u{2014} a minimal Markdown editor and reader", "VLC media player", "WinRust Photos", "WordPad"]) });
    }
    // the made-up apps have no pictures: each is a letter on a tile, as on the board
    for a in c.rec.iter().chain(&c.other) {
        c.icons.insert(a.key(), Icon::default());
    }
    match state {
        "open-with-search" => c.q.set_text("wor"),
        "open-with-none" => c.q.set_text("blender"),
        "open-with-scrolled" => (c.sel, c.reveal) = (14, true),
        _ => {}
    }
    Some(c)
}

// ---------------------------------------------------------------------------------------------------------------------
// the machine

pub(crate) use live::{browse, gather, run, start, start_app};

mod live {
    use std::{
        ffi::c_void,
        path::{Path, PathBuf},
        sync::{
            Arc, Mutex,
            atomic::{AtomicIsize, Ordering::Relaxed},
        },
    };

    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            Storage::FileSystem::WIN32_FIND_DATAW,
            System::{
                Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject, IPersistFile, STGM_READ},
                DataExchange::COPYDATASTRUCT,
            },
            UI::{
                Shell::{
                    ASSOC_FILTER, ASSOC_FILTER_NONE, ASSOC_FILTER_RECOMMENDED, ASSOCF_NONE, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, BHID_DataObject, Common::COMDLG_FILTERSPEC, FileOpenDialog,
                    IAssocHandler, IFileOpenDialog, IShellItem, IShellLinkW, SHAssocEnumHandlers, SHCreateItemFromParsingName, SHLoadIndirectString, SIGDN_FILESYSPATH, ShellLink,
                },
                WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA},
            },
        },
        core::{HSTRING, Interface, PCWSTR, PWSTR},
    };
    use winrust_common::t;

    use super::{AppEntry, AppsMsg, COPY_SAY, Chooser, IconMsg, MSG_APP_ICON, MSG_APPS, SIZE, could_not_start, file_arg, is_app_target, title, unique};
    use crate::fm::live::{post_boxed, shell_picture};

    /// The window that asked for the chooser (0: none): it says what could not be started.
    static OWNER: AtomicIsize = AtomicIsize::new(0);
    /// What was started as the window went: the process waits for it (a program's start, the file dialog of Browse).
    static PENDING: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

    /// "Choose another app" was chosen in the menu `owner` (a file manager window, or the desktop) showed for `file`: the chooser
    /// starts as a process of its own, with the rights this one has.
    pub(crate) fn start(owner: isize, file: &Path) {
        let Ok(exe) = std::env::current_exe() else { return };
        if let Ok(child) = std::process::Command::new(exe).arg("--open-with").arg(file).arg(format!("owner={owner}")).spawn() {
            // SAFETY: plain call. The new window may come to the front, as far as this process may let it.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
        }
    }

    /// `rust-explorer --open-with <file> [owner=<hwnd>]`: the window, until an app is chosen or it is put away, and then what was
    /// started from it.
    pub(crate) fn run(file: PathBuf, owner: isize) -> i32 {
        OWNER.store(owner, Relaxed);
        let app = Chooser::new(Arc::new(crate::fm::backend::Real), file);
        let code = winrust_ui::window::run(Box::new(app), winrust_ui::window::Options { class: "RustExplorerOpenWith", size: SIZE, icon: 1, place_file: None });
        let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        for t in pending {
            let _ = t.join();
        }
        code
    }

    fn later(f: impl FnOnce() + Send + 'static) {
        let t = std::thread::spawn(move || {
            // SAFETY: COM for this thread alone (the shell's handlers and its file dialog want a single-threaded apartment).
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            f();
            if com {
                // SAFETY: pairs with the CoInitializeEx above.
                unsafe { CoUninitialize() };
            }
        });
        PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(t);
    }

    /// The window that asked shows `text` as its toast; with no such window (the desktop), a message box does.
    fn say(text: &str) {
        let owner = OWNER.load(Relaxed);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let cds = COPYDATASTRUCT { dwData: COPY_SAY, cbData: (wide.len() * 2) as u32, lpData: wide.as_ptr() as *mut c_void };
        let mut r = 0usize;
        // SAFETY: the data outlives the synchronous send, which gives up on a hung window.
        let told = owner != 0 && unsafe { SendMessageTimeoutW(HWND(owner as *mut c_void), WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 2000, Some(&mut r)) }.0 != 0 && r == 1;
        if !told {
            crate::warn(std::ptr::null_mut(), text);
        }
    }

    /// A string the shell allocated, as ours.
    unsafe fn take(p: PWSTR) -> String {
        // SAFETY: a NUL-terminated string from the shell's allocator, freed once.
        unsafe {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    fn text_of(buf: &[u16]) -> String {
        String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
    }

    fn ext_of(file: &Path) -> String {
        file.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()))
    }

    /// The file an icon location names: itself, or for a Store app ("@{package?ms-resource:..}") the picture Windows resolves it to.
    unsafe fn icon_file(loc: &str) -> String {
        let loc = loc.trim().trim_matches('"');
        if !loc.starts_with('@') {
            return loc.to_string();
        }
        let mut buf = [0u16; 1024];
        // SAFETY: the buffer is as long as the call is told.
        if unsafe { SHLoadIndirectString(&HSTRING::from(loc), &mut buf, None) }.is_ok() { text_of(&buf) } else { String::new() }
    }

    /// The handlers Windows has for the type (RECOMMENDED: the ones Explorer's own list shows; NONE: every app that can open it).
    unsafe fn enum_handlers(ext: &str, filter: ASSOC_FILTER) -> Vec<(AppEntry, IAssocHandler)> {
        let mut all = Vec::new();
        if ext.is_empty() {
            return all;
        }
        // SAFETY: COM calls on this thread's apartment; every string the shell hands out is taken and freed.
        unsafe {
            let Ok(list) = SHAssocEnumHandlers(&HSTRING::from(ext), filter) else { return all };
            loop {
                let mut one: [Option<IAssocHandler>; 1] = [None];
                let mut got = 0u32;
                if list.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                    break;
                }
                let Some(h) = one[0].take() else { break };
                let name = h.GetUIName().map(|p| take(p)).unwrap_or_default();
                let exe = h.GetName().map(|p| take(p)).unwrap_or_default();
                let (mut loc, mut index) = (PWSTR::null(), 0i32);
                let at = if h.GetIconLocation(&mut loc, &mut index).is_ok() && !loc.is_null() { take(loc) } else { String::new() };
                let program = Path::new(&exe).is_file();
                // a program that is an installer or an uninstaller is no app to open a file with
                if program && !is_app_target(&name, &exe) {
                    continue;
                }
                let icon = if program { exe.clone() } else { icon_file(&at) };
                all.push((AppEntry { name, exe, icon, program: false }, h));
            }
        }
        all
    }

    unsafe fn handlers(ext: &str, filter: ASSOC_FILTER) -> Vec<AppEntry> {
        // SAFETY: as `enum_handlers`.
        unsafe { enum_handlers(ext, filter) }.into_iter().map(|(a, _)| a).collect()
    }

    /// What Windows says of the type's default app (its program, its name); "" when it says nothing.
    unsafe fn assoc(ext: &str, what: ASSOCSTR) -> String {
        let (mut buf, mut n) = ([0u16; 520], 520u32);
        // SAFETY: the buffer is as long as the call is told. The association is only read.
        if unsafe { AssocQueryStringW(ASSOCF_NONE, what, &HSTRING::from(ext), PCWSTR::null(), Some(PWSTR(buf.as_mut_ptr())), &mut n) }.is_ok() { text_of(&buf) } else { String::new() }
    }

    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 8 {
                    walk(&p, out, depth + 1);
                }
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                out.push(p);
            }
        }
    }

    /// The desktop programs of the Start menu (both Programs folders, subfolders too), by their shortcuts.
    unsafe fn start_apps() -> Vec<AppEntry> {
        let mut files = Vec::new();
        for v in ["ProgramData", "APPDATA"] {
            if let Some(d) = std::env::var_os(v) {
                walk(&PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs"), &mut files, 0);
            }
        }
        let mut apps = Vec::new();
        // SAFETY: one shell link object of this thread's apartment reads every shortcut; the buffers are as long as the calls are told.
        unsafe {
            let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return apps };
            let Ok(saved) = link.cast::<IPersistFile>() else { return apps };
            for f in files {
                if saved.Load(&HSTRING::from(f.as_os_str()), STGM_READ).is_err() {
                    continue;
                }
                let (mut buf, mut fd) = ([0u16; 520], WIN32_FIND_DATAW::default());
                if link.GetPath(&mut buf, &mut fd, 0).is_err() {
                    continue;
                }
                let (target, name) = (text_of(&buf), f.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
                if is_app_target(&name, &target) && Path::new(&target).is_file() {
                    apps.push(AppEntry { name, icon: target.clone(), exe: target, program: true });
                }
            }
        }
        apps
    }

    /// The icons of `apps` for the window, one message each (no pixels for an app without one); false when the window is gone.
    fn icons(owner: isize, apps: &[AppEntry]) -> bool {
        apps.iter().all(|a| {
            let (w, h, px) = (if a.icon.is_empty() { None } else { shell_picture(Path::new(&a.icon), 48) }).unwrap_or_default();
            post_boxed(owner, MSG_APP_ICON, IconMsg { key: a.key(), w, h, px })
        })
    }

    /// `Do::Apps`: a worker gathers what can open `file` and posts it to the window `owner`: the apps of its type at once (the
    /// default one first), then everything else Windows knows for the type and the programs of the Start menu, by name; the icons
    /// follow each list.
    pub(crate) fn gather(owner: isize, file: PathBuf) {
        std::thread::spawn(move || {
            // SAFETY: COM on this worker's own apartment, and the shell's calls below on it.
            unsafe {
                let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let ext = ext_of(&file);
                let mut rec = unique(handlers(&ext, ASSOC_FILTER_RECOMMENDED), &[]);
                let (exe, name) = (assoc(&ext, ASSOCSTR_EXECUTABLE).to_lowercase(), assoc(&ext, ASSOCSTR_FRIENDLYAPPNAME).to_lowercase());
                let default = rec.iter().position(|a| (!exe.is_empty() && a.exe.to_lowercase() == exe) || (!name.is_empty() && a.name.to_lowercase() == name));
                if let Some(i) = default {
                    let a = rec.remove(i);
                    rec.insert(0, a);
                }
                if post_boxed(owner, MSG_APPS, AppsMsg { other: false, default: default.is_some(), apps: rec.clone() }) && icons(owner, &rec) {
                    let mut other = unique(handlers(&ext, ASSOC_FILTER_NONE).into_iter().chain(start_apps()).collect(), &rec);
                    other.sort_by_cached_key(|a| a.name.to_lowercase());
                    let _ = post_boxed(owner, MSG_APPS, AppsMsg { other: true, default: false, apps: other.clone() }) && icons(owner, &other);
                }
                if com {
                    CoUninitialize();
                }
            }
        });
    }

    /// Starts the program `exe` with the file as its argument, in the file's folder. `ShellExecuteW`'s "open": a program that asks
    /// for more rights shows Windows' own prompt, and "No" there (5) is the user's answer, not a failure.
    fn run_exe(exe: &str, file: &Path) -> bool {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let Some(arg) = file_arg(file) else { return false };
        let (verb, exe, arg, dir) = (crate::w("open"), crate::w(exe), crate::w(&arg), crate::w(&file.parent().map_or(String::new(), |p| p.to_string_lossy().into_owned())));
        // SAFETY: NUL-terminated strings that live until the call returns.
        let code = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), exe.as_ptr(), arg.as_ptr(), dir.as_ptr(), SW_SHOWNORMAL) } as isize;
        code > 32 || code == 5
    }

    /// Runs the handler of `app` (found again by its name and program: the window's lists carry only text) on the file, as Explorer
    /// does for an entry of its "Open with" list.
    unsafe fn run_handler(app: &AppEntry, file: &Path) -> bool {
        let ext = ext_of(file);
        // SAFETY: COM calls on this thread's apartment.
        unsafe {
            let found = [ASSOC_FILTER_RECOMMENDED, ASSOC_FILTER_NONE].into_iter().find_map(|f| enum_handlers(&ext, f).into_iter().find(|(a, _)| a.name == app.name && a.exe.eq_ignore_ascii_case(&app.exe)).map(|(_, h)| h));
            let Some(handler) = found else { return false };
            let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(file.as_os_str()), None) else { return false };
            let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else { return false };
            handler.Invoke(&data).is_ok()
        }
    }

    /// `Do::OpenWith`: the file in the chosen app, this once.
    pub(crate) fn start_app(app: AppEntry, file: PathBuf) {
        later(move || {
            // SAFETY: on a thread that has its apartment (`later`).
            if !(if app.program { run_exe(&app.exe, &file) } else { unsafe { run_handler(&app, &file) } }) {
                say(&could_not_start(&app.name));
            }
        });
    }

    /// The program the user picks in Windows' file dialog; `None` when it was cancelled.
    unsafe fn pick_exe() -> Option<String> {
        // SAFETY: COM calls on this thread's apartment; the strings outlive the calls that read them.
        unsafe {
            let dialog = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let (name, spec) = (HSTRING::from(t!("Программы (*.exe)", "Programs (*.exe)", ja: "プログラム (*.exe)", pt: "Programas (*.exe)", zh: "程序 (*.exe)")), HSTRING::from("*.exe"));
            let _ = dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }]);
            let _ = dialog.SetTitle(&HSTRING::from(title()));
            dialog.Show(None).ok()?;
            Some(take(dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
        }
    }

    /// `Do::BrowseApp`: a program picked by hand gets the file. Only a program: the dialog's box takes any name typed into it.
    pub(crate) fn browse(file: PathBuf) {
        later(move || {
            // SAFETY: on a thread that has its apartment (`later`).
            let Some(exe) = (unsafe { pick_exe() }) else { return };
            let name = Path::new(&exe).file_name().map_or_else(|| exe.clone(), |n| n.to_string_lossy().into_owned());
            if !(Path::new(&exe).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && run_exe(&exe, &file)) {
                say(&could_not_start(&name));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fm::demo::Fake;
    use winrust_ui::frame::Req;

    fn app(name: &str, exe: &str) -> AppEntry {
        AppEntry { name: name.into(), exe: exe.into(), ..AppEntry::default() }
    }

    /// The window on the made-up machine with the board's lists, and that machine.
    fn window() -> (Chooser, Arc<Fake>) {
        let fake = Arc::new(Fake::default());
        let mut c = Chooser::new(fake.clone(), PathBuf::from(r"C:\Users\Alex\Documents\notes.txt"));
        c.start(7);
        c.got(AppsMsg { other: false, default: true, apps: vec![app("Notepad", ""), app("Visual Studio Code", r"C:\code.exe")] });
        c.got(AppsMsg { other: true, default: false, apps: vec![app("Microsoft Word", r"C:\word.exe"), app("Paint", ""), app("WordPad", r"C:\wordpad.exe")] });
        (c, fake)
    }

    fn calls(f: &Fake) -> Vec<String> {
        f.calls.lock().unwrap().clone()
    }

    fn closes(cx: &Cx) -> bool {
        cx.reqs.iter().any(|r| matches!(r, Req::Close))
    }

    fn names(c: &Chooser) -> Vec<String> {
        c.shown().0.iter().map(|a| a.name.clone()).collect()
    }

    #[test]
    fn the_window_asks_for_the_apps_and_enter_opens_the_file_in_the_picked_one_once() {
        let (mut c, fake) = window();
        assert_eq!(calls(&fake), [r#"Apps("C:\\Users\\Alex\\Documents\\notes.txt")"#], "the list is asked for when the window is there, and nothing else is");
        assert!(!c.loading && c.sel == 0);
        let mut cx = Cx::default();
        for (vk, at) in [(VK_DOWN, 1), (VK_DOWN, 2), (VK_UP, 1), (VK_NEXT, 4), (VK_DOWN, 4), (VK_HOME, 0), (VK_UP, 0), (VK_END, 4), (VK_PRIOR, 0), (VK_DOWN, 1)] {
            assert!(c.key(vk, Mods::default(), &mut cx));
            assert_eq!(c.sel, at, "after key {vk:#x}");
        }
        assert!(!closes(&cx) && calls(&fake).len() == 1, "moving about starts nothing");
        assert!(c.key(VK_RETURN, Mods::default(), &mut cx));
        assert!(closes(&cx));
        let said = calls(&fake);
        assert!(said.len() == 2 && said[1].starts_with("OpenWith") && said[1].contains("Visual Studio Code") && said[1].contains("notes.txt"), "{said:?}");
        // a second Enter, or a click that was on its way, starts nothing more
        c.key(VK_RETURN, Mods::default(), &mut cx);
        c.click(ID_ROW, Button::Left, 0.0, 0.0, &mut cx);
        c.click(ID_BROWSE, Button::Left, 0.0, 0.0, &mut cx);
        assert_eq!(calls(&fake).len(), 2);
    }

    #[test]
    fn the_search_is_a_part_of_the_name_in_any_case_and_what_it_leaves_is_what_enter_and_a_click_open() {
        let (mut c, fake) = window();
        let mut cx = Cx::default();
        c.key(VK_END, Mods::default(), &mut cx);
        c.text("WOR", &mut cx);
        assert_eq!(names(&c), ["Microsoft Word", "WordPad"]);
        assert_eq!(c.sel, 0, "a new search picks its first row");
        c.text("\r", &mut cx); // the character Enter types is no part of the search
        assert_eq!(c.q.text, "WOR");
        c.click(ID_ROW + 1, Button::Left, 0.0, 0.0, &mut cx);
        assert!(closes(&cx) && calls(&fake).last().unwrap().contains("WordPad"), "{:?}", calls(&fake));

        let (mut c, fake) = window();
        let mut cx = Cx::default();
        c.text("blender", &mut cx);
        assert!(names(&c).is_empty());
        c.key(VK_DOWN, Mods::default(), &mut cx);
        c.key(VK_RETURN, Mods::default(), &mut cx);
        assert!(!closes(&cx) && calls(&fake).len() == 1, "nothing is found: Enter opens nothing");
        c.click(ID_CLEAR, Button::Left, 0.0, 0.0, &mut cx);
        assert_eq!(names(&c).len(), 5);
        c.key(VK_ESCAPE, Mods::default(), &mut cx);
        assert!(closes(&cx) && calls(&fake).len() == 1, "Esc puts the window away and starts nothing");
    }

    #[test]
    fn browse_asks_for_a_program_once_and_the_window_goes_and_losing_the_focus_does_not_put_it_away() {
        let (mut c, fake) = window();
        let mut cx = Cx::default();
        c.click(ID_BROWSE, Button::Left, 0.0, 0.0, &mut cx);
        assert!(closes(&cx) && calls(&fake).last().unwrap().starts_with("BrowseApp"));
        c.key(VK_RETURN, Mods::default(), &mut cx);
        assert_eq!(calls(&fake).len(), 2, "the file dialog is up: no app is started behind it");

        let (mut c, fake) = window();
        let mut cx = Cx::default();
        c.activate(true, &mut cx);
        assert!(matches!(cx.reqs.as_slice(), [Req::Focus(ID_Q)]), "the search box has the keyboard from the start");
        c.activate(false, &mut cx);
        assert!(!closes(&cx) && calls(&fake).len() == 1, "the window whose menu it was gets the keyboard back: this one stays");
    }

    #[test]
    fn the_worker_brings_the_apps_of_the_type_first_and_the_window_shows_what_it_has() {
        let fake = Arc::new(Fake::default());
        let mut c = Chooser::new(fake, PathBuf::from(r"C:\a.txt"));
        assert!(c.loading && names(&c).is_empty());
        let mut cx = Cx::default();
        c.message(MSG_APPS, Box::into_raw(Box::new(AppsMsg { other: false, default: true, apps: vec![app("Notepad", "")] })) as usize, 0, &mut cx);
        assert!(c.loading && c.default && names(&c) == ["Notepad"]);
        c.message(MSG_APP_ICON, Box::into_raw(Box::new(IconMsg { key: "notepad".into(), w: 1, h: 1, px: vec![0xffff_ffff] })) as usize, 0, &mut cx);
        c.message(MSG_APPS, Box::into_raw(Box::new(AppsMsg { other: true, default: false, apps: vec![app("Paint", "")] })) as usize, 0, &mut cx);
        assert!(!c.loading && names(&c) == ["Notepad", "Paint"] && c.icons.contains_key("notepad"));
    }

    #[test]
    fn installers_are_no_apps_twins_come_once_and_the_file_is_quoted_or_not_started() {
        assert!(is_app_target("Paint", r"C:\Windows\System32\mspaint.exe"));
        assert!(is_app_target("Tool", r"C:\Tools\SetupTool.EXE"));
        for (name, target) in [("Uninstall Foo", r"C:\Foo\foo.exe"), ("Foo", r"C:\Foo\unins000.exe"), ("Foo", r"C:\Foo\Uninstall.exe"), ("Foo", r"C:\Windows\System32\msiexec.exe"), ("Foo", r"C:\Foo\setup.exe"), ("Foo", r"C:\Foo\install.exe"), ("Foo", r"C:\Foo\Installer.exe"), ("Foo help", r"C:\Foo\foo.chm"), ("Foo", r"C:\Foo\foo.bat"), ("Foo", "")] {
            assert!(!is_app_target(name, target), "{name} -> {target}");
        }
        let rec = [app("Notepad", r"C:\np.exe")];
        let got = unique(vec![app("Paint", r"C:\paint.exe"), app("notepad ", ""), app("Editor", r"C:\NP.EXE"), app("", r"C:\x.exe"), app("PAINT", r"C:\other.exe"), app("Painter", r"C:\Paint.exe"), app("Store app", ""), app("Other store app", "")], &rec);
        assert_eq!(got.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Paint", "Store app", "Other store app"], "by name and by program, against the list above too; two Store apps are not twins");
        assert_eq!(file_arg(Path::new(r"C:\My files\a b.txt")).as_deref(), Some(r#""C:\My files\a b.txt""#));
        for bad in [r#"C:\a" /s "b.txt"#, r"C:\dir\", ""] {
            assert_eq!(file_arg(Path::new(bad)), None, "{bad}");
        }
    }

    #[test]
    fn every_state_of_the_board_is_a_window_and_the_rows_stand_where_the_board_puts_them() {
        for s in STATES {
            assert!(demo(s).is_some(), "{s}");
        }
        assert!(demo("folder").is_none() && demo("open-with-failed").is_none(), "those are the file manager's");
        assert!(demo("open-with-loading").unwrap().loading);
        assert_eq!(names(&demo("open-with-search").unwrap()), ["Microsoft Word", "WordPad"]);
        assert!(names(&demo("open-with-none").unwrap()).is_empty());
        assert!(names(&demo("open-with-scrolled").unwrap())[14].starts_with("Typora"));
        // the padding of 2, a heading of 28, rows of 42; the second group starts after the first one's rows and its own heading
        assert_eq!((row_top(0, 4), row_top(3, 4), row_top(4, 4), row_top(0, 0), row_top(2, 0)), (30.0, 156.0, 226.0, 30.0, 114.0));
    }
}
