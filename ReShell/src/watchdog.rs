//! Safety net for topbar: if the bar process is gone while the real taskbar is still hidden (crash, kill, bad boot),
//! the user would have no taskbar at all. reshell is already running from its logon task (or the Run key), so it watches:
//! first `topbar.exe --restore` (the taskbar is back at once), then, if the bar crashed, it starts the bar again. A bar the
//! user ended (Task Manager, taskkill, Stop-Process) stays closed: they get the taskbar back and nothing more. A bar that
//! keeps dying is given up after `MAX_RESTARTS` tries in a row, so a bar that crashes on start cannot loop forever; but the
//! taskbar is still brought back (once per broken spell) when the budget is spent: a given-up bar must never leave a hidden
//! taskbar behind. A bar that is there but hung counts as down and is ended before a new one is started (a new one gives way to
//! it, and its task does not start a second one). A bar the updater ended comes back. The tries start over after a stable
//! minute. What each try did goes to `%LOCALAPPDATA%\reshell\log.txt`.
use std::{io, os::windows::process::CommandExt, path::Path, process::Command, thread, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, STILL_ACTIVE},
    System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, IsWindowVisible},
};

const MAX_RESTARTS: u32 = 3;
const STABLE_CHECKS: u32 = 12; // ~60 s of a running bar: it was a one-off crash, the tries start over
const NO_WINDOW: u32 = 0x0800_0000;

use winrust_common::wide;

/// Broken = no bar, and a taskbar that exists but is hidden.
fn broken(bar_up: bool, tray_present: bool, tray_visible: bool) -> bool {
    !bar_up && tray_present && !tray_visible
}

/// How the bar's last process ended, from its exit code once it no longer answers.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum End {
    /// An exception nobody caught: an NTSTATUS warning or error code (0xC0000005, 0xC0000409 for a panic, ...).
    Crashed(u32),
    /// Ended on purpose: Task Manager and `taskkill /f` give 1, Stop-Process 0xFFFFFFFF (no NTSTATUS), its own exit 0.
    Stopped(u32),
    /// Ended by the updater, to start it on its new exe.
    Updated,
    /// Still running (hung), never seen, or its exit code could not be read: handled like a crash.
    Unknown,
}

fn end_of(code: Option<u32>) -> End {
    match code {
        None => End::Unknown,
        Some(c) if c == STILL_ACTIVE as u32 => End::Unknown,
        Some(winrust_common::proc::ENDED_FOR_UPDATE) => End::Updated,
        Some(c) if c >= 0x8000_0000 && c != u32::MAX => End::Crashed(c),
        Some(c) => End::Stopped(c),
    }
}

/// The bar's process, held open while it runs so that its exit code can still be read once it is gone. An unelevated
/// process may open an elevated one for this (PROCESS_QUERY_LIMITED_INFORMATION).
struct BarProcess {
    pid: u32,
    handle: HANDLE,
}

impl BarProcess {
    fn open(pid: u32) -> Option<Self> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!handle.is_null()).then_some(Self { pid, handle })
    }

    fn exit_code(&self) -> Option<u32> {
        let mut code = 0;
        (unsafe { GetExitCodeProcess(self.handle, &mut code) } != 0).then_some(code)
    }
}

impl Drop for BarProcess {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Act {
    Nothing,
    /// Bring the taskbar back, then start the bar again.
    Recover,
    /// The user ended the bar, or the restart budget is spent: only bring the taskbar back, the bar is not started again.
    RestoreOnly,
}

#[derive(Default)]
struct Guard {
    strikes: u32,
    restarts: u32,
    stable: u32,
}

impl Guard {
    /// One look (every 5 s): what to do now. `stopped`: the bar that is gone was ended on purpose.
    fn step(&mut self, bar_up: bool, broke: bool, stopped: bool) -> Act {
        self.stable = if bar_up { self.stable + 1 } else { 0 };
        if self.stable >= STABLE_CHECKS {
            self.restarts = 0;
        }
        self.strikes = if broke { self.strikes + 1 } else { 0 };
        // two checks in a row (~10 s): a bar that is only just starting must not be "restored" under its feet
        if self.strikes == 2 {
            self.strikes = 0;
            if !stopped && self.restarts < MAX_RESTARTS {
                self.restarts += 1;
                return Act::Recover;
            }
            return Act::RestoreOnly;
        }
        Act::Nothing
    }
}

/// What `topbar.exe` is asked before the bar starts again (`Recover`): the taskbar back, and the windows the bar hid for its
/// own desktops left hidden for the bar that comes, which puts them back on their desktops. When no bar comes
/// (`RestoreOnly`) they are shown too.
fn restore_args(act: &Act) -> &'static [&'static str] {
    if *act == Act::RestoreOnly { &["--restore", "--show-hidden"] } else { &["--restore"] }
}

