//! The calendar panel (the clock on the bar): the big clock and the date, a month card (title, "Today", arrows, a week from
//! Monday, six rows of days with today in the accent circle, the picked day in a ring and a dot on days with reminders) and the
//! card of the picked day's reminders (`reminders`): the list, and a line where one is typed («15:30 call mom»). Dense glass, radius 22, `qsIn` from the bottom right corner, 380 px wide, against the right edge of the screen.
//! Above it, 10 px apart on a glass of its own, stands the notification centre ([`super::notice::Centre`]); the two are one
//! window (the column of the mockup) whose box is both cards.
//!
//! The month changes at once, like in the mockup (it animates nothing but the hover and the fill of the day circles). The
//! names of days and months and the clock come from Windows' own locale; the panel's own words from the interface language.

use super::anim::{EASE, SNAP};
use super::gfx::{Align, Canvas, Font, Gfx, Rect, Rgba};
use super::notice::Centre;
use super::panel::{Along, Button, Content, Cx, Dir, Entry, Frame, Id, Look, Mods, Origin, Place, Pose, Shadow};
use crate::alarms::days_from_civil;
use crate::calendars;
use crate::reminders::{self, MAX_TEXT, Reminder, State};
use winrust_common::style::{Side, pal};
use winrust_ui::widgets::field::{self, FieldStyle};
use winrust_ui::widgets::field_model::{Clip, Ev, TextField};

const W: f32 = 380.0;
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const COL: f32 = 48.0;
const CELL: f32 = 34.0;
const CLOCK_H: f32 = 34.0;
const HEAD_H: f32 = 8.0 + CLOCK_H + 2.0 + 17.0 + 6.0;
const CARD_Y: f32 = PAD + HEAD_H + GAP;
const CARD_H: f32 = 10.0 + 32.0 + 6.0 + 26.0 + 2.0 + 6.0 * CELL + 5.0 * 2.0 + 12.0;
/// The reminders' card: its padding and title, a row of the list (four show, the rest scroll), the line with the field, and what
/// may stand under that: an error, or the keys while a reminder is edited.
const REM_Y: f32 = CARD_Y + CARD_H + GAP;
const REM_HEAD: f32 = 12.0 + 16.0 + 8.0;
const ROW_H: f32 = 36.0;
const LIST_MAX: f32 = 4.0 * ROW_H;
const LINE_H: f32 = 40.0;
const ERR_H: f32 = 8.0 + 15.0;
const KEYS_H: f32 = 8.0 + 20.0;
/// The calendar's height without a list and without anything under the line.
const H: f32 = REM_Y + REM_HEAD + LINE_H + 12.0 + PAD;
/// The island's month alone (`CalPanel::month`): the month card with the panel's padding round it, no clock, no reminders.
const MONTH_H: f32 = CARD_H + 2.0 * PAD;
/// How far the month card is moved up when it stands alone: it begins at the padding, not under the clock.
const MONTH_UP: f32 = CARD_Y - PAD;

/// Ids from here on belong to the notification centre.
const CENTRE: i32 = 1000;
/// The gap between the two cards of the column.
const COLUMN_GAP: f32 = 10.0;
const TODAY: i32 = 50;
const PREV: i32 = 51;
const NEXT: i32 = 52;
const CHIP: i32 = 60;
const FIELD: i32 = 61;
const ADD: i32 = 63; // 62 is the field's own
/// The button that opens the calendars' settings; the timed events of the day (+ their place) and its all-day ones. They are
/// there only while a calendar is connected.
const GEAR: i32 = 64;
const EV: i32 = 100;
const ALL_DAY: i32 = 500;
/// An event's row (`.evrow`), an all-day chip (`.evday`), and how tall the list may be once it holds events.
const EV_H: f32 = 38.0;
const CHIP_H: f32 = 26.0;
const LIST_MAX_EV: f32 = 176.0;
const CALENDAR: &str = "M3.5 5h17v15.5h-17zM3.5 10h17M8 3v4M16 3v4M15.5 15.5h.01M12 15.5h.01M8.5 15.5h.01";
/// From here on two for each reminder, by its id: the row and its cross (above every key of the notification centre).
const ROW: i32 = 1 << 30;
/// The shortest the notification centre gets: its header.
const CENTRE_MIN: f32 = 52.0;
/// The calendar while the notifications are being worked with (`.calc.mini`): a smaller clock and date, and the picked day's
/// week. The button that brings the whole calendar back is `EXPAND`, and so is the rest of the small card.
const MINI_WEEK_Y: f32 = PAD + 2.0 + 24.0 + 2.0 + 16.0 + 10.0;
const MINI_WEEK_H: f32 = 8.0 + 14.0 + 2.0 + MINI_CELL + 8.0;
const MINI_CELL: f32 = 30.0;
const MINI_H: f32 = MINI_WEEK_Y + MINI_WEEK_H + PAD;
const EXPAND: i32 = 65;
/// How long the calendar takes to fold and unfold (the mockup's `.38s`).
const FOLD_MS: u32 = 380;
const CHEVRON_UP: &str = "M6 15l6-6 6 6";
const BELL: &str = "M6 16V11a6 6 0 1 1 12 0v5l1.5 2h-15zM10 20.5a2 2 0 0 0 4 0";

const INK: Rgba = Rgba::css(236, 238, 244, 1.0);
const DIM: Rgba = Rgba::css(163, 169, 184, 1.0);
const WEEKEND: Rgba = Rgba::css(138, 144, 162, 1.0);
const OTHER_MONTH: Rgba = Rgba::css(111, 116, 134, 1.0);
const DANGER: Rgba = Rgba::pair(0xff8a8f, 0xc8333a);
/// Text on an accent fill (the design's `onA`): ink on the dark style, white on the light one.
const ON_ACCENT: Rgba = Rgba::pair(0x0b1220, 0xffffff);

const CHEVRON_LEFT: &str = "M15 6l-6 6 6 6";
const CHEVRON_RIGHT: &str = "M9 6l6 6-6 6";
const CROSS: &str = "M6 6l12 12M18 6L6 18";
const PLUS: &str = "M12 5v14M5 12h14";
const TICK: &str = "M5 12.5l4.5 4.5L19 7.5";
const WARN: &str = "M12 8v5M12 16.5h.01M10.3 3.9L2.5 17.5a2 2 0 0 0 1.7 3h15.6a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z";

/// A calendar day.
pub type Date = (i32, i32, i32);

/// What the clock says now: today's date and the time as Windows writes it.
pub struct Now {
    pub date: Date,
    pub time: String,
    /// The minute of the day.
    pub min: i32,
    /// The clock of the notifications (`GetTickCount64`), ms.
    pub tick: u64,
}

/// Days in month `m` (1..=12) of year `y`.
fn days_in(y: i32, m: i32) -> i32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Day of the week, Monday = 0.
fn weekday((y, m, d): Date) -> i32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d) % 7 + 6) % 7
}

/// The month `n` months from `(y, m)`.
fn shift(y: i32, m: i32, n: i32) -> (i32, i32) {
    let i = y * 12 + (m - 1) + n;
    (i.div_euclid(12), i.rem_euclid(12) + 1)
}

/// The day in cell `i` (0..42) of the month `(y, m)`'s grid: a week from Monday, the neighbours' days around the month.
fn cell((y, m): (i32, i32), i: i32) -> Date {
    let off = i - weekday((y, m, 1));
    let dim = days_in(y, m);
    if off < 0 {
        let (py, pm) = shift(y, m, -1);
        (py, pm, days_in(py, pm) + off + 1)
    } else if off >= dim {
        let (ny, nm) = shift(y, m, 1);
        (ny, nm, off - dim + 1)
    } else {
        (y, m, off + 1)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Windows' locale

mod locale {
    use super::Date;
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::Globalization::{GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx};
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;

    const DATE_YEARMONTH: u32 = 8;
    const TIME_NOSECONDS: u32 = 2;
    const LOCALE_SMONTHDAY: u32 = 0x78;

    fn text(f: impl FnOnce(*mut u16, i32) -> i32) -> String {
        let mut b = [0u16; 96];
        let n = f(b.as_mut_ptr(), b.len() as i32);
        String::from_utf16_lossy(&b[..(n.max(1) as usize - 1).min(b.len())])
    }

    use winrust_common::wide;

    fn st((y, m, d): Date) -> SYSTEMTIME {
        SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDayOfWeek: 0, wDay: d as u16, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 }
    }

    /// The date written by `pattern` in the user's locale (`None`: the format `flags` asks for).
    fn date(d: Date, flags: u32, pattern: Option<&str>) -> String {
        let (t, p) = (st(d), pattern.map(wide));
        // SAFETY: a null locale name is the user's default; `t` and `p` outlive the call and the buffer is the one given.
        text(|b, n| unsafe { GetDateFormatEx(std::ptr::null(), flags, &t, p.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()), b, n, std::ptr::null()) })
    }

    fn capital(s: String) -> String {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }

    /// "November 2026".
    pub fn month_title((y, m): (i32, i32)) -> String {
        capital(date((y, m, 1), DATE_YEARMONTH, None))
    }

    /// "Thursday, November 26": the weekday and the locale's month and day ("26 ноября", "11月26日 木曜日").
    pub fn day_title(d: Date) -> String {
        // SAFETY: a null locale name is the user's default; the buffer is the one given.
        let md = text(|b, n| unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_SMONTHDAY, b, n) });
        let md = if md.is_empty() { "MMMM d".to_string() } else { md };
        let pattern = if md.contains('月') { format!("{md} dddd") } else { format!("dddd, {md}") };
        capital(date(d, 0, Some(&pattern)))
    }

    /// "November 26", "26 ноября", "11月26日".
    pub fn month_day(d: Date) -> String {
        // SAFETY: a null locale name is the user's default; the buffer is the one given.
        let md = text(|b, n| unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_SMONTHDAY, b, n) });
        date(d, 0, Some(if md.is_empty() { "MMMM d" } else { &md }))
    }

    /// Two letters of a weekday's short name, Monday first: "Mo", "Пн", "月".
    pub fn weekdays() -> [String; 7] {
        // 2024-01-01 was a Monday
        std::array::from_fn(|i| capital(date((2024, 1, 1 + i as i32), 0, Some("ddd"))).chars().take(2).collect())
    }

    /// The time as the bar writes it (the user's format, no seconds).
    pub fn clock(h: u16, m: u16) -> String {
        let t = SYSTEMTIME { wYear: 2000, wMonth: 1, wDayOfWeek: 0, wDay: 1, wHour: h, wMinute: m, wSecond: 0, wMilliseconds: 0 };
        // SAFETY: a null locale name is the user's default; the buffer is the one given.
        text(|b, n| unsafe { GetTimeFormatEx(std::ptr::null(), TIME_NOSECONDS, &t, std::ptr::null(), b, n) })
    }

    /// Today's date and the time now.
    pub fn now() -> super::Now {
        let mut t = SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
        // SAFETY: fills a local.
        unsafe { GetLocalTime(&mut t) };
        // SAFETY: a plain clock read.
        let tick = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
        super::Now { date: (i32::from(t.wYear), i32::from(t.wMonth), i32::from(t.wDay)), time: clock(t.wHour, t.wMinute), min: i32::from(t.wHour) * 60 + i32::from(t.wMinute), tick }
    }
}

