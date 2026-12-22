//! The Calendars page of the bar's settings (the design board's `pg.calendar`, reached from "Widgets and tray" and from the
//! calendar panel): the connected calendars with their colour, switch and bin, the form that connects one by its iCal address
//! (with a line of help for Google, iCloud, Outlook or any other), how often they are read again, and what went wrong.
//!
//! The address is a secret (`crate::calendars`): the form shows it as dots unless the eye is pressed, it is gone from the
//! page the moment it is handed over, and no row, hint or error ever has it. A calendar that is listed shows its name and
//! whose it is, never where it comes from; one whose address stopped working asks for a new one («Fix») with an empty field.
use super::*;
use crate::alarms_live as live;
use crate::cal_net::Fail;
use crate::calendars::{self as cals, COLORS, Every, Reject, Src};

pub(super) const ADD: i32 = 1200;
pub(super) const SYNC: i32 = 1201;
pub(super) const EVERY: i32 = 1202; // + the place in `Every::ALL`
pub(super) const PROV: i32 = 1206; // + the place in `Src::ALL`
pub(super) const NAME: i32 = 1210;
pub(super) const URL: i32 = 1211;
pub(super) const PEEK: i32 = 1212;
pub(super) const PASTE: i32 = 1213;
pub(super) const CANCEL: i32 = 1214;
pub(super) const OK: i32 = 1215;
pub(super) const SWATCH: i32 = 1220; // + the place in `COLORS`
/// A calendar's row, then its colour, its switch (or «Fix») and its bin: + 4 × its place in the list.
pub(super) const ROW: i32 = 1300;
pub(super) const END: i32 = ROW + 4 * cals::MAX_CALS as i32;

pub(super) const CAL_ICON: &str = "M3.5 5h17v15.5h-17zM3.5 10h17M8 3v4M16 3v4";
const WARN: &str = "M12 8v5M12 16.5h.01M10.3 3.9L2.5 17.5a2 2 0 0 0 1.7 3h15.6a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z";
const BIN: &str = "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10 11v5.5M14 11v5.5";
const PLUS: &str = "M12 5v14M5 12h14";
const LOCK: &str = "M7 11h10a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2zM8 11V8a4 4 0 0 1 8 0v3";
const EYE: &str = "M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z";
const EYE_OFF: &str = "M3 3l18 18M10.6 6.1A9.6 9.6 0 0 1 12 6c5.5 0 9 6 9 6a15 15 0 0 1-2.6 3.3M6.6 6.6C4.2 8.1 3 12 3 12s3.5 6 9 6a9 9 0 0 0 4.4-1.1M9.9 9.9a3 3 0 0 0 4.2 4.2";
const SYNC_ICON: &str = "M20 12a8 8 0 0 1-14.3 4.9M4 12a8 8 0 0 1 14.3-4.9M18.5 3v4.2h-4.2M5.5 21v-4.2h4.2";
const SHIELD: &str = "M12 3l7.5 3v5.5c0 4.6-3.2 8.3-7.5 9.5-4.3-1.2-7.5-4.9-7.5-9.5V6z";
const ON_ACCENT: Rgba = Rgba::pair(0x0b1220, 0xffffff);
const TINY: Font = Font::new(11.5, 400);
/// The longest address that can be typed.
const MAX_URL: usize = 2048;

pub(super) fn title() -> &'static str {
    t!("Календари", "Calendars", ja: "カレンダー", pt: "Calendários", zh: "日历")
}

/// The line of the "Widgets and tray" page that leads here.
pub(super) fn link_sub() -> &'static str {
    t!("Google, iCloud, Outlook по ссылке iCal", "Google, iCloud, Outlook via an iCal link", ja: "iCal リンクで Google・iCloud・Outlook", pt: "Google, iCloud, Outlook via link iCal", zh: "通过 iCal 链接连接")
}

/// The form that connects a calendar, or gives one a new address.
pub(super) struct Form {
    name: String,
    /// What is typed as the address. It leaves the page when the form closes or hands it over.
    url: String,
    color: u8,
    /// The eye is pressed: the address shows as typed.
    show: bool,
    prov: Src,
    /// The calendar that gets a new address.
    fix: Option<u32>,
    err: Option<&'static str>,
    /// The address field is the one in question.
    bad: bool,
    /// The keys go to the address (else to the name).
    on_url: bool,
}

/// The page's state: the form, while it is open.
#[derive(Default)]
pub struct CalPage {
    pub(super) form: Option<Form>,
}

fn not_address() -> &'static str {
    t!(
        "Это не похоже на адрес iCal. Он начинается с https:// или webcal:// и обычно заканчивается на .ics",
        "That doesn\u{2019}t look like an iCal address. It starts with https:// or webcal:// and usually ends in .ics",
        ja: "iCal のアドレスではないようです",
        pt: "Não parece um endereço iCal",
        zh: "这不像 iCal 地址"
    )
}

/// The provider's own name, the start of an address of its kind, and where its owner finds the address.
fn provider(s: Src) -> (&'static str, &'static str, &'static str) {
    match s {
        Src::Google => (
            "Google Calendar",
            "https://calendar.google.com/\u{2026}",
            t!("Google Календарь → Настройки → ваш календарь → «Секретный адрес в формате iCal»", "Google Calendar → Settings → your calendar → \u{201c}Secret address in iCal format\u{201d}", ja: "Google カレンダー → 設定 → カレンダー → 「iCal 形式の非公開アドレス」", pt: "Google Agenda → Configurações → sua agenda → \u{201c}Endereço secreto no formato iCal\u{201d}", zh: "Google 日历 → 设置 → 你的日历 → “iCal 格式的私密地址”"),
        ),
        Src::Icloud => (
            "iCloud",
            "webcal://p52-caldav.icloud.com/\u{2026}",
            t!("Календарь на iPhone или icloud.com → «Поделиться» у календаря → «Публичный календарь» → скопировать ссылку", "Calendar on iPhone or icloud.com → Share next to the calendar → Public Calendar → copy the link", ja: "iCloud → 共有 → 公開カレンダー → リンクをコピー", pt: "iCloud → Compartilhar → Calendário público → copiar link", zh: "iCloud → 共享 → 公开日历 → 复制链接"),
        ),
        Src::Outlook => (
            "Outlook",
            "https://outlook.office365.com/\u{2026}",
            t!("Outlook.com → Настройки → Календарь → Общие календари → «Опубликовать» → ссылка ICS", "Outlook.com → Settings → Calendar → Shared calendars → Publish → the ICS link", ja: "Outlook → 設定 → 共有カレンダー → 公開 → ICS リンク", pt: "Outlook → Configurações → Calendários compartilhados → Publicar → link ICS", zh: "Outlook → 设置 → 共享日历 → 发布 → ICS 链接"),
        ),
        Src::Other => (
            t!("Другой", "Other", ja: "その他", pt: "Outro", zh: "其他"),
            "https://example.org/\u{2026}",
            t!("Подойдёт любая ссылка https:// или webcal://, которая отдаёт файл .ics", "Any https:// or webcal:// link that serves an .ics file works", ja: ".ics を返す https:// または webcal:// リンク", pt: "Qualquer link https:// ou webcal:// que entregue um .ics", zh: "任何提供 .ics 文件的 https:// 或 webcal:// 链接"),
        ),
    }
}

