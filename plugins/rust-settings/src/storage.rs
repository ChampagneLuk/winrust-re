//! What the Storage card shows of a drive besides its free space: the disk behind it (model, SSD or HDD), how much of the
//! used space is Windows' own and how much the cleanup rows could free. Read-only, without administrator rights, and never
//! on the window's thread: everything here is measured by a worker and kept.
use std::{
    path::Path,
    ptr::{null, null_mut},
    sync::Mutex,
    time::Duration,
};

use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{BusTypeNvme, BusTypeUsb, CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{
        IO::DeviceIoControl,
        Ioctl::{IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_PROPERTY_QUERY, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty},
        Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN},
    },
    UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW},
};

use crate::{ext, sys::wide};

type PerDrive<T> = Mutex<Vec<(char, T)>>;
static MODELS: PerDrive<String> = Mutex::new(Vec::new());
static BINS: PerDrive<u64> = Mutex::new(Vec::new());
static SYSTEM: PerDrive<u64> = Mutex::new(Vec::new());

fn get<T: Clone>(m: &PerDrive<T>, d: char) -> Option<T> {
    m.lock().ok()?.iter().find(|e| e.0 == d).map(|e| e.1.clone())
}

fn put<T>(m: &PerDrive<T>, d: char, v: T) {
    if let Ok(mut m) = m.lock() {
        m.retain(|e| e.0 != d);
        m.push((d, v));
    }
}

// ---- the disk behind a letter ----

/// The NUL-terminated ASCII text at `off` of a STORAGE_DEVICE_DESCRIPTOR (0: not given), printable characters only.
fn field(buf: &[u8], off: usize) -> String {
    let at: u32 = buf.get(off..off + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let Some(raw) = buf.get(at as usize..).filter(|_| at != 0) else { return String::new() };
    let s: String = raw.iter().take_while(|&&b| b != 0).map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { ' ' }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Samsung SSD 990 PRO 2TB · SSD": the model (the vendor in front when it says more than the product does) and the kind of
/// disk, from the device descriptor and the seek penalty one. `""` when Windows tells neither.
#[must_use]
pub fn describe(device: &[u8], seek_penalty: Option<bool>) -> String {
    // VendorIdOffset is at 12, ProductIdOffset at 16, BusType at 28
    let (vendor, product) = (field(device, 12), field(device, 16));
    let generic = ["", "ata", "nvme", "scsi"].contains(&vendor.to_ascii_lowercase().as_str());
    let model = if generic || product.to_ascii_lowercase().contains(&vendor.to_ascii_lowercase()) { product } else { format!("{vendor} {product}").trim().to_string() };
    let bus = device.get(28..32).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // spinning platters have a seek penalty; an NVMe disk is flash whatever it says
    let ssd = seek_penalty.map(|p| !p).or((bus == BusTypeNvme).then_some(true));
    let kind = ssd.map_or("", |s| if s { "SSD" } else { "HDD" });
    let kind = if bus == BusTypeUsb { format!("USB {kind}").trim().to_string() } else { kind.to_string() };
    [model, kind].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// One standard IOCTL_STORAGE_QUERY_PROPERTY of the volume `letter`, opened with no rights at all.
fn query(letter: char, property: i32) -> Option<Vec<u8>> {
    let path = wide(&format!(r"\\.\{letter}:"));
    // SAFETY: NUL-terminated path, buffers of the sizes given, the handle closed.
    unsafe {
        let h = CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let q = STORAGE_PROPERTY_QUERY { PropertyId: property, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
        let (mut out, mut n) = (vec![0u8; 1024], 0u32);
        let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, (&raw const q).cast(), size_of::<STORAGE_PROPERTY_QUERY>() as u32, out.as_mut_ptr().cast(), out.len() as u32, &mut n, null_mut()) != 0;
        CloseHandle(h);
        out.truncate(n as usize);
        (ok && n > 0).then_some(out)
    }
}

// ---- what is on a drive ----

fn bin_of(letter: char) -> u64 {
    let root = wide(&format!("{letter}:\\"));
    // SAFETY: a zeroed structure with its size.
    let mut i: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    if unsafe { SHQueryRecycleBinW(root.as_ptr(), &mut i) } == 0 { i.i64Size.max(0) as u64 } else { 0 }
}

/// Windows' own on a drive: its folder (WinSxS left out: it is mostly second names of files counted elsewhere) and the
/// page, swap and hibernation files. Folders this user may not list are not counted.
fn system_of(letter: char, windows: &Path) -> u64 {
    let root = format!("{letter}:\\");
    let files: u64 = ["pagefile.sys", "swapfile.sys", "hiberfil.sys"].iter().filter_map(|f| std::fs::metadata(format!("{root}{f}")).ok()).map(|m| m.len()).sum();
    let here = windows.to_string_lossy().chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&letter));
    let folder = if here {
        std::fs::read_dir(windows).map_or(0, |rd| {
            rd.flatten()
                .filter(|e| !e.file_name().eq_ignore_ascii_case("WinSxS"))
                .map(|e| match e.metadata() {
                    Ok(m) if m.file_type().is_symlink() => 0,
                    Ok(m) if m.is_dir() => ext::dir_bytes(&e.path(), Duration::ZERO),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
    } else {
        0
    };
    files + folder
}

/// The disks and the recycle bins of `drives`, on a worker.
pub fn probe(drives: Vec<char>, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        for d in drives {
            if get(&MODELS, d).is_none()
                && let Some(device) = query(d, StorageDeviceProperty)
            {
                // DEVICE_SEEK_PENALTY_DESCRIPTOR: Version, Size, then the BOOLEAN
                let seek = query(d, StorageDeviceSeekPenaltyProperty).and_then(|b| b.get(8).map(|&p| p != 0));
                put(&MODELS, d, describe(&device, seek));
            }
            put(&BINS, d, bin_of(d));
        }
        done();
    });
}

/// Windows' own share of `drives`, measured once a run on a worker of background priority (it reads the whole folder).
pub fn measure_system(drives: Vec<char>, done: impl FnOnce() + Send + 'static) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        // SAFETY: lowers this worker's own priority, disk reads included.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        let windows = crate::folders::system32().parent().map(Path::to_path_buf).unwrap_or_default();
        for d in drives {
            put(&SYSTEM, d, system_of(d, &windows));
        }
        done();
    });
}

/// The disk of `letter` as `probe` found it.
pub fn model(letter: char) -> Option<String> {
    get(&MODELS, letter).filter(|m| !m.is_empty())
}

/// (Windows' own bytes, bytes the cleanup rows could free) of `letter`, as far as they are measured.
pub fn parts(letter: char) -> (u64, u64) {
    let temp = std::env::temp_dir().to_string_lossy().chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&letter));
    let temp = Some(ext::TEMP_BYTES.load(std::sync::atomic::Ordering::Relaxed)).filter(|&b| temp && b != u64::MAX).unwrap_or(0);
    (get(&SYSTEM, letter).unwrap_or(0), temp + get(&BINS, letter).unwrap_or(0))
}

