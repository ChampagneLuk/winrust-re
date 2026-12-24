//! topbar: shot (split out of main.rs; shares its items through `super::*`): taking a screenshot, and where it goes. The
//! settings are `shot.txt` (see `shotcfg`): the key, the folder, the name, the format, and an upload that is off until the user
//! has typed an address into that file and switched it on.
use super::*;
use shotcfg::{Cfg, Format};
use std::sync::atomic::{AtomicU32, AtomicU64};

/// The capture key and "PrtSc under Explorer too", for the keyboard hook (which must not read a file): set by [`reload`].
pub(crate) static KEY: AtomicU32 = AtomicU32::new(0);
pub(crate) static ALWAYS: AtomicBool = AtomicBool::new(false);
/// An upload is on its way (the settings page shows it).
static SENDING: AtomicBool = AtomicBool::new(false);
/// What the last upload gave (the picture's address, or what went wrong) and whether the picture is in a file as well.
static UPLOADED: Mutex<Option<(Result<String, String>, bool)>> = Mutex::new(None);
/// The program that was in front when the capture began, as `%window` names it.
static APP: Mutex<String> = Mutex::new(String::new());

/// What a new `shot.txt` holds: the upload is described there and nowhere else.
const TEMPLATE: &str = "\
# WinRust:RE screenshots. Bar settings > Keyboard shortcuts > Screenshots writes the first lines; the rest is yours.
# name: %Y %m %d %H %M %S, %window (the program in front), %%
#
# Upload. Nothing is ever sent while there is no url here, or while \"Upload every screenshot\" is off.
# The picture goes to the address you type and to nobody else; what the server does with it is up to that server.
# url = https://example.com/upload
# method = POST            (GET, POST, PUT, PATCH)
# body = multipart         (multipart, form, json, xml, binary)
# file_field = file        (multipart: the field the picture goes in)
# field.NAME = value       (multipart and form fields; in form, %base64 is the picture)
# header.NAME = value
# template = {\"image\":\"%base64\",\"name\":\"%name\"}     (the json / xml body)
# link = attachments.0.url (where the address is in a JSON answer; empty: the whole answer is the address)
#
# catbox.moe:
# url = https://catbox.moe/user/api.php
# file_field = fileToUpload
# field.reqtype = fileupload
";

pub(crate) fn cfg_file() -> Option<PathBuf> {
    winrust_common::data_file("shot.txt")
}

/// The file's text, only when nobody with fewer rights than the bar could have written it (`winrust_common::trust`): any
/// user can make a file in %ProgramData%, and this one can name an address the pictures go to.
fn cfg_read() -> Option<String> {
    cfg_file().and_then(|f| winrust_common::trust::read(&f).ok())
}

fn cfg_text() -> String {
    cfg_read().unwrap_or_else(|| TEMPLATE.replace('\n', "\r\n"))
}

/// The settings as the file has them now; the hook's copies follow.
pub(crate) fn cfg() -> Cfg {
    let mut c = shotcfg::parse(&cfg_read().unwrap_or_default());
    // the key of the settings' Shortcuts page, when it has said one, is before the one of this file
    if let Some(k) = winrust_common::keys::now().said(winrust_common::keys::Act::Screen) {
        c.key = if k == winrust_common::keys::NONE { shotcfg::NO_KEY } else { k };
    }
    KEY.store(c.key, Relaxed);
    ALWAYS.store(c.always, Relaxed);
    c
}

/// At the start of the bar: the hook learns the key.
pub(crate) fn reload() {
    cfg();
}

fn write(text: String) {
    if let Some(f) = cfg_file() {
        let _ = save(&f, &text);
    }
    reload();
}

/// Writes the settings file; one that someone else could have written goes first (nothing of it is kept).
fn save(f: &std::path::Path, text: &str) -> std::io::Result<()> {
    let _ = std::fs::create_dir_all(f.parent().unwrap_or(f));
    match winrust_common::trust::write(f, text) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            std::fs::remove_file(f)?;
            winrust_common::trust::write(f, text)
        }
        r => r,
    }
}

/// The file is there and not to be trusted.
fn foreign(f: &std::path::Path) -> bool {
    winrust_common::trust::read(f).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
}

