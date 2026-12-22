mod hotkeys;
mod saver;
mod watchdog;

fn main() {
    winrust_common::crash::install("reshell"); // a panic leaves its message in %LOCALAPPDATA%\WinRust\crash.log before the abort
    let a: Vec<String> = std::env::args().skip(1).collect();
    let code = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["saver", m @ ("on" | "off")] => saver::run(*m == "on"),
        ["hotkeys"] | [] => {
            // one hook per session: the copy in Program Files and the one in the user folder must not both run (keys would fire twice)
            unsafe {
                use windows_sys::Win32::{Foundation::{ERROR_ALREADY_EXISTS, GetLastError}, System::Threading::CreateMutexW};
                let name: Vec<u16> = "Local\\reshell-hotkeys\0".encode_utf16().collect();
                CreateMutexW(std::ptr::null(), 0, name.as_ptr());
                if GetLastError() == ERROR_ALREADY_EXISTS { std::process::exit(0); }
            }
            detach_console(); // console exe, but the hook needs no window
            std::thread::spawn(watchdog::run); // brings the taskbar back if topbar dies
            std::thread::spawn(saver::recover); // a saver left from an earlier session (reboot, crash) is turned off
            hotkeys::run() // no args: started by the launcher/Run key
        }
        _ => {
            eprintln!("usage: reshell saver on|off | hotkeys (default)");
            2
        }
    };
    std::process::exit(code);
}

/// `%LOCALAPPDATA%\reshell`: the saver's saved refresh rate and the watchdog's log.
fn data_dir() -> std::path::PathBuf {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("reshell");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Leaves the console reshell was started with (the logon task and the Run key give a console exe one of its own).
/// FreeConsole closes the console's handles but leaves them set as the std handles, and `Command` hands the std handles to
/// every child: each start failed with "The handle is invalid" (os error 6), so the watchdog never brought anything back.
/// With no std handles a child simply gets none.
fn detach_console() {
    use windows_sys::Win32::System::Console::{FreeConsole, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};
    unsafe {
        FreeConsole();
        for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            SetStdHandle(id, std::ptr::null_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{CREATE_NO_WINDOW, CreateProcessW, GetExitCodeProcess, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject}};

    const MARK: &str = "left-console-child";

    /// The watchdog's starts in a process that has left its console. The child is this test binary started the way the logon
    /// task starts reshell: with a console of its own (no window) and that console's std handles, which `Command` would not
    /// give it, hence CreateProcessW. It exits with 0, or with the OS error of the start.
    #[test]
    fn programs_start_after_the_console_is_left() {
        if std::env::args().any(|a| a == MARK) {
            super::detach_console();
            let run = winrust_common::system::tool("cmd").args(["/c", "exit", "7"]).status();
            std::process::exit(match run {
                Ok(s) if s.code() == Some(7) => 0,
                Ok(_) => -1,
                Err(e) => e.raw_os_error().unwrap_or(-2),
            });
        }
        let me = std::env::current_exe().unwrap();
        let line = format!("\"{}\" --exact tests::programs_start_after_the_console_is_left {MARK}", me.display());
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let code = unsafe {
            let mut si: STARTUPINFOW = std::mem::zeroed();
            si.cb = size_of::<STARTUPINFOW>() as u32;
            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let ok = CreateProcessW(std::ptr::null(), line.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, CREATE_NO_WINDOW, std::ptr::null(), std::ptr::null(), &si, &mut pi);
            assert_ne!(ok, 0, "{}", std::io::Error::last_os_error());
            WaitForSingleObject(pi.hProcess, 30_000);
            let mut code = 0u32;
            GetExitCodeProcess(pi.hProcess, &mut code);
            CloseHandle(pi.hProcess);
            CloseHandle(pi.hThread);
            code as i32
        };
        assert_eq!(code, 0, "a program could not be started after FreeConsole (OS error {code})");
    }
}
