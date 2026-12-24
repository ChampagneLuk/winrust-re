//! topbar: starting things: files, shortcuts and Store apps with the user's normal token, WinRust's own tools, Start and
//! search; keys sent to the system and windows asked to close (split out of main.rs; shares its items through `super::*`).
use super::*;

/// A Run-box command ("cmd", "%appdata%", "control") as a real path the shell can draw an icon for: environment
/// variables expanded, a bare name looked up on PATH like Win+R does. Anything else comes back as it was.
pub(crate) unsafe fn resolve_cmd(s: &str) -> String {
    use windows_sys::Win32::Storage::FileSystem::SearchPathW;
    let e = expand_env(s);
    if e.contains(['\\', '/', ':']) {
        return e;
    }
    let mut b = [0u16; 520];
    let n = SearchPathW(null(), wide(&e).as_ptr(), wide(".exe").as_ptr(), b.len() as u32, b.as_mut_ptr(), null_mut()) as usize;
    if n > 0 && n < b.len() { String::from_utf16_lossy(&b[..n]) } else { e }
}

/// "%windir%\explorer.exe" -> "C:\Windows\explorer.exe" (unknown variables stay as they are).
pub(crate) fn expand_env(s: &str) -> String {
    let parts: Vec<&str> = s.split('%').collect();
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        match std::env::var(p) {
            // odd pieces sit between two '%': a variable name
            Ok(v) if i % 2 == 1 && i + 1 < parts.len() => out.push_str(&v),
            _ if i % 2 == 1 && i + 1 < parts.len() => out.push_str(&format!("%{p}%")),
            _ if i % 2 == 1 => out.push_str(&format!("%{p}")), // a lone '%' with nothing to close it
            _ => out.push_str(p),
        }
    }
    out
}

/// Presses the keys in order, releases them in reverse (e.g. Win+A).
pub(crate) unsafe fn keys(vks: &[u16]) {
    let send = |vk: u16, up: bool| {
        let mut i: INPUT = zeroed();
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki.wVk = vk;
        i.Anonymous.ki.dwFlags = if up { KEYEVENTF_KEYUP } else { 0 };
        SendInput(1, &i, size_of::<INPUT>() as i32);
    };
    vks.iter().for_each(|&v| send(v, false));
    vks.iter().rev().for_each(|&v| send(v, true));
}

/// Hands a swallowed Win or Alt release back (see `run::kb_hook`): an unassigned key tap (so no Start or window menu
/// opens), then the key's own up, in one SendInput call: no real key lands in between, and a refusal cannot take only the
/// tap and leave the key held (#308). false = Windows took nothing or only a part (UIPI, the secure desktop).
pub(crate) unsafe fn win_release(vk: u16) -> bool {
    let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| {
        let mut i: INPUT = zeroed();
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki.wVk = vk;
        i.Anonymous.ki.dwFlags = flags;
        i
    };
    let extended = if vk == VK_LMENU { 0 } else { KEYEVENTF_EXTENDEDKEY }; // both Win keys and the right Alt are
    let v = [key(0xE8, 0), key(0xE8, KEYEVENTF_KEYUP), key(vk, KEYEVENTF_KEYUP | extended)];
    SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) == v.len() as u32
}

/// WM_CLOSE. A window of an elevated app ignores it from our normal-rights process (UIPI), so then
/// ask for admin once (UAC) and let an elevated taskkill send the close request.
pub(crate) unsafe fn close_window(w: HWND) {
    if PostMessageW(w, WM_CLOSE, 0, 0) == 0 {
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), winrust_common::wide_os(winrust_common::system::tool_path("taskkill")).as_ptr(), wide(&format!("/PID {pid}")).as_ptr(), null(), SW_HIDE);
    }
}

/// App id of the Store app a .lnk of a pin points into (its package folder), None for anything else.
unsafe fn msix_app_id(lnk: &str) -> Option<String> {
    let (family, _) = msix_family(&lnk_target(&wide(lnk)))?;
    let prefix = format!("{family}!").to_lowercase();
    apps::apps_folder().into_iter().map(|a| a.1).find(|id| id.to_lowercase().starts_with(&prefix))
}

/// The app id a pin of a Store app carries: a shortcut with no exe of its own (see `pin_aumid`) is started by that id.
pub(crate) unsafe fn store_pin_id(lnk: &str) -> Option<String> {
    if !lnk.to_lowercase().ends_with(".lnk") || !lnk_target(&wide(lnk)).is_empty() {
        return None;
    }
    Some(lnk_aumid(&wide(lnk))).filter(|id| !id.is_empty())
}

/// The app id of Windows' own Settings app (ImmersiveControlPanel), whatever its letter case.
fn is_windows_settings(aumid: &str) -> bool {
    aumid.to_lowercase().starts_with("windows.immersivecontrolpanel_")
}

/// Command line for the `topbar --activate <id>` helper (quotes in `aumid` stripped so they cannot break quoting).
fn activate_helper_line(exe: &std::path::Path, aumid: &str) -> String {
    format!("\"{}\" --activate \"{}\"", exe.display(), aumid.replace('"', ""))
}

