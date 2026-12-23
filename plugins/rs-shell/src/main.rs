// rs-shell              run as the user's shell: wallpaper, Run keys + Startup folders, topbar (restarted when it dies),
//                       explorer.exe as the fallback shell if topbar keeps dying
// rs-shell --enable     make it THIS user's shell (HKCU Winlogon\Shell; other users and the system are untouched)
// rs-shell --disable    back to the normal shell (deletes that one value)
// rs-shell --dry-run    print what it would start, change nothing
// rs-shell --overlay    run NEXT TO explorer.exe (it stays the shell): topbar + desktop + keep the bar alive. Started at logon by the "rs-overlay" scheduled task (HKCU Run as the fallback).
// Put it next to topbar.exe. Recovery from a black screen: Ctrl+Alt+Del -> Task Manager -> run explorer.exe,
// then `rs-shell --disable`; or sign in as another admin and run `reg delete` on the key printed by --enable.
// Also: starts `rust-explorer.exe --desktop` (desktop icons), Win+D = show desktop / bring the windows back (winrust-common),
// Win+E = file manager (rust-explorer.exe if next to us). Put rust-explorer.exe next to rs-shell.exe.
// shortcuts: Win+D only minimizes ordinary top-level windows (no per-monitor / virtual-desktop logic),
// Run/Startup entries are started through `cmd /c start` (Task Manager's disabled list in StartupApproved is honoured; no
// RunOnce, no startup-delay rules), topbar's "open" still shells out to explorer.exe for /select; upgrade when those matter.
use std::{collections::{HashMap, HashSet}, os::windows::process::CommandExt, path::PathBuf, process::Command, ptr, thread, time::{Duration, Instant}};
use windows_sys::{core::BOOL, Win32::{Foundation::{HWND, LPARAM, RECT}, UI::{Input::KeyboardAndMouse::{MOD_NOREPEAT, MOD_WIN, RegisterHotKey}, WindowsAndMessaging::*}}};
use winrust_common::reg;

const WINLOGON: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const NO_WINDOW: u32 = 0x0800_0000;

/// A Command with null std handles. After FreeConsole() the shell has no valid ones, and spawn() inheriting
/// them fails with "The handle is invalid" (this broke every start the first time).
fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c
}

