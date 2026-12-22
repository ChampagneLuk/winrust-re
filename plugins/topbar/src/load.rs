//! topbar: the processor and memory widgets of the bar (the load capsule of `ui::bar`) and the card over them. The readings
//! are taken on the main bar's own tick, once a second, and only while a widget is on: with both off nothing is read, nothing is
//! kept and nothing asks the bar for a frame. The three heaviest programs are looked up only while the card is open or the
//! pointer rests on a segment (split out of main.rs; shares its items through `super::*`).
use super::*;
use std::collections::VecDeque;
use ui::load_card::{Data, LoadCard, Row};
use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW,
};

/// One reading a second, the last minute of them.
const MINUTE: usize = 60;
const _: () = assert!(size_of::<usize>() == 8, "the offsets of SYSTEM_PROCESS_INFORMATION below are the 64-bit ones");

/// Every program's processor time (100 ns units) and private memory (bytes), summed over its processes by image name, with one
/// of its process ids; `total` is the processors' own time at that moment.
#[derive(Default)]
pub(crate) struct Procs {
    pub total: u64,
    pub by: HashMap<String, (u64, u64, u32)>,
}

#[derive(Default)]
struct Load {
    cpu: VecDeque<u8>,
    ram: VecDeque<u8>,
    /// (idle, total) of the processors at the last reading.
    times: Option<(u64, u64)>,
    /// Physical memory in bytes: (all of it, in use).
    mem: (u64, u64),
    /// The processors' speed now, MHz (0 = unknown); read for the card only.
    mhz: u32,
    procs: Option<Procs>,
    /// The card's rows: the heaviest on the processor, the heaviest in memory.
    top: [Vec<Row>; 2],
    /// The network: bytes a second received over the last minute and sent at the last reading, the interface of the default
    /// route with its byte counters at the last reading, and whether there is a route at all.
    dn: VecDeque<u64>,
    up: u64,
    octets: Option<(u32, u64, u64)>,
    online: bool,
    /// The graphics adapter: the minute of its load, its video memory (all of it, in use), the open PDH query (only while the
    /// widget is on) and the seconds to wait before looking for the counters again after they were not there.
    gpu: VecDeque<u8>,
    vram: (u64, u64),
    gpu_q: Option<GpuQuery>,
    gpu_wait: u8,
}

/// The PDH query of the graphics adapter: the engines' utilization and the adapters' dedicated memory (`mem` is null where
/// Windows has no such counter), the adapter it reads (`luid`, as the counters' instance names write it, lower case; empty: all
/// of them) and that adapter's video memory. Closed when dropped.
struct GpuQuery {
    q: PDH_HQUERY,
    eng: PDH_HCOUNTER,
    mem: PDH_HCOUNTER,
    luid: String,
    total: u64,
}

impl Drop for GpuQuery {
    fn drop(&mut self) {
        // SAFETY: `q` came from PdhOpenQueryW and is closed only here; its counters go with it.
        unsafe { PdhCloseQuery(self.q) };
    }
}

impl GpuQuery {
    /// Opens the query and takes its first sample (the load is a rate: the next sample is the first that says anything).
    /// `None` where Windows has no GPU counters.
    unsafe fn open() -> Option<Self> {
        let mut q = std::ptr::null_mut();
        if PdhOpenQueryW(null(), 0, &mut q) != 0 {
            return None;
        }
        let (luid, total) = main_adapter().unwrap_or_default();
        let mut me = Self { q, eng: std::ptr::null_mut(), mem: std::ptr::null_mut(), luid, total };
        if PdhAddEnglishCounterW(q, wide(r"\GPU Engine(*)\Utilization Percentage").as_ptr(), 0, &mut me.eng) != 0 {
            return None;
        }
        PdhAddEnglishCounterW(q, wide(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(), 0, &mut me.mem);
        PdhCollectQueryData(q);
        Some(me)
    }

    /// The load now (percent) and the video memory in use (bytes); (0, 0) where the counters do not answer.
    unsafe fn read(&self) -> (u8, u64) {
        if PdhCollectQueryData(self.q) != 0 {
            return (0, 0);
        }
        let luid = (!self.luid.is_empty()).then_some(self.luid.as_str());
        fn refs(v: &[(String, f64)]) -> impl Iterator<Item = (&str, f64)> {
            v.iter().map(|(n, x)| (n.as_str(), *x))
        }
        let load = pdh_array(self.eng);
        let used = if self.mem.is_null() { Vec::new() } else { pdh_array(self.mem) };
        (gpu_percent(refs(&load), luid), gpu_vram(refs(&used), luid))
    }
}

/// The adapter with the most video memory of its own (the software one left out): its LUID as the counters write it
/// (`0x00000000_0x0000c3a1`) and that memory in bytes.
unsafe fn main_adapter() -> Option<(String, u64)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
    let d = (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok()).filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?;
    Some((format!("0x{:08x}_0x{:08x}", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart), d.DedicatedVideoMemory as u64))
}

