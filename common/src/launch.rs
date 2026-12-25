//! Starting things the way the shell does, without relying on Explorer being the shell.
//!
//! `explorer.exe <target>` is how WinRust hands most targets over: it starts paths, shortcuts, shell addresses and protocol
//! URIs (`ms-settings:`) with the desktop user's normal, unelevated token. A program is the exception — Explorer treats it
//! as a path to show, and when Explorer is not the shell (WinRust replaces it: see `rust-explorer`) the command only opens
//! a folder window and Windows never starts the program. That is why "Terminal" in the Win+X menu opened the file manager,
//! and why the installer's own "start it now" steps started nothing at all.
//!
//! [`program`] starts those the way Explorer would. From an elevated caller (the bar and the installer run as admin) the
//! program gets the session's own token, borrowed from sihost.exe (or Explorer), so it can still ask UAC for more and is
//! never started with the caller's admin rights; if that token cannot be had, nothing is started rather than something
//! elevated. Other callers use the restricted token of `runas /trustlevel:0x20000` and ShellExecuteW as the last resort.

use std::process::Command;

/// CreateProcessW flag: no console window for the helper.
const NO_WINDOW: u32 = 0x0800_0000;
/// CreateProcessW flag: below normal priority.
const BELOW_NORMAL: u32 = 0x0000_4000;

/// The extensions Explorer, not being the shell, opens as a folder instead of starting the program.
const PROGRAM_EXTS: [&str; 7] = ["exe", "com", "scr", "bat", "cmd", "msc", "cpl"];

fn ext_of(target: &str) -> String {
    match target.trim().trim_matches('"').rsplit_once('.') {
        Some((_, ext)) => ext.trim().to_ascii_lowercase(),
        None => String::new(),
    }
}

/// True for the targets [`program`] has to start itself: `wt.exe`, `taskmgr.exe`, `devmgmt.msc`, `powercfg.cpl`, a `.bat`.
pub fn is_program(target: &str) -> bool {
    let t = target.trim().trim_matches('"');
    if t.is_empty() || is_uri(t) {
        return false;
    }
    PROGRAM_EXTS.contains(&ext_of(t).as_str())
}

/// A protocol URI or a shell address: the shell's, even when its host name ends in `.com` like an exe would.
fn is_uri(t: &str) -> bool {
    if t.contains("://") || t.starts_with("::") {
        return true;
    }
    match t.find(':') {
        Some(i) if (1..8).contains(&i) && !(i == 1 && (t[i + 1..].starts_with('\\') || t[i + 1..].starts_with('/'))) => {
            t[..i].chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        }
        _ => false,
    }
}

/// Starts a program with the desktop user's normal token, without a UAC prompt: true when something was started.
/// `runas` starts executables only (it cannot pass them arguments), so the console and control-panel files go through the
/// shell's own association, which is also where their elevation comes from.
pub fn program(target: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let target = target.trim().trim_matches('"');
    if target.is_empty() {
        return false;
    }
    let exe_like = matches!(ext_of(target).as_str(), "exe" | "com" | "scr");
    let target = &system_program(target);
    if elevated() {
        // ShellExecuteW and CreateProcess would hand the program this process's admin token (a .bat or .msc from the Start menu
        // would run as administrator): only a token borrowed from the session, or runas's restricted one, is acceptable
        if target.contains('"') {
            return false;
        }
        if exe_like {
            return start_for_user(&format!("\"{target}\""), target, "", session_starts, |_| crate::system::tool("runas").args(["/trustlevel:0x20000", target]).creation_flags(NO_WINDOW).spawn().is_ok());
        }
        return session_starts(&shell_line(target, ""));
    }
    // Task Manager asks an administrator to elevate: runas's limited token cannot start it, and runas fails only after it
    // has itself started, so nothing came up
    let task_manager = std::path::Path::new(target).file_name().is_some_and(|n| n.eq_ignore_ascii_case("taskmgr.exe"));
    if exe_like && !task_manager && crate::system::tool("runas").args(["/trustlevel:0x20000", target]).creation_flags(NO_WINDOW).spawn().is_ok() {
        return true;
    }
    shell_execute(target)
}