fn reg(args: &[&str]) -> Option<String> {
    let o = winrust_common::system::tool("reg").args(args).creation_flags(NO_WINDOW).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

type Values = [(String, u32, Vec<u8>)];

/// (value name, command) pairs of a Run key's values (`reg::values`); empty commands are left out.
fn parse_run_named(vals: &Values) -> Vec<(String, String)> {
    vals.iter().filter_map(|(n, ty, b)| Some((n.clone(), reg::text(*ty, b)?.trim().to_string())).filter(|(_, v)| !v.is_empty())).collect()
}

/// Names (lowercase) the user turned off in Task Manager's Startup tab: under StartupApproved each entry is a
/// REG_BINARY whose first byte is even when enabled (02, 06) and odd when disabled (03, 07). Explorer skips those.
fn parse_disabled(vals: &Values) -> std::collections::HashSet<String> {
    vals.iter().filter(|(_, ty, b)| *ty == 3 && b.first().is_some_and(|f| f & 1 == 1)).map(|(n, _, _)| n.to_lowercase()).collect()
}

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// The command of the night light's Run entry (WinRust Settings' colour filter), when the filter is on (the value is emptied
/// when it is off) and the entry is not turned off in Task Manager.
fn night_light_cmd(run: &Values, approved: &Values) -> Option<String> {
    let off = parse_disabled(approved);
    parse_run_named(run).into_iter().find(|(n, _)| n.eq_ignore_ascii_case("WinRustNightLight") && !off.contains(&n.to_lowercase())).map(|(_, c)| c)
}

/// A Run command line as (exe, the rest of the line), %VARS% expanded in both; None when it is not an .exe we can tell apart
/// (scripts, URIs).
fn split_command(cmd: &str) -> Option<(String, String)> {
    let mut c = cmd.trim().to_string();
    while let Some(a) = c.find('%') {
        let b = c[a + 1..].find('%')?;
        let val = std::env::var(&c[a + 1..a + 1 + b]).ok()?;
        c = format!("{}{}{}", &c[..a], val, &c[a + b + 2..]);
    }
    let (path, rest) = match c.strip_prefix('"') {
        Some(rest) => { let (p, r) = rest.split_once('"')?; (p.to_string(), r.to_string()) }
        // ASCII lowercase: Unicode lowercase can change a character's length (U+0130), and the offset is used on `c` itself
        None => { let end = c.to_ascii_lowercase().find(".exe")? + 4; (c[..end].to_string(), c[end..].to_string()) }
    };
    path.to_lowercase().ends_with(".exe").then(|| (path, rest.trim().to_string()))
}

/// The exe a Run command line points at, %VARS% expanded; None when it is not an .exe we can tell apart (scripts, URIs).
fn exe_path(cmd: &str) -> Option<String> {
    split_command(cmd).map(|(exe, _)| exe)
}

/// Everything the shell should start at logon (commands for `cmd /c start ""`).
fn autostart() -> Vec<String> {
    let mut v = vec![];
    let off = |key: String| parse_disabled(&reg::values(&key));
    // each Run key with the StartupApproved list Task Manager keeps for it; 32-bit programs register under WOW6432Node
    let runs = [
        (r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run", format!(r"HKLM\{APPROVED}\Run")),
        (r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", format!(r"HKLM\{APPROVED}\Run32")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", format!(r"HKCU\{APPROVED}\Run")),
    ];
    for (key, approved) in runs {
        let disabled = off(approved);
        v.extend(parse_run_named(&reg::values(key)).into_iter().filter(|(n, _)| !disabled.contains(&n.to_lowercase())).map(|(_, c)| c));
    }
    let dirs = [
        (std::env::var("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup")), format!(r"HKCU\{APPROVED}\StartupFolder")),
        (std::env::var("ProgramData").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\StartUp")), format!(r"HKLM\{APPROVED}\StartupFolder")),
    ];
    for (d, approved) in dirs {
        let Ok(d) = d else { continue };
        let disabled = off(approved); // Startup folder items are listed by file name
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name == "desktop.ini" || disabled.contains(&name) { continue; }
            v.push(format!("\"{}\"", e.path().display()));
        }
    }
    // the same program in the 64- and 32-bit keys starts once
    let mut seen = std::collections::HashSet::new();
    v.retain(|c| seen.insert(c.to_lowercase()));
    v.retain(|c| !c.to_lowercase().contains("rs-shell")); // never start ourselves twice
    // topbar's own helper (reshell) is started from our folder below, not from the Run entry that points into Program Files
    v.retain(|c| !c.to_lowercase().contains(r"\topbar\"));
    // a Run entry whose exe is gone is skipped silently by explorer; `cmd /c start` would pop an error dialog (Rave did)
    v.retain(|c| exe_path(c).is_none_or(|p| std::path::Path::new(&p).exists()));
    v
}

use winrust_common::wide;

fn dir() -> PathBuf { std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default() }

/// An exe next to us, else the one the topbar plugin installed (the rust-explorer plugin keeps only its own files in its folder).
fn find_exe(name: &str) -> PathBuf {
    let own = dir().join(name);
    if own.exists() { return own; }
    winrust_common::system::program_files().join("topbar").join(name)
}

/// The bar's window exists and answers (see `proc::bar_responsive`): a hung bar has hidden the taskbar and does nothing, so
/// it must count as down. Every caller already waits for several failed looks in a row before it acts.
fn bar_up() -> bool { winrust_common::proc::bar_responsive() }

/// Starts the bar the way sign-in does: its logon task, which runs it elevated. The exe itself, with our normal rights, only
/// where there is no task (a Run-key install, user mode). false = it could not be started.
fn start_bar() -> bool {
    let task = quiet(winrust_common::system::tool_path("schtasks")).args(["/run", "/tn", "topbar"]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    let ok = task || quiet(find_exe("topbar.exe")).spawn().is_ok();
    log(&format!("topbar start (by its task: {task}) -> {ok}"));
    ok
}

/// Explorer is not the shell, so the dialogs it normally places (Windows' "How do you want to open this file?" chooser,
/// Properties, ...) can be created at (0,0) or off the monitor and get clipped (#191). Pull a shown top-level window back
/// inside its monitor when it sticks out. Small windows only, so a maximized or full-screen one is never touched.
unsafe fn keep_inside(h: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
    unsafe {
        if h.is_null() || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || IsZoomed(h) != 0 { return; }
        if GetAncestor(h, GA_ROOT) != h { return; } // top-level only: a child's rectangle is relative to its parent
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut r) == 0 || r.right <= r.left || r.bottom <= r.top { return; }
        // not on any monitor at all = parked there on purpose; a tool or no-activate window (bars, popups sliding in) is no dialog
        if MonitorFromWindow(h, MONITOR_DEFAULTTONULL).is_null() { return; }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 { return; }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return; }
        let a = mi.rcWork;
        if r.right - r.left > a.right - a.left || r.bottom - r.top > a.bottom - a.top { return; } // bigger than the screen: not a stray dialog
        let x = r.left.min(a.right - (r.right - r.left)).max(a.left);
        let y = r.top.min(a.bottom - (r.bottom - r.top)).max(a.top);
        if (x, y) != (r.left, r.top) {
            SetWindowPos(h, ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Keeps stray dialogs on screen for sessions without Explorer. A WinEvent hook, not a poll: nothing runs until a window
/// shows, and only that window is looked at. Installed on its own thread, which pumps the messages the hook needs.
fn watch_stray_windows() {
    use windows_sys::Win32::UI::Accessibility::SetWinEventHook;
    unsafe extern "system" fn on_show(_hook: *mut std::ffi::c_void, _event: u32, h: HWND, id_object: i32, id_child: i32, _thread: u32, _time: u32) {
        if id_object == OBJID_WINDOW && id_child == CHILDID_SELF as i32 { unsafe { keep_inside(h) }; }
    }
    thread::spawn(|| unsafe {
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, ptr::null_mut(), Some(on_show), 0, 0, WINEVENT_OUTOFCONTEXT);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, ptr::null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    });
}

/// A minimized window left on screen (or minimized before the hide setting was applied) shows as a caption stub on
/// the desktop: park it where Windows itself parks hidden minimized windows.
unsafe extern "system" fn park(h: HWND, _: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(h) != 0 && IsIconic(h) != 0 {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            if r.left > -30000 { SetWindowPos(h, ptr::null_mut(), -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
        }
        1
    }
}

/// GDI+ decodes any format it knows and saves a BMP (what the desktop paints without explorer's transcoder).
fn to_bmp(src: &str, dst: &std::path::Path) {
    use windows_sys::{core::GUID, Win32::Graphics::GdiPlus::*};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    const BMP: GUID = GUID { data1: 0x557C_F400, data2: 0x1A04, data3: 0x11D3, data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E] }; // image/bmp encoder
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &input, ptr::null_mut()) != 0 {
            return;
        }
        let mut img = ptr::null_mut();
        if GdipLoadImageFromFile(wide(src).as_ptr(), &mut img) == 0 {
            GdipSaveImageToFile(img, wide(&dst.to_string_lossy()).as_ptr(), &BMP, ptr::null());
            GdipDisposeImage(img);
        }
        GdiplusShutdown(token);
    }
}

/// HKCU\Control Panel\Desktop\WallPaper through the registry API: `reg query` prints in the OEM code page, which garbled
/// non-ASCII paths (a Cyrillic user name), and REG_EXPAND_SZ came back unexpanded.
fn wallpaper_value() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW};
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(r"Control Panel\Desktop").as_ptr(), wide("WallPaper").as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    if r != 0 { return None; }
    buf.truncate((len as usize / 2).saturating_sub(1));
    Some(String::from_utf16_lossy(&buf)).filter(|s| !s.trim().is_empty())
}

/// The picture to show: the WallPaper value, else Explorer's own decoded copy (Spotlight, slideshow and a moved or deleted
/// source still leave it). None = a solid colour.
fn wallpaper_source() -> Option<PathBuf> {
    let transcoded = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"));
    wallpaper_value().map(PathBuf::from).into_iter().chain(transcoded).find(|p| p.is_file())
}

/// Makes %LOCALAPPDATA%\rs-shell\wallpaper.bmp (what the rust-explorer desktop paints) and returns the file to show.
/// A failed conversion leaves no stale or missing path behind: the old code then pointed Windows at a file that did not
/// exist, and the desktop went black until the next reboot (#108, #111).
fn wallpaper_bmp() -> Option<PathBuf> {
    // one conversion at a time: run_shell converts on a thread and again four seconds later, and two GdiplusStartup /
    // GdiplusShutdown pairs and two writers of the same file must not overlap (the second then finds the file current and skips)
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let src = wallpaper_source()?;
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("bmp")) {
        let _ = std::fs::remove_file(bmp_copy()?); // the desktop must not keep painting an old conversion
        let _ = std::fs::copy(&src, bmp_copy()?);
        return Some(src);
    }
    let bmp = bmp_copy()?;
    let modified = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if !bmp.is_file() || modified(&bmp) < modified(&src) {
        let _ = std::fs::create_dir_all(bmp.parent()?);
        let _ = std::fs::remove_file(&bmp);
        to_bmp(&src.to_string_lossy(), &bmp);
    }
    bmp.is_file().then_some(bmp)
}

/// `rs-shell --wallpaper`: the rust-explorer desktop asks for a new BMP after the wallpaper changed (Settings, the Photo
/// viewer). The old conversion goes first: the new picture may be older than it, and `wallpaper_bmp` would keep it.
fn refresh_wallpaper() {
    if let Some(bmp) = bmp_copy() { let _ = std::fs::remove_file(bmp); }
    let _ = wallpaper_bmp();
}

fn bmp_copy() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("rs-shell").join("wallpaper.bmp"))
}

/// Shell mode only: without explorer's transcoder the system desktop paints only BMP. Next to Explorer (`--overlay`) the
/// system wallpaper is never touched: Explorer shows the original itself.
fn set_wallpaper() {
    let Some(path) = wallpaper_bmp() else { return };
    unsafe { SystemParametersInfoW(0x14, 0, wide(&path.to_string_lossy()).as_ptr() as _, 0) }; // SPI_SETDESKWALLPAPER
}

/// Appends a line to %LOCALAPPDATA%\rs-shell\log.txt: a shell has no console, so this is the only way to see what it did.
fn log(msg: &str) {
    use std::io::Write;
    let Ok(base) = std::env::var("LOCALAPPDATA") else { return };
    let dir = PathBuf::from(base).join("rs-shell");
    let _ = std::fs::create_dir_all(&dir);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("log.txt")) { let _ = writeln!(f, "[{t}] {msg}"); }
}

/// Whether a Winlogon `Shell` value points to `rs-shell.exe` directly (plain, quoted, or 8.3 short path).
fn is_rs_shell_value(shell: Option<&str>) -> bool {
    shell.is_some_and(|s| s.trim().trim_matches('"').to_ascii_lowercase().ends_with("rs-shell.exe"))
}

/// Whether Windows is configured to start `rs-shell.exe` directly as the shell (HKCU overrides HKLM).
fn winlogon_is_rs_shell() -> bool {
    const WL: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
    let shell = reg::get_text(&format!(r"HKCU\{WL}"), "Shell").or_else(|| reg::get_text(&format!(r"HKLM\{WL}"), "Shell"));
    is_rs_shell_value(shell.as_deref())
}

