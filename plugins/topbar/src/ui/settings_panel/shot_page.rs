//! The Screenshots page of the bar's settings (the design board's `pg.shot`): the capture key, where a screenshot goes, the
//! file's name and format, and the upload to the user's own server. Its state, its layout, what a click does and its painting.
//! The settings themselves are `shot.txt` (`crate::shotcfg`); a renderer or a test gives the page a text to work on instead.
use super::*;
use crate::shotcfg::{self, Cfg, Format};

// ids from 1600 up: a range of the page's own (the panel's ids are listed, and checked for overlaps, in `tests.rs`)
pub(super) const KEY: i32 = 1600;
pub(super) const ALWAYS: i32 = 1601;
pub(super) const CLIP: i32 = 1602;
pub(super) const FILE_ON: i32 = 1603;
pub(super) const OPEN: i32 = 1604;
pub(super) const CHANGE: i32 = 1605;
pub(super) const NAME: i32 = 1606;
pub(super) const UPLOAD: i32 = 1607;
pub(super) const EDIT: i32 = 1608;
pub(super) const EDIT_LINK: i32 = 1609;
pub(super) const TOKEN: i32 = 1610; // + the place in `TOKENS`
pub(super) const FMT: i32 = 1620; // + the place in `Format::ALL`
pub(super) const QUALITY: i32 = 1630; // + the place in `shotcfg::QUALITIES`

/// Where the scrolled part starts (under Back and the head) and how much of it shows at most (`.advscroll`).
pub(super) const TOP: f32 = 96.0;
pub(super) const VIEW: f32 = 620.0;
/// Back and the head stay where they are.
pub(super) const FIXED: usize = 2;

const CAMERA: &str = "M8.5 6l1.5-2h4l1.5 2H19a1.5 1.5 0 0 1 1.5 1.5v10A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5v-10A1.5 1.5 0 0 1 5 6zM12 9.5a3.25 3.25 0 1 0 0 6.5 3.25 3.25 0 0 0 0-6.5z";
const FOLDER: &str = "M3.5 6.5h6l2 2h9v10h-17z";
const OPEN_OUT: &str = "M14 4h6v6M20 4l-8.5 8.5M18 14v5H5V6h5";
const WARN_SHIELD: &str = "M12 3l7.5 3v5.5c0 4.6-3.2 8.3-7.5 9.5-4.3-1.2-7.5-4.9-7.5-9.5V6zM12 8.5v4M12 15.5h.01";
const MONO: f32 = 11.5;

pub(super) const TOKENS: [&str; 7] = ["%Y", "%m", "%d", "%H", "%M", "%S", "%window"];

fn token_name(i: usize) -> &'static str {
    match i {
        0 => t!("год", "year", ja: "年", pt: "ano", zh: "年"),
        1 => t!("месяц", "month", ja: "月", pt: "mês", zh: "月"),
        2 => t!("день", "day", ja: "日", pt: "dia", zh: "日"),
        3 => t!("часы", "hour", ja: "時", pt: "hora", zh: "时"),
        4 => t!("минуты", "minute", ja: "分", pt: "minuto", zh: "分"),
        5 => t!("секунды", "second", ja: "秒", pt: "segundo", zh: "秒"),
        _ => t!("программа на переднем плане", "the app in front", ja: "前面のアプリ", pt: "o app em primeiro plano", zh: "前台应用"),
    }
}

pub(super) fn title() -> &'static str {
    t!("Снимки экрана", "Screenshots", ja: "スクリーンショット", pt: "Capturas de tela", zh: "屏幕截图")
}

/// What the key button shows.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Rec {
    Idle,
    /// Waiting for a key since (`None` until the next frame stamps it).
    Waiting(Option<u64>),
    /// The combination pressed may not be taken; back to waiting after 1.4 s.
    Bad(String, Option<u64>),
}

/// The page's state.
pub struct Shot {
    pub(super) cfg: Cfg,
    /// The settings as a text, when the page works on one instead of the file (the renderer, the tests).
    pub(super) mem: Option<String>,
    pub(super) rec: Rec,
    /// "Keep at least one" under the clipboard's switch (false) or the file's (true), since.
    pub(super) warn: Option<(bool, Option<u64>)>,
    /// The name field has the keyboard; `name` is what is in it (the file trims what it keeps).
    pub(super) focus: bool,
    name: String,
    pub(super) scroll: f32,
    /// How far the page can scroll.
    pub(super) over: f32,
    /// What the renderer and the tests say instead of asking the machine.
    capture: Option<bool>,
    webp: Option<bool>,
    sending: Option<bool>,
    read_at: u64,
}

impl Shot {
    pub(super) fn new() -> Self {
        // (a test never reads the user's file)
        let mem = cfg!(test).then(String::new);
        let cfg = if mem.is_some() { Cfg::default() } else { crate::shot::cfg() };
        Self { name: cfg.name.clone(), cfg, mem, rec: Rec::Idle, warn: None, focus: false, scroll: 0.0, over: 0.0, capture: None, webp: None, sending: None, read_at: 0 }
    }

    /// The page over `text` (what `shot.txt` would hold) on a machine that has these: nothing is read or written.
    pub(super) fn of(text: &str, capture: bool, webp: bool, sending: bool) -> Self {
        let cfg = shotcfg::parse(text);
        Self { name: cfg.name.clone(), cfg, mem: Some(text.to_string()), capture: Some(capture), webp: Some(webp), sending: Some(sending), ..Self::new() }
    }

    fn capture(&self) -> bool {
        self.capture.unwrap_or_else(|| style::CAPTURE_KEYS.get())
    }

    fn webp(&self) -> bool {
        self.webp.unwrap_or_else(crate::shot::webp_codec)
    }

    fn sending(&self) -> bool {
        self.sending.unwrap_or_else(crate::shot::sending)
    }

    /// The format files are written in: WebP only while the machine has a codec for it.
    fn format(&self) -> Format {
        if self.cfg.format == Format::Webp && !self.webp() { Format::Png } else { self.cfg.format }
    }

