//! topbar: run (split out of main.rs; shares its items through `super::*`).
use super::*;
use winrust_common::keys;

/// What the hook has another thread send. Never sent from the hook itself: SendInput there waits on the other programs'
/// keyboard hooks, which may be waiting on this one (upstream #1069).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Synth {
    /// An unassigned key (0xE8) down and up.
    Tap,
    /// The same, then the up of a key whose real release the hook swallowed.
    Release(u16),
}

static SYNTH: std::sync::OnceLock<std::sync::mpsc::Sender<Synth>> = std::sync::OnceLock::new();

/// Windows refuses our input to the window in front: a program of higher rights than ours, or one that protects itself (an
/// anti-cheat). Read on the bar's thread (`update_remote_fg`), used by the hook.
static BLOCKED: AtomicBool = AtomicBool::new(false);

/// Starts the sending thread; before the hook is set.
pub(crate) fn start_synth() {
    SYNTH.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
            // SAFETY: this thread's own priority; SendInput of our own events.
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
            for what in rx {
                match what {
                    Synth::Tap => unsafe { keys(&[0xE8]) },
                    Synth::Release(vk) => {
                        // refused after all (the window in front changed): once more, or the key stays held (#308)
                        if !unsafe { win_release(vk) } {
                            std::thread::sleep(std::time::Duration::from_millis(30));
                            if !unsafe { win_release(vk) } {
                                BLOCKED.store(true, Relaxed);
                            }
                        }
                    }
                }
            }
        });
        tx
    });
}

/// false: there is no sending thread, nothing was sent.
fn synth(what: Synth) -> bool {
    SYNTH.get().is_some_and(|tx| tx.send(what).is_ok())
}

/// A key between Win (or Alt) down and up, so Windows does not open Start (the window's menu) on the release.
fn tap() {
    synth(Synth::Tap);
}

/// What the release of a Win key is.
#[derive(Debug, PartialEq)]
enum WinUp {
    /// Win was used with another key: nothing of ours.
    Chord,
    /// Win alone: our Start; the real release is swallowed and sent again after a masking key, so Windows' Start stays shut.
    Swallow,
    /// Win alone while Windows refuses our input: our Start, and the real release gets through, or Win stays held (#308).
    Pass,
}

fn win_up(alone: bool, blocked: bool) -> WinUp {
    match (alone, blocked) {
        (false, _) => WinUp::Chord,
        (true, false) => WinUp::Swallow,
        (true, true) => WinUp::Pass,
    }
}

/// Until when (`now_ms`) a Windows Start that comes to the front answers a lone Win of ours, which it could not be kept
/// from (a game in front that refuses our input, #664).
static STOCK_GUARD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const GUARD_MS: u64 = 1200;

/// A window of `exe` (its path) that came to the front at `now` is Windows' Start answering the Win we took.
fn stock_start(exe: &str, now: u64, guard: u64) -> bool {
    now <= guard && exe.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("startmenuexperiencehost.exe"))
}

/// Window `w` came to the front: if it is Windows' Start and we just took Win for ours, ours goes back over it.
pub(crate) unsafe fn guard_start(w: HWND) {
    let guard = STOCK_GUARD.load(Relaxed);
    if guard == 0 || !stock_start(&exe_of(w), now_ms(), guard) {
        return;
    }
    STOCK_GUARD.store(0, Relaxed); // once
    if ui::panel::is_open(ui::panel::Id::Start) {
        force_fg(ui::panel::hwnd());
    } else {
        PostMessageW(BAR.load(Relaxed) as HWND, WIN_START, 0, 0); // ours closed as it lost the focus
    }
}

/// The capture keys' switch as the hook reads it: a file read is no work for the hook (`read_hook_switches`).
static CAPTURE_ON: AtomicBool = AtomicBool::new(true);

/// The switches the hook asks for, read from their files; on the bar's thread, at start and with every tick.
pub(crate) fn read_hook_switches() {
    CAPTURE_ON.store(winrust_common::style::CAPTURE_KEYS.get(), Relaxed);
    TERMINAL.store(terminal_exe().is_some(), Relaxed);
    if keys::refresh() {
        shot::reload(); // the capture key may be one of them
    }
    alt_space();
}

/// A screenshot tool that takes PrtSc for itself runs in this session; kept by a thread, the hook only reads it.
static OTHER_CAPTURE: AtomicBool = AtomicBool::new(false);