/// Process-lifetime single-instance guard (`Local\rs-shell-single`) so shell mode and `--overlay` never run side by side.
struct SingleGuard(windows_sys::Win32::Foundation::HANDLE);

impl Drop for SingleGuard {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

fn acquire_single_instance() -> Option<SingleGuard> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    };
    unsafe {
        let h = CreateMutexW(ptr::null(), 0, wide("Local\\rs-shell-single").as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(SingleGuard(h))
    }
}

fn run_shell() {
    unsafe { windows_sys::Win32::System::Console::FreeConsole() };
    let Some(_guard) = acquire_single_instance() else {
        log("start skipped: rs-shell is already running");
        return;
    };
    log("start");
    watch_stray_windows(); // Explorer is gone here: keep its dialogs (the "open this file" chooser) on screen (#191)
    // without explorer a minimized window is drawn as a little caption stub on the desktop (apps started with
    // --minimized left grey rectangles over the icons): hide them, the bar lists the windows anyway
    let mut mm = MINIMIZEDMETRICS { cbSize: size_of::<MINIMIZEDMETRICS>() as u32, iWidth: 0, iHorzGap: 0, iVertGap: 0, iArrange: ARW_HIDE };
    unsafe { SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, mm.cbSize, &mut mm as *mut _ as _, 0) };
    // the desktop is blank without explorer: repaint the user's wallpaper (again below, once the session has settled)
    thread::spawn(set_wallpaper); // the first conversion takes a second or two; do not hold up autostart
    // the desktop first: with no explorer the screen stays black until it is up (after upstream v0.8.7)
    let desktop = dir().join("rust-explorer.exe");
    // the rust-explorer desktop: class "Progman" (so Wallpaper Engine finds it), title "rs-desktop" (explorer's is "Program Manager")
    let desktop_up = || unsafe { !FindWindowW(wide("Progman").as_ptr(), wide("rs-desktop").as_ptr()).is_null() };
    log(&format!("desktop exe {} exists={} up={}", desktop.display(), desktop.exists(), desktop_up()));
    if desktop.exists() && !desktop_up() { log(&format!("desktop spawn -> {:?}", quiet(&desktop).arg("--desktop").spawn().map(|_| ()))); }
    // UWP CoreWindow apps (Microsoft Store, etc.) time out with 0x80040905 without Explorer unless ShellAppRuntime is running
    let sar = winrust_common::system::system32().join("ShellAppRuntime.exe");
    if sar.is_file() && winrust_common::proc::pids("ShellAppRuntime.exe").is_empty() {
        log(&format!("ShellAppRuntime spawn -> {:?}", quiet(&sar).spawn().map(|_| ())));
    }
    let list = autostart();
    log(&format!("autostart: {} entries", list.len()));
    list.iter().for_each(|c| launch(c));
    thread::sleep(Duration::from_secs(4)); // topbar may already have been started by its own Run entry
    set_wallpaper();
    // no bar yet: start it and its hotkey helper
    if !bar_up() { start_bar(); }
    let hotkeys = find_exe("reshell.exe"); // lives in topbar's folder, not ours
    if hotkeys.exists() { log(&format!("reshell spawn -> {:?}", quiet(&hotkeys).spawn().map(|_| ()))); }
    // the supervisor runs on its own thread; this one owns the hotkeys (RegisterHotKey needs the thread's message loop)
    thread::spawn(supervise);
    hotkey_loop();
}

/// Starts one autostart entry. An .exe is started the way Explorer starts a Run value: CreateProcess on the exe, the rest of the
/// line as its arguments. Through `cmd /c start` an unquoted path with spaces ran "C:\Program", and & or | in the value were
/// commands for cmd. Shortcuts, scripts and anything else still go through start (Startup folder entries are quoted paths).
fn launch(c: &str) {
    let r = match split_command(c) {
        Some((exe, rest)) => { let mut p = quiet(exe); if !rest.is_empty() { p.raw_arg(rest); } p.spawn() }
        None => quiet(winrust_common::system::tool_path("cmd")).raw_arg(format!("/c start \"\" {c}")).creation_flags(NO_WINDOW).spawn(),
    };
    log(&format!("start {c} -> {:?}", r.map(|_| ())));
}

/// Win+D (show desktop) and Win+E (file manager) for sessions where Explorer is not the shell. Never returns.
fn hotkey_loop() {
    unsafe {
        RegisterHotKey(ptr::null_mut(), 1, MOD_WIN | MOD_NOREPEAT, 'D' as u32);
        RegisterHotKey(ptr::null_mut(), 2, MOD_WIN | MOD_NOREPEAT, 'E' as u32);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, ptr::null_mut(), 0, 0) > 0 {
            // the Shortcuts page of the settings may have given either key to something else (the bar's hook takes it then) or to nothing
            let moved = |vk: char| winrust_common::keys::Keys::read().not_default(vk as u32, winrust_common::keys::WIN);
            match (m.message == WM_HOTKEY).then_some(m.wParam) {
                Some(1) if moved('D') => {}
                Some(2) if moved('E') => {}
                Some(1) => winrust_common::desktop::toggle_shortcut(),
                Some(2) => { let fm = dir().join("rust-explorer.exe"); let _ = quiet(if fm.exists() { fm } else { winrust_common::proc::system_explorer() }).spawn(); }
                _ => {}
            }
        }
    }
}

/// What `topbar.exe` is asked when the bar is given up for good: the taskbar back, and every window the bar hid for its own
/// desktops shown (a plain `--restore` leaves them hidden for the next bar, which takes them back onto their desktops).
const GIVE_BACK: [&str; 2] = ["--restore", "--show-hidden"];

/// How long a DCOM-launched `explorer.exe /factory,... -Embedding` host must stay without any visible window before reaping.
const COM_HOST_IDLE: Duration = Duration::from_secs(15);

/// Tracks DCOM-launched Explorer COM hosts and returns PIDs that stayed idle with no visible windows past [`COM_HOST_IDLE`].
#[derive(Default)]
struct ComHostReaper {
    idle_since: HashMap<u32, Instant>,
}

impl ComHostReaper {
    fn tick(&mut self, now: Instant, enabled: bool, candidates: &[(u32, bool)]) -> Vec<u32> {
        if !enabled {
            self.idle_since.clear();
            return Vec::new();
        }
        self.idle_since.retain(|pid, _| candidates.iter().any(|&(c, _)| c == *pid));
        let mut reap = Vec::new();
        for &(pid, has_visible) in candidates {
            if has_visible {
                self.idle_since.remove(&pid);
                continue;
            }
            let since = *self.idle_since.entry(pid).or_insert(now);
            if now.saturating_duration_since(since) >= COM_HOST_IDLE {
                self.idle_since.remove(&pid);
                reap.push(pid);
            }
        }
        reap
    }
}

/// Process IDs that currently own at least one visible top-level window (including minimized windows).
fn pids_with_visible_windows() -> HashSet<u32> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(h) } != 0 {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, &mut pid) };
            if pid != 0 {
                unsafe { (*(l as *mut HashSet<u32>)).insert(pid) };
            }
        }
        1
    }
    let mut set = HashSet::new();
    unsafe { EnumWindows(Some(cb), &mut set as *mut _ as LPARAM) };
    set
}