/// A bare program name that Windows has in System32 is that file: CreateProcessWithTokenW and runas want a path, and a
/// name alone is looked for in folders the user can write.
fn system_program(target: &str) -> String {
    if !target.contains(['\\', '/', ':']) {
        let full = crate::system::system32().join(target);
        if full.is_file() {
            return full.display().to_string();
        }
    }
    target.to_string()
}

/// The longest command line CreateProcess takes is 32767 UTF-16 units with its closing NUL; this leaves room.
const MAX_CMDLINE: usize = 32_000;

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `"exe"` and `args` (kept as written: a shortcut's or a jump list task's own, such as `--profile-directory="Profile 1"`).
fn exe_line(exe: &str, args: &str) -> String {
    let mut line = quoted_arg(exe);
    if !args.trim().is_empty() {
        line.push(' ');
        line.push_str(args.trim());
    }
    line
}

/// The command lines that start `exe` with `args` on each of `files`, the way Windows opens what is dropped on a program's
/// button. A long drop is split into several lines so none goes over the limit; one file is never split. No files, no line.
#[must_use]
pub fn file_command_lines(exe: &str, args: &str, files: &[String]) -> Vec<String> {
    let head = exe_line(exe, args);
    let mut lines = Vec::new();
    let (mut line, mut n) = (head.clone(), 0);
    for file in files {
        let q = quoted_arg(file);
        if n > 0 && units(&line) + 1 + units(&q) > MAX_CMDLINE {
            lines.push(std::mem::replace(&mut line, head.clone()));
            n = 0;
        }
        line.push(' ');
        line.push_str(&q);
        n += 1;
    }
    if n > 0 {
        lines.push(line);
    }
    lines
}

/// What follows the program in a line made by [`file_command_lines`] or [`exe_line`].
fn line_params(line: &str) -> String {
    line.strip_prefix('"').and_then(|r| r.find('"').map(|i| r[i + 1..].trim().to_string())).unwrap_or_default()
}

/// Opens `files` with the program `exe` (and the `args` its shortcut passes), as a drop on its taskbar button does. True when
/// something was started.
pub fn open_files_with(exe: &str, args: &str, files: &[String]) -> bool {
    let mut started = false;
    for line in file_command_lines(exe, args, files) {
        started |= start_line(&line, exe, &line_params(&line));
    }
    started
}

/// Starts `exe` with `args` as one command line, as written (a jump list task's own), with the desktop user's normal token.
pub fn start_with_args(exe: &str, args: &str) -> bool {
    let line = exe_line(exe, args);
    start_line(&line, exe, &line_params(&line))
}

/// Formats `exe` and each pre-split argument with Win32 command-line quoting.
#[must_use]
pub fn format_command_line(exe: &str, args: &[String]) -> String {
    std::iter::once(exe).chain(args.iter().map(String::as_str)).map(quoted_arg).collect::<Vec<_>>().join(" ")
}

/// Starts `exe` with pre-split arguments `args` using the desktop user's normal token (without explorer.exe).
pub fn start_exe_args(exe: &str, args: &[String]) -> bool {
    let line = format_command_line(exe, args);
    start_line(&line, exe, &line_params(&line))
}

/// A typed command from an elevated caller, with the session's own token: as a program, else through the shell (a script, a
/// document, a name only the shell knows, such as `chrome`). Not through `runas`, which counts as started whatever became of it.
pub fn start_in_session(target: &str, args: &[String]) -> bool {
    in_session(target, args, session_starts)
}

fn in_session(target: &str, args: &[String], mut start: impl FnMut(&str) -> bool) -> bool {
    let line = format_command_line(target, args);
    !target.contains('"') && (start(&line) || start(&shell_line(target, &line_params(&line))))
}

/// Opens a shortcut, a document or an address with the desktop user's normal token, through Explorer when the short way fails.
fn open_target(target: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let opened = if elevated() { !target.contains('"') && session_starts(&shell_line(target, "")) } else { shell_open(target) };
    // in quotes: Explorer reads a bare argument as options, and a comma or `=` in a name ended it
    opened || Command::new(crate::proc::system_explorer()).raw_arg(format!("\"{}\"", target.replace('"', ""))).spawn().is_ok()
}

