//! The keyboard while a line of the Shortcuts page waits for a combination. The bar and Windows take Win+D or Alt+Space before a
//! window sees them, so a hook of our own, set last and so asked first, takes the keys and tells the window what was pressed
//! (`app::MSG_KEY`). It is there only while the line waits and this window is in front, plus until the keys that were held are let
//! go; it goes with the process.
use std::cell::{Cell, RefCell};

use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{CallNextHookEx, GetForegroundWindow, KBDLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN},
};

use crate::keyspage::{Press, Rec};

thread_local! {
    // the hook runs on the thread that set it, the window's, between its messages
    static HOOK: Cell<isize> = const { Cell::new(0) };
    static HWND: Cell<isize> = const { Cell::new(0) };
    static REC: RefCell<Rec> = RefCell::new(Rec::default());
}

fn unhook() {
    let h = HOOK.replace(0);
    if h != 0 {
        // SAFETY: the hook of `record`, taken out once.
        unsafe { UnhookWindowsHookEx(h as _) };
    }
}

unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        // SAFETY: Windows hands a low-level keyboard hook this struct.
        let k = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        let down = w == WM_KEYDOWN as usize || w == WM_SYSKEYDOWN as usize;
        let hwnd = HWND.get();
        // SAFETY: a plain query.
        let front = unsafe { GetForegroundWindow() } as isize == hwnd;
        let (press, idle) = REC.with_borrow_mut(|r| {
            if !front {
                // another window came to the front: its keys are not ours (the window hears of it by itself and stops waiting)
                *r = Rec::default();
                r.end();
            }
            (r.key(k.vkCode, down), r.idle())
        });
        if let Press::Combo(c) = press {
            winrust_ui::window::post(hwnd, crate::app::MSG_KEY, c as usize, 0);
        }
        if idle {
            unhook();
        }
        if press != Press::Pass {
            return 1;
        }
    }
    // SAFETY: the arguments as they came.
    unsafe { CallNextHookEx(std::ptr::null_mut(), n, w, l) }
}

/// Starts or stops waiting for a combination for the window `hwnd` of this thread.
pub fn record(hwnd: isize, on: bool) {
    if !on {
        let idle = REC.with_borrow_mut(|r| {
            r.end();
            r.idle()
        });
        if idle {
            unhook();
        }
        return;
    }
    unhook();
    HWND.set(hwnd);
    REC.with_borrow_mut(|r| *r = Rec::default());
    // SAFETY: a hook procedure of this module, called on this thread, which has a message loop.
    HOOK.set(unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0) } as isize);
}
