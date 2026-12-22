//! Replacement for desktop-hotkeys.ps1: Win+1/2/3 -> desktop 1/2/3, Win+` -> previous desktop, Win+E -> our file manager,
//! (with the topbar running Win+1..9 are its app buttons and the desktops are Win+Ctrl+1..3) Win+D -> show desktop, Win+I -> Settings. Win+E/D/I are done here, not left to Explorer: with topbar (and rust-explorer)
//! Explorer's taskbar is hidden or gone and it stops answering them although it still holds the hotkeys.
//! No undocumented COM: the current desktop comes from the registry, switching sends Ctrl+Win+Left/Right
//! (Win is already held by the user). shortcut: relies on the system shortcuts being enabled.
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering::Relaxed};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Registry::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static PREV: AtomicUsize = AtomicUsize::new(usize::MAX);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static HELD: AtomicU32 = AtomicU32::new(0); // the Win+letter key still down: auto-repeat must not toggle the desktop again and again

/// (current index, desktop count) from the registry.
fn desktops() -> Option<(usize, usize)> {
    let key: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops\0".encode_utf16().collect();
    let get = |name: &str| -> Option<Vec<u8>> {
        let n: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        let mut buf = vec![0u8; 1024];
        let mut len = buf.len() as u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), n.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
        (r == 0).then(|| { buf.truncate(len as usize); buf })
    };
    index_in(&get("VirtualDesktopIDs")?, &get("CurrentVirtualDesktop")?)
}

fn index_in(ids: &[u8], cur: &[u8]) -> Option<(usize, usize)> {
    let i = ids.as_chunks::<16>().0.iter().position(|c| c.as_slice() == cur)?;
    Some((i, ids.len() / 16))
}

fn tap(vk: u16, up: bool) -> INPUT {
    let mut i: INPUT = unsafe { std::mem::zeroed() };
    i.r#type = INPUT_KEYBOARD;
    i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
    i
}

fn send(keys: &[INPUT]) {
    unsafe { SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32) };
}

/// Win+E: rust-explorer when it is installed (the newest of its copies), else Explorer.
/// Null std handles: this process has no console (FreeConsole) and a child that inherits the invalid ones fails to start.
fn open_files() {
    use std::{path::PathBuf, process::{Command, Stdio}};
    let mine = std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join(r"plugin-launcher\bin\rust-explorer.exe"));
    let beside = std::env::current_exe().ok().map(|e| e.with_file_name("rust-explorer.exe"));
    let installed = Some(winrust_common::system::program_files().join(r"rust-explorer\rust-explorer.exe"));
    // not installed: Explorer, whatever copies lie around (a stale user-folder one opened windows without an icon);
    // installed: the newest copy wins, so a stale one in the user's folder never shadows it (two bar buttons, old UI)
    // elevated (the bar's helper can be): only the Program Files copy, which a normal process cannot replace, never a newer one
    // from a folder the user owns
    let copies = if winrust_common::proc::elevated() { vec![installed.clone()] } else if installed.as_ref().is_some_and(|p| p.is_file()) { vec![installed, mine, beside] } else { vec![] };
    let exe = copies.into_iter().flatten().filter(|p| p.is_file()).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max().map(|(_, p)| p).unwrap_or_else(winrust_common::proc::system_explorer);
    let _ = Command::new(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn open_settings() {
    winrust_common::settings::open_win_i();
}

/// What Win+<key> does here instead of in Explorer. Win+E only while our file manager replaces Explorer (`file_manager`,
/// asked for that key alone): without it the key is left to Windows or to another file manager's own integration.
fn win_action(vk: u32, file_manager: impl FnOnce() -> bool) -> Option<fn()> {
    match vk {
        0x45 => file_manager().then_some(open_files as fn()), // E
        0x44 => Some(winrust_common::desktop::toggle_shortcut), // D
        0x49 => Some(open_settings),                     // I
        _ => None,
    }
}

fn go(target: usize) {
    let Some((cur, count)) = desktops() else { return };
    if target == cur || target >= count { return }
    PREV.store(cur, Relaxed);
    let key = if target > cur { VK_RIGHT } else { VK_LEFT };
    // Win+Ctrl+Arrow, whole: this runs on its own thread, so Win may be up by now, and then a bare Ctrl+Arrow would go to the
    // focused app (caret, sheet, tab). A modifier the user still holds is neither pressed again nor released: letting go of
    // their Ctrl would make the next Ctrl+C do nothing until they pressed it afresh.
    let held = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 };
    for _ in 0..cur.abs_diff(target) {
        let (ctrl, win) = (held(VK_CONTROL), held(VK_LWIN) || held(VK_RWIN));
        let mut keys = Vec::with_capacity(6);
        if !ctrl { keys.push(tap(VK_CONTROL, false)); }
        if !win { keys.push(tap(VK_LWIN, false)); }
        keys.extend([tap(key, false), tap(key, true)]);
        if !win { keys.push(tap(VK_LWIN, true)); }
        if !ctrl { keys.push(tap(VK_CONTROL, true)); }
        send(&keys);
    }
}