/// The shell's "open" of a shortcut, a document or an address, with this process's own token. Finished when it returns, so a helper may
/// end after it. `false`: nothing was opened and nothing was said, the caller goes another way. A user who answers No to Windows'
/// question (UAC) has had an answer: that is not a failure.
pub fn shell_open(target: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::{ERROR_CANCELLED, GetLastError},
        UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
        UI::WindowsAndMessaging::SW_SHOWNORMAL,
    };
    let file = crate::wide(target);
    // a document is opened in its own folder, not in the caller's (System32); a shortcut brings its own
    let dir = std::path::Path::new(target).parent().filter(|d| d.is_absolute()).map(|d| crate::wide(&d.to_string_lossy()));
    // SAFETY: a plain C struct with NUL-terminated strings that outlive the call.
    // lpVerb = null uses the shell's default verb (e.g. `cplopen` for `.cpl`, which has no `open` verb).
    unsafe {
        let mut x: SHELLEXECUTEINFOW = std::mem::zeroed();
        x.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        x.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        (x.lpVerb, x.lpFile, x.nShow) = (std::ptr::null(), file.as_ptr(), SW_SHOWNORMAL);
        x.lpDirectory = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
        ShellExecuteExW(&mut x) != 0 || GetLastError() == ERROR_CANCELLED
    }
}

/// [`as_session_user`] for the rest of the crate: a command line started with the session's normal token from an elevated caller
/// (false when nothing was started, as when the caller is not elevated).
pub fn start_as_session_user(cmdline: &str) -> bool {
    as_session_user(cmdline).is_some()
}

/// The same, with the process to wait for and to ask for its exit code (the Task Manager's "Run new task"); None when nothing was started.
pub fn session_process(cmdline: &str) -> Option<crate::proc::Started> {
    as_session_user(cmdline)
}

/// This process really has admin rights: the Administrators group is on. The "basic user" token says it is elevated too (High
/// integrity), but there the group is deny-only and what it starts is not elevated.
fn elevated() -> bool {
    // SAFETY: no arguments.
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Starts `cmdline` with the token of this session's shell host (sihost.exe, always there and never elevated; Explorer when it is
/// missing): the token a program started from the desktop gets. Needs an elevated caller (CreateProcessWithTokenW wants
/// SeImpersonatePrivilege). None when nothing was started.
fn as_session_user(cmdline: &str) -> Option<crate::proc::Started> {
    // SAFETY: a plain C struct, zeroes are its defaults.
    let mut si: windows_sys::Win32::System::Threading::STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = size_of_val(&si) as u32;
    // the helper cmd.exe of a `start` line must not flash a console; a program with a console of its own makes one
    session_start(cmdline, &si, if cmdline.contains("/c start") { NO_WINDOW } else { 0 })
}

/// [`as_session_user`] with the start-up info and the creation flags of the caller (std handles in it are duplicated into the child).
fn session_start(cmdline: &str, si: &windows_sys::Win32::System::Threading::STARTUPINFOW, extra: u32) -> Option<crate::proc::Started> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{DuplicateTokenEx, SecurityImpersonation, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
            RemoteDesktop::ProcessIdToSessionId,
            Threading::{CREATE_UNICODE_ENVIRONMENT, CreateProcessWithTokenW, OpenProcess, OpenProcessToken, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
    use crate::wide;
    // SAFETY: plain Win32 calls; every handle opened here is closed, the buffers outlive the calls that use them.
    unsafe {
        let mut mine = 0u32;
        ProcessIdToSessionId(std::process::id(), &mut mine);
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return None;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut donors: Vec<(u8, u32)> = vec![]; // (rank, pid): sihost first; only this session's, another one is another user's
        let mut more = Process32FirstW(snap, &mut pe) != 0;
        while more {
            let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
            let rank = match String::from_utf16_lossy(&pe.szExeFile[..len]).to_lowercase().as_str() {
                "sihost.exe" => Some(0),
                "explorer.exe" => Some(1),
                _ => None,
            };
            let mut s = u32::MAX;
            if let Some(r) = rank
                && ProcessIdToSessionId(pe.th32ProcessID, &mut s) != 0
                && s == mine
            {
                donors.push((r, pe.th32ProcessID));
            }
            more = Process32NextW(snap, &mut pe) != 0;
        }
        CloseHandle(snap);
        donors.sort();
        let dir = std::env::var("USERPROFILE").map(|d| wide(&d)).unwrap_or_else(|_| vec![0]);
        for (_, pid) in donors {
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                continue;
            }
            let (mut tok, mut prim): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
            let got = OpenProcessToken(p, TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY, &mut tok) != 0;
            CloseHandle(p);
            if !got {
                continue;
            }
            let dup = DuplicateTokenEx(tok, MAXIMUM_ALLOWED, std::ptr::null(), SecurityImpersonation, TokenPrimary, &mut prim) != 0;
            CloseHandle(tok);
            if !dup {
                continue;
            }
            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let mut cmd = wide(cmdline);
            let flags = CREATE_UNICODE_ENVIRONMENT | extra;
            let ok = CreateProcessWithTokenW(prim, 0, std::ptr::null(), cmd.as_mut_ptr(), flags, std::ptr::null(), dir.as_ptr(), si, &mut pi) != 0;
            CloseHandle(prim);
            if ok {
                CloseHandle(pi.hThread);
                return Some(crate::proc::Started::own(pi.hProcess));
            }
        }
        None
    }
}

/// Starts `exe args` with no window and below normal priority, and gives what it prints: a plain start when this process is not
/// elevated, else with the desktop user's token (what it reads and parses is not to be read as administrator). None: it could not be
/// started that way; never with the elevated token.
pub fn reading(exe: &std::path::Path, args: &[&str]) -> Option<(crate::proc::Started, std::fs::File)> {
    if !elevated() {
        use std::os::windows::{io::{IntoRawHandle, OwnedHandle}, process::CommandExt};
        let mut c = Command::new(exe);
        c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).creation_flags(NO_WINDOW | BELOW_NORMAL);
        let mut child = c.spawn().ok()?;
        let out = std::fs::File::from(OwnedHandle::from(child.stdout.take()?));
        return Some((crate::proc::Started::own(child.into_raw_handle()), out));
    }
    reading_with(exe, args, |line, si| session_start(line, si, NO_WINDOW | BELOW_NORMAL))
}