/// Starts a Store app by its app id. false = it did not start (the caller falls back to explorer).
/// The activation manager starts the app with the CALLER's token. The bar runs elevated (the logon task), so a Store app opened from
/// it (Terminal, Notepad) came up as administrator, and an elevated app cannot receive files dragged in from normal windows (UIPI).
/// Elevated, the bar therefore has `topbar --activate <id>` do it with the desktop user's token (via rs-shell/rust-explorer or else
/// sihost.exe's session token, as `edit_picture` does). When UAC is off (`EnableLUA = 0`) no non-elevated split token exists in the
/// session, so if both helpers fail to start we activate directly instead of falling back to `explorer.exe shell:AppsFolder\...`
/// ("Class not registered" without Explorer as shell). Waits for the helper: a thread of its own.
unsafe fn activate_app(aumid: &str) -> bool {
    if winrust_common::proc::elevated() {
        let Ok(exe) = std::env::current_exe() else { return false };
        AllowSetForegroundWindow(ASFW_ANY); // the helper's app has to come to the front
        let helper = winrust_common::proc::spawn_as_user(&exe, &["--activate".to_string(), aumid.to_string()])
            .ok()
            .or_else(|| winrust_common::launch::session_process(&activate_helper_line(&exe, aumid)));
        if let Some(helper) = helper {
            return !helper.wait_for(15_000) || helper.exit_code() == 0; // still working after 15 s: the app is slow, not failed
        }
        return !winrust_common::proc::uac_enabled() && activate_here(aumid);
    }
    activate_here(aumid)
}

/// `topbar --activate <app id>`: the app id after the flag, None without one.
pub(crate) fn activate_request(args: &[String]) -> Option<&str> {
    let i = args.iter().position(|a| a == "--activate")?;
    args.get(i + 1).map(String::as_str).filter(|id| !id.trim().is_empty())
}

/// Starts a Store app with this process's own token.
pub(crate) unsafe fn activate_here(aumid: &str) -> bool {
    use windows::Win32::UI::Shell::{ACTIVATEOPTIONS, ApplicationActivationManager, IApplicationActivationManager};
    CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_ALL)
        .and_then(|m| m.ActivateApplication(PCWSTR(wide(aumid).as_ptr()), PCWSTR::null(), ACTIVATEOPTIONS(0)))
        .is_ok()
}

/// "Edit" of a screenshot: opens it in an editor with the desktop user's token, never with the bar's: `topbar --edit <file>` does it
/// (see `edit_here`). On a thread of its own: it waits for the helper to say that something was started.
pub(crate) fn edit_picture(path: String) {
    std::thread::spawn(move || {
        // SAFETY: lets the editor's window come to the front.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let helper = std::env::current_exe().ok().filter(|_| !path.contains('"')).and_then(|exe| {
            winrust_common::proc::spawn_as_user(&exe, &["--edit".to_string(), path.clone()]).ok().or_else(|| winrust_common::launch::session_process(&format!("\"{}\" --edit \"{path}\"", exe.display())))
        });
        if !helper.is_some_and(|h| !h.wait_for(15_000) || h.exit_code() == 0) {
            snip::outcome(snip::Outcome::NoEditor);
        }
    });
}

/// `topbar --edit <file>`: the file after the flag, None without one.
pub(crate) fn edit_request(args: &[String]) -> Option<&str> {
    let i = args.iter().position(|a| a == "--edit")?;
    args.get(i + 1).map(String::as_str).filter(|f| !f.trim().is_empty())
}

/// Opens a picture with this process's own token: in the Snipping Tool, else in what is registered to edit pictures (Paint, as a
/// rule), else Windows asks which program to use.
pub(crate) unsafe fn edit_here(path: &str) -> bool {
    use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, IShellItem, SHCreateItemFromParsingName, SHCreateShellItemArrayFromShellItem};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    let file = wide(path);
    let snipping = || -> windows::core::Result<u32> {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(file.as_ptr()), None)?;
        let items = SHCreateShellItemArrayFromShellItem::<_, windows::Win32::UI::Shell::IShellItemArray>(&item)?;
        let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        m.ActivateForFile(windows::core::w!("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), &items, windows::core::w!("open"))
    };
    snipping().is_ok()
        || ["edit", "openas"].iter().any(|verb| {
            let verb = wide(verb);
            let mut x: SHELLEXECUTEINFOW = zeroed();
            x.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
            x.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
            (x.lpVerb, x.lpFile, x.nShow) = (verb.as_ptr(), file.as_ptr(), SW_SHOWNORMAL);
            ShellExecuteExW(&mut x) != 0
        })
}

/// Command line for the `topbar --open <target>` helper using standard Win32 argv quoting.
fn open_helper_line(exe: &std::path::Path, target: &str) -> String {
    winrust_common::launch::format_command_line(&exe.to_string_lossy(), &["--open".to_string(), target.to_string()])
}

/// `topbar --open <target>`: the target after the flag, None without one.
pub(crate) fn open_request(args: &[String]) -> Option<&str> {
    let i = args.iter().position(|a| a == "--open")?;
    args.get(i + 1).map(String::as_str).filter(|t| !t.trim().is_empty())
}

