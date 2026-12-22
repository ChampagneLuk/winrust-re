//! iCalendar feeds (RFC 5545), as much of them as a calendar next to the clock shows: the events of a subscription address
//! (Google's secret address, a public iCloud calendar, Outlook's published one, any `.ics`), and the days they fall on.
//!
//! [`parse`] reads a feed into [`Event`]s; [`expand`] says what shows on a range of days in the viewer's time zone. Read here:
//! folded lines, escaped text, all-day and timed events, times in UTC, in a named zone (`TZID`, a Windows name or an IANA one)
//! and floating ones, `DTEND` or `DURATION`, `RRULE` (`DAILY`, `WEEKLY` with `BYDAY`, `MONTHLY` and `YEARLY` by date or by
//! "the 2nd Tuesday", with `INTERVAL`, `COUNT`, `UNTIL`), `EXDATE`, `RECURRENCE-ID` (an occurrence moved or cancelled) and
//! `STATUS:CANCELLED`. A rule with a part that is not read here shows its first occurrence only, never a wrong day.
//!
//! The text comes from the network: nothing here indexes or unwraps what it read, every number is range-checked, and the work
//! is bounded (events kept, text length, the steps of an expansion), so a broken or hostile feed costs a little time on the
//! thread that reads it and nothing else.
//!
//! ponytail: `VTIMEZONE` blocks are not read (a `TZID` Windows and ICU do not know counts as the viewer's own zone), nor is
//! `RDATE`; read them when a real calendar needs it.
use crate::alarms::{civil_from_days, days_from_civil, weekday};
use std::collections::HashMap;

/// The most events of one feed that are kept.
pub(crate) const MAX_EVENTS: usize = 5000;
/// The longest title, characters.
const MAX_TEXT: usize = 120;
/// The most rows one expansion returns.
const MAX_SHOWN: usize = 20_000;
/// The steps one expansion may take (recurrence periods and events looked at).
pub(crate) const BUDGET: u32 = 400_000;
const DAY: i64 = 1440;

/// Where a wall time is: nowhere (the viewer's own clock), UTC, or a named zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Floating,
    Utc,
    Named(String),
}

/// A time as written: minutes from 1970-01-01 00:00 on its own calendar, and the zone that calendar is in.
type Stamp = (i64, Zone);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<u32>,
    /// The last minute an occurrence may start at, and whether that is UTC (else the event's own wall time).
    until: Option<(i64, bool)>,
    /// `BYDAY` without a number: the weekdays, bit 0 Monday.
    days: u8,
    /// `BYDAY=2TU`, `-1FR`: which one of the month, and the weekday.
    nth: Option<(i64, u8)>,
    month: Option<i64>,
    mday: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event {
    uid: String,
    pub text: String,
    all_day: bool,
    /// The first start, on the event's own calendar; an all-day event's is its day's midnight.
    start: i64,
    /// Minutes it lasts (whole days for an all-day one).
    len: i64,
    zone: Zone,
    /// The end as written, when its zone is not the start's (a flight): `len` is then between the two moments, see [`Event::len`].
    far_end: Option<Stamp>,
    rule: Option<Rule>,
    ex: Vec<Stamp>,
    /// This one stands in place of the occurrence of its series that started then.
    rid: Option<Stamp>,
    cancelled: bool,
}

/// Local times of named zones and of the viewer, all in minutes.
pub(crate) trait Zones {
    /// A wall time of zone `tzid` as UTC.
    fn utc(&self, tzid: &str, wall: i64) -> i64;
    /// UTC as the viewer's wall time.
    fn local(&self, utc: i64) -> i64;
}

impl Event {
    /// Minutes it lasts, in real time where its end is written in a zone of its own.
    fn len(&self, z: &dyn Zones) -> i64 {
        match &self.far_end {
            Some((end, zone)) => (instant(z, zone, *end) - instant(z, &self.zone, self.start)).clamp(0, 366 * DAY),
            None => self.len,
        }
    }
}

/// One number for one moment, whatever zone it was written in (a floating time stands for itself).
fn instant(z: &dyn Zones, zone: &Zone, wall: i64) -> i64 {
    match zone {
        Zone::Named(n) => z.utc(n, wall),
        _ => wall,
    }
}

/// The viewer's wall time `plus` minutes after `wall` of `zone`.
fn shown(z: &dyn Zones, zone: &Zone, wall: i64, plus: i64) -> i64 {
    match zone {
        Zone::Floating => wall + plus,
        Zone::Utc => z.local(wall + plus),
        Zone::Named(n) => z.local(z.utc(n, wall) + plus),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// reading

/// `NAME;PARAMS:VALUE` (a colon inside a quoted parameter is not the one).
fn split(l: &str) -> Option<(String, &str, &str)> {
    let mut quoted = false;
    let colon = l.char_indices().find(|&(_, c)| {
        quoted ^= c == '"';
        c == ':' && !quoted
    })?;
    let (head, value) = (l.get(..colon.0)?, l.get(colon.0 + 1..)?);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some((name.trim().to_ascii_uppercase(), params, value))
}

fn param<'a>(params: &'a str, key: &str) -> Option<&'a str> {
    params.split(';').filter_map(|p| p.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim().trim_matches('"'))
}

/// The digits of `s` from `a` to `b` as a number.
fn num(s: &str, a: usize, b: usize) -> Option<i64> {
    let t = s.get(a..b)?;
    if t.is_empty() || !t.bytes().all(|c| c.is_ascii_digit()) { None } else { t.parse().ok() }
}

fn days_in(y: i64, m: i64) -> i64 {
    let next = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(next.0, next.1, 1) - days_from_civil(y, m, 1)
}