    fn set(&mut self, key: &str, value: &str) {
        match &mut self.mem {
            Some(text) => {
                *text = shotcfg::with_line(text, key, value);
                self.cfg = shotcfg::parse(text);
            }
            None => {
                crate::shot::set(key, value);
                self.cfg = crate::shot::cfg();
            }
        }
    }

    /// The file may have been edited (Notepad, a new folder): read again.
    pub(super) fn reload(&mut self) {
        if self.mem.is_none() {
            self.cfg = crate::shot::cfg();
        }
        if !self.focus {
            self.name = self.cfg.name.clone();
        }
    }

    /// The page goes away: the keyboard hook stops waiting for a key.
    pub(super) fn leave(&mut self) {
        if self.rec != Rec::Idle {
            crate::shot::record(false);
        }
        self.rec = Rec::Idle;
        self.focus = false;
        self.warn = None;
    }

    /// What the Shortcuts page says about the page: `PrtSc · PNG`, or that the keys are let go.
    pub(super) fn summary(&self) -> String {
        if !self.capture() {
            return t!("Выкл.", "Off", ja: "オフ", pt: "Desligado", zh: "关闭").to_string();
        }
        format!("{} \u{b7} {}", shotcfg::key_caps(self.cfg.key).join("+"), self.format().ext().to_uppercase())
    }

    /// A click on `id`; what the bar is asked to do for it.
    pub(super) fn press(&mut self, id: i32) -> Option<Act> {
        if id != NAME && !(TOKEN..TOKEN + 7).contains(&id) {
            self.focus = false;
        }
        let bit = |on: bool| if on { "1" } else { "0" };
        match id {
            KEY => {
                let on = self.rec == Rec::Idle;
                self.rec = if on { Rec::Waiting(None) } else { Rec::Idle };
                crate::shot::record(on);
            }
            ALWAYS => self.set("always", bit(!self.cfg.always)),
            CLIP | FILE_ON => {
                let file = id == FILE_ON;
                let (clip, save) = (self.cfg.clip ^ !file, self.cfg.file ^ file);
                if clip || save {
                    self.warn = None;
                    self.set(if file { "file" } else { "clipboard" }, bit(if file { save } else { clip }));
                } else {
                    self.warn = Some((file, None)); // a screenshot has to go somewhere
                }
            }
            OPEN => return Some(Act::ShotOpenFolder),
            CHANGE => return Some(Act::ShotFolder),
            NAME => self.focus = true,
            i if (TOKEN..TOKEN + 7).contains(&i) => {
                self.name = with_token(&self.name, TOKENS[(i - TOKEN) as usize]);
                self.set("name", &self.name.clone());
            }
            i if (FMT..FMT + 3).contains(&i) => {
                let f = Format::ALL[(i - FMT) as usize];
                if f != Format::Webp || self.webp() {
                    self.set("format", f.ext());
                }
            }
            i if (QUALITY..QUALITY + 6).contains(&i) => self.set("quality", &shotcfg::QUALITIES[(i - QUALITY) as usize].to_string()),
            UPLOAD => self.set("upload", bit(!self.cfg.upload)),
            EDIT | EDIT_LINK => return Some(Act::ShotEdit),
            _ => {}
        }
        None
    }

    /// A character for the name field (backspace, Ctrl+Backspace, a letter).
    pub(super) fn typed(&mut self, ch: char) {
        match ch {
            '\u{8}' => _ = self.name.pop(),
            '\u{7f}' => {
                let end = self.name.trim_end().len();
                self.name.truncate(self.name[..end].rfind(' ').map_or(0, |i| i + 1));
            }
            ch if !ch.is_control() && self.name.chars().count() < 150 => self.name.push(ch),
            _ => return,
        }
        self.set("name", &self.name.clone());
    }

    /// Once a frame: the key the hook caught, and what has been shown long enough.
    pub(super) fn tick(&mut self, now: u64) {
        if let Some((_, at)) = &mut self.warn
            && now.saturating_sub(*at.get_or_insert(now)) >= 1600
        {
            self.warn = None;
        }
        match &mut self.rec {
            Rec::Idle => return,
            Rec::Waiting(at) => {
                if now.saturating_sub(*at.get_or_insert(now)) >= crate::shot::RECORD_MS {
                    self.rec = Rec::Idle; // the hook has stopped waiting too
                }
            }
            Rec::Bad(_, at) => {
                if now.saturating_sub(*at.get_or_insert(now)) >= 1400 {
                    self.rec = Rec::Waiting(Some(now));
                    crate::shot::record(true);
                }
            }
        }
        if self.mem.is_some() {
            return; // (a picture of a state: no key comes)
        }
        match crate::shot::recorded() {
            None => {}
            Some(None) => self.leave(),
            Some(Some(key)) => self.caught(key, now),
        }
    }

    /// A key with its modifiers was pressed while the button waited.
    pub(super) fn caught(&mut self, key: u32, now: u64) {
        if shotcfg::hotkey_allowed(key) {
            self.set("key", &format!("{key:x}"));
            self.rec = Rec::Idle;
            crate::shot::record(false);
        } else {
            self.rec = Rec::Bad(shotcfg::key_caps(key).join("+"), Some(now));
            crate::shot::record(true);
        }
    }

    /// The file may have been edited meanwhile (the address is typed in Notepad): read again, once a second at most.
    pub(super) fn refresh(&mut self, now: u64) {
        if self.mem.is_none() && now.saturating_sub(self.read_at) >= 1000 {
            self.read_at = now;
            self.reload();
        }
    }

    /// For the renderer: the key button waiting, or refusing `Shift+A`; the warning under a switch.
    pub(super) fn showing(mut self, rec: &str, warn: Option<bool>) -> Self {
        self.rec = match rec {
            "rec" => Rec::Waiting(Some(0)),
            "bad" => Rec::Bad("Shift+A".into(), Some(0)),
            _ => Rec::Idle,
        };
        self.warn = warn.map(|file| (file, Some(0)));
        self
    }