/// The elevated half of [`reading`]: a pipe for the output, NUL for the rest, and `start` to make the process with them.
fn reading_with(exe: &std::path::Path, args: &[&str], start: impl FnOnce(&str, &windows_sys::Win32::System::Threading::STARTUPINFOW) -> Option<crate::proc::Started>) -> Option<(crate::proc::Started, std::fs::File)> {
    use std::os::windows::io::{AsRawHandle, OwnedHandle};
    use windows_sys::Win32::{
        Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation},
        System::Threading::{STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES, STARTUPINFOW},
    };
    let (read, write) = std::io::pipe().ok()?;
    let nul = std::fs::OpenOptions::new().read(true).write(true).open("NUL").ok()?;
    // ponytail: inheritable for the moment of the start only; a process started by another thread in that moment holds the pipe open
    // SAFETY: two handles of our own.
    let inherit = |h: *mut core::ffi::c_void| unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) != 0 };
    if !inherit(write.as_raw_handle()) || !inherit(nul.as_raw_handle()) {
        return None;
    }
    // SAFETY: a plain C struct.
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = size_of::<STARTUPINFOW>() as u32;
    si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW; // wShowWindow 0: hidden
    (si.hStdInput, si.hStdOutput, si.hStdError) = (nul.as_raw_handle(), write.as_raw_handle(), nul.as_raw_handle());
    let line = std::iter::once(exe.to_string_lossy().as_ref()).chain(args.iter().copied()).map(quoted_arg).collect::<Vec<_>>().join(" ");
    let child = start(&line, &si)?;
    drop(write); // ours: the output ends when the child's does
    Some((child, std::fs::File::from(OwnedHandle::from(read))))
}