/// `20261126`, `20261126T143000`, `…Z`: the time, and whether it is a date alone. Years outside 1601–2100 are not read.
fn stamp(params: &str, value: &str) -> Option<(Stamp, bool)> {
    let v = value.trim();
    let (y, m, d) = (num(v, 0, 4)?, num(v, 4, 6)?, num(v, 6, 8)?);
    if !(1601..=2100).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in(y, m) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY;
    if v.len() == 8 {
        return Some(((day, Zone::Floating), true));
    }
    if v.get(8..9)? != "T" {
        return None;
    }
    let (h, mi) = (num(v, 9, 11)?, num(v, 11, 13)?);
    if h > 23 || mi > 59 {
        return None;
    }
    let zone = if v.ends_with(['Z', 'z']) {
        Zone::Utc
    } else {
        match param(params, "TZID") {
            Some(n) if n.eq_ignore_ascii_case("UTC") || n.eq_ignore_ascii_case("Etc/UTC") || n.eq_ignore_ascii_case("GMT") => Zone::Utc,
            Some(n) if !n.is_empty() => Zone::Named(n.chars().take(64).collect()),
            _ => Zone::Floating,
        }
    };
    Some(((day + h * 60 + mi, zone), false))
}

/// `P1D`, `PT1H30M`, `P1W`, `-PT15M` (minutes; a negative one is none).
fn duration(value: &str) -> Option<i64> {
    let v = value.trim().strip_prefix('P').or_else(|| value.trim().strip_prefix("+P"))?;
    let (mut total, mut n, mut time) = (0i64, 0i64, false);
    for c in v.chars().take(40) {
        match c.to_ascii_uppercase() {
            '0'..='9' => n = (n * 10 + i64::from(c as u8 - b'0')).min(100_000),
            'T' => time = true,
            'W' => (total, n) = (total + n * 7 * DAY, 0),
            'D' => (total, n) = (total + n * DAY, 0),
            'H' => (total, n) = (total + n * 60, 0),
            'M' if time => (total, n) = (total + n, 0),
            'S' => n = 0,
            _ => return None,
        }
    }
    Some(total)
}

/// A title: `\n` is a space, `\,` a comma; one line, no longer than a row can show.
fn unescape(value: &str) -> String {
    let (mut out, mut esc) = (String::new(), false);
    for c in value.chars() {
        let c = match (esc, c) {
            (false, '\\') => {
                esc = true;
                continue;
            }
            (true, 'n' | 'N') => ' ',
            (_, c) if c.is_control() => ' ',
            (_, c) => c,
        };
        esc = false;
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_TEXT).collect()
}

/// An `RRULE`; `None` when it has a part that is not read here.
fn rule(value: &str) -> Option<Rule> {
    let mut r = Rule { freq: Freq::Daily, interval: 1, count: None, until: None, days: 0, nth: None, month: None, mday: None };
    let mut freq = None;
    for part in value.split(';').filter(|p| !p.trim().is_empty()) {
        let (k, v) = part.split_once('=')?;
        let v = v.trim();
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => {
                freq = Some(match v.to_ascii_uppercase().as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return None,
                });
            }
            "INTERVAL" => r.interval = v.parse::<i64>().ok().filter(|n| (1..=1000).contains(n))?,
            "COUNT" => r.count = Some(v.parse().ok()?),
            "UNTIL" => {
                let ((wall, zone), date) = stamp("", v)?;
                r.until = Some((if date { wall + DAY - 1 } else { wall }, zone == Zone::Utc));
            }
            "BYDAY" => {
                for d in v.split(',') {
                    let d = d.trim();
                    let (n, name) = d.split_at_checked(d.len().checked_sub(2)?)?;
                    let wd = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|x| x.eq_ignore_ascii_case(name))? as u8;
                    if n.is_empty() {
                        r.days |= 1 << wd;
                    } else if r.nth.is_none() {
                        r.nth = Some((n.parse::<i64>().ok().filter(|n| (1..=5).contains(n) || *n == -1)?, wd));
                    } else {
                        return None;
                    }
                }
            }
            "BYMONTH" => r.month = Some(v.parse::<i64>().ok().filter(|n| (1..=12).contains(n))?),
            "BYMONTHDAY" => r.mday = Some(v.parse::<i64>().ok().filter(|n| (1..=31).contains(n))?),
            "WKST" => {} // ponytail: weeks start on Monday; it matters only for "every 2nd week on several days" in a Sunday-first calendar
            _ => return None,
        }
    }
    r.freq = freq?;
    let fits = match r.freq {
        Freq::Daily => r.nth.is_none() && r.month.is_none() && r.mday.is_none(),
        Freq::Weekly => r.nth.is_none() && r.month.is_none() && r.mday.is_none(),
        Freq::Monthly => r.days == 0 && r.month.is_none() && !(r.nth.is_some() && r.mday.is_some()),
        Freq::Yearly => r.days == 0 && !(r.nth.is_some() && r.mday.is_some()),
    };
    fits.then_some(r)
}

#[derive(Default)]
struct Raw {
    uid: String,
    text: String,
    start: Option<(Stamp, bool)>,
    end: Option<Stamp>,
    dur: Option<i64>,
    /// `Some(None)`: there is a rule, and it is not one that is read here.
    rule: Option<Option<Rule>>,
    ex: Vec<Stamp>,
    rid: Option<Stamp>,
    cancelled: bool,
}

