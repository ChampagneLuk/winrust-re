//! topbar: calls on another program's window that wait until that program handles them run off the bar's thread, so a busy or
//! hung program never freezes the bar (upstream #1201).
use super::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

/// How long a window gets to answer before it counts as busy, ms.
const ANSWER_MS: u32 = 200;

/// Whether `w`'s program is handling its messages, so that a call which waits for it returns. A window that may not be sent to
/// (one of higher rights than ours) is taken as answering: the call on it fails at once.
pub(crate) unsafe fn answers(w: HWND) -> bool {
    if IsHungAppWindow(w) != 0 {
        return false;
    }
    let mut r = 0usize;
    SendMessageTimeoutW(w, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, ANSWER_MS, &mut r) != 0 || GetLastError() == ERROR_ACCESS_DENIED
}

/// Runs `job` on window `w`: at once when the window is this thread's own, else on a thread of its own, so the caller never
/// waits for another program. `job` is told whether the window answers: what waits for it is done only then.
pub(crate) fn off_bar(w: HWND, job: impl FnOnce(HWND, bool) + Send + 'static) {
    // SAFETY: plain queries of a window that may be gone (they then answer 0).
    if unsafe { GetWindowThreadProcessId(w, null_mut()) == GetCurrentThreadId() } {
        return job(w, true);
    }
    let w = w as isize;
    std::thread::spawn(move || unsafe {
        let mut m: MSG = zeroed();
        PeekMessageW(&mut m, null_mut(), 0, 0, PM_NOREMOVE); // gives the thread a message queue: `fg::force` attaches to another's
        job(w as HWND, answers(w as HWND));
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// How long the test window's program is busy, once told to be.
    pub(crate) const BUSY_MS: u64 = 1500;

    unsafe extern "system" fn busy_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_APP {
            std::thread::sleep(Duration::from_millis(BUSY_MS));
            return 0;
        }
        DefWindowProcW(h, m, w, l)
    }

    /// A window of its own thread, never shown: another program's window as far as waiting goes.
    pub(crate) fn window() -> HWND {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class = wide("winrust_busy_test");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(busy_proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), ..zeroed() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, -30000, -30000, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            tx.send(h as isize).unwrap();
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        });
        rx.recv().unwrap() as HWND
    }

    /// Its program stops handling messages for `BUSY_MS`.
    pub(crate) unsafe fn occupy(w: HWND) {
        PostMessageW(w, WM_APP, 0, 0);
        std::thread::sleep(Duration::from_millis(100));
    }

    /// The defect: the plain calls on a busy program's window wait until it is done. What the bar uses does not.
    #[test]
    fn a_busy_program_holds_up_the_plain_calls_and_not_the_bars() {
        let w = window();
        unsafe {
            occupy(w);
            let t = Instant::now();
            ShowWindowAsync(w, SW_HIDE);
            SetWindowPos(w, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            let (tx, rx) = std::sync::mpsc::channel();
            off_bar(w, move |_, answers| tx.send(answers).unwrap());
            assert!(t.elapsed() < Duration::from_millis(100), "the bar's calls return at once: {:?}", t.elapsed());
            assert_eq!(rx.recv_timeout(Duration::from_millis(BUSY_MS / 2)), Ok(false), "and the job learns that it is busy");
            let t = Instant::now();
            SetWindowPos(w, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            assert!(t.elapsed() > Duration::from_millis(BUSY_MS / 4), "the same call without the flag waited: {:?}", t.elapsed());
            assert!(answers(w), "and answers once it is done");
            PostMessageW(w, WM_CLOSE, 0, 0);
        }
    }

    #[test]
    fn a_window_of_this_thread_is_served_at_once() {
        unsafe {
            let w = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, -30000, -30000, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let done = std::sync::Arc::new(AtomicBool::new(false));
            let d = done.clone();
            off_bar(w, move |_, answers| d.store(answers, Relaxed));
            assert!(done.load(Relaxed), "before off_bar returns");
            DestroyWindow(w);
        }
    }
}