/// Writes one setting of the page.
pub(crate) fn set(key: &str, value: &str) {
    if key == "key" {
        winrust_common::keys::forget("screen");
    }
    write(shotcfg::with_line(&cfg_text(), key, value));
}

/// The page's settings back to what a new machine has; the server's address and fields stay in the file, switched off.
pub(crate) fn reset() {
    winrust_common::keys::forget("screen");
    if cfg_file().is_some_and(|f| f.is_file()) {
        write(shotcfg::without(&cfg_text(), &shotcfg::PANEL_KEYS));
    }
}

/// The settings file in Notepad, made first if it is not there (the address and the fields are typed there).
pub(crate) fn edit_cfg() {
    let Some(file) = cfg_file() else { return };
    if !file.is_file() || foreign(&file) {
        write(cfg_text());
    }
    let notepad = winrust_common::system::tool_path("notepad");
    // an argument list, not a command line: the file's path is one argument
    let _ = std::process::Command::new(notepad).arg(file).spawn();
}

/// The folder screenshots go to.
pub(crate) fn folder(c: &Cfg) -> PathBuf {
    if c.folder.trim().is_empty() { screenshots_dir() } else { PathBuf::from(c.folder.trim()) }
}

/// Remembers the program in front for `%window`: asked before the capture's own windows come up.
pub(crate) unsafe fn note_app() {
    let exe = refresh::exe_of(GetForegroundWindow());
    let name = std::path::Path::new(&exe).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if let Ok(mut a) = APP.lock() {
        *a = name;
    }
}

// ---------- the page waits for a new key ----------

/// The settings page waits for a new capture key until this tick (0: it does not): a page that went away without saying so
/// must not leave the keyboard to the hook.
static RECORD_UNTIL: AtomicU64 = AtomicU64::new(0);
/// What the hook caught for the page: 0 nothing yet, [`CANCELLED`], or the key with [`CAUGHT`].
static RECORDED: AtomicU32 = AtomicU32::new(0);
const CAUGHT: u32 = 0x8000_0000;
const CANCELLED: u32 = 0x4000_0000;
pub(crate) const RECORD_MS: u64 = 15_000;

/// The page starts or stops waiting for a key.
pub(crate) fn record(on: bool) {
    RECORDED.store(0, Relaxed);
    // SAFETY: a plain system query.
    let now = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    RECORD_UNTIL.store(if on { now + RECORD_MS } else { 0 }, Relaxed);
}

/// What was pressed since the page last asked: `Some(None)` Esc, `Some(Some(key))` a key with its modifiers.
pub(crate) fn recorded() -> Option<Option<u32>> {
    match RECORDED.swap(0, Relaxed) {
        0 => None,
        CANCELLED => Some(None),
        k => Some(Some(k & !CAUGHT)),
    }
}

/// The keyboard hook's key press while the page waits for a key: true = taken (the page judges it). Modifiers pass: they
/// come with the key that follows them.
pub(crate) unsafe fn record_key(vk: u32) -> bool {
    let until = RECORD_UNTIL.load(Relaxed);
    if until == 0 || matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE8) {
        return false;
    }
    if windows_sys::Win32::System::SystemInformation::GetTickCount64() > until {
        RECORD_UNTIL.store(0, Relaxed);
        return false;
    }
    let held = |k: u16| GetAsyncKeyState(k as i32) < 0;
    let set = [(VK_CONTROL, shotcfg::CTRL), (VK_SHIFT, shotcfg::SHIFT), (VK_MENU, shotcfg::ALT), (VK_LWIN, shotcfg::WIN), (VK_RWIN, shotcfg::WIN)].into_iter().filter(|&(k, _)| held(k)).fold(vk, |s, (_, bit)| s | bit);
    RECORDED.store(if set == VK_ESCAPE as u32 { CANCELLED } else { set | CAUGHT }, Relaxed);
    true
}

/// PrtSc: the whole desktop (all monitors), saved and copied as the settings say. The system's own capture overlay
/// (ms-screenclip:) does not come up without explorer as the shell. Returns what was done.
/// `topbar --shot` does the same from a command line.
pub(crate) unsafe fn screenshot() -> Option<(Saved, (u32, u32))> {
    note_app();
    let c = cfg();
    let prev = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _); // real pixels of every monitor (#77)
    let (x, y, w, h) = (GetSystemMetrics(76), GetSystemMetrics(77), GetSystemMetrics(78), GetSystemMetrics(79)); // virtual screen
    let bmp = copy_screen(x, y, w, h);
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(prev);
    save_bitmap(bmp?, c.clip, c.file).map(|s| (s, (w as u32, h as u32)))
}