/// Gives this process the environment a new sign-in would have. The bar's own is as old as the bar, and what the helper starts gets the
/// helper's: a program installed since would not be on the PATH of a terminal opened from the bar.
pub(crate) fn fresh_environment() {
    use windows_sys::Win32::{
        Security::{TOKEN_DUPLICATE, TOKEN_QUERY},
        System::{
            Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock, SetEnvironmentStringsW},
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };
    // SAFETY: the token and the block are released once; the block is what SetEnvironmentStringsW reads (NUL-ended strings, one more NUL).
    unsafe {
        let (mut token, mut block) = (null_mut(), null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token) == 0 {
            return;
        }
        if CreateEnvironmentBlock(&mut block, token, 0) != 0 {
            SetEnvironmentStringsW(block.cast_const().cast());
            DestroyEnvironmentBlock(block);
        }
        CloseHandle(token);
    }
}

/// Opens a shortcut, a document or an address off the bar's thread with the desktop user's normal token: `topbar --open` does it.
/// Not `explorer.exe <target>` at once: where Explorer is not the shell that leaves an explorer.exe behind (after PR #4). It is
/// still the way when the helper could not open it: Explorer then opens it, asks for a program or says what is wrong.
fn open_as_user(target: String) {
    use std::os::windows::process::CommandExt;
    std::thread::spawn(move || {
        // SAFETY: lets the opened window come to the front.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let helper = std::env::current_exe().ok().and_then(|exe| {
            let user = winrust_common::proc::spawn_as_user(&exe, &["--open".to_string(), target.clone()]).ok();
            user.or_else(|| winrust_common::launch::session_process(&open_helper_line(&exe, &target)))
        });
        // still at it after 15 s: the program is slow, or Windows is asking something
        if !helper.is_some_and(|h| !h.wait_for(15_000) || h.exit_code() == 0) {
            let _ = Command::new(winrust_common::proc::system_explorer()).raw_arg(explorer_arg(&target)).spawn();
        }
    });
}

/// Opens a file, shortcut, URI or program with the desktop user's normal token: the bar itself may run elevated (see the
/// launcher), and everything started from it must not inherit that.
pub(crate) unsafe fn open(path: &[u16]) {
    let n = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let p = String::from_utf16_lossy(&path[..n]);
    if p.to_lowercase().ends_with(".lnk") || p.to_lowercase().ends_with(".appref-ms") {
        bump(&p);
        // the pin of a Steam game is started by Steam, as its Start entry is: the game's own exe often fails outside it
        if let Some(id) = pins::steam_pin_game(&p) {
            return open(&wide(&winrust_common::steam::run_uri(id)));
        }
    }
    if p.to_lowercase().starts_with("ms-settings:") {
        return winrust_common::settings::open(&p); // needs Explorer as shell: it is started for the time Settings is open
    }
    // rust-explorer replaces Explorer: its pin, a folder, This PC, Recycle Bin, and explorer.exe command lines open in it
    if let Some(exe) = file_manager::replacement() {
        if file_manager::is_recycle_bin(&p) {
            AllowSetForegroundWindow(ASFW_ANY);
            if file_manager::launch_bin(&exe) {
                return;
            }
        }
        if let Some(target) = file_manager::target(&p, &exe) {
            AllowSetForegroundWindow(ASFW_ANY); // its window comes to the front
            if target.launch(&exe) {
                return;
            }
        }
    }
    // Store (MSIX) apps: by app id through the activation manager. A path into the protected package folder ("no app
    // associated") and shell:AppsFolder via explorer ("class not registered" when Explorer is not the shell) both fail.
    let aumid = if p.to_lowercase().starts_with(r"shell:appsfolder\") { Some(p[r"shell:appsfolder\".len()..].to_string()) } else { msix_app_id(&p).or_else(|| store_pin_id(&p)) };
    if let Some(id) = aumid {
        // Windows' Settings app does not start without Explorer as the shell: the same way as ms-settings: (WinRust
        // Settings when installed, else Explorer lent for the time Settings is open)
        if is_windows_settings(&id) {
            return winrust_common::settings::open("ms-settings:");
        }
        // The activation manager can take seconds to give up on an app that will not start, and the explorer fallback
        // shows its own error: never on the bar's thread (the bar froze until that dialog was closed).
        std::thread::spawn(move || {
            // SAFETY: COM is initialised for this thread alone and released before it ends.
            unsafe {
                let com = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok();
                if !activate_app(&id) { // Explorer says what is wrong
                    let _ = Command::new(winrust_common::proc::system_explorer()).arg(&p).spawn();
                }
                if com {
                    windows::Win32::System::Com::CoUninitialize();
                }
            }
        });
        return;
    }
    // A program is a path to Explorer, and Explorer is not the shell on a WinRust machine: `explorer.exe wt.exe` only
    // opens a folder window, so the Win+X "Terminal" item showed the file manager and a task manager never started.
    if winrust_common::launch::is_program(&p) {
        winrust_common::launch::program(&p);
        return;
    }
    // A web or Steam link goes directly to the registered handler with the user's normal token (falling back to the session
    // token when UAC is off so it never spawns explorer.exe).
    if let Some(scheme) = web_scheme(&p)
        && let Some((exe, args)) = handler_start(handler_command(scheme).as_deref(), &p)
        && (winrust_common::proc::spawn_as_user(std::path::Path::new(&exe), &args).is_ok()
            || winrust_common::launch::start_exe_args(&exe, &args))
    {
        return;
    }
    // Everything else (shortcuts, documents, other addresses). ShellExecuteW from here would inherit this bar's admin rights, and an
    // elevated app cannot receive files dragged in from normal windows (UIPI), and PrtSc / Win+Shift+S (ms-screenclip:) do not work
    // when started elevated.
    open_as_user(p);
}

/// The scheme of an address that is started by the command registered for its scheme: the web (`http`, `https`: the default
/// browser's own business) and Steam's (`steam`: its client starts the game, or Steam itself first). Each has its own handler.
fn web_scheme(p: &str) -> Option<&'static str> {
    let p = p.to_ascii_lowercase();
    if p.starts_with("https://") {
        Some("https")
    } else if p.starts_with("http://") {
        Some("http")
    } else if p.starts_with("steam://") {
        Some("steam")
    } else {
        None
    }
}