impl Raw {
    fn prop(&mut self, name: &str, params: &str, value: &str) {
        match name {
            "UID" => self.uid = value.trim().chars().take(200).collect(),
            "SUMMARY" => self.text = unescape(value),
            "DTSTART" => self.start = stamp(params, value),
            "DTEND" => self.end = stamp(params, value).map(|s| s.0),
            "DURATION" => self.dur = duration(value),
            "RRULE" => self.rule = Some(rule(value)),
            "EXDATE" => self.ex.extend(value.split(',').take(2000usize.saturating_sub(self.ex.len())).filter_map(|v| stamp(params, v)).map(|s| s.0)),
            "RECURRENCE-ID" => self.rid = stamp(params, value).map(|s| s.0),
            "STATUS" => self.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    /// The event, if it says when it starts.
    fn done(self) -> Option<Event> {
        let ((start, zone), all_day) = self.start?;
        let len = self.end.as_ref().map(|(end, _)| end - start).or(self.dur).unwrap_or(if all_day { DAY } else { 0 });
        let len = if all_day { len.max(DAY) } else { len.max(0) }.min(366 * DAY);
        let far_end = self.end.filter(|(_, z)| !all_day && *z != zone);
        Some(Event { uid: self.uid, text: self.text, all_day, start, len, zone, far_end, rule: self.rule.flatten(), ex: self.ex, rid: self.rid, cancelled: self.cancelled })
    }
}

#[derive(Default)]
struct Reader {
    out: Vec<Event>,
    cur: Option<Raw>,
    /// How deep inside the event's own parts (an alarm has a description too).
    nested: u32,
    calendar: bool,
}

impl Reader {
    fn line(&mut self, l: &str) {
        let Some((name, params, value)) = split(l) else { return };
        let is = |what: &str| value.trim().eq_ignore_ascii_case(what);
        match (name.as_str(), self.cur.is_some()) {
            ("BEGIN", false) if is("VCALENDAR") => self.calendar = true,
            ("BEGIN", false) if is("VEVENT") && self.out.len() < MAX_EVENTS => self.cur = Some(Raw::default()),
            ("BEGIN", true) => self.nested += 1,
            ("END", true) if self.nested > 0 => self.nested -= 1,
            ("END", true) => {
                // (the end of anything else means the event was cut short: it is dropped)
                let raw = self.cur.take().filter(|_| is("VEVENT"));
                self.out.extend(raw.and_then(Raw::done));
            }
            (_, true) if self.nested == 0 => {
                if let Some(raw) = &mut self.cur {
                    raw.prop(&name, params, value);
                }
            }
            _ => {}
        }
    }
}

/// The events of a feed; `None` when the text is not a calendar at all (a web page, an error message).
pub(crate) fn parse(text: &str) -> Option<Vec<Event>> {
    let mut r = Reader::default();
    let mut line = String::new();
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        // a line that starts with a space goes on from the one before
        if let Some(more) = l.strip_prefix([' ', '\t']) {
            line.push_str(more);
            continue;
        }
        r.line(&line);
        line.clear();
        line.push_str(l);
    }
    r.line(&line);
    r.calendar.then_some(r.out)
}

// ---------------------------------------------------------------------------------------------------------------------
// what shows on a range of days

/// One row of a day: an all-day event, or the part of a timed one that falls on the day (minutes of that day).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub day: i64,
    pub all_day: bool,
    pub start: i32,
    pub end: i32,
    pub text: String,
}

/// The day of month `m` of `y` a monthly or yearly rule lands on: the `mday`th, or the `nth` weekday. None in a month without it.
fn month_day(y: i64, m: i64, nth: Option<(i64, u8)>, mday: i64) -> Option<i64> {
    let (first, len) = (days_from_civil(y, m, 1), days_in(y, m));
    match nth {
        None => (1..=len).contains(&mday).then(|| first + mday - 1),
        Some((n, wd)) if n > 0 => {
            let d = first + (i64::from(wd) - i64::from(weekday(first))).rem_euclid(7) + 7 * (n - 1);
            (d < first + len).then_some(d)
        }
        Some((_, wd)) => {
            let last = first + len - 1;
            Some(last - (i64::from(weekday(last)) - i64::from(wd)).rem_euclid(7))
        }
    }
}

/// The starts of `e` (its own wall minutes) from `lo` to `hi`. A rule without `COUNT` is entered where the range begins, not
/// walked from its first day; one with `COUNT` has to be counted from the start.
fn starts(e: &Event, lo: i64, hi: i64, z: &dyn Zones, budget: &mut u32) -> Vec<i64> {
    let Some(r) = &e.rule else { return vec![e.start] };
    let (d0, tod) = (e.start.div_euclid(DAY), e.start.rem_euclid(DAY));
    let (y0, m0, dd0) = civil_from_days(d0);
    let (month0, week0, lo_day) = (y0 * 12 + m0 - 1, d0 - i64::from(weekday(d0)), lo.div_euclid(DAY));
    let mut k = if r.count.is_some() {
        0
    } else {
        let (ly, lm, _) = civil_from_days(lo_day);
        let k = match r.freq {
            Freq::Daily => (lo_day - d0) / r.interval,
            Freq::Weekly => (lo_day - week0) / (7 * r.interval) - 1,
            Freq::Monthly => (ly * 12 + lm - 1 - month0) / r.interval - 1,
            Freq::Yearly => (ly - y0) / r.interval - 1,
        };
        k.max(0)
    };
    let (mut out, mut n) = (Vec::new(), 0u32);
    while *budget > 0 {
        *budget -= 1;
        // the days of period `k`, in order, and the day the period begins
        let mut days = [None; 7];
        let first = match r.freq {
            Freq::Daily => {
                let d = d0 + k * r.interval;
                days[0] = Some(d).filter(|d| r.days == 0 || r.days & (1 << weekday(*d)) != 0);
                d
            }
            Freq::Weekly => {
                let w = week0 + 7 * r.interval * k;
                let mask = if r.days == 0 { 1 << weekday(d0) } else { r.days };
                for (i, slot) in days.iter_mut().enumerate() {
                    *slot = (mask & (1 << i) != 0).then_some(w + i as i64);
                }
                w
            }
            Freq::Monthly | Freq::Yearly => {
                let mi = if r.freq == Freq::Monthly { month0 + k * r.interval } else { (y0 + k * r.interval) * 12 + r.month.unwrap_or(m0) - 1 };
                let (y, m) = (mi.div_euclid(12), mi.rem_euclid(12) + 1);
                days[0] = month_day(y, m, r.nth, r.mday.unwrap_or(dd0));
                days_from_civil(y, m, 1)
            }
        };
        if first * DAY > hi {
            break;
        }
        for w in days.into_iter().flatten().map(|d| d * DAY + tod).filter(|&w| w >= e.start) {
            let over = r.until.is_some_and(|(u, utc)| if utc { instant(z, &e.zone, w) > u } else { w > u });
            if over || r.count.is_some_and(|c| n >= c) || w > hi {
                return out;
            }
            n += 1;
            if w >= lo {
                out.push(w);
            }
        }
        k += 1;
    }
    out
}