/// The recycle bin was emptied: nothing of it is left to clean.
pub fn forget_bins() {
    if let Ok(mut b) = BINS.lock() {
        b.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A STORAGE_DEVICE_DESCRIPTOR with its strings after the 40-byte header.
    fn device(vendor: &str, product: &str, bus: i32) -> Vec<u8> {
        let mut b = vec![0u8; 40];
        for (at, s) in [(12, vendor), (16, product)] {
            if !s.is_empty() {
                let off = b.len() as u32;
                b.extend_from_slice(s.as_bytes());
                b.push(0);
                b[at..at + 4].copy_from_slice(&off.to_le_bytes());
            }
        }
        b[28..32].copy_from_slice(&bus.to_le_bytes());
        b
    }

    #[test]
    fn a_disk_is_named_by_its_model_and_kind() {
        assert_eq!(describe(&device("", "Samsung SSD 990 PRO 2TB   ", BusTypeNvme), None), "Samsung SSD 990 PRO 2TB \u{b7} SSD");
        assert_eq!(describe(&device("ATA     ", "ST4000DM004-2CV104", 11), Some(true)), "ST4000DM004-2CV104 \u{b7} HDD");
        assert_eq!(describe(&device("WD      ", "Elements 25A3", BusTypeUsb), Some(true)), "WD Elements 25A3 \u{b7} USB HDD");
        assert_eq!(describe(&device("Samsung", "Samsung SSD 870 EVO", 11), Some(false)), "Samsung SSD 870 EVO \u{b7} SSD");
        assert_eq!(describe(&device("", "", 11), None), "", "nothing told, nothing said");
        assert_eq!(describe(&[1, 2, 3], None), "", "a short answer is not read past its end");
    }
}
