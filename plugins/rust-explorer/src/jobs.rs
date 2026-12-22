//! Background file jobs, faster than the shell's: copying (several files at once on SSDs, unbuffered I/O for big files),
//! ZIP packing (files compressed on all cores, by our own deflate) and unpacking ZIP / 7z. Progress shows in the status line (`status_text`),
//! the end comes to the window as WM_JOB.
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed},
    },
    time::{Instant, SystemTime},
};
use winrust_common::{t, tf};

pub struct Progress {
    pub what: String, // "Copying", "Packing x.zip"...
    pub files: AtomicU64,
    pub total_files: AtomicU64,
    pub bytes: AtomicU64,
    pub total_bytes: AtomicU64,
    cancel: AtomicBool, // Esc: packing and unpacking stop at the next step
    done: AtomicBool, // this job's own end: its ticker stops on it, not on RUNNING (a job that starts next sets that again)
    started: Instant,
    shell: bool, // the shell's own copy: our cancel does not reach it (it has its own box and Cancel button)
}

impl Progress {
    fn new(what: String, shell: bool) -> Arc<Progress> {
        Arc::new(Progress { what, files: 0.into(), total_files: 0.into(), bytes: 0.into(), total_bytes: 0.into(), cancel: false.into(), done: false.into(), started: Instant::now(), shell })
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

static JOB: Mutex<Option<Arc<Progress>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The label of the job that runs and how far it is, 0 to 1 (None while its size is not known yet): what the window's status line draws.
pub fn progress() -> Option<(String, Option<f32>)> {
    let p = JOB.lock().unwrap().clone()?;
    let (b, tb, f, tf) = (p.bytes.load(Relaxed), p.total_bytes.load(Relaxed), p.files.load(Relaxed), p.total_files.load(Relaxed));
    let frac = if tb > 0 { Some((b as f64 / tb as f64).clamp(0.0, 1.0) as f32) } else if tf > 0 { Some((f as f64 / tf as f64).clamp(0.0, 1.0) as f32) } else { None };
    // "Copying Temp  ·  46%  ·  112 MB/s": the design's label, with how far and how fast
    let mut label = p.what.clone();
    if let Some(x) = frac {
        label += &format!("  \u{00B7}  {}%", (x * 100.0).round());
    }
    if tb > 0 {
        let secs = p.started.elapsed().as_secs_f64().max(0.1);
        label += &format!("  \u{00B7}  {}", tf!("{}/с", "{}/s", ja: "{}/秒", pt: "{}/s", zh: "{}/秒", super::size_text((b as f64 / secs) as u64)));
    }
    Some((label, frac))
}

pub fn busy() -> bool {
    RUNNING.load(Relaxed)
}

/// Asks the running job to stop: a copy stops inside the file it is on (what was copied before stays, a move deletes nothing), a pack
/// or unpack removes its half-made archive or folder. The pastes that wait their turn are dropped (their files stay as they are, a cut
/// stays on the clipboard). True when the job that runs ends by itself now (the shell's own copy does not).
pub fn cancel() -> bool {
    crate::files::drop_waiting();
    JOB.lock().unwrap().as_ref().is_some_and(|p| {
        p.cancel.store(true, Relaxed);
        !p.shell
    })
}

/// The session ends: the job is asked to stop and given `wait` to do it, never longer. Nothing is lost whichever way it ends: a move
/// deletes a source only after every file has arrived.
pub fn stop_and_wait(wait: std::time::Duration) {
    if cancel() {
        let t = Instant::now();
        while busy() && t.elapsed() < wait {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Tests that use the process's one job (and the pastes that wait for it) take turns.
#[cfg(test)]
pub(crate) static TURN: Mutex<()> = Mutex::new(());

/// A job that runs until it is cancelled or the sender is dropped.
#[cfg(test)]
pub(crate) fn hold(shell: bool) -> std::sync::mpsc::Sender<()> {
    use std::sync::mpsc::RecvTimeoutError::Timeout;
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    assert!(spawn(0, "held".into(), shell, move |p| {
        while !p.cancelled() && rx.recv_timeout(std::time::Duration::from_millis(10)) == Err(Timeout) {}
        Ok(())
    }));
    tx
}

/// Puts a job's thread into background mode: lowest disk priority, lower CPU and memory priority, so that a long copy does not starve
/// the window, the taskbar and other programs (upstream #1280). A thread's own mode: each copy thread takes it too.
fn background_io() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    // SAFETY: the calling thread's own pseudo handle.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

/// Runs `f` on a worker thread; its error (or None) is posted to `h` as WM_JOB (wp = Box<Option<String>>).
fn spawn(h: isize, what: String, shell: bool, f: impl FnOnce(&Progress) -> Result<(), String> + Send + 'static) -> bool {
    if RUNNING.swap(true, Relaxed) {
        return false;
    }
    let p = Progress::new(what, shell);
    *JOB.lock().unwrap() = Some(p.clone());
    let ticker = std::thread::spawn({
        let p = p.clone();
        move || {
            // tell the window a few times a second while the job runs: it draws the progress
            while !p.done.load(Relaxed) {
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as _, super::fm::live::MSG_TICK, 0, 0) };
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            drop(p);
        }
    });
    std::thread::spawn(move || {
        background_io(); // the walk, the delete of a moved source, the packing: all of it behind the window and other programs
        let r = f(&p);
        *JOB.lock().unwrap() = None;
        p.done.store(true, Relaxed);
        RUNNING.store(false, Relaxed);
        let _ = ticker.join();
        let msg = Box::new(r.err());
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as _, super::WM_JOB, Box::into_raw(msg) as usize, 0) };
    });
    true
}

// ---------- walking ----------

/// A file or folder to create: (source, path relative to the destination, size; None = folder, the file's time when it was found).
type Entry = (PathBuf, PathBuf, Option<u64>, Option<SystemTime>);

/// Everything under `src`, folders before their contents. Links and junctions to folders are not followed (no loops).
fn walk(src: &Path, rel: PathBuf, out: &mut Vec<Entry>) -> std::io::Result<()> {
    walk_links(src, rel, out, &mut vec![])
}

/// [`walk`] that also says which folder links it left out.
fn walk_links(src: &Path, rel: PathBuf, out: &mut Vec<Entry>, links: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let md = fs::symlink_metadata(src)?;
    if md.is_dir() {
        out.push((src.to_path_buf(), rel.clone(), None, None));
        for e in fs::read_dir(src)? {
            let e = e?;
            walk_links(&e.path(), rel.join(e.file_name()), out, links)?;
        }
    } else if md.file_type().is_symlink() && fs::metadata(src).is_ok_and(|m| m.is_dir()) {
        // a directory link: skipped on purpose
        links.push(src.to_path_buf());
    } else {
        let md = fs::metadata(src).unwrap_or(md);
        out.push((src.to_path_buf(), rel, Some(md.len()), md.modified().ok()));
    }
    Ok(())
}

/// True when `name` cannot be a file name: one of \ / : * ? " < > | or a control character (a rename to it is refused, #683).
pub fn has_invalid_name_chars(name: &str) -> bool {
    name.chars().any(|c| c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// `name`, or "name (2).ext", "name (3).ext"... the first that does not exist in `dir`.
pub fn free_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    dir.join(numbered_name(name, is_dir, |c| absent(&dir.join(c))))
}

/// Only "not found" means a name is free: access denied or a network glitch on a name that is there must not hand it out (the copy
/// would merge into that folder).
fn absent(p: &Path) -> bool {
    fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// `name` or its first numbered form that `free` accepts. After 10,000 tries (a name Windows refuses outright, which no number helps)
/// the last candidate is returned and the operation reports the real error.
fn numbered_name(name: &str, is_dir: bool, free: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !is_dir && !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    let cand = |n: u32| if n == 1 { name.to_string() } else { format!("{stem} ({n}){ext}") };
    (1..10_000).map(cand).find(|c| free(c)).unwrap_or_else(|| cand(10_000))
}

/// The name a source of a batch gets: `name` or a numbered form of it, not given to another source yet (`taken`, lower case: NTFS
/// compares names without case) and `free` at the destination.
fn apart(name: &str, is_dir: bool, taken: &mut HashSet<String>, free: impl Fn(&str) -> bool) -> String {
    let got = numbered_name(name, is_dir, |c| !taken.contains(&c.to_lowercase()) && free(c));
    taken.insert(got.to_lowercase());
    got
}

/// The name each of `from` gets when the shell puts them into `to`: its own, so that the shell asks about what is there already, except
/// for a later source of a name the batch holds already (two `a.txt` of different folders in search results): that one is numbered, so
/// that neither replaces nor joins the other.
pub fn batch_names(from: &[PathBuf], to: &Path) -> Vec<(PathBuf, String)> {
    let mut taken = HashSet::new();
    from.iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            let got = if taken.insert(name.to_lowercase()) { name } else { apart(&name, p.is_dir(), &mut taken, |c| absent(&to.join(c))) };
            Some((p.clone(), got))
        })
        .collect()
}

/// Creates the file `path` for writing, or "name (2).ext"... when that name is taken. The name is claimed by the creation itself
/// (`create_new`), not by a look beforehand: a file that appeared after the name was picked is never truncated. Gives the file and
/// the path it got.
pub fn create_free_file(path: &Path) -> std::io::Result<(fs::File, PathBuf)> {
    reserve(path, false, |p| fs::OpenOptions::new().write(true).create_new(true).open(p))
}

/// [`create_free_file`] for a folder (`create_dir`: the parent must exist).
pub fn create_free_dir(path: &Path) -> std::io::Result<PathBuf> {
    reserve(path, true, |p| fs::create_dir(p)).map(|(_, p)| p)
}

fn reserve<T>(path: &Path, is_dir: bool, make: impl Fn(&Path) -> std::io::Result<T>) -> std::io::Result<(T, PathBuf)> {
    let dir = path.parent().unwrap_or(Path::new(""));
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut p = path.to_path_buf();
    for _ in 0..100 {
        match make(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => p = free_name(dir, &name, is_dir),
            r => return r.map(|t| (t, p)),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Plain paths on a drive (not shell items like a phone or a library), and the destination not inside a source.
pub fn can_fast_copy(from: &[PathBuf], to: &Path) -> bool {
    to.is_dir() && to.has_root() && !from.is_empty() && from.iter().all(|p| p.has_root() && fs::symlink_metadata(p).is_ok()) && into_itself(from, to).is_none()
}

/// Why nothing may be copied or moved: `to` is one of `from` or lies in it, however either is spelled (another case, a junction,
/// `\\?\`, a mapped or substituted drive).
pub fn into_itself(from: &[PathBuf], to: &Path) -> Option<String> {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (plain, target) = (parts(to), parts(&real(to)));
    let src = from.iter().find(|s| !s.as_os_str().is_empty() && (plain.starts_with(&parts(s)) || target.starts_with(&parts(&real(s)))))?;
    Some(tf!("Папку нельзя скопировать или переместить в неё саму: {}", "A folder cannot be copied or moved into itself: {}", ja: "フォルダーを自身の中にコピーまたは移動することはできません: {}", pt: "Uma pasta não pode ser copiada ou movida para dentro dela mesma: {}", zh: "无法将文件夹复制或移动到其自身内部：{}", src.display()))
}

/// `p` is the very item sitting at `dst` (the same folder, maybe spelled differently: the clipboard and the address bar can differ).
pub fn is_itself(p: &Path, dst: &Path) -> bool {
    fs::canonicalize(p).ok().zip(fs::canonicalize(dst).ok()).is_some_and(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

/// Some source's name is already taken in `to` by another item. Only "not found" means free, as in `free_name`. A paste into the folder
/// the item sits in is no clash: our copier gives the new one " (2)", while the shell refuses with "source and destination names are the
/// same" (#831). A file from elsewhere with a taken name still goes to the shell, which asks what to do (#433).
pub fn clashes(from: &[PathBuf], to: &Path) -> bool {
    from.iter().any(|p| {
        let Some(name) = p.file_name() else { return false };
        let dst = to.join(name);
        !fs::symlink_metadata(&dst).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) && !is_itself(p, &dst)
    })
}

/// The destination accepts new files without elevation (otherwise the shell copy asks for it).
pub fn writable(dir: &Path) -> bool {
    // `create_new`: a file that is already there (the user's own, or a probe left by a crash) is never truncated, and only a probe made
    // here is removed. A taken name tries the next one.
    for n in 0..8 {
        let t = dir.join(format!(".winrust-{}-{n}.tmp", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&t) {
            Ok(_) => {
                let _ = fs::remove_file(&t);
                return true;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return false,
        }
    }
    false
}

/// Same volume: a move is a rename there, the shell does that instantly.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    root(a).is_some() && root(a) == root(b)
}

// ---------- copying ----------

/// What was found out about each drive letter: 0 not asked yet, 1 solid state, 2 spinning disk. Asking opens the volume, which is not
/// free on a disk that is asleep or resetting, so it is asked once for each letter (until `clear_seek_cache`).
static SEEK_CACHE: [AtomicU8; 26] = [const { AtomicU8::new(0) }; 26];

/// The slot of `p`'s drive letter in `SEEK_CACHE` (`C:\...` and `\\?\C:\...`); none for a network path or a relative one.
fn drive_slot(p: &Path) -> Option<usize> {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(pre)) = p.components().next() else { return None };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = pre.kind() else { return None };
    let upper = letter.to_ascii_uppercase();
    upper.is_ascii_uppercase().then(|| (upper - b'A') as usize)
}

/// Forgets what was found about the drives: one came or went, and a letter may be another disk now.
pub(crate) fn clear_seek_cache() {
    for c in &SEEK_CACHE {
        c.store(0, Relaxed);
    }
}

/// Whether the volume of `p` is a spinning disk (seeking costs time: copy and pack one file at a time there, no walks of whole trees).
pub fn seek_penalty(p: &Path) -> bool {
    seek_probe(p) == Some(true)
}

/// [`seek_penalty`], or None when that cannot be told (no drive letter, the volume would not answer).
fn seek_probe(p: &Path) -> Option<bool> {
    use windows_sys::Win32::System::Ioctl::*;
    let slot = drive_slot(p)?;
    match SEEK_CACHE[slot].load(Relaxed) {
        1 => return Some(false),
        2 => return Some(true),
        _ => {}
    }
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
    let d: DEVICE_SEEK_PENALTY_DESCRIPTOR = volume_query(slot, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q))?;
    // an answer is kept, a failure is asked again next time
    SEEK_CACHE[slot].store(if d.IncursSeekPenalty { 2 } else { 1 }, Relaxed);
    Some(d.IncursSeekPenalty)
}

/// The physical disk the drive letter of `p` is on (two partitions of one share it).
fn physical_disk(p: &Path) -> Option<u32> {
    use windows_sys::Win32::System::Ioctl::{IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER};
    volume_query::<(), STORAGE_DEVICE_NUMBER>(drive_slot(p)?, IOCTL_STORAGE_GET_DEVICE_NUMBER, None).map(|d| d.DeviceNumber)
}

/// One DeviceIoControl on the volume of drive letter `slot`, with no access rights needed.
fn volume_query<I, O: Copy>(slot: usize, code: u32, input: Option<&I>) -> Option<O> {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::IO::DeviceIoControl};
    let letter = (b'A' + slot as u8) as char;
    let dev: Vec<u16> = format!(r"\\.\{letter}:").encode_utf16().chain([0]).collect();
    // SAFETY: the buffers are given with their sizes; `O` is a plain C struct, for which zeroes are a value.
    unsafe {
        let h = CreateFileW(dev.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut out: O = std::mem::zeroed();
        let mut n = 0u32;
        let (in_ptr, in_len) = input.map_or((std::ptr::null(), 0), |i| (std::ptr::from_ref(i).cast(), size_of::<I>() as u32));
        let ok = DeviceIoControl(h, code, in_ptr, in_len, std::ptr::from_mut(&mut out).cast(), size_of::<O>() as u32, &mut n, std::ptr::null_mut()) != 0;
        CloseHandle(h);
        ok.then_some(out)
    }
}

/// How many files are copied at once, from what is known about both ends (Some(true) = spinning, and the physical disk): one on a
/// spinning disk or between two places of one disk, two when something cannot be told, up to eight between two solid-state disks.
fn io_threads(from: (Option<bool>, Option<u32>), to: (Option<bool>, Option<u32>)) -> usize {
    match (from, to) {
        ((Some(true), _), _) | (_, (Some(true), _)) => 1,
        ((Some(false), Some(a)), (Some(false), Some(b))) if a == b => 1,
        ((Some(false), Some(_)), (Some(false), Some(_))) => std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(3, 8),
        _ => 2,
    }
}

const BIG: u64 = 256 << 20;

/// CopyFileExW; with `unbuffered` (two different solid-state disks) big files go past the cache (faster there, and they do not push
/// everything else out of memory). On one disk, or a spinning one, that makes the head go back and forth between small reads and writes.
fn copy_file(src: &Path, dst: &Path, size: u64, unbuffered: bool, p: &Progress) -> std::io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{COPY_FILE_FAIL_IF_EXISTS, COPY_FILE_NO_BUFFERING, CopyFileExW};
    unsafe extern "system" fn cb(_total: i64, done: i64, _st: i64, _sd: i64, _id: u32, _r: u32, _s: *mut core::ffi::c_void, _d: *mut core::ffi::c_void, data: *const core::ffi::c_void) -> u32 {
        let (prog, last) = unsafe { &mut *(data as *mut (&Progress, u64)) };
        prog.bytes.fetch_add(done as u64 - *last, Relaxed);
        *last = done as u64;
        if prog.cancelled() { 1 } else { 0 } // PROGRESS_CANCEL: the copy of this file stops and its half-written target is deleted by Windows
    }
    // a path past MAX_PATH goes to CopyFileExW in its \\?\ form (it would not find the file otherwise)
    let w = |p: &Path| -> Vec<u16> { crate::longpath::wide(p) };
    let mut state: (&Progress, u64) = (p, 0);
    let copied = with_cache_if_refused(dst, unbuffered && size >= BIG, p, |raw| {
        p.bytes.fetch_sub(state.1, Relaxed); // what a refused first attempt reported is counted again
        state = (p, 0);
        let flags = COPY_FILE_FAIL_IF_EXISTS | if raw { COPY_FILE_NO_BUFFERING } else { 0 };
        let ok = unsafe { CopyFileExW(w(src).as_ptr(), w(dst).as_ptr(), Some(cb), &mut state as *mut _ as _, std::ptr::null_mut(), flags) } != 0;
        if ok { Ok(()) } else { Err(std::io::Error::last_os_error()) }
    });
    p.bytes.fetch_add(size.saturating_sub(state.1), Relaxed); // empty files and anything the callback did not report
    copied
}

/// `copy(true)` = past the cache. Not every file system or card reader can (exFAT cards answer with an error, #1015): the file is then
/// copied once more through it. A file that was at `dst` before, or appeared there, is never removed.
fn with_cache_if_refused(dst: &Path, raw: bool, p: &Progress, mut copy: impl FnMut(bool) -> std::io::Result<()>) -> std::io::Result<()> {
    let existed = fs::symlink_metadata(dst).is_ok();
    let first = copy(raw);
    // 80, 183: the file exists
    if !raw || existed || first.as_ref().err().is_none_or(|e| matches!(e.raw_os_error(), Some(80 | 183))) || p.cancelled() {
        return first;
    }
    let _ = fs::remove_file(dst); // no half file of the refused attempt
    copy(false)
}

/// Moves (`cut`) or copies `from` into `to` with the shell on a worker thread (a merge of folders is done file by file, and its own
/// boxes ask about every clash): the window keeps answering, and the end comes as WM_JOB like the copier's. A cancelled one is an
/// error, so a cut stays.
pub fn shell_transfer(h: isize, from: Vec<PathBuf>, to: PathBuf, cut: bool) -> bool {
    use windows::Win32::{Foundation::E_ABORT, System::Ole::{OleInitialize, OleUninitialize}};
    let what = if cut { t!("Перемещение", "Moving", ja: "移動中", pt: "Movendo", zh: "正在移动") } else { t!("Копирование", "Copying", ja: "コピー中", pt: "Copiando", zh: "正在复制") }.to_string();
    spawn(h, what, true, move |_| {
        unsafe { OleInitialize(None) }.map_err(|e| e.message())?; // the shell's boxes want a COM apartment of their own
        let r = crate::sh::fileop(h as _, if cut { crate::sh::Op::Move } else { crate::sh::Op::Copy }, &from, &to);
        crate::undo::record_unsupported(); // it merges folders: file by file, with the shell's own answers; no way back from here
        unsafe { OleUninitialize() };
        r.map_err(|e| if e.code() == E_ABORT { t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消").to_string() } else { e.message() })
    })
}

/// Copies `from` into `to` (names that exist there get " (2)"); `then_delete` = a move across drives: the sources go away
/// only when every file arrived.
pub fn copy(h: isize, from: Vec<PathBuf>, to: PathBuf, then_delete: bool) -> bool {
    let what = if then_delete { t!("Перемещение", "Moving", ja: "移動中", pt: "Movendo", zh: "正在移动") } else { t!("Копирование", "Copying", ja: "コピー中", pt: "Copiando", zh: "正在复制") }.to_string();
    spawn(h, what, false, move |p| match copy_placed(&from, &to, then_delete, p) {
        // what it made is remembered for Ctrl+Z; one that failed or was cancelled may have left half of it: no undo past that
        Ok(placed) => {
            if then_delete { crate::undo::record_moved(placed) } else { crate::undo::record_copied(placed) }
            Ok(())
        }
        Err(e) => {
            crate::undo::record_unsupported();
            Err(e)
        }
    })
}

#[cfg(test)]
fn copy_now(from: &[PathBuf], to: &Path, then_delete: bool, p: &Progress) -> Result<(), String> {
    copy_placed(from, to, then_delete, p).map(drop)
}

/// [`copy_now`] that says where each of `from` went (source, the path it got in `to`).
fn copy_placed(from: &[PathBuf], to: &Path, then_delete: bool, p: &Progress) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if let Some(why) = into_itself(from, to) {
        return Err(why);
    }
    let mut entries = vec![];
    let mut links = vec![];
    let mut placed = vec![];
    let mut taken = HashSet::new();
    for src in from {
        let name = src.file_name().ok_or_else(|| format!("{}: no name", src.display()))?.to_string_lossy().into_owned();
        let top = to.join(apart(&name, src.is_dir(), &mut taken, |c| absent(&to.join(c))));
        placed.push((src.clone(), top.clone()));
        walk_links(src, PathBuf::from(top.file_name().unwrap()), &mut entries, &mut links).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    // A move deletes the source tree, and the folder links in it are not copied (a link may point anywhere): refuse before anything is touched.
    if then_delete && !links.is_empty() {
        return Err(tf!("Ссылку на папку ({}) нельзя перенести на другой диск. Ничего не перенесено.", "A folder link ({}) cannot be moved to another drive. Nothing was moved.", ja: "フォルダー リンク ({}) は別のドライブに移動できません。何も移動されていません。", pt: "Um link de pasta ({}) não pode ser movido para outra unidade. Nada foi movido.", zh: "文件夹链接（{}）无法移动到其他驱动器。未移动任何内容。", links[0].display()));
    }
    p.total_files.store(entries.iter().filter(|e| e.2.is_some()).count() as u64, Relaxed);
    p.total_bytes.store(entries.iter().filter_map(|e| e.2).sum(), Relaxed);
    for (_, rel, size, _) in &entries {
        if size.is_none() {
            fs::create_dir_all(to.join(rel)).map_err(|e| format!("{}: {e}", to.join(rel).display()))?;
        }
    }
    let mut files: Vec<&Entry> = entries.iter().filter(|e| e.2.is_some()).collect();
    files.sort_by_key(|e| std::cmp::Reverse(e.2)); // big ones first: the small ones fill the gaps at the end
    let end = |p: &Path| (seek_probe(p), physical_disk(p));
    // ponytail: the first source stands for all of them; sources of several disks in one batch are rare (search results)
    let threads = io_threads(end(&from[0]), end(to));
    let unbuffered = threads > 2;
    let next = AtomicU64::new(0);
    let errors: Mutex<Vec<String>> = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                background_io();
                while let Some(e) = files.get(next.fetch_add(1, Relaxed) as usize) {
                    if p.cancelled() {
                        break;
                    }
                    let dst = to.join(&e.1);
                    match copy_file(&e.0, &dst, e.2.unwrap(), unbuffered, p) {
                        Ok(()) => _ = p.files.fetch_add(1, Relaxed),
                        Err(err) => errors.lock().unwrap().push(format!("{}: {err}", e.0.display())),
                    }
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap();
    if p.cancelled() {
        // stopped on request: the files that were stopped are not listed as errors, a move deletes nothing, and the window is told
        // (an error, so that a cut stays on the clipboard)
        return Err(t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消").to_string());
    }
    if !errors.is_empty() {
        let more = if errors.len() > 5 { tf!("\n… и ещё {}", "\n… and {} more", ja: "\n… ほか {} 件", pt: "\n… e mais {}", zh: "\n… 还有 {} 个", errors.len() - 5) } else { String::new() };
        let kept = if then_delete { t!("\nИз источника ничего не удалено.", "\nNothing was deleted from the source.", ja: "\nコピー元からは何も削除されていません。", pt: "\nNada foi excluído da origem.", zh: "\n源位置未删除任何内容。") } else { "" };
        return Err(tf!("Не скопировано файлов: {}\n{}{}{}", "{} file(s) were not copied:\n{}{}{}", ja: "{} 個のファイルをコピーできませんでした:\n{}{}{}", pt: "{} arquivo(s) não copiado(s):\n{}{}{}", zh: "{} 个文件未复制：\n{}{}{}", errors.len(), errors[..errors.len().min(5)].join("\n"), more, kept));
    }
    // the hidden / system / read-only marks of the folders (files keep theirs through CopyFileExW)
    for (src, rel, ..) in entries.iter().filter(|e| e.2.is_none()) {
        keep_marks(src, &to.join(rel));
    }
    if then_delete {
        let stayed = remove_moved(&entries, to);
        if !stayed.is_empty() {
            let more = if stayed.len() > 5 { tf!("\n… и ещё {}", "\n… and {} more", ja: "\n… ほか {} 件", pt: "\n… e mais {}", zh: "\n… 还有 {} 个", stayed.len() - 5) } else { String::new() };
            return Err(tf!("Скопировано, но в источнике осталось объектов: {} (изменены или добавлены после начала переноса либо не удалились):\n{}{}", "Copied, but {} item(s) stayed in the source (changed or added after the move began, or could not be removed):\n{}{}", ja: "コピーしましたが、{} 個の項目がコピー元に残りました (移動開始後に変更・追加されたか、削除できませんでした):\n{}{}", pt: "Copiado, mas {} item(ns) ficaram na origem (alterados ou adicionados após o início da movimentação, ou não puderam ser removidos):\n{}{}", zh: "已复制，但有 {} 个项目留在源位置（移动开始后被更改或添加，或无法删除）：\n{}{}", stayed.len(), stayed[..stayed.len().min(5)].join("\n"), more));
        }
    }
    Ok(placed)
}

/// The source is not what was scanned any more (another size, or written to since), or its copy is not there: it must not be deleted.
/// The source is compared with itself, so no file system's rounding of times gets in the way.
fn changed_since_copy(e: &Entry, copy: &Path) -> bool {
    let Ok(now) = fs::metadata(&e.0) else { return false }; // gone already: nothing to keep
    Some(now.len()) != e.2 || now.modified().ok() != e.3 || !fs::metadata(copy).is_ok_and(|c| Some(c.len()) == e.2)
}

/// After a move across drives: deletes from the source only what was scanned and copied into `to` (a file changed since the scan stays),
/// and a folder only when it is empty by then. Gives what stayed, with why.
fn remove_moved(entries: &[Entry], to: &Path) -> Vec<String> {
    let mut stayed = vec![];
    for e in entries.iter().rev() { // contents before their folder
        let (src, size) = (&e.0, e.2);
        let r = match size {
            Some(_) if changed_since_copy(e, &to.join(&e.1)) => Err(std::io::Error::other("it changed after it was scanned, or its copy is gone")),
            Some(_) => fs::remove_file(src),
            None => remove_folder(src), // not empty = something new is in it
        };
        if let Err(e) = r.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }) {
            stayed.push(format!("{}: {e}", src.display()));
        }
    }
    stayed
}

fn keep_marks(src: &Path, dst: &Path) {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM, SetFileAttributesW};
    let Ok(m) = fs::metadata(src) else { return };
    let marks = m.file_attributes() & (FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM);
    if marks != 0 {
        // SAFETY: a NUL-terminated path that outlives the call.
        unsafe { SetFileAttributesW(crate::longpath::wide(dst).as_ptr(), marks) };
    }
}

/// `remove_dir` that takes a read-only folder too (`remove_file` does that for files by itself); one that stays keeps its mark.
fn remove_folder(p: &Path) -> std::io::Result<()> {
    fs::remove_dir(p).or_else(|e| {
        let Ok(mut perm) = fs::symlink_metadata(p).map(|m| m.permissions()) else { return Err(e) };
        if !perm.readonly() {
            return Err(e);
        }
        #[allow(clippy::permissions_set_readonly_false)] // Windows only: this clears the read-only attribute, nothing more
        perm.set_readonly(false);
        fs::set_permissions(p, perm.clone())?;
        fs::remove_dir(p).inspect_err(|_| {
            perm.set_readonly(true);
            let _ = fs::set_permissions(p, perm);
        })
    })
}

// ---------- ZIP / 7z ----------

/// Files at most this big are compressed on worker threads in memory; bigger ones are streamed by the writer itself.
const PAR_MAX: u64 = 64 << 20;

pub fn zip(h: isize, from: Vec<PathBuf>, dest: PathBuf) -> bool {
    let what = tf!("Упаковка {}", "Packing {}", ja: "{} を圧縮中", pt: "Compactando {}", zh: "正在压缩 {}", dest.file_name().unwrap_or_default().to_string_lossy());
    spawn(h, what, false, move |p| { crate::undo::record_unsupported(); zip_now(&from, &dest, p).or_else(|e| if p.cancelled() { Ok(()) } else { Err(e) }) })
}

/// Archive name of an entry: forward slashes, as ZIP wants.
fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Packs `from` into the archive `dest`. The archive is created first, with `create_new` (a name that got taken meanwhile moves on to
/// "name (2).zip", nothing is truncated), and a failed or cancelled pack removes that file and only that one.
fn zip_now(from: &[PathBuf], dest: &Path, p: &Progress) -> Result<(), String> {
    let (file, dest) = create_free_file(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    zip_into(from, &dest, file, p).inspect_err(|_| _ = fs::remove_file(&dest))
}

fn zip_into(from: &[PathBuf], dest: &Path, file: fs::File, p: &Progress) -> Result<(), String> {
    use crate::zipx::{self, Prepared, Writer};
    let mut entries = vec![];
    let mut taken = HashSet::new();
    for src in from {
        let name = src.file_name().ok_or_else(|| format!("{}: no name", src.display()))?.to_string_lossy().into_owned();
        let name = apart(&name, src.is_dir(), &mut taken, |_| true);
        walk(src, PathBuf::from(name), &mut entries).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    entries.retain(|e| e.0 != dest); // packing the folder the archive is written into
    p.total_files.store(entries.iter().filter(|e| e.2.is_some()).count() as u64, Relaxed);
    p.total_bytes.store(entries.iter().filter_map(|e| e.2).sum(), Relaxed);
    let mut w = Writer::new(std::io::BufWriter::with_capacity(1 << 20, file));
    let err = |e: &dyn std::fmt::Display, path: &Path| format!("{}: {e}", path.display());
    for (src, rel, size, _) in &entries {
        if size.is_none() {
            w.add_dir(&zip_name(rel), zipx::dos_time(src)).map_err(|e| err(&e, src))?;
        }
    }
    let small: Vec<&Entry> = entries.iter().filter(|e| e.2.is_some_and(|s| s <= PAR_MAX)).collect();
    // one file at a time when a spinning disk is read from or written to: the threads would only make the heads travel
    let hdd = from.iter().any(|p| seek_penalty(p)) || seek_penalty(dest);
    let threads = if hdd { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) };
    let next = AtomicU64::new(0);
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Prepared, String>>(threads * 2); // bounded: memory stays small
    let written: Result<(), String> = std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let (small, next) = (&small, &next);
            s.spawn(move || {
                while let Some(e) = small.get(next.fetch_add(1, Relaxed) as usize) {
                    let r = zipx::prepare(zip_name(&e.1), &e.0).map_err(|x| format!("{}: {x}", e.0.display()));
                    if tx.send(r).is_err() {
                        break; // the writer gave up
                    }
                }
            });
        }
        drop(tx);
        for r in rx {
            if p.cancelled() {
                return Err(t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消").to_string());
            }
            let f = r?;
            let n = f.uncompressed_size();
            w.add_prepared(f).map_err(|e| e.to_string())?;
            p.bytes.fetch_add(n, Relaxed);
            p.files.fetch_add(1, Relaxed);
        }
        Ok(())
    });
    written?;
    for (src, rel, ..) in entries.iter().filter(|e| e.2.is_some_and(|s| s > PAR_MAX)) {
        w.add_stream(zip_name(rel), src, |n| { p.bytes.fetch_add(n, Relaxed); !p.cancelled() }).map_err(|e| err(&e, src))?;
        p.files.fetch_add(1, Relaxed);
    }
    w.finish().map_err(|e| err(&e, dest))?;
    Ok(())
}

pub fn is_archive(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("7z"))
}

/// Unpacks each archive into a new folder named after it, next to it.
pub fn extract(h: isize, archives: Vec<PathBuf>, dir: PathBuf) -> bool {
    let what = tf!("Распаковка {}", "Extracting {}", ja: "{} を展開中", pt: "Extraindo {}", zh: "正在解压 {}", archives.iter().map(|a| a.file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(", "));
    spawn(h, what, false, move |p| { crate::undo::record_unsupported(); extract_now(&archives, &dir, p) })
}

fn extract_now(archives: &[PathBuf], dir: &Path, p: &Progress) -> Result<(), String> {
    p.total_files.store(archives.len() as u64, Relaxed);
    for a in archives {
        let stem = a.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // the folder is made here, with create_dir (a name that got taken meanwhile moves on to "name (2)"), so a cancel below removes a folder this job made
        let out = create_free_dir(&dir.join(&stem)).map_err(|e| format!("{}: {e}", a.display()))?;
        let r = extract_with(a, &out, p);
        if r.is_err() && p.cancelled() {
            let _ = fs::remove_dir_all(&out);
            return Ok(());
        }
        r.map_err(|e| format!("{}: {e}", a.display()))?;
        p.files.fetch_add(1, Relaxed);
    }
    Ok(())
}

/// Takes the given things out of an archive that is browsed like a folder into a new folder `want` ("name (2)" if taken), as a job:
/// its end, with any error, reaches the window like any other job's.
pub fn extract_selected(h: isize, archive: PathBuf, names: Vec<String>, want: PathBuf) -> bool {
    let what = tf!("Распаковка {}", "Extracting {}", ja: "{} を展開中", pt: "Extraindo {}", zh: "正在解压 {}", archive.file_name().unwrap_or_default().to_string_lossy());
    spawn(h, what, false, move |_| { crate::undo::record_unsupported(); extract_selected_now(&archive, &names, &want) })
}

fn extract_selected_now(archive: &Path, names: &[String], want: &Path) -> Result<(), String> {
    let out = create_free_dir(want).map_err(|e| format!("{}: {e}", want.display()))?;
    crate::zipx::extract_some(archive, names, &out).map_err(|e| {
        // an empty folder is of no use to anybody; one with something in it is the partial result, and the message says where it is
        let kept = if fs::remove_dir(&out).is_ok() { String::new() } else { format!("\nWhat was unpacked before the error is in {}", out.display()) };
        format!("{}: {e}{kept}", archive.display())
    })
}

/// An entry's data that stops when the job is cancelled.
struct Stoppable<'a>(&'a mut dyn std::io::Read, &'a Progress);

impl std::io::Read for Stoppable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // not `Interrupted`: io::copy would just try again
        if self.1.cancelled() { return Err(std::io::Error::other("cancelled")); }
        self.0.read(buf)
    }
}

/// Entry names that would land outside `out` are refused (zip-slip).
#[cfg(test)]
fn extract_one(archive: &Path, out: &Path) -> Result<(), String> {
    extract_with(archive, out, &Progress::new(String::new(), false))
}

fn extract_with(archive: &Path, out: &Path, p: &Progress) -> Result<(), String> {
    let is7z = archive.extension().is_some_and(|e| e.eq_ignore_ascii_case("7z"));
    if is7z {
        // the library's own writing truncates what is there, so a name an earlier entry took gets "(2)" first
        let mut files = HashSet::new();
        let r = sevenz_rust2::decompress_file_with_extract_fn(archive, out, |entry, data, path| {
            if p.cancelled() {
                return Ok(false);
            }
            let path = if entry.is_directory() { path.clone() } else { crate::zipx::beside_earlier(path.clone(), &mut files) };
            sevenz_rust2::default_entry_extract_fn(entry, &mut Stoppable(data, p), &path)
        });
        if p.cancelled() {
            return Err("cancelled".into());
        }
        return r.map_err(|e| e.to_string());
    }
    crate::zipx::extract(archive, out, |t| _ = p.total_bytes.fetch_add(t, Relaxed), |n| { p.bytes.fetch_add(n, Relaxed); !p.cancelled() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rx-jobs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn tree(root: &Path) {
        fs::create_dir_all(root.join("src/a/b")).unwrap();
        fs::write(root.join("src/one.txt"), "hello").unwrap();
        fs::write(root.join("src/a/two.bin"), vec![7u8; 300_000]).unwrap();
        fs::write(root.join("src/a/b/empty"), "").unwrap();
    }

    #[test]
    fn names_with_reserved_characters_are_refused() {
        for bad in ["a\\b", "a/b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\tb", "a\u{1f}b"] {
            assert!(has_invalid_name_chars(bad), "{bad:?}");
        }
        assert!(!has_invalid_name_chars("a file (copy) [1].txt") && !has_invalid_name_chars("新建文档.txt") && !has_invalid_name_chars(""));
    }

    #[test]
    fn free_names() {
        let d = tmp("names");
        fs::write(d.join("x.txt"), "").unwrap();
        fs::create_dir(d.join("dir.v2")).unwrap();
        assert_eq!(free_name(&d, "x.txt", false), d.join("x (2).txt"));
        assert_eq!(free_name(&d, "y.txt", false), d.join("y.txt"));
        assert_eq!(free_name(&d, "dir.v2", true), d.join("dir.v2 (2)"));
        assert_eq!(free_name(&d, ".gitignore", false), d.join(".gitignore"));
        // a name Windows refuses (every stat fails with something other than "not found") ends after a bounded search, not never
        let t = std::time::Instant::now();
        let bad = free_name(&d, "a<b.txt", false);
        assert!(bad.starts_with(&d) && t.elapsed().as_secs() < 20, "{bad:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_taken_name_is_a_clash() {
        let (src, dst) = (tmp("clash-src"), tmp("clash-dst"));
        fs::write(src.join("a.txt"), "src").unwrap();
        fs::write(src.join("b.txt"), "b").unwrap();
        fs::create_dir(src.join("sub")).unwrap();
        assert!(!clashes(&[src.join("a.txt"), src.join("b.txt"), src.join("sub")], &dst), "an empty destination");
        fs::write(dst.join("A.TXT"), "dst").unwrap(); // names are compared the way NTFS does: case aside
        assert!(clashes(&[src.join("b.txt"), src.join("a.txt")], &dst));
        assert!(!clashes(&[src.join("b.txt")], &dst));
        fs::create_dir(dst.join("sub")).unwrap();
        assert!(clashes(&[src.join("sub")], &dst), "a folder of the same name");
        assert!(!clashes(&[src.join("b.txt"), src.join("sub")], &src), "a paste into the folder it came from is not a clash");
        assert!(clashes(&[dst.join("A.TXT")], &src), "another folder's file of a taken name is");
        let _ = (fs::remove_dir_all(&src), fs::remove_dir_all(&dst));
    }

    #[test]
    fn a_copy_in_its_own_folder_gets_a_free_name() {
        let d = tmp("in-place");
        fs::write(d.join("a.txt"), "x").unwrap();
        fs::create_dir(d.join("sub")).unwrap();
        let from = vec![d.join("a.txt"), d.join("sub")];
        assert!(!clashes(&from, &d));
        copy_now(&from, &d, false, &Progress::new(String::new(), false)).unwrap();
        assert_eq!(fs::read_to_string(d.join("a (2).txt")).unwrap(), "x");
        assert!(d.join("sub (2)").is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    /// A selection from search results holds the same name twice: each source gets its own place (case aside, as NTFS compares).
    #[test]
    fn same_named_sources_stay_apart() {
        let d = tmp("samename");
        for s in ["x/sub", "y/sub", "dst", "back"] { fs::create_dir_all(d.join(s)).unwrap(); }
        fs::write(d.join("x/a.txt"), "first").unwrap();
        fs::write(d.join("y/a.txt"), "second").unwrap();
        fs::write(d.join("x/Photo.jpg"), "big").unwrap();
        fs::write(d.join("y/photo.jpg"), "small").unwrap();
        fs::write(d.join("x/sub/one.txt"), "one").unwrap();
        fs::write(d.join("y/sub/two.txt"), "two").unwrap();
        let from: Vec<PathBuf> = ["x/a.txt", "y/a.txt", "x/Photo.jpg", "y/photo.jpg", "x/sub", "y/sub"].iter().map(|p| d.join(p)).collect();
        let placed = copy_placed(&from, &d.join("dst"), false, &Progress::new(String::new(), false)).unwrap();
        let read = |p: &str| fs::read_to_string(d.join("dst").join(p)).unwrap();
        assert_eq!((read("a.txt"), read("a (2).txt")), ("first".into(), "second".into()));
        assert_eq!((read("Photo.jpg"), read("photo (2).jpg")), ("big".into(), "small".into()));
        assert!(d.join("dst/sub/one.txt").is_file() && d.join("dst/sub (2)/two.txt").is_file() && !d.join("dst/sub/two.txt").exists());
        let targets: std::collections::HashSet<String> = placed.iter().map(|p| p.1.to_string_lossy().to_lowercase()).collect();
        assert_eq!(targets.len(), from.len(), "the undo journal gets one place for each source");
        // and in an archive they are two entries, not one name twice
        zip_now(&from, &d.join("out.zip"), &Progress::new(String::new(), false)).unwrap();
        extract_one(&d.join("out.zip"), &d.join("back")).unwrap();
        assert_eq!(fs::read_to_string(d.join("back/a (2).txt")).unwrap(), "second");
        assert!(d.join("back/sub (2)/two.txt").is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_is_never_put_into_itself_however_it_is_spelled() {
        let d = tmp("intoself");
        let (src, sub, alias) = (d.join("src"), d.join("src").join("sub"), d.join("alias"));
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir(d.join("other")).unwrap();
        fs::write(src.join("keep.txt"), "safe").unwrap();
        assert!(winrust_common::system::tool("cmd").args(["/c", "mklink", "/J"]).arg(&alias).arg(&src).output().unwrap().status.success());
        let from = std::slice::from_ref(&src);
        assert!(!can_fast_copy(from, &d.join("SRC").join("Sub")), "another case");
        assert!(!can_fast_copy(from, &alias.join("sub")), "through a junction");
        assert!(!can_fast_copy(from, &fs::canonicalize(&sub).unwrap()), r"a \\?\ spelling");
        assert!(!can_fast_copy(std::slice::from_ref(&alias), &sub), "the source is the junction");
        assert!(can_fast_copy(from, &d.join("other")) && can_fast_copy(&[src.join("keep.txt")], &sub), "no folder into itself here");
        // the copier and the shell's operation refuse on their own, before anything is touched
        assert!(copy_now(from, &alias.join("sub"), true, &Progress::new(String::new(), false)).is_err());
        assert!(crate::sh::fileop(std::ptr::null_mut(), crate::sh::Op::Move, from, &alias.join("sub")).is_err());
        assert_eq!(fs::read_to_string(src.join("keep.txt")).unwrap(), "safe");
        assert_eq!(fs::read_dir(&sub).unwrap().count(), 0);
        let _ = fs::remove_dir(&alias);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_move_across_drives_keeps_read_only_and_hidden_marks_and_takes_read_only_items_away() {
        use std::os::windows::fs::MetadataExt;
        let d = tmp("marks");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let attrib = |f: &str, p: PathBuf| assert!(winrust_common::system::tool("attrib").arg(f).arg(p).status().unwrap().success());
        attrib("+r", d.join("src/one.txt"));
        attrib("+h", d.join("src/a"));
        attrib("+r", d.join("src/a/b"));
        attrib("+s", d.join("src/a/b"));
        copy_now(&[d.join("src")], &d.join("dst"), true, &Progress::new(String::new(), false)).unwrap();
        assert!(!d.join("src").exists(), "nothing is left behind");
        let marks = |p: &str| fs::metadata(d.join("dst").join(p)).unwrap().file_attributes() & 0x7;
        assert_eq!((marks("src/one.txt"), marks("src/a"), marks("src/a/b"), marks("src")), (0x1, 0x2, 0x5, 0));
        for p in ["dst/src/one.txt", "dst/src/a/b"] {
            attrib("-r", d.join(p));
        }
        attrib("-s", d.join("dst/src/a/b"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copies_a_tree_and_moves_it() {
        let d = tmp("copy");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let p = Progress::new(String::new(), false);
        copy_now(&[d.join("src")], &d.join("dst"), false, &p).unwrap();
        assert_eq!(fs::read_to_string(d.join("dst/src/one.txt")).unwrap(), "hello");
        assert_eq!(fs::read(d.join("dst/src/a/two.bin")).unwrap().len(), 300_000);
        assert!(d.join("dst/src/a/b/empty").is_file());
        assert_eq!((p.files.load(Relaxed), p.total_files.load(Relaxed)), (3, 3));
        assert_eq!(p.bytes.load(Relaxed), p.total_bytes.load(Relaxed));
        // again: the existing name gets " (2)", and as a move the source goes away
        copy_now(&[d.join("src")], &d.join("dst"), true, &Progress::new(String::new(), false)).unwrap();
        assert!(d.join("dst/src (2)/a/two.bin").is_file() && !d.join("src").exists());
        assert!(!can_fast_copy(&[d.join("dst")], &d.join("dst/src")), "into itself");
        let _ = fs::remove_dir_all(&d);
    }

    /// Review finding: a file of 256 MiB or more is copied with COPY_FILE_NO_BUFFERING, which older Windows refused for a size that is
    /// not a sector multiple. Measured on this machine (it writes 257 MB, so it is not run by default).
    #[test]
    #[ignore = "writes 257 MB"]
    fn a_big_file_of_an_odd_size_copies_unbuffered() {
        let d = tmp("bigodd");
        let size = BIG + 12_345; // not a multiple of any sector size
        let src = d.join("big.bin");
        let f = fs::File::create(&src).unwrap();
        f.set_len(size).unwrap();
        drop(f);
        let p = Progress::new(String::new(), false);
        copy_file(&src, &d.join("copy.bin"), size, true, &p).unwrap();
        assert_eq!(fs::metadata(d.join("copy.bin")).unwrap().len(), size);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_refused_unbuffered_copy_is_made_through_the_cache_and_never_removes_what_was_there() {
        let d = tmp("refused");
        let dst = d.join("big.bin");
        let p = Progress::new(String::new(), false);
        // the card: no unbuffered I/O, and it leaves a half file behind
        let card = |raw: bool| {
            if raw {
                fs::write(&dst, "half").unwrap();
                return Err(std::io::Error::from_raw_os_error(87));
            }
            assert!(!dst.exists(), "the half file is gone before the second attempt");
            fs::write(&dst, "whole")
        };
        with_cache_if_refused(&dst, true, &p, card).unwrap();
        assert_eq!(fs::read_to_string(&dst).unwrap(), "whole");
        // a file that was there: no second attempt, nothing removed
        let mut tries = 0;
        assert!(with_cache_if_refused(&dst, true, &p, |_| { tries += 1; Err(std::io::Error::from_raw_os_error(87)) }).is_err());
        assert_eq!((tries, fs::read_to_string(&dst).unwrap().as_str()), (1, "whole"));
        // and the real call onto it
        fs::write(d.join("src.bin"), "new").unwrap();
        assert!(copy_file(&d.join("src.bin"), &dst, BIG, true, &p).is_err());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "whole");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_copy_stops_on_cancel_leaves_no_half_file_and_a_move_deletes_nothing() {
        let d = tmp("cancel");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        // cancelled before it starts: nothing is copied, nothing deleted, the answer is an error (so a cut stays on the clipboard)
        let p = Progress::new(String::new(), false);
        p.cancel.store(true, Relaxed);
        let r = copy_now(&[d.join("src")], &d.join("dst"), true, &p);
        assert_eq!(r, Err("Отменено".to_string()), "tests run in Russian");
        assert!(d.join("src/one.txt").is_file() && d.join("src/a/two.bin").is_file(), "the source is whole");
        assert!(!d.join("dst/src/one.txt").exists());
        // cancelled inside a file (the callback of CopyFileExW says stop): an error and no half-written target
        let (src, dst) = (d.join("big.bin"), d.join("big-copy.bin"));
        fs::write(&src, vec![3u8; 8 << 20]).unwrap();
        assert!(copy_file(&src, &dst, 8 << 20, false, &p).is_err());
        assert!(!dst.exists(), "Windows deletes the half-written file");
        // not cancelled: the same call works
        assert!(copy_file(&src, &dst, 8 << 20, false, &Progress::new(String::new(), false)).is_ok());
        let _ = fs::remove_dir_all(&d);
    }

    /// A tree whose paths pass MAX_PATH (260): std's own calls cope, CopyFileExW does not without the \\?\ form.
    #[test]
    fn copies_a_tree_deeper_than_max_path() {
        let d = tmp("long");
        let mut deep = d.join("src");
        for _ in 0..5 {
            deep.push("a-folder-name-that-is-rather-long-so-that-five-of-them-pass-the-limit");
        }
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("file.txt"), "deep hello").unwrap();
        assert!(deep.join("file.txt").as_os_str().len() > 300, "the test needs a path past MAX_PATH");
        fs::create_dir(d.join("dst")).unwrap();
        let p = Progress::new(String::new(), false);
        copy_now(&[d.join("src")], &d.join("dst"), true, &p).unwrap(); // a move across drives: copy, then delete the source
        let back = deep.strip_prefix(&d).unwrap().to_path_buf();
        assert_eq!(fs::read_to_string(d.join("dst").join(back).join("file.txt")).unwrap(), "deep hello");
        assert!(!d.join("src").exists(), "the source went away");
        assert_eq!((p.files.load(Relaxed), p.total_files.load(Relaxed)), (1, 1));
        let _ = fs::remove_dir_all(&d);
    }

    /// Review finding: the archive name chosen before the job ran may be taken by then; packing must not truncate that file, and a failed
    /// pack must not delete it. The same for the folder an unpack makes and a cancelled unpack removes.
    #[test]
    fn a_pack_and_an_unpack_leave_a_name_that_got_taken_alone() {
        let d = tmp("taken");
        tree(&d);
        fs::write(d.join("out.zip"), "theirs").unwrap();
        // a pack that fails (the source is gone): its own half-made archive is removed, theirs stays
        assert!(zip_now(&[d.join("missing")], &d.join("out.zip"), &Progress::new(String::new(), false)).is_err());
        assert_eq!(fs::read_to_string(d.join("out.zip")).unwrap(), "theirs");
        assert!(!d.join("out (2).zip").exists(), "the failed pack's file is gone");
        // a pack that works goes to the next name
        zip_now(&[d.join("src")], &d.join("out.zip"), &Progress::new(String::new(), false)).unwrap();
        assert_eq!(fs::read_to_string(d.join("out.zip")).unwrap(), "theirs");
        assert!(fs::metadata(d.join("out (2).zip")).unwrap().len() > 100);
        // a cancelled unpack removes the folder it made, not the folder that took its name meanwhile
        fs::copy(d.join("out (2).zip"), d.join("pack.zip")).unwrap();
        fs::create_dir_all(d.join("pack")).unwrap();
        fs::write(d.join("pack/keep.txt"), "theirs").unwrap();
        let p = Progress::new(String::new(), false);
        p.cancel.store(true, Relaxed);
        extract_now(&[d.join("pack.zip")], &d, &p).unwrap(); // a cancel is not an error
        assert_eq!(fs::read_to_string(d.join("pack/keep.txt")).unwrap(), "theirs");
        assert!(!d.join("pack (2)").exists(), "the folder it made is gone");
        let _ = fs::remove_dir_all(&d);
    }

    /// Review finding: a move across drives deleted whole source folders, and with them files made there after the scan.
    #[test]
    fn a_move_deletes_only_what_it_scanned_and_copied() {
        let d = tmp("late");
        tree(&d);
        let mut entries = vec![];
        walk(&d.join("src"), PathBuf::from("src"), &mut entries).unwrap();
        fs::create_dir(d.join("dst")).unwrap();
        copy_now(&[d.join("src")], &d.join("dst"), false, &Progress::new(String::new(), false)).unwrap();
        fs::write(d.join("src/a/late.txt"), "made after the scan").unwrap();
        fs::write(d.join("src/one.txt"), "hello, and more than it was").unwrap(); // grew after the scan
        let stayed = remove_moved(&entries, &d.join("dst"));
        assert_eq!(fs::read_to_string(d.join("src/a/late.txt")).unwrap(), "made after the scan");
        assert_eq!(fs::read_to_string(d.join("src/one.txt")).unwrap(), "hello, and more than it was");
        assert!(!d.join("src/a/two.bin").exists() && !d.join("src/a/b").exists(), "what was copied is gone, an emptied folder too");
        assert!(d.join("src/a").is_dir(), "a folder with something left in it stays");
        assert!(stayed.iter().any(|s| s.contains("one.txt")) && stayed.iter().any(|s| s.contains("src")), "it says what stayed: {stayed:?}");
        // nothing new: everything goes, as before
        let d2 = tmp("late2");
        tree(&d2);
        let mut e2 = vec![];
        walk(&d2.join("src"), PathBuf::from("src"), &mut e2).unwrap();
        fs::create_dir(d2.join("dst")).unwrap();
        copy_now(&[d2.join("src")], &d2.join("dst"), false, &Progress::new(String::new(), false)).unwrap();
        assert!(remove_moved(&e2, &d2.join("dst")).is_empty() && !d2.join("src").exists());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    fn a_source_rewritten_at_the_same_size_after_it_was_copied_is_kept() {
        let d = tmp("rewritten");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let mut entries = vec![];
        walk(&d.join("src"), PathBuf::from("src"), &mut entries).unwrap();
        copy_now(&[d.join("src")], &d.join("dst"), false, &Progress::new(String::new(), false)).unwrap();
        fs::write(d.join("src/one.txt"), "HELLO").unwrap(); // the same five bytes, new content
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options().write(true).open(d.join("src/one.txt")).unwrap().set_modified(later).unwrap();
        fs::remove_file(d.join("dst/src/a/two.bin")).unwrap(); // and a copy that is gone again
        let stayed = remove_moved(&entries, &d.join("dst"));
        assert_eq!(fs::read_to_string(d.join("src/one.txt")).unwrap(), "HELLO");
        assert!(d.join("src/a/two.bin").is_file(), "no copy, no delete");
        assert!(!d.join("src/a/b/empty").exists(), "what did arrive is moved");
        assert!(stayed.iter().any(|s| s.contains("one.txt")) && stayed.iter().any(|s| s.contains("two.bin")), "{stayed:?}");
        let _ = fs::remove_dir_all(&d);
    }

    /// Review finding: unpacking a few things from a browsed archive ran on a bare thread and its error was dropped.
    #[test]
    fn unpacking_selected_items_reports_its_error_and_names_the_partial_folder() {
        let d = tmp("some");
        tree(&d);
        let z = d.join("t.zip");
        zip_now(&[d.join("src")], &z, &Progress::new(String::new(), false)).unwrap();
        extract_selected_now(&z, &["src/one.txt".to_string()], &d.join("t")).unwrap();
        assert_eq!(fs::read_to_string(d.join("t/one.txt")).unwrap(), "hello");
        // a damaged archive: an error comes back, and the folder that was made is not left empty
        fs::write(d.join("bad.zip"), b"not an archive at all").unwrap();
        let e = extract_selected_now(&d.join("bad.zip"), &["x".to_string()], &d.join("bad")).unwrap_err();
        assert!(e.contains("bad.zip") && !d.join("bad").exists(), "{e}");
        // an entry that fails after something was unpacked: the error says where the partial result is
        let mut bytes = fs::read(&z).unwrap();
        let at = bytes.windows(4).rposition(|w| w == [0x50, 0x4b, 0x01, 0x02]).unwrap(); // the last central directory entry
        bytes[at + 16] ^= 0xff; // its checksum
        fs::write(d.join("half.zip"), &bytes).unwrap();
        let e = extract_selected_now(&d.join("half.zip"), &["src".to_string()], &d.join("half")).unwrap_err();
        assert!(d.join("half").is_dir() && e.contains("is in"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }

    /// By hand, on real disks: `RX_BENCH_SRC` and `RX_BENCH_DST` are scratch folders (made and removed here), then
    /// `cargo test -p rust-explorer --release bench_copy -- --ignored --nocapture`. One 1 GiB file and 1000 of 64 KiB, the source
    /// pushed out of the cache first and the copy flushed to the disk inside the time.
    #[test]
    #[ignore = "writes 1 GiB into the folders named by RX_BENCH_SRC and RX_BENCH_DST"]
    fn bench_copy() {
        use std::{io::Write, os::windows::fs::OpenOptionsExt};
        let (Some(src), Some(dst)) = (std::env::var_os("RX_BENCH_SRC").map(PathBuf::from), std::env::var_os("RX_BENCH_DST").map(PathBuf::from)) else { return };
        assert!(!src.exists() && !dst.exists(), "scratch folders only");
        fs::create_dir_all(src.join("small")).unwrap();
        fs::create_dir_all(&dst).unwrap();
        let block: Vec<u8> = (0..1 << 20).map(|i: u32| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
        let mut big = fs::File::create(src.join("big.bin")).unwrap();
        for _ in 0..1024 { big.write_all(&block).unwrap(); }
        big.sync_all().unwrap();
        drop(big);
        for i in 0..1000 { fs::write(src.join(format!("small/{i}")), &block[..64 << 10]).unwrap(); }
        let mut files = vec![];
        walk(&src, PathBuf::from("src"), &mut files).unwrap();
        let mut times = vec![];
        for round in 0..3 {
            for f in files.iter().filter(|e| e.2.is_some()) {
                drop(fs::OpenOptions::new().read(true).custom_flags(0x2000_0000).open(&f.0)); // FILE_FLAG_NO_BUFFERING: drops its cache
            }
            let to = dst.join(round.to_string());
            fs::create_dir(&to).unwrap();
            let t = Instant::now();
            copy_now(std::slice::from_ref(&src), &to, false, &Progress::new(String::new(), false)).unwrap();
            let mut made = vec![];
            walk(&to, PathBuf::new(), &mut made).unwrap();
            for f in made.iter().filter(|e| e.2.is_some()) {
                fs::OpenOptions::new().write(true).open(&f.0).unwrap().sync_all().unwrap();
            }
            times.push(t.elapsed().as_secs_f64());
            fs::remove_dir_all(&to).unwrap();
        }
        let mb = files.iter().filter_map(|e| e.2).sum::<u64>() as f64 / 1e6;
        println!("BENCH {} -> {}: {times:.1?} s, {:.0} MB/s median", src.display(), dst.display(), { let mut s = times.clone(); s.sort_by(f64::total_cmp); mb / s[1] });
        let _ = (fs::remove_dir_all(&src), fs::remove_dir_all(&dst));
    }

    #[test]
    fn zip_round_trip() {
        let d = tmp("zip");
        tree(&d);
        let z = d.join("out.zip");
        zip_now(&[d.join("src")], &z, &Progress::new(String::new(), false)).unwrap();
        extract_one(&z, &d.join("back")).unwrap();
        assert_eq!(fs::read_to_string(d.join("back/src/one.txt")).unwrap(), "hello");
        assert_eq!(fs::read(d.join("back/src/a/two.bin")).unwrap(), vec![7u8; 300_000]);
        assert!(d.join("back/src/a/b/empty").is_file());
        assert!(extract_one(&d.join("src/one.txt"), &d.join("bad")).is_err(), "not an archive");
        let _ = fs::remove_dir_all(&d);
    }

    /// Our ZIP against an independent implementation, both ways, and against Windows' own tar.
    #[test]
    fn zip_agrees_with_other_implementations() {
        use std::io::{Read, Write};
        let d = tmp("xzip");
        tree(&d);
        let z = d.join("ours.zip");
        zip_now(&[d.join("src")], &z, &Progress::new(String::new(), false)).unwrap();
        let mut a = zip::ZipArchive::new(fs::File::open(&z).unwrap()).unwrap();
        let mut two = vec![];
        a.by_name("src/a/two.bin").unwrap().read_to_end(&mut two).unwrap(); // the crate checks the CRC itself
        assert_eq!(two, vec![7u8; 300_000]);
        assert!(a.by_name("src/a/b/").is_ok() && a.by_name("src/one.txt").is_ok());
        let t = winrust_common::system::tool("tar").arg("-xf").arg(&z).arg("-C").arg(&d).current_dir(&d).status();
        if let Ok(t) = t {
            assert!(t.success(), "tar could not read our zip");
            assert_eq!(fs::read(d.join("src/a/two.bin")).unwrap().len(), 300_000);
        }
        // theirs, with deflate and with stored entries
        let theirs = d.join("theirs.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&theirs).unwrap());
        let (def, sto) = (zip::write::SimpleFileOptions::default(), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored));
        w.start_file("a/x.txt", def).unwrap();
        w.write_all(&b"hello hello hello ".repeat(5000)).unwrap();
        w.start_file("raw.bin", sto).unwrap();
        w.write_all(&[1, 2, 3]).unwrap();
        w.add_directory("empty/", def).unwrap();
        w.finish().unwrap();
        extract_one(&theirs, &d.join("theirs")).unwrap();
        assert_eq!(fs::read(d.join("theirs/a/x.txt")).unwrap().len(), 90_000);
        assert_eq!(fs::read(d.join("theirs/raw.bin")).unwrap(), [1, 2, 3]);
        assert!(d.join("theirs/empty").is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    /// An archive from a case-sensitive system holds a.txt and A.txt: both arrive, neither on top of the other. And a cancel stops.
    #[test]
    fn archive_entries_that_differ_only_in_case_both_arrive() {
        let d = tmp("casearc");
        let mut z = crate::zipx::Writer::new(fs::File::create(d.join("t.zip")).unwrap());
        fs::write(d.join("one"), "first").unwrap();
        fs::write(d.join("two"), "second").unwrap();
        z.add_prepared(crate::zipx::prepare("dir/a.txt".into(), &d.join("one")).unwrap()).unwrap();
        z.add_prepared(crate::zipx::prepare("DIR/A.txt".into(), &d.join("two")).unwrap()).unwrap();
        z.finish().unwrap();
        let mut z = sevenz_rust2::ArchiveWriter::create(d.join("t.7z")).unwrap();
        for (name, data) in [("dir/a.txt", "first"), ("DIR/A.txt", "second")] {
            z.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(data.as_bytes())).unwrap();
        }
        z.finish().unwrap();
        for a in ["t.zip", "t.7z"] {
            let out = d.join(format!("out-{a}"));
            extract_one(&d.join(a), &out).unwrap();
            let read = |n: &str| fs::read_to_string(out.join("dir").join(n)).unwrap();
            assert_eq!((read("a.txt"), read("A (2).txt")), ("first".into(), "second".into()), "{a}");
            let p = Progress::new(String::new(), false);
            p.cancel.store(true, Relaxed);
            extract_now(&[d.join(a)], &d, &p).unwrap(); // a cancel is not an error
            assert!(!d.join("t").exists(), "{a}: nothing is left of a cancelled unpack");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unpacks_7z() {
        let d = tmp("7z");
        tree(&d);
        let a = d.join("t.7z");
        sevenz_rust2::compress_to_path(d.join("src"), &a).unwrap();
        extract_one(&a, &d.join("back")).unwrap();
        let found: Vec<PathBuf> = {
            let mut v = vec![];
            walk(&d.join("back"), PathBuf::new(), &mut v).unwrap();
            v.into_iter().filter(|e| e.2.is_some()).map(|e| e.1).collect()
        };
        assert_eq!(found.len(), 3, "{found:?}");
        let two = found.iter().find(|p| p.ends_with("two.bin")).unwrap();
        assert_eq!(fs::read(d.join("back").join(two)).unwrap(), vec![7u8; 300_000]);
        let _ = fs::remove_dir_all(&d);
    }

    /// By hand, on real data: `set RX_LIVE=<folder>` then `cargo test -p rust-explorer --release live_zip -- --ignored --nocapture`.
    /// Packs the folder with our engine, unpacks it with Windows' tar, PowerShell's Expand-Archive and our own, and compares every file.
    #[test]
    #[ignore]
    fn live_zip() {
        let Some(src) = std::env::var_os("RX_LIVE").map(PathBuf::from) else { return };
        let d = tmp("live");
        let z = d.join("live.zip");
        let t = Instant::now();
        zip_now(std::slice::from_ref(&src), &z, &Progress::new(String::new(), false)).unwrap();
        let mut files = vec![];
        walk(&src, PathBuf::new(), &mut files).unwrap();
        let raw: u64 = files.iter().filter_map(|e| e.2).sum();
        println!("LIVE packed {} files, {} -> {} bytes in {:?}", files.iter().filter(|e| e.2.is_some()).count(), raw, fs::metadata(&z).unwrap().len(), t.elapsed());
        let name = src.file_name().unwrap();
        let (a, b, c) = (d.join("tar"), d.join("ps"), d.join("ours"));
        for o in [&a, &b] {
            fs::create_dir_all(o).unwrap();
        }
        let t = Instant::now();
        assert!(winrust_common::system::tool("tar").arg("-xf").arg(&z).arg("-C").arg(&a).status().unwrap().success());
        println!("LIVE tar unpacked in {:?}", t.elapsed());
        let t = Instant::now();
        let ps = winrust_common::system::tool("powershell").args(["-NoProfile", "-Command", &format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", z.display(), b.display())]).status().unwrap();
        println!("LIVE Expand-Archive {} in {:?}", ps.success(), t.elapsed());
        assert!(ps.success());
        let t = Instant::now();
        extract_one(&z, &c).unwrap();
        println!("LIVE ours unpacked in {:?}", t.elapsed());
        let mut bad = 0;
        for (path, rel, size, _) in &files {
            if size.is_none() {
                continue;
            }
            let want = fs::read(path).unwrap();
            for root in [&a, &b, &c] {
                let got = fs::read(root.join(name).join(rel.strip_prefix(name).unwrap_or(rel)));
                let got = got.or_else(|_| fs::read(root.join(rel)));
                if got.as_deref().ok() != Some(&want[..]) {
                    bad += 1;
                    println!("LIVE MISMATCH {} in {}", rel.display(), root.display());
                }
            }
        }
        println!("LIVE compared {} files x 3 unpackers, {bad} mismatches", files.iter().filter(|e| e.2.is_some()).count());
        let _ = fs::remove_dir_all(&d);
        assert_eq!(bad, 0);
    }

    #[test]
    fn write_probe_keeps_existing_files() {
        let d = tmp("probe");
        let mine = d.join(format!(".winrust-{}-0.tmp", std::process::id()));
        fs::write(&mine, "user data").unwrap();
        assert!(writable(&d));
        assert_eq!(fs::read_to_string(&mine).unwrap(), "user data", "a file with the probe's name is left alone");
        assert!(!writable(&d.join("missing")));
        let _ = fs::remove_dir_all(&d);
    }

    /// A move to another drive must not delete a folder link it did not copy (a junction needs no privilege to make).
    #[test]
    fn move_refuses_folder_links() {
        let d = tmp("links");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let made = winrust_common::system::tool("cmd").arg("/c").arg("mklink").arg("/J").arg(d.join("src/jn")).arg(d.join("dst")).output().is_ok_and(|o| o.status.success());
        if made {
            let e = copy_now(&[d.join("src")], &d.join("dst"), true, &Progress::new(String::new(), false)).unwrap_err();
            assert!(e.contains("jn") && d.join("src/one.txt").is_file() && !d.join("dst/src").exists(), "{e}");
            // a plain copy still goes on, without the link
            copy_now(&[d.join("src")], &d.join("dst"), false, &Progress::new(String::new(), false)).unwrap();
            assert!(d.join("dst/src/one.txt").is_file() && !d.join("dst/src/jn").exists());
            let _ = fs::remove_dir(d.join("src/jn")); // the junction itself, not what it points at
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn volumes_and_names() {
        assert!(same_volume(Path::new(r"C:\a"), Path::new(r"c:\b\c")));
        assert!(!same_volume(Path::new(r"C:\a"), Path::new(r"D:\a")));
        assert_eq!(zip_name(Path::new(r"a\b\c.txt")), "a/b/c.txt");
        assert!(is_archive(Path::new("x.ZIP")) && is_archive(Path::new("y.7z")) && !is_archive(Path::new("z.rar")));
    }

    #[test]
    fn one_file_at_a_time_on_a_spinning_or_a_shared_disk_and_many_only_between_two_ssds() {
        let (hdd, ssd0, ssd1, unknown) = ((Some(true), Some(1)), (Some(false), Some(0)), (Some(false), Some(2)), (None, None));
        assert_eq!((io_threads(hdd, ssd0), io_threads(ssd0, hdd), io_threads(unknown, hdd)), (1, 1, 1));
        assert_eq!(io_threads(ssd0, ssd0), 1);
        assert_eq!((io_threads(ssd0, unknown), io_threads(unknown, unknown), io_threads((Some(false), None), ssd0)), (2, 2, 2));
        assert!((3..=8).contains(&io_threads(ssd0, ssd1)));
    }

    #[test]
    fn a_drive_is_asked_about_once_for_its_letter_in_any_form_of_its_path_until_the_cache_is_cleared() {
        assert_eq!(drive_slot(Path::new(r"C:\Windows")), Some(2));
        assert_eq!(drive_slot(Path::new(r"d:\Games")), Some(3));
        assert_eq!(drive_slot(Path::new(r"\\?\E:\data")), Some(4), "the long form names a drive too");
        assert_eq!(drive_slot(Path::new("F:")), Some(5));
        assert_eq!(drive_slot(Path::new(r"\\server\share\file")), None);
        assert_eq!(drive_slot(Path::new(r"relative\path")), None);
        assert_eq!(drive_slot(Path::new("")), None);
        // Z: is a letter nothing else here asks about: a kept answer is given back without opening the volume
        SEEK_CACHE[25].store(2, Relaxed);
        assert!(seek_penalty(Path::new(r"Z:\Games")) && seek_penalty(Path::new(r"\\?\z:\x")));
        SEEK_CACHE[25].store(1, Relaxed);
        assert!(!seek_penalty(Path::new(r"Z:\Games")));
        clear_seek_cache();
        assert_eq!(SEEK_CACHE[25].load(Relaxed), 0);
    }
}