/// Alt+PrtSc: only the window in front, without its shadow. The whole screen when there is none (the desktop in front).
pub(crate) unsafe fn window_shot() -> Option<(Saved, (u32, u32))> {
    let win = GetForegroundWindow();
    let mut class = [0u16; 32];
    let n = if win.is_null() { 0 } else { GetClassNameW(win, class.as_mut_ptr(), 32).max(0) as usize };
    if win.is_null() || matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW") {
        return screenshot();
    }
    note_app();
    let c = cfg();
    let prev = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _);
    let mut r: RECT = zeroed();
    if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(win, 9, (&raw mut r).cast(), size_of::<RECT>() as u32) != 0 {
        GetWindowRect(win, &mut r); // DWMWA_EXTENDED_FRAME_BOUNDS failed
    }
    let screen = [GetSystemMetrics(76), GetSystemMetrics(77), GetSystemMetrics(76) + GetSystemMetrics(78), GetSystemMetrics(77) + GetSystemMetrics(79)];
    let crop = on_screen([r.left, r.top, r.right, r.bottom], screen);
    let bmp = crop.and_then(|[l, t, r, b]| copy_screen(l, t, r - l, b - t));
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(prev);
    let [l, t, r, b] = crop?;
    save_bitmap(bmp?, c.clip, c.file).map(|s| (s, ((r - l) as u32, (b - t) as u32)))
}

/// The part of `r` that is on the (virtual) screen: a maximized window sticks out of its monitor. `None` when nothing of it is.
fn on_screen(r: [i32; 4], screen: [i32; 4]) -> Option<[i32; 4]> {
    let c = [r[0].max(screen[0]), r[1].max(screen[1]), r[2].min(screen[2]), r[3].min(screen[3])];
    (c[2] > c[0] && c[3] > c[1]).then_some(c)
}

/// A copy of a part of the screen (real pixels), as a bitmap the caller owns; `None` for an empty part.
unsafe fn copy_screen(x: i32, y: i32, w: i32, h: i32) -> Option<HBITMAP> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let scr = GetDC(null_mut());
    let mem = CreateCompatibleDC(scr);
    let bmp = CreateCompatibleBitmap(scr, w, h);
    let old = SelectObject(mem, bmp);
    BitBlt(mem, 0, 0, w, h, scr, x, y, SRCCOPY | 0x4000_0000); // CAPTUREBLT: layered windows (the wallpaper, overlays) too
    SelectObject(mem, old);
    DeleteDC(mem);
    ReleaseDC(null_mut(), scr);
    Some(bmp)
}

/// What `save_bitmap` did.
pub(crate) struct Saved {
    /// The file's whole path (it is there when `saved`).
    pub name: String,
    pub saved: bool,
    pub copied: bool,
    /// The folder the file could not be written to (the picture went to the clipboard instead).
    pub lost: Option<String>,
}

const PNG_ENCODER: windows_sys::core::GUID = windows_sys::core::GUID { data1: 0x557c_f406, data2: 0x1a04, data3: 0x11d3, data4: [0x9a, 0x73, 0x00, 0x00, 0xf8, 0x1e, 0xf3, 0x2e] };

/// Writes a bitmap as a PNG file. The bitmap stays the caller's.
pub(crate) unsafe fn write_png(bmp: HBITMAP, path: &std::path::Path) -> bool {
    use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromHBITMAP, GdipDisposeImage, GdipSaveImageToFile, GpBitmap, GpImage};
    let mut gb: *mut GpBitmap = null_mut();
    let mut done = false;
    if GdipCreateBitmapFromHBITMAP(bmp, null_mut(), &mut gb) == 0 && !gb.is_null() {
        done = GdipSaveImageToFile(gb as *mut GpImage, wide(&path.to_string_lossy()).as_ptr(), &PNG_ENCODER, null()) == 0;
        GdipDisposeImage(gb as *mut GpImage);
    }
    done
}