/// `arg` as one argument of a command line: in quotes, a backslash run before a quote (or the closing one) doubled.
fn quoted_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            c => {
                out.push_str(&"\\".repeat(slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// The command line of a shortcut: its program, quoted, and its arguments as they are (a browser profile's, quoted paths).
fn shortcut_line(exe: &str, args: &str) -> String {
    let mut line = quoted_arg(exe);
    if !args.trim().is_empty() {
        line.push(' ');
        line.push_str(args.trim());
    }
    line
}

/// Shift+click on an app's button (#912): starts one more instance of the program, even with no files. `shortcut` is the file of a
/// shortcut that is no program (a folder, a Store app's): it goes to the shell as itself, never as the exe its icon came from.
/// An elevated caller does not hand its own rights on: the session's token or runas's restricted one, or nothing.
pub fn new_instance(exe: &str, args: &str, shortcut: &str) -> bool {
    if !exe.is_empty() && start_line(&shortcut_line(exe, args), exe, args) {
        return true;
    }
    !shortcut.is_empty() && open_target(shortcut)
}

fn start_line(line: &str, exe: &str, params: &str) -> bool {
    use std::os::windows::process::CommandExt;
    if elevated() {
        // never the caller's own rights, and no ShellExecute fallback (it would start an app that wants admin silently elevated)
        return start_for_user(line, exe, params, session_starts, |line| crate::system::tool("runas").args(["/trustlevel:0x20000", line]).creation_flags(NO_WINDOW).spawn().is_ok());
    }
    // an app that asks for admin rights cannot be made by CreateProcessW; the shell starts it (and asks UAC)
    create_process(line) || shell_execute_args(exe, params)
}

fn session_starts(line: &str) -> bool {
    as_session_user(line).is_some()
}

/// An elevated caller's start of `exe` for the user: `line` with the session's token (`start`). Where Windows refuses that (a
/// program that asks for admin rights: CreateProcessWithTokenW shows no prompt) the same token starts it through the shell,
/// which asks UAC. `runas` is left for a session with no token to borrow; it cannot elevate, and says nothing when the
/// program needs it. Never the caller's own token.
fn start_for_user(line: &str, exe: &str, params: &str, mut start: impl FnMut(&str) -> bool, runas: impl FnOnce(&str) -> bool) -> bool {
    start(line) || (std::path::Path::new(exe).is_file() && start(&shell_line(exe, params))) || runas(line)
}

/// `cmd /c start "" "target" params`: the shell's way to start something, run with whatever token starts this line. cmd's
/// own characters in `params` outside quotes are escaped. (ponytail: `%NAME%` of a set variable is still expanded, and cmd
/// takes 8191 characters; a helper of our own calling ShellExecute would lift both.)
fn shell_line(target: &str, params: &str) -> String {
    let mut line = format!("\"{}\" /c start \"\" \"{target}\"", crate::system::system32().join("cmd.exe").display());
    let (mut quoted, params) = (false, params.trim());
    if !params.is_empty() {
        line.push(' ');
    }
    for c in params.chars() {
        quoted ^= c == '"';
        if !quoted && "&|<>^".contains(c) {
            line.push('^');
        }
        line.push(c);
    }
    line
}

/// CreateProcessW on a complete command line, with the caller's own token.
fn create_process(line: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW},
    };
    // SAFETY: plain Win32 calls; the command line is a buffer of our own, the handles of a started process are closed.
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut cmd = crate::wide(line);
        let ok = CreateProcessW(std::ptr::null(), cmd.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, 0, std::ptr::null(), std::ptr::null(), &si, &mut pi) != 0;
        if ok {
            CloseHandle(pi.hProcess);
            CloseHandle(pi.hThread);
        }
        ok
    }
}

fn shell_execute_args(file: &str, args: &str) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL};
    use crate::wide;
    let (file, args) = (wide(file), wide(args));
    // SAFETY: NUL-terminated strings that outlive the call; null verb invokes the default shell association.
    unsafe { ShellExecuteW(null_mut(), null(), file.as_ptr(), if args.len() > 1 { args.as_ptr() } else { null() }, null(), SW_SHOWNORMAL) as isize > 32 }
}

/// The shell's default association: the last resort, and the normal way for `.msc` / `.cpl` / `.bat`.
fn shell_execute(target: &str) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL};
    use crate::wide;
    let file = wide(target);
    // SAFETY: NUL-terminated string; null verb invokes `cplopen` for `.cpl` and the default verb otherwise.
    unsafe { ShellExecuteW(null_mut(), null(), file.as_ptr(), null(), null(), SW_SHOWNORMAL) as isize > 32 }
}

#[cfg(test)]
mod tests {
    use super::{file_command_lines, is_program, line_params, quoted_arg, shortcut_line};

