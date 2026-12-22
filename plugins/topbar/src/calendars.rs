//! Calendar subscriptions: the calendars the user connected by their iCal addresses, whose events the clock's calendar shows
//! next to the reminders (`ui::cal_popup`), and which the settings page lists (`ui::settings_panel::cal_page`). Read-only:
//! nothing is ever sent to a calendar.
//!
//! **The address is a secret** (whoever has a Google "secret address" reads the calendar). It is kept per Windows user in
//! `%LOCALAPPDATA%\WinRust\calendars\list.txt`, encrypted with DPAPI for that user, and is decrypted only on the thread that
//! downloads it. It is never shown again after it was typed, and never put in a log, a hint or an error. The last copy of each
//! feed that was read well is kept next to the list, encrypted the same way: it is what shows when the bar starts and while the
//! network is away.
//!
//! **Threads.** The book belongs to the thread that paints. Reading the kept copies, downloading and parsing happen on a
//! thread of their own ([`run`]); what it found waits in [`INBOX`] and [`ARRIVED`] tells the bar to take it ([`arrived`]). A
//! feed is parsed whole before it replaces anything, so a broken one changes nothing.
//!
//! **No calendar, no work**: without a connected calendar no thread starts, no timer runs, nothing is requested, and the
//! calendar panel is what it was.
use crate::alarms as al;
use crate::alarms_live as live;
use crate::cal_net::{self as net, Fail};
use crate::ical;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{HWND, LocalFree};
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP};

/// Posted to the main bar by the reading thread: something waits in [`INBOX`]. (1 and 10..=33 are taken.)
pub(crate) const ARRIVED: u32 = WM_APP + 34;
/// The main bar's timer of the regular update. (1–3, 6–15, 21–26, 30, 41 and 45 are taken.)
pub(crate) const TIMER: usize = 46;
pub(crate) const MAX_CALS: usize = 16;
pub(crate) const MAX_NAME: usize = 40;
/// The colours a calendar can have (the mockup's swatches: blue, violet, pink, red, orange, yellow, green, grey).
pub(crate) const COLORS: [u32; 8] = [0x60a5fa, 0xa78bfa, 0xf472b6, 0xf87171, 0xfb923c, 0xfbbf24, 0x34d399, 0x94a3b8];

/// Whose calendar an address is, by its host: it picks the words of the list and the help of the form, nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Src {
    #[default]
    Google,
    Icloud,
    Outlook,
    Other,
}

impl Src {
    pub(crate) const ALL: [Src; 4] = [Src::Google, Src::Icloud, Src::Outlook, Src::Other];

    fn key(self) -> &'static str {
        ["google", "icloud", "outlook", "ical"][self as usize]
    }

    pub(crate) fn of(host: &str) -> Src {
        let has = |s: &str| host.contains(s);
        if has("google") {
            Src::Google
        } else if has("icloud") {
            Src::Icloud
        } else if has("outlook") || has("office") || has("live.com") {
            Src::Outlook
        } else {
            Src::Other
        }
    }

    /// As the list names it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Src::Google => "Google",
            Src::Icloud => "iCloud",
            Src::Outlook => "Outlook",
            Src::Other => t!("Подписка iCal", "iCal subscription", ja: "iCal 購読", pt: "Assinatura iCal", zh: "iCal 订阅"),
        }
    }
}

/// How often the calendars are read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Every {
    #[default]
    M15,
    H1,
    Manual,
}

impl Every {
    pub(crate) const ALL: [Every; 3] = [Every::M15, Every::H1, Every::Manual];