/// The Screenshots folder of the user's Pictures folder. Pictures is where Windows says it is (a profile that redirects it, as
/// OneDrive's folder backup does, keeps it elsewhere than `%USERPROFILE%\Pictures`), and only without an answer is it the usual one.
pub(crate) fn screenshots_dir() -> PathBuf {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Pictures, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath}};
    // SAFETY: the returned shell string is read and freed once.
    let pictures = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None).ok().and_then(|p| {
            let s = p.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(p.0.cast()));
            s
        })
    };
    pictures.unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures")).join("Screenshots")
}

/// Writes a bitmap as a JPG file of `quality` (GDI+). The bitmap stays the caller's.
unsafe fn write_jpg(bmp: HBITMAP, path: &std::path::Path, quality: u32) -> bool {
    use windows_sys::Win32::Graphics::GdiPlus::{EncoderParameter, EncoderParameters, GdipCreateBitmapFromHBITMAP, GdipDisposeImage, GdipSaveImageToFile, GpBitmap, GpImage};
    let mut gb: *mut GpBitmap = null_mut();
    if GdipCreateBitmapFromHBITMAP(bmp, null_mut(), &mut gb) != 0 || gb.is_null() {
        return false;
    }
    let codec = windows_sys::core::GUID { data1: 0x557c_f401, ..PNG_ENCODER };
    let mut quality = quality;
    let params = EncoderParameters {
        Count: 1,
        Parameter: [EncoderParameter {
            Guid: windows_sys::core::GUID { data1: 0x1d5b_e4b5, data2: 0xfa4a, data3: 0x452d, data4: [0x9c, 0xdd, 0x5d, 0xb3, 0x51, 0x05, 0xe7, 0xeb] }, // quality
            NumberOfValues: 1,
            Type: 4, // a long
            Value: (&raw mut quality).cast(),
        }],
    };
    let ok = GdipSaveImageToFile(gb as *mut GpImage, wide(&path.to_string_lossy()).as_ptr(), &codec, &params) == 0;
    GdipDisposeImage(gb as *mut GpImage);
    ok
}

/// The Windows Imaging Component, on whichever thread asks (a capture thread has no COM of its own yet).
unsafe fn wic() -> Option<windows::Win32::Graphics::Imaging::IWICImagingFactory> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // "already initialised another way" is as good
    CoCreateInstance(&windows::Win32::Graphics::Imaging::CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
}

/// Whether this PC can write WebP: Windows brings a decoder at most, so only a codec someone installed answers. Asked once.
pub(crate) fn webp_codec() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // SAFETY: asks the imaging component for an encoder and lets it go.
    *HAS.get_or_init(|| unsafe { wic().is_some_and(|f| f.CreateEncoder(&windows::Win32::Graphics::Imaging::GUID_ContainerFormatWebp, std::ptr::null()).is_ok()) })
}

/// Writes a bitmap as a WebP file with the system's codec. The bitmap stays the caller's.
unsafe fn write_webp(bmp: HBITMAP, path: &std::path::Path) -> bool {
    use windows::Win32::Graphics::Imaging::{GUID_ContainerFormatWebp, GUID_WICPixelFormat32bppBGR, WICBitmapEncoderNoCache};
    let mut info: BITMAP = zeroed();
    if GetObjectW(bmp, size_of::<BITMAP>() as i32, (&raw mut info).cast()) == 0 {
        return false;
    }
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    let mut head: BITMAPINFO = zeroed();
    head.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    let mut px = vec![0u8; w as usize * h as usize * 4];
    let dc = GetDC(null_mut());
    let rows = GetDIBits(dc, bmp, 0, h as u32, px.as_mut_ptr().cast(), &mut head, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    if rows != h {
        return false;
    }
    let write = || -> windows::core::Result<()> {
        let f = wic().ok_or_else(windows::core::Error::empty)?;
        let src = f.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppBGR, w as u32 * 4, &px)?;
        let stream = f.CreateStream()?;
        stream.InitializeFromFilename(&windows::core::HSTRING::from(path.to_string_lossy().as_ref()), 0x4000_0000)?; // GENERIC_WRITE
        let enc = f.CreateEncoder(&GUID_ContainerFormatWebp, std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut props) = (None, None);
        enc.CreateNewFrame(&mut frame, &mut props)?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        frame.Initialize(props.as_ref())?;
        frame.WriteSource(&src, std::ptr::null())?; // the codec takes the pixels in the format it wants
        frame.Commit()?;
        enc.Commit()
    };
    let ok = write().is_ok();
    if !ok {
        let _ = std::fs::remove_file(path);
    }
    ok
}