/// The command line registered for opening links of a scheme (`"C:\..\brave.exe" --single-argument %1`), as Windows reads
/// the association Settings shows. `None`: there is none, or the handler has no command line (it is started by its class).
pub(crate) fn handler_command(scheme: &str) -> Option<String> {
    use windows_sys::Win32::UI::Shell::AssocQueryStringW;
    const NOTRUNCATE: u32 = 0x20;
    const IS_PROTOCOL: u32 = 0x1000;
    const COMMAND: i32 = 1;
    let mut buf = [0u16; 2048];
    let mut n = buf.len() as u32;
    // SAFETY: the text goes into a local buffer of the size given.
    let rc = unsafe { AssocQueryStringW(NOTRUNCATE | IS_PROTOCOL, COMMAND, wide(scheme).as_ptr(), null(), buf.as_mut_ptr(), &mut n) };
    (rc == 0 && n > 1).then(|| String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())])).filter(|c| !c.trim().is_empty())
}

/// The program and the arguments that open `url` by a handler's registered command: the command taken apart as a command
/// line is (the program may stand unquoted with spaces in its path: it ends at `.exe`), and the link put where `%1` or `%L`
/// stands, or added at the end when the command names no place for it. The link goes in as it is and is not read again: a
/// `%20` in it stays what it is. Other placeholders (`%*`, `%2`..) have nothing to stand for and go. `None`: no command, or
/// no program in it: the caller goes another way.
fn handler_start(command: Option<&str>, url: &str) -> Option<(String, Vec<String>)> {
    let command = command?.trim();
    // the program: in quotes, or up to the end of the first `.exe` that a space or the end follows, or the first word
    let (exe, rest) = if let Some(quoted) = command.strip_prefix('"') {
        let (exe, rest) = quoted.split_once('"')?;
        (exe, rest)
    } else {
        let low = command.to_ascii_lowercase();
        let end = low.match_indices(".exe").map(|(i, _)| i + 4).find(|&e| low[e..].chars().next().is_none_or(char::is_whitespace)).or_else(|| command.find(char::is_whitespace)).unwrap_or(command.len());
        command.split_at(end)
    };
    if exe.trim().is_empty() || !exe.to_ascii_lowercase().ends_with(".exe") {
        return None; // a handler that is not a program (rundll32-less stubs, a bare class): not ours to guess at
    }
    // the arguments: parted at spaces outside quotes, the quotes taken off; then the placeholders
    let (mut args, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for ch in rest.chars() {
        match ch {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if std::mem::take(&mut any) {
                    args.push(std::mem::take(&mut cur));
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        args.push(cur);
    }
    let mut placed = false;
    let mut out = Vec::with_capacity(args.len() + 1);
    for arg in args {
        let mut text = String::new();
        let mut chars = arg.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek().copied()) {
                ('%', Some('1' | 'L' | 'l')) => {
                    chars.next();
                    text.push_str(url);
                    placed = true;
                }
                ('%', Some('%')) => {
                    chars.next();
                    text.push('%');
                }
                ('%', Some(d)) if d == '*' || d.is_ascii_digit() || matches!(d, 'D' | 'd' | 'V' | 'v' | 'W' | 'w' | 'S' | 's' | 'I' | 'i') => {
                    chars.next();
                }
                _ => text.push(c),
            }
        }
        if !text.is_empty() {
            out.push(text);
        }
    }
    if !placed {
        out.push(url.to_string());
    }
    Some((exe.trim().to_string(), out))
}

/// What is handed to explorer.exe as its one argument: always in double quotes. explorer.exe reads its command line by
/// rules of its own, where a comma and an equals sign part the arguments: `explorer.exe https://site/search?q=word` (which is
/// what the standard quoting gives for an argument without spaces) lost everything from the `=` on and opened Documents, and
/// so did a folder with a comma in its name. In quotes it is one target, whatever is in it. A quote cannot be in a path or in
/// an address that is written out properly (`%22`): one that is there is dropped, so nothing can end the quoting early.
fn explorer_arg(target: &str) -> String {
    format!("\"{}\"", target.replace('"', ""))
}

pub(crate) use winrust_common::from_wide as wstr_of;

/// The junk remover (purge, installed on request): lists what it would delete and asks for YES in its own elevated console.
pub(crate) unsafe fn open_purge() {
    let exe = winrust_common::system::program_files().join(r"purge\purge.exe");
    ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("--ask").as_ptr(), null(), SW_SHOWNORMAL);
}