    fn key(self) -> &'static str {
        ["15", "60", "off"][self as usize]
    }

    fn minutes(self) -> Option<u32> {
        [Some(15), Some(60), None][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cal {
    pub id: u32,
    pub name: String,
    pub src: Src,
    /// Its place in [`COLORS`].
    pub color: u8,
    /// Shown in the clock's calendar (and read again with the others).
    pub on: bool,
    /// The address, encrypted for this user.
    secret: Vec<u8>,
    /// Why the last update failed, and when (UTC ms).
    pub err: Option<(Fail, i64)>,
    /// When it was last read well (UTC ms; 0: never).
    pub synced: i64,
    events: Vec<ical::Event>,
}

impl Cal {
    /// Its events are on show: switched on, and its address still works (a calendar that only could not be reached keeps
    /// showing its last copy).
    fn shown(&self) -> bool {
        self.on && !matches!(self.err, Some((Fail::Address, _)))
    }

    /// The form has to be asked for a new address: this one leads nowhere.
    pub(crate) fn broken(&self) -> bool {
        matches!(self.err, Some((Fail::Address | Fail::NotCalendar | Fail::TooBig, _)))
    }

    pub(crate) fn events(&self) -> usize {
        self.events.len()
    }
}

/// A calendar that is being connected (or given a new address): it joins the list when its feed was read.
#[derive(Clone, Debug, PartialEq)]
struct Pending {
    id: u32,
    name: String,
    src: Src,
    color: u8,
    secret: Vec<u8>,
    fix: Option<u32>,
}

/// One row of a day.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub day: i64,
    pub all_day: bool,
    /// Minutes of the day.
    pub start: i32,
    pub end: i32,
    pub text: String,
    pub cal: u32,
    pub cal_name: String,
    pub src: Src,
    pub color: u32,
}

#[derive(Default)]
pub(crate) struct Book {
    pub cals: Vec<Cal>,
    pub every: Every,
    next_id: u32,
    pending: Option<Pending>,
    /// How connecting ended: the name and the number of events, or why not. The settings page takes it.
    pub tried: Option<Result<(String, usize), Fail>>,
    /// What was last worked out for a range of days; emptied whenever anything changes.
    shown: Vec<(i64, i64, Rc<Vec<Item>>)>,
    zones: Option<ical::Sys>,
    /// A picture shows the update running.
    demo_sync: bool,
}

/// Why an address was not even tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reject {
    Empty,
    NotAddress,
    Full,
    Busy,
    /// Windows would not encrypt it: it is not kept in the clear instead.
    Store,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then(|| (0..s.len() / 2).map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect())?
}

impl Book {
    /// The list as its file has it. A line that cannot be read is left out (its calendar has to be connected again).
    fn load(text: &str) -> Book {
        let mut b = Book::default();
        for l in text.lines() {
            let f: Vec<&str> = l.splitn(8, '\t').collect();
            match f.as_slice() {
                ["every", v] => b.every = Every::ALL.into_iter().find(|e| e.key() == *v).unwrap_or_default(),
                ["cal", id, on, color, src, synced, secret, name] if b.cals.len() < MAX_CALS => {
                    let (Ok(id), Ok(color), Some(secret)) = (id.parse::<u32>(), color.parse::<u8>(), unhex(secret)) else { continue };
                    if id == 0 || b.cals.iter().any(|c| c.id == id) {
                        continue;
                    }
                    let src = Src::ALL.into_iter().find(|s| s.key() == *src).unwrap_or(Src::Other);
                    let name = al::one_line(name).trim().chars().take(MAX_NAME).collect();
                    b.cals.push(Cal { id, name, src, color: color % COLORS.len() as u8, on: *on == "1", secret, err: None, synced: synced.parse().unwrap_or(0), events: Vec::new() });
                    b.next_id = b.next_id.max(id);
                }
                _ => {}
            }
        }
        b
    }

    fn save(&self) -> String {
        let mut s = format!("every\t{}\n", self.every.key());
        for c in &self.cals {
            s += &format!("cal\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", c.id, u8::from(c.on), c.color, c.src.key(), c.synced, hex(&c.secret), al::one_line(&c.name));
        }
        s
    }

    /// Takes what the reading thread found. False: the calendar is not there any more (its kept copy goes too).
    fn apply(&mut self, d: Done, now: i64) -> bool {
        self.shown.clear();
        // the address that was read says which request this answers: a read of the old address that was under way when a new one was
        // saved is neither the new one's answer nor allowed to overwrite what the new one brought (each save encrypts anew)
        if d.fetched && self.pending.as_ref().is_some_and(|p| p.id == d.id && p.secret == d.secret) {
            let Some(p) = self.pending.take() else { return false };
            let events = match d.got {
                Ok(e) => e,
                Err(f) => {
                    self.tried = Some(Err(f));
                    return self.cals.iter().any(|c| c.id == d.id); // a new address that failed leaves the calendar as it was
                }
            };
            self.tried = Some(Ok((p.name.clone(), events.len())));
            match self.cals.iter_mut().find(|c| Some(c.id) == p.fix) {
                Some(c) => (c.secret, c.src, c.err, c.synced, c.events, c.on) = (p.secret, p.src, None, now, events, true),
                None => {
                    self.next_id = self.next_id.max(p.id);
                    self.cals.push(Cal { id: p.id, name: p.name, src: p.src, color: p.color, on: true, secret: p.secret, err: None, synced: now, events });
                }
            }
            return true;
        }
        let Some(c) = self.cals.iter_mut().find(|c| c.id == d.id) else { return false };
        if d.fetched && c.secret != d.secret {
            return true; // of an address the calendar no longer has
        }
        match d.got {
            Ok(e) => {
                c.events = e;
                if d.fetched {
                    (c.err, c.synced) = (None, now);
                }
            }
            // (a copy that could not be read is simply not there; the download that follows says what is wrong)
            Err(f) if d.fetched => c.err = Some((f, now)),
            Err(_) => {}
        }
        true
    }