unsafe fn encode(bmp: HBITMAP, path: &std::path::Path, format: Format, quality: u32) -> bool {
    match format {
        Format::Png => write_png(bmp, path),
        Format::Jpg => write_jpg(bmp, path, quality),
        Format::Webp => write_webp(bmp, path),
    }
}

/// Saves a screen bitmap to the folder under the name of the template, in the format chosen (`save`), puts it on the clipboard
/// (`clip`) and uploads it when that is switched on and an address is typed. A picture that could not be written to the folder
/// goes to the clipboard whatever `clip` says. The bitmap is deleted here. Returns what was done, `None` when nothing worked.
pub(crate) unsafe fn save_bitmap(bmp: HBITMAP, clip: bool, save: bool) -> Option<Saved> {
    let mut t: SYSTEMTIME = zeroed();
    GetLocalTime(&mut t);
    let c = cfg();
    let format = if c.format == Format::Webp && !webp_codec() { Format::Png } else { c.format }; // the codec went away since it was chosen
    let app = APP.lock().map(|a| a.clone()).unwrap_or_default();
    let stem = shotcfg::file_name(&c.name, [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond], &app);
    let dir = folder(&c);
    let (mut path, mut saved) = (PathBuf::new(), false);
    if save {
        let _ = std::fs::create_dir_all(&dir);
        path = dir.join(free_name(&dir, &stem, format.ext()));
        saved = encode(bmp, &path, format, c.quality);
    }
    let lost = (save && !saved).then(|| dir.to_string_lossy().into_owned());
    let copied = (clip || lost.is_some()) && to_clipboard(bmp, if saved && format == Format::Png { std::fs::read(&path).ok() } else { None });
    if c.upload && !shotcfg::host(&c.url).is_empty() {
        // the saved file's own bytes, or a temporary file's when nothing is kept on the disk
        let temp = std::env::temp_dir().join(format!("winrust-upload-{}.{}", std::process::id(), format.ext()));
        let from = if saved { Some(path.clone()) } else { encode(bmp, &temp, format, c.quality).then(|| temp.clone()) };
        if let Some(bytes) = from.and_then(|f| std::fs::read(f).ok()) {
            send(c, format!("{stem}.{}", format.ext()), format.mime(), bytes, saved);
        }
        let _ = std::fs::remove_file(&temp);
    }
    DeleteObject(bmp);
    (saved || copied).then(|| Saved { name: path.to_string_lossy().into_owned(), saved, copied, lost })
}

/// An upload is on its way.
pub(crate) fn sending() -> bool {
    SENDING.load(Relaxed)
}

/// Uploads with Windows' own curl.exe on a thread of its own; `upload_notice` says how it went. `kept`: the picture is in a
/// file too.
fn send(c: Cfg, name: String, mime: &'static str, bytes: Vec<u8>, kept: bool) {
    let run = move || {
        SENDING.store(true, Relaxed);
        let result = curl(&c, &name, mime, &bytes);
        SENDING.store(false, Relaxed);
        if let Ok(mut u) = UPLOADED.lock() {
            *u = Some((result, kept));
        }
        // SAFETY: a message to the bar's window.
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SHOT_UPLOADED, 0, 0) };
    };
    if BAR.load(Relaxed) == 0 {
        run(); // `--shot`: the process ends right after
    } else {
        thread::spawn(run);
    }
}

/// Runs curl.exe with the arguments `shotcfg::upload` made: Windows' own (by its full path, not by PATH: the bar may run
/// elevated), an argument list and no shell, the picture on its standard input. Returns the picture's address.
fn curl(c: &Cfg, name: &str, mime: &str, bytes: &[u8]) -> Result<String, String> {
    use std::{io::Write, os::windows::process::CommandExt, process::Stdio};
    let (args, input) = shotcfg::upload(c, name, mime, bytes).map_err(|what| format!("shot.txt: {what}"))?;
    let mut child = winrust_common::system::tool("curl").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW).spawn().map_err(|e| e.to_string())?;
    let mut pipe = child.stdin.take();
    let writer = thread::spawn(move || pipe.take().map(|mut p| p.write_all(&input)));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{} {}", err.trim(), body).trim().chars().take(200).collect());
    }
    shotcfg::link_of(&body, &c.link).ok_or_else(|| body.chars().take(200).collect())
}