/// A day without its weekday, as the user's locale writes it (the card of a reminder missed on another day).
pub(crate) fn month_day((y, m, d): (i64, i64, i64)) -> String {
    locale::month_day((y as i32, m as i32, d as i32))
}

/// The clock and the date from the machine.
#[must_use]
pub fn system_now() -> Now {
    locale::now()
}

// ---------------------------------------------------------------------------------------------------------------------

/// A date as the reminders count days.
fn day_no((y, m, d): Date) -> i64 {
    days_from_civil(i64::from(y), i64::from(m), i64::from(d))
}

/// The clipboard of the field: the panels' host does not carry out `Cx`'s clipboard requests, so it is used directly.
struct PanelClip;

impl Clip for PanelClip {
    fn get(&mut self) -> Option<String> {
        winrust_ui::window::clipboard_text(super::panel::hwnd() as _)
    }
    fn set(&mut self, text: &str) {
        winrust_ui::window::set_clipboard_text(super::panel::hwnd() as _, text);
    }
}

/// Alt is down: with Ctrl that is AltGr, and the key is a letter (ą, €), not a shortcut.
fn alt_down() -> bool {
    // SAFETY: reading the keyboard state.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x12) < 0 }
}

pub struct CalPanel {
    now: fn() -> Now,
    side: Side,
    /// The month on show.
    view: (i32, i32),
    /// The picked day.
    sel: Date,
    weekdays: [String; 7],
    /// Titles are asked from Windows once per month and day, not once per frame.
    title: Option<((i32, i32), String)>,
    day: Option<(Date, String)>,
    /// How wide the "Today" button is in the current language.
    today_w: f32,
    centre: Centre,
    /// Height of the centre's card, and where the calendar's card begins.
    centre_h: f32,
    /// Height of the calendar's card, and of the part of the list that shows.
    h: f32,
    list_h: f32,
    /// The notifications have been touched: the calendar is folded to its week, and they have the room (until the calendar is
    /// clicked). Whether it is folded now (there must be notifications), how tall the whole one would be, and the fold in
    /// progress: since when, and from what height.
    touched: bool,
    mini: bool,
    full_h: f32,
    fold: Option<(u64, f32)>,
    /// The room the whole column has.
    room: f32,
    /// The picked day's reminders, and the days that have any; read before every frame.
    rows: Vec<Reminder>,
    marked: std::collections::HashSet<i64>,
    /// A calendar is connected: the day's timed events and its all-day ones (each with its chip, laid out under the head).
    linked: bool,
    evs: Vec<calendars::Item>,
    all_day: Vec<(calendars::Item, Rect)>,
    chips_h: f32,
    /// The list from top to bottom: an event (true) or a reminder, its place among its kind, where its row begins and how tall
    /// it is. Without events it is the reminders, 36 px each, as ever.
    order: Vec<(bool, usize, f32, f32)>,
    /// How far the list is scrolled (the arrow keys move it too, and `nav` only looks).
    scroll: std::cell::Cell<f32>,
    /// The line that is typed, and whether the keys go to it.
    tf: TextField,
    focus: bool,
    /// Where the pointer went down in the field: a drag selects once it has moved from there.
    press_x: Option<f32>,
    /// The time set with the chip (minutes); `None`: the usual one for the day. A typed time wins over it.
    set_min: Option<i32>,
    /// The reminder being changed.
    edit: Option<u32>,
    err: Option<&'static str>,
    /// How wide the chip with the time is.
    chip_w: f32,
    /// The time of the last frame, for what a click needs to know.
    t: u64,
    /// The month alone, opened from the island's date: where its top left corner is (device pixels), no clock, no reminders, no centre.
    month: Option<(i32, i32)>,
}

impl CalPanel {
    /// `room` is the height the whole column may take: the notification centre gives way to the calendar.
    #[must_use]
    pub fn new(now: fn() -> Now, side: Side, room: f32) -> Self {
        let today = now().date;
        let mut me = Self {
            now,
            side,
            view: (today.0, today.1),
            sel: today,
            weekdays: locale::weekdays(),
            title: None,
            day: None,
            today_w: 56.0,
            centre: Centre::new(room - COLUMN_GAP - H),
            centre_h: 0.0,
            h: H,
            list_h: 0.0,
            touched: false,
            mini: false,
            full_h: H,
            fold: None,
            room,
            rows: Vec::new(),
            marked: std::collections::HashSet::new(),
            linked: false,
            evs: Vec::new(),
            all_day: Vec::new(),
            chips_h: 0.0,
            order: Vec::new(),
            scroll: std::cell::Cell::new(0.0),
            tf: TextField::new(),
            focus: false,
            press_x: None,
            set_min: None,
            edit: None,
            err: None,
            chip_w: 52.0,
            t: 0,
            month: None,
        };
        me.t = (me.now)().tick;
        me
    }

    /// The month card alone, its top left corner at `at` (device pixels): what the island's date opens.
    #[must_use]
    pub fn month(now: fn() -> Now, side: Side, at: (i32, i32)) -> Self {
        Self { month: Some(at), ..Self::new(now, side, H + COLUMN_GAP + CENTRE_MIN) }
    }

    /// The width of the island's month in device pixels at `scale`, for centring it.
    #[must_use]
    pub fn month_width(scale: f32) -> i32 {
        (W * scale).round() as i32
    }

    /// The month on show and the picked day (for tests and the renderer).
    #[must_use]
    pub fn pick(mut self, view: (i32, i32), sel: Date) -> Self {
        self.view = view;
        self.sel = sel;
        self
    }

    /// One of the mockup's states of the reminders' card, for the renderer: `done`, `typing`, `past`, `edit`.
    #[must_use]
    pub fn in_state(mut self, state: &str) -> Self {
        self.read();
        match state {
            "typing" => {
                field::text(&mut self.tf, "18:15 Book the dentist", self.t);
                self.focus = true;
            }
            "past" => {
                self.tf.set_text("02:30 Take out the trash");
                self.focus = true;
                self.save();
            }
            "edit" => {
                if let Some(id) = self.rows.get(1).map(|r| r.id) {
                    self.start_edit(id);
                }
            }
            "compact" => self.touch(),
            "done" => {
                if let Some(id) = self.rows.first().map(|r| r.id) {
                    reminders::with(|b| b.answer(id, None));
                }
            }
            _ => {}
        }
        self
    }

    fn day_rect(i: i32) -> Rect {
        let (col, row) = ((i % 7) as f32, (i / 7) as f32);
        Rect::new(PAD + 10.0 + col * COL + (COL - CELL) / 2.0, CARD_Y + 10.0 + 32.0 + 6.0 + 26.0 + 2.0 + row * (CELL + 2.0), CELL, CELL)
    }

    /// The buttons of the month card's header, from the right: next, previous (32 each, 2 apart), "Today".
    fn button(&self, id: i32) -> Rect {
        let right = PAD + 10.0 + 336.0 - 2.0;
        let y = CARD_Y + 10.0;
        match id {
            NEXT => Rect::new(right - 32.0, y, 32.0, 32.0),
            PREV => Rect::new(right - 66.0, y, 32.0, 32.0),
            _ => Rect::new(right - 68.0 - self.today_w, y, self.today_w, 32.0),
        }
    }
}

impl Content for CalPanel {
    fn id(&self) -> Id {
        // its own id: the bar's clock does not light for it, and a click on the clock opens the whole calendar in its place
        if self.month.is_some() { Id::Month } else { Id::Cal }
    }