/// Every instance of a wildcard counter as (instance name, value).
unsafe fn pdh_array(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let (mut bytes, mut n) = (0u32, 0u32);
    // processes come and go between the two calls: a few tries for the size to hold
    for _ in 0..3 {
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, std::ptr::null_mut()) != PDH_MORE_DATA {
            return Vec::new();
        }
        let mut buf = vec![0u64; (bytes as usize).div_ceil(8)]; // aligned for the items
        match PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, buf.as_mut_ptr().cast()) {
            0 => {
                let items = std::slice::from_raw_parts(buf.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), n as usize);
                return items
                    .iter()
                    .filter(|i| i.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA || i.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA)
                    .map(|i| {
                        let len = (0..).take_while(|&k| *i.szName.add(k) != 0).count();
                        (String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, len)), i.FmtValue.Anonymous.doubleValue)
                    })
                    .collect();
            }
            PDH_MORE_DATA => {}
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// The adapter an instance name belongs to, lower case: `0x00000000_0x0000c3a1` of
/// `pid_1234_luid_0x00000000_0x0000C3A1_phys_0_eng_0_engtype_3D` (and of the memory's `luid_0x00000000_0x0000C3A1_phys_0`).
fn instance_luid(name: &str) -> Option<String> {
    Some(name.split_once("luid_")?.1.split("_phys").next()?.to_ascii_lowercase())
}

/// How busy the graphics adapter is, percent, from the engine counter's (instance name, value) pairs, one a process and engine:
/// Task Manager's way, the processes' values of an engine type added up and the busiest type of the adapter taken (3D mostly).
/// With `luid` only that adapter's engines count; without, every adapter's own busiest type is looked at.
pub(crate) fn gpu_percent<'a>(items: impl IntoIterator<Item = (&'a str, f64)>, luid: Option<&str>) -> u8 {
    let mut sums: HashMap<(String, String), f64> = HashMap::new();
    for (name, v) in items {
        let (Some(adapter), Some((_, kind))) = (instance_luid(name), name.rsplit_once("engtype_")) else { continue };
        if luid.is_some_and(|l| !l.eq_ignore_ascii_case(&adapter)) {
            continue;
        }
        *sums.entry((adapter, kind.to_ascii_lowercase())).or_default() += v.max(0.0);
    }
    sums.values().fold(0.0, |a: f64, &b| a.max(b)).round().clamp(0.0, 100.0) as u8
}

/// The video memory in use, bytes: the adapter counter's values added up (of the adapter `luid` only, when it is given).
pub(crate) fn gpu_vram<'a>(items: impl IntoIterator<Item = (&'a str, f64)>, luid: Option<&str>) -> u64 {
    items.into_iter().filter(|(n, _)| luid.is_none_or(|l| instance_luid(n).is_some_and(|a| a.eq_ignore_ascii_case(l)))).map(|(_, v)| v.max(0.0)).sum::<f64>() as u64
}

/// One more second of a minute.
fn push(h: &mut VecDeque<u8>, v: u8) {
    if h.len() == MINUTE {
        h.pop_front();
    }
    h.push_back(v);
}

/// The interface that carries the default route, and the bytes it has received and sent; `None` without a route.
fn net_now() -> Option<(u32, u64, u64)> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry2, MIB_IF_ROW2};
    let mut idx = 0u32;
    // SAFETY: plain out-parameters.
    unsafe {
        if GetBestInterface(0, &mut idx) != 0 {
            return None;
        }
        let mut row: MIB_IF_ROW2 = zeroed();
        row.InterfaceIndex = idx;
        (GetIfEntry2(&mut row) == 0).then_some((idx, row.InOctets, row.OutOctets))
    }
}

/// A speed in no more than four characters (`.nsp`): `0`, `512B`, `34K`, `1.2M`, `999M`, `1.1G`.
pub(crate) fn speed(bps: u64) -> String {
    let m = bps as f64 / f64::from(1u32 << 20);
    match bps {
        0 => "0".into(),
        1..1024 => format!("{bps}B"),
        _ if bps < 1000 * 1024 => format!("{}K", bps / 1024),
        _ if m < 9.95 => format!("{}M", dec(m, 1)),
        _ if m < 999.5 => format!("{m:.0}M"),
        _ => format!("{}G", dec(m / 1024.0, 1)),
    }
}

thread_local! {
    static LOAD: RefCell<Load> = RefCell::new(Load::default());
}

/// How busy the processors were between two readings of their (idle, total) time, percent.
pub(crate) fn busy_percent(prev: (u64, u64), cur: (u64, u64)) -> u8 {
    let (idle, total) = (cur.0.saturating_sub(prev.0), cur.1.saturating_sub(prev.1));
    if total == 0 {
        return 0;
    }
    (100.0 * total.saturating_sub(idle) as f64 / total as f64).round().clamp(0.0, 100.0) as u8
}

/// The last minute (`hist`: a reading a second, the oldest first; shorter while the minute has only begun, and then it fills
/// from the right) as `N` bars, each 0..1 of the chart's height and never under `floor`. The processor's chart is scaled to what
/// it shows, so that a quiet minute is not a flat line: its top is 115 % of the highest bar, never under 40 %; the memory's is
/// 100 %.
pub(crate) fn bars<const N: usize>(hist: &VecDeque<u8>, cpu: bool, floor: f32) -> [f32; N] {
    let pad = MINUTE.saturating_sub(hist.len());
    let mut means = [0f32; N];
    for (b, m) in means.iter_mut().enumerate() {
        let (sum, n) = (b * MINUTE / N..(b + 1) * MINUTE / N).filter_map(|slot| hist.get(slot.checked_sub(pad)?)).fold((0f32, 0f32), |(s, n), v| (s + f32::from(*v), n + 1.0));
        *m = if n > 0.0 { sum / n } else { 0.0 };
    }
    let top = if cpu { (means.iter().copied().fold(0.0, f32::max) * 1.15).clamp(40.0, 100.0) } else { 100.0 };
    means.map(|m| (m / top).min(1.0).max(floor))
}