impl CalPage {
    /// The form for a calendar of `prov`, in the next colour that is free; `fix`: a new address for that calendar.
    fn open(&mut self, prov: Src, fix: Option<u32>) {
        let (color, name) = cals::with(|b| match b.cals.iter().find(|c| Some(c.id) == fix) {
            Some(c) => (c.color, c.name.clone()),
            None => ((b.cals.len() % COLORS.len()) as u8, String::new()),
        });
        self.form = Some(Form { name, url: String::new(), color, show: false, prov, fix, err: None, bad: false, on_url: fix.is_some() });
    }

    /// One of the board's states of the form, for the renderer: `form`, `wrong`, `busy`, `icloud`.
    pub(super) fn in_state(&mut self, state: &str) {
        let google = "https://calendar.google.com/calendar/ical/lime.work%40gmail.com/private-3f9a0c7e/basic.ics";
        let form = |name: &str, url: &str, color: u8, prov: Src| Form { name: name.into(), url: url.into(), color, show: false, prov, fix: None, err: None, bad: false, on_url: true };
        self.form = match state {
            "form" | "busy" => Some(form("Work", google, 1, Src::Google)),
            "wrong" => Some(Form { show: true, err: Some(not_address()), bad: true, ..form("", "calendar.google.com/settings", 0, Src::Google) }),
            "icloud" => Some(Form { on_url: false, ..form("", "", 0, Src::Icloud) }),
            _ => None,
        };
    }

    /// Hands the form over: the address is checked, then read on its own thread; the form waits for how it ends.
    fn submit(&mut self) {
        let Some(fm) = &mut self.form else { return };
        match cals::connect(&fm.name, &fm.url, fm.color, fm.fix) {
            Ok(()) => (fm.err, fm.bad) = (None, false),
            Err(Reject::Busy) => {}
            Err(why) => {
                fm.bad = matches!(why, Reject::Empty | Reject::NotAddress);
                fm.on_url |= fm.bad;
                fm.err = Some(match why {
                    Reject::Empty => t!("Вставьте адрес календаря", "Paste the calendar address", ja: "カレンダーのアドレスを貼り付けてください", pt: "Cole o endereço do calendário", zh: "请粘贴日历地址"),
                    Reject::NotAddress => not_address(),
                    Reject::Full => t!("Больше календарей подключить нельзя", "No more calendars can be connected", ja: "これ以上カレンダーを接続できません", pt: "Não é possível conectar mais calendários", zh: "无法连接更多日历"),
                    _ => t!("Windows не дал зашифровать адрес, он не сохранён", "Windows could not encrypt the address; it was not saved", ja: "アドレスを暗号化できませんでした", pt: "O Windows não conseguiu criptografar o endereço", zh: "Windows 无法加密地址，未保存"),
                });
            }
        }
    }

    /// Once a frame: how connecting ended. It worked: the form goes and a toast says so. It did not: the form says why and
    /// keeps what was typed.
    pub(super) fn refresh(&mut self) {
        match cals::with(|b| b.tried.take()) {
            Some(Ok((name, n))) => {
                let fixed = self.form.take().is_some_and(|f| f.fix.is_some());
                live::say(&if fixed {
                    t!("Календарь снова синхронизируется", "The calendar syncs again", ja: "カレンダーの同期を再開しました", pt: "O calendário voltou a sincronizar", zh: "日历已恢复同步").to_string()
                } else {
                    tf!("«{}» подключён · {}", "\u{201c}{}\u{201d} connected · {}", ja: "「{}」を接続しました · {}", pt: "\u{201c}{}\u{201d} conectado · {}", zh: "已连接“{}” · {}", name, cals::count_text(n))
                });
            }
            Some(Err(f)) => {
                if let Some(fm) = &mut self.form {
                    (fm.err, fm.bad, fm.on_url) = (Some(cals::fail_text(f)), f != Fail::Offline, true);
                }
            }
            None => {}
        }
    }