/// The rows of the occurrence of `e` that starts at `w`, on the days from `from` to `to`.
fn lay(e: &Event, w: i64, from: i64, to: i64, z: &dyn Zones, out: &mut Vec<Shown>) {
    let mut put = |day: i64, all_day: bool, start: i64, end: i64| {
        if out.len() < MAX_SHOWN {
            out.push(Shown { day, all_day, start: start as i32, end: end as i32, text: e.text.clone() });
        }
    };
    if e.all_day {
        let d0 = w.div_euclid(DAY);
        for d in d0.max(from)..=(d0 + e.len / DAY - 1).min(to) {
            put(d, true, 0, DAY);
        }
        return;
    }
    let s = shown(z, &e.zone, w, 0);
    let end = shown(z, &e.zone, w, e.len(z)).max(s);
    // an event that ends at midnight does not reach into the next day
    let (ds, de) = (s.div_euclid(DAY), if end > s { (end - 1).div_euclid(DAY) } else { s.div_euclid(DAY) });
    for d in ds.max(from)..=de.min(to) {
        put(d, d != ds && d != de, if d == ds { s - d * DAY } else { 0 }, if d == de { end - d * DAY } else { DAY });
    }
}

/// What `events` show on the days from `from` to `to` (day numbers of the viewer's calendar), by day and time. `budget` is
/// what the work may cost; when it runs out the rest is left out.
pub(crate) fn expand(events: &[Event], from: i64, to: i64, z: &dyn Zones, budget: &mut u32) -> Vec<Shown> {
    // the occurrences that another event of the series stands in for (or cancels)
    let mut gone: HashMap<&str, Vec<i64>> = HashMap::new();
    for e in events.iter().filter(|e| !e.uid.is_empty()) {
        if let Some((w, zone)) = &e.rid {
            gone.entry(e.uid.as_str()).or_default().push(instant(z, zone, *w));
        }
    }
    let mut out = Vec::new();
    for e in events {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        if e.cancelled {
            continue;
        }
        if e.rid.is_some() {
            lay(e, e.start, from, to, z, &mut out);
            continue;
        }
        // (the viewer may be a day away from the event's own calendar)
        let walls = starts(e, (from - 2) * DAY - e.len(z), (to + 3) * DAY, z, budget);
        let ex: Vec<i64> = e.ex.iter().map(|(w, zone)| instant(z, zone, *w)).collect();
        let moved = gone.get(e.uid.as_str());
        for w in walls {
            let at = instant(z, &e.zone, w);
            if !ex.contains(&at) && !moved.is_some_and(|g| g.contains(&at)) {
                lay(e, w, from, to, z, &mut out);
            }
        }
    }
    out.sort_by(|a, b| (a.day, !a.all_day, a.start).cmp(&(b.day, !b.all_day, b.start)));
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// Windows' time zones

use std::cell::RefCell;
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION as Dtzi, EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx, TzSpecificLocalTimeToSystemTimeEx};

/// Windows' zones: a `TZID` is one of its own names («W. Europe Standard Time», what Outlook writes) or an IANA one
/// («Europe/Berlin», what Google and iCloud write), which ICU turns into the first. Summer time is Windows' own, per year.
pub(crate) struct Sys {
    /// The viewer's zone; `None`: the one the machine is set to.
    view: Option<Dtzi>,
    known: RefCell<HashMap<String, Option<Dtzi>>>,
}

fn st(wall: i64) -> SYSTEMTIME {
    let (y, m, d) = civil_from_days(wall.div_euclid(DAY));
    let t = wall.rem_euclid(DAY);
    SYSTEMTIME { wYear: y.clamp(1601, 30_000) as u16, wMonth: m as u16, wDayOfWeek: 0, wDay: d as u16, wHour: (t / 60) as u16, wMinute: (t % 60) as u16, wSecond: 0, wMilliseconds: 0 }
}

fn wall(t: &SYSTEMTIME) -> i64 {
    days_from_civil(i64::from(t.wYear), i64::from(t.wMonth), i64::from(t.wDay)) * DAY + i64::from(t.wHour) * 60 + i64::from(t.wMinute)
}

/// The zone Windows keeps under `key`.
fn by_key(key: &str) -> Option<Dtzi> {
    let all = (0..2000).map_while(|i| {
        // SAFETY: fills a local; anything but 0 is the end of the list.
        let mut d: Dtzi = unsafe { std::mem::zeroed() };
        (unsafe { EnumDynamicTimeZoneInformation(i, &mut d) } == 0).then_some(d)
    });
    all.into_iter().find(|d| {
        let name = d.TimeZoneKeyName;
        let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        name.get(..len).is_some_and(|n| String::from_utf16_lossy(n).eq_ignore_ascii_case(key))
    })
}