/// The three heaviest programs on the processor between two snapshots (percent of all the processors' time, the busiest
/// first; the ones that did nothing are left out), and the three with the most memory in the later one (bytes).
pub(crate) fn heaviest(prev: Option<&Procs>, cur: &Procs) -> (Vec<(String, u32, f32)>, Vec<(String, u32, u64)>) {
    let mut cpu: Vec<(String, u32, f32)> = prev
        .filter(|p| cur.total > p.total)
        .map(|p| {
            let span = (cur.total - p.total) as f32;
            cur.by.iter().filter_map(|(name, &(t, _, pid))| Some((name.clone(), pid, 100.0 * t.saturating_sub(p.by.get(name)?.0) as f32 / span))).filter(|x| x.2 > 0.0).collect()
        })
        .unwrap_or_default();
    cpu.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    cpu.truncate(3);
    let mut mem: Vec<(String, u32, u64)> = cur.by.iter().map(|(name, &(_, m, pid))| (name.clone(), pid, m)).collect();
    mem.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    mem.truncate(3);
    (cpu, mem)
}

/// A number with `digits` after the point, written the way the language writes it (a comma in Russian and Portuguese).
fn dec(v: f64, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', t!(",", ".", ja: ".", pt: ",", zh: "."))
}

/// Memory as the card's rows write it: gigabytes with one digit, megabytes under a tenth of one.
fn mem_text(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    if gb < 0.1 {
        format!("{} {}", bytes >> 20, t!("МБ", "MB"))
    } else {
        format!("{} {}", dec(gb, 1), t!("ГБ", "GB"))
    }
}

/// The card's rows from what `heaviest` found: `name` turns an image name and a process id into what the row calls it; `load` is
/// the processors' load now (a row's bar is its share of it; the memory's bars are shares of the heaviest row).
fn rows(top: (Vec<(String, u32, f32)>, Vec<(String, u32, u64)>), load: f32, name: impl Fn(&str, u32) -> String) -> [Vec<Row>; 2] {
    let most = top.1.first().map_or(1, |m| m.2.max(1));
    [
        top.0.iter().map(|(n, pid, pct)| Row { name: name(n, *pid), share: if load > 0.0 { (pct / load).min(1.0) } else { 0.0 }, value: format!("{}%", dec(f64::from(pct.max(0.1)), 1)) }).collect(),
        top.1.iter().map(|(n, pid, bytes)| Row { name: name(n, *pid), share: *bytes as f32 / most as f32, value: mem_text(*bytes) }).collect(),
    ]
}

/// The processors' (idle, total) time since the system started, 100 ns units.
unsafe fn sys_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user): (FILETIME, FILETIME, FILETIME) = zeroed();
    windows_sys::Win32::System::Threading::GetSystemTimes(&mut idle, &mut kernel, &mut user);
    let v = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    (v(idle), v(kernel) + v(user)) // the kernel's time includes the idle time
}

/// Physical memory in bytes: (all of it, in use).
unsafe fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = zeroed();
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    GlobalMemoryStatusEx(&mut m);
    (m.ullTotalPhys, m.ullTotalPhys.saturating_sub(m.ullAvailPhys))
}

/// The processors' speed now, MHz, averaged over them (0 when Windows does not say).
unsafe fn mhz_now() -> u32 {
    #[link(name = "powrprof")]
    unsafe extern "system" {
        fn CallNtPowerInformation(level: i32, input: *const u8, in_len: u32, output: *mut u8, out_len: u32) -> i32;
    }
    // PROCESSOR_POWER_INFORMATION for every logical processor: Number, MaxMhz, CurrentMhz, MhzLimit, two idle states (u32 each)
    let mut buf = vec![0u8; 24 * 1024];
    if CallNtPowerInformation(11, null(), 0, buf.as_mut_ptr(), buf.len() as u32) != 0 {
        return 0;
    }
    let cur: Vec<u32> = buf.as_chunks::<24>().0.iter().take_while(|c| c[4..8] != [0; 4]).map(|c| u32::from_le_bytes([c[8], c[9], c[10], c[11]])).collect();
    if cur.is_empty() { 0 } else { (cur.iter().map(|&v| u64::from(v)).sum::<u64>() / cur.len() as u64) as u32 }
}