    fn look(&self) -> Look {
        Look::dense(22.0, Shadow { dy: 30.0, blur: 80.0, color: Rgba::css(4, 6, 20, 0.65) })
    }

    fn entry(&self) -> Entry {
        if self.month.is_some() {
            // it hangs under the island: it opens downward from its top middle
            return Entry { from: Pose { opacity: 0.0, dx: 0.0, dy: -8.0, k: 0.97, clip: None }, dur: 260, ease: SNAP, origin: Origin::Frac(0.5, 0.0) };
        }
        Entry { origin: if self.side == Side::Bottom { Origin::Frac(1.0, 1.0) } else { Origin::Button }, ..Entry::pop() }
    }

    fn place(&self) -> Place {
        match self.month {
            Some((x, y)) => Place { along: Along::Abs(x, y), gap: 0.0 },
            None => Place { along: Along::ScreenEnd, ..Place::default() },
        }
    }

    fn size(&mut self, g: &mut Gfx) -> (f32, f32) {
        if self.month.is_some() {
            self.read();
            return (W, MONTH_H);
        }
        let now = (self.now)().tick;
        self.lay_out(g, now)
    }

    fn max_size(&mut self, _g: &mut Gfx) -> Option<(f32, f32)> {
        Some(if self.month.is_some() { (W, MONTH_H) } else { (W, self.room) })
    }

    /// The column's height follows the notification centre's and the picked day's list.
    fn resized(&mut self, g: &mut Gfx, now: u64) -> Option<(f32, f32)> {
        self.t = now;
        if self.month.is_some() {
            return None; // the month never changes its size
        }
        let before = (self.centre_h, self.h);
        let size = self.lay_out(g, now);
        ((self.centre_h - before.0).abs() > 0.01 || (self.h - before.1).abs() > 0.01).then_some(size)
    }

    fn cards(&self) -> Vec<Rect> {
        if self.month.is_some() {
            return vec![Rect::new(0.0, 0.0, W, MONTH_H)];
        }
        vec![Rect::new(0.0, 0.0, W, self.centre_h), Rect::new(0.0, self.centre_h + COLUMN_GAP, W, self.h)]
    }

    fn pulse(&self) -> u32 {
        if self.typing() { 500 } else { 1000 }
    }

    fn animating(&self, now: u64) -> bool {
        self.month.is_none() && (self.centre.animating(now) || self.fold.is_some())
    }

    fn typing(&self) -> bool {
        self.focus || self.centre.typing()
    }

    fn text(&mut self, ch: char, _cx: &mut Cx) {
        if !self.focus {
            self.centre.text(ch);
        } else if !ch.is_control() {
            field::text(&mut self.tf, ch.encode_utf8(&mut [0; 4]), self.t);
            self.edited();
        }
    }

    /// The field's keys. Up, Down and Tab leave the field for the list and the days.
    fn key(&mut self, vk: u32, cx: &mut Cx) -> bool {
        if !self.focus {
            return false;
        }
        match self.tf.key(vk, cx.mods, alt_down(), self.t, &mut PanelClip) {
            Ev::Enter => self.save(),
            Ev::Esc => return false,
            Ev::Edited => self.edited(),
            Ev::Used | Ev::Moved => {}
            Ev::Ignored => {
                self.focus = !matches!(vk, 0x09 | 0x26 | 0x28);
                return self.focus;
            }
        }
        true
    }

    /// The first Esc clears the line (and leaves the edit), the next one closes the panel.
    fn escape(&mut self) -> bool {
        if self.centre.escape() {
            return true;
        }
        let busy = !self.tf.text.is_empty() || self.edit.is_some();
        if busy {
            self.clear_line();
        }
        busy
    }

    fn enter(&mut self, hover: Option<i32>, _mods: Mods, cx: &mut Cx) {
        if self.centre.typing() {
            self.centre.enter(self.t, cx);
        } else if let Some(id) = hover {
            self.click(id, Button::Left, cx);
        }
    }

    fn wheel(&mut self, x: f32, y: f32, up: bool) {
        if self.month.is_some() {
            return;
        }
        if y < self.centre_h {
            self.centre.wheel(up);
            return;
        }
        let y = y - self.centre_h - COLUMN_GAP;
        if self.mini {
            return;
        }
        if self.chip().contains(x, y) {
            self.bump(if up { 15 } else { -15 });
        } else if self.list().contains(x, y) {
            self.scroll_to(self.scroll.get() + if up { -ROW_H } else { ROW_H });
        }
    }

    fn tip(&self, id: i32) -> Option<(String, Rect)> {
        if self.month.is_some() {
            return None;
        }
        if !Self::of_centre(id) {
            let top = self.centre_h + COLUMN_GAP;
            return self.tip_event(id).or_else(|| self.tip_calendar(id).map(|(s, r)| (s.to_string(), r))).map(|(s, r)| (s, r.shift(0.0, top)));
        }
        self.centre.tip(id - CENTRE)
    }

    fn tip_at_item(&self, id: i32) -> bool {
        !Self::of_centre(id)
    }

    fn draw(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let now = f.now;
        let hover = f.hover.filter(|&h| Self::of_centre(h)).map(|h| h - CENTRE);
        // the panels name no items; the field does, and where its caret is
        f.mo.hits.clear();
        f.mo.hits.focus = self.focus.then_some(FIELD);
        f.mo.active = true;
        if self.month.is_some() {
            c.transformed(0.0, 0.0, 1.0, 0.0, -MONTH_UP, |c| self.draw_calendar(c, f));
            return;
        }
        self.centre.draw(c, f, hover, now);
        let top = self.centre_h + COLUMN_GAP;
        let h = self.h;
        c.transformed(0.0, 0.0, 1.0, 0.0, top, |c| {
            // (clipped: while it folds, the card is shorter than what is drawn on it)
            c.clipped(Rect::new(0.0, 0.0, W, h), |c| if self.mini { self.draw_mini(c, f) } else { self.draw_calendar(c, f) });
        });
        f.mo.hits.caret = f.mo.hits.caret.map(|r| r.shift(0.0, top));
    }

    fn hit(&self, x: f32, y: f32) -> Option<i32> {
        if self.month.is_some() {
            return self.hit_calendar(x, y + MONTH_UP).filter(|&i| i < 42 || [TODAY, PREV, NEXT].contains(&i));
        }
        if y < self.centre_h {
            return self.centre.hit(x, y).map(|i| i + CENTRE);
        }
        self.hit_calendar(x, y - self.centre_h - COLUMN_GAP)
    }

    fn click(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if Self::of_centre(id) {
            self.touch();
            self.centre.click(id - CENTRE, b, self.t, cx);
        } else if self.mini {
            // a click anywhere on the small card brings the whole calendar back; on a day, with that day picked
            if b == Button::Left {
                self.touched = false;
                if id < 42 {
                    self.pick_day(cell(self.view, id));
                }
            }
        } else {
            self.click_calendar(id, b, cx);
        }
    }

    fn drag(&mut self, id: i32, x: f32, _y: f32) {
        if id == FIELD && self.press_x.is_some_and(|p| (p - x).abs() > 3.0) {
            self.press_x = Some(f32::MIN); // from now on every move counts
            self.tf.mouse_drag(x, self.t);
        }
    }

    fn release(&mut self, id: i32) {
        if id == FIELD {
            self.press_x = None;
            self.tf.mouse_up();
        }
    }

    fn nav(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        let to = self.nav_calendar(from, dir);
        // the month alone has no list and no line under its days: the arrows stay on the days
        if self.month.is_some() { to.filter(|&i| i < 42 || [TODAY, PREV, NEXT].contains(&i)).or(from) } else { to }
    }
}

impl CalPanel {
    /// Lays both cards out and returns the column's box: the calendar is as tall as the day's reminders need, the centre has what is
    /// left. On a screen too short for both the list shows fewer rows.
    fn lay_out(&mut self, g: &mut Gfx, now: u64) -> (f32, f32) {
        self.read();
        // the all-day chips wrap under the head, 6 px apart
        let (left, right) = (PAD + 12.0, W - PAD - 12.0);
        let (mut x, mut y) = (left, 0.0);
        for (it, r) in &mut self.all_day {
            let w = (7.0 + 7.0 + g.measure(&it.text, Font::new(12.0, 500)).ceil() + 8.0 + 10.0).min(right - left);
            if x > left && x + w > right {
                (x, y) = (left, y + CHIP_H + 6.0);
            }
            *r = Rect::new(x, REM_Y + REM_HEAD + y, w, CHIP_H);
            x += w + 6.0;
        }
        self.chips_h = if self.all_day.is_empty() { 0.0 } else { y + CHIP_H + 8.0 };
        let fixed = H + self.chips_h + if self.err.is_some() { ERR_H } else if self.edit.is_some() { KEYS_H } else { 0.0 };
        let spare = (self.room - COLUMN_GAP - CENTRE_MIN - fixed - 8.0).max(ROW_H);
        self.list_h = self.total().min(if self.evs.is_empty() { LIST_MAX } else { LIST_MAX_EV }).min(spare);
        self.full_h = fixed + if self.order.is_empty() { 0.0 } else { self.list_h + 8.0 };
        // folded while the notifications are worked with; when the last one goes the calendar unfolds by itself
        let mini = self.touched && self.centre.any();
        if mini != std::mem::replace(&mut self.mini, mini) {
            self.fold = Some((now, self.h));
        }
        let target = if mini { MINI_H } else { self.full_h };
        let ms = super::anim::timing(winrust_common::style::anim(), FOLD_MS, 0).0;
        self.h = match self.fold {
            Some((since, from)) if now.saturating_sub(since) < u64::from(ms) => from + (target - from) * SNAP.ease(now.saturating_sub(since) as f32 / ms as f32),
            _ => {
                self.fold = None;
                target
            }
        };
        self.scroll_to(self.scroll.get());
        self.centre.set_room(self.room - COLUMN_GAP - self.h);
        self.centre_h = self.centre.relayout(g, now);
        (W, self.centre_h + COLUMN_GAP + self.h)
    }