/// «Europe/Berlin» → «W. Europe Standard Time», by Windows' own ICU (there since Windows 10 1903; without it IANA names are
/// not known). Loaded when first asked, so an older Windows still starts the bar.
fn windows_name(iana: &str) -> Option<String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    type F = unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut i32) -> i32;
    let id: Vec<u16> = iana.encode_utf16().collect();
    let dll: Vec<u16> = "icu.dll\0".encode_utf16().collect();
    let mut out = [0u16; 128];
    let mut status = 0;
    // SAFETY: a system DLL from System32 and its documented `ucal_getWindowsTimeZoneID`; the buffers are locals with their
    // lengths given.
    let n = unsafe {
        let lib = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() {
            return None;
        }
        let f: F = std::mem::transmute(GetProcAddress(lib, c"ucal_getWindowsTimeZoneID".as_ptr().cast())?);
        f(id.as_ptr(), id.len() as i32, out.as_mut_ptr(), out.len() as i32, &mut status)
    };
    (status <= 0 && n > 0).then(|| String::from_utf16_lossy(out.get(..n as usize).unwrap_or(&[])))
}

impl Sys {
    pub(crate) fn new() -> Self {
        Self { view: None, known: RefCell::default() }
    }

    /// As seen from zone `tzid` instead of the machine's own (pictures and tests).
    pub(crate) fn viewing(tzid: &str) -> Self {
        Self { view: Self::find(tzid), known: RefCell::default() }
    }

    fn find(tzid: &str) -> Option<Dtzi> {
        by_key(tzid).or_else(|| by_key(&windows_name(tzid)?))
    }

    fn of(&self, tzid: &str) -> Option<Dtzi> {
        if let Some(d) = self.known.borrow().get(tzid) {
            return *d;
        }
        let d = Self::find(tzid);
        self.known.borrow_mut().insert(tzid.to_string(), d);
        d
    }
}

impl Zones for Sys {
    fn utc(&self, tzid: &str, w: i64) -> i64 {
        // a zone nobody knows is the viewer's own
        let zone = self.of(tzid).or(self.view);
        let mut out = st(0);
        // SAFETY: plain conversions between locals; a null zone is the machine's.
        let ok = unsafe { TzSpecificLocalTimeToSystemTimeEx(zone.as_ref().map_or(std::ptr::null(), std::ptr::from_ref), &st(w), &mut out) };
        if ok == 0 { w } else { wall(&out) }
    }

