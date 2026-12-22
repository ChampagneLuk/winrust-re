// rs [-d X] <term>...   search file names on an NTFS volume (reads the MFT; needs an admin shell).
// rs [-d X] --serve     keep the index in memory, follow the USN journal, answer queries over a named pipe.
// `rs text:<phrase> [*.ext] [C:\folder]` searches inside files (needs the server), one path per line as it is found.
// With a server running, `rs <term>` answers in milliseconds; without one it scans the volume itself.
// rs --install / --uninstall   (admin) run the server at every boot as a SYSTEM scheduled task.
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    mem::{size_of, ManuallyDrop},
    os::windows::io::FromRawHandle,
    path::PathBuf,
    ptr,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
mod common;
use common::*;
use winrust_common::content::{self, LIST};
use winrust_common::search::{Exclude, REQUEST_MAX, ask_excluding, excludes, parse_excludes, strip_app_ext};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES},
    Storage::FileSystem::*,
    System::{IO::DeviceIoControl, Ioctl::*, Pipes::*},
};

/// Compact file index. A file's slot is its MFT record number (the low 48 bits of the FRN; the sequence
/// number is dropped), so lookup is a plain Vec index. Names live in one byte arena instead of one
/// String each. ~12 bytes per slot + the name bytes, about a third of a HashMap<u64, (u64, String)>.
#[derive(Clone, Copy, Default)]
#[repr(C, packed(2))] // 10 bytes, not 12: ~3 MB less per 1.6 M slots (the snapshot file keeps its 12-byte slots)
struct Ent {
    parent: u32, // parent's record number
    off: u32,    // name offset in the arena
    len: u16,    // name length in bytes; 0 = slot unused
}

const _: () = assert!(size_of::<Ent>() == 10);

#[derive(Default)]
struct Index {
    ents: Vec<Ent>,
    arena: Vec<u8>,
    live: usize,
    garbage: usize, // arena bytes owned by deleted/renamed entries
}

const MAGIC: &[u8; 8] = b"RSIDX001";
const REC_MASK: u64 = (1 << 48) - 1;
const MAX_REC: usize = 1 << 28; // ignore absurd record numbers rather than allocating for them

impl Index {
    fn new() -> Self {
        Self::default()
    }

    fn len(&self) -> usize {
        self.live
    }

    fn insert(&mut self, frn: u64, parent: u64, name: &str) {
        let rec = (frn & REC_MASK) as usize;
        if rec >= MAX_REC || name.len() > u16::MAX as usize {
            return;
        }
        if rec >= self.ents.len() {
            // grow in fixed chunks: after shrink() a doubling Vec would double the whole index
            if rec >= self.ents.capacity() {
                self.ents.reserve_exact(rec + 1 - self.ents.len() + (1 << 16));
            }
            self.ents.resize(rec + 1, Ent::default());
        }
        let old = self.ents[rec].len as usize;
        if old > 0 {
            self.garbage += old;
        } else {
            self.live += 1;
        }
        if self.arena.capacity() - self.arena.len() < name.len() {
            self.arena.reserve_exact(1 << 20);
        }
        let off = self.arena.len() as u32;
        self.arena.extend_from_slice(name.as_bytes());
        self.ents[rec] = Ent { parent: (parent & REC_MASK) as u32, off, len: name.len() as u16 };
        // a dead name is kept until it is an eighth of the arena (was a third: ~4 MB held for nothing on a busy disk)
        if self.garbage > (2 << 20) && self.garbage * 8 > self.arena.len() {
            self.compact();
        }
    }

    fn remove(&mut self, frn: u64) {
        if let Some(e) = self.ents.get_mut((frn & REC_MASK) as usize)
            && e.len > 0
        {
            self.garbage += e.len as usize;
            e.len = 0;
            self.live -= 1;
        }
    }

    fn name(&self, e: &Ent) -> &str {
        // SAFETY: the arena only ever receives bytes of a &str, and (off, len) always span one whole name.
        unsafe { std::str::from_utf8_unchecked(&self.arena[e.off as usize..e.off as usize + e.len as usize]) }
    }

    /// (parent record, name) of a live record.
    fn get(&self, rec: u32) -> Option<(u32, &str)> {
        self.ents.get(rec as usize).filter(|e| e.len > 0).map(|e| (e.parent, self.name(e)))
    }

