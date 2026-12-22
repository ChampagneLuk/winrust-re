//! Thumbnails of the pictures and videos on the desktop (#1123): in the list view's own image list, in place of the type
//! icon. The shell makes them (the file manager's code) on a thread of their own; until one arrives, and when there is none,
//! the type icon stays. Never for a file that is only in the cloud: reading it would download it.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::{cell::RefCell, collections::HashMap, sync::{OnceLock, mpsc::{Sender, channel}}};
use windows::Win32::{System::Com::{COINIT_MULTITHREADED, CoInitializeEx}, UI::Shell::{SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY}};

pub(crate) const WM_THUMB: u32 = WM_APP + 33; // desktop: a thumbnail was made: wp = Box<Made>

/// What a picture was asked for: the file as it was (date and size) and the image list it goes into.
#[derive(Clone)]
pub(crate) struct Ask { hwnd: isize, path: PathBuf, stamp: (u64, u64), il: isize, px: i32 }

/// The thread's answer.
pub(crate) struct Made { ask: Ask, picture: Option<(i32, i32, Vec<u32>)> }

/// A file's place in the image list (-1: none, so far or at all) and the date and size it was asked for.
struct Item { stamp: (u64, u64), slot: i32 }

thread_local! {
    static ITEMS: RefCell<HashMap<PathBuf, Item>> = RefCell::new(HashMap::new());
}

/// The files that get one: by name, so nothing is read for it.
pub(crate) fn wanted(name: &str) -> bool {
    let p = Path::new(name);
    is_pic(p) || is_vid(p)
}

/// The thumbnail of the file at `path`, `px` pixels or bigger; None for a file that is only in the cloud. The caller's
/// thread has COM.
fn picture(path: &Path, px: i32) -> Option<(i32, i32, Vec<u32>)> {
    if fs::metadata(path).ok()?.file_attributes() & winrust_common::content::IN_CLOUD != 0 { return None; }
    fm::live::shell_image(path, px, SIIGBF_BIGGERSIZEOK | SIIGBF_THUMBNAILONLY)
}

fn worker() -> &'static Sender<Ask> {
    static TX: OnceLock<Sender<Ask>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = channel::<Ask>();
        // shortcut: one thread, a desktop holds a handful of files; more of them if a slow video holds the rest up
        std::thread::spawn(move || {
            // SAFETY: COM for this thread.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            for ask in rx {
                let picture = picture(&ask.path, ask.px);
                fm::live::post_boxed(ask.hwnd, WM_THUMB, Made { ask, picture });
            }
        });
        tx
    })
}

/// The image of the file's thumbnail in the desktop's list, if it has one by now; a file not asked about yet (or changed
/// since) is asked about, and its old picture stands meanwhile.
pub(crate) fn image(hwnd: HWND, path: PathBuf, stamp: (u64, u64)) -> Option<i32> {
    let (il, px) = icons::list();
    if il == 0 { return None; }
    let slot = ITEMS.with_borrow_mut(|m| {
        let known = m.get(&path);
        let slot = known.map_or(-1, |i| i.slot);
        if known.is_none_or(|i| i.stamp != stamp) {
            m.insert(path.clone(), Item { stamp, slot });
            let _ = worker().send(Ask { hwnd: hwnd as isize, path, stamp, il, px });
        }
        slot
    });
    (slot >= 0).then_some(slot)
}

/// Puts an answer into the list: the file whose row is to be drawn again. None when the answer is no longer wanted (the
/// list was made anew, the file changed again) or changes nothing.
pub(crate) unsafe fn got(made: Made) -> Option<PathBuf> {
    let Made { ask, picture } = made;
    if icons::list().0 != ask.il { return None; }
    ITEMS.with_borrow_mut(|m| {
        let item = m.get_mut(&ask.path).filter(|i| i.stamp == ask.stamp)?;
        let Some((w, h, px)) = picture else {
            // it has none (any more): the type icon
            return (std::mem::replace(&mut item.slot, -1) >= 0).then_some(ask.path);
        };
        let hicon = icons::scaled(w, h, px, icons::PX_PARGB, ask.px);
        if hicon.is_null() { return None; }
        let slot = ImageList_ReplaceIcon(ask.il as _, item.slot, hicon);
        DestroyIcon(hicon);
        if slot < 0 { return None; }
        item.slot = slot;
        Some(ask.path)
    })
}