    /// A click on `id`.
    pub(super) fn press(&mut self, id: i32, cx: &mut Cx) {
        let busy = cals::with(|b| b.connecting());
        match id {
            ADD => self.open(Src::Google, None),
            SYNC => cals::sync(),
            i if (EVERY..EVERY + 3).contains(&i) => cals::set_every(Every::ALL[(i - EVERY) as usize]),
            i if (PROV..PROV + 4).contains(&i) => self.open(Src::ALL[(i - PROV) as usize], None),
            CANCEL => self.form = None,
            _ if busy => {} // (while the address is being read the form only waits, or is cancelled)
            OK => self.submit(),
            NAME | URL => _ = self.form.as_mut().map(|f| f.on_url = id == URL),
            PEEK => _ = self.form.as_mut().map(|f| f.show = !f.show),
            PASTE => self.paste(),
            i if (SWATCH..SWATCH + COLORS.len() as i32).contains(&i) => _ = self.form.as_mut().map(|f| f.color = (i - SWATCH) as u8),
            i if (ROW..END).contains(&i) => {
                let (place, part) = (((i - ROW) / 4) as usize, (i - ROW) % 4);
                let Some((id, name, src, broken)) = cals::with(|b| b.cals.get(place).map(|c| (c.id, c.name.clone(), c.src, c.broken()))) else { return };
                match part {
                    1 => cals::recolor(id),
                    2 if broken => self.open(src, Some(id)),
                    2 => cals::toggle(id),
                    3 => {
                        cals::remove(id);
                        if self.form.as_ref().is_some_and(|f| f.fix == Some(id)) {
                            self.form = None;
                        }
                        cx.run(move || live::say(&tf!("«{}» отключён", "\u{201c}{}\u{201d} removed", ja: "「{}」を削除しました", pt: "\u{201c}{}\u{201d} removido", zh: "已移除“{}”", name)));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The clipboard's text into the address field (the «Paste» button, Ctrl+V).
    pub(super) fn paste(&mut self) {
        let Some(fm) = &mut self.form else { return };
        if let Some(text) = winrust_ui::window::clipboard_text(crate::ui::panel::hwnd() as _) {
            let line: String = text.trim().chars().filter(|c| !c.is_control()).take(MAX_URL).collect();
            if fm.on_url || fm.name.is_empty() && line.contains("://") {
                (fm.url, fm.on_url) = (line, true);
            } else {
                fm.name = line.chars().take(cals::MAX_NAME).collect();
            }
            (fm.err, fm.bad) = (None, false);
        }
    }

    /// A character for the field that has the keyboard (backspace, Ctrl+Backspace, a letter).
    pub(super) fn typed(&mut self, ch: char) {
        let Some(fm) = &mut self.form else { return };
        if cals::with(|b| b.connecting()) {
            return;
        }
        let (s, most) = if fm.on_url { (&mut fm.url, MAX_URL) } else { (&mut fm.name, cals::MAX_NAME) };
        match ch {
            '\u{8}' => _ = s.pop(),
            '\u{7f}' => s.clear(),
            ch if !ch.is_control() && s.chars().count() < most => s.push(ch),
            _ => return,
        }
        (fm.err, fm.bad) = (None, false);
    }

    /// Enter connects, Tab goes to the other field, Ctrl+V pastes. True: the key was the form's.
    pub(super) fn key(&mut self, vk: u32, ctrl: bool) -> bool {
        if self.form.is_none() {
            return false;
        }
        let busy = cals::with(|b| b.connecting());
        match vk {
            0x0D if !busy => self.submit(),
            0x09 => _ = self.form.as_mut().map(|f| f.on_url = !f.on_url),
            0x56 if ctrl && !busy => self.paste(),
            _ => return false,
        }
        true
    }

    /// The caret blinks while the form is open; a spinner turns while something is read.
    pub(super) fn pulse(&self) -> u32 {
        if cals::with(|b| b.connecting() || b.syncing()) { 50 } else if self.form.is_some() { 106 } else { 0 }
    }

    pub(super) fn tip(&self, id: i32) -> Option<String> {
        if id == PEEK {
            let show = self.form.as_ref().is_some_and(|f| f.show);
            return Some(if show { t!("Скрыть адрес", "Hide the address", ja: "アドレスを隠す", pt: "Ocultar", zh: "隐藏地址") } else { t!("Показать адрес", "Show the address", ja: "アドレスを表示", pt: "Mostrar", zh: "显示地址") }.to_string());
        }
        let (place, part) = (usize::try_from((id.checked_sub(ROW)?) / 4).ok()?, (id - ROW) % 4);
        let (name, on, broken) = cals::with(|b| b.cals.get(place).map(|c| (c.name.clone(), c.on, c.broken())))?;
        Some(match part {
            1 => format!("{} \u{b7} {name}", t!("Сменить цвет", "Change colour", ja: "色を変更", pt: "Mudar cor", zh: "更改颜色")),
            2 if !broken && on => format!("{}{name}", t!("Скрыть в часах: ", "Hide in the clock: ", ja: "時計で非表示: ", pt: "Ocultar no relógio: ", zh: "在时钟中隐藏：")),
            2 if !broken => format!("{}{name}", t!("Показать в часах: ", "Show in the clock: ", ja: "時計に表示: ", pt: "Mostrar no relógio: ", zh: "在时钟中显示：")),
            3 => format!("{}{name}", t!("Отключить: ", "Remove: ", ja: "削除: ", pt: "Remover: ", zh: "移除：")),
            _ => return None,
        })
    }
}

/// What the page is drawn from.
#[derive(Clone)]
pub(super) enum C {
    /// A calendar: its colour, name and line, and what stands before the bin (`fix`: the button's word, else the switch,
    /// `ctl_w` wide).
    Row { name: String, sub: String, color: u32, on: bool, bad: bool, fix: Option<String>, ctl_w: f32 },
    /// What the clock's calendar will look like, over the empty page.
    Preview { day: String, count: String },
    Prov { glyph: &'static str, name: &'static str, sub: &'static str },
    Add(String),
    Card,
    FormHead { title: String, prov: &'static str },
    /// A field: `room` is what its buttons take on the right.
    Input { text: String, hint: String, focus: bool, bad: bool, lock: bool, room: f32 },
    Peek(bool),
    /// 0 the form's main button, 1 the same while it waits, 2 «Paste», 3 «Cancel».
    Btn { label: String, kind: u8 },
    Lines { lines: Vec<String>, bad: bool },
    Swatch { color: u32, on: bool },
    Sync { label: String, last: String, spin: bool },
    Privacy(Vec<String>),
}

/// What a calendar's row says under its name.
fn row_sub(src: Src, on: bool, err: Option<(Fail, i64)>, events: usize, today: &[cals::Item], now: i64, now_min: i32) -> String {
    if let Some((f, at)) = err {
        return format!("{} \u{b7} {}", cals::fail_text(f), cals::ago(now - at));
    }
    if !on {
        return format!("{} \u{b7} {}", src.name(), t!("скрыт в часах", "hidden in the clock", ja: "時計に非表示", pt: "oculto no relógio", zh: "时钟中隐藏"));
    }
    let what = if let Some(e) = today.iter().find(|e| !e.all_day && e.start > now_min) {
        format!("{}{} {}", t!("дальше ", "next ", ja: "次 ", pt: "próximo ", zh: "下一个 "), crate::reminders::hhmm(e.start), e.text)
    } else if let Some(e) = today.iter().find(|e| e.all_day) {
        format!("{}{}", t!("сегодня: ", "today: ", ja: "今日: ", pt: "hoje: ", zh: "今天："), e.text)
    } else {
        cals::count_text(events)
    };
    format!("{} \u{b7} {what}", src.name())
}

/// Lays the page out from its natural top; the panel scrolls what is under the head. Returns the height of all of it.
pub(super) fn page(p: &SettingsPanel, b: &mut B, m: Measure<'_>) -> f32 {
    use shot_page::{TOP, close, group};
    let now = live::now();
    let local = live::tz().to_local(now);
    let (today, now_min) = (local.div_euclid(86_400), (local.rem_euclid(86_400) / 60) as i32);
    let (list, every, syncing, busy) = cals::with(|k| (k.cals.iter().map(|c| (c.id, c.name.clone(), c.color, c.on, c.err, c.broken(), c.src, c.events(), c.synced)).collect::<Vec<_>>(), k.every, k.syncing(), k.connecting()));
    let on_today = cals::range(today, today);
    let (x, w) = (PAD + 4.0, CW - 8.0);
    let back = t!("Виджеты и трей", "Widgets and tray", ja: "ウィジェットとトレイ", pt: "Widgets e bandeja", zh: "小组件和托盘");
    b.put(BACK, Rect::new(PAD, PAD, 6.0 + 16.0 + 8.0 + m(back, BODY).ceil() + 10.0, 36.0), K::Shot(shot_page::S::Back(back.to_string())));
    let sub = t!("События Google, iCloud и Outlook рядом с часами", "Google, iCloud and Outlook events next to the clock", ja: "Google・iCloud・Outlook の予定を時計の横に", pt: "Eventos do Google, iCloud e Outlook junto ao relógio", zh: "在时钟旁显示 Google、iCloud 和 Outlook 日程");
    b.put(0, Rect::new(PAD, 44.0, CW, 52.0), K::PageHead { icon: CAL_ICON, title: title(), sub });

    // ---- the calendars, and under them the row that adds one or the form
    let (card, mut y) = if list.is_empty() {
        b.put(0, Rect::new(PAD, TOP, CW, 0.0), K::Grp);
        (b.items.len() - 1, TOP + 4.0)
    } else {
        group(b, TOP, true, t!("Подключённые", "Connected", ja: "接続済み", pt: "Conectados", zh: "已连接"))
    };
    let fix = t!("Исправить", "Fix", ja: "修正", pt: "Corrigir", zh: "修复");
    for (i, (id, name, color, on, err, broken, src, events, _)) in list.iter().enumerate() {
        let base = ROW + 4 * i as i32;
        let mine: Vec<cals::Item> = on_today.iter().filter(|e| e.cal == *id).cloned().collect();
        let ctl_w = if *broken { m(fix, LABEL).ceil() + 20.0 } else { 36.0 };
        let color = COLORS.get(usize::from(*color)).copied().unwrap_or(COLORS[0]);
        b.put(base, Rect::new(x, y, w, 48.0), K::Cal(C::Row { name: name.clone(), sub: row_sub(*src, *on, *err, *events, &mine, now, now_min), color, on: *on, bad: err.is_some(), fix: broken.then(|| fix.to_string()), ctl_w }));
        let bin = Rect::new(x + w - 6.0 - 30.0, y + 9.0, 30.0, 30.0);
        b.put(base + 1, Rect::new(x + 6.0, y + 6.0, 20.0, 36.0), K::Hit);
        b.put(base + 2, Rect::new(bin.x - 10.0 - ctl_w, y + if *broken { 10.0 } else { 14.0 }, ctl_w, if *broken { 28.0 } else { 20.0 }), K::Hit);
        b.put(base + 3, bin, K::Hit);
        y += 48.0 + 2.0;
    }
    let st = &p.cal;
    if list.is_empty() && st.form.is_none() {
        // nothing connected yet: what it will look like, what it is, and the four ways in (`.cempty`)
        let (ex, ew) = (x + 12.0, w - 24.0);
        y += 12.0;
        b.put(0, Rect::new(ex, y, ew, 153.0), K::Cal(C::Preview { day: t!("Сегодня", "Today", ja: "今日", pt: "Hoje", zh: "今天").to_string(), count: cals::count_text(3) }));
        y += 153.0 + 16.0;
        let head = t!("Встречи и праздники рядом с часами", "Meetings and holidays next to the clock", ja: "会議や祝日を時計の横に", pt: "Reuniões e feriados junto ao relógio", zh: "会议和节日显示在时钟旁");
        b.text(Rect::new(ex + 2.0, y, ew - 4.0, 19.0), head, Font::new(15.0, 600), Tone::Ink);
        y += 19.0 + 4.0;
        let words = t!(
            "Подключите календарь по секретной ссылке iCal. WinRust только читает его и ничего не меняет.",
            "Connect a calendar with its secret iCal link. WinRust only reads it and never changes anything.",
            ja: "非公開の iCal リンクで接続します。WinRust は読み取るだけです。",
            pt: "Conecte com o link iCal secreto. O WinRust só lê.",
            zh: "使用私密 iCal 链接连接。WinRust 只读取，不做更改。"
        );
        let small = Font::new(12.5, 400);
        for l in wrap(m, words, small, ew - 4.0) {
            b.text(Rect::new(ex + 2.0, y, ew - 4.0, 18.1), l, small, Tone::Soft);
            y += 18.1;
        }
        y += 16.0;
        let tw = (ew - 6.0) / 2.0;
        for (k, s) in Src::ALL.into_iter().enumerate() {
            let sub = if s == Src::Other { t!("Любая ссылка .ics", "Any .ics link", ja: "任意の .ics", pt: "Qualquer .ics", zh: "任意 .ics") } else { t!("Ссылка iCal", "iCal link", ja: "iCal リンク", pt: "Link iCal", zh: "iCal 链接") };
            let at = Rect::new(ex + (k % 2) as f32 * (tw + 6.0), y + (k / 2) as f32 * 50.0, tw, 44.0);
            b.put(PROV + k as i32, at, K::Cal(C::Prov { glyph: ["G", "i", "O", "#"][k], name: provider(s).0, sub }));
        }
        y += 94.0 + 12.0 - 2.0;
    }
    if !list.is_empty() && st.form.is_none() {
        b.put(ADD, Rect::new(x, y, w, 42.0), K::Cal(C::Add(t!("Подключить календарь", "Connect a calendar", ja: "カレンダーを接続", pt: "Conectar um calendário", zh: "连接日历").to_string())));
        y += 42.0 + 2.0;
    }
    if let Some(fm) = &st.form {
        // `.cform`: 2 px around it, 12 inside, 10 between its rows
        let (top, ix, iw) = (y + 2.0, x + 2.0 + 12.0, w - 4.0 - 24.0);
        let box_at = b.items.len();
        b.put(0, Rect::new(x + 2.0, top, w - 4.0, 0.0), K::Cal(C::Card));
        let mut fy = top + 12.0;
        let (prov, hint, help) = provider(fm.prov);
        let title = match fm.fix {
            Some(_) => tf!("Новый адрес для «{}»", "New address for \u{201c}{}\u{201d}", ja: "「{}」の新しいアドレス", pt: "Novo endereço para \u{201c}{}\u{201d}", zh: "“{}”的新地址", fm.name),
            None => t!("Новый календарь", "New calendar", ja: "新しいカレンダー", pt: "Novo calendário", zh: "新日历").to_string(),
        };
        b.put(0, Rect::new(ix + 2.0, fy + 2.0, iw - 4.0, 17.0), K::Cal(C::FormHead { title, prov }));
        fy += 19.0 + 10.0;
        b.text(Rect::new(ix, fy, iw, 15.0), t!("Название", "Name", ja: "名前", pt: "Nome", zh: "名称"), SMALL, Tone::Soft);
        fy += 15.0 + 6.0;
        let name_hint = t!("Например, Работа", "For example, Work", ja: "例: 仕事", pt: "Por exemplo, Trabalho", zh: "例如：工作");
        b.put(NAME, Rect::new(ix, fy, iw, 36.0), K::Cal(C::Input { text: fm.name.clone(), hint: name_hint.to_string(), focus: !fm.on_url && !busy, bad: false, lock: false, room: 12.0 }));
        fy += 36.0 + 10.0;
        b.text(Rect::new(ix, fy, iw, 15.0), t!("Секретный адрес iCal", "Secret iCal address", ja: "iCal の非公開アドレス", pt: "Endereço iCal secreto", zh: "iCal 私密地址"), SMALL, Tone::Soft);
        fy += 15.0 + 6.0;
        let paste = t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴");
        let pw = m(paste, LABEL).ceil() + 20.0;
        // as dots, unless the eye is pressed: somebody may be looking at the screen
        let text = if fm.show { fm.url.clone() } else { "\u{2022}".repeat(fm.url.chars().count().min(64)) };
        b.put(URL, Rect::new(ix, fy, iw, 36.0), K::Cal(C::Input { text, hint: hint.to_string(), focus: fm.on_url && !busy, bad: fm.bad, lock: true, room: 4.0 + pw + 28.0 + 8.0 }));
        b.put(PASTE, Rect::new(ix + iw - 4.0 - pw, fy + 4.0, pw, 28.0), K::Cal(C::Btn { label: paste.to_string(), kind: 2 }));
        b.put(PEEK, Rect::new(ix + iw - 4.0 - pw - 28.0, fy + 4.0, 28.0, 28.0), K::Cal(C::Peek(fm.show)));
        fy += 36.0 + 10.0;
        // what went wrong, or where the address is found
        let lines = match fm.err {
            Some(e) => wrap(m, e, SMALL, iw - 4.0 - 21.0),
            None => wrap(m, &format!("{help}. {}", t!("Ссылка хранится зашифрованной и нигде не показывается целиком", "The link is stored encrypted and never shown in full", ja: "リンクは暗号化して保存されます", pt: "O link é guardado criptografado", zh: "链接会加密保存")), SMALL, iw - 4.0),
        };
        let lh = 17.0 * lines.len() as f32;
        b.put(0, Rect::new(ix + 2.0, fy, iw - 4.0, lh), K::Cal(C::Lines { lines, bad: fm.err.is_some() }));
        fy += lh + 10.0;
        let colour = t!("Цвет", "Colour", ja: "色", pt: "Cor", zh: "颜色");
        b.text(Rect::new(ix, fy + 2.0, iw, 16.0), colour, SMALL, Tone::Soft);
        let sx = ix + m(colour, SMALL).ceil() + 10.0;
        for (k, color) in COLORS.into_iter().enumerate() {
            b.put(SWATCH + k as i32, Rect::new(sx + k as f32 * 26.0, fy, 20.0, 20.0), K::Cal(C::Swatch { color, on: usize::from(fm.color) == k }));
        }
        fy += 20.0 + 10.0 + 4.0;
        let ok = if busy {
            t!("Подключаю…", "Connecting…", ja: "接続中…", pt: "Conectando…", zh: "正在连接…")
        } else if fm.fix.is_some() {
            t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存")
        } else {
            t!("Подключить", "Connect", ja: "接続", pt: "Conectar", zh: "连接")
        };
        let cancel = t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消");
        let (ow, cw) = (m(ok, MEDIUM).ceil() + 28.0 + if busy { 20.0 } else { 0.0 }, m(cancel, MEDIUM).ceil() + 28.0);
        b.put(if busy { 0 } else { OK }, Rect::new(ix + iw - ow, fy, ow, 32.0), K::Cal(C::Btn { label: ok.to_string(), kind: u8::from(busy) }));
        b.put(CANCEL, Rect::new(ix + iw - ow - 8.0 - cw, fy, cw, 32.0), K::Cal(C::Btn { label: cancel.to_string(), kind: 3 }));
        fy += 32.0 + 12.0;
        b.items[box_at].r.h = fy - top;
        y = fy + 2.0 + 2.0;
    }
    let mut y = close(b, card, y);

    // ---- how often they are read
    if !list.is_empty() {
        let (card, mut gy) = group(b, y, false, t!("Синхронизация", "Sync", ja: "同期", pt: "Sincronização", zh: "同步"));
        let last = list.iter().map(|c| c.8).max().filter(|&at| at > 0).map_or_else(String::new, |at| cals::ago(now - at));
        let last = if syncing { t!("Синхронизация…", "Syncing…", ja: "同期中…", pt: "Sincronizando…", zh: "正在同步…").to_string() } else { last };
        let label = t!("Синхронизировать сейчас", "Sync now", ja: "今すぐ同期", pt: "Sincronizar agora", zh: "立即同步").to_string();
        b.put(if syncing || busy { 0 } else { SYNC }, Rect::new(x, gy, w, 42.0), K::Cal(C::Sync { label, last, spin: syncing }));
        gy += 42.0 + 2.0;
        b.text(Rect::new(x + 10.0, gy + 9.0, w - 20.0, 16.0), t!("Обновлять", "Update", ja: "更新", pt: "Atualizar", zh: "更新"), BODY, Tone::Ink);
        let seg = Rect::new(x + 7.0, gy + 32.0, w - 14.0, 34.0);
        let labels = [
            t!("Каждые 15 мин", "Every 15 min", ja: "15 分ごと", pt: "A cada 15 min", zh: "每 15 分钟"),
            t!("Раз в час", "Hourly", ja: "1 時間ごと", pt: "A cada hora", zh: "每小时"),
            t!("Вручную", "Manually", ja: "手動", pt: "Manual", zh: "手动"),
        ];
        b.put(0, seg, K::Shot(shot_page::S::Seg { labels: labels.map(String::from).to_vec(), cur: every as usize, base: EVERY, off: None }));
        for k in 0..3 {
            b.put(EVERY + k, Rect::new(seg.x + 3.0 + k as f32 * (seg.w - 6.0) / 3.0, seg.y + 3.0, (seg.w - 6.0) / 3.0, 28.0), K::Hit);
        }
        y = close(b, card, gy + 73.0);
    }
    let privacy = t!(
        "Адреса шифруются для вашей учётной записи Windows. Календари только читаются: WinRust ничего в них не меняет.",
        "Addresses are encrypted for your Windows account. Calendars are read-only: WinRust never changes them.",
        ja: "アドレスは Windows アカウント用に暗号化されます。カレンダーは読み取り専用です。",
        pt: "Os endereços são criptografados para sua conta do Windows. Somente leitura.",
        zh: "地址会针对你的 Windows 帐户加密。日历为只读。"
    );
    let lines = wrap(m, privacy, SMALL, CW - 20.0 - 24.0);
    let h = 17.4 * lines.len() as f32;
    b.put(0, Rect::new(PAD + 10.0, y + 12.0, CW - 20.0, h), K::Cal(C::Privacy(lines)));
    y + 12.0 + h + 4.0 + PAD
}

pub(super) fn draw(c: &mut Canvas<'_>, f: &mut Frame<'_>, it: &Item, s: &C, d: &Dc<'_>) {
    let r = it.r;
    match s {
        C::Row { name, sub, color, on, bad, fix, ctl_w } => {
            // the bin shows while the pointer is anywhere on the row
            let over = (0..4).any(|k| f.hover == Some(it.id + k));
            let (hot, show) = (f.tween(it.id, 0, f32::from(over), 140, EASE), f.tween(it.id, 1, f32::from(over), 140, EASE));
            c.fill(r, 11.0, Rgba::white(0.05 * hot));
            // the colour: a bar, hollow while the calendar is hidden or broken; a click gives it the next colour
            let (live, col) = (*on && !*bad, Rgba::hex(*color));
            let swatch = Rect::new(r.x + 6.0, r.y + 6.0, 20.0, 36.0);
            c.fill(swatch, 6.0, Rgba::white(0.08 * f.hover(it.id + 1, 140, EASE)));
            let bar = Rect::new(swatch.cx() - 2.0, swatch.cy() - 14.0, 4.0, 28.0);
            if live {
                c.fill(bar, 2.0, col);
            } else {
                c.ring(bar, 2.0, 1.5, col);
            }
            let bin = Rect::new(r.x + r.w - 6.0 - 30.0, r.y + 9.0, 30.0, 30.0);
            let ctl_x = bin.x - 10.0 - ctl_w;
            let (tx, tw) = (r.x + 36.0, ctl_x - 10.0 - (r.x + 36.0));
            c.text_fit(name, Rect::new(tx, r.y + 7.0, tw, 17.5), BODY, if live { INK } else { SOFT }, Align::Start);
            let dx = if *bad { 18.0 } else { 0.0 };
            if *bad {
                c.icon(WARN, (tx + 6.0, r.y + 34.0), 12.0, 2.2, BAD, 0.0);
            }
            c.text_fit(sub, Rect::new(tx + dx, r.y + 26.5, tw - dx, 15.0), TINY, if *bad { BAD } else { DIM }, Align::Start);
            match fix {
                Some(label) => {
                    let btn = Rect::new(ctl_x, r.cy() - 14.0, *ctl_w, 28.0);
                    c.fill(btn, 8.0, Rgba::white(0.08).mix(Rgba::white(0.14), f.hover(it.id + 2, 140, EASE)));
                    c.text(label, btn, LABEL, INK, Align::Center);
                }
                None => switch(c, f, it.id + 2, (ctl_x, r.cy() - 10.0), *on, d.accent),
            }
            let red = f.hover(it.id + 3, 140, EASE);
            c.fill(bin, 8.0, Rgba::css(229, 72, 77, 0.14 * red));
            c.icon(BIN, (bin.cx(), bin.cy()), 15.0, 1.9, DIM.mix(BAD, red).fade(show), 0.0);
        }
        C::Preview { day, count } => {
            c.fill(r, 12.0, Rgba::white(0.05));
            c.ring(r, 12.0, 1.0, Rgba::white(0.07));
            c.text(day, Rect::new(r.x + 14.0, r.y + 12.0, r.w - 28.0, 17.0), MEDIUM, INK, Align::Start);
            c.text(count, Rect::new(r.x + 14.0, r.y + 13.0, r.w - 28.0, 15.0), TINY, DIM, Align::End);
            // the mockup's three rows, fading out downwards (its mask)
            let rows = [(0x60a5fa, "10:00", "\u{2013}10:30", "Daily stand-up", "Work", 1.0), (0xa78bfa, "14:00", "\u{2013}15:00", "Design review", "Work", 0.8), (0xf472b6, "18:30", "\u{2013}20:00", "Ужин у родителей", "Семья", 0.3)];
            for (k, (col, from, to, text, cal, op)) in rows.into_iter().enumerate() {
                let y = r.y + 12.0 + 15.0 + 8.0 + k as f32 * 38.0;
                c.faded(op, |c| {
                    c.fill(Rect::new(r.x + 14.0, y + 7.0, 3.0, 24.0), 1.5, Rgba::hex(col));
                    c.text(from, Rect::new(r.x + 27.0, y + 4.0, 46.0, 16.0), MEDIUM.tabular(), SOFT, Align::Start);
                    c.text(to, Rect::new(r.x + 27.0, y + 20.0, 46.0, 14.0), Font::new(11.0, 400).tabular(), DIM, Align::Start);
                    c.text_fit(text, Rect::new(r.x + 77.0, y + 3.0, r.w - 91.0, 17.0), BODY, INK, Align::Start);
                    c.text_fit(cal, Rect::new(r.x + 77.0, y + 20.0, r.w - 91.0, 14.0), Font::new(11.0, 400), DIM, Align::Start);
                });
            }
        }
        C::Prov { glyph, name, sub } => {
            c.fill(r, 10.0, Rgba::white(0.06).mix(Rgba::white(0.11), f.hover(it.id, 140, EASE)));
            let tile = Rect::new(r.x + 8.0, r.cy() - 14.0, 28.0, 28.0);
            c.fill(tile, 8.0, Rgba::white(0.08));
            c.text(glyph, tile, Font::new(12.0, 600), SOFT, Align::Center);
            c.text_fit(name, Rect::new(r.x + 46.0, r.y + 6.0, r.w - 58.0, 16.5), MEDIUM, INK, Align::Start);
            c.text_fit(sub, Rect::new(r.x + 46.0, r.y + 23.0, r.w - 58.0, 14.0), Font::new(11.0, 400), DIM, Align::Start);
        }
        C::Add(label) => {
            let ink = d.accent.accent_text();
            c.fill(r, 11.0, Rgba::white(0.09 * f.hover(it.id, 140, SPRING)));
            c.icon(PLUS, (r.x + 20.0, r.cy()), 16.0, 2.2, ink, 0.0);
            c.text(label, Rect::new(r.x + 42.0, r.y, r.w - 52.0, r.h), MEDIUM, ink, Align::Start);
        }
        C::Card => {
            c.fill(r, 12.0, Rgba::white(0.05));
            c.ring(r, 12.0, 1.0, Rgba::white(0.07));
        }
        C::FormHead { title, prov } => {
            let pw = c.measure(prov, TINY).ceil();
            c.text_fit(title, Rect::new(r.x, r.y, r.w - pw - 8.0, r.h), Font::new(13.0, 600), INK, Align::Start);
            c.text(prov, r, TINY, DIM, Align::End);
        }
        C::Input { text, hint, focus, bad, lock, room } => {
            c.fill(r, 9.0, Rgba::white(0.07));
            match (*bad, *focus) {
                (true, _) => c.ring(r, 9.0, 1.5, BAD),
                (_, true) => c.ring(r, 9.0, 1.5, d.accent),
                _ => c.ring(r, 9.0, 1.0, Rgba::white(0.08)),
            }
            let mut x = r.x + 12.0;
            if *lock {
                c.icon(LOCK, (x + 7.0, r.cy()), 14.0, 2.0, DIM, 0.0);
                x += 22.0;
            }
            let tx = Rect::new(x, r.y, r.x + r.w - room - x, r.h);
            if text.is_empty() {
                c.text_fit(hint, tx, BODY, look::T4, Align::Start);
            }
            // what does not fit leaves through the left edge, so the end being typed stays in view
            let w = c.measure(text, BODY);
            let shown = Rect::new(tx.x - (w - tx.w + 2.0).max(0.0), tx.y, w.max(tx.w), tx.h);
            c.clipped(tx, |c| c.text(text, shown, BODY, INK, Align::Start));
            if *focus && (d.now / 530).is_multiple_of(2) {
                c.fill(Rect::new(tx.x + w.min(tx.w - 2.0) + 1.0, r.cy() - 8.0, 1.0, 16.0), 0.0, INK);
            }
        }
        C::Peek(show) => {
            c.fill(r, 7.0, Rgba::white(0.1 * f.hover(it.id, 140, EASE)));
            c.icon(if *show { EYE_OFF } else { EYE }, (r.cx(), r.cy()), 15.0, 1.9, SOFT, 0.0);
        }
        C::Btn { label, kind } => {
            let hot = if it.id == 0 { 0.0 } else { f.hover(it.id, 140, EASE) };
            match kind {
                0 | 1 => c.faded(if *kind == 1 { 0.75 } else { 1.0 }, |c| {
                    c.fill(r, 9.0, d.accent.accent_fill().mix(Rgba::pure_white(1.0), 0.12 * hot));
                    let dx = if *kind == 1 { 20.0 } else { 0.0 };
                    if *kind == 1 {
                        c.icon(SPIN_ARC, (r.x + 14.0 + 6.0, r.cy()), 12.0, 2.0, ON_ACCENT, (d.now % 700) as f32 / 700.0 * 360.0);
                    }
                    c.text(label, Rect::new(r.x + dx, r.y, r.w - dx, r.h), MEDIUM, ON_ACCENT, Align::Center);
                }),
                2 => {
                    c.fill(r, 7.0, Rgba::white(0.1).mix(Rgba::white(0.16), hot));
                    c.text(label, r, LABEL, INK, Align::Center);
                }
                _ => {
                    c.fill(r, 9.0, Rgba::white(0.08).mix(Rgba::white(0.14), hot));
                    c.text(label, r, MEDIUM, INK, Align::Center);
                }
            }
        }
        C::Lines { lines, bad } => {
            let dx = if *bad { 21.0 } else { 0.0 };
            if *bad {
                c.icon(WARN, (r.x + 6.5, r.y + 8.5), 13.0, 2.2, BAD, 0.0);
            }
            for (k, l) in lines.iter().enumerate() {
                c.text(l, Rect::new(r.x + dx, r.y + 17.0 * k as f32, r.w - dx, 17.0), SMALL, if *bad { BAD } else { DIM }, Align::Start);
            }
        }
        C::Swatch { color, on } => {
            let col = Rgba::hex(*color);
            c.circle(r.cx(), r.cy(), 10.0, col);
            if *on {
                c.ring(Rect::new(r.x - 4.0, r.y - 4.0, 28.0, 28.0), 14.0, 2.0, col);
            }
        }
        C::Sync { label, last, spin } => {
            let hot = if it.id == 0 { 0.0 } else { f.hover(it.id, 140, SPRING) };
            c.fill(r, 11.0, Rgba::white(0.09 * hot));
            c.icon(SYNC_ICON, (r.x + 19.0, r.cy()), 18.0, 1.8, SOFT, if *spin { (d.now % 1000) as f32 / 1000.0 * 360.0 } else { 0.0 });
            let lw = c.measure(last, SMALL).ceil();
            c.text_fit(label, Rect::new(r.x + 40.0, r.y, r.w - 50.0 - lw - 12.0, r.h), BODY, INK, Align::Start);
            c.text(last, Rect::new(r.x + 10.0, r.y, r.w - 20.0, r.h), SMALL, DIM, Align::End);
        }
        C::Privacy(lines) => {
            c.icon(SHIELD, (r.x + 7.0, r.y + 9.0), 14.0, 1.9, DIM, 0.0);
            for (k, l) in lines.iter().enumerate() {
                c.text(l, Rect::new(r.x + 24.0, r.y + 17.4 * k as f32, r.w - 24.0, 17.4), SMALL, DIM, Align::Start);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "https://calendar.google.com/calendar/ical/lime.work%40gmail.com/private-3f9a0c7e/basic.ics";

    fn laid(state: &str) -> SettingsPanel {
        let mut p = super::super::tests::panel(Page::Calendar, 0);
        p.cal.in_state(state);
        p.size(&mut super::super::tests::gfx());
        p
    }

    fn texts(p: &SettingsPanel) -> String {
        p.items
            .iter()
            .map(|it| match &it.k {
                K::Text { s, .. } => s.clone(),
                K::Cal(C::Row { name, sub, fix, .. }) => format!("{name}|{sub}|{}", fix.clone().unwrap_or_default()),
                K::Cal(C::Input { text, hint, .. }) => format!("[{text}|{hint}]"),
                K::Cal(C::Lines { lines, .. } | C::Privacy(lines)) => lines.join(" "),
                K::Cal(C::Btn { label, .. } | C::Add(label)) => label.clone(),
                K::Cal(C::FormHead { title, prov }) => format!("{title}|{prov}"),
                K::Cal(C::Sync { label, last, .. }) => format!("{label}|{last}"),
                K::Cal(C::Prov { name, sub, .. }) => format!("{name}|{sub}"),
                _ => String::new(),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_page_lists_the_calendars_and_never_their_addresses() {
        cals::demo("");
        let p = laid("");
        let t = texts(&p);
        for row in ["Work|Google \u{b7} 4 события|", "Семья|iCloud \u{b7} 2 события|", "Holidays|Google \u{b7} ", "Gym classes|Адрес перестал работать \u{b7} 1 ч назад|Исправить"] {
            assert!(t.contains(row), "{row} in\n{t}");
        }
        assert!(t.contains("Подключить календарь") && t.contains("Синхронизировать сейчас|2 мин назад") && t.contains("Адреса шифруются"));
        // a calendar that works has a switch, a broken one «Fix»; each has its colour and its bin
        let ids: Vec<i32> = p.items.iter().map(|it| it.id).filter(|i| (ROW..END).contains(i)).collect();
        assert_eq!(ids, (ROW..ROW + 16).collect::<Vec<_>>());
        assert_eq!(p.cal.tip(ROW + 2).as_deref(), Some("Скрыть в часах: Work"));
        assert_eq!((p.cal.tip(ROW + 13).as_deref(), p.cal.tip(ROW + 14), p.cal.tip(ROW + 15).as_deref()), (Some("Сменить цвет \u{b7} Gym classes"), None, Some("Отключить: Gym classes")));
        // the page is longer than the panel may be and scrolls under its head, like the Screenshots page
        assert!(p.size.1 <= shot_page::TOP + shot_page::VIEW + PAD);
        cals::demo("none");
    }

    #[test]
    fn the_form_shows_the_address_as_dots_and_forgets_it() {
        cals::demo("");
        let mut p = laid("form");
        let t = texts(&p);
        assert!(t.contains("Новый календарь|Google Calendar") && t.contains("[Work|Например, Работа]") && t.contains("Подключить") && t.contains("Секретный адрес в формате iCal"));
        // not a character of the address is on the page: sixty-four dots at most stand for it
        assert!(t.contains(&format!("[{}|https://calendar.google.com/\u{2026}]", "\u{2022}".repeat(64))));
        for part in ["private-3f9a0c7e", "lime.work", "basic.ics"] {
            assert!(!t.contains(part), "{part}");
        }
        // the eye shows it while it is pressed, and only in the field
        let mut cx = Cx::default();
        p.click(PEEK, Button::Left, &mut cx);
        p.size(&mut super::super::tests::gfx());
        assert_eq!(texts(&p).matches("private-3f9a0c7e").count(), 1);
        assert_eq!(p.cal.tip(PEEK).as_deref(), Some("Скрыть адрес"));
        // typing goes to the field that has the keyboard; Tab changes it; Esc closes the form and the address is gone
        p.text('x', &mut cx);
        assert!(p.cal.form.as_ref().is_some_and(|f| f.url == format!("{SECRET}x") && f.name == "Work"));
        assert!(p.cal.key(0x09, false));
        p.text('!', &mut cx);
        p.text('\u{8}', &mut cx);
        p.text('2', &mut cx);
        assert!(p.cal.form.as_ref().is_some_and(|f| f.url == format!("{SECRET}x") && f.name == "Work2"));
        assert!(p.typing() && p.escape() && p.cal.form.is_none() && !p.typing());
        p.size(&mut super::super::tests::gfx());
        assert!(!texts(&p).contains("private"));
        cals::demo("none");
    }

    #[test]
    fn a_wrong_address_is_said_in_the_form_and_nothing_is_connected() {
        cals::demo("none");
        let mut p = laid("");
        // nothing connected: the preview, the words and the four ways in; no sync group
        let t = texts(&p);
        assert!(t.contains("Встречи и праздники рядом с часами") && t.contains("Google Calendar|Ссылка iCal") && t.contains("Другой|Любая ссылка .ics") && !t.contains("Синхронизировать"));
        let mut cx = Cx::default();
        p.click(PROV + 1, Button::Left, &mut cx);
        p.size(&mut super::super::tests::gfx());
        let t = texts(&p);
        assert!(t.contains("Новый календарь|iCloud") && t.contains("[|webcal://p52-caldav.icloud.com/\u{2026}]") && t.contains("Публичный календарь"));
        // empty, then something that is no address
        p.click(OK, Button::Left, &mut cx);
        assert_eq!(p.cal.form.as_ref().and_then(|f| f.err), Some("Вставьте адрес календаря"));
        p.click(URL, Button::Left, &mut cx);
        "calendar.google.com/settings".chars().for_each(|ch| p.text(ch, &mut cx));
        assert_eq!(p.cal.form.as_ref().and_then(|f| f.err), None, "typing takes the error away");
        assert!(p.cal.key(0x0D, false));
        assert!(p.cal.form.as_ref().is_some_and(|f| f.bad && f.err.is_some_and(|e| e.starts_with("Это не похоже на адрес iCal"))));
        assert!(!cals::connected() && !cals::with(|b| b.connecting()));
        // a real address is handed over; while it is read the form waits and its fields do not change
        p.text('\u{7f}', &mut cx);
        SECRET.chars().for_each(|ch| p.text(ch, &mut cx));
        p.click(OK, Button::Left, &mut cx);
        assert!(cals::with(|b| b.connecting()) && p.cal.form.as_ref().is_some_and(|f| f.err.is_none()));
        p.text('z', &mut cx);
        p.click(PEEK, Button::Left, &mut cx);
        assert!(p.cal.form.as_ref().is_some_and(|f| f.url == SECRET && !f.show));
        p.size(&mut super::super::tests::gfx());
        assert!(texts(&p).contains("Подключаю…"));
        // the feed turns out to be no calendar: the form says so, and what was typed is still there to correct
        cals::with(|b| b.tried = Some(Err(Fail::NotCalendar)));
        p.cal.refresh();
        assert!(p.cal.form.as_ref().is_some_and(|f| f.err == Some("По этому адресу нет календаря") && f.url == SECRET));
        cals::demo("none");
    }
}