/// Ends idle `explorer.exe /factory,... -Embedding` hosts left behind by external apps once they hold no visible windows.
fn reap_idle_com_hosts(reaper: &mut ComHostReaper) {
    let enabled = !winrust_common::settings::explorer_lent() && !winrust_common::settings::explorer_shell();
    if !enabled {
        reaper.tick(Instant::now(), false, &[]);
        return;
    }
    let hosts = winrust_common::proc::com_host_explorers();
    if hosts.is_empty() {
        reaper.tick(Instant::now(), true, &[]);
        return;
    }
    let visible = pids_with_visible_windows();
    let candidates: Vec<(u32, bool)> = hosts.into_iter().map(|pid| (pid, visible.contains(&pid))).collect();
    for pid in reaper.tick(Instant::now(), true, &candidates) {
        winrust_common::proc::kill(pid);
        log(&format!("idle explorer COM host stopped: pid={pid}"));
    }
}

/// Keeps topbar alive; if it will not stay up, hands the session to explorer.exe and ends the shell.
fn supervise() {
    let (mut starts, mut since, mut misses) = (0, Instant::now(), 0);
    let (mut com_reaper, mut com_tick) = (ComHostReaper::default(), 0u8);
    loop {
        unsafe { EnumWindows(Some(park), 0) };
        com_tick = (com_tick + 1) % 3;
        if com_tick == 0 {
            reap_idle_com_hosts(&mut com_reaper);
        }
        if bar_up() { misses = 0; } else { misses += 1; }
        if misses >= 6 { // ~6 s: the loop ticks every second now
            if since.elapsed() > Duration::from_secs(120) { (starts, since) = (0, Instant::now()); }
            starts += 1;
            if starts > 3 || !start_bar() {
                // topbar will not stay up: hand the session to explorer so the user is never left with nothing (and the windows
                // the bar hid for its own desktops come back: Explorer cannot reach them)
                let _ = quiet(find_exe("topbar.exe")).args(GIVE_BACK).creation_flags(NO_WINDOW).status();
                // %SystemRoot%\explorer.exe, not whatever "explorer.exe" a folder earlier on PATH supplies
                let _ = winrust_common::proc::start_shell_explorer();
                std::process::exit(0);
            }
            misses = 0;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// `rs-shell --overlay`: runs next to explorer.exe, which stays the real shell (Win+D / Win+E / wallpaper / Run keys are
/// its job). Starts topbar and the rust-explorer desktop on top of it and keeps the bar alive. Started from the user's
/// Run key, so it can live in a folder the user owns (Windows stopped starting our own shell at logon).
/// The rust-explorer plugin's "replace Explorer" switch (HKCU\Software\rs-shell\ReplaceExplorer = 1), unless the native desktop mode
/// below is on: that one wins.
fn replace_on() -> bool {
    DesktopPolicy::current().replace
}

/// Wallpaper engines and desktop organisers need Explorer's own desktop, not a second Progman painted over it. HKCU\Software\rs-shell\
/// NativeDesktop = 1 (a DWORD, set by hand; nothing in WinRust writes it) overrides replacing Explorer AND keeps our desktop from
/// starting: Explorer alone would still leave two desktops fighting for the screen. docs/native-desktop.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DesktopPolicy {
    replace: bool,
    custom_desktop: bool,
}

impl DesktopPolicy {
    fn new(replace: bool, native: bool) -> Self {
        Self { replace: replace && !native, custom_desktop: !native }
    }

    fn current() -> Self {
        let get = |name| winrust_common::reg::get_dword(r"HKCU\Software\rs-shell", name) == Some(1);
        Self::new(get("ReplaceExplorer"), get("NativeDesktop"))
    }
}

/// Ends the Explorer that runs as the shell (started without arguments). Folder windows (started with a path) and the COM
/// host (`/factory ... -Embedding`) are other explorer.exe processes and keep running.
fn kill_shell_explorer() -> bool {
    let n = winrust_common::proc::kill_shell_explorers();
    log(&format!("explorer shell stopped: {n}"));
    n > 0
}

/// How long after the overlay starts Explorer may be ended even without the markers below: newer Windows builds (26300)
/// no longer write them, and the overlay then waited forever. Explorer gets through the autostart well within this.
const AUTOSTART_GRACE: Duration = Duration::from_secs(90);

/// How long Explorer must have started no new program before it may go. It starts the autostart one program at a time and
/// waits up to 30 s for each GUI app to become idle (`WaitForInputIdle`), so a shorter pause does not mean the pass is over:
/// 35 s covers that wait and the gap between the Run keys and the Startup folder (#1296).
const AUTOSTART_QUIET: Duration = Duration::from_secs(35);

/// Explorer's key for this session, under HKCU.
fn session_info() -> String {
    let mut sid = 0;
    unsafe { windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut sid) };
    format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{sid}")
}

fn session_value(name: &str) -> bool {
    winrust_common::reg::exists(&format!(r"HKCU\{}\{name}", session_info()), None)
}

/// Writes a volatile key in this session's Explorer key: it must be gone at the next sign-in.
fn mark_session_value(name: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_VOLATILE, RegCloseKey, RegCreateKeyExW};
    let key = wide(&format!(r"{}\{name}", session_info()));
    let mut h = ptr::null_mut();
    let rc = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, ptr::null(), REG_OPTION_VOLATILE, KEY_WRITE, ptr::null(), &mut h, ptr::null_mut()) };
    if rc == 0 { unsafe { RegCloseKey(h) }; } else { log(&format!("session marker {name} not written: {rc}")); }
}

/// Our own marker, written after the overlay has ended Explorer and started what it missed. A later overlay start in the same
/// session must not reopen programs the user closed.
const HANDLED: &str = "WinRustAutostartDone";

/// True once Explorer has begun this session's Run keys and Startup folder. Explorer writes each marker just before its pass,
/// not after it (StartupHasBeenRun 30 ms before the first Startup folder app), so the markers say nothing about the programs
/// running: they only tell, at our start, whether Explorer had already got that far.
fn startup_run() -> bool {
    // read in place: it started two reg.exe processes each time
    ["RunStuffHasBeenRun", "StartupHasBeenRun"].iter().all(|n| session_value(n))
}

/// Extracts the local target `.exe` path from a Windows `.lnk` (MS-SHLLINK) binary's LinkInfo block, if present.
/// Combines LocalBasePath with CommonPathSuffix (preferring Unicode offsets when LinkInfoHeaderSize >= 0x24).
fn parse_lnk_target(bytes: &[u8]) -> Option<String> {
    const CLSID: [u8; 16] = [0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46];
    let u16_le = |o: usize| bytes.get(o..o.checked_add(2)?).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_le = |o: usize| bytes.get(o..o.checked_add(4)?).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if u32_le(0)? != 0x4C || bytes.get(4..20)? != CLSID { return None; }
    let flags = u32_le(0x14)?;
    let mut pos = 76usize;
    if flags & 0x01 != 0 {
        let id_len = u16_le(pos)? as usize;
        pos = pos.checked_add(2)?.checked_add(id_len)?;
    }
    if flags & 0x02 == 0 { return None; }
    let info_size = u32_le(pos)? as usize;
    let hdr_size = u32_le(pos.checked_add(4)?)? as usize;
    let info_flags = u32_le(pos.checked_add(8)?)?;
    if hdr_size < 0x1C || info_size < hdr_size || info_flags & 1 == 0 { return None; }
    let info_end = pos.checked_add(info_size)?.min(bytes.len());
    let read_utf16 = |off_field: usize| -> Option<String> {
        let off = u32_le(pos.checked_add(off_field)?)? as usize;
        let start = pos.checked_add(off)?;
        if off == 0 || start >= info_end { return None; }
        let units: Vec<u16> = bytes[start..info_end]
            .as_chunks::<2>().0.iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&u| u != 0)
            .collect();
        Some(String::from_utf16_lossy(&units))
    };
    let read_ansi = |off_field: usize| -> Option<String> {
        let off = u32_le(pos.checked_add(off_field)?)? as usize;
        let start = pos.checked_add(off)?;
        if off == 0 || start >= info_end { return None; }
        let slice = &bytes[start..info_end];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        Some(String::from_utf8_lossy(&slice[..end]).into_owned())
    };
    let join_suffix = |mut base: String, suffix: Option<String>| -> String {
        if let Some(s) = suffix.filter(|s| !s.is_empty()) {
            if !base.ends_with(['\\', '/']) && !s.starts_with(['\\', '/']) {
                base.push('\\');
            }
            base.push_str(&s);
        }
        base
    };
    let path = if hdr_size >= 0x24 {
        read_utf16(0x1C).map(|b| join_suffix(b, read_utf16(0x20)))
    } else {
        None
    };
    // shortcut: ANSI LinkInfo without Unicode offsets is read as lossy UTF-8; non-ASCII Windows shortcuts normally write Unicode offsets
    let path = path.or_else(|| read_ansi(0x10).map(|b| join_suffix(b, read_ansi(0x18))))?;
    path.to_ascii_lowercase().ends_with(".exe").then_some(path)
}