    /// The rows of the days from `from` to `to`, of the calendars on show, by day and time.
    fn range(&mut self, from: i64, to: i64) -> Rc<Vec<Item>> {
        if let Some((.., v)) = self.shown.iter().find(|(f, t, _)| (*f, *t) == (from, to)) {
            return v.clone();
        }
        // a picture and a test see the times as UTC, whatever zone the machine is in
        let zones = self.zones.get_or_insert_with(|| if cfg!(test) || live::is_demo() { ical::Sys::viewing("UTC") } else { ical::Sys::new() });
        let mut budget = ical::BUDGET;
        let mut v = Vec::new();
        for c in self.cals.iter().filter(|c| c.shown()) {
            let color = COLORS.get(usize::from(c.color)).copied().unwrap_or(COLORS[0]);
            v.extend(ical::expand(&c.events, from, to, zones, &mut budget).into_iter().map(|s| Item { day: s.day, all_day: s.all_day, start: s.start, end: s.end, text: s.text, cal: c.id, cal_name: c.name.clone(), src: c.src, color }));
        }
        v.sort_by_key(|i| (i.day, !i.all_day, i.start));
        let v = Rc::new(v);
        if self.shown.len() >= 2 {
            self.shown.remove(0);
        }
        self.shown.push((from, to, v.clone()));
        v
    }

    /// Checks an address and makes the calendar that waits for its feed; the job for the reading thread.
    fn connect(&mut self, name: &str, url: &str, color: u8, fix: Option<u32>) -> Result<Job, Reject> {
        let url = url.trim();
        if url.is_empty() {
            return Err(Reject::Empty);
        }
        let host = net::target(url).ok_or(Reject::NotAddress)?.host;
        if self.pending.is_some() {
            return Err(Reject::Busy);
        }
        let fix = fix.filter(|id| self.cals.iter().any(|c| c.id == *id));
        if fix.is_none() && self.cals.len() >= MAX_CALS {
            return Err(Reject::Full);
        }
        let secret = protect(url.as_bytes()).ok_or(Reject::Store)?;
        let src = Src::of(&host);
        let name: String = al::one_line(name).trim().chars().take(MAX_NAME).collect();
        let name = if !name.is_empty() {
            name
        } else if src == Src::Other {
            t!("Календарь", "Calendar", ja: "カレンダー", pt: "Calendário", zh: "日历").to_string()
        } else {
            src.name().to_string()
        };
        let id = fix.unwrap_or(self.next_id + 1);
        self.tried = None;
        self.pending = Some(Pending { id, name, src, color: color % COLORS.len() as u8, secret: secret.clone(), fix });
        Ok(Job { id, secret, fetch: true })
    }