    /// What a child prints comes back through the pipe, also when something other than std starts it, as the token start does
    /// (here CreateProcessW with inherited handles stands for the secondary logon service, which needs an elevated caller).
    #[test]
    fn the_output_of_a_process_started_with_our_pipe_is_read() {
        use std::io::Read;
        use windows_sys::Win32::System::Threading::{CreateProcessW, PROCESS_INFORMATION};
        let where_exe = crate::system::system32().join("where.exe");
        let started = super::reading_with(&where_exe, &["cmd.exe"], |line, si| {
            let mut line = crate::wide(line);
            // SAFETY: NUL-terminated buffers and structs of ours; the thread handle is closed, the process one is owned by Started.
            unsafe {
                let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
                if CreateProcessW(std::ptr::null(), line.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 1, super::NO_WINDOW, std::ptr::null(), std::ptr::null(), si, &mut pi) == 0 {
                    return None;
                }
                windows_sys::Win32::Foundation::CloseHandle(pi.hThread);
                Some(crate::proc::Started::own(pi.hProcess))
            }
        });
        for started in [started, super::reading(&where_exe, &["cmd.exe"])] {
            let (child, mut out) = started.expect("started");
            let mut text = String::new();
            out.read_to_string(&mut text).unwrap();
            child.wait();
            assert!(text.to_lowercase().contains(r"\cmd.exe"), "{text}");
            assert_eq!(child.exit_code(), 0);
        }
    }

    #[test]
    fn a_bare_program_name_is_the_one_in_system32() {
        assert!(super::system_program("taskmgr.exe").to_lowercase().ends_with(r"\system32\taskmgr.exe"));
        assert_eq!(super::system_program(r"D:\tools\taskmgr.exe"), r"D:\tools\taskmgr.exe");
        assert_eq!(super::system_program("no-such-winrust-tool.exe"), "no-such-winrust-tool.exe");
    }