/// The bar is started by its logon task (`topbar`, made by the installer): elevated, as at sign-in. A start from here would
/// give it this process's normal rights, so the exe itself is only the fallback (a Run-key install, user mode). `up`: a new bar
/// process has appeared (the Task Scheduler answers success also when it drops the start: an instance it counts as running).
/// For the log.
fn start_bar(task: impl FnOnce() -> bool, exe: impl FnOnce() -> io::Result<()>, up: impl FnOnce() -> bool) -> String {
    if task() {
        return if up() { "bar started by its task" } else { "its task was asked and started no bar" }.into();
    }
    format!("no task, bar started from the exe: {}", exe().map_or_else(|e| e.to_string(), |()| "yes".into()))
}

/// The bar that is there and does not answer, to be ended: our `topbar.exe` by its path, and only one that fails the hang test now.
fn hung_bar(window_pid: Option<u32>, answers: impl FnOnce() -> bool, ours: &[u32]) -> Option<u32> {
    window_pid.filter(|p| ours.contains(p) && !answers())
}

/// Ends the hung bar: directly, or through its task (an elevated bar does not let this process end it). For the log.
fn end_hung(topbar: &Path, pid: u32) -> String {
    use winrust_common::proc;
    if proc::end(pid, 1, 5000) {
        return format!("hung bar (pid {pid}) ended");
    }
    let _ = winrust_common::system::tool("schtasks").args(["/end", "/tn", "topbar"]).creation_flags(NO_WINDOW).status();
    if wait_until(|| !proc::running(topbar).contains(&pid)) {
        format!("hung bar (pid {pid}) ended through its task")
    } else {
        format!("hung bar (pid {pid}) could not be ended")
    }
}

/// Asks `done` twice a second for ten seconds at most.
fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    (0..20).any(|_| {
        thread::sleep(Duration::from_millis(500));
        done()
    })
}

/// One try: the taskbar back, then, for `Recover`, the bar. Returns what happened, for the log.
fn recover(topbar: &Path, end: End, act: &Act, hung: Option<u32>) -> String {
    let restore = Command::new(topbar).args(restore_args(act)).creation_flags(NO_WINDOW).status();
    let how = match end {
        End::Crashed(c) => format!("crashed, exit code {c:#X}"),
        End::Stopped(c) => format!("ended, exit code {c:#X}"),
        End::Updated => "ended by the update".into(),
        End::Unknown => "exit code unknown".into(),
    };
    let restore = restore.map_or_else(|e| e.to_string(), |s| s.to_string());
    let next = if *act == Act::Recover {
        let ended = hung.map_or_else(String::new, |pid| format!("{}, ", end_hung(topbar, pid)));
        let before = winrust_common::proc::running(topbar);
        let started = start_bar(
            || winrust_common::system::tool("schtasks").args(["/run", "/tn", "topbar"]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success()),
            || Command::new(topbar).creation_flags(NO_WINDOW).spawn().map(|_| ()), // detached: the bar outlives this call
            || wait_until(|| winrust_common::proc::running(topbar).iter().any(|p| !before.contains(p))),
        );
        ended + &started
    } else {
        "bar left closed".into()
    };
    let gone = if hung.is_some() { "does not answer" } else { "gone" };
    format!("topbar {gone} ({how}), taskbar hidden: --restore {restore}, {next}")
}

fn log(line: &str) {
    let line = format!("{} {line}\r\n", winrust_common::crash::local_stamp());
    winrust_common::crash::append(&crate::data_dir().join("log.txt"), &line, winrust_common::crash::MAX_BYTES);
}