/// The list was made anew (another size or scale): every picture is asked for again.
pub(crate) fn clear() {
    ITEMS.with_borrow_mut(HashMap::clear);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_OFFLINE, SetFileAttributesW};

    /// A 64 x 32 red 24-bit bitmap file.
    fn bitmap(path: &Path) {
        let (w, h) = (64u32, 32u32);
        let data = w * h * 3;
        let mut b = b"BM".to_vec();
        for v in [54 + data, 0, 54, 40, w, h] { b.extend(v.to_le_bytes()); }
        b.extend(1u16.to_le_bytes());
        b.extend(24u16.to_le_bytes());
        b.extend([0; 24]);
        for _ in 0..w * h { b.extend([0, 0, 255]); }
        fs::write(path, b).unwrap();
    }

    #[test]
    fn pictures_and_videos_get_one_by_their_name() {
        assert!(["a.JPG", r"C:\Users\Public\Desktop\b.png", "c.heic", "d.mp4"].iter().all(|n| wanted(n)));
        assert!(["a.txt", "b.lnk", "c.exe", "Folder", "::{645FF040-5081-101B-9F08-00AA002F954E}"].iter().all(|n| !wanted(n)));
    }

    #[test]
    fn a_picture_has_a_thumbnail_unless_it_is_only_in_the_cloud() {
        let _turn = icons::SHELL_ICONS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // SAFETY: COM for this thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let f = env::temp_dir().join(format!("rx-thumb-{}.bmp", std::process::id()));
        bitmap(&f);
        let here = picture(&f, 48);
        // what a cloud placeholder says of itself; the file is all here, so only the attribute can refuse it
        let attributes = |a| assert_ne!(unsafe { SetFileAttributesW(w(&f.to_string_lossy()).as_ptr(), a) }, 0);
        attributes(FILE_ATTRIBUTE_OFFLINE);
        let cloud = picture(&f, 48);
        attributes(FILE_ATTRIBUTE_NORMAL);
        let _ = fs::remove_file(&f);
        let (tw, th, px) = here.expect("the shell has a thumbnail of a bitmap");
        assert!(tw == 2 * th && px[0] == 0xFFFF_0000, "{tw} x {th} {:08X}", px[0]);
        assert!(cloud.is_none());
    }

    #[test]
    fn an_answer_takes_the_type_icons_place_until_the_list_is_made_anew() {
        gdi::gdiplus_start();
        unsafe {
            let il = ImageList_Create(32, 32, ILC_COLOR32 | ILC_MASK, 4, 4) as isize;
            icons::adopt(il, 32);
            let path = PathBuf::from(r"C:\no-such-desktop\photo.jpg");
            assert_eq!(image(ptr::null_mut(), path.clone(), (1, 1)), None, "asked, not there yet");
            let answer = |stamp, picture| Made { ask: Ask { hwnd: 0, path: path.clone(), stamp, il, px: 32 }, picture };
            let red = || Some((64, 32, vec![0xFFFF_0000; 64 * 32]));
            assert_eq!(got(answer((1, 1), red())), Some(path.clone()));
            let slot = image(ptr::null_mut(), path.clone(), (1, 1)).expect("its thumbnail");
            assert_eq!(ImageList_GetImageCount(il as _), slot + 1);
            // the file changed: the old picture stands until the new one, which takes the same place
            assert_eq!(image(ptr::null_mut(), path.clone(), (2, 1)), Some(slot));
            assert_eq!(got(answer((1, 1), red())), None, "an answer for the file as it was");
            assert_eq!(got(answer((2, 1), red())), Some(path.clone()));
            assert_eq!(ImageList_GetImageCount(il as _), slot + 1);
            icons::adopt(0, 32); // destroys the list
            assert_eq!(got(answer((2, 1), red())), None);
            assert_eq!(image(ptr::null_mut(), path, (2, 1)), None);
        }
    }
}