/// Every process in one call, without opening any of them (`NtQuerySystemInformation(SystemProcessInformation)`): what the card's
/// three rows are worked out from. `None` when Windows refuses.
unsafe fn procs_now() -> Option<Procs> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: u32, info: *mut std::ffi::c_void, len: u32, ret: *mut u32) -> i32;
    }
    let mut buf = vec![0u64; 1 << 16]; // 512 KB to begin with, aligned for the entries
    loop {
        let mut need = 0u32;
        let st = NtQuerySystemInformation(5, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need);
        if st == 0 {
            break;
        }
        // STATUS_INFO_LENGTH_MISMATCH: the list grew; anything else, or a list beyond 32 MB, is a refusal
        if st as u32 != 0xC000_0004 || buf.len() >= 1 << 22 {
            return None;
        }
        buf.resize((need as usize / 8 + 1).max(buf.len()) * 2, 0);
    }
    let (base, bytes) = (buf.as_ptr() as *const u8, buf.len() * 8);
    let mut by: HashMap<String, (u64, u64, u32)> = HashMap::new();
    let mut off = 0usize;
    // SYSTEM_PROCESS_INFORMATION: NextEntryOffset@0, WorkingSetPrivateSize@8, UserTime@40, KernelTime@48, ImageName@56 (its
    // length in bytes, then the pointer @64, into this same buffer), UniqueProcessId@80
    while off + 88 <= bytes {
        let p = base.add(off);
        let q = |o: usize| std::ptr::read_unaligned(p.add(o) as *const u64);
        let (pid, len, name) = (q(80) as u32, usize::from(std::ptr::read_unaligned(p.add(56) as *const u16)), q(64) as usize);
        if pid != 0 {
            // the idle process is left out: it is not a program
            let inside = name >= base as usize && name + len <= base as usize + bytes;
            let name = if len == 0 || !inside { "System".to_string() } else { String::from_utf16_lossy(std::slice::from_raw_parts(name as *const u16, len / 2)) };
            let e = by.entry(name).or_insert((0, 0, pid));
            e.0 += q(40) + q(48);
            e.1 += q(8);
        }
        let next = std::ptr::read_unaligned(p as *const u32) as usize;
        if next == 0 {
            break;
        }
        off += next;
    }
    Some(Procs { total: sys_times().1, by })
}

/// What a row calls a program: its file's description (`Microsoft Edge`), or the image name without `.exe` where the file cannot
/// be read (the system's own processes).
unsafe fn nice_name(image: &str, pid: u32) -> String {
    match appid::exe_of_pid(pid) {
        Some(path) => notify::app_name(&path),
        None => image.strip_suffix(".exe").unwrap_or(image).to_string(),
    }
}

/// The card is on the screen, or the pointer rests on a segment and it is about to be.
unsafe fn watched() -> bool {
    let is_seg = |k: i32| matches!(k, MON_CPU | MON_RAM | MON_GPU | MON_NET);
    (ui::panel::is_open(ui::panel::Id::Preview) && is_seg(hover_btn())) || bars::main_bar().is_some_and(|b| is_seg(b.hot.get()))
}

/// Takes a snapshot of the processes and works the card's rows out against the one before.
unsafe fn look_at_processes() {
    let cur = procs_now();
    let mhz = mhz_now();
    let (prev, load) = LOAD.with_borrow_mut(|l| (l.procs.take(), l.cpu.back().copied().map_or(0.0, f32::from)));
    let top = cur.as_ref().map(|c| rows(heaviest(prev.as_ref(), c), load, |n, pid| nice_name(n, pid)));
    LOAD.with_borrow_mut(|l| {
        // the first look has nothing to compare the processors' time with: the rows it had stay until the next one
        if let Some([cpu, mem]) = top {
            if prev.is_some() {
                l.top[0] = cpu;
            }
            l.top[1] = mem;
        }
        (l.procs, l.mhz) = (cur, mhz);
    });
}

/// The main bar's tick, once a second. With the widgets off and nothing for the island to show it reads nothing and forgets what
/// it had.
pub(crate) unsafe fn tick() {
    let (gpu_on, net_on) = (i18n::style::GPU_WIDGET.get(), i18n::style::NET_WIDGET.get());
    let widgets = i18n::style::CPU_WIDGET.get() || i18n::style::RAM_WIDGET.get() || net_on || gpu_on;
    let isl = i18n::style::ISLAND.get() && i18n::style::ISLAND_PC.get() && island::seen();
    if !widgets && !isl {
        LOAD.with_borrow_mut(|l| {
            if l.times.is_some() {
                *l = Load::default();
            }
        });
        return;
    }
    sample(net_on || isl, gpu_on);
    if !widgets {
        return; // the island asks for its own frame
    }
    if watched() {
        look_at_processes();
        ui::panel::refresh();
    } else {
        LOAD.with_borrow_mut(|l| l.procs = None);
    }
    // a bar that is slid away (a game is on the screen) is not drawn for a new reading: it shows the current one when it is back
    if let Some(b) = bars::main_bar().filter(|b| b.visible()) {
        InvalidateRect(b.hwnd, null(), 0);
    }
}

/// One reading of everything that is asked for.
unsafe fn sample(net_on: bool, gpu_on: bool) {
    let (times, mem) = (sys_times(), memory());
    let net = net_on.then(net_now);
    LOAD.with_borrow_mut(|l| {
        if !gpu_on {
            // off: the query is closed (dropped) and nothing of the adapter is kept
            (l.gpu_q, l.gpu_wait, l.vram) = (None, 0, (0, 0));
            l.gpu.clear();
        } else if let Some(q) = &l.gpu_q {
            let (pct, used) = q.read();
            push(&mut l.gpu, pct);
            l.vram = (q.total, used);
        } else if l.gpu_wait > 0 {
            l.gpu_wait -= 1;
        } else if let Some(q) = GpuQuery::open() {
            l.gpu_q = Some(q); // its first sample is taken; the next second has the first reading
        } else {
            l.gpu_wait = 30; // no counters: looked for again in half a minute
        }
        if let Some(prev) = l.times.replace(times) {
            push(&mut l.cpu, busy_percent(prev, times));
        }
        push(&mut l.ram, if mem.0 == 0 { 0 } else { (100.0 * mem.1 as f64 / mem.0 as f64).round() as u8 });
        l.mem = mem;
        if let Some(cur) = net {
            // a new interface (the cable came in) starts its counting over
            let last = std::mem::replace(&mut l.octets, cur);
            let (dn, up) = match (last, cur) {
                (Some(p), Some(c)) if p.0 == c.0 => (c.1.saturating_sub(p.1), c.2.saturating_sub(p.2)),
                _ => (0, 0),
            };
            if l.dn.len() == MINUTE {
                l.dn.pop_front();
            }
            l.dn.push_back(dn);
            (l.up, l.online) = (up, cur.is_some());
        } else {
            // not asked for: counting from a reading of long ago would make one second of everything since
            l.octets = None;
            l.dn.clear();
        }
    });
}