/// WinRust's terminal, once the installer has put it in Program Files: the menus offer it only then (`winrust_common::terminal`).
pub(crate) fn terminal_exe() -> Option<PathBuf> {
    winrust_common::terminal::exe()
}

/// WinRust Disk, or the copy still installed under its old name until the next update moves it (`winrust_common::disk`).
pub(crate) fn disk_exe() -> Option<PathBuf> {
    winrust_common::disk::exe_in(&winrust_common::system::program_files())
}

/// Opens the terminal, in `dir` when one is given. The bar may run elevated: the terminal gets the user's normal token, and
/// nothing is started rather than a terminal with the bar's admin rights.
pub(crate) fn open_terminal(dir: Option<&std::path::Path>) {
    let Some(exe) = terminal_exe() else { return };
    let args = winrust_common::terminal::args(&exe, dir);
    let _ = winrust_common::proc::spawn_as_user(&exe, &args);
}

/// Opens WinRust Disk with the user's normal token (it asks for admin rights itself when it needs them to read the drive).
pub(crate) fn open_disk() {
    if let Some(exe) = disk_exe() {
        let _ = winrust_common::proc::spawn_as_user(&exe, &[]);
    }
}

/// The user's desktop folder (the known folder: it may be redirected, to OneDrive for one).
pub(crate) fn desktop_dir() -> Option<PathBuf> {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath}};
    // SAFETY: the shell allocates the string; it is copied and freed here.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Starts the disk cleaner (rs-du, installed next to the task manager) elevated: it reads the raw volume.
pub(crate) unsafe fn open_cleaner() {
    let exe = winrust_common::system::program_files().join(r"rtaskmgr\rs-du.exe");
    if exe.is_file() {
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("C: --clean --ask").as_ptr(), null(), SW_SHOWNORMAL);
    }
}

pub(crate) unsafe extern "system" fn find_launcher(h: HWND, lp: LPARAM) -> i32 {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(h, cls.as_mut_ptr(), 32).max(0) as usize;
    if String::from_utf16_lossy(&cls[..n]) == "rs_launcher" {
        *(lp as *mut HWND) = h;
        return 0;
    }
    1
}

/// The Start button and the Win key: opens the Start menu, or closes it when it is open.
pub(crate) unsafe fn start_toggle() {
    ui::panel::toggle(ui::panel::Id::Start, || {
        let a = anchor(0)?;
        apps::pinned_load(); // the search box (rs-launcher) can add to this list from another process
        thread::spawn(apps::load); // apps installed since the last open show up
        // the desktops stand in a row at the launcher's top; a single one that cannot get a neighbour is not worth the row
        let (desks, cur) = vdesk::desktops();
        let can_add = vdesk::can_add(desks.len());
        let list: Vec<ui::taskview::Desk> = if desks.len() < 2 && !can_add {
            Vec::new()
        } else {
            let mini = vdesk::miniatures_on(&desks, cur, a.origin, a.screen);
            wins::desk_tiles(&desks, cur, mini)
        };
        let room = ui::start_panel::StartPanel::bar_room(&a, SCALE.get());
        let panel = ui::start_panel::StartPanel::new(a.side, room, list, can_add, move |p| {
            // SAFETY: keys go to the system, which switches or makes the desktop.
            unsafe {
                match p {
                    ui::start_panel::DeskPick::Go(i) => vdesk::go(cur, i),
                    ui::start_panel::DeskPick::New => vdesk::add(),
                    ui::start_panel::DeskPick::Wallpaper(i) => {
                        if let Some(id) = desks_win::with(|m| m.desks.get(i).map(|d| d.id)) {
                            desks_wall::choose(id);
                        }
                    }
                    ui::start_panel::DeskPick::MainWallpaper(i) => {
                        if let Some(id) = desks_win::with(|m| m.desks.get(i).map(|d| d.id)) {
                            desks_wall::set(id, None);
                        }
                    }
                }
            }
        })
        .desk_walls(vdesk::own()); // the bar's own desktops take a picture each (a right click on a tile)
        Some((Box::new(panel), a))
    });
}

/// "Uninstall" of a Store app in the Start menu: the bar's own question, whose button removes it for this user (on a thread of
/// its own; the app list is read again when it is gone). `asked`: the compact Start has asked it already, so this only shows how
/// it goes.
pub(crate) unsafe fn remove_confirm(name: String, family: String, asked: bool) {
    ui::panel::toggle(ui::panel::Id::Remove, || {
        let a = anchor(0)?;
        let start = move || {
            let (tx, rx) = std::sync::mpsc::channel();
            let family = family.clone();
            thread::spawn(move || {
                let done = uninstall::remove_store(&family);
                if done.is_ok() {
                    apps::load();
                }
                let _ = tx.send(done);
            });
            rx
        };
        let panel = ui::remove_popup::RemovePanel::new(&name, start);
        Some((Box::new(if asked { panel.confirmed() } else { panel }), a))
    });
}