    /// The reminders as the store has them now (one may have rung since the last frame).
    fn read(&mut self) {
        let day = day_no(self.sel);
        (self.rows, self.marked) = reminders::with(|b| (b.on(day), b.items.iter().map(|r| r.day).collect()));
        // the events of the connected calendars: the days of the month on show that have any, and the picked day's own
        self.linked = self.month.is_none() && calendars::connected();
        self.evs.clear();
        self.all_day.clear();
        if self.linked {
            self.marked.extend(calendars::range(day_no(cell(self.view, 0)), day_no(cell(self.view, 41))).iter().map(|i| i.day));
            for it in calendars::range(day, day).iter() {
                if it.all_day { self.all_day.push((it.clone(), Rect::default())) } else { self.evs.push(it.clone()) }
            }
        }
        // by time, an event before a reminder of the same minute
        let mut order: Vec<(bool, usize, i32)> = (0..self.evs.len()).map(|i| (true, i, self.evs[i].start)).chain((0..self.rows.len()).map(|i| (false, i, self.rows[i].min))).collect();
        order.sort_by_key(|&(ev, _, at)| (at, !ev));
        let mut y = 0.0;
        self.order = order
            .into_iter()
            .map(|(ev, i, _)| {
                let h = if ev { EV_H } else { ROW_H };
                y += h;
                (ev, i, y - h, h)
            })
            .collect();
    }

    /// How tall the whole list is.
    fn total(&self) -> f32 {
        self.order.last().map_or(0.0, |o| o.2 + o.3)
    }

    /// Where row `i` of the events (`true`) or of the reminders begins in the list, and its height.
    fn spot(&self, ev: bool, i: usize) -> (f32, f32) {
        self.order.iter().find(|o| (o.0, o.1) == (ev, i)).map_or((0.0, ROW_H), |o| (o.2, o.3))
    }

    /// Row `j` of the day's timed events.
    fn ev_row(&self, j: usize) -> Rect {
        let (l, (y, h)) = (self.list(), self.spot(true, j));
        Rect::new(l.x, l.y + y - self.scroll.get(), if self.total() > self.list_h + 0.5 { l.w - 8.0 } else { l.w }, h)
    }

    /// The notifications were clicked: the calendar folds, on the picked day's week.
    fn touch(&mut self) {
        if self.month.is_none() {
            (self.touched, self.focus) = (true, false);
            self.view = (self.sel.0, self.sel.1);
        }
    }

    /// The days of the month grid that make up the picked day's week.
    fn week(&self) -> std::ops::Range<i32> {
        let start = (0..42).find(|&i| cell(self.view, i) == self.sel).unwrap_or(0) / 7 * 7;
        start..start + 7
    }

    fn mini_day_rect(i: i32) -> Rect {
        let w = (W - 2.0 * PAD - 12.0) / 7.0;
        Rect::new(PAD + 6.0 + (i % 7) as f32 * w + (w - MINI_CELL) / 2.0, MINI_WEEK_Y + 8.0 + 14.0 + 2.0, MINI_CELL, MINI_CELL)
    }

    fn expand_button() -> Rect {
        Rect::new(W - PAD - 32.0, PAD + 6.0, 32.0, 32.0)
    }

    fn draw_mini(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let accent = Rgba::colorref(pal().accent);
        let now = (self.now)();
        let today = now.date;
        c.text(&now.time, Rect::new(PAD + 6.0, PAD + 2.0, 160.0, 24.0), Font::new(24.0, 600).tracking(-0.03).tabular(), INK, Align::Start);
        let date = locale::day_title(today);
        c.text_fit(&date, Rect::new(PAD + 6.0, PAD + 28.0, 170.0, 16.0), Font::new(12.5, 400), DIM, Align::Start);
        let b = Self::expand_button();
        c.fill(b, 10.0, Rgba::white(0.07 + 0.05 * f.hover(EXPAND, 140, EASE)));
        c.icon(CHEVRON_UP, (b.cx(), b.cy()), 14.0, 2.4, INK, 0.0);
        // the next reminder, so that folding the calendar does not hide it
        if let Some((time, text)) = crate::reminders::next_today() {
            let (s, font) = (format!("{time} {text}"), Font::new(12.0, 500));
            let w = (c.measure(&s, font).ceil() + 10.0 + 13.0 + 6.0 + 10.0).min(150.0);
            let chip = Rect::new(b.x - 6.0 - w, b.y + 2.0, w, 28.0);
            c.fill(chip, 14.0, Rgba::white(0.07));
            c.icon(BELL, (chip.x + 10.0 + 6.5, chip.cy()), 13.0, 2.0, accent.accent_text(), 0.0);
            c.text_fit(&s, Rect::new(chip.x + 29.0, chip.y, chip.w - 39.0, chip.h), font, INK, Align::Start);
        }
        let strip = Rect::new(PAD, MINI_WEEK_Y, W - 2.0 * PAD, MINI_WEEK_H);
        c.fill(strip, 14.0, Rgba::white(0.07));
        for i in self.week() {
            let (d, r) = (cell(self.view, i), Self::mini_day_rect(i));
            let is_today = d == today;
            c.text(&self.weekdays[(i % 7) as usize], Rect::new(r.x - 8.0, MINI_WEEK_Y + 8.0, r.w + 16.0, 14.0), Font::new(11.0, 600), WEEKEND, Align::Center);
            if is_today {
                c.circle(r.cx(), r.cy(), MINI_CELL / 2.0, accent.accent_fill());
            }
            c.circle(r.cx(), r.cy(), MINI_CELL / 2.0, Rgba::white(0.12 * f.hover(i, 200, EASE)));
            if d == self.sel && !is_today {
                c.ring(r, MINI_CELL / 2.0, 2.0, accent);
            }
            let ink = if is_today { ON_ACCENT } else if i % 7 > 4 { DIM } else { INK };
            c.text(&d.2.to_string(), r, Font::new(12.5, if is_today { 600 } else { 500 }).tabular(), ink, Align::Center);
            if self.marked.contains(&day_no(d)) {
                c.circle(r.cx(), r.y + r.h - 4.0, 2.0, if is_today { ON_ACCENT } else { accent });
            }
        }
    }

    fn gear(&self) -> Rect {
        Rect::new(W - PAD - 12.0 - 26.0, REM_Y + 12.0 - 5.0, 26.0, 26.0)
    }

    const fn of_centre(id: i32) -> bool {
        id >= CENTRE && id < ROW
    }

    // -- the picked day's reminders

    fn list(&self) -> Rect {
        Rect::new(PAD + 8.0, REM_Y + REM_HEAD + self.chips_h, W - 2.0 * PAD - 16.0, self.list_h)
    }

    fn scroll_to(&self, y: f32) {
        self.scroll.set(y.min(self.total() - self.list_h).max(0.0));
    }

    /// Row `i` of the list and its cross; a list that scrolls leaves its bar 8 px.
    fn row(&self, i: usize) -> (Rect, Rect) {
        let l = self.list();
        let w = if self.total() > self.list_h + 0.5 { l.w - 8.0 } else { l.w };
        let r = Rect::new(l.x, l.y + self.spot(false, i).0 - self.scroll.get(), w, ROW_H);
        (r, Rect::new(r.x + r.w - 4.0 - 28.0, r.y + 4.0, 28.0, 28.0))
    }

    fn line(&self) -> Rect {
        let y = REM_Y + REM_HEAD + self.chips_h + if self.order.is_empty() { 0.0 } else { self.list_h + 8.0 };
        Rect::new(PAD + 12.0, y, W - 2.0 * PAD - 24.0, LINE_H)
    }

    fn chip(&self) -> Rect {
        let l = self.line();
        Rect::new(l.x + 4.0, l.y + 4.0, self.chip_w, 32.0)
    }

    fn add_button(&self) -> Rect {
        let l = self.line();
        Rect::new(l.x + l.w - 4.0 - 32.0, l.y + 4.0, 32.0, 32.0)
    }

    fn field_rect(&self) -> Rect {
        let (l, c, a) = (self.line(), self.chip(), self.add_button());
        Rect::new(c.x + c.w + 8.0, l.y, a.x - 8.0 - (c.x + c.w + 8.0), l.h)
    }

    /// The time the line stands for (typed, else set with the chip, else the day's usual one) and whether it has passed.
    fn time(&self) -> (i32, bool) {
        let now = (self.now)();
        let min = reminders::parse(&self.tf.text).0.or(self.set_min).unwrap_or_else(|| reminders::default_min(self.sel == now.date, now.min));
        (min, (self.sel, min) <= (now.date, now.min))
    }