pub fn run() {
    let mut g = Guard::default();
    let mut seen: Option<BarProcess> = None;
    loop {
        thread::sleep(Duration::from_secs(5));
        // answers, not just exists: a hung bar has hidden the taskbar and does nothing (two checks in a row are needed, see `step`)
        let up = winrust_common::proc::bar_responsive();
        let bar = unsafe { FindWindowW(wide("topbar").as_ptr(), std::ptr::null()) };
        if !bar.is_null() {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(bar, &mut pid) };
            if seen.as_ref().map(|p| p.pid) != Some(pid) {
                seen = BarProcess::open(pid);
            }
        }
        let tray = unsafe { FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null()) };
        let broke = broken(up, !tray.is_null(), !tray.is_null() && unsafe { IsWindowVisible(tray) } != 0);
        let end = if broke { end_of(seen.as_ref().and_then(BarProcess::exit_code)) } else { End::Unknown };
        let act = g.step(up, broke, matches!(end, End::Stopped(_)));
        if act != Act::Nothing {
            let window_pid = (!bar.is_null() && act == Act::Recover).then(|| seen.as_ref().map(|p| p.pid)).flatten();
            // a bar started now is a new process. If --restore fails after an end by hand, the next looks have no exit code, so
            // the bar is handled like a crashed one and comes back: better than no taskbar at all
            seen = None;
            if let Ok(exe) = std::env::current_exe() {
                let topbar = exe.with_file_name("topbar.exe");
                let hung = hung_bar(window_pid, winrust_common::proc::bar_responsive, &winrust_common::proc::running(&topbar));
                log(&recover(&topbar, end, &act, hung));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_bar_gone_and_taskbar_hidden_is_broken() {
        assert!(broken(false, true, false));
        assert!(!broken(true, true, false)); // bar running: taskbar is meant to be hidden
        assert!(!broken(false, true, true)); // taskbar already back
        assert!(!broken(false, false, false)); // explorer restarting
    }

    #[test]
    fn recovers_after_two_broken_checks() {
        let mut g = Guard::default();
        assert_eq!(g.step(false, true, false), Act::Nothing);
        assert_eq!(g.step(false, true, false), Act::Recover);
    }

    #[test]
    fn a_bar_that_keeps_crashing_is_given_up() {
        let mut g = Guard::default();
        let mut recovered = 0;
        for _ in 0..40 {
            // the bar starts, dies at once: broken again
            if g.step(false, true, false) == Act::Recover {
                recovered += 1;
            }
        }
        assert_eq!(recovered, MAX_RESTARTS);
    }

    #[test]
    fn a_spent_budget_still_restores_the_taskbar() {
        let mut g = Guard::default();
        let acts: Vec<Act> = (0..2 * (MAX_RESTARTS + 1)).map(|_| g.step(false, true, false)).collect();
        assert_eq!(acts.iter().filter(|a| **a == Act::Recover).count() as u32, MAX_RESTARTS);
        assert_eq!(acts.last(), Some(&Act::RestoreOnly), "the fourth broken spell restores without starting the bar");
        // and a taskbar that is back (no longer broken) asks for nothing more
        assert_eq!(g.step(false, false, false), Act::Nothing);
    }

    #[test]
    fn a_crash_is_told_from_an_end_by_hand() {
        assert_eq!(end_of(Some(0xC000_0409)), End::Crashed(0xC000_0409)); // a panic under panic = "abort"
        assert_eq!(end_of(Some(0xC000_0005)), End::Crashed(0xC000_0005)); // access violation
        assert_eq!(end_of(Some(0xE06D_7363)), End::Crashed(0xE06D_7363)); // a C++ exception nobody caught
        assert_eq!(end_of(Some(1)), End::Stopped(1)); // Task Manager, taskkill /f
        assert_eq!(end_of(Some(u32::MAX)), End::Stopped(u32::MAX)); // Stop-Process
        assert_eq!(end_of(Some(0)), End::Stopped(0));
        assert_eq!(end_of(Some(259)), End::Unknown); // STILL_ACTIVE: hung
        assert_eq!(end_of(None), End::Unknown); // never seen, or its exit code could not be read
        assert_eq!(end_of(Some(winrust_common::proc::ENDED_FOR_UPDATE)), End::Updated, "the update's end is not the user's");
    }

    #[test]
    fn a_bar_ended_on_purpose_only_gets_the_taskbar_back() {
        let mut g = Guard::default();
        assert_eq!(g.step(false, true, true), Act::Nothing);
        assert_eq!(g.step(false, true, true), Act::RestoreOnly);
        assert_eq!(g.restarts, 0); // no try used up: a crash right after is still brought back
        assert_eq!(g.step(false, true, false), Act::Nothing);
        assert_eq!(g.step(false, true, false), Act::Recover);
    }

    #[test]
    fn the_bar_comes_back_through_its_task_and_the_exe_is_only_the_fallback() {
        let mut spawned = false;
        assert_eq!(start_bar(|| true, || { spawned = true; Ok(()) }, || true), "bar started by its task");
        assert!(!spawned, "the task started it (elevated): no second start with our normal rights");
        start_bar(|| false, || { spawned = true; Ok(()) }, || false);
        assert!(spawned);
    }

    #[test]
    fn a_start_the_scheduler_dropped_is_not_logged_as_a_start() {
        assert!(!start_bar(|| true, || Ok(()), || false).contains("started by its task"));
    }

    #[test]
    fn only_our_own_bar_that_does_not_answer_is_ended() {
        assert_eq!(hung_bar(Some(7), || false, &[7]), Some(7));
        assert_eq!(hung_bar(Some(7), || true, &[7]), None, "it answers");
        assert_eq!(hung_bar(Some(8), || false, &[7]), None, "a window of the class by another program");
        assert_eq!(hung_bar(None, || false, &[7]), None, "no window: nothing that hangs");
    }

    #[test]
    fn the_windows_of_the_bars_desktops_are_shown_only_when_no_bar_comes() {
        assert_eq!(restore_args(&Act::Recover), ["--restore"], "the bar starts again and takes them back");
        assert_eq!(restore_args(&Act::RestoreOnly), ["--restore", "--show-hidden"]);
    }

    #[test]
    fn a_stable_bar_gives_the_tries_back() {
        let mut g = Guard::default();
        for _ in 0..4 {
            g.step(false, true, false);
        }
        assert_eq!(g.restarts, 2);
        for _ in 0..STABLE_CHECKS {
            g.step(true, false, false);
        }
        assert_eq!(g.restarts, 0);
    }
}