/// "Uninstall" of a desktop app that has nothing to uninstall: the bar's own card says so, and offers to show the app's folder and, when
/// the Start menu lists it by a shortcut it may move, to take that shortcut off (to the Recycle Bin; the list is read again after).
pub(crate) unsafe fn remove_portable(name: &str, what: uninstall::Portable) {
    ui::panel::toggle(ui::panel::Id::Remove, || {
        let a = anchor(0)?;
        let exe = what.exe.clone();
        let open = move || winrust_common::reveal(&exe.to_string_lossy());
        let recycle = |p: &std::path::Path| {
            let done = uninstall::recycle_shortcut(p); // checked again here, on the worker, right before the operation
            if done.is_ok() {
                apps::load();
            }
            done
        };
        Some((Box::new(ui::remove_popup::RemovePanel::portable(name, &what.exe, what.shortcut, open, recycle)), a))
    });
}

/// The search button.
pub(crate) unsafe fn search_toggle() {
    ui::panel::toggle(ui::panel::Id::Search, || {
        let a = anchor(if i18n::style::SHOW_SEARCH.get() { SEARCH } else { 0 })?;
        let screen_h = a.screen.1 as f32 / SCALE.get();
        Some((Box::new(ui::search_panel::SearchPanel::new(screen_h)), a))
    });
}

