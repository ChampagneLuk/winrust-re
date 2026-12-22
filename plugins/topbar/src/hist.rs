//! Win+V without Explorer (#171): the bar listens to the clipboard and keeps the last texts and pictures copied; Win+V shows them
//! in a card at the pointer (`ui::clip_panel`) and the picked one is put back on the clipboard and pasted into the window that
//! was in front. In memory only: nothing is written to disk, to a log or to the registry, a restart of the bar forgets it all,
//! and a copy that its program marks as private (a password manager's) is not kept.
//!
//! The rules ([`History`]): 25 entries, the newest first; a repeat moves up and keeps its pin; pinned entries are not pushed out
//! by the limit and not taken by "Clear all"; all pictures together take at most 64 MiB (the oldest unpinned ones leave
//! first), a text at most 1 MiB.
use std::cell::RefCell;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::SeqCst},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    System::{DataExchange::*, Memory::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(crate) const MAX: usize = 25;
const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
/// The largest picture kept, and how much all the pictures together may take (their DIBs, bytes). A screenshot of a 4K screen
/// is 33 MB, so one picture may take it all.
const IMAGE_MAX: usize = IMAGES_MAX;
const IMAGES_MAX: usize = 64 << 20;
/// The largest text kept, bytes of UTF-8: a copy of a whole log file is not history.
const TEXT_MAX: usize = 1 << 20;
/// The box a picture's preview is made for, pixels: the card's 240 × 64 DIPs at 200 %.
const THUMB: (u32, u32) = (480, 128);

/// A copied picture: the `CF_DIB` as it was on the clipboard (what a paste puts back) and a small preview made once.
#[derive(Debug, PartialEq)]
pub(crate) struct Image {
    pub dib: Vec<u8>,
    pub w: u32,
    pub h: u32,
    /// The preview: `tw` × `th` opaque pixels (0xAARRGGBB), rows from the top.
    pub thumb: Vec<u32>,
    pub tw: u32,
    pub th: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Body {
    Text(String),
    Image(Arc<Image>),
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub id: u64,
    pub body: Body,
    pub pinned: bool,
    /// When it was copied, seconds of Unix time.
    pub at: u64,
}

/// What kind of text an entry is: the card names it and draws code in a fixed-width face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Link,
    Code,
    Text,
}

/// A link is one word that starts with `http://` or `https://`; code is told by what prose does not have.
pub(crate) fn kind(s: &str) -> Kind {
    let t = s.trim();
    if (t.starts_with("http://") || t.starts_with("https://")) && !t.contains(char::is_whitespace) {
        return Kind::Link;
    }
    // ponytail: a handful of marks, not a parser; a language detector if mislabelled prose ever matters
    let marks = ["{", "};", "=>", "->", "::", "()", " --", "&&", "</"];
    if marks.iter().any(|m| t.contains(m)) || t.lines().any(|l| l.trim_end().ends_with(';')) { Kind::Code } else { Kind::Text }
}

/// The host of a link, for its caption: `https://github.com/a/b` is `github.com`.
pub(crate) fn host(link: &str) -> &str {
    let t = link.trim();
    let t = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).unwrap_or(t);
    t.split(['/', '?', '#']).next().unwrap_or("")
}

/// A text as its card shows it: white space runs as one space, at most 240 characters.
pub(crate) fn preview(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 240 { format!("{}…", one.chars().take(240).collect::<String>()) } else { one }
}

#[derive(Clone, Default)]
pub(crate) struct History {
    pub items: Vec<Entry>,
    next: u64,
}

impl History {
    fn image_bytes(&self) -> usize {
        self.items.iter().map(|e| if let Body::Image(i) = &e.body { i.dib.len() } else { 0 }).sum()
    }