/// The upload is over: the address goes to the clipboard, and either way a notification says so.
pub(crate) unsafe fn upload_notice(bar: HWND) {
    let Some((result, kept)) = UPLOADED.lock().ok().and_then(|mut u| u.take()) else { return };
    match result {
        Ok(link) => {
            hist::set_text(bar, &link);
            notify::screenshot_uploaded(&link);
        }
        Err(e) => notify::upload_failed(&e, kept),
    }
}

/// `<stem>.<ext>`, or `<stem> (2).<ext>`, `(3)`... when the folder has that already (two shots in one second).
fn free_name(dir: &std::path::Path, stem: &str, ext: &str) -> String {
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem} ({n}).{ext}");
        n += 1;
    }
    name
}

/// Puts a screen bitmap on the clipboard the way image editors and browsers read it: a PNG and a 32-bit DIB (Windows makes the
/// other formats from the DIB). A bare CF_BITMAP from a thread without a window was not something a Chromium-based app could
/// paste. `png` is the picture as a PNG file has it, if it is in one.
unsafe fn to_clipboard(bmp: HBITMAP, png: Option<Vec<u8>>) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, RegisterClipboardFormatW, SetClipboardData};
    use windows_sys::Win32::{Foundation::GlobalFree, System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock}};
    let global = |bytes: &[u8]| {
        let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let p = GlobalLock(g).cast::<u8>();
        if p.is_null() {
            GlobalFree(g);
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        GlobalUnlock(g);
        g
    };
    // the pixels, 32-bit bottom-up, opaque (a screen has no transparency; a reader that honours alpha must not see a clear picture)
    let mut info: BITMAP = zeroed();
    if GetObjectW(bmp, size_of::<BITMAP>() as i32, (&raw mut info).cast()) == 0 {
        return false;
    }
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    let mut dib = vec![0u8; 40 + (w as usize) * (h as usize) * 4];
    let head = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, biSizeImage: (w * h * 4) as u32, ..zeroed() };
    std::ptr::copy_nonoverlapping((&raw const head).cast::<u8>(), dib.as_mut_ptr(), 40);
    let dc = GetDC(null_mut());
    let rows = GetDIBits(dc, bmp, 0, h as u32, dib.as_mut_ptr().add(40).cast(), dib.as_mut_ptr().cast(), DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    if rows == 0 {
        return false;
    }
    dib[40..].as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    // the PNG: the saved file's bytes, or a temporary file's
    let temp = std::env::temp_dir().join(format!("winrust-clip-{}.png", std::process::id()));
    let png_bytes = match png {
        Some(p) => Some(p),
        None => write_png(bmp, &temp).then(|| std::fs::read(&temp).ok()).flatten(),
    };
    let _ = std::fs::remove_file(&temp);
    // the bar's window owns what is on the clipboard (opened with no window, Windows may refuse the data)
    if !hist::open_clipboard(BAR.load(Relaxed) as HWND) {
        return false;
    }
    EmptyClipboard();
    let g = global(&dib);
    let mut ok = !g.is_null() && !SetClipboardData(8, g).is_null(); // CF_DIB: the clipboard owns the memory from here on
    if !ok && !g.is_null() {
        GlobalFree(g);
    }
    if let Some(bytes) = png_bytes {
        let g = global(&bytes);
        let fmt = RegisterClipboardFormatW(wide("PNG").as_ptr());
        if !g.is_null() && !SetClipboardData(fmt, g).is_null() {
            ok = true;
        } else if !g.is_null() {
            GlobalFree(g);
        }
    }
    CloseClipboard();
    ok
}

