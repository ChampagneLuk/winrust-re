//! Starting a Windows program that one of ours stands in for. The stand-in is made with the `Debugger` value of "Image File Execution
//! Options" (IFEO), so a plain start of the system's program would start ours again; a process made for debugging is not looked up there.

use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HANDLE},
    System::{
        Diagnostics::Debug::{DebugActiveProcessStop, DebugSetProcessKillOnExit},
        Threading::{CreateProcessW, DEBUG_ONLY_THIS_PROCESS, PROCESS_INFORMATION, STARTUPINFOW},
    },
};

/// Starts `exe` with the command line `cmdline` past IFEO and lets it go at once: it is not debugged and outlives us. The process
/// handle (the caller closes it), or the error of `CreateProcessW`.
pub fn spawn_past(exe: &str, cmdline: &str) -> Result<HANDLE, u32> {
    // SAFETY: NUL-terminated strings and zeroed structures that live for the call; the thread handle is closed once.
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut cmd = crate::wide(cmdline);
        let ok = CreateProcessW(crate::wide(exe).as_ptr(), cmd.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, DEBUG_ONLY_THIS_PROCESS, std::ptr::null(), std::ptr::null(), &si, &mut pi);
        if ok == 0 {
            return Err(GetLastError());
        }
        DebugSetProcessKillOnExit(0); // our exit must not take it down
        DebugActiveProcessStop(pi.dwProcessId);
        CloseHandle(pi.hThread);
        Ok(pi.hProcess)
    }
}

/// Starts `exe` with `params` through the shell, as a double click would: a program that asks for administrator rights (an
/// auto-elevated console such as `mmc.exe eventvwr.msc`) gets them the way Windows gives them. Not for a program an IFEO `Debugger`
/// stands in for (use `spawn_past`). The process handle (the caller closes it), null when Windows gave none, or the error code.
pub fn shell_start(exe: &str, params: &str) -> Result<HANDLE, u32> {
    use windows_sys::Win32::UI::{Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::SW_SHOWNORMAL};
    let (file, params) = (crate::wide(exe), crate::wide(params));
    // SAFETY: NUL-terminated strings that live for the call, a zeroed structure of the size it says.
    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        // no error box of the shell's own (a missing file is the caller's to tell); the elevation prompt is Windows' and stays
        sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut sei) == 0 {
            return Err(GetLastError());
        }
        Ok(sei.hProcess)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

    #[test]
    fn a_process_started_through_the_shell_gives_its_handle_and_its_exit_code() {
        let cmd = std::env::var("ComSpec").unwrap();
        let h = shell_start(&cmd, "/c exit 5").expect("start");
        let mut code = 0u32;
        // SAFETY: a handle of ours, closed once.
        unsafe {
            assert!(!h.is_null());
            assert_eq!(WaitForSingleObject(h, 10_000), 0);
            GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
        }
        assert_eq!(code, 5);
        assert!(shell_start(r"C:\no such folder\no.exe", "").is_err());
    }

    #[test]
    fn a_process_started_past_ifeo_is_released_and_runs_to_its_end() {
        let cmd = std::env::var("ComSpec").unwrap();
        let h = spawn_past(&cmd, &format!("\"{cmd}\" /c exit 7")).expect("spawn");
        let mut code = 0u32;
        // SAFETY: a handle of ours, closed once.
        unsafe {
            assert_eq!(WaitForSingleObject(h, 10_000), 0, "a process we did not let go would hang here");
            GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
        }
        assert_eq!(code, 7);
    }
}