    /// A new copy goes on top; false when it is not kept (empty, too large, or no room among pinned pictures).
    pub fn push(&mut self, body: Body, now: u64) -> bool {
        match &body {
            Body::Text(s) if s.trim().is_empty() || s.len() > TEXT_MAX => return false,
            Body::Image(i) if i.dib.len() > IMAGE_MAX => return false,
            _ => {}
        }
        // a repeat moves up instead of appearing twice, and stays pinned
        let pinned = self.items.iter().position(|e| e.body == body).is_some_and(|i| self.items.remove(i).pinned);
        if let Body::Image(img) = &body {
            while self.image_bytes() + img.dib.len() > IMAGES_MAX {
                let Some(i) = self.items.iter().rposition(|e| !e.pinned && matches!(e.body, Body::Image(_))) else { return false };
                self.items.remove(i);
            }
        }
        self.next += 1;
        self.items.insert(0, Entry { id: self.next, body, pinned, at: now });
        // 25 at most: the oldest unpinned ones leave. Pinned ones stay, and so does the copy just made: with all 25 pinned it
        // is a 26th until the next copy takes its place.
        while self.items.len() > MAX {
            let Some(i) = self.items.iter().rposition(|e| !e.pinned).filter(|&i| i > 0) else { break };
            self.items.remove(i);
        }
        true
    }

    /// Pins or unpins in place: the order does not change.
    pub fn pin(&mut self, id: u64) {
        if let Some(e) = self.items.iter_mut().find(|e| e.id == id) {
            e.pinned = !e.pinned;
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|e| e.id != id);
    }

    /// "Clear all": what is not pinned goes.
    pub fn clear(&mut self) {
        self.items.retain(|e| e.pinned);
    }
}

/// Whether the program that copied asked clipboard history not to keep it: `exclude` and `ignore` are the formats
/// `ExcludeClipboardContentFromMonitorProcessing` and `Clipboard Viewer Ignore` (there at all), `can_include` the data of
/// `CanIncludeInClipboardHistory`: a DWORD of 0 forbids, anything else (also data too short to be a DWORD) allows.
pub(crate) fn private(exclude: bool, ignore: bool, can_include: Option<&[u8]>) -> bool {
    exclude || ignore || can_include.is_some_and(|d| d.len() >= 4 && d[..4] == [0; 4])
}

/// A `CF_DIB` as a picture with its preview. Uncompressed 24 and 32 bit ones (what screenshots and "Copy image" make); anything
/// else, a broken header or data shorter than its header says is not a picture for the history.
pub(crate) fn image(dib: Vec<u8>) -> Option<Image> {
    let d = &dib;
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (size, w, h) = (u32_at(0)? as usize, u32_at(4)? as i32, u32_at(8)? as i32);
    let bpp = u16::from_le_bytes([*d.get(14)?, *d.get(15)?]) as usize;
    let comp = u32_at(16)?;
    if size < 40 || w <= 0 || h == 0 || !matches!((bpp, comp), (24, 0) | (32, 0) | (32, 3)) {
        return None;
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    // ponytail: 32 bit BI_BITFIELDS is read as BGRA (what Windows itself writes); other masks would swap channels in the preview only
    let off = size + if comp == 3 && size == 40 { 12 } else { 0 };
    let stride = (w * bpp).div_ceil(32) * 4;
    if w.checked_mul(h)? > IMAGE_MAX || d.len() < off.checked_add(stride.checked_mul(h)?)? {
        return None;
    }
    // the preview: the picture inside 480 × 128, never enlarged; every pixel of it is the mean of the pixels it covers
    let k = (THUMB.0 as f32 / w as f32).min(THUMB.1 as f32 / h as f32).min(1.0);
    let (tw, th) = (((w as f32 * k).round() as usize).max(1), ((h as f32 * k).round() as usize).max(1));
    let mut sum = vec![[0u32; 4]; tw * th];
    let step = bpp / 8;
    for y in 0..h {
        let row = &d[off + (if top_down { y } else { h - 1 - y }) * stride..];
        let ty = (y * th / h).min(th - 1);
        for x in 0..w {
            let s = &mut sum[ty * tw + (x * tw / w).min(tw - 1)];
            let p = &row[x * step..x * step + 3];
            *s = [s[0] + p[0] as u32, s[1] + p[1] as u32, s[2] + p[2] as u32, s[3] + 1];
        }
    }
    let thumb = sum.iter().map(|s| { let n = s[3].max(1); 0xff00_0000 | (s[2] / n) << 16 | (s[1] / n) << 8 | s[0] / n }).collect();
    Some(Image { w: w as u32, h: h as u32, thumb, tw: tw as u32, th: th as u32, dib })
}

thread_local! {
    static HIST: RefCell<History> = RefCell::new(History::default());
}

/// The history itself, for the panel.
pub(crate) fn with<R>(f: impl FnOnce(&mut History) -> R) -> R {
    HIST.with_borrow_mut(f)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Starts listening (WM_CLIPBOARDUPDATE comes to `bar`).
pub unsafe fn init(bar: HWND) {
    AddClipboardFormatListener(bar);
}

/// The texts kept, newest first (the clipboard tab of the emoji picker).
pub(crate) fn items() -> Vec<String> {
    HIST.with_borrow(|h| h.items.iter().filter_map(|e| if let Body::Text(s) = &e.body { Some(s.clone()) } else { None }).collect())
}

fn format(name: &str) -> u32 {
    let w: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { RegisterClipboardFormatW(w.as_ptr()) }
}

/// The bytes of format `fmt` on the open clipboard, unless there are more than `most`.
unsafe fn data(fmt: u32, most: usize) -> Option<Vec<u8>> {
    let h = GetClipboardData(fmt);
    if h.is_null() || GlobalSize(h as _) > most {
        return None;
    }
    let p = GlobalLock(h as _) as *const u8;
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, GlobalSize(h as _)).to_vec();
    GlobalUnlock(h as _);
    Some(v)
}

/// Posted to the bar when the reader has a copy for it ([`read_done`]).
pub(crate) const READ: u32 = WM_APP + 50;
static READING: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
static READ_OUT: Mutex<Vec<Body>> = Mutex::new(Vec::new());

/// Runs `read` on a thread of its own, one run at a time: calls made while it runs make it run once more.
fn in_turn(reading: &'static AtomicBool, again: &'static AtomicBool, read: impl Fn() + Send + 'static) {
    again.store(true, SeqCst);
    if reading.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || loop {
        while again.swap(false, SeqCst) {
            read();
        }
        reading.store(false, SeqCst);
        // a call that came between the last look and here
        if !again.load(SeqCst) || reading.swap(true, SeqCst) {
            break;
        }
    });
}