    /// `f(record number, name)` over every live entry, split across all cores; results keep record order.
    fn par_filter_map<T: Send>(&self, f: impl Fn(u32, &str) -> Option<T> + Sync) -> Vec<T> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let chunk = self.ents.len().div_ceil(threads).max(1);
        std::thread::scope(|s| {
            let f = &f;
            let jobs: Vec<_> = self
                .ents
                .chunks(chunk)
                .enumerate()
                .map(|(ci, c)| {
                    s.spawn(move || {
                        let live = c.iter().enumerate().filter(|(_, e)| e.len > 0);
                        live.filter_map(|(i, e)| f((ci * chunk + i) as u32, self.name(e))).collect::<Vec<T>>()
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        })
    }

    fn compact(&mut self) {
        let mut arena = Vec::with_capacity(self.arena.len() - self.garbage);
        for e in self.ents.iter_mut().filter(|e| e.len > 0) {
            let s = e.off as usize;
            let off = arena.len() as u32;
            arena.extend_from_slice(&self.arena[s..s + e.len as usize]);
            e.off = off;
        }
        self.arena = arena;
        self.garbage = 0;
    }

    /// Snapshot file: header, then the slots, then the name arena. `jid`/`usn` = the journal position the
    /// snapshot is consistent with, so a later run can replay only what changed since.
    fn write_to(&self, w: &mut impl Write, jid: u64, usn: i64) -> io::Result<()> {
        w.write_all(MAGIC)?;
        for v in [jid, usn as u64, self.ents.len() as u64, self.arena.len() as u64, self.live as u64] {
            w.write_all(&v.to_le_bytes())?;
        }
        for e in &self.ents {
            w.write_all(&e.parent.to_le_bytes())?;
            w.write_all(&e.off.to_le_bytes())?;
            w.write_all(&e.len.to_le_bytes())?;
            w.write_all(&[0, 0])?;
        }
        w.write_all(&self.arena)
    }

    /// Inverse of write_to. None for anything that is not a fully consistent snapshot: the arena is read
    /// back through `from_utf8_unchecked`, so every live name is re-validated here.
    fn read_from(b: &[u8]) -> Option<(Index, u64, i64)> {
        const HEADER: usize = 8 + 5 * 8;
        if b.len() < HEADER || &b[..8] != MAGIC {
            return None;
        }
        let num = |i: usize| u64::from_le_bytes(b[8 + i * 8..16 + i * 8].try_into().unwrap());
        let (jid, usn, n_ents, arena_len, live) = (num(0), num(1) as i64, num(2) as usize, num(3) as usize, num(4) as usize);
        if n_ents > MAX_REC || b.len() != HEADER + n_ents * 12 + arena_len {
            return None;
        }
        let arena = b[HEADER + n_ents * 12..].to_vec();
        let (mut ents, mut seen, mut used) = (Vec::with_capacity(n_ents), 0usize, 0usize);
        for c in b[HEADER..HEADER + n_ents * 12].as_chunks::<12>().0 {
            let e = Ent { parent: u32::from_le_bytes(c[0..4].try_into().unwrap()), off: u32::from_le_bytes(c[4..8].try_into().unwrap()), len: u16::from_le_bytes(c[8..10].try_into().unwrap()) };
            if e.len > 0 {
                let name = arena.get(e.off as usize..e.off as usize + e.len as usize)?;
                std::str::from_utf8(name).ok()?;
                seen += 1;
                used += e.len as usize;
            }
            ents.push(e);
        }
        (seen == live).then(|| (Index { ents, arena, live, garbage: arena_len.saturating_sub(used) }, jid, usn))
    }

    /// Drop the slack left by growth; call once after the initial scan.
    fn shrink(&mut self) {
        self.compact();
        self.ents.shrink_to_fit();
        self.arena.shrink_to_fit();
    }
}
const SHOW: usize = 100;

fn open_volume(drive: char) -> Result<HANDLE, String> {
    let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain([0]).collect();
    let h = unsafe {
        CreateFileW(path.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut())
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(format!(
            "cannot open {drive}: (error {}). Run from an elevated (admin) shell; volume must be NTFS.",
            unsafe { GetLastError() }
        ));
    }
    Ok(h)
}

/// Calls f(frn, parent frn, reason, name) for each USN_RECORD_V2 in an ioctl reply (first 8 bytes = next cursor).
fn records(b: &[u8], mut f: impl FnMut(u64, u64, u32, String)) {
    let mut off = 8;
    while off + 60 <= b.len() {
        let r = &b[off..];
        let len = u32::from_le_bytes(r[0..4].try_into().unwrap()) as usize;
        if len == 0 || u16::from_le_bytes(r[4..6].try_into().unwrap()) != 2 {
            break; // only V2 (NTFS)
        }
        let frn = u64::from_le_bytes(r[8..16].try_into().unwrap());
        let parent = u64::from_le_bytes(r[16..24].try_into().unwrap());
        let reason = u32::from_le_bytes(r[40..44].try_into().unwrap());
        let nlen = u16::from_le_bytes(r[56..58].try_into().unwrap()) as usize;
        let noff = u16::from_le_bytes(r[58..60].try_into().unwrap()) as usize;
        let name: Vec<u16> = r[noff..noff + nlen].as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
        f(frn, parent, reason, String::from_utf16_lossy(&name));
        off += len;
    }
}

fn scan(h: HANDLE) -> Result<Index, String> {
    let mut idx = Index::new();
    let mut med = MFT_ENUM_DATA_V0 { StartFileReferenceNumber: 0, LowUsn: 0, HighUsn: i64::MAX };
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_ENUM_USN_DATA,
                &med as *const _ as _,
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr() as _,
                buf.len() as u32,
                &mut n,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            let e = unsafe { GetLastError() };
            return if e == ERROR_HANDLE_EOF {
                idx.shrink();
                Ok(idx)
            } else { Err(format!("FSCTL_ENUM_USN_DATA failed (error {e})")) };
        }
        let b = &buf[..n as usize];
        med.StartFileReferenceNumber = u64::from_le_bytes(b[..8].try_into().unwrap());
        records(b, |frn, parent, _, name| {
            idx.insert(frn, parent, &name);
        });
    }
}

fn journal(h: HANDLE) -> Result<USN_JOURNAL_DATA_V0, String> {
    let mut j: USN_JOURNAL_DATA_V0 = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let query = |j: &mut USN_JOURNAL_DATA_V0, n: &mut u32| unsafe {
        DeviceIoControl(h, FSCTL_QUERY_USN_JOURNAL, ptr::null(), 0, j as *mut _ as _, size_of::<USN_JOURNAL_DATA_V0>() as u32, n, ptr::null_mut()) != 0
    };
    if query(&mut j, &mut n) {
        return Ok(j);
    }
    let err = unsafe { GetLastError() };
    if err != ERROR_JOURNAL_NOT_ACTIVE {
        return Err(format!("USN journal not available (error {err})"));
    }
    // A drive nobody asked for one yet (a games or data disk) has none and the search used to give up on it. Made with
    // Windows' own default size (32 MB, grown 8 MB at a time), as its indexer would; nothing else on the drive changes.
    let create = CREATE_USN_JOURNAL_DATA { MaximumSize: 32 << 20, AllocationDelta: 8 << 20 };
    let made = unsafe { DeviceIoControl(h, FSCTL_CREATE_USN_JOURNAL, &create as *const _ as _, size_of::<CREATE_USN_JOURNAL_DATA>() as u32, ptr::null_mut(), 0, &mut n, ptr::null_mut()) != 0 };
    if !made || !query(&mut j, &mut n) {
        return Err(format!("USN journal not available and could not be made (error {})", unsafe { GetLastError() }));
    }
    Ok(j)
}

/// The live index plus the journal position it is consistent with. Index and position change together
/// under one lock, so a snapshot taken under that lock can always be resumed from `usn`.
struct Shared {
    idx: Index,
    jid: u64,
    usn: i64,
    dirty: bool, // changed since the last snapshot
}

/// Applies journal changes to the shared index. Returns only when the journal can no longer be followed.
fn tail(drive: char, sh: &Mutex<Shared>) {
    let h = match open_volume(drive) {
        Ok(h) => h,
        Err(e) => return eprintln!("{e}"),
    };
    let mask = USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_NEW_NAME;
    let mut buf = vec![0u8; 1 << 16];
    let (jid, mut usn) = {
        let g = sh.lock().unwrap();
        (g.jid, g.usn)
    };
    loop {
        let rd = READ_USN_JOURNAL_DATA_V0 { StartUsn: usn, ReasonMask: mask, ReturnOnlyOnClose: 0, Timeout: 1, BytesToWaitFor: 1, UsnJournalID: jid };
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(h, FSCTL_READ_USN_JOURNAL, &rd as *const _ as _, size_of::<READ_USN_JOURNAL_DATA_V0>() as u32, buf.as_mut_ptr() as _, buf.len() as u32, &mut n, ptr::null_mut())
        };
        if ok == 0 {
            eprintln!("journal read failed (error {}); rebuilding the index", unsafe { GetLastError() });
            unsafe { CloseHandle(h) };
            return;
        }
        let b = &buf[..n as usize];
        usn = i64::from_le_bytes(b[..8].try_into().unwrap());
        let mut g = sh.lock().unwrap();
        if b.len() > 8 {
            records(b, |frn, parent, reason, name| {
                if reason & USN_REASON_FILE_DELETE != 0 {
                    g.idx.remove(frn);
                } else {
                    g.idx.insert(frn, parent, &name);
                }
            });
            g.dirty = true;
        }
        g.usn = usn;
    }
}

/// How long to wait before looking at a volume again after the follow of its journal ended: it doubles (to 2 minutes) while the follow
/// keeps failing at once, as a disk does that resets its bus over and over, and starts again at 15 s after one that ran for a minute.
fn next_backoff(cur_secs: u64, ran: Duration) -> u64 {
    if ran >= Duration::from_secs(60) { 15 } else { (cur_secs * 2).min(120) }
}

/// Keeps the index current for as long as the process lives: follow the journal, and when that is no
/// longer possible (journal wrapped past us, recreated, volume remounted) index from scratch and go on.
fn maintain(drive: char, sh: Arc<Mutex<Shared>>) {
    let mut backoff = 15u64;
    loop {
        let began = Instant::now();
        tail(drive, &sh);
        backoff = next_backoff(backoff, began.elapsed());
        thread::sleep(Duration::from_secs(backoff)); // never spin, or hammer a disk that keeps resetting
        loop {
            match open_volume(drive).and_then(|h| {
                // cursor first, then scan: nothing is missed
                let r = journal(h).and_then(|j| scan(h).map(|idx| (idx, j)));
                unsafe { CloseHandle(h) };
                r
            }) {
                Ok((idx, j)) => {
                    *sh.lock().unwrap() = Shared { idx, jid: j.UsnJournalID, usn: j.NextUsn, dirty: true };
                    eprintln!("index rebuilt");
                    break;
                }
                Err(e) => {
                    backoff = (backoff * 2).min(120);
                    eprintln!("rebuild failed: {e}; retrying in {backoff}s");
                    thread::sleep(Duration::from_secs(backoff));
                }
            }
        }
    }
}

/// Per-drive snapshot path. Under the account's own LOCALAPPDATA: for the SYSTEM service that is its private
/// profile, so other users cannot read a listing of every file name on the disk.
fn index_path(drive: char) -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("rs-search").join(format!("index-{drive}.bin")))
}

/// The saved index and the journal position to resume from, if it still fits this volume's journal.
fn load_saved(drive: char, j: &USN_JOURNAL_DATA_V0) -> Option<(Index, i64)> {
    let (idx, jid, usn) = Index::read_from(&fs::read(index_path(drive)?).ok()?)?;
    (jid == j.UsnJournalID && usn >= j.FirstUsn && usn <= j.NextUsn).then_some((idx, usn))
}

/// Takes the snapshot under the lock and writes it outside: a query must not wait for the disk. The dirty flag is used up
/// while the journal position and the names agree; a journal event during the write sets it again.
fn save_with(sh: &Mutex<Shared>, persist: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    let mut bytes = Vec::new();
    {
        let mut g = sh.lock().unwrap();
        if !g.dirty {
            return Ok(());
        }
        // exactly one snapshot, for the time of the write; an allocation that fails leaves the index dirty
        bytes.try_reserve_exact(48 + 12 * g.idx.ents.len() + g.idx.arena.len()).map_err(io::Error::other)?;
        g.idx.write_to(&mut bytes, g.jid, g.usn)?;
        g.dirty = false;
    }
    persist(&bytes).inspect_err(|_| sh.lock().unwrap().dirty = true)
}