    pub(super) fn pulse(&self) -> u32 {
        if self.focus {
            106
        } else if self.rec != Rec::Idle || self.warn.is_some() || self.sending() {
            100
        } else {
            0
        }
    }

    pub(super) fn tip(id: i32) -> Option<String> {
        match id {
            OPEN => Some(t!("Открыть в Проводнике", "Open in Explorer", ja: "エクスプローラーで開く", pt: "Abrir no Explorer", zh: "在资源管理器中打开").to_string()),
            i if (TOKEN..TOKEN + 7).contains(&i) => Some(token_name((i - TOKEN) as usize).to_string()),
            _ => None,
        }
    }
}

/// The template with a token added: after a space when it needs one, and an empty field starts from "Screenshot".
pub(super) fn with_token(name: &str, token: &str) -> String {
    let mut s = if name.trim().is_empty() { "Screenshot ".to_string() } else { name.to_string() };
    if !s.ends_with(' ') {
        s.push(' ');
    }
    s.push_str(token);
    s.chars().take(150).collect()
}

/// A long path with its middle left out: the first 16 characters and the last 20.
pub(super) fn short_path(p: &str) -> String {
    let n = p.chars().count();
    if n <= 38 {
        return p.to_string();
    }
    format!("{}\u{2026}{}", p.chars().take(16).collect::<String>(), p.chars().skip(n - 20).collect::<String>())
}

/// What the page is drawn from.
#[derive(Clone)]
pub(super) enum S {
    /// Back, with the name of the page it leads to.
    Back(String),
    Sw { label: Vec<String>, sub: Vec<String>, on: bool, dim: bool, bad: bool, spin: bool },
    /// The capture key: its row and the button (`rec`: 0 the keys, 1 waiting, 2 not allowed).
    Key { label: String, sub: String, caps: Vec<String>, wait: String, rec: u8, dim: bool, btn: Rect },
    Note { lines: Vec<String>, bad: bool },
    Folder { label: String, path: String, set: bool, change: String, dim: bool, open: Rect, btn: Rect },
    Label { s: String, dim: bool },
    Input { text: String, focus: bool, dim: bool },
    Token { s: &'static str, dim: bool },
    Example { label: String, name: String, dim: bool },
    Seg { labels: Vec<String>, cur: usize, base: i32, off: Option<usize> },
    /// The privacy box of the upload (`warm`: an address is set, so the picture does leave the machine).
    Box { lines: Vec<String>, link: String, warm: bool },
}

const LINE: f32 = 17.55;
const SUB: f32 = 16.2;

pub(super) fn group(b: &mut B, y: f32, first: bool, title: &str) -> (usize, f32) {
    let top = if first { 4.0 } else { 16.0 };
    b.text(Rect::new(PAD + 12.0, y + top, CW - 24.0, 15.0), title, LABEL, Tone::Dim);
    let y = y + top + 15.0 + 7.0;
    b.put(0, Rect::new(PAD, y, CW, 0.0), K::Grp);
    (b.items.len() - 1, y + 4.0)
}

pub(super) fn close(b: &mut B, card: usize, ry: f32) -> f32 {
    b.items[card].r.h = ry + 2.0 - b.items[card].r.y;
    ry + 2.0
}

struct Sw<'a> {
    id: i32,
    label: &'a str,
    sub: &'a str,
    on: bool,
    dim: bool,
    bad: bool,
    spin: bool,
}

/// A switch row at `y`; returns its height.
fn switch_row(b: &mut B, m: Measure<'_>, y: f32, s: Sw<'_>) -> f32 {
    let (x, w) = (PAD + 4.0, CW - 8.0);
    let tw = w - 20.0 - 12.0 - 36.0;
    let label = wrap(m, s.label, BODY, tw);
    let sub = if s.sub.is_empty() { vec![] } else { wrap(m, s.sub, SMALL, tw - if s.spin { 16.0 } else { 0.0 }) };
    let h = (14.0 + LINE * label.len() as f32 + if sub.is_empty() { 0.0 } else { 2.0 + SUB * sub.len() as f32 }).max(44.0);
    b.put(if s.dim { 0 } else { s.id }, Rect::new(x, y, w, h), K::Shot(S::Sw { label, sub, on: s.on, dim: s.dim, bad: s.bad, spin: s.spin }));
    h
}