/// WM_CLIPBOARDUPDATE. Asking for the data waits for the program that copied it (it may make it only when asked), so the
/// clipboard is read off the bar's thread (upstream #1201).
pub unsafe fn on_update(bar: HWND) {
    let bar = bar as isize;
    in_turn(&READING, &AGAIN, move || {
        // SAFETY: the clipboard is opened and closed on this thread; the post goes to the bar's window.
        unsafe {
            if let Some(body) = read() {
                READ_OUT.lock().unwrap_or_else(|e| e.into_inner()).push(body);
                PostMessageW(bar as HWND, READ, 0, 0);
            }
        }
    });
}

/// What the reader has read goes into the history, on the bar's thread.
pub(crate) fn read_done() {
    let fresh = std::mem::take(&mut *READ_OUT.lock().unwrap_or_else(|e| e.into_inner()));
    HIST.with_borrow_mut(|h| fresh.into_iter().for_each(|b| _ = h.push(b, now())));
}

/// The new text or picture, unless the copying app asked clipboard history not to keep it.
unsafe fn read() -> Option<Body> {
    let has = |f: u32| IsClipboardFormatAvailable(f) != 0;
    let (exclude, ignore, can) = (has(format("ExcludeClipboardContentFromMonitorProcessing")), has(format("Clipboard Viewer Ignore")), format("CanIncludeInClipboardHistory"));
    if exclude || ignore || !(has(CF_UNICODETEXT) || has(CF_DIB)) || !open_clipboard(std::ptr::null_mut()) {
        return None;
    }
    let can = if has(can) { data(can, 64) } else { None };
    let body = if private(exclude, ignore, can.as_deref()) {
        None
    } else if has(CF_UNICODETEXT) {
        data(CF_UNICODETEXT, TEXT_MAX * 2).map(|b| {
            let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            Body::Text(String::from_utf16_lossy(&w))
        })
    } else {
        data(CF_DIB, IMAGE_MAX).and_then(image).map(|i| Body::Image(Arc::new(i)))
    };
    CloseClipboard();
    body
}