/// Writes the snapshot (temp file + rename, so a crash never leaves a torn file) if anything changed.
fn save(drive: char, sh: &Mutex<Shared>) {
    let Some(path) = index_path(drive) else { return };
    let r = save_with(sh, |bytes| {
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path)
    });
    if let Err(e) = r {
        eprintln!("cannot save index to {}: {e}", path.display());
    }
}
const SAVE_EVERY: Duration = Duration::from_secs(600);

fn full_path(idx: &Index, drive: char, mut rec: u32) -> String {
    let mut parts = Vec::new();
    // depth cap guards against cycles in a corrupt index
    while let Some((parent, name)) = idx.get(rec) {
        parts.push(name);
        rec = parent;
        if parts.len() > 256 {
            break;
        }
    }
    parts.reverse();
    format!("{drive}:\\{}", parts.join("\\"))
}

/// Case-insensitive `name.contains(t)` for an already-lowercase `t`. Names are scanned millions of times
/// per query, so the ASCII case (nearly all names) must not allocate.
fn contains_ci(name: &str, t: &str) -> bool {
    if name.is_ascii() && t.is_ascii() {
        let (h, n) = (name.as_bytes(), t.as_bytes());
        if n.is_empty() {
            return true;
        }
        if n.len() > h.len() {
            return false;
        }
        // hand-rolled: the first-byte test rejects almost every position without a call
        'at: for i in 0..=h.len() - n.len() {
            if h[i].to_ascii_lowercase() != n[0] {
                continue;
            }
            for j in 1..n.len() {
                if h[i + j].to_ascii_lowercase() != n[j] {
                    continue 'at;
                }
            }
            return true;
        }
        false
    } else {
        name.to_lowercase().contains(t)
    }
}

/// A record the user's exclusions hide: its path's names are compared on the way up to the root, no String is built.
fn excluded(idx: &Index, drive: char, mut rec: u32, rules: &[Exclude]) -> bool {
    let mut names = Vec::with_capacity(16);
    while let Some((parent, name)) = idx.get(rec) {
        names.push(name);
        rec = parent;
        if names.len() > 256 {
            break;
        }
    }
    names.reverse();
    rules.iter().any(|r| r.hides(drive, &names))
}

/// `*.mp3` means the name ends with `.mp3` (#967); any other term is looked for anywhere in the name.
fn term_matches(name: &str, t: &str) -> bool {
    match t.strip_prefix('*').filter(|e| e.starts_with('.')) {
        Some(e) => name.len() >= e.len() && name.as_bytes()[name.len() - e.len()..].eq_ignore_ascii_case(e.as_bytes()),
        None => contains_ci(name, t),
    }
}

/// Where a name stands among the results, best first: (tier, name match, junk, path length); equal ones go by their names from
/// the file up. All of it can be read off the path alone, so the next page starts after the last path of the one before,
/// whatever changed in the index meanwhile: nothing listed comes back and nothing that stayed is skipped.
type Place = (u8, u8, u8, u32);

/// A record's names, the file's own first, up to the root.
fn up(idx: &Index, rec: u32) -> impl Iterator<Item = &str> {
    std::iter::successors(idx.get(rec), |&(parent, _)| idx.get(parent)).take(257).map(|(_, name)| name) // the cap of full_path
}

fn ends_ci(name: &str, e: &str) -> bool {
    name.len() >= e.len() && name.as_bytes()[name.len() - e.len()..].eq_ignore_ascii_case(e.as_bytes())
}

/// How well a name matches the first word typed: 0 it is the name (without the ending of a launchable one), 1 the name starts
/// with it, 2 the rest.
fn name_rank(leaf: &str, first: &str) -> u8 {
    let low;
    let name = if leaf.is_ascii() { leaf } else { low = leaf.to_lowercase(); &low };
    if strip_app_ext(name).eq_ignore_ascii_case(first) || name.eq_ignore_ascii_case(first) {
        0
    } else if name.as_bytes().get(..first.len()).is_some_and(|h| h.eq_ignore_ascii_case(first.as_bytes())) {
        1
    } else {
        2
    }
}

/// The best tier a name can have, whatever folder it is in, and whether that is its tier in any folder.
fn name_tier(leaf: &str) -> (u8, bool) {
    if ends_ci(leaf, ".lnk") {
        (0, false)
    } else if ends_ci(leaf, ".url") {
        (2, false)
    } else if [".exe", ".bat", ".cmd"].iter().any(|e| ends_ci(leaf, e)) {
        (2, true)
    } else {
        (3, true)
    }
}

/// The place of a file or folder by its `names` (as `up` gives them) for the first word typed. No allocation for ASCII names:
/// a broad query places every name on the disk.
fn place<'a>(mut names: impl Iterator<Item = &'a str>, first: &str) -> Place {
    let leaf = names.next().unwrap_or("");
    let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let (mut len, mut junk, mut menu, mut startup, mut recent) = (3 + leaf.len(), false, false, false, false); // 3: "C:\"
    let (mut below, mut below2) = ("", ""); // the two folders under `dir`, the file itself not counted
    for dir in names {
        len += 1 + dir.len();
        junk |= is(dir, "winsxs") || is(dir, "windowsapps");
        if is(dir, "start menu") && is(below, "programs") {
            menu = true;
            startup |= is(below2, "startup");
        }
        recent |= is(dir, "windows") && is(below, "recent");
        (below2, below) = (below, dir);
    }
    // the tiers of `winrust_common::search::path_tier`, from the folders seen on the way up
    let tier = match name_tier(leaf) {
        (tier, true) => tier,
        (0, false) => if menu && !startup { 0 } else if !recent { 1 } else { 3 },
        (tier, false) => if recent { 3 } else { tier },
    };
    (tier, name_rank(leaf, first), junk as u8, len as u32)
}

/// One page of hits in the order of `Place`, the page after the path `after` (None: the first), and how many hits there are
/// from its start on. Paths under `rules` (the user's search-exclude.txt) are not hits at all, so they cannot fill the rows.
fn page(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], after: Option<&str>) -> (Vec<String>, usize) {
    let first = terms[0].as_str();
    let after: Option<(Place, Vec<&str>)> = after.map(|p| {
        let names: Vec<&str> = p.split('\\').skip(1).collect();
        let names: Vec<&str> = names.into_iter().rev().collect();
        (place(names.iter().copied(), first), names)
    });
    let mut hits: Vec<(Place, u32)> = idx.par_filter_map(|rec, n| {
        if !terms.iter().all(|t| term_matches(n, t)) || (!rules.is_empty() && excluded(idx, drive, rec, rules)) {
            return None;
        }
        let Some((cut, names)) = &after else {
            // the first page, asked for on every keystroke: the name alone for now, the third part says the tier is certain
            let (tier, sure) = name_tier(n);
            return Some(((tier, name_rank(n, first), sure as u8, 0), rec));
        };
        let at = place(up(idx, rec), first);
        // none: an earlier page had it
        at.cmp(cut).then_with(|| up(idx, rec).cmp(names.iter().copied())).is_gt().then_some((at, rec))
    });
    let total = hits.len();
    if after.is_none() {
        place_the_best(idx, first, &mut hits);
    }
    let order = |a: &(Place, u32), b: &(Place, u32)| a.0.cmp(&b.0).then_with(|| up(idx, a.1).cmp(up(idx, b.1)));
    if total > SHOW {
        hits.select_nth_unstable_by(SHOW - 1, order);
        hits.truncate(SHOW);
    }
    hits.sort_unstable_by(order);
    (hits.into_iter().map(|(_, rec)| full_path(idx, drive, rec)).collect(), total)
}

/// Leaves of the first page's hits only those that can be among the first `SHOW`, and gives them their full place: a broad
/// word matches the whole disk, and reading every hit's folders would double the time of a keystroke. Where `SHOW` hits are
/// certain to be of some tier and name match or better, no name that can only be worse gets in.
fn place_the_best(idx: &Index, first: &str, hits: &mut Vec<(Place, u32)>) {
    let mut certain = [[0usize; 3]; 4]; // by tier and name match
    for &((tier, rank, sure, _), _) in hits.iter() {
        certain[tier as usize][rank as usize] += sure as usize;
    }
    let mut seen = 0;
    let worst = (0..4u8).flat_map(|t| (0..3u8).map(move |r| (t, r))).find(|&(t, r)| {
        seen += certain[t as usize][r as usize];
        seen >= SHOW
    });
    if let Some(worst) = worst {
        hits.retain(|&((tier, rank, ..), _)| (tier, rank) <= worst);
    }
    let chunk = hits.len().div_ceil(thread::available_parallelism().map_or(1, |n| n.get()).min(8)).max(1);
    thread::scope(|s| {
        for part in hits.chunks_mut(chunk) {
            s.spawn(move || part.iter_mut().for_each(|h| h.0 = place(up(idx, h.1), first)));
        }
    });
}