/// Lays the page out from its natural top; the panel scrolls what is under the head. Returns the height of all of it.
pub(super) fn page(p: &SettingsPanel, b: &mut B, m: Measure<'_>) -> f32 {
    let st = &p.shot;
    let c = &st.cfg;
    let (x, w) = (PAD + 4.0, CW - 8.0);
    let back = t!("Горячие клавиши", "Keyboard shortcuts", ja: "ショートカット キー", pt: "Atalhos de teclado", zh: "键盘快捷键");
    b.put(BACK, Rect::new(PAD, PAD, 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0, 36.0), K::Shot(S::Back(back.to_string())));
    b.put(0, Rect::new(PAD, 44.0, CW, 52.0), K::PageHead { icon: CAMERA, title: title(), sub: t!("Клавиша, папка, формат и загрузка", "Hotkey, folder, format and upload", ja: "キー、フォルダー、形式、アップロード", pt: "Tecla, pasta, formato e upload", zh: "快捷键、文件夹、格式和上传") });

    // ---- the key
    let capture = st.capture();
    let (card, mut y) = group(b, TOP, true, t!("Клавиша", "Hotkey", ja: "キー", pt: "Tecla", zh: "快捷键"));
    y += 2.0 + switch_row(b, m, y, Sw {
        id: CAPTURE_KEYS,
        label: t!("Перехватывать клавиши снимка и Win+Shift+S", "Take the screenshot keys and Win+Shift+S", ja: "スクリーンショット キーと Win+Shift+S を使う", pt: "Assumir as teclas de captura e Win+Shift+S", zh: "接管截图键和 Win+Shift+S"),
        sub: if capture {
            t!("PrtSc и Win+Shift+S — наши", "PrtSc and Win+Shift+S are ours", ja: "PrtSc と Win+Shift+S を使用中", pt: "PrtSc e Win+Shift+S são nossos", zh: "PrtSc 和 Win+Shift+S 由我们处理")
        } else {
            t!("Выключено: клавиши достаются Windows и другим программам", "Off: the keys go to Windows and other capture tools", ja: "オフ: キーは Windows などへ", pt: "Desligado: as teclas vão para o Windows", zh: "关闭：按键交给 Windows")
        },
        on: capture,
        dim: false,
        bad: false,
        spin: false,
    });
    let wait = t!("Нажмите клавиши… Esc — отмена", "Press the keys… Esc cancels", ja: "キーを押してください… Esc でキャンセル", pt: "Pressione as teclas… Esc cancela", zh: "请按键… Esc 取消");
    let caps = shotcfg::key_caps(c.key);
    let rec = match st.rec {
        Rec::Idle => 0,
        Rec::Waiting(_) => 1,
        Rec::Bad(..) => 2,
    };
    let inside = if rec == 0 { caps.iter().map(|k| m(k, KBD) + 12.0).sum::<f32>() + 3.0 * (caps.len() as f32 - 1.0) } else { 7.0 + 7.0 + m(wait, SMALL) };
    let bw = (inside + 16.0).ceil().max(124.0);
    let btn = Rect::new(x + w - 10.0 - bw, y + 5.0, bw, 34.0);
    b.put(0, Rect::new(x, y, w, 44.0), K::Shot(S::Key {
        label: t!("Клавиша снимка", "Screenshot key", ja: "スクリーンショット キー", pt: "Tecla de captura", zh: "截图键").to_string(),
        sub: t!("С Alt — только активное окно", "With Alt, only the active window", ja: "Alt を押すとアクティブ ウィンドウのみ", pt: "Com Alt, só a janela ativa", zh: "按住 Alt 仅截取活动窗口").to_string(),
        caps,
        wait: wait.to_string(),
        rec,
        dim: !capture,
        btn,
    }));
    if capture {
        b.put(KEY, btn, K::Hit);
    }
    y += 44.0 + 2.0;
    let mut note = |b: &mut B, y: f32, s: &str, bad: bool| {
        let lines = wrap(&mut *m, s, SMALL, w - 20.0);
        let h = 16.8 * lines.len() as f32 + 8.0;
        b.put(0, Rect::new(x, y, w, h), K::Shot(S::Note { lines, bad }));
        h + 2.0
    };
    if let Rec::Bad(combo, _) = &st.rec {
        let s = tf!("Так нельзя: {}. Нужна PrtSc, Pause, ScrollLock, F1–F24 или Ctrl, Alt, Win", "Not allowed: {}. Use PrtSc, Pause, ScrollLock, F1–F24, or hold Ctrl, Alt or Win", ja: "使用できません: {}", pt: "Não permitido: {}", zh: "不允许：{}", combo);
        y += note(b, y, &s, true);
    }
    if rec != 0 {
        y += note(b, y, t!("Без модификатора подойдут PrtSc, Pause, ScrollLock и F1–F24. С Ctrl, Alt или Win — любая клавиша.", "Without a modifier: PrtSc, Pause, ScrollLock or F1–F24. With Ctrl, Alt or Win: any key.", ja: "修飾キーなし: PrtSc、Pause、ScrollLock、F1–F24", pt: "Sem modificador: PrtSc, Pause, ScrollLock ou F1–F24", zh: "无修饰键：PrtSc、Pause、ScrollLock 或 F1–F24"), false);
    }
    y += 2.0 + switch_row(b, m, y, Sw { id: ALWAYS, label: t!("PrtSc и при запущенном Проводнике", "PrtSc under Explorer too", ja: "エクスプローラー実行中も PrtSc", pt: "PrtSc também com o Explorer", zh: "资源管理器运行时也使用 PrtSc"), sub: "", on: c.always, dim: !capture, bad: false, spin: false });
    y += 2.0 + switch_row(b, m, y, Sw {
        id: BEHAVIOR + 7,
        label: t!("Клавиша снимка выбирает область", "The key captures a region", ja: "キーで範囲を選択", pt: "A tecla captura uma região", zh: "按键截取区域"),
        sub: t!("Кнопка камеры на острове — тоже", "The camera button on the island too", ja: "アイランドのボタンも", pt: "O botão da ilha também", zh: "灵动岛上的按钮也一样"),
        on: style::PRTSC_REGION.get(),
        dim: !capture,
        bad: false,
        spin: false,
    });
    let y = close(b, card, y);

    // ---- where it goes
    let (card, mut y) = group(b, y, false, t!("Куда сохранять", "Where it goes", ja: "保存先", pt: "Para onde vai", zh: "保存位置"));
    let keep = t!("Должно остаться хотя бы одно", "Keep at least one", ja: "少なくとも 1 つは残してください", pt: "Mantenha pelo menos um", zh: "至少保留一项");
    let warn = |file: bool| st.warn.is_some_and(|(f, _)| f == file);
    y += 2.0 + switch_row(b, m, y, Sw { id: CLIP, label: t!("В буфер обмена", "To the clipboard", ja: "クリップボードへ", pt: "Para a área de transferência", zh: "到剪贴板"), sub: if warn(false) { keep } else { "" }, on: c.clip, dim: false, bad: true, spin: false });
    y += 2.0 + switch_row(b, m, y, Sw { id: FILE_ON, label: t!("В файл", "To a file", ja: "ファイルへ", pt: "Para um arquivo", zh: "到文件"), sub: if warn(true) { keep } else { "" }, on: c.file, dim: false, bad: true, spin: false });
    let dim = !c.file;
    let change = t!("Изменить…", "Change…", ja: "変更…", pt: "Alterar…", zh: "更改…");
    let cw = (m(change, LABEL) + 20.0).ceil();
    let cbtn = Rect::new(x + w - 10.0 - cw, y + 8.0, cw, 28.0);
    let open = Rect::new(cbtn.x - 12.0 - 28.0, y + 8.0, 28.0, 28.0);
    let set = !c.folder.trim().is_empty();
    b.put(0, Rect::new(x, y, w, 44.0), K::Shot(S::Folder {
        label: t!("Папка", "Folder", ja: "フォルダー", pt: "Pasta", zh: "文件夹").to_string(),
        path: if set { short_path(c.folder.trim()) } else { t!("Изображения \u{203a} Снимки экрана", "Pictures \u{203a} Screenshots", ja: "ピクチャ \u{203a} スクリーンショット", pt: "Imagens \u{203a} Capturas", zh: "图片 \u{203a} 屏幕截图").to_string() },
        set,
        change: change.to_string(),
        dim,
        open,
        btn: cbtn,
    }));
    if !dim {
        b.put(OPEN, open, K::Hit);
        b.put(CHANGE, cbtn, K::Hit);
    }
    y += 44.0 + 2.0;
    // the name (`.ssname`): padding 6 10 10, 8 between its four lines
    let (nx, nw) = (x + 10.0, w - 20.0);
    y += 6.0;
    b.put(0, Rect::new(nx, y, nw, SUB), K::Shot(S::Label { s: t!("Шаблон имени", "Name template", ja: "名前のテンプレート", pt: "Modelo de nome", zh: "名称模板").to_string(), dim }));
    y += SUB + 8.0;
    b.put(if dim { 0 } else { NAME }, Rect::new(nx, y, nw, 36.0), K::Shot(S::Input { text: st.name.clone(), focus: st.focus && !dim, dim }));
    y += 36.0 + 8.0;
    let mut tx = nx;
    for (i, tok) in TOKENS.iter().enumerate() {
        let tw = (tok.len() as f32 * MONO * 0.6 + 16.0).ceil();
        if tx + tw > nx + nw {
            tx = nx;
            y += 24.0 + 4.0;
        }
        b.put(if dim { 0 } else { TOKEN + i as i32 }, Rect::new(tx, y, tw, 24.0), K::Shot(S::Token { s: tok, dim }));
        tx += tw + 4.0;
    }
    y += 24.0 + 8.0;
    let example = format!("{}.{}", shotcfg::file_name(&st.name, [2026, 12, 20, 14, 5, 33], "Explorer"), st.format().ext());
    b.put(0, Rect::new(nx, y, nw, SUB), K::Shot(S::Example { label: t!("Пример:", "Example:", ja: "例:", pt: "Exemplo:", zh: "示例：").to_string(), name: example, dim }));
    y += SUB + 10.0;
    let y = close(b, card, y);

    // ---- the format
    let (card, mut y) = group(b, y, false, t!("Формат", "Format", ja: "形式", pt: "Formato", zh: "格式"));
    let webp = st.webp();
    b.text(Rect::new(x + 10.0, y + 9.0, w - 20.0, 16.0), t!("Формат файла", "File format", ja: "ファイル形式", pt: "Formato do arquivo", zh: "文件格式"), BODY, Tone::Ink);
    let seg = Rect::new(x + 7.0, y + 32.0, w - 14.0, 34.0);
    let cur = Format::ALL.iter().position(|&f| f == st.format()).unwrap_or(0);
    b.put(0, seg, K::Shot(S::Seg { labels: Format::ALL.iter().map(|f| f.ext().to_uppercase()).collect(), cur, base: FMT, off: (!webp).then_some(2) }));
    for k in 0..if webp { 3 } else { 2 } {
        b.put(FMT + k, Rect::new(seg.x + 3.0 + k as f32 * (seg.w - 6.0) / 3.0, seg.y + 3.0, (seg.w - 6.0) / 3.0, 28.0), K::Hit);
    }
    y += 73.0;
    if !webp {
        b.text(Rect::new(x + 10.0, y, w - 20.0, SUB), t!("WebP недоступен: в системе нет кодека", "WebP is not available: no codec on this PC", ja: "WebP は利用できません", pt: "WebP indisponível: sem codec", zh: "WebP 不可用：没有编解码器"), SMALL, Tone::Dim);
        y += SUB + 7.0;
    }
    y += 2.0;
    if st.format() == Format::Jpg {
        b.text(Rect::new(x + 10.0, y + 5.0, 200.0, 16.0), t!("Качество JPG", "JPG quality", ja: "JPG 品質", pt: "Qualidade JPG", zh: "JPG 质量"), BODY, Tone::Ink);
        let hint = match c.quality {
            95.. => t!("крупнее файл", "larger file", ja: "ファイル大", pt: "arquivo maior", zh: "文件更大"),
            ..=75 => t!("заметно мыльнее", "visibly softer", ja: "画質低下", pt: "mais suave", zh: "更模糊"),
            _ => t!("по умолчанию 90", "default is 90", ja: "既定 90", pt: "padrão 90", zh: "默认 90"),
        };
        b.put(0, Rect::new(x + 150.0, y + 6.0, w - 160.0, SUB), K::Text { s: hint.to_string(), font: SMALL, ink: Tone::Dim, align: Align::End });
        let cur = shotcfg::QUALITIES.iter().position(|&q| q == c.quality).unwrap_or(3);
        SettingsPanel::seg(b, QUALITY, Rect::new(x + 7.0, y + 30.0, w - 14.0, 34.0), shotcfg::QUALITIES.iter().map(ToString::to_string).collect(), cur);
        y += 71.0 + 2.0;
    }
    let y = close(b, card, y);

    // ---- the upload
    let (card, mut y) = group(b, y, false, t!("Загрузка на сервер", "Upload", ja: "アップロード", pt: "Upload", zh: "上传"));
    let host = shotcfg::host(&c.url);
    let sending = st.sending();
    y += 2.0 + switch_row(b, m, y, Sw {
        id: UPLOAD,
        label: t!("Загружать каждый снимок", "Upload every screenshot", ja: "すべてアップロード", pt: "Enviar cada captura", zh: "上传每张截图"),
        sub: if sending {
            t!("Отправка…", "Sending…", ja: "送信中…", pt: "Enviando…", zh: "正在发送…")
        } else if host.is_empty() {
            t!("Адрес не задан (в текстовом файле)", "No address yet (in the text file)", ja: "アドレス未設定", pt: "Sem endereço (no arquivo)", zh: "尚未设置地址")
        } else {
            host
        },
        on: c.upload,
        dim: false,
        bad: false,
        spin: sending,
    });
    if c.upload {
        let text = if host.is_empty() {
            t!("Адрес не задан. Откройте текстовый файл и укажите URL, иначе загрузка не работает.", "No address yet. Open the text file and set the URL, or uploads do nothing.", ja: "アドレスが未設定です。", pt: "Sem endereço. Abra o arquivo e defina a URL.", zh: "尚未设置地址。").to_string()
        } else {
            tf!("Снимок будет отправлен на {}. Всё, что видно на экране, попадёт на сторонний сервер. Не включайте на общих компьютерах.", "The screenshot will be sent to {}. Everything on your screen goes to a third-party server. Do not turn this on on shared PCs.", ja: "{} に送信されます。", pt: "A captura será enviada para {}.", zh: "截图将发送到 {}。", host)
        };
        let link = t!("Настроить адрес и поля…", "Set the address and fields…", ja: "アドレスとフィールドを設定…", pt: "Definir endereço e campos…", zh: "设置地址和字段…");
        let lines = wrap(m, &text, SMALL, w - 8.0 - 24.0 - 26.0);
        let h = 20.0 + 17.4 * lines.len() as f32 + 6.0 + 17.4;
        let r = Rect::new(x + 4.0, y + 2.0, w - 8.0, h);
        b.put(EDIT_LINK, Rect::new(r.x + 38.0, r.y + r.h - 10.0 - 17.4, m(link, LABEL).ceil(), 17.4), K::Hit);
        b.put(0, r, K::Shot(S::Box { lines, link: link.to_string(), warm: !host.is_empty() }));
        y += 2.0 + h + 6.0 + 2.0;
    }
    let method = if c.method.is_empty() { "POST" } else { &c.method };
    let val = if host.is_empty() { t!("не задан", "not set", ja: "未設定", pt: "não definido", zh: "未设置").to_string() } else { format!("{method} \u{b7} {host}") };
    b.put(EDIT, Rect::new(x, y, w, 44.0), K::Row(Row { sub: "shot.txt", ..Row::new(FILE, t!("Сервер и поля", "Server and fields", ja: "サーバーとフィールド", pt: "Servidor e campos", zh: "服务器和字段")).val(Val::Text(val)) }));
    y += 44.0 + 2.0;
    close(b, card, y) + 2.0 + PAD
}