/// "Copy" on a screenshot's notification: the picture of the file goes on the clipboard again. Not for the bar's thread.
pub(crate) fn copy_file(path: &std::path::Path) -> bool {
    let Some((bytes, (px, w, h))) = own_bytes(path).ok().and_then(|b| decoded(&b).map(|p| (b, p))) else { return false };
    let png = bytes.starts_with(b"\x89PNG").then_some(bytes);
    // SAFETY: a bitmap of our own, deleted once.
    unsafe {
        let bmp = snip::bitmap_of(&px, w, h);
        drop(px);
        let ok = !bmp.is_null() && to_clipboard(bmp, png);
        DeleteObject(bmp);
        ok
    }
}

/// The bytes of a file in a folder anybody of the user's may write to. The bar can read more than the user: a link put in the file's
/// place must not lead it to a picture of somebody else's, so what was opened has to be the very file of that name. (`trust::plain`
/// refuses OneDrive's files too, whose placeholders are no links.)
fn own_bytes(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    use std::{io::Read, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}};
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, GetFileInformationByHandle};
    let id = |f: &std::fs::File| {
        // SAFETY: a plain query about an open file into a local struct.
        let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { zeroed() };
        (unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) } != 0).then_some((i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow))
    };
    let (file, itself) = (std::fs::File::open(path)?, std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?);
    // that looked at the last name only. A junction in a folder above leads elsewhere: what is found there has to be the user's own
    // (a folder of theirs moved to another drive by a junction still copies)
    let root: PathBuf = path.components().take_while(|c| matches!(c, std::path::Component::Prefix(_) | std::path::Component::RootDir)).collect();
    let straight = path.strip_prefix(&root).is_ok_and(|rest| winrust_common::trust::lands_at(&file, &root, rest));
    if id(&file).is_none() || id(&file) != id(&itself) || !(straight || winrust_common::trust::own(&file)) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let mut bytes = Vec::new();
    file.take(PICTURE_MOST).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// More bytes than this, or more pixels than a quarter of it, is no screenshot.
const PICTURE_MOST: u64 = 1 << 30;

/// The opaque pixels of a picture file of any format Windows reads.
fn decoded(bytes: &[u8]) -> Option<(Vec<u32>, i32, i32)> {
    use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand};
    // SAFETY: the decoder reads `bytes`, which outlive it, and writes into a buffer of the size and the stride given.
    unsafe {
        let f = wic()?;
        let stream = f.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = f.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > PICTURE_MOST / 4 {
            return None;
        }
        let conv = f.CreateFormatConverter().ok()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
        let mut px = vec![0u32; w as usize * h as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr().cast::<u8>(), px.len() * 4)).ok()?;
        px.iter_mut().for_each(|p| *p |= 0xff00_0000);
        Some((px, w as i32, h as i32))
    }
}

/// The snip tool finished (or failed): the notifications say so. Runs on the bar's thread.
pub(crate) unsafe fn clip_notice(bar: HWND) {
    let _ = bar;
    snip::tell();
}

/// PrtSc pressed (`window`: with Alt, only the window in front): take the screenshot; a notification says it was saved.
pub(crate) unsafe fn screenshot_notice(bar: HWND, window: bool) {
    let _ = bar;
    match if window { window_shot() } else { screenshot() } {
        Some((s, size)) => {
            match &s.lost {
                Some(dir) => notify::screenshot_unsaved(dir),
                None => notify::screenshot_done(s.saved.then_some(s.name.as_str()), Some(size), s.copied, None),
            }
        }
        None => notify::screenshot_failed(),
    }
}

#[cfg(test)]
mod tests {
    fn icacls(f: &std::path::Path, args: &[&str]) {
        let o = winrust_common::system::tool("icacls").arg(f).args(args).output().unwrap();
        assert!(o.status.success(), "icacls {args:?}: {}", String::from_utf8_lossy(&o.stdout));
    }