/// What the island shows: the processor, the memory, the download and the upload; a dash for what has no reading yet (a load and a
/// speed take two) or no connection. `read`: the first reading is taken here, so that the memory is there at once.
pub(crate) fn readings(read: bool) -> [String; 4] {
    if read && LOAD.with_borrow(|l| l.times.is_none()) {
        // SAFETY: plain queries into locals.
        unsafe { sample(true, false) };
    }
    LOAD.with_borrow(|l| {
        let pct = |h: &VecDeque<u8>| h.back().map_or("–".to_string(), |v| format!("{v}%"));
        let net = |v: u64| if l.online && l.dn.len() > 1 { speed(v) } else { "–".into() };
        [pct(&l.cpu), pct(&l.ram), net(l.dn.back().copied().unwrap_or(0)), net(l.up)]
    })
}

/// The pointer came to rest on a segment: the processes are looked at now, so that the card, .35 s later, has something to
/// compare with.
pub(crate) unsafe fn hovered() {
    if LOAD.with_borrow(|l| l.procs.is_none()) {
        look_at_processes();
    }
}

/// The segments of the capsule for the widgets that are on (`cpu`, `ram`, `gpu`, `net`).
pub(crate) fn segs(cpu: bool, ram: bool, gpu: bool, net: bool) -> Vec<barui::MonSeg> {
    LOAD.with_borrow(|l| {
        let mut segs: Vec<_> = [(cpu, MON_CPU, &l.cpu), (ram, MON_RAM, &l.ram), (gpu, MON_GPU, &l.gpu)]
            .into_iter()
            .filter(|s| s.0)
            .map(|(_, key, h)| barui::MonSeg { key, pct: h.back().copied().map_or(0, i32::from), bars: bars(h, key != MON_RAM, 2.4 / 18.0), net: None })
            .collect();
        if net {
            let text = |v: u64| if l.online { speed(v) } else { "—".into() };
            segs.push(barui::MonSeg { key: MON_NET, pct: 0, bars: [0.0; 12], net: Some((text(l.dn.back().copied().unwrap_or(0)), text(l.up))) });
        }
        segs
    })
}

/// What the network's card shows now: the download in large type, the upload beside it, the minute of downloads.
pub(crate) fn net_card(_: bool) -> Data {
    LOAD.with_borrow(|l| {
        let (dn, up) = (l.dn.back().copied().unwrap_or(0), l.up);
        let status = if !l.online {
            t!("Нет подключения", "Offline", ja: "オフライン", pt: "Sem conexão", zh: "离线").to_string()
        } else if matches!(status::net(), status::Link::Cable) {
            "Ethernet".to_string()
        } else {
            "Wi-Fi".to_string()
        };
        let (big, unit) = match (l.online, dn >= 1000 * 1024) {
            (false, _) => ("—".to_string(), String::new()),
            (true, false) => ((dn / 1024).to_string(), t!("КБ/с загрузка", "KB/s down", ja: "KB/s 下り", pt: "KB/s download", zh: "KB/s 下载").to_string()),
            (true, true) => (dec(dn as f64 / f64::from(1u32 << 20), 1), t!("МБ/с загрузка", "MB/s down", ja: "MB/s 下り", pt: "MB/s download", zh: "MB/s 下载").to_string()),
        };
        let sub = if l.online { format!("{}{}", up / 1024, t!(" КБ/с отдача", " KB/s up", ja: " KB/s 上り", pt: " KB/s upload", zh: " KB/s 上传")) } else { String::new() };
        // the minute scaled to its busiest second, a flat line without a connection
        let top = l.dn.iter().copied().max().unwrap_or(0).max(1) as f64;
        let pct: VecDeque<u8> = l.dn.iter().map(|&v| if l.online { (100.0 * v as f64 / top).round() as u8 } else { 0 }).collect();
        Data { cpu: false, gpu: false, net: Some(status), pct: 0, big, unit, sub, hist: bars(&pct, false, 0.06), rows: Vec::new() }
    })
}

/// Opens Windows' network settings (a click on the network's segment or its card).
pub(crate) unsafe fn open_net() {
    open(&wide("ms-settings:network"));
}

/// The mockup's network for the pictures: a minute of downloads that ends at 1.2 MB/s and 34 KB/s up, or no connection.
pub(crate) fn demo_net(online: bool) {
    LOAD.with_borrow_mut(|l| {
        l.dn = (0..MINUTE).map(|i| ((380.0 + 420.0 * ((i as f32 * 0.4).sin() + 1.0)) * 1024.0) as u64).collect();
        *l.dn.back_mut().expect("a minute") = 1229 * 1024;
        (l.up, l.online) = (34 * 1024, online);
    });
}

