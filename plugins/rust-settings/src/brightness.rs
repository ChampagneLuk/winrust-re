//! The brightness of the built-in screen, the two ways the bar's quick settings use: the video driver (`\\.\LCD`,
//! IOCTL_VIDEO_QUERY/SET_DISPLAY_BRIGHTNESS) and, where it does not answer, WMI's monitor classes. Neither needs
//! administrator rights; both are asked on a worker, and the last answer is kept.
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
};

use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{IO::DeviceIoControl, Power::GetSystemPowerStatus},
};

use crate::sys::wide;

const QUERY: u32 = 0x23_0498; // IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: (policy, AC %, DC %)
const SET: u32 = 0x23_049C; // IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: the same three bytes (policy 3: both)

/// 0..=100; -1: no panel that answers (or not asked yet).
static LEVEL: AtomicI32 = AtomicI32::new(-1);
static READING: AtomicBool = AtomicBool::new(false);

fn lcd(code: u32, input: Option<[u8; 3]>) -> Option<[u8; 3]> {
    // SAFETY: NUL-terminated path, three-byte buffers as the codes take, the handle closed.
    unsafe {
        let h = CreateFileW(wide(r"\\.\LCD").as_ptr(), 0xC000_0000, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let (mut out, mut n) = ([0u8; 3], 0u32);
        let ok = match input {
            Some(i) => DeviceIoControl(h, code, i.as_ptr().cast(), 3, null_mut(), 0, &mut n, null_mut()),
            None => DeviceIoControl(h, code, null(), 0, out.as_mut_ptr().cast(), 3, &mut n, null_mut()),
        } != 0;
        CloseHandle(h);
        ok.then_some(out)
    }
}

/// The level of the source the PC runs on out of the driver's answer.
fn of_source(answer: [u8; 3], mains: bool) -> u8 {
    if mains { answer[1] } else { answer[2] }
}

fn mains() -> bool {
    // SAFETY: a plain query into a local.
    unsafe {
        let mut s = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) == 0 || s.ACLineStatus != 0
    }
}

/// Asks the panel again; `done` runs when the answer is another one than before.
pub fn read(done: impl FnOnce() + Send + 'static) {
    if READING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let v = lcd(QUERY, None).map(|a| i32::from(of_source(a, mains()))).filter(|v| *v <= 100).or_else(wmi::read);
        let v = v.filter(|v| (0..=100).contains(v)).unwrap_or(-1);
        let changed = LEVEL.swap(v, Relaxed) != v;
        READING.store(false, Relaxed);
        if changed {
            done();
        }
    });
}

/// The last answer, 0..=1.
pub fn level() -> Option<f32> {
    u8::try_from(LEVEL.load(Relaxed)).ok().map(|v| f32::from(v) / 100.0)
}

/// Sets the panel to `v` (0..=1). Of the writes a drag starts, each writes the level asked for last.
pub fn set(v: f32) {
    LEVEL.store((v.clamp(0.0, 1.0) * 100.0).round() as i32, Relaxed);
    std::thread::spawn(|| {
        let b = LEVEL.load(Relaxed).clamp(0, 100) as u8;
        if lcd(SET, Some([3, b, b])).is_none() {
            wmi::set(b);
        }
    });
}

/// `root\WMI`'s WmiMonitorBrightness and WmiMonitorBrightnessMethods, for a panel whose driver has no IOCTL.
mod wmi {
    use windows::{
        Win32::System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoTaskMemFree, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE},
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Variant::{VARENUM, VARIANT, VT_I4, VT_UI1, VariantClear, VariantToInt32, VariantToStringAlloc},
            Wmi::{IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator},
        },
        core::{BSTR, HSTRING},
    };

    fn connect() -> Option<IWbemServices> {
        // SAFETY: COM objects made and used on this worker.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
            let svc = loc.ConnectServer(&BSTR::from(r"root\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
            CoSetProxyBlanket(&svc, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
            Some(svc)
        }
    }

    fn first(svc: &IWbemServices, class: &str) -> Option<IWbemClassObject> {
        // SAFETY: a query on a live connection; five seconds at most for the first object.
        unsafe {
            let e = svc.ExecQuery(&BSTR::from("WQL"), &BSTR::from(format!("SELECT * FROM {class}")), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
            let (mut objects, mut n) = ([None], 0);
            let _ = e.Next(5000, &mut objects, &mut n);
            objects[0].take()
        }
    }

    fn get(o: &IWbemClassObject, name: &str) -> Option<VARIANT> {
        let mut v = VARIANT::default();
        // SAFETY: the value goes into a local.
        unsafe { o.Get(&HSTRING::from(name), 0, &mut v, None, None).ok().map(|()| v) }
    }

    pub fn read() -> Option<i32> {
        let mut v = get(&first(&connect()?, "WmiMonitorBrightness")?, "CurrentBrightness")?;
        // SAFETY: the variant is ours, cleared once.
        unsafe {
            let r = VariantToInt32(&v).ok();
            let _ = VariantClear(&mut v);
            r
        }
    }

    fn put(o: &IWbemClassObject, name: &str, vt: VARENUM, value: i32) -> Option<()> {
        let mut v = VARIANT::default();
        // SAFETY: a plain number of the kind `vt` says.
        unsafe {
            let inner = &mut *v.Anonymous.Anonymous;
            inner.vt = vt;
            if vt == VT_UI1 { inner.Anonymous.bVal = value as u8 } else { inner.Anonymous.lVal = value }
            o.Put(&HSTRING::from(name), 0, &v, 0).ok()
        }
    }

    pub fn set(level: u8) -> Option<()> {
        let svc = connect()?;
        let mut path = get(&first(&svc, "WmiMonitorBrightnessMethods")?, "__PATH")?;
        // SAFETY: the variant holds the object's path; the string Windows makes of it is freed once.
        unsafe {
            let p = VariantToStringAlloc(&path).ok()?;
            let at = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0.cast()));
            let _ = VariantClear(&mut path);
            let mut class = None;
            svc.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None).ok()?;
            let mut signature = None;
            class?.GetMethod(&HSTRING::from("WmiSetBrightness"), 0, &mut signature, std::ptr::null_mut()).ok()?;
            let args = signature?.SpawnInstance(0).ok()?;
            put(&args, "Timeout", VT_I4, 1)?;
            put(&args, "Brightness", VT_UI1, i32::from(level))?;
            svc.ExecMethod(&BSTR::from(at), &BSTR::from("WmiSetBrightness"), Default::default(), None, &args, None, None).ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_shown_is_that_of_the_current_source() {
        assert_eq!((of_source([3, 80, 40], true), of_source([3, 80, 40], false)), (80, 40));
    }
}