fn render(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], after: Option<&str>) -> String {
    let (paths, total) = page(idx, drive, terms, rules, after);
    let mut out = paths.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    if total > SHOW {
        out += &format!("... {} more\n", total - SHOW);
    }
    out
}

/// The reply to one request (common/src/search.rs): the typed words, then the client's exclusions, one a line. A first word
/// `after:` asks for the page after the path on the second line (`>` and the path): no file name holds a `:`, so a service
/// from before pages answers such a request with nothing. None: nothing to say.
fn reply(sh: &Mutex<Shared>, drive: char, req: &str) -> Option<String> {
    let (q, mut rest) = req.split_once('\n').unwrap_or((req, ""));
    let list = q.strip_prefix(LIST);
    let mut terms = if list.is_some() { vec![] } else { split_terms(q) };
    let mut after = None;
    if terms.first().is_some_and(|t| t == "after:") {
        terms.remove(0);
        let (line, more) = rest.split_once('\n').unwrap_or((rest, ""));
        (after, rest) = (Some(line.strip_prefix('>')?), more);
    }
    let rules: Vec<Exclude> = parse_excludes(rest).into_iter().filter(|r| r.drive.is_none_or(|d| d == drive)).collect();
    match list {
        Some(l) => Some(list_files(&sh.lock().unwrap().idx, drive, l, &rules)),
        None => (!terms.is_empty()).then(|| render(&sh.lock().unwrap().idx, drive, &terms, &rules, after)),
    }
}

/// The reply to a content search's request `\u{2}folder\u{2}ext,ext`: every file under the folder with one of those
/// extensions. Names only: the client reads them with its own rights, never this service (it runs as SYSTEM).
fn list_files(idx: &Index, drive: char, request: &str, rules: &[Exclude]) -> String {
    let (folder, exts) = request.split_once(LIST).unwrap_or((request, ""));
    let folder = format!("{}\\", folder.trim_end_matches('\\').to_lowercase());
    let exts: Vec<&str> = exts.split(',').collect();
    let paths = idx.par_filter_map(|rec, n| {
        let (_, ext) = n.rsplit_once('.')?;
        if !exts.iter().any(|e| ext.eq_ignore_ascii_case(e)) || excluded(idx, drive, rec, rules) {
            return None;
        }
        let p = full_path(idx, drive, rec);
        p.to_lowercase().starts_with(&folder).then_some(p)
    });
    format!("{LIST}ok\n{}", paths.join("\n"))
}

/// Pipe security: only SYSTEM, Administrators and `allow` (a user SID) get access. None = Windows' default for a pipe
/// (full control for SYSTEM, Administrators and the owner; others may read but cannot send a query).
fn pipe_security(allow: Option<&str>) -> Result<Option<SECURITY_ATTRIBUTES>, String> {
    let Some(sid) = allow else { return Ok(None) };
    let sddl: Vec<u16> = format!("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{sid})").encode_utf16().chain([0]).collect();
    let mut sd = ptr::null_mut();
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, ptr::null_mut()) };
    if ok == 0 {
        return Err(format!("bad --allow SID (error {})", unsafe { GetLastError() }));
    }
    // sd is intentionally never freed: it lives as long as the pipe, i.e. the process
    Ok(Some(SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 }))
}

fn serve(drive: char, allow: Option<String>) -> Result<(), String> {
    let sa = pipe_security(allow.as_deref())?;
    let h = open_volume(drive)?;
    let j = journal(h)?; // read the cursor BEFORE scanning so no change is missed
    let t = Instant::now();
    // A saved snapshot is only a head start: the journal replays everything that changed since it was written.
    let (idx, usn, how) = match load_saved(drive, &j) {
        Some((idx, usn)) => (idx, usn, "loaded"),
        None => (scan(h)?, j.NextUsn, "scanned"),
    };
    unsafe { CloseHandle(h) };
    eprintln!("{how} {} entries in {:?}, serving {}", idx.len(), t.elapsed(), pipe_name(drive));
    let idx = Arc::new(Mutex::new(Shared { idx, jid: j.UsnJournalID, usn, dirty: how == "scanned" }));

    let sh = idx.clone();
    thread::spawn(move || maintain(drive, sh));
    let sh = idx.clone();
    thread::spawn(move || loop {
        save(drive, &sh);
        thread::sleep(SAVE_EVERY);
    });

    listen(&pipe_name(drive), sa.as_ref(), drive, &idx)?;
    loop {
        thread::park(); // the pipe threads do the work
    }
}

/// All instances are made at once and never closed: with the maximum reached, nobody who may write to the pipe (which
/// includes making instances) can add one of their own. Several, so that a client that says nothing holds up only one.
const INSTANCES: u32 = 8;

/// Makes the pipe and answers on it, a thread for each instance.
fn listen(name: &str, sa: Option<&SECURITY_ATTRIBUTES>, drive: char, idx: &Arc<Mutex<Shared>>) -> Result<(), String> {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // the index names every file on the drive, other users' too: it is answered on this PC only, never over the network
    let mut pipes = vec![];
    for i in 0..INSTANCES {
        let first = if i == 0 { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let pipe = unsafe {
            CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, INSTANCES, 1 << 16, 1 << 16, 0, sa.map_or(ptr::null(), |s| s as *const _))
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(format!("cannot create pipe (error {}); is a server already running?", unsafe { GetLastError() }));
        }
        pipes.push(pipe as usize);
    }
    for pipe in pipes {
        let idx = idx.clone();
        thread::spawn(move || answer(pipe as HANDLE, drive, &idx));
    }
    Ok(())
}

/// One pipe instance: a client at a time, for ever.
fn answer(pipe: HANDLE, drive: char, idx: &Mutex<Shared>) -> ! {
    loop {
        let ok = unsafe { ConnectNamedPipe(pipe, ptr::null_mut()) };
        if ok != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED {
            // ManuallyDrop: the pipe handle is reused for the next client, so File must not close it
            let mut f = ManuallyDrop::new(unsafe { File::from_raw_handle(pipe as _) });
            let mut buf = [0u8; REQUEST_MAX];
            if let Ok(n) = f.read(&mut buf)
                && let Some(out) = reply(idx, drive, &String::from_utf8_lossy(&buf[..n]))
            {
                let _ = f.write_all(out.as_bytes());
                let _ = f.sync_all(); // FlushFileBuffers: wait until the client has read the reply
            }
        }
        unsafe { DisconnectNamedPipe(pipe) };
    }
}
/// rs --bench <term>: scan once, then time the query 5 times (separates query cost from pipe/process overhead).
fn bench(drive: char, args: &[String]) -> Result<(), String> {
    let terms = split_terms(&args.join(" "));
    if terms.is_empty() {
        return Err("usage: rs --bench <term>".into());
    }
    let idx = scan(open_volume(drive)?)?;
    for _ in 0..5 {
        let t = Instant::now();
        let (_, total) = page(&idx, drive, &terms, &[], None);
        println!("query {:?} -> {total} hits in {:?}", terms, t.elapsed());
    }
    Ok(())
}

const TASK: &str = "rs-search";

fn ps(script: &str) -> Result<String, String> {
    // elevated: powershell and its modules from Windows' own folder (PowerShell looks in the user's Documents first)
    let system32 = format!(r"{}\System32", env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
    let script = format!(r"$env:PSModulePath=$PSHOME+'\Modules'; {script}");
    let o = std::process::Command::new(format!(r"{system32}\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("cannot run powershell: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).into_owned())
    }
}

fn install_dir() -> std::path::PathBuf {
    std::path::Path::new(&env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into())).join("rs-search")
}

/// Registers and starts one boot task per drive. A drive whose task was disabled (Task Scheduler, `Disable-ScheduledTask`)
/// stays disabled and is not started: reinstalling or updating must not bring back a drive the user turned off.
fn task_script(drives: &[char], exe: &str, sid: &str) -> String {
    let list = drives.iter().map(|d| format!("'{d}'")).collect::<Vec<_>>().join(",");
    format!(
        "$off = @(Get-ScheduledTask -TaskName '{TASK}-*' -ErrorAction SilentlyContinue | Where-Object State -eq 'Disabled' | ForEach-Object TaskName); \
         Unregister-ScheduledTask -TaskName {TASK} -Confirm:$false -ErrorAction SilentlyContinue; \
         $t = New-ScheduledTaskTrigger -AtStartup; \
         $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -Priority 4 -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1); \
         foreach ($d in {list}) {{ \
           $n = \"{TASK}-$d\"; \
           $a = New-ScheduledTaskAction -Execute '{exe}' -Argument \"-d $d --serve --allow {sid}\"; \
           Register-ScheduledTask -TaskName $n -Action $a -Trigger $t -Settings $s -User SYSTEM -RunLevel Highest -Force | Out-Null; \
           if ($off -contains $n) {{ Disable-ScheduledTask -TaskName $n | Out-Null; \"off $d\" }} else {{ Start-ScheduledTask -TaskName $n }} \
         }}"
    )
}

