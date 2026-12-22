//! Displays without a bar (after upstream #691): the "Other monitors" group of the bar's settings picks them, the bars put none
//! there. Explorer's own taskbar is hidden on every display anyway, so a display listed here has no taskbar at all. The main
//! display always keeps its bar.
//! %APPDATA%\topbar-hidden-monitors.txt has one monitor per line: its device path ("\\?\DISPLAY#DEL4321#5&1a2b&0&UID4353#{e6f0..}"),
//! which stays the same when the displays are rearranged, renumbered or made the main one. A listed display that becomes
//! the main one keeps its bar and is without one again once another display is the main one. The main bar's display is the
//! one chosen in %APPDATA%\topbar-bar-monitor.txt (a device path, after upstream #1049), else the primary one, also while
//! the chosen monitor is unplugged.
use std::{io, path::PathBuf};
use windows_sys::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("topbar-hidden-monitors.txt"))
}

/// The first active monitor that GDI display `gdi` (`\\.\DISPLAY2`, NUL-terminated) shows, as a duplicated display drives several:
/// its `DISPLAY_DEVICEW` with `flags` (`EDD_GET_DEVICE_INTERFACE_NAME` asks for the device path in `DeviceID`).
fn first_monitor(gdi: &[u16], flags: u32) -> Option<DISPLAY_DEVICEW> {
    const DISPLAY_DEVICE_ACTIVE: u32 = 1;
    if !gdi.contains(&0) {
        return None;
    }
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        // SAFETY: `gdi` is NUL-terminated (checked above), `dd` is a local of the size it declares.
        if unsafe { EnumDisplayDevicesW(gdi.as_ptr(), i, &mut dd, flags) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ACTIVE != 0 && dd.DeviceID[0] != 0 {
            return Some(dd);
        }
    }
    None
}

fn text(chars: &[u16]) -> String {
    String::from_utf16_lossy(&chars[..chars.iter().position(|&c| c == 0).unwrap_or(chars.len())])
}

/// The device path of the monitor that GDI display `gdi` (`\\.\DISPLAY2`, NUL-terminated) shows. None when Windows names none.
pub fn monitor_key(gdi: &[u16]) -> Option<String> {
    const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 1;
    first_monitor(gdi, EDD_GET_DEVICE_INTERFACE_NAME).map(|dd| text(&dd.DeviceID))
}

/// What Windows calls the monitor of GDI display `gdi` ("DELL U2415", "Generic PnP Monitor"); "" when it names none.
pub fn monitor_name(gdi: &[u16]) -> String {
    first_monitor(gdi, 0).map(|dd| text(&dd.DeviceString)).unwrap_or_default()
}

/// The number in a GDI name: `\\.\DISPLAY2` is 2.
pub fn display_number(gdi: &[u16]) -> Option<u32> {
    let s = text(gdi);
    s.rsplit("DISPLAY").next().and_then(|n| n.parse().ok())
}

/// The file as it is now ("" when there is none). The bar compares it with what it applied last.
pub fn list() -> String {
    file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

/// `key` is one of the lines of `list` (device paths are ASCII; Windows does not keep their case the same everywhere).
pub fn listed(list: &str, key: &str) -> bool {
    list.lines().any(|l| l.trim().eq_ignore_ascii_case(key))
}

/// `list` with `key` added (`hidden`) or taken out; empty lines and other spellings of the same key go.
fn with(list: &str, key: &str, hidden: bool) -> String {
    let mut v: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case(key)).collect();
    if hidden {
        v.push(key);
    }
    v.iter().map(|l| format!("{l}\n")).collect()
}

pub fn set_hidden(key: &str, hidden: bool) -> io::Result<()> {
    let f = file().ok_or(io::ErrorKind::NotFound)?;
    match with(&list(), key, hidden) {
        s if s.is_empty() => std::fs::remove_file(f).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        s => {
            // the bar reads the file once a second: it must see the old list or the new one, never a half-written one
            let tmp = f.with_extension(format!("{}.tmp", std::process::id()));
            std::fs::write(&tmp, s).and_then(|()| std::fs::rename(&tmp, &f)).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })
        }
    }
}

/// Every display shows a bar again and the main bar is on the primary one (the bar's reset).
pub fn clear() {
    for f in [file(), main_file()].into_iter().flatten() {
        let _ = std::fs::remove_file(f);
    }
}

fn main_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("topbar-bar-monitor.txt"))
}

/// The device path of the monitor chosen for the main bar; "" for the primary one.
pub fn main_choice() -> String {
    main_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().trim().to_string()
}

/// `key`: a device path (`monitor_key`), or "" for the primary monitor.
pub fn set_main_choice(key: &str) -> io::Result<()> {
    let f = main_file().ok_or(io::ErrorKind::NotFound)?;
    if key.is_empty() {
        std::fs::remove_file(f).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        std::fs::write(f, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = r"\\?\DISPLAY#SAM0F9E#5&2a7c&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
    const B: &str = r"\\?\DISPLAY#DEL4321#5&1b2c&0&UID4354#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";

    #[test]
    fn a_display_is_listed_whatever_the_case() {
        let l = with("", A, true);
        assert!(listed(&l, A) && listed(&l, &A.to_lowercase()) && !listed(&l, B));
        assert!(!listed("", A));
    }

    #[test]
    fn hiding_and_showing_keep_the_other_displays() {
        let l = with(&with("", A, true), B, true);
        assert_eq!(l, format!("{A}\n{B}\n"));
        assert_eq!(with(&l, A, true), format!("{B}\n{A}\n")); // listed once
        assert_eq!(with(&l, &A.to_lowercase(), false), format!("{B}\n"));
        assert_eq!(with(&format!("{A}\r\n\r\n"), A, false), "");
    }

    #[test]
    fn a_gdi_name_has_its_number() {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        assert_eq!([r"\\.\DISPLAY2", r"\\.\DISPLAY12", "DISPLAYx", ""].map(|s| display_number(&w(s))), [Some(2), Some(12), None, None]);
    }
}