    /// An elevated start inherits the user's environment: a `SystemRoot` of theirs must not choose the programs. The test
    /// runs itself again with a fake one.
    #[test]
    fn a_users_system_root_does_not_choose_windows_programs() {
        const CHILD: &str = "WINRUST_TEST_FAKE_ROOT";
        if let Some(fake) = std::env::var_os(CHILD) {
            let fake = fake.to_string_lossy().to_lowercase();
            for found in [super::system_program("cmd.exe"), crate::proc::system_explorer().display().to_string()] {
                assert!(!found.to_lowercase().starts_with(&fake) && std::path::Path::new(&found).is_file(), "{found}");
            }
            return;
        }
        let fake = std::env::temp_dir().join(format!("winrust-root-{}", std::process::id()));
        std::fs::create_dir_all(fake.join("System32")).unwrap();
        for f in [r"System32\cmd.exe", "explorer.exe"] {
            std::fs::write(fake.join(f), b"planted").unwrap();
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "launch::tests::a_users_system_root_does_not_choose_windows_programs", "--nocapture"])
            .env(CHILD, &fake)
            .env("SystemRoot", &fake)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&fake);
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
    }

    #[test]
    fn a_new_instance_keeps_the_shortcuts_arguments_and_adds_no_empty_file() {
        let exe = r"C:\Program Files\App\App.exe";
        assert_eq!(shortcut_line(exe, ""), r#""C:\Program Files\App\App.exe""#);
        let args = r#"--profile-directory="Profile 1" --new-window"#;
        assert_eq!(shortcut_line(exe, &format!("  {args} ")), format!(r#""C:\Program Files\App\App.exe" {args}"#));
        // a quote or a backslash before one in the path is made safe
        assert_eq!(quoted_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quoted_arg(r"C:\dir\"), r#""C:\dir\\""#);
        assert_eq!(
            super::format_command_line(r"C:\Program Files\Browser\app.exe", &["--url".into(), "https://example.com/?a=1&b=2".into()]),
            r#""C:\Program Files\Browser\app.exe" "--url" "https://example.com/?a=1&b=2""#
        );
    }

    #[test]
    fn what_cannot_be_opened_is_said_so_without_a_dialog() {
        assert!(!super::shell_open(r"C:\no\such\folder\nothing.lnk"));
    }


    #[test]
    fn dropped_files_follow_the_program_and_its_arguments() {
        let files = vec![r"C:\Users\me\a b.txt".to_string(), r"D:\x\".to_string()];
        let lines = file_command_lines(r"c:\app\app.exe", r#"--profile-directory="Profile 1""#, &files);
        assert_eq!(lines, vec![r#""c:\app\app.exe" --profile-directory="Profile 1" "C:\Users\me\a b.txt" "D:\x\\""#.to_string()]);
        assert_eq!(line_params(&lines[0]), r#"--profile-directory="Profile 1" "C:\Users\me\a b.txt" "D:\x\\""#);
        assert!(file_command_lines(r"c:\app\app.exe", "", &[]).is_empty(), "no files, no line");
    }

    #[test]
    fn a_long_drop_is_split_below_the_limit_and_loses_no_file() {
        let files: Vec<String> = (0..2000).map(|i| format!(r"C:\some\folder\with\a\long\path\file number {i}.txt")).collect();
        let lines = file_command_lines(r"c:\app\app.exe", "", &files);
        assert!(lines.len() > 1, "2000 files cannot fit one command line");
        assert!(lines.iter().all(|l| l.encode_utf16().count() <= 32_000));
        assert_eq!(lines.iter().map(|l| l.matches("file number").count()).sum::<usize>(), files.len());
        // one huge name is not split: each of the two goes on its own line
        let file = format!(r"C:\{}.txt", "x".repeat(33_000));
        assert_eq!(file_command_lines(r"c:\app\app.exe", "", &[file, "second.txt".to_string()]).len(), 2);
    }

    /// A program that asks for admin rights cannot be made with the session's token (there is nobody to show the prompt): the
    /// same token starts it through cmd's `start`, which asks UAC. `runas` started means nothing of the program.
    #[test]
    fn a_program_that_needs_admin_is_handed_to_the_shell_not_to_runas() {
        let exe = crate::system::system32().join("where.exe").display().to_string();
        let mut asked: Vec<String> = Vec::new();
        let line = format!("\"{exe}\" --a=x&y");
        let started = super::start_for_user(&line, &exe, r#"--a=x&y "b c&d""#, |l| {
            asked.push(l.to_string());
            asked.len() == 2
        }, |_| panic!("runas"));
        let cmd = crate::system::system32().join("cmd.exe").display().to_string();
        assert!(started);
        // outside quotes cmd's own characters are escaped, inside them they stay as they are
        assert_eq!(asked, [line.clone(), format!(r#""{cmd}" /c start "" "{exe}" --a=x^&y "b c&d""#)]);
        // the first try is enough for every other program; with no session token at all `runas` is left
        assert!(super::start_for_user(&line, &exe, "", |_| true, |_| panic!("runas")));
        assert!(super::start_for_user(&line, &exe, "", |_| false, |l| l == line));
        // a program that is not there is not handed to the shell (it would say so in a box of its own)
        let mut n = 0;
        assert!(!super::start_for_user("x", r"C:\no\such.exe", "", |_| { n += 1; false }, |_| false));
        assert_eq!(n, 1);
    }

    /// `start` has to reach cmd without quotes: cmd does not know its own command in them.
    #[test]
    fn a_typed_command_that_is_no_program_goes_to_the_shell() {
        let cmd = crate::system::system32().join("cmd.exe").display().to_string();
        let mut asked: Vec<String> = Vec::new();
        let args = ["--incognito".to_string(), "https://example.com/?a=1&b=2".to_string()];
        assert!(super::in_session("chrome", &args, |l| {
            asked.push(l.to_string());
            asked.len() == 2
        }));
        assert_eq!(asked, [
            r#""chrome" "--incognito" "https://example.com/?a=1&b=2""#.to_string(),
            format!(r#""{cmd}" /c start "" "chrome" "--incognito" "https://example.com/?a=1&b=2""#),
        ]);
        assert!(!super::in_session("chrome", &args, |_| false), "nothing started is said so");
    }

    #[test]
    fn programs_are_told_from_shell_targets() {
        for p in ["wt.exe", "taskmgr.exe", r"C:\Windows\System32\taskmgr.exe", "devmgmt.msc", "powercfg.cpl"] {
            assert!(is_program(p), "{p} is a program");
        }
        // these go through explorer.exe like before: it hands them to the shell without needing to be the shell
        for p in ["shell:MyComputerFolder", "ms-settings:", "https://example.com", r"C:\Users", "app.lnk", "regedit"] {
            assert!(!is_program(p), "{p} is not a program");
        }
    }
}