/// Runs `rs --serve` for every fixed NTFS drive at boot, as SYSTEM, from Program Files (admin-only writable:
/// a SYSTEM task must never run a binary from a user-writable folder). The installing user gets the pipes.
fn install() -> Result<(), String> {
    // the installer passes the signed-in user's SID when UAC was answered with another administrator
    let (sid, who) = match env::var(winrust_common::reg::SID_ENV).ok().filter(|s| winrust_common::reg::valid_sid(s)) {
        Some(sid) => (sid, String::new()),
        None => {
            let who = ps("whoami /user /fo csv /nh")?;
            (who.trim().rsplit('"').nth(1).unwrap_or("").to_string(), who) // "DOM\user","S-1-5-..."
        }
    };
    if !winrust_common::reg::valid_sid(&sid) {
        return Err(format!("cannot determine your SID from: {who}"));
    }
    let drives = fixed_ntfs_drives();
    if drives.is_empty() {
        return Err("no fixed NTFS drives found".into());
    }
    let _ = ps(&format!("Get-ScheduledTask -TaskName '{TASK}*' -ErrorAction SilentlyContinue | Stop-ScheduledTask; Start-Sleep 1"));
    let dir = install_dir();
    let dst = dir.join("rs.exe");
    let me = env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e} (run as admin)", dir.display()))?;
    if me.canonicalize().ok() != dst.canonicalize().ok() {
        // beside it, then a rename: an install cut short leaves a whole exe for the SYSTEM task
        let new = dst.with_extension("new");
        std::fs::copy(&me, &new).and_then(|_| std::fs::rename(&new, &dst)).map_err(|e| format!("copy to {}: {e}", dst.display()))?;
    }
    let off: Vec<String> = ps(&task_script(&drives, &dst.display().to_string(), &sid))?.lines().filter_map(|l| l.trim().strip_prefix("off ")).map(|d| format!("{d}:")).collect();
    let names: Vec<String> = drives.iter().map(|d| format!("{d}:")).filter(|d| !off.contains(d)).collect();
    println!("installed to {} for {} and started; runs at every boot. Query with: rs <term>", dst.display(), names.join(" "));
    if !off.is_empty() {
        println!("kept disabled: {}", off.join(" "));
    }
    Ok(())
}

fn uninstall() -> Result<(), String> {
    ps(&format!("Get-ScheduledTask -TaskName '{TASK}*' -ErrorAction SilentlyContinue | ForEach-Object {{ Stop-ScheduledTask -InputObject $_; Unregister-ScheduledTask -InputObject $_ -Confirm:$false }}; Start-Sleep 1"))?;
    let _ = std::fs::remove_dir_all(install_dir());
    // the service's saved indexes live in SYSTEM's profile
    let _ = std::fs::remove_dir_all(PathBuf::from(env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join(r"System32\config\systemprofile\AppData\Local\rs-search"));
    println!("uninstalled");
    Ok(())
}

fn split_terms(s: &str) -> Vec<String> {
    s.split_whitespace().map(|t| t.to_lowercase()).collect()
}

/// The boot task has no console, so stderr would go nowhere: when run from Program Files, send it to serve-<drive>.log there
/// (admin-only writable, unlike ProgramData where a user could plant a link for SYSTEM to follow). Restarted at 1 MB.
fn serve_log(drive: char) {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};
    if !env::current_exe().is_ok_and(|e| e.starts_with(install_dir())) {
        return;
    }
    let p = install_dir().join(format!("serve-{drive}.log"));
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::remove_file(&p);
    }
    let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) else { return };
    unsafe { SetStdHandle(STD_ERROR_HANDLE, f.into_raw_handle() as _) };
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    eprintln!("[{t}] serve {drive}: start"); // unix seconds, like the launcher's install.log
}