/// Reads the target exe file name (lowercase) of a `.lnk` shortcut, if it points to a local `.exe`.
fn lnk_target_name(cmd: &str) -> Option<String> {
    let raw = cmd.trim().trim_matches('"');
    if !raw.to_ascii_lowercase().ends_with(".lnk") { return None; }
    let bytes = std::fs::read(raw).ok()?;
    let target = parse_lnk_target(&bytes)?;
    target.rsplit(['\\', '/']).next().filter(|n| !n.is_empty()).map(str::to_lowercase)
}

/// What Explorer's autostart should leave running: the exe names (lowercase) of the entries we can recognise (also a Startup
/// folder shortcut to a local exe), and how many we cannot (scripts, URIs, Store shortcuts).
fn expected_autostart(list: &[String]) -> (Vec<String>, usize) {
    // Script hosts and command shells run their script and quit at once: waiting for them to stay up would hold Explorer
    // until the grace time when Explorer writes no session markers.
    let transient = |name: &str| matches!(name, "wscript.exe" | "cscript.exe" | "mshta.exe" | "cmd.exe" | "powershell.exe" | "pwsh.exe");
    let exes: Vec<String> = list
        .iter()
        .filter_map(|c| {
            // Squirrel apps (Discord, Slack...) autostart as `Update.exe --processStart "App.exe"`: Update.exe quits at once,
            // the app is what keeps running
            let lc = c.to_lowercase();
            let name = if let Some(i) = lc.find("--processstart") {
                let app = c[i + "--processstart".len()..].trim_start().trim_start_matches('"');
                app.split(['"', ' ']).next().filter(|a| a.to_lowercase().ends_with(".exe")).map(str::to_lowercase)
            } else {
                exe_path(c).and_then(|p| std::path::Path::new(&p).file_name().map(|n| n.to_string_lossy().to_lowercase())).or_else(|| lnk_target_name(c))
            }?;
            (!transient(&name)).then_some(name)
        })
        .collect();
    let untracked = list.len() - exes.len();
    (exes, untracked)
}

/// Remembers every process seen running: a helper that starts and quits, or a program the user closed, stays counted as started.
fn record_running(seen: &mut HashSet<String>, running: &[(u32, String)]) {
    seen.extend(running.iter().map(|(_, n)| n.to_lowercase()));
}

/// The expected exes that have not been seen running.
fn missing_autostart<'a>(expected: &'a [String], seen: &HashSet<String>) -> Vec<&'a str> {
    expected.iter().filter(|e| !seen.contains(e.as_str())).map(String::as_str).collect()
}

/// Explorer may go once every program we expect is running and Explorer had its startup delay (~10 s; 30 s when there are
/// entries we cannot watch, such as Startup folder shortcuts, which it runs in the same pass), or the grace time ran out (an
/// app that starts and quits at once). Its markers do not end the wait: it writes them before its pass. In every case it
/// must have started nothing new for `quiet`: ending it in the middle of a pass loses the rest (#159, #1296).
fn may_end_explorer(since_start: Duration, all_running: bool, untracked: usize, quiet: Duration) -> bool {
    let settle = Duration::from_secs(if untracked > 0 { 30 } else { 15 });
    quiet >= AUTOSTART_QUIET && (since_start >= AUTOSTART_GRACE || (all_running && since_start >= settle))
}

/// Whether to start, after ending Explorer, what it did not: the first time this session, and only when it had not finished
/// its pass before we came (no markers yet at our start, or it started something while we watched).
fn fallback_allowed(handled: bool, markers_at_start: bool, explorer_started: bool) -> bool {
    !handled && (!markers_at_start || explorer_started)
}

/// The autostart entries with a recognisable exe that was never seen running. Entries without one are left out: they could start twice.
fn fallback_commands(list: &[String], seen: &HashSet<String>, relaunch: bool) -> Vec<String> {
    if !relaunch {
        return vec![];
    }
    list.iter()
        .filter(|c| {
            let (exe, _) = expected_autostart(std::slice::from_ref(*c));
            !exe.is_empty() && !missing_autostart(&exe, seen).is_empty()
        })
        .cloned()
        .collect()
}

/// When Explorer last started a program: `kids` are its children now, `seen` the ones of the last look. Returns the
/// new `last` (now if a child is new) and keeps `kids` as the next `seen`.
fn last_start(seen: &mut Vec<u32>, kids: Vec<u32>, last: Instant, now: Instant) -> Instant {
    let new = kids.iter().any(|k| !seen.contains(k));
    *seen = kids;
    if new { now } else { last }
}

/// Gives the user Explorer back (with a normal, not elevated, token: the shell must never run elevated).
fn start_shell_explorer() {
    let r = winrust_common::proc::start_shell_explorer();
    log(&format!("explorer shell started -> {:?}", r.map(|_| ())));
}