    pub(crate) fn connecting(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn syncing(&self) -> bool {
        self.demo_sync || BUSY.load(Relaxed) > 0 && self.pending.is_none()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// DPAPI

/// `data` through `CryptProtectData` or back; `None` when Windows refuses (another user's blob, a damaged one).
fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(data.len()).ok()?, pbData: data.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    use std::ptr::{null, null_mut};
    // SAFETY: the input is a live slice that is only read; the output is Windows' own buffer of the length it reports, copied
    // and freed here. No window may be shown for it.
    unsafe {
        let ok = if protect {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(v)
    }
}

fn protect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(data, true)
}

fn unprotect(blob: &[u8]) -> Option<Vec<u8>> {
    dpapi(blob, false)
}

// ---------------------------------------------------------------------------------------------------------------------
// the reading thread

struct Job {
    id: u32,
    secret: Vec<u8>,
    /// Download it; else only read the copy that is kept.
    fetch: bool,
}

struct Done {
    id: u32,
    /// The address that was read, as the job had it (encrypted).
    secret: Vec<u8>,
    got: Result<Vec<ical::Event>, Fail>,
    fetched: bool,
}

static INBOX: Mutex<Vec<Done>> = Mutex::new(Vec::new());
/// The reading threads that run.
static BUSY: AtomicU32 = AtomicU32::new(0);

fn copy_of(dir: &Path, id: u32) -> PathBuf {
    dir.join(format!("{id}.bin"))
}

/// One calendar, on the reading thread: the kept copy, or the download (which becomes the kept copy when it is a calendar).
fn work(dir: &Path, j: &Job) -> Result<Vec<ical::Event>, Fail> {
    let file = copy_of(dir, j.id);
    if !j.fetch {
        let small = std::fs::metadata(&file).is_ok_and(|m| m.len() <= 2 * net::MAX_BODY as u64);
        let body = small.then(|| std::fs::read(&file).ok()).flatten().and_then(|b| unprotect(&b)).ok_or(Fail::Offline)?;
        return ical::parse(&String::from_utf8_lossy(&body)).ok_or(Fail::NotCalendar);
    }
    // an address Windows will not decrypt (the profile came from another machine) has to be typed again
    let url = unprotect(&j.secret).and_then(|b| String::from_utf8(b).ok()).ok_or(Fail::Address)?;
    let body = net::get(&net::target(&url).ok_or(Fail::Address)?)?;
    let events = ical::parse(&String::from_utf8_lossy(&body)).ok_or(Fail::NotCalendar)?;
    if let Some(blob) = protect(&body) {
        let tmp = file.with_extension("tmp");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&tmp, blob).and_then(|()| std::fs::rename(&tmp, &file));
    }
    Ok(events)
}

/// Where the list and the copies are kept; none in a picture and in tests (nothing is read, written or requested there).
fn dir() -> Option<PathBuf> {
    if cfg!(test) || live::is_demo() { None } else { Some(winrust_common::local_file("calendars")) }
}

/// Starts a thread for `jobs`; each result is posted to the bar as it comes.
fn run(jobs: Vec<Job>) {
    let Some(dir) = dir() else { return };
    if jobs.is_empty() {
        return;
    }
    let bar = crate::BAR.load(Relaxed);
    BUSY.fetch_add(1, Relaxed);
    std::thread::spawn(move || {
        let tell = || {
            // SAFETY: a message to our own window; it is fine if the window is gone.
            unsafe { PostMessageW(bar as HWND, ARRIVED, 0, 0) };
        };
        for j in jobs {
            let got = work(&dir, &j);
            INBOX.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(Done { id: j.id, secret: j.secret, got, fetched: j.fetch });
            tell();
        }
        BUSY.fetch_sub(1, Relaxed);
        tell();
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// the one book of the bar

thread_local! {
    static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) };
}

/// The book; its list is read from the file the first time.
pub(crate) fn with<R>(f: impl FnOnce(&mut Book) -> R) -> R {
    BOOK.with_borrow_mut(|b| f(b.get_or_insert_with(|| dir().and_then(|d| std::fs::read(d.join("list.txt")).ok()).map_or_else(Book::default, |t| Book::load(&String::from_utf8_lossy(&t))))))
}

/// The list was changed: kept, the timer follows, and what is on screen is painted again.
fn changed() {
    with(|b| b.shown.clear());
    if let Some(d) = dir() {
        al::write_atomic(&d.join("list.txt"), &with(|b| b.save()));
    }
    // SAFETY: our own windows and timer.
    unsafe {
        arm();
        crate::bars::invalidate_all();
    }
}

/// The regular update's timer: it runs only while a calendar is on show and the update is not manual.
unsafe fn arm() {
    let bar = crate::BAR.load(Relaxed) as HWND;
    if bar.is_null() || dir().is_none() {
        return;
    }
    match with(|b| b.every.minutes().filter(|_| b.cals.iter().any(|c| c.on))) {
        Some(m) => _ = SetTimer(bar, TIMER, m * 60_000, None),
        None => _ = KillTimer(bar, TIMER),
    }
}

/// The bar starts: the kept copies are read, then the calendars are updated (unless that is manual). With no calendar
/// connected nothing at all happens.
pub(crate) unsafe fn init() {
    let jobs = with(|b| {
        let of = |fetch: bool| b.cals.iter().filter(move |c| !fetch || c.on).map(move |c| Job { id: c.id, secret: c.secret.clone(), fetch });
        let fetch = b.every != Every::Manual;
        of(false).chain(of(true).filter(|_| fetch)).collect::<Vec<_>>()
    });
    run(jobs);
    arm();
}

/// Reads every calendar on show again (the timer, «Sync now»). One update at a time.
pub(crate) fn sync() {
    if BUSY.load(Relaxed) == 0 {
        run(with(|b| b.cals.iter().filter(|c| c.on).map(|c| Job { id: c.id, secret: c.secret.clone(), fetch: true }).collect()));
        crate::ui::panel::refresh();
    }
}

/// [`ARRIVED`]: what the reading thread found goes into the book, and the bar and the open panel are painted again.
pub(crate) unsafe fn arrived() {
    let done = std::mem::take(&mut *INBOX.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    let now = live::now();
    for d in done {
        let id = d.id;
        if !with(|b| b.apply(d, now)) && let Some(dir) = dir() {
            let _ = std::fs::remove_file(copy_of(&dir, id)); // its calendar was removed while it was read
        }
    }
    changed();
    crate::ui::panel::refresh();
}

/// Connects a calendar (or gives calendar `fix` a new address): the address is checked here, the feed on the reading thread;
/// [`Book::tried`] says how it ended.
pub(crate) fn connect(name: &str, url: &str, color: u8, fix: Option<u32>) -> Result<(), Reject> {
    run(vec![with(|b| b.connect(name, url, color, fix))?]);
    Ok(())
}

pub(crate) fn toggle(id: u32) {
    let on = with(|b| b.cals.iter_mut().find(|c| c.id == id).map(|c| {
        c.on = !c.on;
        c.on
    }));
    changed();
    if on == Some(true) {
        sync(); // it was not read while it was hidden
    }
}

/// The next colour of the eight.
pub(crate) fn recolor(id: u32) {
    with(|b| b.cals.iter_mut().filter(|c| c.id == id).for_each(|c| c.color = (c.color + 1) % COLORS.len() as u8));
    changed();
}

/// Disconnects a calendar: its address and its kept copy are deleted.
pub(crate) fn remove(id: u32) {
    with(|b| b.cals.retain(|c| c.id != id));
    if let Some(d) = dir() {
        let _ = std::fs::remove_file(copy_of(&d, id));
    }
    changed();
}

pub(crate) fn set_every(e: Every) {
    with(|b| b.every = e);
    changed();
}

/// Whether any calendar is connected: without one the calendar panel is what it always was.
pub(crate) fn connected() -> bool {
    with(|b| !b.cals.is_empty())
}

/// The rows of the days from `from` to `to` (worked out once per range and change, then handed out again).
pub(crate) fn range(from: i64, to: i64) -> Rc<Vec<Item>> {
    with(|b| if b.cals.is_empty() { Rc::default() } else { b.range(from, to) })
}

// ---------------------------------------------------------------------------------------------------------------------
// words

/// Why a calendar could not be read, for its row and for the form. (No address in any of them.)
pub(crate) fn fail_text(f: Fail) -> &'static str {
    match f {
        Fail::Address => t!("Адрес перестал работать", "The address stopped working", ja: "アドレスが無効になりました", pt: "O endereço parou de funcionar", zh: "地址已失效"),
        Fail::Offline => t!("Нет связи с календарём", "The calendar can not be reached", ja: "カレンダーに接続できません", pt: "Sem conexão com o calendário", zh: "无法连接到日历"),
        Fail::Cert => t!("Сертификат сервера не прошёл проверку", "The server's certificate was not accepted", ja: "サーバー証明書を確認できません", pt: "O certificado do servidor não foi aceito", zh: "服务器证书未通过验证"),
        Fail::Server => t!("Сервер ответил ошибкой", "The server answered with an error", ja: "サーバーがエラーを返しました", pt: "O servidor respondeu com erro", zh: "服务器返回错误"),
        Fail::TooBig => t!("Календарь слишком большой", "The calendar is too large", ja: "カレンダーが大きすぎます", pt: "O calendário é grande demais", zh: "日历过大"),
        Fail::NotCalendar => t!("По этому адресу нет календаря", "There is no calendar at this address", ja: "このアドレスにカレンダーがありません", pt: "Não há calendário neste endereço", zh: "此地址没有日历"),
    }
}

/// «2 min ago».
pub(crate) fn ago(ms: i64) -> String {
    let min = ms.max(0) / 60_000;
    match min {
        0 => t!("только что", "just now", ja: "たった今", pt: "agora mesmo", zh: "刚刚").to_string(),
        1..=59 => tf!("{} мин назад", "{} min ago", ja: "{} 分前", pt: "há {} min", zh: "{} 分钟前", min),
        60..=1439 => tf!("{} ч назад", "{} h ago", ja: "{} 時間前", pt: "há {} h", zh: "{} 小时前", min / 60),
        _ => tf!("{} дн назад", "{} d ago", ja: "{} 日前", pt: "há {} d", zh: "{} 天前", min / 1440),
    }
}

/// «3 events».
pub(crate) fn count_text(n: usize) -> String {
    use winrust_common::Lang;
    match winrust_common::lang!() {
        Lang::Ru => {
            let w = match (n % 10, n % 100) {
                (1, x) if x != 11 => "событие",
                (2..=4, x) if !(12..=14).contains(&x) => "события",
                _ => "событий",
            };
            format!("{n} {w}")
        }
        Lang::En => format!("{n} {}", if n == 1 { "event" } else { "events" }),
        Lang::Pt => format!("{n} {}", if n == 1 { "evento" } else { "eventos" }),
        Lang::Ja => format!("{n}件の予定"),
        Lang::Zh => format!("{n} 个日程"),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// pictures and tests

/// The mockup's calendars for pictures and tests: Work and Holidays (Google), Семья (iCloud) and Gym classes (Outlook, whose
/// address stopped working an hour ago), with the events of 26 November 2026 and the days after. `none`: no calendar at
/// all; `sync`: an update runs; `busy`: one is being connected.
pub(crate) fn demo(state: &str) {
    let mut b = Book::default();
    let now = live::now();
    let ev = |when: &str, text: &str| format!("BEGIN:VEVENT\r\n{when}\r\nSUMMARY:{text}\r\nEND:VEVENT\r\n");
    let timed = |day: u32, from: &str, to: &str, text: &str| ev(&format!("DTSTART:202611{day}T{from}00\r\nDTEND:202611{day}T{to}00"), text);
    let feeds = [
        ("Work", Src::Google, 0, [timed(26, "1000", "1030", "Daily stand-up"), timed(26, "1400", "1500", "Design review · calendar in WinRust"), timed(27, "1100", "1200", "Sprint planning"), ev("DTSTART:20261203T093000\r\nDTEND:20261203T100000", "1:1 with Pavel")].concat()),
        ("Семья", Src::Icloud, 2, [timed(26, "1830", "2000", "Ужин у родителей"), ev("DTSTART;VALUE=DATE:20261130", "День рождения Аселя")].concat()),
        ("Holidays", Src::Google, 5, ev("DTSTART;VALUE=DATE:20261126\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", "Thanksgiving Day")),
        ("Gym classes", Src::Outlook, 6, String::new()),
    ];
    if state != "none" {
        for (i, (name, src, color, body)) in feeds.into_iter().enumerate() {
            let events = ical::parse(&format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n")).unwrap_or_default();
            let err = (i == 3).then_some((Fail::Address, now - 3_600_000));
            b.cals.push(Cal { id: i as u32 + 1, name: name.to_string(), src, color, on: true, secret: Vec::new(), err, synced: now - 120_000, events });
        }
        b.next_id = 4;
    }
    b.demo_sync = state == "sync";
    if state == "busy" {
        b.pending = Some(Pending { id: 5, name: "Work".into(), src: Src::Google, color: 1, secret: Vec::new(), fix: None });
    }
    BOOK.set(Some(b));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: i64) -> i64 {
        al::days_from_civil(2026, 11, d)
    }

    #[test]
    fn the_address_is_kept_encrypted_and_only_for_this_user() {
        let url = "https://calendar.google.com/calendar/ical/me%40gmail.com/private-3f9a0c7e/basic.ics";
        let mut b = Book::default();
        let job = b.connect("Work", url, 1, None).expect("an address");
        assert!(job.fetch && b.connecting());
        // the feed arrives: the calendar joins the list, and the file that keeps it has no part of the address in it
        assert!(b.apply(Done { id: job.id, secret: job.secret.clone(), got: Ok(Vec::new()), fetched: true }, 1000));
        assert_eq!(b.tried, Some(Ok(("Work".to_string(), 0))));
        let file = b.save();
        for part in ["calendar.google.com", "private-3f9a0c7e", "me%40gmail", "https"] {
            assert!(!file.contains(part), "{part} in {file}");
        }
        assert!(!hex(&job.secret).contains(&hex(b"private-3f9a0c7e")), "the bytes of the address are not in the blob either");
        // Windows gives it back to the same user; a changed blob is refused, not read as something else
        assert_eq!(unprotect(&job.secret).as_deref(), Some(url.as_bytes()));
        let mut bad = job.secret.clone();
        if let Some(x) = bad.last_mut() {
            *x ^= 0xff;
        }
        assert_eq!(unprotect(&bad), None);
        // the list comes back from its file as it was, the address still encrypted
        let again = Book::load(&file);
        assert_eq!(again.cals, b.cals);
        assert_eq!((again.every, again.next_id), (Every::M15, 1));
        // nothing that describes a calendar or a failure can carry the address: neither has a field for it
        let c = &b.cals[0];
        assert_eq!(format!("{:?} {:?} {:?}", c.name, c.src, c.err), "\"Work\" Google None");
        assert!(!format!("{c:?}").contains("google.com"));
    }

    #[test]
    fn an_address_is_checked_before_anything_is_sent() {
        let mut b = Book::default();
        let no = |b: &mut Book, url: &str| b.connect("", url, 0, None).err();
        assert_eq!(no(&mut b, "  "), Some(Reject::Empty));
        for bad in ["calendar.google.com/settings", "http://example.org/a.ics", "file:///C:/a.ics", "https://localhost/a.ics"] {
            assert_eq!(no(&mut b, bad), Some(Reject::NotAddress), "{bad}");
        }
        assert!(!b.connecting() && b.cals.is_empty());
        // a name is made from the address when none was typed; webcal is taken
        let job = b.connect("", "webcal://p52-caldav.icloud.com/published/2/MTk2", 9, None).expect("an address");
        assert_eq!(b.pending.as_ref().map(|p| (p.name.as_str(), p.src, p.color)), Some(("iCloud", Src::Icloud, 1)));
        // one at a time
        assert_eq!(no(&mut b, "https://example.org/team.ics"), Some(Reject::Busy));
        // a feed that is no calendar: nothing joins the list, and the form is told why
        assert!(!b.apply(Done { id: job.id, secret: job.secret.clone(), got: Err(Fail::NotCalendar), fetched: true }, 0));
        assert_eq!((b.tried.clone(), b.cals.len(), b.connecting()), (Some(Err(Fail::NotCalendar)), 0, false));
        let job = b.connect("  Team\tA  ", "https://example.org/team.ics", 3, None).expect("an address");
        assert!(b.apply(Done { id: job.id, secret: job.secret.clone(), got: Ok(Vec::new()), fetched: true }, 5));
        assert_eq!(b.cals.iter().map(|c| (c.id, c.name.as_str(), c.src, c.color, c.on, c.synced)).collect::<Vec<_>>(), [(1, "Team A", Src::Other, 3, true, 5)]);
        // no more than the list holds
        b.cals = (1..=MAX_CALS as u32).map(|id| Cal { id, ..b.cals[0].clone() }).collect();
        assert_eq!(no(&mut b, "https://example.org/more.ics"), Some(Reject::Full));
        // a new address for one of them is still taken, and replaces its secret only when it works
        let old = b.cals[2].secret.clone();
        let job = b.connect("", "https://outlook.office365.com/owa/calendar/x/reachcalendar.ics", 0, Some(3)).expect("a fix");
        assert_eq!(job.id, 3);
        assert!(b.apply(Done { id: 3, secret: job.secret.clone(), got: Err(Fail::Address), fetched: true }, 9));
        assert!(b.cals[2].secret == old && b.cals.len() == MAX_CALS);
        let job = b.connect("", "https://outlook.office365.com/owa/calendar/x/reachcalendar.ics", 0, Some(3)).expect("a fix");
        b.cals[2].err = Some((Fail::Address, 1));
        b.cals[2].on = false;
        assert!(b.apply(Done { id: 3, secret: job.secret.clone(), got: Ok(Vec::new()), fetched: true }, 9));
        assert!(b.cals[2].secret == job.secret && b.cals[2].src == Src::Outlook && b.cals[2].err.is_none() && b.cals[2].on && b.cals.len() == MAX_CALS);
    }

    #[test]
    fn a_new_address_saved_while_the_old_one_is_being_read_is_not_lost() {
        let mut b = Book::default();
        let old = b.connect("Team", "https://example.org/old.ics", 0, None).expect("an address");
        assert!(b.apply(Done { id: old.id, secret: old.secret.clone(), got: Ok(Vec::new()), fetched: true }, 1));
        // a scheduled read of the old address is under way; the user types a new one
        let new = b.connect("", "https://example.org/new.ics", 0, Some(old.id)).expect("a fix");
        assert!(b.apply(Done { id: old.id, secret: old.secret.clone(), got: Err(Fail::Address), fetched: true }, 2));
        assert!(b.connecting() && b.tried.is_none(), "the old answer is not the new address's");
        assert!(b.apply(Done { id: new.id, secret: new.secret.clone(), got: Ok(Vec::new()), fetched: true }, 3));
        assert!(b.cals[0].secret == new.secret && b.cals[0].err.is_none());
        // and an old answer that comes after the new one changes nothing
        assert!(b.apply(Done { id: old.id, secret: old.secret, got: Err(Fail::Address), fetched: true }, 4));
        assert_eq!((b.cals[0].err, b.cals[0].synced), (None, 3));
    }

    #[test]
    fn a_failed_update_keeps_the_last_good_copy() {
        demo("");
        let on_26 = || range(day(26), day(26)).iter().map(|i| i.text.clone()).collect::<Vec<_>>();
        let all = ["Thanksgiving Day", "Daily stand-up", "Design review · calendar in WinRust", "Ужин у родителей"];
        assert_eq!(on_26(), all);
        // the network is away: the row says so, the events stay
        with(|b| assert!(b.apply(Done { id: 1, secret: Vec::new(), got: Err(Fail::Offline), fetched: true }, 77)));
        assert_eq!(with(|b| (b.cals[0].err, b.cals[0].broken(), b.cals[0].events())), (Some((Fail::Offline, 77)), false, 4));
        assert_eq!(on_26(), all);
        // a copy that could not be read changes nothing either
        with(|b| assert!(b.apply(Done { id: 1, secret: Vec::new(), got: Err(Fail::NotCalendar), fetched: false }, 78)));
        assert_eq!(with(|b| b.cals[0].err), Some((Fail::Offline, 77)));
        // the address stopped working: the calendar leaves the clock until it has a new one
        with(|b| assert!(b.apply(Done { id: 1, secret: Vec::new(), got: Err(Fail::Address), fetched: true }, 79)));
        assert!(with(|b| b.cals[0].broken()));
        assert_eq!(on_26(), ["Thanksgiving Day", "Ужин у родителей"]);
        // it works again
        let fresh = ical::parse("BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261126T090000\nSUMMARY:New\nEND:VEVENT\nEND:VCALENDAR").unwrap_or_default();
        with(|b| assert!(b.apply(Done { id: 1, secret: Vec::new(), got: Ok(fresh), fetched: true }, 80)));
        assert_eq!(with(|b| (b.cals[0].err, b.cals[0].synced)), (None, 80));
        assert_eq!(on_26(), ["Thanksgiving Day", "New", "Ужин у родителей"]);
        // what comes for a calendar that was removed is dropped
        with(|b| b.cals.retain(|c| c.id != 1));
        assert!(!with(|b| b.apply(Done { id: 1, secret: Vec::new(), got: Ok(Vec::new()), fetched: true }, 81)));
        BOOK.set(None);
    }

    #[test]
    fn the_calendars_on_show_give_the_days_their_rows() {
        demo("");
        let rows = |d: i64| range(day(d), day(d)).iter().map(|i| (i.all_day, i.start, i.end, i.text.clone(), i.cal_name.clone())).collect::<Vec<_>>();
        assert_eq!(rows(27), [(false, 660, 720, "Sprint planning".to_string(), "Work".to_string())]);
        assert_eq!(rows(30), [(true, 0, 1440, "День рождения Аселя".to_string(), "Семья".to_string())]);
        assert!(rows(28).is_empty());
        // the month's days that have something, the same answer handed out again
        let month = range(day(1), day(30));
        assert_eq!(month.iter().map(|i| i.day - day(1) + 1).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), [26, 27, 30]);
        assert!(Rc::ptr_eq(&month, &range(day(1), day(30))));
        // a hidden calendar gives nothing; its colour is one of the eight
        assert_eq!(range(day(26), day(26)).iter().map(|i| i.color).collect::<Vec<_>>(), [0xfbbf24, 0x60a5fa, 0x60a5fa, 0xf472b6]);
        with(|b| {
            b.cals[0].on = false;
            b.shown.clear();
        });
        assert_eq!(rows(26).len(), 2);
        // with no calendar there is nothing, and nothing is worked out
        demo("none");
        assert!(!connected() && range(day(1), day(30)).is_empty() && with(|b| b.shown.is_empty()));
        BOOK.set(None);
    }

    #[test]
    fn the_list_survives_a_damaged_file() {
        let text = "every\t60\ncal\t7\t0\t200\tgoogle\t123\t00ff\tWork\tlate\ncal\t7\t1\t1\ticloud\t0\taa\tTwice\ncal\tx\t1\t1\ticloud\t0\taa\tBad id\ncal\t8\t1\t1\tnew\t0\tzz\tBad hex\ncal\t9\t1\t1\n\u{0}\u{1}garbage\nevery\n";
        let b = Book::load(text);
        assert_eq!(b.every, Every::H1);
        assert_eq!(b.cals.iter().map(|c| (c.id, c.name.as_str(), c.on, c.color, c.synced, c.secret.clone())).collect::<Vec<_>>(), [(7, "Work late", false, 0, 123, vec![0, 255])]);
        assert_eq!(b.next_id, 7);
        assert_eq!(Book::load(&b.save()).cals, b.cals);
        assert_eq!((unhex("0"), unhex("zz"), unhex("")), (None, None, Some(Vec::new())));
        assert_eq!((ago(30_000), ago(125_000), ago(3 * 3_600_000), ago(49 * 3_600_000)), ("только что".into(), "2 мин назад".into(), "3 ч назад".into(), "2 дн назад".into()));
        assert_eq!([1, 3, 5, 11, 21, 22].map(count_text), ["1 событие", "3 события", "5 событий", "11 событий", "21 событие", "22 события"]);
    }
}