fn main() {
    if winrust_common::extract::serve_filter() {
        return; // this process was started to read one document for a content search
    }
    let mut args: Vec<String> = env::args().skip(1).collect();
    let (mut drive, mut explicit) = ('C', None);
    if args.first().map(|a| a == "-d").unwrap_or(false) && args.len() >= 2 {
        drive = args[1].chars().next().unwrap_or('C').to_ascii_uppercase();
        explicit = Some(drive);
        args.drain(..2);
    }
    let cmd = args.first().map(String::as_str);
    if cmd == Some("--serve") {
        serve_log(drive);
    }
    if matches!(cmd, Some("--serve" | "--install" | "--uninstall" | "--bench")) {
        let allow = args.iter().position(|a| a == "--allow").and_then(|i| args.get(i + 1)).cloned();
        let r = match cmd {
            Some("--serve") => serve(drive, allow),
            Some("--install") => install(),
            Some("--bench") => bench(drive, &args[1..]),
            _ => uninstall(),
        };
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let q = args.join(" ");
    if let Some(query) = content::parse(&q) {
        // each file is printed as it is found: a first search over cold files takes a while, and the caller shows what came so far
        let (seen, out) = (std::sync::atomic::AtomicUsize::new(0), Mutex::new(io::stdout()));
        let found = |hits: &[String]| {
            let mut o = out.lock().unwrap();
            for h in hits.get(seen.swap(hits.len(), std::sync::atomic::Ordering::Relaxed)..).unwrap_or_default() {
                let _ = writeln!(o, "{h}");
            }
            let _ = o.flush();
        };
        match content::search(&query, || true, found) {
            Some(paths) => {
                let mut o = out.lock().unwrap();
                for p in paths.get(seen.load(std::sync::atomic::Ordering::Relaxed)..).unwrap_or_default() {
                    let _ = writeln!(o, "{p}");
                }
            }
            None => {
                eprintln!("searching inside files needs the running rust-search service (update it if it is old)");
                std::process::exit(1);
            }
        }
        return;
    }
    let terms = split_terms(&q);
    if terms.is_empty() {
        eprintln!("usage: rs [-d X] <term>...   |   rs [-d X] --serve");
        std::process::exit(2);
    }

    // Ask every drive's service; a missing pipe only means that drive has none (or the user excluded the whole drive).
    let rules = excludes();
    let mut answered = false;
    for d in explicit.map_or_else(drive_letters, |d| vec![d]) {
        match ask_excluding(d, &q, &rules) {
            Some(Ok(out)) => {
                answered = true;
                print!("{out}");
            }
            Some(Err(e)) => {
                eprintln!("cannot reach the {d}: service: {e}");
                std::process::exit(1);
            }
            None => {}
        }
    }
    if answered {
        return;
    }
    // No service anywhere: scan the volume(s) ourselves (needs an admin shell).
    for d in explicit.map_or_else(fixed_ntfs_drives, |d| vec![d]).into_iter().filter(|&d| !rules.iter().any(|r| r.hides_drive(d))) {
        let t = Instant::now();
        let idx = open_volume(d).and_then(scan).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });
        eprintln!("no server running; indexed {} entries on {d}: in {:?}", idx.len(), t.elapsed());
        let rules: Vec<Exclude> = rules.iter().filter(|r| r.drive.is_none_or(|x| x == d)).cloned().collect();
        print!("{}", render(&idx, d, &terms, &rules, None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first page and the number of hits.
    fn query(idx: &Index, drive: char, terms: &[String], rules: &[Exclude]) -> (Vec<String>, usize) {
        page(idx, drive, terms, rules, None)
    }

    fn sample() -> Index {
        let mut idx = Index::new();
        idx.insert(5, 0, "Users"); // parent 0 is not in the index = volume root
        idx.insert(6, 5, "Docs");
        idx.insert(7, 6, "Report Final.TXT");
        idx.insert(8, 6, "report");
        idx.insert(10, 0, "WinSxS");
        idx.insert(11, 10, "hosts");
        idx.insert(12, 6, "hosts"); // longer path than the WinSxS one, but must still win
        idx
    }

    #[test]
    fn frn_sequence_bits_are_ignored_and_delete_rename_work() {
        let mut idx = sample();
        idx.insert((3 << 48) | 13, (9 << 48) | 6, "new.txt"); // real FRNs carry a sequence number up top
        assert_eq!(full_path(&idx, 'C', 13), "C:\\Users\\Docs\\new.txt");
        idx.insert(13, 6, "renamed.txt");
        idx.remove((3 << 48) | 7);
        assert_eq!(full_path(&idx, 'C', 13), "C:\\Users\\Docs\\renamed.txt");
        assert_eq!(query(&idx, 'C', &["report".into()], &[]).1, 1); // "Report Final.TXT" is gone
        assert_eq!(idx.len(), 7);
    }

    #[test]
    fn saving_holds_no_lock_over_the_disk_and_loses_no_change() {
        let sh = Mutex::new(Shared { idx: sample(), jid: 42, usn: 100, dirty: true });
        save_with(&sh, |bytes| {
            let (_, jid, usn) = Index::read_from(bytes).unwrap();
            assert_eq!((jid, usn), (42, 100));
            let mut g = sh.try_lock().expect("queries run while the disk is written");
            g.usn += 1;
            g.dirty = true;
            Ok(())
        })
        .unwrap();
        assert!(sh.lock().unwrap().dirty);
        assert!(save_with(&sh, |_| Err(io::Error::other("disk full"))).is_err());
        assert!(sh.lock().unwrap().dirty);
        save_with(&sh, |bytes| {
            assert_eq!(Index::read_from(bytes).unwrap().2, 101);
            Ok(())
        })
        .unwrap();
        save_with(&sh, |_| panic!("a clean index was written twice")).unwrap();
    }

    fn snapshot(idx: &Index) -> Vec<u8> {
        let mut b = Vec::new();
        idx.write_to(&mut b, 42, 1000).unwrap();
        b
    }

    #[test]
    fn snapshot_roundtrips_including_garbage_and_deletes() {
        let mut idx = sample();
        idx.insert(13, 6, "old name");
        idx.insert(13, 6, "new name"); // leaves garbage in the arena
        idx.remove(7);
        let (back, jid, usn) = Index::read_from(&snapshot(&idx)).unwrap();
        assert_eq!((jid, usn, back.len(), back.garbage), (42, 1000, idx.len(), idx.garbage));
        assert_eq!(full_path(&back, 'C', 13), "C:\\Users\\Docs\\new name");
        assert_eq!(query(&back, 'C', &["report".into()], &[]).1, 1); // record 7 stays deleted
    }

    #[test]
    fn corrupt_snapshots_are_rejected_not_trusted() {
        let good = snapshot(&sample());
        assert!(Index::read_from(&good).is_some());
        assert!(Index::read_from(&good[..good.len() - 1]).is_none(), "truncated");
        assert!(Index::read_from(&[good.clone(), vec![0]].concat()).is_none(), "trailing bytes");
        let mut bad_magic = good.clone();
        bad_magic[0] ^= 0xff;
        assert!(Index::read_from(&bad_magic).is_none(), "magic");
        let mut bad_utf8 = good.clone();
        *bad_utf8.last_mut().unwrap() = 0xff; // last byte of the arena: not valid UTF-8 (read back unchecked otherwise)
        assert!(Index::read_from(&bad_utf8).is_none(), "utf-8");
        let mut bad_count = good.clone();
        bad_count[8 + 4 * 8] ^= 1; // the `live` counter no longer matches the slots
        assert!(Index::read_from(&bad_count).is_none(), "live count");
        assert!(Index::read_from(&[]).is_none());
    }

    #[test]
    fn start_menu_shortcuts_come_first() {
        let mut idx = sample();
        idx.insert(30, 0, "ProgramData");
        idx.insert(31, 30, "Start Menu");
        idx.insert(32, 31, "Programs");
        idx.insert(33, 32, "My Editor.lnk");
        idx.insert(34, 6, "editor"); // exact name match, but not an app shortcut
        idx.insert(35, 6, "My Editor.lnk"); // .lnk outside the Start Menu (e.g. Recent): second tier, after the apps
        let (p, _) = query(&idx, 'C', &["editor".into()], &[]);
        assert_eq!(p[0], "C:\\ProgramData\\Start Menu\\Programs\\My Editor.lnk");
        assert!(p[1].ends_with("My Editor.lnk") && !p[1].contains("Start Menu"), "other shortcuts come right after the apps");
        assert_eq!(p[2], "C:\\Users\\Docs\\editor");
    }

    #[test]
    fn star_dot_term_is_an_extension() {
        assert!(term_matches("Song.MP3", "*.mp3"));
        assert!(!term_matches("song.mp3.txt", "*.mp3"));
        assert!(!term_matches("a", "*.mp3"));
        assert!(term_matches("my.mp3.bak", ".mp3"));
        let mut idx = sample();
        idx.insert(50, 6, "song.mp3");
        idx.insert(51, 6, "song.mp3.txt");
        assert_eq!(query(&idx, 'C', &split_terms("*.MP3"), &[]), (vec![r"C:\Users\Docs\song.mp3".to_string()], 1));
    }

    #[test]
    fn contains_ci_handles_ascii_and_unicode() {
        assert!(contains_ci("Report Final.TXT", "final"));
        assert!(!contains_ci("abc", "abcd"));
        assert!(contains_ci("ÄPFEL.txt", "äpfel")); // non-ASCII falls back to to_lowercase
        assert!(contains_ci("anything", ""));
    }

    /// 1.6 M names as a disk holds them: a few levels of folders, mixed kinds of file, some Start Menu shortcuts.
    fn big() -> Index {
        let mut idx = Index::new();
        let mut put = |rec: u64, parent: u64, name: &str| idx.insert(rec, parent, name);
        for (i, n) in ["Users", "Alice", "src", "ProgramData", "Start Menu", "Programs", "WinSxS"].iter().enumerate() {
            put(10 + i as u64, [0, 10, 11, 0, 13, 14, 0][i], n);
        }
        const DIRS: u64 = 40_000;
        for d in 0..DIRS {
            put(100 + d, if d < 40 { [11, 12, 16, 10][d as usize % 4] } else { 100 + (d - 40) / 8 }, &format!("folder_{d}"));
        }
        for i in 0..1_600_000u64 {
            let ext = ["dat", "txt", "dll", "png", "js", "exe", "mp3", "json"][i as usize % 8];
            let parent = if i % 4000 == 5 { 15 } else { 100 + (i * 7919) % DIRS };
            let ext = if parent == 15 { "lnk" } else { ext };
            put(100 + DIRS + i, parent, &format!("Some_File_Name_{i}.{ext}"));
        }
        idx
    }

    // cargo test --release bench_typing -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_typing_over_1_6m_names() {
        let idx = big();
        for q in ["e", "s", "name", "some_file", "name_77", "name_123456", "file exe", "folder_12", "zzzz"] {
            let terms = split_terms(q);
            let mut times: Vec<_> = (0..7)
                .map(|_| {
                    let t = Instant::now();
                    std::hint::black_box(render(&idx, 'C', &terms, &[], None));
                    t.elapsed()
                })
                .collect();
            times.sort();
            let (first, hits) = query(&idx, 'C', &terms, &[]);
            let next = first.last().map(|last| {
                let t = Instant::now();
                std::hint::black_box(render(&idx, 'C', &terms, &[], Some(last)));
                t.elapsed()
            });
            eprintln!("{q:?}: {hits} hits, median {:?}, worst {:?}, the next page {next:?}", times[3], times[6]);
        }
    }

    // cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_query_over_1_5m_names() {
        let mut idx = Index::new();
        for i in 1..1_500_000u64 {
            idx.insert(i, 5, &format!("Some_File_Name_{i}.dat"));
        }
        let t = std::time::Instant::now();
        let (_, total) = query(&idx, 'C', &["name_77".into()], &[]);
        eprintln!("query over {} names: {:?}, {total} hits", idx.len(), t.elapsed());
    }

    // cargo test --release bench_exclusions -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_exclusions_over_1_5m_names_six_folders_deep() {
        let mut idx = Index::new();
        for (i, n) in ["Users", "Alice", "src", "app", "node_modules", "pkg"].iter().enumerate() {
            idx.insert(10 + i as u64, if i == 0 { 0 } else { 9 + i as u64 }, n);
        }
        for i in 100..1_500_000u64 {
            idx.insert(i, 15, &format!("Some_File_Name_{i}.dat"));
        }
        // none of them matches: the worst case, every hit is walked up to the root and kept
        let rules = parse_excludes("C:\\Temp\nbuild\n.git\nAppData\\Local\\Temp");
        for terms in [["name_77".to_string()], ["file".to_string()]] {
            let t = Instant::now();
            let (_, all) = query(&idx, 'C', &terms, &[]);
            let plain = t.elapsed();
            let t = Instant::now();
            let (_, left) = query(&idx, 'C', &terms, &rules);
            eprintln!("{terms:?}: {all} hits in {plain:?}; with 4 exclusions {left} hits in {:?}", t.elapsed());
        }
    }

    #[test]
    #[ignore]
    fn bench_snapshot_of_1_5m_names() {
        let mut idx = Index::new();
        for i in 1..1_500_000u64 {
            idx.insert(i, 5, &format!("Some_File_Name_{i}.dat"));
        }
        let (t, b) = (Instant::now(), snapshot(&idx));
        let w = t.elapsed();
        let t = Instant::now();
        assert!(Index::read_from(&b).is_some());
        eprintln!("snapshot {} MB: write {w:?}, load+validate {:?}", b.len() >> 20, t.elapsed());
    }

    #[test]
    fn compaction_keeps_live_names() {
        let mut idx = sample();
        let big = "x".repeat(1000);
        for _ in 0..9000 {
            idx.insert(20, 6, &big); // each rewrite orphans 1000 bytes -> triggers compact() past 8 MB
        }
        assert!(idx.arena.len() < 4 << 20, "arena was not compacted: {}", idx.arena.len());
        assert_eq!(idx.get(20).unwrap().1, big);
        assert_eq!(full_path(&idx, 'C', 12), "C:\\Users\\Docs\\hosts");
    }

    #[test]
    fn os_component_stores_rank_last_within_a_tie() {
        let (p, total) = query(&sample(), 'C', &["hosts".into()], &[]);
        assert_eq!(total, 2);
        assert_eq!(p, vec!["C:\\Users\\Docs\\hosts", "C:\\WinSxS\\hosts"]);
    }

    #[test]
    fn exe_files_rank_first() {
        let mut idx = sample();
        idx.insert(20, 6, "tool.txt");
        idx.insert(21, 0, "tooling.exe"); // longer name and path than tool.txt, must still be first
        let (p, _) = query(&idx, 'C', &["tool".into()], &[]);
        assert_eq!(p[0], "C:\\tooling.exe");
    }

    #[test]
    fn ranks_exact_then_prefix_and_requires_all_terms() {
        let idx = sample();
        let (p, total) = query(&idx, 'C', &["report".into()], &[]);
        assert_eq!(total, 2);
        assert_eq!(p[0], "C:\\Users\\Docs\\report");
        assert_eq!(p[1], "C:\\Users\\Docs\\Report Final.TXT");
        assert_eq!(query(&idx, 'C', &["report".into(), "txt".into()], &[]).1, 1);
        assert_eq!(query(&idx, 'C', &["nope".into()], &[]).1, 0);
    }

    /// Over a thousand folders of the same name must not push scripts and web shortcuts off the list (#1195).
    #[test]
    fn url_and_bat_files_survive_caps_and_outrank_folders() {
        let mut idx = Index::new();
        idx.insert(1, 0, "Users");
        idx.insert(2, 1, "Desktop");
        idx.insert(6000, 2, "Marvel Rivals.url");
        idx.insert(6001, 2, "Grammar Correct.bat");
        idx.insert(6002, 2, "grammar.cmd");
        for i in 0..1050u64 {
            idx.insert(10 + i, 0, &format!("d{i}"));
            idx.insert(2000 + i, 10 + i, "grammar");
            idx.insert(4000 + i, 10 + i, "Marvel Rivals");
        }
        let (p, _) = query(&idx, 'C', &["grammar".into()], &[]);
        assert_eq!(p[..2], [r"C:\Users\Desktop\grammar.cmd", r"C:\Users\Desktop\Grammar Correct.bat"]);
        let (p, _) = query(&idx, 'C', &["marvel".into(), "rivals".into()], &[]);
        assert_eq!(p[0], r"C:\Users\Desktop\Marvel Rivals.url");
    }

    /// Every page of `q`, through requests as a client sends them; `between` changes the index before each further page.
    fn pages(sh: &Mutex<Shared>, q: &str, excluded: &str, mut between: impl FnMut(&mut Index, usize)) -> Vec<Vec<String>> {
        let rules = parse_excludes(excluded);
        let rules: Vec<&Exclude> = rules.iter().collect();
        let mut req = winrust_common::search::request(q, &rules);
        let mut out = vec![];
        loop {
            let got = reply(sh, 'C', &req).unwrap_or_default();
            out.push(got.lines().filter(|l| !l.starts_with("... ")).map(String::from).collect::<Vec<_>>());
            let Some(last) = winrust_common::search::cursor(&got) else { return out };
            req = winrust_common::search::request_after(q, last, &rules).unwrap();
            between(&mut sh.lock().unwrap().idx, out.len());
        }
    }

    fn photos(n: u64) -> Mutex<Shared> {
        let mut idx = sample();
        idx.insert(40, 0, "Tmp");
        for i in 0..n {
            // many equal places: the same name length in the same folders, so pages are cut inside a run of ties
            idx.insert(1000 + i, if i % 3 == 0 { 40 } else { 6 }, &format!("photo-{i:05}.jpg"));
        }
        Mutex::new(Shared { idx, jid: 0, usn: 0, dirty: false })
    }

    #[test]
    fn pages_reach_every_match_once_and_in_order() {
        let sh = photos(3939);
        let got = pages(&sh, "photo *.jpg", "", |_, _| {});
        assert_eq!(got.len(), 40);
        assert!(got.iter().take(39).all(|p| p.len() == SHOW) && got[39].len() == 39);
        let all: std::collections::HashSet<&String> = got.iter().flatten().collect();
        assert_eq!(all.len(), 3939, "no duplicate and no gap");
        // the order is the one the whole list would have
        let terms = split_terms("photo *.jpg");
        let mut whole: Vec<(Place, Vec<&str>, u32)> = Vec::new();
        let g = sh.lock().unwrap();
        for rec in 1000..1000 + 3939 {
            whole.push((place(up(&g.idx, rec), &terms[0]), up(&g.idx, rec).collect(), rec));
        }
        whole.sort();
        let whole: Vec<String> = whole.into_iter().map(|(_, _, rec)| full_path(&g.idx, 'C', rec)).collect();
        assert_eq!(got.concat(), whole);
        drop(g);
        // exclusions are applied before the pages are counted
        let got = pages(&sh, "photo", r"C:\Tmp", |_, _| {});
        assert_eq!(got.concat().len(), 2626);
        assert!(got.concat().iter().all(|p| !p.starts_with(r"C:\Tmp")));
    }

    #[test]
    fn pages_have_no_duplicates_and_no_gaps_while_the_index_changes() {
        let sh = photos(1000);
        let mut gone = std::collections::HashSet::new();
        let got = pages(&sh, "photo", "", |idx, n| {
            // before page n+1: files deleted (the cursor's own too), new ones made, the arena compacted
            for i in (0..1000u64).filter(|i| i % 97 == n as u64) {
                idx.remove(1000 + i);
                gone.insert(format!("photo-{i:05}.jpg"));
            }
            idx.insert(5000 + n as u64, 6, &format!("photo-new{n}.jpg"));
            idx.insert(6000 + n as u64, 40, &format!("photo{n}"));
            idx.compact();
        });
        let all: Vec<&String> = got.iter().flatten().collect();
        let once: std::collections::HashSet<&&String> = all.iter().collect();
        assert_eq!(once.len(), all.len(), "no path twice");
        for i in 0..1000 {
            let name = format!("photo-{i:05}.jpg");
            assert!(gone.contains(&name) || all.iter().any(|p| p.ends_with(&name)), "{name} stayed and was skipped");
        }
        // the page after a deleted last row still goes on from there
        let sh = photos(150);
        let first = reply(&sh, 'C', "photo").unwrap();
        let last = winrust_common::search::cursor(&first).unwrap().to_string();
        let before = reply(&sh, 'C', &winrust_common::search::request_after("photo", &last, &[]).unwrap()).unwrap();
        let rec = (1000..1150).find(|&r| full_path(&sh.lock().unwrap().idx, 'C', r) == last).unwrap();
        sh.lock().unwrap().idx.remove(rec as u64);
        assert_eq!(reply(&sh, 'C', &winrust_common::search::request_after("photo", &last, &[]).unwrap()).unwrap(), before);
    }

    /// A client from before pages sends what it always sent and reads what it always read; a request for a page means nothing to
    /// a service from before pages (no name holds the `:` of `after:`).
    #[test]
    fn old_clients_and_old_services_are_not_confused() {
        let sh = photos(250);
        let got = reply(&sh, 'C', "photo").unwrap();
        assert_eq!(got.lines().count(), SHOW + 1);
        assert_eq!(got.lines().last(), Some("... 150 more"), "no new trailer");
        let req = winrust_common::search::request_after("photo", r"C:\Tmp\photo-00000.jpg", &parse_excludes("x").iter().collect::<Vec<_>>()).unwrap();
        // what a service from before pages does with it: the first line is the words, all must be in a name
        let old_terms = split_terms(req.lines().next().unwrap());
        assert_eq!(old_terms, ["after:", "photo"]);
        assert_eq!(query(&sh.lock().unwrap().idx, 'C', &old_terms, &parse_excludes(req.split_once('\n').unwrap().1)).1, 0);
        for bad in ["after: photo", "after: photo\nC:\\x", "after:", "after:\n>C:\\x"] {
            assert_eq!(reply(&sh, 'C', bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_hit_and_its_path_have_the_same_place() {
        let mut idx = Index::new();
        let dirs = ["ProgramData", "Microsoft", "Windows", "Start Menu", "Programs", "Startup", "Recent", "WinSxS", "Apps"];
        for (i, d) in dirs.iter().enumerate() {
            idx.insert(10 + i as u64, 0, d);
        }
        // parents of each kind of folder
        idx.insert(11, 10, "Microsoft");
        idx.insert(12, 11, "Windows");
        idx.insert(13, 12, "Start Menu");
        idx.insert(14, 13, "Programs");
        idx.insert(15, 14, "Startup");
        idx.insert(16, 12, "Recent");
        idx.insert(17, 0, "WinSxS");
        let names = ["x.lnk", "x.exe.lnk", "X.URL", "x.exe", "x.bat", "x.cmd", "x.txt", "Äx.lnk", "startup", "recent", "programs"];
        let mut rec = 100;
        for parent in [0, 13, 14, 15, 16, 17, 18] {
            for n in names {
                idx.insert(rec, parent, n);
                let path = full_path(&idx, 'C', rec as u32);
                let parts: Vec<&str> = path.split('\\').skip(1).collect();
                let at = place(up(&idx, rec as u32), "x");
                assert_eq!(at, place(parts.into_iter().rev(), "x"), "{path}");
                assert_eq!(at.0, winrust_common::search::path_tier(&path.to_lowercase()), "{path}");
                assert_eq!(at.3 as usize, path.len(), "{path}");
                rec += 1;
            }
        }
    }

    /// The first page reads the folders of only the hits that can make it; it must be the first `SHOW` of all of them in full.
    #[test]
    fn the_first_page_is_the_best_of_all_hits_whatever_their_names_promise() {
        let mut idx = Index::new();
        for (rec, parent, n) in [(10, 0, "Start Menu"), (11, 10, "Programs"), (12, 0, "Windows"), (13, 12, "Recent"), (14, 0, "files"), (15, 0, "WinSxS")] {
            idx.insert(rec, parent, n);
        }
        let ends = [".lnk", ".url", ".exe", ".cmd", ".txt", ""];
        for mix in [[1usize, 1, 1, 1, 1, 1], [0, 0, 1, 0, 40, 7], [40, 40, 0, 0, 1, 1], [3, 0, 200, 0, 1, 1]] {
            let mut next = 100;
            for (e, &n) in ends.iter().zip(&mix) {
                for i in 0..n * 9 {
                    let parent = [11, 13, 14, 15][i % 4];
                    let name = ["ab", "abc", "xab"][i % 3].to_string() + &"z".repeat(i % 5) + e;
                    idx.insert(next, parent, &name);
                    next += 1;
                }
            }
            let mut whole: Vec<(Place, Vec<&str>, u32)> = (100..next as u32).map(|r| (place(up(&idx, r), "ab"), up(&idx, r).collect(), r)).collect();
            whole.sort();
            let want: Vec<String> = whole.iter().take(SHOW).map(|w| full_path(&idx, 'C', w.2)).collect();
            let (got, total) = page(&idx, 'C', &["ab".into()], &[], None);
            assert_eq!(total, whole.len(), "{mix:?}");
            assert_eq!(got, want, "{mix:?}");
            drop(whole);
            (100..next).for_each(|r| idx.remove(r));
        }
    }

    #[test]
    fn content_search_lists_files_under_the_folder_by_extension() {
        let out = list_files(&sample(), 'C', "c:\\users\u{2}txt", &[]);
        assert_eq!(out, "\u{2}ok\nC:\\Users\\Docs\\Report Final.TXT");
        assert_eq!(list_files(&sample(), 'C', "C:\\WinSxS\u{2}txt", &[]), "\u{2}ok\n");
    }

    #[test]
    fn the_wait_after_a_journal_that_keeps_failing_doubles_up_to_two_minutes_and_starts_over_after_a_long_run() {
        let short = Duration::from_secs(2);
        let waits: Vec<u64> = std::iter::successors(Some(next_backoff(15, short)), |&b| Some(next_backoff(b, short))).take(5).collect();
        assert_eq!(waits, [30, 60, 120, 120, 120]);
        assert_eq!(next_backoff(120, Duration::from_secs(60)), 15, "it followed the journal for a minute: the disk is fine again");
        assert_eq!(next_backoff(120, Duration::from_secs(59)), 120);
    }

    #[test]
    fn a_client_that_says_nothing_holds_up_only_its_own_instance() {
        let name = format!(r"\\.\pipe\rs-search-test-{}", std::process::id());
        let sh = Arc::new(Mutex::new(Shared { idx: sample(), jid: 0, usn: 0, dirty: false }));
        listen(&name, None, 'C', &sh).unwrap();
        let open = || std::fs::OpenOptions::new().read(true).write(true).open(&name);
        let silent = open().expect("the first client");
        let mut other = open().expect("a second client while the first says nothing");
        other.write_all(b"report").unwrap();
        let mut reply = [0u8; 4096];
        let n = other.read(&mut reply).unwrap();
        assert!(String::from_utf8_lossy(&reply[..n]).contains(r"C:\Users\Docs\report"));
        drop(silent);
    }

    #[test]
    fn excluded_folders_are_not_hits_and_cannot_crowd_out_the_rest() {
        let mut idx = sample();
        idx.insert(40, 0, "Tmp");
        for i in 0..150u64 {
            idx.insert(100 + i, 40, &format!("r{i}.json")); // C:\Tmp\r0.json: shorter than any real hit, so it fills the rows
        }
        idx.insert(41, 6, "real.json");
        let json = [".json".to_string()];
        let (p, total) = query(&idx, 'C', &json, &[]);
        assert_eq!((total, p.len()), (151, SHOW));
        assert!(!p.iter().any(|p| p.ends_with("real.json")), "without exclusions the folder takes every row");

        let (p, total) = query(&idx, 'C', &json, &parse_excludes(r"C:\Tmp"));
        assert_eq!((total, p), (1, vec![r"C:\Users\Docs\real.json".to_string()]));
        assert_eq!(query(&idx, 'C', &["tmp".into()], &parse_excludes(r"c:\tmp")).1, 0, "the folder itself");
        assert_eq!(query(&idx, 'C', &json, &parse_excludes(r"D:\Tmp")).1, 151, "another drive's folder");
        assert_eq!(query(&idx, 'C', &json, &parse_excludes("tmp")).1, 1, "a name without a drive: anywhere");
        assert_eq!(query(&idx, 'C', &["report".into()], &parse_excludes(r"Users\Docs")).1, 0);
        assert!(excluded(&idx, 'C', 7, &parse_excludes("docs")) && !excluded(&idx, 'C', 11, &parse_excludes("docs")));
    }

    #[test]
    fn reinstall_keeps_disabled_drive_tasks_off() {
        let s = task_script(&['C', 'W'], r"C:\Program Files\rs-search\rs.exe", "S-1-5-21-1-2-3-1001");
        let (off, reg) = (s.find("$off = ").unwrap(), s.find("Register-ScheduledTask").unwrap());
        assert!(off < reg, "the disabled tasks are read before they are replaced");
        assert!(s[..reg].contains("Where-Object State -eq 'Disabled'"));
        assert!(s.contains("foreach ($d in 'C','W')"));
        assert!(s[reg..].contains("if ($off -contains $n) { Disable-ScheduledTask -TaskName $n"), "{s}");
        assert!(s.contains(r#"-Execute 'C:\Program Files\rs-search\rs.exe' -Argument "-d $d --serve --allow S-1-5-21-1-2-3-1001""#), "{s}");
    }
}