fn overlay() {
    unsafe { windows_sys::Win32::System::Console::FreeConsole() };
    if winlogon_is_rs_shell() {
        log("overlay skipped: Winlogon Shell is already rs-shell.exe");
        return;
    }
    let Some(_guard) = acquire_single_instance() else {
        log("overlay skipped: rs-shell is already running");
        return;
    };
    let replace = replace_on();
    log(&format!("overlay start (replace explorer: {replace})"));
    let policy = DesktopPolicy::current();
    if !policy.custom_desktop {
        log("native desktop mode: Explorer's desktop stays, ours is not started");
        if winrust_common::proc::shell_explorers().is_empty() { start_shell_explorer(); }
    }
    // Explorer kept as the shell: it must be up before the bar and our desktop (each waits for it too), or it never becomes the
    // shell; and the watch below must not count the waiting bar as one that keeps dying
    if !replace {
        let t = Instant::now();
        let ok = winrust_common::settings::wait_for_explorer(Duration::from_secs(45));
        log(&format!("explorer shell {} after {} s", if ok { "up" } else { "not up" }, t.elapsed().as_secs()));
    }
    if replace { watch_stray_windows(); } // Explorer is ended below: keep its dialogs on screen (#191)
    let wp = thread::spawn(wallpaper_bmp); // the BMP the desktop window paints; the system wallpaper stays Explorer's
    // the colour filter came up some 30 s after sign-in with the rest of the Run keys (or never, when Explorer went first):
    // started here at once. The helper allows one copy a session, so the Run key's later start quits.
    if let Some(c) = night_light_cmd(&reg::values(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"), &reg::values(&format!(r"HKCU\{APPROVED}\Run"))) { launch(&c); }
    if !bar_up() { start_bar(); }
    // Win+I / Win+E / Win+D live in reshell: its Run entry may be missing (another account's HKCU), and without it Explorer's own Win+I
    // fails once the shell is gone. A second copy exits at once (one hook per session).
    let hk = find_exe("reshell.exe");
    if hk.exists() { log(&format!("reshell spawn -> {:?}", quiet(&hk).spawn().map(|_| ()))); }
    let _ = wp.join(); // the BMP conversion (only on a fresh install or a new wallpaper) finishes before the desktop paints it
    let desktop = dir().join("rust-explorer.exe");
    let up = || unsafe { !FindWindowW(wide("Progman").as_ptr(), wide("rs-desktop").as_ptr()).is_null() };
    if policy.custom_desktop && desktop.exists() && !up() { log(&format!("desktop spawn -> {:?}", quiet(&desktop).arg("--desktop").spawn().map(|_| ()))); }
    if replace {
        // Explorer is being replaced: this thread watches, the main one owns Win+D / Win+E
        thread::spawn(move || overlay_watch(policy, desktop, up));
        hotkey_loop();
    } else {
        overlay_watch(policy, desktop, up);
    }
}

/// Keeps topbar and the desktop alive. With `replace` it also ends the shell Explorer once both are up, and gives it back
/// (so the user is never left without a shell) if the bar will not stay up.
fn overlay_watch(policy: DesktopPolicy, desktop: PathBuf, up: impl Fn() -> bool) {
    let replace = policy.replace;
    let mut native_retry = Instant::now();
    let (mut starts, mut misses, mut dmiss, mut stable, mut killed, mut orphan) = (0, 0, 0, 0, false, 0);
    let (began, mut started_at) = (Instant::now(), Instant::now());
    // newer builds write no markers: watch for the autostart programs themselves instead of always waiting the full grace
    let list = if replace { autostart() } else { vec![] };
    let (expected, untracked) = expected_autostart(&list);
    let handled = replace && session_value(HANDLED);
    let markers_at_start = replace && startup_run();
    if replace { log(&format!("autostart to wait for: {} exe(s) {:?}, {} other entr(ies)", expected.len(), expected, untracked)); }
    // what the shell Explorer has started so far, and when it last started something (Startup folder shortcuts and Store
    // apps' startup tasks are its children too, even though we cannot name them in advance)
    // (what runs already is not a start: `last` moves only when a new child shows up)
    let (mut kids, mut last) = (if replace { winrust_common::proc::children(&winrust_common::proc::shell_explorers()) } else { vec![] }, began);
    let mut seen = HashSet::new();
    let mut com_reaper = ComHostReaper::default();
    loop {
        thread::sleep(Duration::from_secs(3));
        // native desktop: the desktop is Explorer's, so it is brought back when it is gone (not at once: it may be restarting)
        if !policy.custom_desktop && native_retry.elapsed() >= Duration::from_secs(15) {
            native_retry = Instant::now();
            if winrust_common::proc::shell_explorers().is_empty() { start_shell_explorer(); }
        }
        if replace && !killed {
            // both our surfaces must be on screen before the system's one goes away
            stable = if bar_up() && up() { stable + 1 } else { 0 };
            record_running(&mut seen, &winrust_common::proc::list());
            let missing = missing_autostart(&expected, &seen);
            last = last_start(&mut kids, winrust_common::proc::children(&winrust_common::proc::shell_explorers()), last, Instant::now());
            if stable >= 3 && may_end_explorer(began.elapsed(), missing.is_empty(), untracked, last.elapsed()) {
                log(&format!("autostart done (markers: {}, after {} s, last start {} s ago, not running: {:?})", startup_run(), began.elapsed().as_secs(), last.elapsed().as_secs(), missing));
                killed = true;
                // Explorer may have been waiting in the middle of its pass: what it never reached is started here
                if kill_shell_explorer() {
                    let relaunch = fallback_allowed(handled, markers_at_start, last != began);
                    record_running(&mut seen, &winrust_common::proc::list());
                    for c in fallback_commands(&list, &seen, relaunch) {
                        log(&format!("autostart fallback: {c}"));
                        launch(&c);
                    }
                    mark_session_value(HANDLED);
                }
            }
        }
        // after we ended Explorer, a shell Explorer is back only because Settings needs it (common/src/settings.rs ends our
        // desktop for that and brings it back when Settings closes): a desktop raised under it leaves Store apps cloaked
        // asked only when the desktop is missing: a process snapshot plus a PEB read per explorer.exe every 3 s was for nothing
        // the marker first: Settings sets it before it ends our desktop, so the gap until Explorer shows up is covered too
        // Only the marker is a lend. A shell Explorer that is still there without it (the process that lent it died before its
        // cleanup, the marker went with it) is an orphan: after a few looks it is ended and the desktop comes back, or the user
        // would keep Explorer's taskbar under the bar and no desktop for good.
        if policy.custom_desktop && desktop.exists() && !up() && !winrust_common::settings::explorer_lent() {
            if replace && killed && !winrust_common::proc::shell_explorers().is_empty() {
                (orphan, dmiss) = (orphan + 1, 0);
                if orphan >= 3 { log("orphaned shell Explorer (no lend marker), ending it"); kill_shell_explorer(); orphan = 0; }
            } else {
                (orphan, dmiss) = (0, dmiss + 1);
            }
        } else {
            (orphan, dmiss) = (0, 0);
        }
        if replace && killed {
            reap_idle_com_hosts(&mut com_reaper);
        }
        if dmiss >= 2 { log(&format!("desktop respawn -> {:?}", quiet(&desktop).arg("--desktop").spawn().map(|_| ()))); dmiss = 0; }
        if bar_up() {
            misses = 0;
            // a bar that stayed up for a while was not "dying": failures days apart must not add up to giving the shell back
            if starts > 0 && started_at.elapsed() >= Duration::from_secs(600) { starts = 0; }
            continue;
        }
        misses += 1;
        if misses < 2 { continue; }
        starts += 1;
        started_at = Instant::now();
        if starts > 3 || !start_bar() {
            // the bar will not stay up: give the system's taskbar (and, if we ended it, Explorer) back and stop, with every
            // window the bar hid for its own desktops shown
            let _ = quiet(find_exe("topbar.exe")).args(GIVE_BACK).creation_flags(NO_WINDOW).status();
            if replace { start_shell_explorer(); }
            log("overlay: topbar keeps dying, system shell restored");
            return;
        }
        misses = 0;
    }
}

/// Windows will not start a shell from a folder the user can write to (a boot from %LOCALAPPDATA% fell back to explorer),
/// so the copy in Program Files is only a loader: it runs the real rs-shell from %LOCALAPPDATA%\plugin-launcher\bin, which
/// can be updated without admin. true = the user-folder shell took over (the loader must not run the shell logic as well).
/// A missing copy or one that dies within 3 s (it started nothing yet) leaves false: the loader then does the job itself.
fn bootstrap() -> bool {
    // an elevated loader must not run a binary that a normal process can replace: the Program Files copy only
    if winrust_common::proc::elevated() {
        return false;
    }
    let Ok(base) = std::env::var("LOCALAPPDATA") else { return false };
    let real = PathBuf::from(base).join(r"plugin-launcher\bin\rs-shell.exe");
    let me = std::env::current_exe().and_then(|p| p.canonicalize()).ok();
    let age = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    // an older user copy is a leftover (nothing writes there any more): the installed shell runs itself
    if !real.exists() || real.canonicalize().ok() == me || age(&real) < std::env::current_exe().ok().as_ref().and_then(age) {
        return false;
    }
    let t = Instant::now();
    match quiet(&real).spawn() {
        Ok(mut child) => {
            log(&format!("loader: started {}", real.display()));
            let _ = child.wait();
            t.elapsed() > Duration::from_secs(3)
        }
        Err(e) => {
            log(&format!("loader: cannot start {}: {e}", real.display()));
            false
        }
    }
}

fn main() {
    winrust_common::crash::install("rs-shell"); // a panic leaves its message in %LOCALAPPDATA%\WinRust\crash.log before the abort
    let a: Vec<String> = std::env::args().skip(1).collect();
    let code = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => { if !bootstrap() { run_shell(); } 0 }
        ["--overlay"] => { overlay(); 0 }
        ["--wallpaper"] => { refresh_wallpaper(); 0 }
        ["--dry-run"] => {
            println!("desktop policy: {:?}", DesktopPolicy::current());
            println!("wallpaper: {:?}", reg::get_text(r"HKCU\Control Panel\Desktop", "WallPaper"));
            autostart().iter().for_each(|c| println!("autostart: {c}"));
            println!("topbar: {} ({})", find_exe("topbar.exe").display(), if find_exe("topbar.exe").exists() { "found" } else { "MISSING" });
            println!("explorer ran this session's autostart: {}", startup_run());
            0
        }
        ["--enable"] => {
            let exe = std::env::current_exe().unwrap_or_default();
            if !find_exe("topbar.exe").exists() {
                eprintln!("refusing: topbar.exe is not next to {} (no bar = no way to launch anything)", exe.display());
                1
            } else if reg(&["add", WINLOGON, "/v", "Shell", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]).is_some() { // quoted: a path with spaces is a command line
                println!("done: you get rs-shell instead of explorer at the next sign-in.\nundo: rs-shell --disable   (or: reg delete \"{WINLOGON}\" /v Shell /f)");
                0
            } else { eprintln!("reg add failed"); 1 }
        }
        ["--disable"] => {
            // deleting a value that is not there is fine too
            let _ = reg(&["delete", WINLOGON, "/v", "Shell", "/f"]);
            println!("done: normal shell at the next sign-in");
            0
        }
        _ => { eprintln!("usage: rs-shell [--enable | --disable | --dry-run]"); 2 }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::{exe_path, may_end_explorer, to_bmp};
    use std::time::Duration;
    #[test]
    fn recognizes_rs_shell_as_winlogon_shell() {
        use super::is_rs_shell_value;
        assert!(is_rs_shell_value(Some(r"C:\PROGRA~1\rust-explorer\rs-shell.exe")));
        assert!(is_rs_shell_value(Some(r#""C:\Program Files\rust-explorer\rs-shell.exe""#)));
        assert!(is_rs_shell_value(Some("rs-shell.exe")));
        assert!(!is_rs_shell_value(Some("explorer.exe")));
        assert!(!is_rs_shell_value(None));
    }

    #[test]
    fn native_desktop_overrides_replacement_and_prevents_our_desktop() {
        use super::DesktopPolicy;
        for replace in [false, true] {
            assert_eq!(DesktopPolicy::new(replace, true), DesktopPolicy { replace: false, custom_desktop: false });
        }
        assert_eq!(DesktopPolicy::new(true, false), DesktopPolicy { replace: true, custom_desktop: true });
        assert_eq!(DesktopPolicy::new(false, false), DesktopPolicy { replace: false, custom_desktop: true });
    }
    #[test]
    fn converts_a_jpeg_to_bmp() {
        let src = r"C:\Windows\Web\Wallpaper\Windows\img0.jpg";
        if !std::path::Path::new(src).is_file() {
            return;
        }
        let dst = std::env::temp_dir().join("rs-shell-test.bmp");
        let _ = std::fs::remove_file(&dst);
        to_bmp(src, &dst);
        assert_eq!(&std::fs::read(&dst).unwrap()[..2], b"BM");
        let _ = std::fs::remove_file(dst);
    }
    #[test]
    fn ends_explorer_after_the_pass_or_grace() {
        let (s, q) = (Duration::from_secs, Duration::from_secs(35)); // q: Explorer has started nothing new for 35 s
        assert!(!may_end_explorer(s(40), false, 0, q)); // apps are still missing: only the grace time ends the wait
        assert!(may_end_explorer(s(90), false, 0, q)); // grace over, whatever is missing
        assert!(may_end_explorer(s(90), false, 3, q));
        // everything we watch is running: after Explorer's startup delay, longer with shortcuts we cannot watch
        assert!(!may_end_explorer(s(9), true, 0, q));
        assert!(may_end_explorer(s(15), true, 0, q));
        assert!(!may_end_explorer(s(20), true, 1, q));
        assert!(may_end_explorer(s(30), true, 1, q));
    }
    #[test]
    fn waits_while_explorer_still_starts_programs() {
        // #159, #1296: Explorer writes its markers before the Run entries and can wait 30 s for one app to become idle
        let s = Duration::from_secs;
        assert!(!may_end_explorer(s(20), true, 0, s(2)));
        assert!(!may_end_explorer(s(90), false, 0, s(2)));
        assert!(!may_end_explorer(s(40), true, 0, s(30)), "the slowest wait of Explorer's pass");
        assert!(may_end_explorer(s(40), true, 0, s(35)));
    }
    #[test]
    fn starts_what_explorer_never_reached_once_a_session() {
        use super::{fallback_allowed, fallback_commands};
        let list = [r"C:\a\x.exe".to_string(), r"C:\b\y.exe /bg".to_string(), r#""C:\Startup\z.lnk""#.to_string(), "script.bat".to_string()];
        let seen = std::collections::HashSet::from(["x.exe".to_string()]);
        assert_eq!(fallback_commands(&list, &seen, true), [r"C:\b\y.exe /bg".to_string()]);
        assert!(fallback_commands(&list, &seen, false).is_empty());
        assert!(fallback_allowed(false, false, false)); // sign-in, before Explorer's pass
        assert!(fallback_allowed(false, true, true)); // Explorer was in the middle of its pass
        assert!(!fallback_allowed(true, false, true)); // already handled this session
        assert!(!fallback_allowed(false, true, false)); // Explorer had finished before we started
    }
    #[test]
    fn notices_each_program_explorer_starts() {
        let t0 = std::time::Instant::now();
        let (t1, t2, t3) = (t0 + Duration::from_secs(3), t0 + Duration::from_secs(6), t0 + Duration::from_secs(9));
        let mut seen = vec![];
        assert_eq!(super::last_start(&mut seen, vec![10, 11], t0, t1), t1); // the first look: everything is new
        assert_eq!(super::last_start(&mut seen, vec![10, 11], t1, t2), t1); // nothing new
        assert_eq!(super::last_start(&mut seen, vec![11], t1, t2), t1); // one quit: still nothing new
        assert_eq!(super::last_start(&mut seen, vec![11, 12], t1, t3), t3); // a new one
    }
    #[test]
    fn watches_the_autostart_exes() {
        let list = [r#""C:\a b\Steam.exe" -silent"#.to_string(), r"C:\d\y.exe /background".to_string(), r#""C:\Users\u\Startup\x.lnk""#.to_string()];
        let (exes, untracked) = super::expected_autostart(&list);
        assert_eq!((exes.clone(), untracked), (vec!["steam.exe".to_string(), "y.exe".to_string()], 1));
        let mut seen = std::collections::HashSet::new();
        super::record_running(&mut seen, &[(1, "STEAM.EXE".to_string()), (2, "explorer.exe".to_string())]);
        assert_eq!(super::missing_autostart(&exes, &seen), ["y.exe"]);
        super::record_running(&mut seen, &[(3, "y.exe".to_string())]);
        // a helper that quit again before the next look stays counted as started: the fallback must not start it twice
        super::record_running(&mut seen, &[(2, "explorer.exe".to_string())]);
        assert!(super::missing_autostart(&exes, &seen).is_empty());
        // Squirrel: the app it starts, not Update.exe
        let sq = [r#"C:\Users\u\AppData\Local\Discord\Update.exe --processStart Discord.exe"#.to_string(), r#""C:\S\Update.exe" --processStart "slack.exe" --process-start-args "--startup""#.to_string()];
        assert_eq!(super::expected_autostart(&sq).0, ["discord.exe", "slack.exe"]);
        // script hosts and shells exit after their script: counted as untracked, not as apps that must keep running
        let scripts = [r#"wscript.exe "C:\x\a.vbs""#.to_string(), r#"powershell.exe -File C:\x\b.ps1"#.to_string(), r#""C:\Windows\System32\cmd.exe" /c C:\x\c.cmd"#.to_string()];
        assert_eq!(super::expected_autostart(&scripts), (vec![], 3));
    }
    #[test]
    fn finds_the_exe_in_run_commands() {
        assert_eq!(exe_path(r#""C:\a b\x.exe" --hidden"#).as_deref(), Some(r"C:\a b\x.exe"));
        assert_eq!(exe_path(r"C:\d\y.exe /background").as_deref(), Some(r"C:\d\y.exe"));
        assert_eq!(exe_path("script.bat"), None);
        // the line is cut after the exe: the rest is the exe's arguments, and a path with spaces is not cut at the first space
        assert_eq!(super::split_command(r#""C:\a b\x.exe" --hidden & calc"#), Some((r"C:\a b\x.exe".into(), "--hidden & calc".into())));
        assert_eq!(super::split_command(r"C:\Program Files\Foo\app.exe /min"), Some((r"C:\Program Files\Foo\app.exe".into(), "/min".into())));
        assert_eq!(super::split_command(r"C:\d\y.exe"), Some((r"C:\d\y.exe".into(), String::new())));
        assert_eq!(super::split_command("cmd /c script.bat"), None);
        // a character whose lowercase is longer (İ) before the .exe must not shift the cut
        assert_eq!(exe_path("C:\\İİ\\z.EXE /x").as_deref(), Some("C:\\İİ\\z.EXE"));
        assert!(exe_path(r"%windir%\system32\z.exe").unwrap().to_lowercase().ends_with(r"system32\z.exe"));
    }
    #[test]
    fn reads_run_values() {
        let sz = |n: &str, ty: u32, s: &str| (n.to_string(), ty, s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>());
        let vals = [sz("Foo", 1, "foo.exe --x"), sz("Bar", 2, "%APPDATA%\\bar.exe"), sz("Empty", 1, " "), ("Bin".into(), 3, vec![1, 2])];
        let named = super::parse_run_named(&vals);
        assert_eq!(named.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["foo.exe --x", "%APPDATA%\\bar.exe"]);
        assert_eq!(super::parse_run_named(&[sz("Steam Client", 1, "\"C:\\s\\steam.exe\" -silent")]), [("Steam Client".to_string(), "\"C:\\s\\steam.exe\" -silent".to_string())]);
    }
    #[test]
    fn the_night_light_starts_only_when_on_and_not_disabled() {
        let sz = |n: &str, s: &str| (n.to_string(), 1u32, s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
        let cmd = r#""C:\Program Files\rust-settings\rust-settings.exe" --nightlight"#;
        let run = [sz("Steam", "x.exe"), sz("WinRustNightLight", cmd)];
        assert_eq!(super::night_light_cmd(&run, &[]).as_deref(), Some(cmd));
        assert_eq!(super::night_light_cmd(&run, &[("WinRustNightLight".to_string(), 3, vec![3, 0, 0, 0])]), None, "off in Task Manager");
        assert_eq!(super::night_light_cmd(&[sz("WinRustNightLight", "")], &[]), None, "the filter is off");
    }
    #[test]
    fn reads_task_managers_disabled_entries() {
        let b = |n: &str, d: &[u8]| (n.to_string(), 3u32, d.to_vec());
        let out = [b("Discord", &[3, 0, 0, 0, 0x6A]), b("OneDrive", &[2, 0, 0, 0]), b("Spotify Web", &[7, 0, 0, 0, 0xFF]), b("Odd", &[6]), b("Junk", &[]), ("Sz".into(), 1, vec![3, 0])];
        let off = super::parse_disabled(&out);
        assert!(off.contains("discord") && off.contains("spotify web"));
        assert!(!off.contains("onedrive") && !off.contains("odd") && !off.contains("junk"));
    }
    #[test]
    fn parses_lnk_target_exe_from_link_info() {
        const CLSID: [u8; 16] = [0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46];
        // ANSI LocalBasePath + CommonPathSuffix
        let base = b"C:\\Program Files\\FxSound LLC\\FxSound\0";
        let suffix = b"FxSound.exe\0";
        let mut buf = vec![0u8; 76];
        buf[0..4].copy_from_slice(&76u32.to_le_bytes());
        buf[4..20].copy_from_slice(&CLSID);
        buf[0x14..0x18].copy_from_slice(&0x02u32.to_le_bytes());
        let hdr_size = 0x1Cu32;
        let suffix_off = hdr_size + base.len() as u32;
        let info_size = suffix_off + suffix.len() as u32;
        buf.extend_from_slice(&info_size.to_le_bytes());
        buf.extend_from_slice(&hdr_size.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        buf.extend_from_slice(&0u32.to_le_bytes()); // VolumeIDOffset
        buf.extend_from_slice(&hdr_size.to_le_bytes()); // LocalBasePathOffset
        buf.extend_from_slice(&0u32.to_le_bytes()); // CommonNetworkRelativeLinkOffset
        buf.extend_from_slice(&suffix_off.to_le_bytes()); // CommonPathSuffixOffset
        buf.extend_from_slice(base);
        buf.extend_from_slice(suffix);
        assert_eq!(super::parse_lnk_target(&buf).as_deref(), Some(r"C:\Program Files\FxSound LLC\FxSound\FxSound.exe"));
        // a Startup folder shortcut is waited for by the program it starts
        let lnk = std::env::temp_dir().join(format!("rs-shell-lnk-{}.lnk", std::process::id()));
        std::fs::write(&lnk, &buf).unwrap();
        assert_eq!(super::expected_autostart(&[format!("\"{}\"", lnk.display())]), (vec!["fxsound.exe".to_string()], 0));
        let _ = std::fs::remove_file(lnk);
        let mut bad = buf.clone();
        bad[4] = 0xFF;
        assert_eq!(super::parse_lnk_target(&bad), None);
        assert_eq!(super::parse_lnk_target(b"not a lnk"), None);
    }
    #[test]
    fn reaps_idle_explorer_com_hosts_only_after_idle_grace_with_no_visible_windows() {
        use std::time::{Duration, Instant};
        let mut r = super::ComHostReaper::default();
        let t0 = Instant::now();
        // Visible window: never reaped
        assert!(r.tick(t0, true, &[(100, true)]).is_empty());
        assert!(r.tick(t0 + Duration::from_secs(30), true, &[(100, true)]).is_empty());
        // Window goes away -> starts idle timer, not reaped before COM_HOST_IDLE
        assert!(r.tick(t0 + Duration::from_secs(31), true, &[(100, false)]).is_empty());
        assert!(r.tick(t0 + Duration::from_secs(45), true, &[(100, false)]).is_empty());
        // Another visible window resets the idle timer
        assert!(r.tick(t0 + Duration::from_secs(45), true, &[(100, true)]).is_empty());
        assert!(r.tick(t0 + Duration::from_secs(46), true, &[(100, false)]).is_empty());
        assert!(r.tick(t0 + Duration::from_secs(60), true, &[(100, false)]).is_empty());
        // Disabled (e.g., Settings lend active) resets timers and reaps nothing
        assert!(r.tick(t0 + Duration::from_secs(62), false, &[(100, false)]).is_empty());
        assert!(r.tick(t0 + Duration::from_secs(63), true, &[(100, false)]).is_empty());
        // Reaped once continuously idle for COM_HOST_IDLE (15 s)
        assert_eq!(r.tick(t0 + Duration::from_secs(78), true, &[(100, false), (200, true)]), vec![100]);
        // Disappeared PID is dropped cleanly
        assert!(r.tick(t0 + Duration::from_secs(79), true, &[]).is_empty());
    }
}