    /// The chip: a click adds a quarter of an hour, the wheel goes both ways. A typed time moves to the chip.
    fn bump(&mut self, by: i32) {
        self.set_min = Some((self.time().0 + by).rem_euclid(1440));
        if let (Some(_), text) = reminders::parse(&self.tf.text) {
            let text = text.to_string();
            self.tf.set_text(&text);
        }
        self.err = None;
    }

    /// The line was changed: no more than fits in a reminder (what is over goes from where the caret is), and the error goes.
    fn edited(&mut self) {
        while reminders::parse(&self.tf.text).1.chars().count() > MAX_TEXT && self.tf.caret > 0 {
            self.tf.backspace();
        }
        self.err = None;
    }

    fn clear_line(&mut self) {
        self.tf.set_text("");
        (self.err, self.edit, self.set_min) = (None, None, None);
    }

    fn start_edit(&mut self, id: u32) {
        let Some(r) = self.rows.iter().find(|r| r.id == id) else { return };
        self.tf.set_text(&format!("{} {}", reminders::hhmm(r.min), r.text));
        field::text(&mut self.tf, "", self.t); // the caret starts visible
        (self.err, self.edit, self.set_min, self.focus) = (None, Some(id), None, true);
    }

    /// Enter, the plus, the tick: the line becomes a reminder, or says why it does not.
    fn save(&mut self) {
        let (min, past) = self.time();
        let text = reminders::parse(&self.tf.text).1.to_string();
        if text.is_empty() {
            self.err = Some(t!("Напишите, о чём напомнить", "Type what to remind you about", ja: "内容を入力してください", pt: "Escreva o lembrete", zh: "请输入提醒内容"));
        } else if past {
            self.err = Some(t!("Это время уже прошло: выберите позже", "That time has already passed: pick a later one", ja: "その時刻は過ぎています。後の時刻を選んでください", pt: "Esse horário já passou: escolha um mais tarde", zh: "该时间已过，请选择更晚的时间"));
        } else {
            reminders::set(self.edit, day_no(self.sel), min, &text);
            self.clear_line();
            // a list that scrolls shows the new one
            self.read();
            if let Some(i) = self.rows.iter().position(|r| r.min == min && r.text == text) {
                self.show_row(i);
            }
        }
    }

    fn show_row(&self, i: usize) {
        let (y, s) = (self.spot(false, i).0, self.scroll.get());
        self.scroll_to(s.clamp((y + ROW_H - self.list_h).min(y), y));
    }

    fn draw_reminders(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, today: bool) {
        let card = Rect::new(PAD, REM_Y, W - 2.0 * PAD, self.full_h - PAD - REM_Y);
        c.fill(card, 16.0, Rgba::white(0.07));
        let name = if today { t!("Сегодня", "Today", ja: "今日", pt: "Hoje", zh: "今天").to_string() } else { locale::day_title(self.sel) };
        let count = match (self.evs.len() + self.all_day.len(), self.rows.len()) {
            (0, n) => count_text(n),
            (e, 0) => calendars::count_text(e),
            (e, n) => format!("{} \u{b7} {}", calendars::count_text(e), count_text(n)),
        };
        let small = Font::new(12.0, 400);
        let cw = c.measure(&count, small).ceil();
        // (while a calendar is connected the button to the calendars' settings has the right end of the head)
        let head = Rect::new(card.x + 16.0, card.y + 12.0, card.w - 32.0 - if self.linked { 30.0 } else { 0.0 }, 16.0);
        c.text_fit(&name, Rect::new(head.x, head.y, head.w - cw - 12.0, head.h), Font::new(13.0, 500), INK, Align::Start);
        c.text(&count, head, small, DIM, Align::End);
        if self.linked {
            let (g, hot) = (self.gear(), f.hover(GEAR, 140, EASE));
            c.fill(g, 8.0, Rgba::white(0.1 * hot));
            c.icon(CALENDAR, (g.cx(), g.cy()), 15.0, 1.9, WEEKEND.mix(INK, hot), 0.0);
        }
        // the day's all-day events: a chip each, in its calendar's colour
        for (it, r) in &self.all_day {
            let col = Rgba::hex(it.color);
            c.fill(*r, 8.0, col.alpha(0.16));
            c.circle(r.x + 8.0 + 3.5, r.cy(), 3.5, col);
            c.text_fit(&it.text, Rect::new(r.x + 22.0, r.y, r.w - 32.0, r.h), Font::new(12.0, 500), INK, Align::Start);
        }
        self.draw_list(c, f);

        // the line: the chip with the time, the field, the button
        let accent = Rgba::colorref(pal().accent);
        let (min, past) = self.time();
        let num = Font::new(13.0, 500).tabular();
        let label = reminders::hhmm(min);
        self.chip_w = c.measure(&label, num).ceil() + 16.0;
        let (line, chip, add) = (self.line(), self.chip(), self.add_button());
        c.fill(line, 10.0, Rgba::white(0.06));
        c.ring(line, 10.0, 1.0, Rgba::white(0.07));
        let lit = f.tween(FIELD, 4, f32::from(self.focus || self.err.is_some()), 160, EASE);
        c.ring(line, 10.0, 1.5, if self.err.is_some() { DANGER } else { accent }.fade(lit));
        let hot = f.hover(CHIP, 140, EASE);
        c.fill(chip, 6.0, Rgba::white(0.08 + 0.06 * hot));
        c.text(&label, chip, num, if past { DANGER } else { INK }, Align::Center);
        let fr = self.field_rect();
        if self.tf.text.is_empty() {
            let hint = t!("15:30 позвонить маме", "15:30 call mom", ja: "15:30 母に電話", pt: "15:30 ligar para a mãe", zh: "15:30 给妈妈打电话");
            c.text_fit(hint, fr, Font::new(13.0, 400), OTHER_MONTH, Align::Start);
        }
        field::field_with(c, f, FIELD, fr, &mut self.tf, "", &FieldStyle { bare: true, pad: 0.0, ..FieldStyle::INPUT });
        // `filter: brightness(1.12)` under the pointer, `scale(.92)` while it is held
        let (hot, down) = (f.hover(ADD, 140, EASE), f.tween(ADD, 1, f32::from(f.press == Some(ADD)), 120, EASE));
        let ready = f.tween(ADD, 2, if reminders::parse(&self.tf.text).1.is_empty() { 0.45 } else { 1.0 }, 160, EASE);
        c.faded(ready, |c| {
            c.transformed(add.cx(), add.cy(), 1.0 - 0.08 * down, 0.0, 0.0, |c| {
                c.fill(add, 6.0, accent.accent_fill().mix(Rgba::pure_white(1.0), 0.12 * hot));
                c.icon(if self.edit.is_some() { TICK } else { PLUS }, (add.cx(), add.cy()), 15.0, 2.4, ON_ACCENT, 0.0);
            });
        });

        // what stands under it
        let (mut x, y) = (card.x + 16.0, line.y + line.h + 8.0);
        if let Some(e) = self.err {
            c.icon(WARN, (x + 6.5, y + 7.5), 13.0, 2.2, DANGER, 0.0);
            c.text_fit(e, Rect::new(x + 21.0, y, card.w - 32.0 - 21.0, 15.0), small, DANGER, Align::Start);
        } else if self.edit.is_some() {
            let words = [
                ("Enter", t!("сохранить", "save", ja: "保存", pt: "salvar", zh: "保存")),
                ("Esc", t!("отменить правку", "cancel the edit", ja: "キャンセル", pt: "cancelar", zh: "取消")),
            ];
            for (key, what) in words {
                let kf = Font::new(11.0, 500);
                let k = Rect::new(x, y, c.measure(key, kf).ceil() + 12.0, 20.0);
                c.fill(k, 5.0, Rgba::white(0.08));
                c.ring(k, 5.0, 1.0, Rgba::white(0.08));
                c.text(key, k, kf, DIM, Align::Center);
                let w = c.measure(what, small).ceil();
                c.text(what, Rect::new(k.x + k.w + 6.0, y, w, 20.0), small, WEEKEND, Align::Start);
                x = k.x + k.w + 6.0 + w + 18.0;
            }
        }
    }