    fn local(&self, utc: i64) -> i64 {
        let mut out = st(0);
        // SAFETY: as above.
        let ok = unsafe { SystemTimeToTzSpecificLocalTimeEx(self.view.as_ref().map_or(std::ptr::null(), std::ptr::from_ref), &st(utc), &mut out) };
        if ok == 0 { utc } else { wall(&out) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i64, m: i64, d: i64) -> i64 {
        days_from_civil(y, m, d)
    }

    fn cal(body: &str) -> Vec<Event> {
        parse(&format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}\r\nEND:VCALENDAR\r\n", body.trim().replace('\n', "\r\n"))).expect("a calendar")
    }

    fn ev(props: &str) -> String {
        format!("BEGIN:VEVENT\n{}\nEND:VEVENT\n", props.trim())
    }

    /// What shows from `from` to `to` for a viewer in UTC: (day of the month, "all" or "HH:MM-HH:MM", title).
    fn rows_in(events: &[Event], view: &str, from: i64, to: i64) -> Vec<(i64, String, String)> {
        let mut budget = BUDGET;
        expand(events, from, to, &Sys::viewing(view), &mut budget)
            .into_iter()
            .map(|s| (civil_from_days(s.day).2, if s.all_day { "all".to_string() } else { format!("{:02}:{:02}-{:02}:{:02}", s.start / 60, s.start % 60, s.end / 60, s.end % 60) }, s.text))
            .collect()
    }

    fn rows(events: &[Event], from: i64, to: i64) -> Vec<(i64, String, String)> {
        rows_in(events, "UTC", from, to)
    }

    fn days_of(events: &[Event], from: i64, to: i64) -> Vec<i64> {
        rows(events, from, to).into_iter().map(|r| r.0).collect()
    }

    #[test]
    fn folded_lines_and_escapes_make_one_title() {
        let c = cal(&ev("UID:1\nDTSTART:20261126T140000Z\nDTEND:20261126T150000Z\nSUMMARY:Design review\\, calendar\n  in WinRust\\nroom 2\\; \\\\ok"));
        assert_eq!(rows(&c, day(2026, 11, 26), day(2026, 11, 26)), [(26, "14:00-15:00".to_string(), "Design review, calendar in WinRust room 2; \\ok".to_string())]);
        // a title is one line and no longer than a row shows; an alarm's description is not the event's
        let long = cal(&ev(&format!("DTSTART:20261126\nSUMMARY:{}\nBEGIN:VALARM\nSUMMARY:alarm\nEND:VALARM", "x".repeat(500))));
        assert_eq!(long.first().map(|e| e.text.chars().count()), Some(MAX_TEXT));
        // a quoted parameter may hold a colon
        let q = cal(&ev("DTSTART;TZID=\"a:b\":20261126T100000\nSUMMARY:q"));
        assert_eq!(q.first().map(|e| (e.zone.clone(), e.text.as_str())), Some((Zone::Named("a:b".into()), "q")));
    }

    #[test]
    fn all_day_events_take_their_days_and_timed_ones_their_hours() {
        let c = cal(&[
            ev("UID:a\nDTSTART;VALUE=DATE:20261126\nDTEND;VALUE=DATE:20261127\nSUMMARY:Thanksgiving Day"),
            ev("UID:b\nDTSTART;VALUE=DATE:20261128\nDTEND;VALUE=DATE:20261201\nSUMMARY:Trip"), // the end is the first day after
            ev("UID:c\nDTSTART;VALUE=DATE:20261130\nSUMMARY:No end"),
            ev("UID:d\nDTSTART:20261126T100000\nDURATION:PT30M\nSUMMARY:Daily stand-up"),
            ev("UID:e\nDTSTART:20261126T183000\nSUMMARY:No length"),
        ]
        .concat());
        let all = |d: i64, t: &str| (d, "all".to_string(), t.to_string());
        assert_eq!(
            rows(&c, day(2026, 11, 26), day(2026, 11, 30)),
            [all(26, "Thanksgiving Day"), (26, "10:00-10:30".into(), "Daily stand-up".into()), (26, "18:30-18:30".into(), "No length".into()), all(28, "Trip"), all(29, "Trip"), all(30, "Trip"), all(30, "No end")]
        );
        assert_eq!(duration("P1W"), Some(7 * DAY));
        assert_eq!(duration("P1DT2H30M10S"), Some(DAY + 150));
        assert_eq!((duration("-PT15M"), duration("PT1X")), (None, None));
    }

    #[test]
    fn times_are_shown_on_the_viewers_clock_summer_and_winter() {
        let c = cal(&[
            ev("DTSTART:20260701T100000Z\nDTEND:20260701T110000Z\nSUMMARY:utc"),
            ev("DTSTART:20261201T100000Z\nDTEND:20261201T110000Z\nSUMMARY:utc"),
            ev("DTSTART:20260701T100000\nDTEND:20260701T110000\nSUMMARY:floating"),
        ]
        .concat());
        let berlin = |d: i64| rows_in(&c, "W. Europe Standard Time", d, d).into_iter().map(|r| (r.1, r.2)).collect::<Vec<_>>();
        // UTC+2 in summer, UTC+1 in winter; a floating time is the same on every clock
        assert_eq!(berlin(day(2026, 7, 1)), [("10:00-11:00".to_string(), "floating".to_string()), ("12:00-13:00".into(), "utc".into())]);
        assert_eq!(berlin(day(2026, 12, 1)), [("11:00-12:00".to_string(), "utc".to_string())]);
        // late in the evening in UTC is the next day further east
        let late = cal(&ev("DTSTART:20261126T233000Z\nDTEND:20261127T003000Z\nSUMMARY:late"));
        assert_eq!(rows_in(&late, "Tokyo Standard Time", day(2026, 11, 26), day(2026, 11, 27)), [(27, "08:30-09:30".to_string(), "late".to_string())]);
    }

    #[test]
    fn a_tzid_is_a_windows_name_or_an_iana_one_and_keeps_its_wall_time_over_summer_time() {
        // every Monday 09:00 in Berlin, written as Outlook does and as Google does; the clocks go forward on 29 March 2026
        for tzid in ["W. Europe Standard Time", "Europe/Berlin"] {
            let c = cal(&ev(&format!("UID:w\nDTSTART;TZID={tzid}:20260323T090000\nDTEND;TZID={tzid}:20260323T100000\nRRULE:FREQ=WEEKLY\nSUMMARY:mon")));
            assert_eq!(
                rows(&c, day(2026, 3, 23), day(2026, 3, 31)),
                [(23, "08:00-09:00".to_string(), "mon".to_string()), (30, "07:00-08:00".into(), "mon".into())],
                "{tzid}"
            );
        }
        // the same moment whichever way the zone is named
        let la = |tzid: &str| rows(&cal(&ev(&format!("DTSTART;TZID={tzid}:20261126T090000\nDURATION:PT1H\nSUMMARY:x"))), day(2026, 11, 26), day(2026, 11, 26));
        assert_eq!(la("Pacific Standard Time"), [(26, "17:00-18:00".to_string(), "x".to_string())]);
        assert_eq!(la("America/Los_Angeles"), la("Pacific Standard Time"));
        assert_eq!(la("\"America/Los_Angeles\""), la("Pacific Standard Time"));
        // a zone nobody knows is the viewer's own clock
        assert_eq!(la("Mars/Olympus"), [(26, "09:00-10:00".to_string(), "x".to_string())]);
    }

    #[test]
    fn birthdays_that_began_before_1970_come_every_year() {
        let c = cal(&ev("DTSTART;VALUE=DATE:19650312\nRRULE:FREQ=YEARLY\nSUMMARY:born"));
        assert_eq!(rows(&c, day(2026, 3, 1), day(2026, 3, 31)), [(12, "all".to_string(), "born".to_string())]);
    }

    /// A flight's start and end are written in the zones of its two airports.
    #[test]
    fn a_length_between_two_zones_is_the_real_one() {
        // 18:00 in New York to 06:00 the next day in London, January: seven hours in the air
        let c = cal(&ev("DTSTART;TZID=Eastern Standard Time:20260105T180000\nDTEND;TZID=GMT Standard Time:20260106T060000\nRRULE:FREQ=WEEKLY;COUNT=2\nSUMMARY:flight"));
        let night = |a: i64, b: i64| [(a, "23:00-24:00".to_string(), "flight".to_string()), (b, "00:00-06:00".into(), "flight".into())];
        assert_eq!(rows(&c, day(2026, 1, 5), day(2026, 1, 6)), night(5, 6));
        assert_eq!(rows(&c, day(2026, 1, 12), day(2026, 1, 13)), night(12, 13), "and every one after it");
    }

    #[test]
    fn rules_repeat_by_day_week_month_and_year() {
        let (from, to) = (day(2026, 11, 1), day(2026, 11, 30));
        let of = |start: &str, rule: &str| cal(&ev(&format!("UID:r\nDTSTART:{start}\nDURATION:PT1H\nRRULE:{rule}\nSUMMARY:r")));
        assert_eq!(days_of(&of("20261125T100000", "FREQ=DAILY"), from, to), [25, 26, 27, 28, 29, 30]);
        assert_eq!(days_of(&of("20261101T100000", "FREQ=DAILY;INTERVAL=10"), from, to), [1, 11, 21]);
        assert_eq!(days_of(&of("20261101T100000", "FREQ=DAILY;COUNT=3"), from, to), [1, 2, 3]);
        assert_eq!(days_of(&of("20261101T100000", "FREQ=DAILY;UNTIL=20261103T100000Z"), from, to), [1, 2, 3]);
        assert_eq!(days_of(&of("20261101T100000", "FREQ=DAILY;UNTIL=20261103"), from, to), [1, 2, 3]);
        // weekly: its own weekday, or the days named; every second week counts from the week of the start
        assert_eq!(days_of(&of("20261102T100000", "FREQ=WEEKLY"), from, to), [2, 9, 16, 23, 30]);
        assert_eq!(days_of(&of("20261104T100000", "FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=5"), from, to), [4, 6, 9, 11, 13]);
        assert_eq!(days_of(&of("20261103T100000", "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;WKST=MO"), from, to), [3, 5, 17, 19]);
        assert_eq!(days_of(&of("20261102T100000", "FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR;UNTIL=20261110"), from, to), [2, 3, 4, 5, 6, 9, 10]);
        // monthly: the same date (a month without it has none), or "the 2nd Tuesday", "the last Friday"
        let year = |c: &[Event]| rows(c, day(2026, 1, 1), day(2026, 12, 31)).len();
        assert_eq!(year(&of("20260131T100000", "FREQ=MONTHLY")), 7);
        assert_eq!(days_of(&of("20260113T100000", "FREQ=MONTHLY;BYDAY=2TU"), from, to), [10]);
        assert_eq!(days_of(&of("20260130T100000", "FREQ=MONTHLY;BYDAY=-1FR"), from, to), [27]);
        assert_eq!(days_of(&of("20260115T100000", "FREQ=MONTHLY;INTERVAL=5;BYMONTHDAY=15"), from, to), [15]);
        // yearly: the date, 29 February only in leap years, the 4th Thursday of November
        assert_eq!(days_of(&of("20001126T100000", "FREQ=YEARLY"), from, to), [26]);
        let leap = of("20240229T100000", "FREQ=YEARLY");
        assert_eq!((rows(&leap, day(2025, 1, 1), day(2027, 12, 31)).len(), days_of(&leap, day(2028, 2, 1), day(2028, 3, 1))), (0, vec![29]));
        assert_eq!(days_of(&of("20201126T100000", "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH"), from, to), [26]);
        // a rule with a part that is not read shows where it starts and nowhere else
        for odd in ["FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO", "FREQ=HOURLY", "FREQ=WEEKLY;BYDAY=2TU", "FREQ=DAILY;INTERVAL=0", "FREQ=YEARLY;BYDAY=4TH;BYMONTHDAY=3", "INTERVAL=2"] {
            assert_eq!(days_of(&of("20261105T100000", odd), from, to), [5], "{odd}");
        }
    }

    #[test]
    fn excluded_moved_and_cancelled_occurrences() {
        let (from, to) = (day(2026, 11, 23), day(2026, 11, 29));
        let series = "UID:s\nDTSTART;TZID=Europe/Berlin:20261123T100000\nDURATION:PT1H\nRRULE:FREQ=DAILY\nSUMMARY:daily";
        // an excluded day, in the zone of the series and in UTC
        let c = cal(&ev(&format!("{series}\nEXDATE;TZID=Europe/Berlin:20261124T100000,20261125T100000\nEXDATE:20261127T090000Z")));
        assert_eq!(days_of(&c, from, to), [23, 26, 28, 29]);
        // one occurrence moved to the evening, one cancelled
        let c = cal(&[
            ev(series),
            ev("UID:s\nRECURRENCE-ID;TZID=Europe/Berlin:20261124T100000\nDTSTART;TZID=Europe/Berlin:20261124T180000\nDURATION:PT1H\nSUMMARY:moved"),
            ev("UID:s\nRECURRENCE-ID:20261126T090000Z\nDTSTART:20261126T090000Z\nSTATUS:CANCELLED\nSUMMARY:daily"),
        ]
        .concat());
        let got: Vec<_> = rows(&c, from, to).into_iter().map(|r| (r.0, r.1)).collect();
        let at = |d: i64, t: &str| (d, t.to_string());
        assert_eq!(got, [at(23, "09:00-10:00"), at(24, "17:00-18:00"), at(25, "09:00-10:00"), at(27, "09:00-10:00"), at(28, "09:00-10:00"), at(29, "09:00-10:00")]);
        // an all-day series with a day left out; a cancelled event is not shown at all
        let c = cal(&[ev("UID:d\nDTSTART;VALUE=DATE:20261123\nRRULE:FREQ=DAILY;COUNT=4\nEXDATE;VALUE=DATE:20261124\nSUMMARY:d"), ev("UID:x\nDTSTART:20261123T100000Z\nSTATUS:CANCELLED\nSUMMARY:x")].concat());
        assert_eq!(days_of(&c, from, to), [23, 25, 26]);
        // COUNT counts the excluded ones too
        let c = cal(&ev("UID:n\nDTSTART:20261123T100000Z\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20261123T100000Z\nSUMMARY:n"));
        assert_eq!(days_of(&c, from, to), [24, 25]);
    }

    #[test]
    fn an_event_over_midnight_is_a_row_on_each_of_its_days() {
        let c = cal(&ev("DTSTART:20261126T220000Z\nDTEND:20261128T020000Z\nSUMMARY:night"));
        let at = |d: i64, t: &str| (d, t.to_string(), "night".to_string());
        assert_eq!(rows(&c, day(2026, 11, 25), day(2026, 11, 30)), [at(26, "22:00-24:00"), at(27, "all"), at(28, "00:00-02:00")]);
        // only the part in the range; one that ends at midnight stays on its day
        assert_eq!(rows(&c, day(2026, 11, 27), day(2026, 11, 27)), [at(27, "all")]);
        let c = cal(&ev("DTSTART:20261126T220000Z\nDTEND:20261127T000000Z\nSUMMARY:night"));
        assert_eq!(rows(&c, day(2026, 11, 25), day(2026, 11, 30)), [at(26, "22:00-24:00")]);
        // an end before the start is no length
        let c = cal(&ev("DTSTART:20261126T220000Z\nDTEND:20261126T210000Z\nSUMMARY:night"));
        assert_eq!(rows(&c, day(2026, 11, 25), day(2026, 11, 30)), [at(26, "22:00-22:00")]);
    }

    #[test]
    fn only_the_range_is_worked_out() {
        // a daily event since 1970 seen sixty years on: the rule is entered at the range, not walked from its start
        let c = cal(&ev("DTSTART:19700101T100000Z\nRRULE:FREQ=DAILY\nSUMMARY:old"));
        let mut budget = BUDGET;
        let got = expand(&c, day(2030, 5, 1), day(2030, 5, 7), &Sys::viewing("UTC"), &mut budget);
        assert_eq!(got.len(), 7);
        assert!(BUDGET - budget < 40, "{}", BUDGET - budget);
        for rule in ["FREQ=WEEKLY;BYDAY=MO", "FREQ=MONTHLY", "FREQ=YEARLY;INTERVAL=3"] {
            let c = cal(&ev(&format!("DTSTART:19700105T100000Z\nRRULE:{rule}\nSUMMARY:old")));
            let mut budget = BUDGET;
            expand(&c, day(2099, 1, 1), day(2099, 2, 11), &Sys::viewing("UTC"), &mut budget);
            assert!(BUDGET - budget < 40, "{rule}: {}", BUDGET - budget);
        }
        // nothing before the first start, nothing after the last
        let c = cal(&ev("DTSTART:20261126T100000Z\nRRULE:FREQ=DAILY;COUNT=2\nSUMMARY:two"));
        assert!(rows(&c, day(2026, 11, 1), day(2026, 11, 25)).is_empty() && rows(&c, day(2026, 11, 28), day(2027, 1, 1)).is_empty());
        // when the budget is spent the rest is left out, and nothing hangs
        let many = cal(&(0..200).map(|i| ev(&format!("UID:{i}\nDTSTART:19700101T100000Z\nRRULE:FREQ=DAILY;COUNT=4000000000\nSUMMARY:c"))).collect::<String>());
        let mut budget = 50_000;
        let got = expand(&many, day(2099, 1, 1), day(2099, 1, 2), &Sys::viewing("UTC"), &mut budget);
        assert!(budget == 0 && got.len() <= 4);
    }

    #[test]
    fn a_broken_feed_is_read_as_far_as_it_makes_sense() {
        // not a calendar at all
        for text in ["", "<html><body>404</body></html>", "BEGIN:VEVENT\nDTSTART:20261126\nEND:VEVENT", "\u{feff}\0\0\0"] {
            assert_eq!(parse(text), None, "{text:?}");
        }
        // events without a start, with dates that are no dates, cut in the middle
        let bad = [
            "SUMMARY:no start",
            "DTSTART:2026112\nSUMMARY:short",
            "DTSTART:20261326T100000Z\nSUMMARY:month 13",
            "DTSTART:20260230\nSUMMARY:30 February",
            "DTSTART:20261126T250000\nSUMMARY:hour 25",
            "DTSTART:20261126X100000\nSUMMARY:no T",
            "DTSTART:99991126\nSUMMARY:far",
            "DTSTART:+0261126\nSUMMARY:sign",
            "DTSTART:２０２６１１２６\nSUMMARY:wide digits",
            "DTSTART",
            ":",
            ";;;===:::",
        ];
        let text = bad.iter().map(|p| ev(p)).collect::<String>();
        assert_eq!(cal(&text), []);
        // what is fine next to them is kept; an event the feed ends in is not
        let c = cal(&format!("{text}{}BEGIN:VEVENT\nDTSTART:20261127\nSUMMARY:cut", ev("DTSTART:20261126\nRRULE:FREQ=\nEXDATE:,,x,\nDURATION:PT\nSUMMARY:ok")));
        assert_eq!(rows(&c, day(2026, 11, 1), day(2026, 11, 30)), [(26, "all".to_string(), "ok".to_string())]);
        // no more events are kept than a feed may have, and no end of the numbers breaks the arithmetic
        let c = cal(&ev("DTSTART:20261126\nSUMMARY:e").repeat(MAX_EVENTS + 10));
        assert_eq!(c.len(), MAX_EVENTS);
        let c = cal(&ev("DTSTART:21001231T235900Z\nDURATION:P99999999W\nRRULE:FREQ=YEARLY;INTERVAL=1000;COUNT=4294967295\nSUMMARY:edge"));
        assert_eq!(rows(&c, day(2100, 12, 31), day(2101, 1, 5)).len(), 6);
        // bytes that are no text at all
        let noise: Vec<u8> = (0..4000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let _ = parse(&String::from_utf8_lossy(&noise));
        let _ = parse(&format!("BEGIN:VCALENDAR\n{}", String::from_utf8_lossy(&noise)));
    }
}