fn takes_prtsc(exe: &str) -> bool {
    keys::takes_prtscn(exe)
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: a plain query into a local.
    (unsafe { windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}

/// Whether a process of session `session` has an exe name `wanted` picks.
fn running_in(session: u32, wanted: impl Fn(&str) -> bool) -> bool {
    winrust_common::proc::list().into_iter().any(|(pid, name)| wanted(&name) && session_of(pid) == Some(session))
}

/// Whether PrtSc can be the bar's at all, so that it matters who else takes it: the capture keys are on, and Explorer is not there
/// (which has PrtSc) or the bar takes PrtSc beside it (`always`, with no key of the user's own set).
fn capture_list_needed(on: bool, explorer_up: bool, always: bool, set: u32) -> bool {
    on && (!explorer_up || (always && (set == 0 || set == shotcfg::PRTSC)))
}

/// Looks for such a tool every two seconds while it matters (the list of all processes is not free): it may start or close at any
/// time.
pub(crate) fn watch_capture_tools() {
    std::thread::spawn(|| {
        let Some(session) = session_of(std::process::id()) else { return };
        loop {
            let needed = capture_list_needed(CAPTURE_ON.load(Relaxed), EXPLORER_UP.load(Relaxed), shot::ALWAYS.load(Relaxed), shot::KEY.load(Relaxed));
            OTHER_CAPTURE.store(needed && running_in(session, takes_prtsc), Relaxed);
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

/// The window in front refuses our input.
unsafe fn blocks_input(w: HWND, pid: u32) -> bool {
    if crate::emoji::blocked(w) {
        return true;
    }
    // a protected program's token may not even be looked at
    let p = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
    if p.is_null() {
        return GetLastError() == ERROR_ACCESS_DENIED;
    }
    let mut token: HANDLE = null_mut();
    let ok = windows_sys::Win32::System::Threading::OpenProcessToken(p, 0x0008, &mut token) != 0; // TOKEN_QUERY
    let denied = !ok && GetLastError() == ERROR_ACCESS_DENIED;
    CloseHandle(p);
    if ok {
        CloseHandle(token);
    }
    denied
}

/// The Windows "Run" box. `rundll32 shell32.dll,#61` cannot do it: ordinal 61 is RunFileDlg(hwnd, icon, dir, title,
/// prompt, flags) and rundll32 passes other arguments. Its own thread: the box runs a modal loop until closed.
pub(crate) fn run_dialog() {
    std::thread::spawn(|| unsafe {
        let sh = LoadLibraryW(wide("shell32.dll").as_ptr());
        if let Some(f) = GetProcAddress(sh, 61 as *const u8) {
            type RunFileDlg = unsafe extern "system" fn(HWND, HICON, *const u16, *const u16, *const u16, u32);
            std::mem::transmute::<unsafe extern "system" fn() -> isize, RunFileDlg>(f)(null_mut(), null_mut(), null(), null(), null(), 0);
        }
        FreeLibrary(sh); // LoadLibraryW counted a reference per dialog
    });
}

/// Win+R and the Start menu's "Run": rs-launcher's own Run mode when it runs (history, folder completion, the WinRust
/// look), else the Windows box.
pub(crate) unsafe fn run_box() {
    let mut h: HWND = null_mut();
    EnumWindows(Some(find_launcher), &mut h as *mut _ as LPARAM);
    if h.is_null() {
        return run_dialog();
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    AllowSetForegroundWindow(pid); // the card must take the keyboard, or the typing goes to the window below
    PostMessageW(h, WM_HOTKEY, 2, 0); // id 2: Run mode (1 is its Alt+Space)
}

/// The window in front is a remote desktop or VM client that takes Win and Alt+Tab for the other machine (#778). Set on the bar's
/// thread (`update_remote_fg`), read by the hook, which must never ask the system about windows.
pub(crate) static REMOTE_FG: AtomicBool = AtomicBool::new(false);

/// Is this window a live remote desktop / VM session? `class` is its window class, `exe_file` the file name of its program.
fn is_remote_desktop_window(class: &str, exe_file: &str) -> bool {
    if matches!(class, "#32770" | "#32768" | "tooltips_class32") {
        return false; // standard dialogs, menus, tooltips (mstsc's connection dialog)
    }
    if matches!(class, "TscShellContainerClass" | "TSSHELLWND" | "VMUIFrame" | "VMPlayerFrame") {
        return true;
    }
    let file = exe_file.to_ascii_lowercase();
    matches!(
        file.as_str(),
        "sunloginclient.exe" | "orayremote.exe" | "todesk.exe" | "anydesk.exe" | "rustdesk.exe" | "teamviewer.exe" | "parsecd.exe" | "moonlight.exe"
            | "vncviewer.exe" | "tvnviewer.exe" | "vmware-vmrc.exe" | "virtualboxvm.exe" | "vmconnect.exe" | "nxplayer.exe"
    ) || file.starts_with("qemu-system-")
}

/// Looks at the window in front and sets `REMOTE_FG`. On the bar's thread: the hook only reads the flag.
pub(crate) unsafe fn update_remote_fg(fg: HWND) {
    let mut pid = 0u32;
    if !fg.is_null() {
        GetWindowThreadProcessId(fg, &mut pid);
    }
    if fg.is_null() || IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 || pid == std::process::id() {
        REMOTE_FG.store(false, Relaxed);
        BLOCKED.store(false, Relaxed);
        return;
    }
    BLOCKED.store(blocks_input(fg, pid), Relaxed);
    let mut cls = [0u16; 64];
    let n = GetClassNameW(fg, cls.as_mut_ptr(), 64).max(0) as usize;
    let exe = exe_of(fg);
    let remote = is_remote_desktop_window(&String::from_utf16_lossy(&cls[..n]), exe.rsplit('\\').next().unwrap_or(""));
    REMOTE_FG.store(remote, Relaxed);
}

/// Alt+Space is down (the hook swallowed it): its key repeat must not toggle the panel again.
static ALT_SPACE_HELD: AtomicBool = AtomicBool::new(false);
/// Ctrl+Alt+W / Ctrl+Alt+T was taken: its key repeat must not tile or open a terminal again, and its release is swallowed too.
static TILE_KEY_DOWN: AtomicBool = AtomicBool::new(false);
static TERM_KEY_DOWN: AtomicBool = AtomicBool::new(false);

/// `SNIP`'s `wp` for Alt+PrtSc: a picture of the window in front (0 Win+Shift+S, 1 PrtSc, 2 / 4 the snip tool's own, 3 the recording).
pub(crate) const SNIP_WINDOW: WPARAM = 5;

/// The `wp` of `SNIP` for a capture key: Win+Shift+S (not `prtsc`) is 0, PrtSc is 1, Alt+PrtSc is `SNIP_WINDOW`.
fn snip_wp(prtsc: bool, alt: bool) -> WPARAM {
    match (prtsc, alt) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => SNIP_WINDOW,
    }
}

/// What the hook's Ctrl+Alt keys ask the bar for: the `wp` of `TILE_WINDOWS`.
pub(crate) const CTRL_ALT_W: WPARAM = 0;
pub(crate) const CTRL_ALT_T: WPARAM = 1;

/// The bar's Ctrl+Alt key that `vk` is with these modifiers down, None for any other. Only with the left Alt: AltGr reaches Windows as
/// Ctrl + right Alt, and AltGr+W types "|" on a Hungarian keyboard.
fn ctrl_alt_key(vk: u32, ctrl: bool, left_alt: bool, shift: bool, win: bool) -> Option<WPARAM> {
    if !ctrl || !left_alt || shift || win {
        return None;
    }
    match vk {
        0x54 => Some(CTRL_ALT_T), // T
        0x57 => Some(CTRL_ALT_W), // W
        _ => None,
    }
}

/// Win+I is ours (Settings) while Explorer is not the shell: without it Windows half-opens its Settings, a black window that eats the
/// clicks (after upstream #464). Only the plain chord: Win alone with I, no Ctrl, Alt or Shift.
fn win_i_ours(explorer_up: bool, vk: u32, win: bool, ctrl: bool, alt: bool, shift: bool) -> bool {
    !explorer_up && vk == b'I' as u32 && win && !ctrl && !alt && !shift
}

/// Win+Q is our search panel while Explorer is not the shell: its search went with it (#834). Only the plain chord.
fn win_q_ours(explorer_up: bool, vk: u32, win: bool, ctrl: bool, alt: bool, shift: bool) -> bool {
    !explorer_up && vk == b'Q' as u32 && win && !ctrl && !alt && !shift
}

/// The bar's own Win+arrow / Win+M / Win+Home while Explorer (which has them) is not running (#907): the message to post and its
/// `wp` / `lp`. Arrows: `WIN_ARROW`, wp 0 left, 1 right, 2 up, 3 down, lp 1 with Shift (only Left and Right take Shift: to the next
/// monitor). `WIN_MIN`: wp 0 Win+M, 1 Win+Shift+M, 2 Win+Home. With Ctrl (the desktops' keys) or Alt: not ours.
fn win_nav_key(explorer_up: bool, vk: u32, win: bool, ctrl: bool, alt: bool, shift: bool) -> Option<(u32, usize, isize)> {
    if explorer_up || !win || ctrl || alt {
        return None;
    }
    match vk as u16 {
        VK_LEFT => Some((WIN_ARROW, 0, shift as isize)),
        VK_RIGHT => Some((WIN_ARROW, 1, shift as isize)),
        VK_UP if !shift => Some((WIN_ARROW, 2, 0)),
        VK_DOWN if !shift => Some((WIN_ARROW, 3, 0)),
        0x4D => Some((WIN_MIN, shift as usize, 0)), // M
        VK_HOME if !shift => Some((WIN_MIN, 2, 0)),
        _ => None,
    }
}

/// The key of Win+arrow / M / Home that was acted on and is still down: its key repeat must not throw the window over every slot.
static WIN_NAV_HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What `WIN_NAV_HELD` is after `vk` went down or came up: its release ends the hold.
fn nav_held(held: u32, vk: u32, down: bool) -> u32 {
    if !down && held == vk { 0 } else { held }
}

/// Win+Ctrl+D or F4 was taken: its key repeat must not make or delete more desktops.
static DESK_KEY_DOWN: AtomicBool = AtomicBool::new(false);

/// The bar's own desktops' key that `vk` is with Win and Ctrl down (`DESK_KEY`'s `wp`): Left / Right go to the desktop beside,
/// with Shift the window in front comes along; D makes a desktop and goes to it, F4 deletes the current one.
fn desk_key(vk: u32, shift: bool) -> Option<WPARAM> {
    match (vk, shift) {
        (0x25, false) => Some(desks_win::KEY_LEFT),
        (0x27, false) => Some(desks_win::KEY_RIGHT),
        (0x25, true) => Some(desks_win::KEY_TAKE_LEFT),
        (0x27, true) => Some(desks_win::KEY_TAKE_RIGHT),
        (0x44, false) => Some(desks_win::KEY_NEW),
        (0x73, false) => Some(desks_win::KEY_CLOSE),
        _ => None,
    }
}

/// `TILE_WINDOWS`: Ctrl+Alt+W tiles the windows like the gear menu. Ctrl+Alt+T opens WinRust's terminal in the home folder, as the bar's
/// menu does, and tiles as it did before the terminal existed when that is not installed.
pub(crate) unsafe fn ctrl_alt(wp: WPARAM) {
    if wp == CTRL_ALT_T && terminal_exe().is_some() {
        // the key went to the hook, not to the window in front, so the bar may not be allowed to bring the new window up by itself
        AllowSetForegroundWindow(ASFW_ANY);
        open_terminal(None);
    } else {
        tile_windows();
    }
}

/// WinRust's terminal is installed: Win+T is its key then, and Windows' otherwise. For the hook, see `read_hook_switches`.
static TERMINAL: AtomicBool = AtomicBool::new(false);
/// The key of `own_key` that is down: its key repeat must not act again, and its release is swallowed too.
static OWN_KEY_DOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What the Shortcuts page of the settings makes of a key press (`winrust_common::keys`). Some(true): a key of one of its actions,
/// taken; Some(false): the default of an action that has another key now, or none, so nothing below may take it; None: not its.
unsafe fn own_key(vk: u32, down: bool) -> Option<bool> {
    if !down && OWN_KEY_DOWN.compare_exchange(vk, 0, Relaxed, Relaxed).is_ok() {
        return Some(true);
    }
    let held = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
    let mods = [(VK_CONTROL, keys::CTRL), (VK_SHIFT, keys::SHIFT), (VK_MENU, keys::ALT), (VK_LWIN, keys::WIN), (VK_RWIN, keys::WIN)].into_iter().filter(|&(vk, _)| held(vk)).fold(0, |m, (_, bit)| m | bit);
    let keys = keys::now();
    let ours = match keys.hit(vk, mods, EXPLORER_UP.load(Relaxed)) {
        keys::Hit::Default => None,
        _ if mods & (keys::CTRL | keys::ALT) == keys::CTRL | keys::ALT && held(VK_RMENU) => None, // AltGr types (see `ctrl_alt_key`)
        keys::Hit::Run(keys::Act::Terminal) if !keys.moved(keys::Act::Terminal) && !TERMINAL.load(Relaxed) => None,
        keys::Hit::Run(act) if down => {
            if OWN_KEY_DOWN.swap(vk, Relaxed) != vk {
                WIN_ALONE.store(false, Relaxed);
                if mods & (keys::WIN | keys::ALT) != 0 {
                    tap(); // a key between Win (or Alt) down and up: no Start menu, no menu bar on the release
                }
                PostMessageW(BAR.load(Relaxed) as HWND, SHORTCUT, act as usize, 0);
            }
            Some(true)
        }
        _ => {
            if down {
                WIN_ALONE.store(false, Relaxed);
            }
            Some(false)
        }
    };
    // a press that is not taken: the release of the one before never came (the secure desktop, an elevated window), and the next
    // release is not the hook's to swallow
    if down && ours != Some(true) {
        let _ = OWN_KEY_DOWN.compare_exchange(vk, 0, Relaxed, Relaxed);
    }
    ours
}

/// `SHORTCUT`: does action `n` of `keys::ACTIONS`, most by the message its default key posts.
pub(crate) unsafe fn shortcut(hwnd: HWND, n: usize) {
    use winrust_common::keys::Act;
    let Some(a) = keys::ACTIONS.get(n) else { return };
    let (msg, wp, lp) = match a.act {
        Act::Start | Act::AltTab => return, // these two keep their keys
        Act::Search => (ALT_SPACE, 0, 0),
        Act::Minimize => (WIN_MIN, 0, 0),
        Act::Solo => (WIN_MIN, 2, 0),
        Act::SnapLeft => (WIN_ARROW, 0, 0),
        Act::SnapRight => (WIN_ARROW, 1, 0),
        Act::NextDisplay => (WIN_ARROW, 1, 1),
        Act::Tile => (TILE_WINDOWS, CTRL_ALT_W, 0),
        Act::Terminal if terminal_exe().is_none() => return,
        Act::Terminal => (TILE_WINDOWS, CTRL_ALT_T, 0),
        Act::Clipboard => (WIN_V, 0, 0),
        Act::Emoji => (WIN_EMOJI, 0, 0),
        Act::Quick => (WIN_X, 0, 0),
        Act::Run => (WIN_RUN, 0, 0),
        Act::Shot => (SNIP, 0, 0),
        Act::Screen => (SNIP, 1, 0),
        Act::Record => (SNIP, 3, 0),
        Act::TaskView => return taskview_toggle(),
        Act::Centre => return cal_toggle(),
        Act::Desktop => return drop(std::thread::spawn(winrust_common::desktop::toggle_shortcut)),
        Act::Settings => return drop(std::thread::spawn(winrust_common::settings::open_win_i)),
        Act::Files => return open(&wide("shell:MyComputerFolder")),
        Act::TaskManager => return open(&wide(&winrust_common::system::tool_path("taskmgr").to_string_lossy())),
        Act::Disk => return open_disk(),
    };
    PostMessageW(hwnd, msg, wp, lp);
}

/// Win key on its own opens our Start. Runs on its own thread so a busy bar can never stall the system keyboard.
pub(crate) unsafe extern "system" fn kb_hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        let down0 = w == WM_KEYDOWN as usize || w == WM_SYSKEYDOWN as usize;
        // without explorer nobody handles the volume keys, and Surface's power + volume-up arrives as an injected Win+PrtSc
        // (the injected events are skipped below, so these two are taken before that check)
        if !EXPLORER_UP.load(Relaxed) {
            let vol = [(VK_VOLUME_UP, 0), (VK_VOLUME_DOWN, 1), (VK_VOLUME_MUTE, 2)].into_iter().find(|&(vk, _)| k.vkCode == vk as u32);
            if let Some((_, v)) = vol {
                if down0 {
                    PostMessageW(BAR.load(Relaxed) as HWND, VOLKEY, v, 0);
                }
                return 1;
            }
            if k.vkCode == VK_SNAPSHOT as u32 && k.flags & LLKHF_INJECTED != 0 && CAPTURE_ON.load(Relaxed) && !OTHER_CAPTURE.load(Relaxed) {
                if down0 {
                    PostMessageW(BAR.load(Relaxed) as HWND, SNIP, snip_wp(true, GetAsyncKeyState(VK_MENU as i32) < 0), 0);
                }
                return 1;
            }
        }
        // 0xE8 means "Win was used": reshell swallows Win+E before this hook sees E, and sends the 0xE8 instead (#452). It is
        // injected, so the block below skips it
        if k.vkCode == 0xE8 && down0 {
            WIN_ALONE.store(false, Relaxed);
        }
        if k.flags & LLKHF_INJECTED == 0 {
            // the Screenshots page of the settings waits for a new capture key: the press is its, whatever it is (Esc cancels)
            if down0 && shot::record_key(k.vkCode) {
                WIN_ALONE.store(false, Relaxed);
                return 1;
            }
            // the release of a Win+arrow key counts whatever is down by then and whoever takes the key below (Ctrl pressed meanwhile: a
            // desktops' key; a remote desktop in front): else the next press of it did nothing
            WIN_NAV_HELD.store(nav_held(WIN_NAV_HELD.load(Relaxed), k.vkCode, down0), Relaxed);
            // A remote desktop or VM client in front gets Win, Win+key and Alt+Tab itself (#778); our own switcher, when open, keeps its keys
            if REMOTE_FG.load(Relaxed) && !SWITCHING.load(Relaxed) {
                WIN_ALONE.store(false, Relaxed); // the lone Win is the other machine's Start, not ours
                return CallNextHookEx(null_mut(), n, w, l);
            }
            // the Shortcuts page of the settings comes before every default below (not while Alt+Tab's switcher has the keys)
            if !SWITCHING.load(Relaxed) && let Some(ours) = own_key(k.vkCode, down0) {
                return if ours { 1 } else { CallNextHookEx(null_mut(), n, w, l) };
            }
            // Win+Shift+S is our own screenshot picker (also under Explorer); without explorer nobody opens the screen
            // capture either: PrtSc (when Windows is set to snip with it; otherwise it copies the screen by itself) does it here
            let held = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
            // Ctrl+Alt+T opens the terminal (as on Linux) and Ctrl+Alt+W runs the gear menu's tiling, each once per key press
            if k.vkCode == b'T' as u32 || k.vkCode == b'W' as u32 {
                let taken = if k.vkCode == b'T' as u32 { &TERM_KEY_DOWN } else { &TILE_KEY_DOWN };
                if !down0 {
                    if taken.swap(false, Relaxed) { return 1; }
                } else if let Some(wp) = ctrl_alt_key(k.vkCode, held(VK_CONTROL), held(VK_LMENU), held(VK_SHIFT), held(VK_LWIN) || held(VK_RWIN)) {
                    if !taken.swap(true, Relaxed) {
                        PostMessageW(BAR.load(Relaxed) as HWND, TILE_WINDOWS, wp, 0);
                    }
                    return 1;
                }
            }
            let mods = [(VK_CONTROL, shotcfg::CTRL), (VK_SHIFT, shotcfg::SHIFT), (VK_MENU, shotcfg::ALT), (VK_LWIN, shotcfg::WIN), (VK_RWIN, shotcfg::WIN)].into_iter().filter(|&(vk, _)| held(vk)).fold(0, |m, (_, bit)| m | bit);
            // the capture key is PrtSc or the one set on the Screenshots page; with Alt it takes the window in front
            let capture = shotcfg::owned(EXPLORER_UP.load(Relaxed), shot::ALWAYS.load(Relaxed), OTHER_CAPTURE.load(Relaxed), shot::KEY.load(Relaxed), k.vkCode, down0, mods);
            // Win+Shift+R is the screen recording: starts the picker for one, or stops the one in progress
            let win_shift_r = k.vkCode == b'R' as u32 && down0 && (held(VK_LWIN) || held(VK_RWIN)) && held(VK_SHIFT) && !held(VK_CONTROL) && !held(VK_MENU);
            if win_shift_r {
                WIN_ALONE.store(false, Relaxed);
                tap(); // a key between Win down and up, so Windows does not open its Start menu on the release
                PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 3, 0);
                return 1;
            }
            // Esc during a screenshot's delay or a recording's countdown stops it (the disc has no window that could take keys)
            if k.vkCode == VK_ESCAPE as u32 && down0 && snip::COUNTING.load(Relaxed) {
                snip::cancel();
            }
            if let Some(what) = capture
                && CAPTURE_ON.load(Relaxed)
            {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    if mods & (shotcfg::WIN | shotcfg::ALT) != 0 {
                        // a key between Win (or Alt) down and up: no Start menu on the release, and the window does not take the
                        // lone Alt as "open the menu bar"
                        tap();
                    }
                    let wp = match what {
                        shotcfg::Snip::Region => 0, // Win+Shift+S
                        shotcfg::Snip::Screen => 1,
                        shotcfg::Snip::Window => SNIP_WINDOW,
                    };
                    PostMessageW(BAR.load(Relaxed) as HWND, SNIP, wp, 0);
                }
                return 1;
            }
            // Win+Ctrl+Left/Right/D/F4 and Win+Ctrl+Shift+Left/Right: the bar's own desktops, while Explorer (which has these
            // keys for Windows' desktops) is not running. An arrow repeats as it is held (one desktop further each time, as
            // Windows does); D and F4 count once per press.
            if !EXPLORER_UP.load(Relaxed) && (held(VK_LWIN) || held(VK_RWIN)) && held(VK_CONTROL) && !held(VK_MENU)
                && let Some(wp) = desk_key(k.vkCode, held(VK_SHIFT))
            {
                let once = wp == desks_win::KEY_NEW || wp == desks_win::KEY_CLOSE;
                if !down0 {
                    if once {
                        DESK_KEY_DOWN.store(false, Relaxed);
                    }
                } else if !once || !DESK_KEY_DOWN.swap(true, Relaxed) {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, DESK_KEY, wp, 0);
                }
                return 1;
            }
            // Win+1..9: the n-th app button of the bar (Windows 11 taskbar behaviour)
            if (0x31..=0x39).contains(&k.vkCode) && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, WIN_NUM, k.vkCode as usize - 0x31, 0);
                }
                return 1;
            }
            // Win+Space / Win+Shift+Space: without explorer nobody switches the keyboard layout (Alt+Shift still works, the
            // system handles that one itself). Our own Start in front: the system switcher's request never reaches the elevated
            // bar (UIPI drops it), so it is done here too (#105).
            if (!system_switcher() || own_foreground()) && k.vkCode == VK_SPACE as u32 && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, NEXT_LANG, held(VK_SHIFT) as usize, 0);
                }
                return 1;
            }
            // Win+R: always our Run box, also while Explorer runs (lent to Settings, or not replaced): its own box is the plain one
            if k.vkCode == b'R' as u32 && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, WIN_RUN, 0, 0); // looking for rs-launcher's window is the bar's work
                }
                return 1;
            }
            // Win+I: Settings, ours while Explorer is not the shell (see `win_i_ours`)
            if win_i_ours(EXPLORER_UP.load(Relaxed), k.vkCode, held(VK_LWIN) || held(VK_RWIN), held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT)) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    std::thread::spawn(winrust_common::settings::open_win_i); // the hook must not wait for it
                }
                return 1;
            }
            // Win+arrows (snap, maximize, minimize; with Shift Left/Right: to the next monitor), Win+M, Win+Shift+M, Win+Home: Explorer's,
            // so ours without it. Win+Ctrl+arrows are the desktops' keys above.
            if let Some((msg, wp, lp)) = win_nav_key(EXPLORER_UP.load(Relaxed), k.vkCode, held(VK_LWIN) || held(VK_RWIN), held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT)) {
                if down0 && WIN_NAV_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, msg, wp, lp);
                }
                return 1;
            }
            // Win+Q: our search panel (see `win_q_ours`); the switch of the search key on the advanced page turns it off, as for Alt+Space
            if win_q_ours(EXPLORER_UP.load(Relaxed), k.vkCode, held(VK_LWIN) || held(VK_RWIN), held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT)) && alt_space_on() {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, ALT_SPACE, 0, 0);
                }
                return 1;
            }
            // Win+V: clipboard history is Explorer's; without it, ours (#171)
            if !EXPLORER_UP.load(Relaxed) && k.vkCode == b'V' as u32 && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, WIN_V, 0, 0);
                }
                return 1;
            }
            // Win+. and Win+;: the emoji picker is Explorer's (its text input host); without it, ours (#581)
            if !EXPLORER_UP.load(Relaxed) && (k.vkCode == VK_OEM_PERIOD as u32 || k.vkCode == VK_OEM_1 as u32) && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, WIN_EMOJI, 0, 0);
                }
                return 1;
            }
            // Win+X: our power-user menu (the one Start's right click opens); Explorer's needs its own taskbar, which is hidden
            if k.vkCode == b'X' as u32 && (held(VK_LWIN) || held(VK_RWIN)) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                if down0 {
                    WIN_ALONE.store(false, Relaxed);
                    tap(); // a key between Win down and up: no Start menu on release
                    PostMessageW(BAR.load(Relaxed) as HWND, WIN_X, 0, 0);
                }
                return 1;
            }
            let down = w == WM_KEYDOWN as usize || w == WM_SYSKEYDOWN as usize;
            let bar = BAR.load(Relaxed) as HWND;
            // Alt+Space on its own (no Ctrl, Shift or Win): our search panel. The key is swallowed, so rs-launcher's own hotkey
            // (the old search card) and the window menu never see it; the switch on the advanced page turns this off.
            if k.vkCode == VK_SPACE as u32 && !down {
                ALT_SPACE_HELD.store(false, Relaxed); // Alt may come up before the space does: any release ends the hold
            }
            if k.vkCode == VK_SPACE as u32 && k.flags & LLKHF_ALTDOWN != 0 && !held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_LWIN) && !held(VK_RWIN) && alt_space_on() {
                if down && !ALT_SPACE_HELD.swap(true, Relaxed) { // key repeat sends more downs: only the first one counts
                    tap(); // a key between Alt down and up: the program in front does not take the lone Alt as "open the menu bar"
                    PostMessageW(bar, ALT_SPACE, 0, 0);
                }
                return 1;
            }
            // Alt+Tab: our own switcher. Without explorer Windows only flips to the next window blindly, and a fullscreen
            // game often takes the focus straight back.
            if k.vkCode == VK_TAB as u32 && k.flags & LLKHF_ALTDOWN != 0 && GetAsyncKeyState(VK_CONTROL as i32) >= 0 {
                if down {
                    SWITCHING.store(true, Relaxed);
                    PostMessageW(bar, ALT_TAB, (GetAsyncKeyState(VK_SHIFT as i32) < 0) as usize, 0);
                }
                return 1;
            }
            if SWITCHING.load(Relaxed) {
                if k.vkCode == VK_ESCAPE as u32 && down {
                    SWITCHING.store(false, Relaxed);
                    PostMessageW(bar, ALT_UP, 1, 0);
                    return 1;
                }
                // the switcher owns these keys while open (they must not reach the app behind it, #92)
                if matches!(k.vkCode as u16, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_DELETE | VK_Q | VK_RETURN) {
                    if down {
                        match k.vkCode as u16 {
                            VK_LEFT | VK_UP => { PostMessageW(bar, ALT_TAB, 1, 0); }
                            VK_RIGHT | VK_DOWN => { PostMessageW(bar, ALT_TAB, 0, 0); }
                            VK_DELETE | VK_Q => { PostMessageW(bar, ALT_UP, 2, 0); } // Q closes the chosen window, as the hint says
                            _ => {
                                // Enter: switch now; the Alt release afterwards must not open the menu bar
                                SWITCHING.store(false, Relaxed);
                                PostMessageW(bar, ALT_UP, 0, 0);
                                tap();
                            }
                        }
                    }
                    return 1;
                }
                if matches!(k.vkCode as u16, VK_LMENU | VK_RMENU | VK_MENU) && !down {
                    SWITCHING.store(false, Relaxed);
                    PostMessageW(bar, ALT_UP, 0, 0);
                    // the target app must not take the lone Alt release as "open the menu bar": the release is sent again
                    // after a masking key (when Windows refuses our input, the real one gets through)
                    if !BLOCKED.load(Relaxed) && synth(Synth::Release(k.vkCode as u16)) {
                        return 1;
                    }
                }
            }
            if k.vkCode == VK_LWIN as u32 || k.vkCode == VK_RWIN as u32 {
                if down {
                    WIN_ALONE.store(true, Relaxed);
                } else {
                    // A lone Win *release* is what opens Windows' own Start: the real one is swallowed and the shell gets
                    // an E8 and then a synthetic Win-up (`win_release`), so it sees a key between down and up (no Start)
                    // and the Win key is still cleared for everything else (our own hook skips it: injected). A Win+key
                    // chord is never alone: the key down clears WIN_ALONE before the release.
                    let up = win_up(WIN_ALONE.swap(false, Relaxed), BLOCKED.load(Relaxed));
                    if up != WinUp::Chord {
                        STOCK_GUARD.store(now_ms() + GUARD_MS, Relaxed);
                        PostMessageW(BAR.load(Relaxed) as HWND, WIN_START, 0, 0);
                        if up == WinUp::Swallow && synth(Synth::Release(k.vkCode as u16)) {
                            return 1;
                        }
                    }
                }
            } else if down {
                WIN_ALONE.store(false, Relaxed); // Win+something else: a shortcut, not a Start press
            }
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}