    fn draw_list(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        if self.order.is_empty() {
            return;
        }
        let list = self.list();
        // (next to events the reminders' times stand where the events' do, after the colour bar)
        let (time_x, text_x) = if self.linked { (21.0, 71.0) } else { (8.0, 60.0) };
        c.clipped(list, |c| {
            let now = (self.now)();
            for (j, e) in self.evs.iter().enumerate() {
                let row = self.ev_row(j);
                if row.y + row.h <= list.y || row.y >= list.y + list.h {
                    continue;
                }
                // one that is over today steps back
                let past = self.sel == now.date && e.end <= now.min;
                c.fill(Rect::new(row.x + 8.0, row.y + 7.0, 3.0, row.h - 14.0), 1.5, Rgba::hex(e.color));
                c.text(&reminders::hhmm(e.start), Rect::new(row.x + time_x, row.y + 4.0, 46.0, 16.0), Font::new(13.0, 500).tabular(), if past { WEEKEND } else { DIM }, Align::Start);
                c.text(&format!("\u{2013}{}", reminders::hhmm(e.end)), Rect::new(row.x + time_x, row.y + 20.0, 46.0, 14.0), Font::new(11.0, 400).tabular(), WEEKEND, Align::Start);
                let tw = row.w - 8.0 - text_x;
                c.text_fit(&e.text, Rect::new(row.x + text_x, row.y + 3.0, tw, 17.0), Font::new(13.0, 400), if past { WEEKEND } else { INK }, Align::Start);
                c.text_fit(&e.cal_name, Rect::new(row.x + text_x, row.y + 20.0, tw, 14.0), Font::new(11.0, 400), WEEKEND, Align::Start);
            }
            for (i, r) in self.rows.iter().enumerate() {
                let (row, cross) = self.row(i);
                if row.y + row.h <= list.y || row.y >= list.y + list.h {
                    continue;
                }
                let id = ROW + 2 * r.id as i32;
                let (over, edited) = (f.hover == Some(id) || f.hover == Some(id + 1), self.edit == Some(r.id));
                let hot = f.tween(id, 0, f32::from(over || edited), 140, EASE);
                let show = f.tween(id, 1, f32::from(over), 140, EASE);
                let red = f.hover(id + 1, 140, EASE);
                c.fill(row, 8.0, Rgba::white(0.07 * hot));
                if edited {
                    c.ring(row, 8.0, 1.0, Rgba::colorref(pal().accent).alpha(0.5));
                }
                let done = r.state == State::Done;
                c.text(&reminders::hhmm(r.min), Rect::new(row.x + time_x, row.y, 40.0, row.h), Font::new(13.0, 500).tabular(), if done { WEEKEND } else { DIM }, Align::Start);
                let (tr, tf, ink) = (Rect::new(row.x + text_x, row.y, cross.x - row.x - text_x, row.h), Font::new(13.0, 400), if done { WEEKEND } else { INK });
                c.text_fit(&r.text, tr, tf, ink, Align::Start);
                if done {
                    let w = c.measure(&r.text, tf).min(tr.w);
                    c.fill(Rect::new(tr.x, tr.cy() + 0.5, w, 1.0), 0.0, ink);
                }
                c.fill(cross, 8.0, Rgba::css(229, 72, 77, 0.16 * red));
                c.icon(CROSS, (cross.cx(), cross.cy()), 14.0, 2.0, WEEKEND.mix(DANGER, red).fade(show), 0.0);
            }
        });
        super::file_menu::scrollbar(c, list, self.scroll.get(), self.total());
    }

    /// The row a control belongs to, and whether it is its cross.
    fn of_row(&self, id: i32) -> Option<(usize, bool)> {
        let n = id.checked_sub(ROW).filter(|&n| n >= 0)?;
        Some((self.rows.iter().position(|r| r.id as i32 == n / 2)?, n % 2 == 1))
    }

    /// The hints of what the connected calendars add: whose event it is (never where it comes from).
    fn tip_event(&self, id: i32) -> Option<(String, Rect)> {
        match id {
            GEAR if self.linked => Some((t!("Календари", "Calendars", ja: "カレンダー", pt: "Calendários", zh: "日历").to_string(), self.gear())),
            i if (EV..ALL_DAY).contains(&i) => {
                let e = self.evs.get((i - EV) as usize)?;
                let read_only = t!("только чтение", "read-only", ja: "読み取り専用", pt: "somente leitura", zh: "只读");
                Some((format!("{} \u{b7} {} \u{b7} {read_only}", e.cal_name, e.src.name()), self.ev_row((i - EV) as usize)))
            }
            i if (ALL_DAY..CENTRE).contains(&i) => {
                let (e, r) = self.all_day.get((i - ALL_DAY) as usize)?;
                Some((format!("{} \u{b7} {}", e.cal_name, t!("весь день", "all day", ja: "終日", pt: "dia inteiro", zh: "全天")), *r))
            }
            _ => None,
        }
    }

