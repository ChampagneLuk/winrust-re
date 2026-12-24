//! The project's glass app icons (`assets/icons/`, drawn by `scripts/icons/make.mjs`) for the places where our UI draws a
//! program or a place of Windows itself. A const costs an exe nothing until it names it; a picture is decoded only when asked.

use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, LR_DEFAULTCOLOR};

macro_rules! art {
    ($($name:ident = $file:literal),+ $(,)?) => {
        $(pub const $name: &[u8] = include_bytes!($file);)+
    };
}

art!(
    APP = "../../assets/icons/app.ico",
    APPS = "../../assets/icons/apps.ico",
    BACKUP = "../../assets/icons/backup.ico",
    BIN = "../../assets/icons/bin.ico",
    BINFULL = "../../assets/icons/binfull.ico",
    CALC = "../../assets/icons/calc.ico",
    CALENDAR = "../../assets/icons/calendar.ico",
    CAMERA = "../../assets/icons/camera.ico",
    CHARMAP = "../../assets/icons/charmap.ico",
    CLOCK = "../../assets/icons/clock.ico",
    CMD = "../../assets/icons/cmd.ico",
    COMPMGMT = "../../assets/icons/compmgmt.ico",
    CONTROL = "../../assets/icons/control.ico",
    DEVICES = "../../assets/icons/devices.ico",
    DM = "../../assets/icons/dm.ico",
    DMAP = "../../assets/icons/dmap.ico",
    EVENTS = "../../assets/icons/events.ico",
    EXPLORER = "../../assets/icons/explorer.ico",
    FEEDBACK = "../../assets/icons/feedback.ico",
    GAMEBAR = "../../assets/icons/gamebar.ico",
    HELP = "../../assets/icons/help.ico",
    MAGNIFIER = "../../assets/icons/magnifier.ico",
    MAIL = "../../assets/icons/mail.ico",
    MAPS = "../../assets/icons/maps.ico",
    MOVIES = "../../assets/icons/movies.ico",
    MUSIC = "../../assets/icons/music.ico",
    NARRATOR = "../../assets/icons/narrator.ico",
    NETWORK = "../../assets/icons/network.ico",
    N_ISL = "../../assets/icons/n_isl.ico",
    N_KEYS = "../../assets/icons/n_keys.ico",
    N_START = "../../assets/icons/n_start.ico",
    N_WIN = "../../assets/icons/n_win.ico",
    NOTEPAD = "../../assets/icons/notepad.ico",
    OSK = "../../assets/icons/osk.ico",
    PAINT = "../../assets/icons/paint.ico",
    PEOPLE = "../../assets/icons/people.ico",
    PERFMON = "../../assets/icons/perfmon.ico",
    PHONE = "../../assets/icons/phone.ico",
    PHOTO = "../../assets/icons/photo.ico",
    POWER = "../../assets/icons/power.ico",
    POWERSHELL = "../../assets/icons/powershell.ico",
    RECORDER = "../../assets/icons/recorder.ico",
    REGEDIT = "../../assets/icons/regedit.ico",
    REMOTE = "../../assets/icons/remote.ico",
    RESMON = "../../assets/icons/resmon.ico",
    RUN = "../../assets/icons/run.ico",
    SCHEDULER = "../../assets/icons/scheduler.ico",
    SCREEN = "../../assets/icons/screen.ico",
    SECURITY = "../../assets/icons/security.ico",
    SERVICES = "../../assets/icons/services.ico",
    SETTINGS = "../../assets/icons/settings.ico",
    SNIP = "../../assets/icons/snip.ico",
    STICKY = "../../assets/icons/sticky.ico",
    STORE = "../../assets/icons/store.ico",
    SYSINFO = "../../assets/icons/sysinfo.ico",
    TERM = "../../assets/icons/term.ico",
    TIPS = "../../assets/icons/tips.ico",
    TM = "../../assets/icons/tm.ico",
    TOPBAR = "../../assets/icons/topbar.ico",
    VIDEO = "../../assets/icons/video.ico",
    WEATHER = "../../assets/icons/weather.ico",
);

/// The frame of an `.ico` for `px` pixels, with its size: the smallest one that is at least that (the renderer scales it
/// down), else the biggest.
pub fn frame(ico: &[u8], px: u32) -> Option<(u32, &[u8])> {
    let count = usize::from(u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?));
    let dword = |at: usize| Some(u32::from_le_bytes(ico.get(at..at + 4)?.try_into().ok()?) as usize);
    let frames = (0..count).filter_map(|i| {
        let e = 6 + 16 * i;
        let side = match *ico.get(e)? {
            0 => 256,
            n => u32::from(n),
        };
        let (len, at) = (dword(e + 8)?, dword(e + 12)?);
        Some((side, ico.get(at..at.checked_add(len)?)?))
    });
    frames.min_by_key(|&(side, _)| if side >= px { (0, side) } else { (1, u32::MAX - side) })
}

/// An `HICON` of one of the consts above for `px` pixels, at the frame's own size; 0 if it cannot be made. The caller owns it
/// (`DestroyIcon`).
pub fn hicon(ico: &[u8], px: i32) -> isize {
    let Some((side, png)) = frame(ico, px.max(1) as u32) else { return 0 };
    // SAFETY: a PNG frame of the given length; the icon copies what it needs.
    unsafe { CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x0003_0000, side as i32, side as i32, LR_DEFAULTCOLOR) as isize }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_for_a_size_is_the_next_one_up() {
        for (want, got) in [(1, 16), (16, 16), (20, 24), (32, 32), (65, 96), (96, 96), (300, 96)] {
            assert_eq!(frame(CALC, want).unwrap().0, got, "{want} px");
        }
        assert!(frame(&[], 16).is_none());
    }

    #[test]
    fn every_frame_is_a_png_windows_makes_an_icon_of() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
        assert!(frame(CALC, 16).unwrap().1.starts_with(b"\x89PNG"));
        let ic = hicon(CALC, 32);
        assert_ne!(ic, 0);
        // SAFETY: the icon made above.
        unsafe { DestroyIcon(ic as HICON) };
    }
}