// ---------- drawing ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_whose_release_never_came_does_not_swallow_the_next_one() {
        // F24 is no action's key: nothing is posted and no key is sent
        OWN_KEY_DOWN.store(0x87, Relaxed);
        // SAFETY: reads the keyboard's state only.
        unsafe { assert_eq!((own_key(0x87, true), own_key(0x87, false)), (None, None)) };
    }

    #[test]
    fn a_screenshot_tool_is_known_by_its_exe_and_session() {
        assert!(takes_prtsc("sHaReX.EXE") && takes_prtsc("Greenshot.exe") && takes_prtsc("Snipaste.exe") && takes_prtsc("picpick.exe"));
        assert!(!takes_prtsc("ShareX-helper.exe") && !takes_prtsc("SnippingTool.exe"));
        let here = session_of(std::process::id()).unwrap();
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert!(running_in(here, |n| n.eq_ignore_ascii_case(&me)));
        assert!(!running_in(here + 100, |n| n.eq_ignore_ascii_case(&me)), "another session's does not count");
    }

    #[test]
    fn the_processes_are_listed_only_while_prtsc_can_be_ours() {
        assert!(capture_list_needed(true, false, false, 0), "no Explorer: PrtSc is the bar's");
        assert!(capture_list_needed(true, true, true, 0) && capture_list_needed(true, true, true, shotcfg::PRTSC), "PrtSc under Explorer too");
        assert!(!capture_list_needed(false, false, true, 0), "the capture keys are off");
        assert!(!capture_list_needed(true, true, false, 0), "Explorer has PrtSc");
        assert!(!capture_list_needed(true, true, true, 0x72), "a key of the user's own: PrtSc stays Explorer's");
    }

    #[test]
    fn a_lone_win_is_swallowed_only_when_it_can_be_sent_again() {
        assert_eq!(win_up(false, false), WinUp::Chord);
        assert_eq!(win_up(false, true), WinUp::Chord);
        assert_eq!(win_up(true, false), WinUp::Swallow);
        assert_eq!(win_up(true, true), WinUp::Pass, "a swallowed release that cannot be sent leaves Win held");
        assert!(!synth(Synth::Release(VK_LWIN)), "no sending thread: the caller lets the real release through");
    }

    #[test]
    fn windows_start_is_pushed_back_only_right_after_our_win() {
        let start = r"c:\windows\systemapps\x\startmenuexperiencehost.exe";
        assert!(stock_start(start, 5000, 5000 + GUARD_MS));
        assert!(stock_start(r"C:\X\StartMenuExperienceHost.exe", 5000, 5000));
        assert!(!stock_start(start, 6201, 5000 + GUARD_MS), "a Start opened later is the user's");
        assert!(!stock_start(start, 5000, 0));
        assert!(!stock_start(r"c:\games\game.exe", 5000, 5000 + GUARD_MS));
    }

    #[test]
    fn ctrl_alt_t_is_the_terminal_and_ctrl_alt_w_the_tiling() {
        assert_eq!(ctrl_alt_key(0x54, true, true, false, false), Some(CTRL_ALT_T));
        assert_eq!(ctrl_alt_key(0x57, true, true, false, false), Some(CTRL_ALT_W));
        assert_eq!(ctrl_alt_key(0x52, true, true, false, false), None, "only these two keys");
    }

    #[test]
    fn win_i_is_taken_only_without_explorer_and_only_as_the_plain_chord() {
        assert!(win_i_ours(false, 0x49, true, false, false, false));
        assert!(!win_i_ours(true, 0x49, true, false, false, false), "Explorer is the shell: its own Win+I");
        assert!(!win_i_ours(false, 0x49, false, false, false, false), "I without Win");
        assert!(!win_i_ours(false, 0x49, true, true, false, false) && !win_i_ours(false, 0x49, true, false, true, false) && !win_i_ours(false, 0x49, true, false, false, true));
        assert!(!win_i_ours(false, 0x4F, true, false, false, false), "another key");
    }
    #[test]
    fn alt_prtsc_asks_for_the_window_and_the_other_capture_keys_as_before() {
        assert_eq!(snip_wp(true, false), 1);
        assert_eq!(snip_wp(true, true), SNIP_WINDOW);
        assert_eq!(snip_wp(false, false), 0);
        assert_eq!(snip_wp(false, true), 0, "Win+Shift+S has no Alt form");
        assert!(![0, 1, 2, 3, 4].contains(&SNIP_WINDOW), "not a message the snip tool already sends");
    }

    #[test]
    fn the_release_of_a_win_arrow_ends_its_hold_whatever_else_is_down() {
        let left = VK_LEFT as u32;
        assert_eq!(nav_held(left, left, false), 0, "also when Ctrl was pressed meanwhile: the hook asks this before any branch");
        assert_eq!(nav_held(left, left, true), left, "a key repeat keeps it");
        assert_eq!(nav_held(left, VK_RIGHT as u32, false), left, "another key's release");
    }

    #[test]
    fn win_arrows_m_and_home_are_ours_only_without_explorer_and_without_ctrl_or_alt() {
        let key = |up: bool, vk: u16, ctrl: bool, alt: bool, shift: bool| win_nav_key(up, vk as u32, true, ctrl, alt, shift);
        assert_eq!(key(false, VK_LEFT, false, false, false), Some((WIN_ARROW, 0, 0)));
        assert_eq!(key(false, VK_RIGHT, false, false, true), Some((WIN_ARROW, 1, 1)), "Shift: to the next monitor");
        assert_eq!(key(false, VK_UP, false, false, false), Some((WIN_ARROW, 2, 0)));
        assert_eq!(key(false, VK_DOWN, false, false, true), None, "Win+Shift+Down is Windows' own");
        assert_eq!(key(false, 0x4D, false, false, false), Some((WIN_MIN, 0, 0)));
        assert_eq!(key(false, 0x4D, false, false, true), Some((WIN_MIN, 1, 0)), "Win+Shift+M brings them back");
        assert_eq!(key(false, VK_HOME, false, false, false), Some((WIN_MIN, 2, 0)));
        assert_eq!(key(true, VK_LEFT, false, false, false), None, "Explorer does it");
        assert_eq!(key(false, VK_LEFT, true, false, false), None, "Win+Ctrl+Left is the desktops' key");
        assert_eq!(key(false, VK_LEFT, false, true, false), None);
        assert_eq!(win_nav_key(false, VK_LEFT as u32, false, false, false, false), None, "no Win");
        assert_eq!(key(false, 0x4E, false, false, false), None, "another key");
    }

    #[test]
    fn win_q_is_taken_only_without_explorer_and_only_as_the_plain_chord() {
        assert!(win_q_ours(false, 0x51, true, false, false, false));
        assert!(!win_q_ours(true, 0x51, true, false, false, false), "Explorer is the shell");
        assert!(!win_q_ours(false, 0x51, false, false, false, false), "Q without Win");
        assert!(!win_q_ours(false, 0x51, true, true, false, false) && !win_q_ours(false, 0x51, true, false, true, false) && !win_q_ours(false, 0x51, true, false, false, true));
        assert!(!win_q_ours(false, 0x53, true, false, false, false), "another key");
    }

    #[test]
    fn remote_desktop_and_vm_windows_are_told_from_dialogs_and_local_apps() {
        assert!(is_remote_desktop_window("TscShellContainerClass", "mstsc.exe"));
        assert!(!is_remote_desktop_window("#32770", "mstsc.exe"), "mstsc's connection dialog is local");
        for (cls, exe) in [("VMUIFrame", "vmware.exe"), ("Qt", "AnyDesk.exe"), ("x", "TeamViewer.EXE"), ("SDL_app", "qemu-system-x86_64.exe"), ("x", "vmconnect.exe")] {
            assert!(is_remote_desktop_window(cls, exe), "{cls} / {exe}");
        }
        assert!(!is_remote_desktop_window("#32768", "ToDesk.exe"), "its menu");
        assert!(!is_remote_desktop_window("Chrome_WidgetWin_1", "chrome.exe"));
        assert!(!is_remote_desktop_window("CabinetWClass", "explorer.exe"));
    }

    #[test]
    fn a_key_of_the_shortcuts_page_is_a_capture_key_with_the_same_bits() {
        assert_eq!((keys::CTRL, keys::SHIFT, keys::ALT, keys::WIN), (shotcfg::CTRL, shotcfg::SHIFT, shotcfg::ALT, shotcfg::WIN));
        assert_eq!(keys::Act::Screen.action().key, shotcfg::PRTSC);
        // a capture key that was taken away is no key at all, PrtSc included
        for (vk, mods) in [(shotcfg::PRTSC, 0), (shotcfg::PRTSC, shotcfg::ALT), (0, 0), (0xFF, 0)] {
            assert_eq!(shotcfg::owned(false, true, false, shotcfg::NO_KEY, vk, true, mods), None);
        }
        assert_eq!(shotcfg::key_caps(shotcfg::NO_KEY), ["\u{2014}"]);
    }

    #[test]
    fn the_desktop_keys() {
        assert_eq!(desk_key(0x25, false), Some(desks_win::KEY_LEFT));
        assert_eq!(desk_key(0x27, false), Some(desks_win::KEY_RIGHT));
        assert_eq!(desk_key(0x27, true), Some(desks_win::KEY_TAKE_RIGHT), "Shift: the window in front comes along");
        assert_eq!(desk_key(0x44, false), Some(desks_win::KEY_NEW));
        assert_eq!(desk_key(0x73, false), Some(desks_win::KEY_CLOSE));
        assert_eq!(desk_key(0x44, true), None, "Win+Ctrl+Shift+D is not ours");
        assert_eq!(desk_key(0x26, false), None, "nor Up");
    }

    #[test]
    fn altgr_shift_and_win_leave_the_keys_to_the_app() {
        assert_eq!(ctrl_alt_key(0x57, true, false, false, false), None, "AltGr is Ctrl + right Alt: AltGr+W types | on a Hungarian keyboard");
        assert_eq!(ctrl_alt_key(0x54, false, true, false, false), None);
        assert_eq!(ctrl_alt_key(0x54, true, true, true, false), None);
        assert_eq!(ctrl_alt_key(0x57, true, true, false, true), None);
    }
}