    fn tip_calendar(&self, id: i32) -> Option<(&'static str, Rect)> {
        Some(match id {
            CHIP => (t!("Время: щёлкните (+15 мин) или прокрутите колесом", "Time: click (+15 min) or scroll the wheel", ja: "時刻: クリック (+15分) またはホイール", pt: "Horário: clique (+15 min) ou use a roda", zh: "时间：单击 (+15 分钟) 或滚动滚轮"), self.chip()),
            ADD if self.edit.is_some() => (t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存"), self.add_button()),
            ADD => (t!("Добавить", "Add", ja: "追加", pt: "Adicionar", zh: "添加"), self.add_button()),
            _ => match self.of_row(id)? {
                (i, true) => (t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除"), self.row(i).1),
                (i, false) => (t!("Изменить", "Edit", ja: "編集", pt: "Editar", zh: "编辑"), self.row(i).0),
            },
        })
    }

    fn draw_calendar(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>) {
        let accent = Rgba::colorref(pal().accent);
        let now = (self.now)();
        let today = now.date;

        // the clock and the date (the island's month alone has them on the island)
        if self.month.is_none() {
            let head = Rect::new(PAD + 8.0, PAD + 8.0, W - 2.0 * PAD - 16.0, CLOCK_H);
            c.text(&now.time, head, Font::new(34.0, 600).tracking(-0.03).tabular(), INK, Align::Start);
            let dt = match &self.day {
                Some((d, s)) if *d == today => s.clone(),
                _ => {
                    let s = locale::day_title(today);
                    self.day = Some((today, s.clone()));
                    s
                }
            };
            c.text(&dt, Rect::new(PAD + 8.0, PAD + 8.0 + CLOCK_H + 2.0, W - 2.0 * PAD - 16.0, 17.0), Font::new(14.0, 400), DIM, Align::Start);
        }

        // the month card
        let card = Rect::new(PAD, CARD_Y, W - 2.0 * PAD, CARD_H);
        c.fill(card, 16.0, Rgba::white(0.07));
        let title = match &self.title {
            Some((v, s)) if *v == self.view => s.clone(),
            _ => {
                let s = locale::month_title(self.view);
                self.title = Some((self.view, s.clone()));
                s
            }
        };
        c.text(&title, Rect::new(PAD + 10.0 + 8.0, CARD_Y + 10.0, 200.0, 32.0), Font::new(14.0, 600), INK, Align::Start);
        let label = t!("Сегодня", "Today", ja: "今日", pt: "Hoje", zh: "今天");
        self.today_w = c.measure(label, Font::new(12.0, 500)).ceil() + 20.0;
        for id in [TODAY, PREV, NEXT] {
            let r = self.button(id);
            let hot = f.hover(id, 250, EASE);
            c.fill(r, 8.0, Rgba::white(0.1 * hot));
            match id {
                TODAY => c.text(label, r, Font::new(12.0, 500), DIM, Align::Center),
                PREV => c.icon(CHEVRON_LEFT, (r.cx(), r.cy()), 14.0, 2.4, INK, 0.0),
                _ => c.icon(CHEVRON_RIGHT, (r.cx(), r.cy()), 14.0, 2.4, INK, 0.0),
            }
        }

        // the week and the days
        for (i, name) in self.weekdays.iter().enumerate() {
            let col = if i > 4 { WEEKEND } else { DIM };
            let r = Rect::new(PAD + 10.0 + i as f32 * COL, CARD_Y + 10.0 + 32.0 + 6.0, COL, 26.0);
            c.text(name, r, Font::new(12.0, 600), col, Align::Center);
        }
        for i in 0..42 {
            let d = cell(self.view, i);
            let r = Self::day_rect(i);
            let (is_today, in_month) = (d == today, (d.0, d.1) == self.view);
            // `.day{transition: background .2s}`: the hover and a circle that appears or goes
            let hot = f.hover(i, 200, EASE);
            let lit = f.tween(i, 1, f32::from(is_today), 200, EASE);
            let ink = if is_today {
                ON_ACCENT
            } else if in_month {
                if i % 7 > 4 { DIM } else { INK }
            } else {
                OTHER_MONTH
            };
            c.circle(r.cx(), r.cy(), CELL / 2.0, accent.accent_fill().fade(lit));
            // a hovered today stays itself (the mockup paints it grey under dark ink), brighter by a tenth
            c.circle(r.cx(), r.cy(), CELL / 2.0, Rgba::white(if is_today { 0.1 } else { 0.12 } * hot));
            if d == self.sel && !is_today {
                c.ring(r, CELL / 2.0, 2.0, accent);
            }
            c.text(&d.2.to_string(), r, Font::new(13.0, if is_today { 600 } else { 500 }).tabular(), ink, Align::Center);
            if self.marked.contains(&day_no(d)) {
                c.circle(r.cx(), r.y + r.h - 5.0, 2.0, if is_today { ON_ACCENT } else { accent });
            }
        }
        if self.month.is_none() {
            self.draw_reminders(c, f, self.sel == today);
        }
    }

    fn hit_calendar(&self, x: f32, y: f32) -> Option<i32> {
        if self.mini {
            let day = self.week().find(|&i| Self::mini_day_rect(i).contains(x, y));
            return day.or(Rect::new(0.0, 0.0, W, self.h).contains(x, y).then_some(EXPAND));
        }
        if let Some(id) = [TODAY, PREV, NEXT].into_iter().find(|&id| self.button(id).contains(x, y)) {
            return Some(id);
        }
        if self.linked && self.gear().contains(x, y) {
            return Some(GEAR);
        }
        if let Some(k) = self.all_day.iter().position(|(_, r)| r.contains(x, y)) {
            return Some(ALL_DAY + k as i32);
        }
        if self.list().contains(x, y) {
            if let Some(j) = (0..self.evs.len()).find(|&j| self.ev_row(j).contains(x, y)) {
                return Some(EV + j as i32); // (an event is read-only: it has a hint and nothing to click)
            }
            let i = (0..self.rows.len()).find(|&i| self.row(i).0.contains(x, y))?;
            return Some(ROW + 2 * self.rows[i].id as i32 + i32::from(self.row(i).1.contains(x, y)));
        }
        if self.line().contains(x, y) {
            return Some(if self.chip().contains(x, y) { CHIP } else if self.add_button().contains(x, y) { ADD } else { FIELD });
        }
        (0..42).find(|&i| Self::day_rect(i).contains(x, y)).filter(|&i| {
            let r = Self::day_rect(i);
            (x - r.cx()).hypot(y - r.cy()) <= CELL / 2.0
        })
    }

    fn click_calendar(&mut self, id: i32, b: Button, cx: &mut Cx) {
        if b != Button::Left {
            return;
        }
        match id {
            TODAY => {
                let t = (self.now)().date;
                self.view = (t.0, t.1);
                self.pick_day(t);
            }
            PREV | NEXT => self.view = shift(self.view.0, self.view.1, if id == NEXT { 1 } else { -1 }),
            CHIP => self.bump(15),
            ADD => self.save(),
            // SAFETY: opens our own settings panel in place of this one, after the click is over.
            GEAR => cx.run(|| unsafe { crate::settings::calendar_settings() }),
            i if (EV..CENTRE).contains(&i) => {}
            FIELD => {
                self.focus = true;
                if let Some((x, _)) = cx.pointer {
                    self.press_x = Some(x);
                    self.tf.mouse_down(x, false, self.t);
                }
            }
            i if i < 42 => self.pick_day(cell(self.view, i)),
            _ => match self.of_row(id) {
                Some((i, false)) => self.start_edit(self.rows[i].id),
                Some((i, true)) => {
                    let gone = self.rows[i].id;
                    reminders::delete(gone);
                    if self.edit == Some(gone) {
                        self.edit = None; // the line keeps its words: Enter makes it anew
                    }
                    cx.run(|| crate::alarms_live::say(t!("Напоминание удалено", "Reminder deleted", ja: "リマインダーを削除しました", pt: "Lembrete excluído", zh: "提醒已删除")));
                }
                None => {}
            },
        }
    }

    fn pick_day(&mut self, d: Date) {
        if d != self.sel {
            self.sel = d;
            self.scroll.set(0.0);
            self.clear_line();
        }
    }

    fn nav_calendar(&self, from: Option<i32>, dir: Dir) -> Option<i32> {
        if self.mini {
            return Some(EXPAND); // Enter on it unfolds the calendar, and the keys walk it again
        }
        let start = (0..42).find(|&i| cell(self.view, i) == self.sel).unwrap_or(0);
        // under the days: the rows of the list, then the line with the field
        let row = |i: usize| {
            self.show_row(i);
            ROW + 2 * self.rows[i].id as i32
        };
        let n = self.rows.len();
        match (from, dir) {
            (_, Dir::First | Dir::Last) => {}
            (Some(f @ (CHIP | FIELD | ADD)), _) => {
                return Some(match (f, dir) {
                    (_, Dir::Up) if n > 0 => row(n - 1),
                    (_, Dir::Up) => start,
                    (FIELD, Dir::Left) => CHIP,
                    (CHIP, Dir::Right) | (ADD, Dir::Left) => FIELD,
                    (FIELD, Dir::Right) => ADD,
                    _ => f,
                });
            }
            (Some(f), _) if f >= ROW => {
                let Some((i, _)) = self.of_row(f) else { return Some(FIELD) };
                return Some(match dir {
                    Dir::Up if i > 0 => row(i - 1),
                    Dir::Up => start,
                    Dir::Down if i + 1 < n => row(i + 1),
                    Dir::Down => FIELD,
                    Dir::Right => row(i) + 1,
                    _ => row(i),
                });
            }
            (Some(f), Dir::Down) if (35..42).contains(&f) => return Some(if n > 0 { row(0) } else { FIELD }),
            _ => {}
        }
        let i = match (from.filter(|&f| f < 42), dir) {
            (_, Dir::First) => 0,
            (_, Dir::Last) => 41,
            (None, _) => start,
            (Some(i), Dir::Left) => i - 1,
            (Some(i), Dir::Right) => i + 1,
            (Some(i), Dir::Up) => i - 7,
            (Some(i), Dir::Down) => i + 7,
        };
        Some(i.clamp(0, 41))
    }
}

/// «No reminders», «2 reminders».
fn count_text(n: usize) -> String {
    use winrust_common::Lang;
    if n == 0 {
        return t!("Нет напоминаний", "No reminders", ja: "リマインダーなし", pt: "Sem lembretes", zh: "没有提醒").to_string();
    }
    match winrust_common::lang!() {
        Lang::Ru => {
            let w = match (n % 10, n % 100) {
                (1, x) if x != 11 => "напоминание",
                (2..=4, x) if !(12..=14).contains(&x) => "напоминания",
                _ => "напоминаний",
            };
            format!("{n} {w}")
        }
        Lang::En => format!("{n} {}", if n == 1 { "reminder" } else { "reminders" }),
        Lang::Pt => format!("{n} {}", if n == 1 { "lembrete" } else { "lembretes" }),
        Lang::Ja => format!("{n}件のリマインダー"),
        Lang::Zh => format!("{n} 条提醒"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(sel: Date) -> CalPanel {
        fn now() -> Now {
            Now { date: (2026, 11, 26), time: "03:57".into(), min: 237, tick: 1_000_000 }
        }
        crate::alarms_live::demo(|_| ());
        reminders::demo();
        let mut p = CalPanel::new(now, Side::Bottom, 822.0).pick((2026, 11), sel);
        p.read();
        p
    }

    #[test]
    fn touching_the_notifications_folds_the_calendar_to_its_week_until_it_is_clicked() {
        calendars::demo("none");
        let mut p = panel((2026, 11, 26));
        assert_eq!(p.week(), 28..35, "Monday 23 to Sunday 29 November 2026");
        assert_eq!(p.week().map(|i| cell(p.view, i).2).collect::<Vec<_>>(), [23, 24, 25, 26, 27, 28, 29]);
        p.touch();
        p.mini = true; // (the layout sets this once there is a notification to work with)
        p.h = MINI_H;
        let day = CalPanel::mini_day_rect(28);
        assert_eq!(p.hit_calendar(day.cx(), day.cy()), Some(28));
        assert_eq!(p.hit_calendar(PAD + 40.0, PAD + 10.0), Some(EXPAND), "anywhere on the small card");
        assert_eq!(p.hit_calendar(PAD + 40.0, MINI_H + 5.0), None);
        let mut cx = Cx::default();
        p.click(28, Button::Left, &mut cx);
        assert!(!p.touched && p.sel == (2026, 11, 23), "the day is picked and the calendar unfolds");
    }

    #[test]
    fn the_days_events_stand_with_its_reminders_and_only_when_a_calendar_is_connected() {
        // no calendar: nothing of them in the panel, not even the button that leads to their page
        calendars::demo("none");
        let mut p = panel((2026, 11, 26));
        let gear = p.gear();
        let reminders = p.rows.len();
        assert!(!p.linked && p.evs.is_empty() && p.all_day.is_empty() && p.order.len() == reminders);
        assert_ne!(p.hit(gear.cx(), gear.cy()), Some(GEAR));
        let plain = p.total();
        // the mockup's calendars: three events with a time and a holiday that lasts the day; the broken calendar adds nothing
        calendars::demo("");
        p.read();
        assert!(p.linked);
        assert_eq!(p.evs.iter().map(|e| (e.start, e.end, e.text.as_str(), e.cal_name.as_str())).collect::<Vec<_>>(), [(600, 630, "Daily stand-up", "Work"), (840, 900, "Design review · calendar in WinRust", "Work"), (1110, 1200, "Ужин у родителей", "Семья")]);
        assert_eq!(p.all_day.iter().map(|(e, _)| e.text.as_str()).collect::<Vec<_>>(), ["Thanksgiving Day"]);
        assert_eq!(p.hit(gear.cx(), gear.cy()), Some(GEAR));
        // one list, by time; the reminders are all still there
        assert_eq!(p.order.len(), reminders + 3);
        assert_eq!(p.total(), plain + 3.0 * EV_H);
        assert!(p.order.windows(2).all(|w| w[0].2 + w[0].3 == w[1].2));
        // an event is read-only and says whose it is; no word of where it comes from
        // SAFETY: COM for WIC on the test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        p.size(&mut Gfx::new(1.0).unwrap());
        assert_eq!(p.tip_event(EV).map(|t| t.0).as_deref(), Some("Work · Google · только чтение"));
        assert_eq!(p.tip_event(ALL_DAY).map(|t| t.0).as_deref(), Some("Holidays · весь день"));
        // another day has its own
        let mut next = panel((2026, 11, 27));
        next.read();
        assert_eq!(next.evs.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["Sprint planning"]);
        assert!(next.all_day.is_empty());
        // a calendar hidden in the clock is not shown; the others stay
        calendars::toggle(1);
        p.read();
        assert_eq!(p.evs.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["Ужин у родителей"]);
        calendars::demo("none");
    }

    #[test]
    fn the_islands_month_is_the_month_card_alone() {
        fn now() -> Now {
            Now { date: (2026, 11, 26), time: "03:57".into(), min: 237, tick: 1_000_000 }
        }
        let mut p = CalPanel::month(now, Side::Bottom, (500, 60)).pick((2026, 11), (2026, 11, 26));
        // SAFETY: COM for WIC on the test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        let mut g = Gfx::new(1.0).unwrap();
        // its own panel (the clock does not light for it), at the place it was given, as high as the card and its padding
        assert_eq!(p.id(), Id::Month);
        assert_eq!(p.place().along, Along::Abs(500, 60));
        assert_eq!(p.size(&mut g), (W, CARD_H + 2.0 * PAD));
        assert_eq!(p.cards(), vec![Rect::new(0.0, 0.0, W, CARD_H + 2.0 * PAD)]);
        assert!(p.resized(&mut g, 0).is_none());
        // the card begins at the padding: the arrows and the days are where the full calendar has them, 
        // moved up by the clock's head that is not there
        let up = CARD_Y - PAD;
        let (prev, next) = (p.button(PREV), p.button(NEXT));
        assert_eq!(p.hit(prev.cx(), prev.cy() - up), Some(PREV));
        assert_eq!(p.hit(next.cx(), next.cy() - up), Some(NEXT));
        let day = CalPanel::day_rect(10);
        assert_eq!(p.hit(day.cx(), day.cy() - up), Some(10));
        // nothing of the full calendar's lower half is there: no list, no line for a reminder
        assert_eq!(p.hit(PAD + 20.0, CARD_H + 2.0 * PAD + 30.0), None);
        assert_eq!(p.hit(day.cx(), day.cy() + 200.0), None);
        // the arrows of the keyboard stay on the days
        assert_eq!(p.nav(Some(38), Dir::Down), Some(38));
        assert_eq!(p.nav(Some(10), Dir::Right), Some(11));
        // the whole calendar is the clock's, as before
        assert_eq!(CalPanel::new(now, Side::Bottom, 822.0).id(), Id::Cal);
    }

    #[test]
    fn a_line_becomes_a_reminder_or_says_why_not() {
        let mut p = panel((2026, 11, 26));
        assert_eq!(p.time(), (300, false)); // 03:57: an hour on, the full hour after it
        p.save();
        assert!(p.err.is_some() && p.rows.len() == 2, "nothing typed");
        p.tf.set_text("02:30 Take out the trash");
        assert_eq!(p.time(), (150, true));
        p.save();
        assert!(p.err.is_some() && p.rows.len() == 2, "that time has passed");
        // the chip takes the typed time over, and goes round midnight
        p.bump(15);
        assert_eq!((p.time().0, p.tf.text.as_str(), p.err), (165, "Take out the trash", None));
        p.bump(-180);
        assert_eq!(p.time(), (1425, false));
        p.save();
        assert_eq!((p.rows.len(), p.rows[2].min, p.tf.text.as_str()), (3, 1425, ""));
        // a change keeps the reminder, Esc leaves it
        let id = p.rows[0].id;
        p.start_edit(id);
        assert_eq!(p.tf.text, "15:30 Call mom");
        assert!(p.escape() && p.edit.is_none() && !p.escape());
        p.start_edit(id);
        p.tf.set_text("20:00 Call dad");
        p.save();
        assert!(p.rows.len() == 3 && p.rows.iter().any(|r| r.id == id && r.min == 1200 && r.text == "Call dad"));
        // a day that is over takes none; another day starts at nine
        p.pick_day((2026, 11, 25));
        p.tf.set_text("23:00 late");
        assert!(p.time().1);
        p.pick_day((2026, 11, 27));
        assert_eq!((p.time(), p.tf.text.as_str()), ((540, false), ""));
        // eighty letters at most, the typed time not counted
        p.tf.set_text(&format!("10:00 {}", "я".repeat(90)));
        p.edited();
        assert_eq!(reminders::parse(&p.tf.text), (Some(600), "я".repeat(80).as_str()));
    }

    #[test]
    fn the_arrows_go_from_the_days_through_the_list_to_the_line() {
        let p = panel((2026, 11, 26));
        let (a, b) = (ROW + 2 * p.rows[0].id as i32, ROW + 2 * p.rows[1].id as i32);
        let mut at = Some(38);
        for want in [a, b, FIELD, FIELD] {
            at = p.nav(at, Dir::Down);
            assert_eq!(at, Some(want));
        }
        assert_eq!((p.nav(at, Dir::Right), p.nav(at, Dir::Left), p.nav(at, Dir::Up)), (Some(ADD), Some(CHIP), Some(b)));
        assert_eq!((p.nav(Some(b), Dir::Right), p.nav(Some(b + 1), Dir::Left), p.nav(Some(a), Dir::Up)), (Some(b + 1), Some(b), Some(31)));
    }

    #[test]
    fn the_mockups_november() {
        assert_eq!(weekday((2026, 11, 26)), 3); // a Thursday
        assert_eq!(weekday((2026, 11, 1)), 6); // the month starts on a Sunday: six days of October first
        assert_eq!(cell((2026, 11), 0), (2026, 10, 26));
        assert_eq!(cell((2026, 11), 6), (2026, 11, 1));
        assert_eq!(cell((2026, 11), 35), (2026, 11, 30));
        assert_eq!(cell((2026, 11), 36), (2026, 12, 1));
        assert_eq!(cell((2026, 11), 41), (2026, 12, 6));
    }

    #[test]
    fn the_column_is_the_centre_over_the_calendar_and_each_has_its_own_card() {
        use super::super::panel::{Anchor, Popup};
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        // SAFETY: COM for WIC on the test thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
        fn now() -> Now {
            Now { date: (2026, 11, 26), time: "03:57".into(), min: 237, tick: 1_000_000 }
        }
        crate::notify::with(|s| *s = crate::notify::Store::new());
        let mut g = Gfx::new(1.0).unwrap();
        let anchor = Anchor { side: Side::Bottom, button: (1330, 850, 1430, 894), bar: (0, 846, 1440, 900), screen: (1440, 900), origin: (0, 0) };
        let mut grab = |_x, _y, w: i32, h: i32| Some(vec![0xff10_1010u32; (w * h) as usize]);
        crate::reminders::with(|b| b.items.clear());
        let mut p = Popup::new(&mut g, Box::new(CalPanel::new(now, Side::Bottom, 822.0)), anchor, 0, &mut grab);
        let (x, y, w, h) = p.rect();
        // an empty centre is 52 + 128 high, 10 above the calendar's 497; the column's right edge is 12 from the screen's, its
        // bottom 12 above the bar
        assert_eq!((w, h), (380, 52 + 128 + 10 + 497));
        assert_eq!((x + w, y + h), (1440 - 12, 846 - 12));
        let shown = p.frame(&mut g, 2000);
        assert!(shown.alpha > 0 && !p.surfaces().1.pixels().is_empty());
        // the gap between the two cards lets the screen through: no pixel of the glass window is lit there
        let (wx, wy, ww, _) = shown.win;
        let at = |gx: i32, gy: i32| p.surfaces().0.pixels()[((gy - wy) * ww + (gx - wx)) as usize];
        assert_eq!(at(x + 190, y + 52 + 128 + 5) >> 24, 0, "the gap is clear");
        assert!(at(x + 190, y + 52 + 128 + 10 + 30) >> 24 > 200, "the calendar's card is there");
        assert!(at(x + 190, y + 20) >> 24 > 200, "the centre's card is there");
    }

    #[test]
    fn the_caret_blinks_in_the_line_and_the_ime_knows_where() {
        use super::super::panel::{Anchor, Popup};
        // SAFETY: COM for WIC on the test thread.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
        crate::notify::with(|s| *s = crate::notify::Store::new());
        let mut g = Gfx::new(1.0).unwrap();
        let anchor = Anchor { side: Side::Bottom, button: (1330, 850, 1430, 894), bar: (0, 846, 1440, 900), screen: (1440, 900), origin: (0, 0) };
        let mut grab = |_x, _y, w: i32, h: i32| Some(vec![0xff10_1010u32; (w * h) as usize]);
        let mut p = Popup::new(&mut g, Box::new(panel((2026, 11, 26)).in_state("edit")), anchor, 0, &mut grab);
        let mut at = |t| {
            p.frame(&mut g, t);
            (p.surfaces().0.pixels().to_vec(), p.ime_caret())
        };
        at(10_000);
        let (on, caret) = at(12_200); // the ring and the fills have settled; 2200 and 2700 ms after the focus: on, off
        let (off, _) = at(12_700);
        assert!(on != off);
        let (r, _) = caret.expect("the field has the focus");
        assert!(r.x > 190.0 && r.y > 500.0 && r.h > 10.0, "{r:?}");
    }

    #[test]
    fn months_and_leap_years() {
        assert_eq!(shift(2026, 12, 1), (2027, 1));
        assert_eq!(shift(2026, 1, -1), (2025, 12));
        assert_eq!(shift(2026, 3, -15), (2024, 12));
        assert_eq!((days_in(2024, 2), days_in(2026, 2), days_in(1900, 2), days_in(2000, 2)), (29, 28, 28, 29));
        assert_eq!(cell((2024, 3), 0), (2024, 2, 26)); // March 2024 starts on a Friday
    }
}