/// Opens the clipboard for `owner`: another program, or the history's reader, may have it open for a moment.
pub(crate) unsafe fn open_clipboard(owner: HWND) -> bool {
    (0..5).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        OpenClipboard(owner) != 0
    })
}

/// Puts `bytes` on the clipboard as format `fmt`, in place of what is there.
unsafe fn set_data(bar: HWND, fmt: u32, bytes: &[u8]) -> bool {
    let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
    if g.is_null() {
        return false;
    }
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        GlobalFree(g); // out of memory: a write through null would end the bar
        return false;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    GlobalUnlock(g);
    if !open_clipboard(bar) {
        GlobalFree(g);
        return false;
    }
    EmptyClipboard();
    let ok = !SetClipboardData(fmt, g as _).is_null(); // the clipboard owns the memory from here on
    CloseClipboard();
    if !ok {
        GlobalFree(g);
    }
    ok
}

pub(crate) unsafe fn set_text(bar: HWND, s: &str) -> bool {
    let w: Vec<u8> = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    set_data(bar, CF_UNICODETEXT, &w)
}

/// The pointer and the work area of the monitor it is on, device pixels: where the card opens.
unsafe fn pointer_work() -> ((i32, i32), RECT) {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        mi.rcWork = RECT { left: pt.x - 4000, top: pt.y - 4000, right: pt.x + 4000, bottom: pt.y + 4000 };
    }
    ((pt.x, pt.y), mi.rcWork)
}

/// Win+V: the card at the pointer, on the pointer's monitor; pressed again it closes. The window that is in front now is
/// remembered before the card takes the keyboard: the pick is pasted into it.
pub unsafe fn toggle() {
    let target = GetForegroundWindow();
    crate::ui::panel::toggle(crate::ui::panel::Id::Clip, || {
        let a = crate::anchor(crate::NONE)?;
        let (pt, work) = pointer_work();
        let items = HIST.with_borrow(|h| h.items.clone());
        Some((Box::new(crate::ui::clip_panel::ClipPanel::new(items, now(), pt, [work.left, work.top, work.right, work.bottom], crate::SCALE.get(), target as isize)), a))
    });
}

/// The pick goes on the clipboard and is pasted into `target` with Ctrl+V, once that window is in front again. A window that
/// runs as administrator takes no keys from an unelevated bar: the entry stays on the clipboard and a toast says so.
pub(crate) unsafe fn paste(target: isize, body: &Body) {
    let bar = crate::BAR.load(std::sync::atomic::Ordering::Relaxed) as HWND;
    let ok = match body {
        Body::Text(s) => set_text(bar, s),
        Body::Image(i) => set_data(bar, CF_DIB, &i.dib),
    };
    let w = target as HWND;
    if !ok || w.is_null() || IsWindow(w) == 0 {
        return;
    }
    if crate::emoji::blocked(w) {
        return crate::alarms_live::say(admin_text());
    }
    crate::force_fg_then(w, || unsafe { crate::keys(&[VK_CONTROL, b'V' as u16]) });
}