/// Right click on Start, and Win+X: the power-user menu (Explorer's own is gone with the bar).
pub(crate) unsafe fn start_menu() {
    if let Some(a) = anchor(0) {
        menus::winx_menu(a);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_activation_helper_gets_the_app_id_after_its_flag() {
        use super::{activate_helper_line, activate_request};
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate", "Pkg_8wekyb3d8bbwe!App"])), Some("Pkg_8wekyb3d8bbwe!App"));
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate"])), None);
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate", " "])), None);
        assert_eq!(activate_request(&args(&["topbar.exe"])), None);
        assert_eq!(activate_request(&args(&["topbar.exe", "--render", "a.png"])), None);
        assert_eq!(
            activate_helper_line(std::path::Path::new(r"C:\Program Files\topbar\topbar.exe"), r#"Microsoft.WindowsStore_8wekyb3d8bbwe!App"#),
            r#""C:\Program Files\topbar\topbar.exe" --activate "Microsoft.WindowsStore_8wekyb3d8bbwe!App""#
        );
        assert_eq!(
            activate_helper_line(std::path::Path::new(r"C:\topbar.exe"), r#"bad"id"#),
            r#""C:\topbar.exe" --activate "badid""#
        );
    }

    /// In a process of its own: the environment is the whole process's.
    #[test]
    fn the_open_helper_has_the_environment_of_today() {
        const MARK: &str = "WINRUST_STALE_ENVIRONMENT";
        if std::env::var_os(MARK).is_some() {
            super::fresh_environment();
            assert!(std::env::var_os(MARK).is_none(), "what the bar had is gone");
            assert!(std::env::var("PATH").is_ok_and(|p| p.to_lowercase().contains("system32")) && std::env::var_os("USERPROFILE").is_some());
            return;
        }
        let name = std::thread::current().name().expect("the test's name").to_string();
        let ok = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", &name]).env(MARK, "1").status().unwrap().success();
        assert!(ok);
    }

    #[test]
    fn the_open_helper_parses_and_quotes_targets_safely() {
        use super::{open_helper_line, open_request};
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(open_request(&args(&["topbar.exe", "--open", r"C:\Users\Me\App.lnk"])), Some(r"C:\Users\Me\App.lnk"));
        assert_eq!(open_request(&args(&["topbar.exe", "--open"])), None);
        assert_eq!(open_request(&args(&["topbar.exe", "--open", "  "])), None);
        assert_eq!(open_request(&args(&["topbar.exe"])), None);
        assert_eq!(
            open_helper_line(std::path::Path::new(r"C:\Program Files\topbar\topbar.exe"), r"C:\Users\Me\My App.lnk"),
            r#""C:\Program Files\topbar\topbar.exe" "--open" "C:\Users\Me\My App.lnk""#
        );
        assert_eq!(
            open_helper_line(std::path::Path::new(r"C:\topbar.exe"), r"C:\Dir\"),
            r#""C:\topbar.exe" "--open" "C:\Dir\\""#
        );
    }

    #[test]
    fn explorer_gets_its_target_whole_in_quotes() {
        use super::{explorer_arg, web_scheme};
        // what the search's web chip opens: the `=` must not part the argument
        assert_eq!(explorer_arg("https://www.bing.com/search?q=duet"), r#""https://www.bing.com/search?q=duet""#);
        assert_eq!(explorer_arg("claude://claude.ai/new?q=a%20b%26c"), r#""claude://claude.ai/new?q=a%20b%26c""#);
        assert_eq!(explorer_arg(r"C:\Users\A\Docs, old\a=b.txt"), r#""C:\Users\A\Docs, old\a=b.txt""#);
        assert_eq!(explorer_arg("ms-screenclip:"), r#""ms-screenclip:""#);
        // a quote in it cannot close the quoting and start another argument
        assert_eq!(explorer_arg(r#"https://x/?q=a" /select,C:\"#), r#""https://x/?q=a /select,C:\""#);
        assert_eq!((web_scheme("https://x"), web_scheme("HTTP://x"), web_scheme("claude://x"), web_scheme(r"C:\https://x")), (Some("https"), Some("http"), None, None));
    }

    #[test]
    fn a_game_address_reaches_steam_with_the_users_token() {
        use super::{explorer_arg, handler_start, web_scheme};
        let uri = winrust_common::steam::run_uri(730);
        assert_eq!(uri, "steam://rungameid/730");
        assert_eq!(web_scheme(&uri), Some("steam"), "the command Steam registered for its address starts it (as the user)");
        // Steam registers: "C:\Program Files (x86)\Steam\steam.exe" -- "%1"
        let cmd = r#""C:\Program Files (x86)\Steam\steam.exe" -- "%1""#;
        assert_eq!(handler_start(Some(cmd), &uri), Some((r"C:\Program Files (x86)\Steam\steam.exe".into(), vec!["--".into(), uri.clone()])));
        // no registered command (Steam not installed, or a handler without a command line): explorer.exe gets the address whole, in quotes
        assert_eq!(handler_start(None, &uri), None);
        assert_eq!(explorer_arg(&uri), r#""steam://rungameid/730""#);
        // and nothing of a game's address is taken for a program or a Store app
        assert!(!winrust_common::launch::is_program(&uri));
    }

    #[test]
    fn a_web_link_is_started_by_its_handlers_registered_command() {
        use super::handler_start;
        let url = "https://www.bing.com/search?q=rock%20%26%20roll&form=x";
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let start = |cmd: &str| handler_start(Some(cmd), url);
        // Brave, Chrome, Edge: a flag, then the link
        assert_eq!(start(r#""C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe" --single-argument %1"#), Some((r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe".into(), s(&["--single-argument", url]))));
        // Firefox: the link in quotes of its own
        assert_eq!(start(r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1""#), Some((r"C:\Program Files\Mozilla Firefox\firefox.exe".into(), s(&["-osint", "-url", url]))));
        // no place named for the link: it goes last
        assert_eq!(start(r#""C:\Tools\open.exe" --new-window"#), Some((r"C:\Tools\open.exe".into(), s(&["--new-window", url]))));
        assert_eq!(start(r"C:\Tools\open.exe"), Some((r"C:\Tools\open.exe".into(), s(&[url]))));
        // the program unquoted, spaces in its path: it ends at its .exe
        assert_eq!(start(r"C:\Program Files\Some Browser\browser.exe -url %L"), Some((r"C:\Program Files\Some Browser\browser.exe".into(), s(&["-url", url]))));
        assert_eq!(start(r"C:\My.exe.d\Some Browser\b.EXE %1"), Some((r"C:\My.exe.d\Some Browser\b.EXE".into(), s(&[url]))));
        // the link is put in as it is: its own % and & are not read as anything, and it is one argument
        let (_, args) = start(r#""C:\b.exe" --a="%1" %* %2 100%%"#).unwrap();
        assert_eq!(args, s(&[&format!("--a={url}"), "100%"]));
        let odd = handler_start(Some(r#""C:\b.exe" %1"#), "https://x/?q=%1%L%2&a=%25").unwrap().1;
        assert_eq!(odd, s(&["https://x/?q=%1%L%2&a=%25"]), "no second expansion inside the link");
        // a handler started by its class has no command line (a Store browser): nothing to start here, the caller falls back
        assert_eq!(handler_start(None, url), None);
        assert_eq!(handler_start(Some("   "), url), None);
        assert_eq!(start(r#""C:\b.exe"#), None, "a quote that never closes");
        assert_eq!(start(r"rundll32 url.dll,FileProtocolHandler %1"), None, "not a program by its path: left to the shell's own way");
    }

    /// What this machine has registered for web links (reads only): `cargo test ... -- --ignored web_handlers_on_this_machine --nocapture`.
    #[test]
    #[ignore = "reads this machine's associations"]
    fn web_handlers_on_this_machine() {
        for scheme in ["http", "https"] {
            let command = super::handler_command(scheme);
            println!("{scheme}: {command:?}");
            println!("  starts: {:?}", super::handler_start(command.as_deref(), &format!("{scheme}://example.com/?q=a%20b&c=d")));
        }
        // a game's address: what would be run for it (nothing is started)
        let command = super::handler_command("steam");
        println!("steam: {command:?}");
        println!("  starts: {:?}", super::handler_start(command.as_deref(), &winrust_common::steam::run_uri(730)));
    }

    #[test]
    fn windows_settings_is_told_apart_from_other_store_apps() {
        assert!(super::is_windows_settings("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"));
        assert!(super::is_windows_settings("Windows.ImmersiveControlPanel_cw5n1h2txyewy!Microsoft.Windows.ImmersiveControlPanel"));
        assert!(!super::is_windows_settings("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
        assert!(!super::is_windows_settings(r"{6D809377-6AF0-444B-8957-A3773F02200E}\rust-settings\rust-settings.exe"));
    }

    #[test]
    fn expands_known_variables_only() {
        let windir = std::env::var("windir").unwrap();
        assert_eq!(super::expand_env(r"%windir%\explorer.exe"), format!(r"{windir}\explorer.exe"));
        assert_eq!(super::expand_env(r"%no_such_var_x%\a.exe"), r"%no_such_var_x%\a.exe");
        assert_eq!(super::expand_env("100% sure"), "100% sure");
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Shift+click on an app's button: one more instance (#912)

/// Only Shift + the left button, never Ctrl+Shift or a second mouse button. `keys` is the wParam of the mouse message.
pub(crate) fn instance_click(msg: u32, keys: u32, other_modifier: bool) -> bool {
    const MK_LBUTTON: u32 = 0x0001;
    const MK_SHIFT: u32 = 0x0004;
    msg == WM_LBUTTONDOWN && keys == (MK_LBUTTON | MK_SHIFT) && !other_modifier
}

/// Read at the press (on a pinned button the action still waits for a release without a drag).
pub(crate) unsafe fn shift_click(msg: u32, wp: WPARAM) -> bool {
    instance_click(msg, wp as u32, [VK_MENU, VK_LWIN, VK_RWIN].iter().any(|&vk| GetKeyState(i32::from(vk)) < 0))
}

/// Only a real program can be started again directly: a shortcut of the shell or a packaged app has its own handler.
pub(crate) fn direct_app(path: &str) -> bool {
    let path = path.to_lowercase().replace('/', "\\");
    let file = path.rsplit('\\').next().unwrap_or_default();
    file.ends_with(".exe") && !matches!(file, "applicationframehost.exe" | "explorer.exe") && !path.contains(r"\windowsapps\")
}

/// A Store app by its app id, off the bar's thread (the activation manager can take seconds).
fn activate_in_thread(id: String) {
    std::thread::spawn(move || {
        // SAFETY: COM is initialised for this thread alone and released before it ends.
        unsafe {
            let com = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok();
            activate_app(&id);
            if com {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    });
}

/// Shift+click on app button `h` (of the bar being served): the pin's program starts again with its own arguments, or the program of
/// the button's window; the file manager opens one more window, a Store app is activated. Single-instance apps may reuse their
/// window: that is theirs to decide.
pub(crate) unsafe fn launch_instance(h: i32) {
    hide_preview();
    AllowSetForegroundWindow(ASFW_ANY);
    let Some((pin, wins, _)) = btn_at(h) else { return };
    let lnk = pin.and_then(|p| PINS.with_borrow(|p2| p2.get(p).map(|x| x.lnk.clone())));
    if let Some(lnk) = lnk {
        let path = wstr_of(&lnk);
        if let Some(rx) = file_manager::replacement()
            && let Some(target) = file_manager::target(&path, &rx)
        {
            target.launch(&rx); // a window of its own, always
            return;
        }
        // the shortcut's own file, not what `lnk_target` falls back to (an icon's)
        let exe = file_manager::link_path(&lnk).filter(|p| direct_app(p)).unwrap_or_default();
        if exe.is_empty()
            && let Some(id) = msix_app_id(&path).or_else(|| store_pin_id(&path))
        {
            return activate_in_thread(id);
        }
        winrust_common::launch::new_instance(&exe, &lnk_args(&lnk), &path);
    } else if let Some(&w) = wins.first() {
        let exe = exe_of(w);
        if let Some(rx) = file_manager::replacement().filter(|_| file_manager::window(w, &exe)) {
            winrust_common::files::Target::Default.launch(&rx);
        } else if direct_app(&exe) && !is_host(&exe) {
            winrust_common::launch::new_instance(&exe, "", "");
        } else {
            let id = win_aumid(w);
            if id.contains('!') {
                activate_in_thread(id);
            }
        }
    }
}

#[cfg(test)]
mod instance_tests {
    use super::*;

    #[test]
    fn only_a_plain_shift_left_click_requests_an_instance() {
        let keys = 0x0001 | 0x0004; // MK_LBUTTON | MK_SHIFT
        assert!(instance_click(WM_LBUTTONDOWN, keys, false));
        for other in [0x0001, 0x0001 | 0x0008, keys | 0x0008, keys | 0x0010] {
            assert!(!instance_click(WM_LBUTTONDOWN, other, false), "{other:#x}");
        }
        assert!(!instance_click(WM_LBUTTONDOWN, keys, true), "Alt or Win held");
        assert!(!instance_click(WM_MBUTTONDOWN, 0x0010 | 0x0004, false));
        assert!(!instance_click(WM_RBUTTONDOWN, keys, false));
    }

    #[test]
    fn shift_click_does_not_run_the_shell_or_a_store_host_directly() {
        assert!(direct_app(r"C:\Program Files\App\App.EXE"));
        for path in ["", "Folder.lnk", "notes.txt", "ApplicationFrameHost.exe", r"C:\Windows\Explorer.exe", r"C:\Program Files\WindowsApps\Package\app.exe"] {
            assert!(!direct_app(path), "{path}");
        }
    }
}