/// What the card shows now.
pub(crate) fn card(cpu: bool) -> Data {
    LOAD.with_borrow(|l| {
        let h = if cpu { &l.cpu } else { &l.ram };
        let pct = h.back().copied().map_or(0, i32::from);
        let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
        let (big, unit, sub) = if cpu {
            let speed = if l.mhz > 0 { format!("{} {}", dec(f64::from(l.mhz) / 1000.0, 2), t!("ГГц", "GHz")) } else { String::new() };
            (pct.to_string(), "%".to_string(), speed)
        } else {
            let all = gb(l.mem.0).round() as u64;
            (dec(gb(l.mem.1), 1), tf!("из {all} ГБ", "of {all} GB", ja: "/ {all} GB", pt: "de {all} GB", zh: "/ {all} GB"), format!("{pct}%"))
        };
        Data { cpu, gpu: false, net: None, pct, big, unit, sub, hist: bars(h, cpu, 0.06), rows: l.top[usize::from(!cpu)].clone() }
    })
}

/// What the graphics adapter's card shows now: the load in large type and the video memory in use beside it; no rows (the
/// counters name no programs).
pub(crate) fn gpu_card(_: bool) -> Data {
    LOAD.with_borrow(|l| {
        let pct = l.gpu.back().copied().map_or(0, i32::from);
        let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
        let sub = match l.vram {
            (0, 0) => String::new(),
            (0, used) => mem_text(used),
            (total, used) => {
                let all = if total >= 1 << 30 { dec(gb(total), 0) } else { dec(gb(total), 1) };
                format!("{} {}", dec(gb(used), 1), tf!("из {all} ГБ", "of {all} GB", ja: "/ {all} GB", pt: "de {all} GB", zh: "/ {all} GB"))
            }
        };
        Data { cpu: false, gpu: true, net: None, pct, big: pct.to_string(), unit: "%".into(), sub, hist: bars(&l.gpu, true, 0.06), rows: Vec::new() }
    })
}

/// Shows the card over segment `key` of the bar being served.
pub(crate) unsafe fn card_open(key: i32) {
    let Some(a) = anchor(key) else { return };
    let gap = barui::mon_tip_gap(&shape(), i18n::style::bar_size());
    if key == MON_NET {
        hover_panel(key, Box::new(LoadCard::new(false, net_card, a.side, gap, || unsafe { open_net() })), a);
        return;
    }
    let (read, cpu): (fn(bool) -> Data, bool) = if key == MON_GPU { (gpu_card, false) } else { look_at_processes(); (card, key == MON_CPU) };
    let gap = barui::mon_tip_gap(&shape(), i18n::style::bar_size());
    hover_panel(key, Box::new(LoadCard::new(cpu, read, a.side, gap, || unsafe { open_perf() })), a);
}

/// Opens the task manager on its Performance page. With rtaskmgr-win32 installed `taskmgr.exe` is ours, and `/performance` is
/// that page. Windows' own cannot be started this way (it wants the rights the shell gives it): it is opened as the bar's menu
/// opens it, on the page it was left on.
pub(crate) unsafe fn open_perf() {
    let exe = winrust_common::system::tool_path("taskmgr");
    if winrust_common::proc::spawn_as_user(&exe, &["/performance".to_string()]).is_err() {
        open(&wide(&exe.to_string_lossy()));
    }
}