    // only on files of a temp folder
    #[test]
    fn saving_settings_replaces_a_file_someone_else_could_write() {
        let dir = std::env::temp_dir().join(format!("winrust-shotcfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if winrust_common::proc::elevated() {
            // as %ProgramData%: what an administrator makes here is the administrators' alone
            icacls(&dir, &["/reset"]); // the temp folder of GitHub's runners gives the user rights that are not inherited
            icacls(&dir, &["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F", "*S-1-5-18:(OI)(CI)F"]);
        } else {
            // the temp folder may let other accounts write (sandboxes add theirs): here it is the user's alone
            let me = String::from_utf8_lossy(&winrust_common::system::tool("whoami").output().unwrap().stdout).trim().to_string();
            icacls(&dir, &["/inheritance:r", "/grant:r", &format!("{me}:(OI)(CI)F")]);
        }
        let f = dir.join("shot.txt");
        std::fs::write(&f, "url = https://planted.test/u\r\n").unwrap();
        icacls(&f, &["/grant", "*S-1-1-0:(F)"]);
        assert!(super::foreign(&f));
        super::save(&f, "copy = 1\r\n").unwrap();
        assert!(!super::foreign(&f));
        assert_eq!(winrust_common::trust::read(&f).unwrap(), "copy = 1\r\n", "nothing of the planted file is kept");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_window_shot_keeps_to_what_is_on_a_screen() {
        let screen = [0, 0, 2560, 1080];
        assert_eq!(super::on_screen([100, 100, 900, 700], screen), Some([100, 100, 900, 700]));
        assert_eq!(super::on_screen([-8, -8, 2568, 1088], screen), Some(screen), "a maximized window sticks out of its monitor");
        assert_eq!(super::on_screen([3000, 0, 3500, 500], screen), None, "off every screen");
        assert_eq!(super::on_screen([100, 100, 100, 700], screen), None, "no width");
    }

    // only on files of a temp folder, and nothing goes on the clipboard
    #[test]
    fn a_saved_picture_is_read_back_as_it_was_and_a_link_in_its_place_is_not_followed() {
        let dir = std::env::temp_dir().join(format!("winrust-shot-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (f, link) = (dir.join("a.png"), dir.join("b.png"));
        let px: Vec<u32> = (0..12u32).map(|i| 0xff00_0000 | i * 0x0014_0a05).collect();
        std::thread::spawn({
            let (f, px) = (f.clone(), px.clone());
            // SAFETY: COM for the encoder on a thread of its own.
            move || unsafe {
                windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok().unwrap();
                winrust_ui::gfx::Gfx::new(1.0).unwrap().save_png(&f.to_string_lossy(), 4, 3, &px).unwrap();
            }
        })
        .join()
        .unwrap();
        assert_eq!(super::decoded(&super::own_bytes(&f).unwrap()), Some((px, 4, 3)));
        assert_eq!(super::decoded(b"no picture"), None);
        assert!(super::own_bytes(&dir.join("none.png")).is_err());
        // making a link needs a right the test may not have
        if std::os::windows::fs::symlink_file(&f, &link).is_ok() {
            assert_eq!(super::own_bytes(&link).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // only reads, a file of Windows' own reached through a junction of a temp folder
    #[test]
    fn a_junction_above_the_picture_does_not_lead_to_a_file_that_is_not_the_users() {
        let dir = std::env::temp_dir().join(format!("winrust-shot-junction-{}", std::process::id()));
        let _ = std::fs::remove_dir(dir.join("j"));
        std::fs::create_dir_all(dir.join("mine")).unwrap();
        let link = dir.join("j");
        let system = winrust_common::system::system32();
        let o = winrust_common::system::tool("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&system).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(super::own_bytes(&system.join("cmd.exe")).is_ok(), "no link on the way");
        let through = super::own_bytes(&link.join("cmd.exe"));
        std::fs::remove_dir(&link).unwrap(); // before anything can fail: a junction into Windows is not left in a temp folder
        assert_eq!(through.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        // the user's own file through a junction of their own is still theirs
        std::fs::write(dir.join("mine").join("a.png"), "x").unwrap();
        let o = winrust_common::system::tool("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(dir.join("mine")).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(super::own_bytes(&link.join("a.png")).unwrap(), b"x");
        std::fs::remove_dir(&link).unwrap(); // the junction first: nothing below is reached through it
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_shots_in_one_second_get_two_names() {
        let dir = std::env::temp_dir().join(format!("winrust-shot-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(super::free_name(&dir, "Screenshot a", "png"), "Screenshot a.png");
        std::fs::write(dir.join("Screenshot a.png"), b"x").unwrap();
        assert_eq!(super::free_name(&dir, "Screenshot a", "png"), "Screenshot a (2).png");
        std::fs::write(dir.join("Screenshot a (2).png"), b"x").unwrap();
        assert_eq!(super::free_name(&dir, "Screenshot a", "png"), "Screenshot a (3).png");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