/// What the toast says when the pick is for a window that runs as administrator.
pub(crate) fn admin_text() -> &'static str {
    winrust_common::t!("Не вставить в окно администратора · запись в буфере обмена, нажмите Ctrl+V", "Can’t paste into an administrator window · the item is on the clipboard, press Ctrl+V", ja: "管理者ウィンドウには貼り付けできません · クリップボードにあります。Ctrl+V を押してください", pt: "Não dá para colar em uma janela de administrador · o item está na área de transferência, pressione Ctrl+V", zh: "无法粘贴到管理员窗口 · 内容已在剪贴板中，请按 Ctrl+V")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Body {
        Body::Text(s.to_string())
    }

    fn pinned(h: &History) -> usize {
        h.items.iter().filter(|e| e.pinned).count()
    }

    fn texts(h: &History) -> Vec<&str> {
        h.items.iter().map(|e| if let Body::Text(s) = &e.body { s.as_str() } else { "<image>" }).collect()
    }

    /// A 24 bit bottom-up DIB of `w` × `h` in one colour, padded with `extra` bytes.
    fn dib(w: i32, h: i32, bgr: [u8; 3], extra: usize) -> Vec<u8> {
        let stride = (w as usize * 3).div_ceil(4) * 4;
        let mut d = vec![0u8; 40];
        d[0] = 40;
        d[4..8].copy_from_slice(&w.to_le_bytes());
        d[8..12].copy_from_slice(&h.to_le_bytes());
        d[12] = 1;
        d[14] = 24;
        for _ in 0..h.unsigned_abs() {
            let mut row = vec![0u8; stride];
            for x in 0..w as usize {
                row[x * 3..x * 3 + 3].copy_from_slice(&bgr);
            }
            d.extend(row);
        }
        d.extend(std::iter::repeat_n(0, extra));
        d
    }

    #[test]
    fn a_reader_held_up_by_a_busy_program_holds_up_nobody_and_runs_once_more() {
        static READING: AtomicBool = AtomicBool::new(false);
        static AGAIN: AtomicBool = AtomicBool::new(false);
        let (go, held) = std::sync::mpsc::channel::<()>();
        let (ran, runs) = std::sync::mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let call = || {
            let (held, ran) = (held.clone(), ran.clone());
            in_turn(&READING, &AGAIN, move || {
                ran.send(()).unwrap();
                let _ = held.lock().unwrap().recv_timeout(std::time::Duration::from_secs(5));
            });
        };
        let t = std::time::Instant::now();
        call();
        runs.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        call();
        call();
        assert!(t.elapsed() < std::time::Duration::from_secs(1), "the caller does not wait");
        go.send(()).unwrap();
        runs.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        go.send(()).unwrap();
        assert!(runs.recv_timeout(std::time::Duration::from_millis(300)).is_err(), "the calls made meanwhile are one run");
    }

    #[test]
    fn history_keeps_newest_first_without_repeats() {
        let mut h = History::default();
        for s in ["a", "b", "a", " ", "c"] {
            h.push(text(s), 0);
        }
        assert_eq!(texts(&h), ["c", "a", "b"]);
        for i in 0..40 {
            h.push(text(&i.to_string()), 0);
        }
        assert_eq!((h.items.len(), texts(&h)[0]), (25, "39"));
        assert!(!h.push(text(&"x".repeat(TEXT_MAX + 1)), 0), "a text over the limit is not kept");
        assert_eq!(preview("x\n  y\tz"), "x y z");
        assert!(preview(&"й".repeat(300)).ends_with('…') && preview(&"й".repeat(300)).chars().count() == 241);
    }

    #[test]
    fn pinned_entries_outlive_the_limit_the_clearing_and_a_repeat() {
        let mut h = History::default();
        h.push(text("keep"), 0);
        h.push(text("other"), 0);
        let keep = h.items[1].id;
        h.pin(keep);
        assert_eq!(texts(&h), ["other", "keep"], "a pin changes nothing in the order");
        for i in 0..40 {
            h.push(text(&i.to_string()), 0);
        }
        assert_eq!(h.items.len(), 25);
        assert!(texts(&h).contains(&"keep") && !texts(&h).contains(&"other"), "the limit took the unpinned one");
        h.push(text("keep"), 0);
        assert_eq!(texts(&h)[0], "keep");
        assert!(h.items[0].pinned, "a repeat moves up and stays pinned");
        h.clear();
        assert_eq!(texts(&h), ["keep"]);
        assert_eq!(pinned(&h), 1);
        let id = h.items[0].id;
        h.pin(id);
        h.remove(id);
        assert!(h.items.is_empty());
    }

    #[test]
    fn with_everything_pinned_the_newest_copy_is_still_kept() {
        let mut h = History::default();
        for i in 0..25 {
            h.push(text(&i.to_string()), 0);
            let id = h.items[0].id;
            h.pin(id);
        }
        h.push(text("new"), 0);
        assert_eq!((h.items.len(), pinned(&h), texts(&h)[0]), (26, 25, "new"));
        h.push(text("newer"), 0);
        assert_eq!((h.items.len(), texts(&h)[0]), (26, "newer"));
        assert!(!texts(&h).contains(&"new"), "the next copy takes the place of the unpinned one");
    }

    #[test]
    fn private_copies_are_told_by_their_formats() {
        assert!(!private(false, false, None));
        assert!(private(true, false, None), "ExcludeClipboardContentFromMonitorProcessing, by being there");
        assert!(private(false, true, None), "Clipboard Viewer Ignore, by being there");
        assert!(private(false, false, Some(&[0, 0, 0, 0])), "CanIncludeInClipboardHistory = 0");
        assert!(!private(false, false, Some(&[1, 0, 0, 0])), "any other value allows");
        assert!(!private(false, false, Some(&[0, 0])), "data too short to be a DWORD allows");
    }

    #[test]
    fn a_dib_becomes_a_picture_with_a_preview_that_is_never_enlarged() {
        let i = image(dib(1920, 1080, [10, 20, 30], 0)).unwrap();
        assert_eq!((i.w, i.h, i.tw, i.th), (1920, 1080, 228, 128));
        assert_eq!(i.thumb[0], 0xff1e_140a, "opaque, red first");
        let small = image(dib(48, 48, [0, 0, 255], 0)).unwrap();
        assert_eq!((small.tw, small.th), (48, 48));
        let tall = image(dib(1080, -1920, [1, 2, 3], 0)).unwrap(); // top-down
        assert_eq!((tall.w, tall.h, tall.tw, tall.th), (1080, 1920, 72, 128));
        assert!(image(vec![0; 39]).is_none(), "shorter than its header");
        assert!(image(dib(64, 64, [0; 3], 0)[..2000].to_vec()).is_none(), "shorter than its header says");
        let mut eight = dib(4, 4, [0; 3], 0);
        eight[14] = 8;
        assert!(image(eight).is_none(), "a palette picture is not kept");
    }

    /// The bar's own screenshots are 4 bytes a pixel: a 4K screen is 33 MB, two monitors (2560×1440 and 1920×1080) 25.8 MB.
    #[test]
    fn a_screenshot_of_a_whole_4k_screen_or_of_two_monitors_is_kept() {
        for (w, h) in [(3840u32, 2160u32), (4480, 1440)] {
            let mut d = vec![0u8; 40 + (w * h * 4) as usize];
            d[0] = 40;
            d[4..8].copy_from_slice(&w.to_le_bytes());
            d[8..12].copy_from_slice(&h.to_le_bytes());
            (d[12], d[14]) = (1, 32);
            let mut history = History::default();
            assert!(image(d).is_some_and(|i| history.push(Body::Image(Arc::new(i)), 0)), "{w}x{h}");
        }
    }

    #[test]
    fn pictures_keep_to_their_memory_limits() {
        let mb = |n: usize| Body::Image(Arc::new(image(dib(4, 4, [n as u8; 3], n << 20)).unwrap()));
        let mut h = History::default();
        assert!(!h.push(mb(65), 0), "one picture over 64 MiB");
        for n in [20, 21, 22] {
            assert!(h.push(mb(n), 0));
        }
        assert_eq!(h.items.len(), 3);
        assert!(h.push(mb(23), 0));
        assert_eq!(h.items.len(), 2, "63 + 23 MiB is over 64: the two oldest left");
        let old = h.items[1].id;
        h.pin(old);
        let top = h.items[0].id;
        h.pin(top);
        assert!(!h.push(mb(24), 0), "no room among pinned pictures: the new one is not kept");
        assert_eq!(h.items.len(), 2);
        assert!(h.push(text("text"), 0), "texts do not count");
    }

    #[test]
    fn links_and_code_are_told_from_text() {
        assert_eq!(kind("https://github.com/limeflash/winrust-re/pull/2"), Kind::Link);
        assert_eq!(host("https://github.com/limeflash/winrust-re/pull/2"), "github.com");
        assert_eq!(kind("see https://example.com for more"), Kind::Text, "a sentence with a link in it is text");
        assert_eq!(kind("cargo build --release -p topbar"), Kind::Code);
        assert_eq!(kind("let x = a::b();"), Kind::Code);
        assert_eq!(kind("Встреча переносится на 15:30. Ссылка та же."), Kind::Text);
        assert_eq!(kind("#1F6FEB"), Kind::Text);
    }
}