/// The mockup's made-up machine for the pictures (`--render`): a minute that ends at `cpu` and `ram` percent, 16 GB of memory
/// and the design's three programs, and an 8 GB graphics card at `gpu` percent. Nothing of this computer is read.
pub(crate) fn demo(cpu: u8, ram: u8, gpu: u8) {
    // the mockup's `seed`; under high load the minute climbs to where it ends
    let wave = |base: f32, amp: f32, k: f32, end: u8| -> VecDeque<u8> {
        (0..MINUTE)
            .map(|i| {
                let x = i as f32;
                let v = base + amp * (x * k).sin() + amp * 0.6 * (x * k * 2.7 + 1.0).sin();
                let climb = if i32::from(end) >= barui::MON_HOT { f32::from(end) - (MINUTE - 1 - i) as f32 * 0.5 } else { 0.0 };
                if i + 1 == MINUTE { end } else { v.max(climb).round().clamp(0.0, 100.0) as u8 }
            })
            .collect()
    };
    let gb = 1u64 << 30;
    let top = (
        [("rustc", 0.58), ("Microsoft Edge", 0.24), ("Desktop Window Manager", 0.1)].map(|(n, share)| (n.to_string(), 0, f32::from(cpu) * share)).to_vec(),
        [("Microsoft Edge", 1.9), ("rustc", 1.2), ("Telegram", 0.6)].map(|(n, g)| (n.to_string(), 0, (g * gb as f64) as u64)).to_vec(),
    );
    LOAD.set(Load {
        cpu: wave(14.0, 7.0, 0.55, cpu),
        ram: wave(48.0, 2.0, 0.3, ram),
        times: None,
        mem: (16 * gb, 16 * gb * u64::from(ram) / 100),
        gpu: wave(22.0, 10.0, 0.4, gpu),
        vram: (8 * gb, 8 * gb * u64::from(gpu) / 100),
        mhz: 2100 + 23 * u32::from(cpu),
        procs: None,
        top: rows(top, f32::from(cpu), |n, _| n.to_string()),
        ..Load::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_island_has_dashes_until_there_are_two_readings_and_without_a_connection() {
        LOAD.set(Load { ram: [40].into(), dn: [0].into(), online: true, ..Load::default() });
        assert_eq!(readings(false), ["–", "40%", "–", "–"]);
        LOAD.set(Load { cpu: [12].into(), ram: [40, 41].into(), dn: [0, 2048].into(), up: 15 * 1024, online: true, ..Load::default() });
        assert_eq!(readings(false), ["12%", "41%", "2K", "15K"]);
        LOAD.with_borrow_mut(|l| l.online = false);
        assert_eq!(readings(false), ["12%", "41%", "–", "–"]);
        LOAD.set(Load::default());
    }

    #[test]
    fn a_speed_takes_four_characters_at_most() {
        let k = 1024;
        assert_eq!([0, 512, 34 * k, 1229 * k, 999 * k * k, 1150 * k * k].map(|v| speed(v).replace(',', ".")), ["0", "512B", "34K", "1.2M", "999M", "1.1G"]);
        assert_eq!(speed(1000 * k).replace(',', "."), "1.0M", "1000K would be five");
    }

    #[test]
    fn the_load_is_the_share_of_the_time_the_processors_were_not_idle() {
        assert_eq!(busy_percent((100, 1000), (850, 2000)), 25);
        assert_eq!(busy_percent((0, 0), (0, 800)), 100);
        assert_eq!(busy_percent((0, 0), (800, 800)), 0);
        assert_eq!(busy_percent((5, 5), (5, 5)), 0, "no time has passed");
        assert_eq!(busy_percent((900, 1000), (100, 2000)), 100, "a counter that went back is not a negative load");
    }

    #[test]
    fn a_minute_becomes_bars_and_a_minute_that_has_only_begun_fills_from_the_right() {
        // twelve bars of five seconds each: the memory's chart is of 100 %
        let ramp: VecDeque<u8> = (0..60).map(|i| (i / 5 * 5) as u8).collect();
        let b: [f32; 12] = bars(&ramp, false, 0.0);
        assert!(b.iter().enumerate().all(|(i, v)| (v - i as f32 * 0.05).abs() < 1e-5), "{b:?}");
        // ten seconds of 50 %: the last two bars, the rest stand at the floor
        let short: VecDeque<u8> = std::iter::repeat_n(50, 10).collect();
        let b: [f32; 12] = bars(&short, false, 0.1);
        assert_eq!(b[..10], [0.1; 10]);
        assert_eq!(b[10..], [0.5; 2]);
        // twenty-four bars of the same minute: the last four
        let b: [f32; 24] = bars(&short, false, 0.0);
        assert_eq!((b[19], b[20], b[23]), (0.0, 0.5, 0.5));
        assert_eq!(bars::<12>(&VecDeque::new(), true, 0.06), [0.06; 12], "nothing read yet");
    }

    #[test]
    fn the_processors_chart_is_scaled_to_what_it_shows_and_the_memorys_is_not() {
        let quiet: VecDeque<u8> = std::iter::repeat_n(10, 60).collect();
        assert_eq!(bars::<12>(&quiet, true, 0.0), [0.25; 12], "a quiet minute: the top is 40 %");
        assert_eq!(bars::<12>(&quiet, false, 0.0), [0.1; 12]);
        let busy: VecDeque<u8> = std::iter::repeat_n(60, 60).collect();
        assert!((bars::<12>(&busy, true, 0.0)[0] - 1.0 / 1.15).abs() < 1e-5, "the top is 115 % of the highest bar");
        let full: VecDeque<u8> = std::iter::repeat_n(95, 60).collect();
        assert_eq!(bars::<12>(&full, true, 0.0), [0.95; 12], "and never over 100 %");
    }

    #[test]
    fn the_adapters_load_is_its_busiest_engine_type_summed_over_the_processes() {
        let e = |pid: u32, luid: &str, eng: u32, kind: &str| format!("pid_{pid}_luid_0x00000000_{luid}_phys_0_eng_{eng}_engtype_{kind}");
        let (a, b) = ("0x0000C3A1", "0x0000D4B2");
        let rows = [
            (e(10, a, 0, "3D"), 30.0),
            (e(11, a, 0, "3D"), 25.0),
            (e(11, a, 1, "VideoDecode"), 12.0),
            (e(12, a, 2, "Copy"), 0.0),
            (e(13, b, 0, "3D"), 90.0),
            ("garbage".to_string(), 99.0),
            (e(14, a, 0, "3D"), f64::NAN),
        ];
        let pairs = || rows.iter().map(|(n, v)| (n.as_str(), *v));
        assert_eq!(gpu_percent(pairs(), Some("0x00000000_0x0000c3a1")), 55, "3D of the adapter: 30 + 25, not the decoder's 12, nor the other card's 90");
        assert_eq!(gpu_percent(pairs(), Some("0x00000000_0x0000D4B2")), 90, "the case of the LUID does not matter");
        assert_eq!(gpu_percent(pairs(), None), 90, "without an adapter, the busiest of any");
        assert_eq!(gpu_percent([(e(1, a, 0, "3D").as_str(), 70.0), (e(2, a, 0, "3D").as_str(), 60.0)], None), 100, "never over 100");
        assert_eq!(gpu_percent([(e(1, a, 0, "Compute_0").as_str(), 41.6)], None), 42);
        assert_eq!(gpu_percent([], None), 0);
        let mem = [("luid_0x00000000_0x0000C3A1_phys_0", 3.0e9), ("luid_0x00000000_0x0000D4B2_phys_0", 1.0e9), ("luid_0x00000000_0x0000C3A1_phys_1", 1.0e9)];
        assert_eq!(gpu_vram(mem, Some("0x00000000_0x0000c3a1")), 4_000_000_000);
        assert_eq!(gpu_vram(mem, None), 5_000_000_000);
    }

    fn snap(total: u64, list: &[(&str, u64, u64)]) -> Procs {
        Procs { total, by: list.iter().enumerate().map(|(i, &(n, t, m))| (n.to_string(), (t, m, i as u32 + 10))).collect() }
    }

    #[test]
    fn the_three_heaviest_are_found_by_what_they_did_since_the_last_look_and_by_their_memory() {
        let a = snap(1000, &[("rustc.exe", 100, 500), ("msedge.exe", 300, 900), ("dwm.exe", 50, 100), ("idle.exe", 70, 5), ("telegram.exe", 10, 600)]);
        let b = snap(2000, &[("rustc.exe", 680, 520), ("msedge.exe", 540, 950), ("dwm.exe", 150, 100), ("idle.exe", 70, 5), ("telegram.exe", 20, 600), ("new.exe", 999, 1)]);
        let (cpu, mem) = heaviest(Some(&a), &b);
        assert_eq!(cpu.iter().map(|c| (c.0.as_str(), c.2.round() as i32)).collect::<Vec<_>>(), [("rustc.exe", 58), ("msedge.exe", 24), ("dwm.exe", 10)]);
        assert_eq!(cpu[0].1, 10, "a process id of the program goes along, for its name");
        assert_eq!(mem.iter().map(|m| (m.0.as_str(), m.2)).collect::<Vec<_>>(), [("msedge.exe", 950), ("telegram.exe", 600), ("rustc.exe", 520)]);
        // the first look: nothing to compare the processors' time with, the memory is there at once
        let (cpu, mem) = heaviest(None, &b);
        assert!(cpu.is_empty());
        assert_eq!(mem.len(), 3);
        assert!(heaviest(Some(&b), &b).0.is_empty(), "no time has passed");
    }

    #[test]
    fn the_cards_rows_say_the_share_of_the_load_and_the_memory_in_gigabytes() {
        let gb = 1u64 << 30;
        let top = (vec![("rustc.exe".to_string(), 1, 13.34), ("dwm.exe".to_string(), 2, 0.02)], vec![("msedge.exe".to_string(), 3, 19 * gb / 10), ("small.exe".to_string(), 4, 86 << 20)]);
        let [cpu, mem] = rows(top, 23.0, |n, _| n.trim_end_matches(".exe").to_string());
        // (the tests speak Russian: a comma)
        assert_eq!((cpu[0].name.as_str(), cpu[0].value.as_str()), ("rustc", "13,3%"));
        assert!((cpu[0].share - 0.58).abs() < 1e-3);
        assert_eq!(cpu[1].value, "0,1%", "never 0.0 %: it is on the list because it did something");
        assert_eq!((mem[0].value.as_str(), mem[0].share), ("1,9 ГБ", 1.0));
        assert_eq!(mem[1].value, "86 МБ");
        assert!(rows((vec![("a".to_string(), 1, 5.0)], vec![]), 0.0, |n, _| n.to_string())[0][0].share == 0.0, "no load: no share of it");
    }

    #[test]
    fn the_capsule_shows_the_widgets_that_are_on_and_the_card_reads_the_same_minute() {
        demo(23, 48, 37);
        assert_eq!(segs(true, true, false, false).iter().map(|s| (s.key, s.pct)).collect::<Vec<_>>(), [(MON_CPU, 23), (MON_RAM, 48)]);
        assert_eq!(segs(true, true, true, false).iter().map(|s| (s.key, s.pct)).collect::<Vec<_>>(), [(MON_CPU, 23), (MON_RAM, 48), (MON_GPU, 37)]);
        assert_eq!(segs(false, true, false, false).iter().map(|s| s.key).collect::<Vec<_>>(), [MON_RAM]);
        assert_eq!(segs(false, false, true, false).iter().map(|s| s.key).collect::<Vec<_>>(), [MON_GPU]);
        assert!(segs(false, false, false, false).is_empty());
        let (cpu, ram, gpu) = (card(true), card(false), gpu_card(false));
        assert_eq!((cpu.big.as_str(), cpu.unit.as_str(), cpu.sub.as_str()), ("23", "%", "2,63 ГГц"));
        assert_eq!((ram.big.as_str(), ram.unit.as_str(), ram.sub.as_str()), ("7,7", "из 16 ГБ", "48%"));
        assert_eq!((gpu.big.as_str(), gpu.unit.as_str(), gpu.sub.as_str(), gpu.pct), ("37", "%", "3,0 из 8 ГБ", 37));
        assert!(gpu.gpu && !gpu.cpu && gpu.rows.is_empty() && gpu.hist.iter().all(|b| *b > 0.0), "the card of the adapter: its minute, no rows");
        assert_eq!((cpu.rows.len(), ram.rows[0].name.as_str()), (3, "Microsoft Edge"));
        demo(92, 88, 94);
        assert!(segs(true, true, true, false).iter().all(|s| s.pct >= barui::MON_HOT));
        LOAD.set(Load::default());
        // no counters (nothing read yet): a segment of 0 and a card without a figure for the memory
        assert_eq!(segs(false, false, true, false).iter().map(|s| s.pct).collect::<Vec<_>>(), [0]);
        assert_eq!((gpu_card(false).big.as_str(), gpu_card(false).sub.as_str()), ("0", ""));
        LOAD.set(Load::default());
    }
}