fn key_cap(c: &mut Canvas<'_>, key: Rect, k: &str) {
    c.fill(key, 6.0, Rgba::white(0.07));
    c.clipped(Rect::new(key.x, key.y + 21.0, key.w, 1.0), |c| c.fill(key, 6.0, Rgba::white(0.12)));
    c.ring(key, 6.0, 1.0, Rgba::white(0.07));
    c.text(k, key, KBD, SOFT, Align::Center);
}

pub(super) fn draw(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, s: &S, d: &Dc<'_>) {
    let r = it.r;
    let op = |dim: bool| if dim { 0.45 } else { 1.0 };
    match s {
        S::Back(label) => {
            let hot = f.hover(it.id, 140, SPRING);
            c.fill(r, 10.0, Rgba::white(0.09 * hot));
            c.icon(BACK_ARROW, (r.x + 14.0, r.cy()), 16.0, 2.2, SOFT, 0.0);
            c.text(label, Rect::new(r.x + 30.0, r.y, r.w, r.h), BODY, SOFT, Align::Start);
        }
        S::Sw { label, sub, on, dim, bad, spin } => {
            let hot = if *dim { 0.0 } else { f.hover(it.id, 140, SPRING) };
            let key = if it.id == 0 { r.y as i32 + 5000 } else { it.id }; // a greyed switch has no id of its own to glide under
            c.faded(op(*dim), |c| {
                c.fill(r, 11.0, Rgba::white(0.09 * hot));
                let h = LINE * label.len() as f32 + if sub.is_empty() { 0.0 } else { 2.0 + SUB * sub.len() as f32 };
                let mut y = r.cy() - h / 2.0;
                for l in label {
                    c.text(l, Rect::new(r.x + 10.0, y, r.w - 68.0, LINE), BODY, INK, Align::Start);
                    y += LINE;
                }
                y += 2.0;
                let dx = if *spin { 16.0 } else { 0.0 };
                if *spin {
                    c.icon(SPIN_ARC, (r.x + 15.0, y + SUB / 2.0), 10.0, 1.5, DIM, (d.now % 700) as f32 / 700.0 * 360.0);
                }
                for l in sub {
                    c.text(l, Rect::new(r.x + 10.0 + dx, y, r.w - 68.0 - dx, SUB), SMALL, if *bad { BAD } else { DIM }, Align::Start);
                    y += SUB;
                }
                switch(c, f, key, (r.x + r.w - 10.0 - 36.0, r.cy() - 10.0), *on, d.accent);
            });
        }
        S::Key { label, sub, caps, wait, rec, dim, btn } => {
            let hot = if *dim { 0.0 } else { f.hover(KEY, 150, EASE) };
            c.faded(op(*dim), |c| {
                let tw = btn.x - 12.0 - r.x - 10.0;
                c.text_fit(label, Rect::new(r.x + 10.0, r.cy() - 17.0, tw, LINE), BODY, INK, Align::Start);
                c.text_fit(sub, Rect::new(r.x + 10.0, r.cy() + 1.5, tw, SUB), SMALL, DIM, Align::Start);
                match rec {
                    0 => {
                        c.fill(*btn, 9.0, Rgba::white(0.07).mix(Rgba::white(0.11), hot));
                        c.ring(*btn, 9.0, 1.0, Rgba::white(0.08));
                    }
                    1 => {
                        c.fill(*btn, 9.0, d.accent.fade(0.1));
                        c.ring(*btn, 9.0, 1.5, d.accent);
                    }
                    _ => {
                        c.fill(*btn, 9.0, Rgba::css(229, 72, 77, 0.1));
                        c.ring(*btn, 9.0, 1.5, BAD);
                    }
                }
                if *rec == 0 {
                    let ws: Vec<f32> = caps.iter().map(|k| c.measure(k, KBD) + 12.0).collect();
                    let mut x = btn.cx() - (ws.iter().sum::<f32>() + 3.0 * (ws.len() as f32 - 1.0)) / 2.0;
                    for (k, kw) in caps.iter().zip(ws) {
                        key_cap(c, Rect::new(x, btn.cy() - 11.0, kw, 22.0), k);
                        x += kw + 3.0;
                    }
                } else {
                    let tw = c.measure(wait, SMALL);
                    let x = btn.cx() - (tw + 14.0) / 2.0;
                    c.circle(x + 3.5, btn.cy(), 3.5, BAD);
                    c.text(wait, Rect::new(x + 14.0, btn.y, tw + 2.0, btn.h), SMALL, INK, Align::Start);
                }
            });
        }
        S::Note { lines, bad } => {
            for (k, l) in lines.iter().enumerate() {
                c.text(l, Rect::new(r.x + 10.0, r.y + 16.8 * k as f32, r.w - 20.0, 16.8), SMALL, if *bad { BAD } else { DIM }, Align::Start);
            }
        }
        S::Folder { label, path, set, change, dim, open, btn } => {
            let (ho, hc) = if *dim { (0.0, 0.0) } else { (f.hover(OPEN, 140, EASE), f.hover(CHANGE, 140, EASE)) };
            c.faded(op(*dim), |c| {
                c.icon(FOLDER, (r.x + 19.0, r.cy()), 18.0, 1.8, SOFT, 0.0);
                let tw = open.x - 12.0 - r.x - 40.0;
                c.text(label, Rect::new(r.x + 40.0, r.cy() - 17.0, tw, LINE), BODY, INK, Align::Start);
                c.text_fit(path, Rect::new(r.x + 40.0, r.cy() + 1.5, tw, SUB), SMALL, if *set { SOFT } else { DIM }, Align::Start);
                c.fill(*open, 7.0, Rgba::white(0.1 * ho));
                c.icon(OPEN_OUT, (open.cx(), open.cy()), 15.0, 1.9, SOFT, 0.0);
                c.fill(*btn, 7.0, Rgba::white(0.1).mix(Rgba::white(0.16), hc));
                c.text(change, *btn, LABEL, INK, Align::Center);
            });
        }
        S::Label { s, dim } => c.faded(op(*dim), |c| c.text(s, r, SMALL, SOFT, Align::Start)),
        S::Input { text, focus, dim } => c.faded(op(*dim), |c| {
            c.fill(r, 9.0, Rgba::white(0.07));
            if *focus {
                c.ring(r, 9.0, 1.5, d.accent);
            } else {
                c.ring(r, 9.0, 1.0, Rgba::white(0.08));
            }
            let tx = Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h);
            if text.is_empty() && !*focus {
                c.text(shotcfg::DEFAULT_NAME, tx, BODY, look::T4, Align::Start);
                return;
            }
            // what does not fit leaves through the left edge, so the end being typed stays in view
            let w = c.measure(text, BODY);
            let shown = Rect::new(tx.x - (w - tx.w + 2.0).max(0.0), tx.y, w.max(tx.w), tx.h);
            c.clipped(tx, |c| c.text(text, shown, BODY, INK, Align::Start));
            if *focus && (d.now / 530).is_multiple_of(2) {
                c.fill(Rect::new(tx.x + w.min(tx.w - 2.0) + 1.0, r.cy() - 8.0, 1.0, 16.0), 0.0, INK);
            }
        }),
        S::Token { s, dim } => {
            let hot = if *dim { 0.0 } else { f.hover(it.id, 140, EASE) };
            c.faded(op(*dim), |c| {
                c.fill(r, 6.0, Rgba::white(0.07).mix(Rgba::white(0.13), hot));
                let cell = c.mono_cell(MONO, 24.0);
                c.mono_text(s, r.cx() - cell.0 * s.len() as f32 / 2.0, r.y + (24.0 - cell.1) / 2.0, cell, MONO, false, false, SOFT.mix(INK, hot));
            });
        }
        S::Example { label, name, dim } => c.faded(op(*dim), |c| {
            let lw = c.measure(label, SMALL) + 4.0;
            c.text(label, r, SMALL, DIM, Align::Start);
            c.text_fit(name, Rect::new(r.x + lw, r.y, r.w - lw, r.h), SMALL, INK, Align::Start);
        }),
        S::Seg { labels, cur, base, off } => {
            look::seg_track(c, r, 10.0);
            let w = (r.w - 6.0) / labels.len() as f32;
            let pos = f.tween(*base, 7, *cur as f32, 320, SNAP);
            look::seg_thumb(c, Rect::new(r.x + 3.0 + pos * w, r.y + 3.0, w, 28.0), 7.0);
            for (k, l) in labels.iter().enumerate() {
                let id = base + k as i32;
                let gone = *off == Some(k);
                let sel = f.tween(id, 8, f32::from(k == *cur), 200, EASE);
                let hot = if gone { 0.0 } else { f.hover(id, 200, EASE) };
                c.faded(if gone { 0.35 } else { 1.0 }, |c| c.text(l, Rect::new(r.x + 3.0 + k as f32 * w, r.y + 3.0, w, 28.0), LABEL, DIM.mix(INK, sel.max(hot)), Align::Center));
            }
        }
        S::Box { lines, link, warm } => {
            let (bg, line, icon) = if *warm { (Rgba::css(255, 166, 72, 0.08), Rgba::css(255, 166, 72, 0.22), Rgba::pair(0xffb366, 0xb3640f)) } else { (Rgba::white(0.05), Rgba::white(0.09), SOFT) };
            c.fill(r, 10.0, bg);
            c.ring(r, 10.0, 1.0, line);
            c.icon(WARN_SHIELD, (r.x + 12.0 + 8.0, r.y + 10.0 + 1.0 + 8.0), 16.0, 1.9, icon, 0.0);
            let x = r.x + 38.0;
            for (k, l) in lines.iter().enumerate() {
                c.text(l, Rect::new(x, r.y + 10.0 + 17.4 * k as f32, r.w - 50.0, 17.4), SMALL, INK, Align::Start);
            }
            let y = r.y + r.h - 10.0 - 17.4;
            let hot = f.hover(EDIT_LINK, 120, EASE);
            let col = d.accent.accent_text();
            c.text(link, Rect::new(x, y, r.w - 50.0, 17.4), LABEL, col, Align::Start);
            let lw = c.measure(link, LABEL);
            c.fill(Rect::new(x, y + 16.0, lw, 1.0), 0.0, col.fade(hot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_of(text: &str) -> Shot {
        Shot::of(text, true, true, false)
    }

    #[test]
    fn a_screenshot_always_goes_somewhere() {
        let mut s = page_of("");
        assert!(s.cfg.clip && s.cfg.file);
        s.press(CLIP);
        assert!(!s.cfg.clip && s.cfg.file && s.warn.is_none());
        // the last one stays on, and its row says why
        s.press(FILE_ON);
        assert!(s.cfg.file, "refused");
        assert_eq!(s.warn, Some((true, None)));
        s.tick(0);
        s.tick(1599);
        assert!(s.warn.is_some());
        s.tick(1600);
        assert!(s.warn.is_none(), "the warning goes after 1.6 s");
        s.press(CLIP);
        s.press(FILE_ON);
        assert!(s.cfg.clip && !s.cfg.file);
        s.press(CLIP);
        assert!(s.cfg.clip && s.warn == Some((false, None)));
    }

    #[test]
    fn the_key_button_takes_only_keys_that_do_not_type() {
        let mut s = page_of("");
        assert_eq!(s.summary().split(' ').next(), Some("PrtSc"));
        s.press(KEY);
        assert_eq!(s.rec, Rec::Waiting(None));
        // Shift+A types: refused, said for 1.4 s, then the button waits again
        s.caught(shotcfg::SHIFT | 0x41, 100);
        assert_eq!(s.rec, Rec::Bad("Shift+A".into(), Some(100)));
        assert_eq!(s.cfg.key, 0);
        s.tick(1499);
        assert!(matches!(s.rec, Rec::Bad(..)));
        s.tick(1500);
        assert_eq!(s.rec, Rec::Waiting(Some(1500)));
        s.caught(shotcfg::CTRL | shotcfg::ALT | 0x78, 1600);
        assert_eq!((s.rec.clone(), s.cfg.key), (Rec::Idle, shotcfg::CTRL | shotcfg::ALT | 0x78));
        assert!(s.summary().starts_with("Ctrl+Alt+F9"));
        // a second click on a waiting button stops it, and so does leaving the page
        s.press(KEY);
        s.press(KEY);
        assert_eq!(s.rec, Rec::Idle);
        s.press(KEY);
        s.leave();
        assert_eq!(s.rec, Rec::Idle);
        crate::shot::record(false);
    }

    #[test]
    fn the_name_field_and_its_tokens() {
        assert_eq!(with_token("", "%Y"), "Screenshot %Y");
        assert_eq!(with_token("Shot", "%window"), "Shot %window");
        assert_eq!(with_token("Shot ", "%d"), "Shot %d");
        assert_eq!(with_token(&"x".repeat(150), "%d").chars().count(), 150);
        let mut s = page_of("");
        s.press(NAME);
        "a b".chars().for_each(|ch| s.typed(ch));
        assert_eq!((s.name.as_str(), s.cfg.name.as_str()), ("a b", "a b"), "a space typed on the way is kept");
        s.press(TOKEN + 6);
        assert_eq!(s.cfg.name, "a b %window");
        assert!(s.focus, "a token leaves the field its keyboard");
        s.typed('\u{7f}');
        assert_eq!(s.name, "a b ");
        s.press(UPLOAD);
        assert!(!s.focus && s.cfg.upload);
        assert_eq!(short_path(r"D:\Lime\Screenshots"), r"D:\Lime\Screenshots");
        assert_eq!(short_path(r"C:\Users\someone\Pictures\Work\Screenshots\2026"), "C:\\Users\\someone\u{2026}ork\\Screenshots\\2026");
    }

    #[test]
    fn webp_is_offered_only_with_a_codec() {
        let mut s = Shot::of("format = webp", true, false, false);
        assert_eq!(s.format(), Format::Png, "the codec is gone: files are PNG");
        s.press(FMT + 2);
        assert_eq!(s.cfg.format, Format::Webp, "the choice itself is left alone");
        s.press(FMT + 1);
        s.press(FMT + 2);
        assert_eq!(s.cfg.format, Format::Jpg, "WebP cannot be picked");
        s.press(QUALITY);
        assert_eq!(s.cfg.quality, 60);
        let mut s = page_of("");
        s.press(FMT + 2);
        assert_eq!(s.format(), Format::Webp);
        assert!(s.summary().ends_with("WEBP"));
        assert!(!Shot::of("", false, true, false).summary().contains("PNG"), "the keys are let go: no key to name");
    }

    #[test]
    fn the_buttons_ask_the_bar_and_send_nothing() {
        let mut s = page_of("");
        assert_eq!(s.press(OPEN), Some(Act::ShotOpenFolder));
        assert_eq!(s.press(CHANGE), Some(Act::ShotFolder));
        assert_eq!(s.press(EDIT), Some(Act::ShotEdit));
        assert_eq!(s.press(EDIT_LINK), Some(Act::ShotEdit));
        // the switch alone uploads nothing: there is no address until the user types one into the file
        assert_eq!(s.press(UPLOAD), None);
        assert!(s.cfg.upload && s.cfg.url.is_empty());
        assert_eq!(shotcfg::upload(&s.cfg, "a.png", "image/png", b""), Err("url"));
    }
}