/// What the Shortcuts page of the settings says of a key with Win and whatever else is down (read on these few keys only).
fn not_ours(vk: u32) -> bool {
    use winrust_common::keys;
    let mods = [(VK_CONTROL, keys::CTRL), (VK_SHIFT, keys::SHIFT), (VK_MENU, keys::ALT)].into_iter().filter(|&(vk, _)| unsafe { GetAsyncKeyState(vk as i32) } < 0).fold(keys::WIN, |m, (_, bit)| m | bit);
    keys::now().not_default(vk, mods) // no file is read inside the hook: see `run`
}

unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        let k = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        let win = unsafe { (GetAsyncKeyState(VK_LWIN as i32) | GetAsyncKeyState(VK_RWIN as i32)) as u16 & 0x8000 != 0 };
        if (w == WM_KEYUP as usize || w == WM_SYSKEYUP as usize) && HELD.load(Relaxed) == k.vkCode {
            HELD.store(0, Relaxed); // also when Win was let go first
        }
        // a combination the Shortcuts page of the settings gave to another action, or took from these: the bar's hook, or nobody's
        if win && k.flags & LLKHF_INJECTED == 0 && matches!(k.vkCode, 0x44 | 0x45 | 0x49 | 0x31..=0x33 | 0xC0) && not_ours(k.vkCode) {
            return unsafe { CallNextHookEx(HOOK.load(Relaxed) as _, n, w, l) };
        }
        if win && k.flags & LLKHF_INJECTED == 0 && let Some(act) = win_action(k.vkCode, || winrust_common::replacement_file_manager().is_some()) {
            // swallow it so Explorer's own handler (if it still answers) does not act as well
            if w == WM_KEYDOWN as usize && HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                send(&[tap(0xE8, false), tap(0xE8, true)]); // Win release must not open Start
                std::thread::spawn(act);
            }
            return 1;
        }
        // with the topbar running Win+1..9 belong to its app buttons (like the Windows taskbar): desktops are Win+Ctrl+1..3 then
        // (the window search only for Win+1..3: on every key it slowed all typing down, #308)
        let digit = win && (0x31..=0x33).contains(&k.vkCode);
        let bar = digit && unsafe { !FindWindowW("topbar\0".encode_utf16().collect::<Vec<u16>>().as_ptr(), std::ptr::null()).is_null() };
        let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000 != 0 };
        let id = match k.vkCode { 0x31..=0x33 if !bar || ctrl => Some(k.vkCode as usize - 0x31), 0xC0 => Some(usize::MAX), _ => None };
        if let (Some(id), true, false) = (id, win, k.flags & LLKHF_INJECTED != 0) {
            if w == WM_KEYDOWN as usize {
                // unassigned key tap stops Win release from opening Start; switching runs off the hook thread
                send(&[tap(0xE8, false), tap(0xE8, true)]);
                std::thread::spawn(move || go(if id == usize::MAX { PREV.load(Relaxed) } else { id }));
            }
            return 1;
        }
    }
    unsafe { CallNextHookEx(HOOK.load(Relaxed) as _, n, w, l) }
}

pub fn run() -> i32 {
    // Windows takes a slow hook out of the chain: the hook goes by what was read last, and the file is looked at from here
    winrust_common::keys::refresh();
    let h = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0) };
    if h.is_null() { eprintln!("hook failed"); return 1 }
    HOOK.store(h as isize, Relaxed);
    unsafe { SetTimer(std::ptr::null_mut(), 0, 1000, None) };
    let mut m: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) } > 0 {
        if m.message == WM_TIMER {
            winrust_common::keys::refresh();
        }
    }
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn win_e_is_ours_only_with_our_file_manager_in_place_of_explorer() {
        assert!(super::win_action(0x45, || false).is_none(), "left to Windows");
        assert!(super::win_action(0x45, || true).is_some());
        assert!(super::win_action(0x44, || false).is_some() && super::win_action(0x49, || false).is_some());
    }

    #[test]
    fn finds_index() {
        let ids = [[1u8; 16], [2; 16], [3; 16]].concat();
        assert_eq!(super::index_in(&ids, &[2; 16]), Some((1, 3)));
        assert_eq!(super::index_in(&ids, &[9; 16]), None);
    }
}
