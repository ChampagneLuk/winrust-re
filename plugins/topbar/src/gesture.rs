//! Three-finger gestures of a precision touchpad (#993-#995): a tap opens search, a swipe down shows the desktop, a swipe to
//! a side opens the bar's switcher, goes on through it and switches when the fingers lift.
//!
//! Windows runs these in Explorer, so without it nothing happens, and the bar reads the touchpad's own contacts (Raw Input, a
//! window of its own; Windows gets every report as before). With Explorer there, what it does itself stays its own: its search
//! and its switcher. Only the swipe down is taken then: with its taskbar hidden, as the bar hides it, Explorer's does nothing.
//!
//! The rule is pure (contacts in, acts out); only the lower half talks to Windows. No timers, nothing polled: without a
//! precision touchpad not one message arrives.
use super::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidP_GetUsageValue, HidP_GetUsages, HidP_GetValueCaps, HidP_Input};
use windows_sys::Win32::UI::Input::{GetRawInputData, GetRawInputDeviceInfoW, RAWHID, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIDI_PREPARSEDDATA, RIM_TYPEHID, RegisterRawInputDevices};

// ---------- the rule ----------

/// What the fingers ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Search,
    Desktop,
    /// The switcher, on the next window (`back`: the one before), like Alt+Tab and Alt+Shift+Tab.
    Switch { back: bool },
    /// The fingers moved on by another step: the next card (`back`: the one before).
    Step { back: bool },
    /// Lifted: to the chosen window.
    Commit,
    /// A fourth finger: the switcher closes without switching (four-finger gestures are Windows').
    Cancel,
}

/// A contact as the pad reports it: `tip` it touches, `sure` it is a finger (the pad's Confidence; a palm is not), where, in
/// 0..1 of the pad.
#[derive(Debug, Clone, Copy)]
struct Contact {
    tip: bool,
    sure: bool,
    x: f32,
    y: f32,
}

/// Puts a frame together from HID reports: the first report of a frame says how many contacts it has, and a pad that sends
/// them one per report goes on with a count of 0 (hybrid mode). Gives the touching fingers of each complete frame.
#[derive(Default)]
struct Frames {
    left: usize,
    fingers: Vec<(f32, f32)>,
}

impl Frames {
    fn report(&mut self, count: usize, contacts: impl IntoIterator<Item = Contact>) -> Option<Vec<(f32, f32)>> {
        if count > 0 {
            self.left = count;
            self.fingers.clear();
        }
        if self.left == 0 {
            return None;
        }
        for c in contacts.into_iter().take(self.left) {
            self.left -= 1;
            if c.tip && c.sure {
                self.fingers.push((c.x, c.y));
            }
        }
        (self.left == 0).then(|| std::mem::take(&mut self.fingers))
    }
}

/// A tap: down and up again within this time, the fingers having moved less than [`STILL`].
const TAP_MS: u64 = 300;
const STILL: f32 = 0.04;
/// How far three fingers travel, in parts of the pad, before it is a swipe; and for each further card after that.
const SWIPE: f32 = 0.12;
const STEP: f32 = 0.15;

#[derive(Default, Clone, Copy)]
enum State {
    #[default]
    Idle,
    /// Fewer than three fingers so far, the first since this time.
    Down { since: u64 },
    /// Three fingers with no direction yet: where they met, and whether they have stayed there.
    Three { since: u64, x: f32, y: f32, still: bool },
    /// The switcher is open: the x where the last card was chosen.
    Switching { x: f32 },
    /// Decided, or not ours: nothing more until every finger is lifted.
    Spent,
}

#[derive(Default)]
struct Tracker(State);

impl Tracker {
    /// One frame of touching fingers at `now` (ms).
    fn frame(&mut self, now: u64, fingers: &[(f32, f32)]) -> Option<Act> {
        let n = fingers.len();
        if n == 0 {
            return match std::mem::take(&mut self.0) {
                State::Switching { .. } => Some(Act::Commit),
                State::Three { since, still: true, .. } if now.saturating_sub(since) <= TAP_MS => Some(Act::Search),
                _ => None,
            };
        }
        if n > 3 {
            let open = matches!(self.0, State::Switching { .. });
            self.0 = State::Spent;
            return open.then_some(Act::Cancel);
        }
        let (x, y) = fingers.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n as f32, a.1 + p.1 / n as f32));
        let since = match self.0 {
            State::Idle => now,
            State::Down { since } => since,
            State::Three { since, x: x0, y: y0, still } if n == 3 => {
                let (dx, dy) = (x - x0, y - y0);
                if dx.abs().max(dy.abs()) < SWIPE {
                    self.0 = State::Three { since, x: x0, y: y0, still: still && dx.abs().max(dy.abs()) < STILL };
                    return None;
                }
                if dy.abs() >= dx.abs() {
                    // y grows downwards on the pad; up is Task view, which is not the bar's here
                    self.0 = State::Spent;
                    return (dy > 0.0).then_some(Act::Desktop);
                }
                self.0 = State::Switching { x };
                return Some(Act::Switch { back: dx < 0.0 });
            }
            State::Switching { x: x0 } if n == 3 && (x - x0).abs() >= STEP => {
                // one card a step, counted from where the last was chosen: back and forth stays where the fingers are
                self.0 = State::Switching { x: x0 + STEP * (x - x0).signum() };
                return Some(Act::Step { back: x < x0 });
            }
            // a finger that lifts or lands for a moment (pads report such blips) keeps the start
            _ => return None,
        };
        self.0 = if n == 3 { State::Three { since, x, y, still: true } } else { State::Down { since } };
        None
    }
}

/// Whether the act is the bar's to do, by Windows' own touchpad settings (`PrecisionTouchPad`'s `ThreeFingerSlideEnabled`:
/// 1 or unset "switch apps and show desktop", 2 "switch desktops and show desktop", anything else something of Windows';
/// `ThreeFingerTapEnabled`: 1 or unset search) and by whether Explorer is there to do it itself.
fn ours(act: Act, slide: Option<u32>, tap: Option<u32>, explorer: bool) -> bool {
    match act {
        Act::Search => !explorer && matches!(tap, None | Some(1)),
        Act::Desktop => matches!(slide, None | Some(1 | 2)),
        Act::Switch { .. } => !explorer && matches!(slide, None | Some(1)),
        // of a switch that was the bar's: `SWIPING` says whether there is one
        Act::Step { .. } | Act::Commit | Act::Cancel => true,
    }
}

// ---------- the touchpad ----------

const DIGITIZER: u16 = 0x0D; // HID usage page; its usage 5 is a touch pad, which only precision touchpads expose
const TOUCH_PAD: u16 = 0x05;
const TIP_SWITCH: u16 = 0x42;
const CONFIDENCE: u16 = 0x47;
const CONTACT_COUNT: u16 = 0x54;
const GENERIC: u16 = 0x01; // HID usage page: generic desktop (X 0x30, Y 0x31)

/// One touchpad: the layout of its reports and, for each finger collection, the largest X and Y.
struct Pad {
    device: isize,
    layout: Vec<u64>, // HIDP_PREPARSED_DATA, kept 8-byte aligned
    fingers: Vec<(u16, f32, f32)>,
}

thread_local! {
    static PADS: RefCell<Vec<Pad>> = const { RefCell::new(Vec::new()) };
    static STATE: RefCell<(Frames, Tracker)> = RefCell::default();
    /// The bar's switcher is open for a swipe.
    static SWIPING: Cell<bool> = const { Cell::new(false) };
}

/// Asks for the touchpad's reports, also while another window has the focus, through a hidden window of its own.
pub(crate) unsafe fn listen(hi: HINSTANCE) {
    let class = wide("WinRustTouchpad");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), hi, null());
    let pad = RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: TOUCH_PAD, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
    if !hwnd.is_null() {
        RegisterRawInputDevices(&pad, 1, size_of::<RAWINPUTDEVICE>() as u32);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        input(lp);
    }
    DefWindowProcW(hwnd, msg, wp, lp) // it frees what WM_INPUT holds
}

/// The layout of a pad seen for the first time.
unsafe fn open_pad(device: isize) -> Option<Pad> {
    let mut n = 0u32;
    GetRawInputDeviceInfoW(device as _, RIDI_PREPARSEDDATA, null_mut(), &mut n);
    let mut layout = vec![0u64; (n as usize).div_ceil(8)];
    if n == 0 || GetRawInputDeviceInfoW(device as _, RIDI_PREPARSEDDATA, layout.as_mut_ptr().cast(), &mut n) == u32::MAX {
        return None;
    }
    let mut caps: Vec<HIDP_VALUE_CAPS> = vec![zeroed(); 64];
    let mut len = caps.len() as u16;
    if HidP_GetValueCaps(HidP_Input, caps.as_mut_ptr(), &mut len, layout.as_ptr() as isize) != HIDP_STATUS_SUCCESS {
        return None;
    }
    caps.truncate(len as usize);
    let usage = |c: &HIDP_VALUE_CAPS| if c.IsRange { c.Anonymous.Range.UsageMin } else { c.Anonymous.NotRange.Usage };
    let max = |link: u16, u: u16| caps.iter().find(|c| c.UsagePage == GENERIC && c.LinkCollection == link && usage(c) == u).map(|c| c.LogicalMax as f32);
    let fingers = caps
        .iter()
        .filter(|c| c.UsagePage == GENERIC && usage(c) == 0x30)
        .filter_map(|c| Some((c.LinkCollection, max(c.LinkCollection, 0x30)?, max(c.LinkCollection, 0x31)?)))
        .filter(|&(_, x, y)| x > 0.0 && y > 0.0)
        .collect();
    Some(Pad { device, layout, fingers })
}

/// One report: its contact count and its finger collections.
unsafe fn read_report(pad: &Pad, report: *mut u8, len: u32) -> (usize, Vec<Contact>) {
    let pp = pad.layout.as_ptr() as isize;
    let value = |page: u16, link: u16, usage: u16| {
        let mut v = 0u32;
        (HidP_GetUsageValue(HidP_Input, page, link, usage, &mut v, pp, report, len) == HIDP_STATUS_SUCCESS).then_some(v)
    };
    let contacts = pad
        .fingers
        .iter()
        .map(|&(link, xmax, ymax)| {
            let mut on = [0u16; 8];
            let mut n = on.len() as u32;
            let ok = HidP_GetUsages(HidP_Input, DIGITIZER, link, on.as_mut_ptr(), &mut n, pp, report, len) == HIDP_STATUS_SUCCESS;
            let on = if ok { &on[..n as usize] } else { &[] };
            let (x, y) = (value(GENERIC, link, 0x30).unwrap_or(0), value(GENERIC, link, 0x31).unwrap_or(0));
            Contact { tip: on.contains(&TIP_SWITCH), sure: on.contains(&CONFIDENCE), x: x as f32 / xmax, y: y as f32 / ymax }
        })
        .collect();
    (value(DIGITIZER, 0, CONTACT_COUNT).unwrap_or(0) as usize, contacts)
}

/// WM_INPUT: the reports it holds, put into frames, and what the fingers asked for done.
unsafe fn input(lp: LPARAM) {
    let head = size_of::<RAWINPUTHEADER>() as u32;
    let mut n = 0u32;
    GetRawInputData(lp as _, RID_INPUT, null_mut(), &mut n, head);
    let mut buf = vec![0u64; (n as usize).div_ceil(8)];
    let data = head as usize + 8; // RAWHID: dwSizeHid, dwCount, then the reports
    if (n as usize) < data || GetRawInputData(lp as _, RID_INPUT, buf.as_mut_ptr().cast(), &mut n, head) == u32::MAX {
        return;
    }
    let base = buf.as_mut_ptr().cast::<u8>();
    let h = &*base.cast::<RAWINPUTHEADER>();
    let hid = &*base.add(head as usize).cast::<RAWHID>();
    let (size, count) = (hid.dwSizeHid as usize, hid.dwCount as usize);
    if h.dwType != RIM_TYPEHID || size == 0 || data + size * count > n as usize {
        return;
    }
    let device = h.hDevice as isize;
    let acts: Vec<Act> = PADS.with_borrow_mut(|pads| {
        let i = match pads.iter().position(|p| p.device == device) {
            Some(i) => i,
            None => {
                let Some(pad) = open_pad(device) else { return Vec::new() };
                pads.push(pad);
                pads.len() - 1
            }
        };
        let now = ui::anim::now_ms();
        STATE.with_borrow_mut(|(frames, tracker)| {
            (0..count)
                .filter_map(|r| {
                    let (contact_count, contacts) = read_report(&pads[i], base.add(data + r * size), size as u32);
                    tracker.frame(now, &frames.report(contact_count, contacts)?)
                })
                .collect()
        })
    });
    acts.into_iter().for_each(|a| act(a));
}

/// A surface of the shell's in front (Task view, Explorer's search or Start: CoreWindows of their own): a swipe down closes it
/// there, and must not show the desktop as well.
unsafe fn shell_surface_in_front() -> bool {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(GetForegroundWindow(), cls.as_mut_ptr(), cls.len() as i32);
    String::from_utf16_lossy(&cls[..n.max(0) as usize]) == "Windows.UI.Core.CoreWindow"
}

unsafe fn act(a: Act) {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";
    let setting = |name| i18n::reg::get_dword(KEY, name); // read when a gesture is made, so a change is followed at once
    if !ours(a, setting("ThreeFingerSlideEnabled"), setting("ThreeFingerTapEnabled"), system_switcher()) {
        return;
    }
    let bar = BAR.load(Relaxed) as HWND;
    match a {
        // the message of Alt+Space: the bar's search, on the monitor the pointer is on
        Act::Search => _ = PostMessageW(bar, ALT_SPACE, 0, 0),
        Act::Desktop if !shell_surface_in_front() => show_desktop(),
        Act::Desktop => {}
        // the messages the keyboard hook posts for Alt+Tab, its arrows and Alt's release
        Act::Switch { back } if !SWITCHING.load(Relaxed) => {
            SWIPING.set(true);
            SWITCHING.store(true, Relaxed);
            PostMessageW(bar, ALT_TAB, usize::from(back), 0);
        }
        Act::Step { back } if SWIPING.get() && SWITCHING.load(Relaxed) => _ = PostMessageW(bar, ALT_TAB, usize::from(back), 0),
        Act::Commit | Act::Cancel if SWIPING.replace(false) && SWITCHING.swap(false, Relaxed) => {
            _ = PostMessageW(bar, ALT_UP, usize::from(a == Act::Cancel), 0);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three fingers around (x, y).
    fn three(x: f32, y: f32) -> [(f32, f32); 3] {
        [(x - 0.1, y), (x, y + 0.02), (x + 0.1, y)]
    }

    /// A recording: each step is a time (ms) and the fingers then. What came out of it.
    fn play(t: &mut Tracker, steps: &[(u64, &[(f32, f32)])]) -> Vec<Act> {
        steps.iter().filter_map(|&(at, f)| t.frame(at, f)).collect()
    }

    /// Three fingers moving from the middle by (dx, dy) in `ms`, then lifted.
    fn swipe(dx: f32, dy: f32, ms: u64) -> Vec<Act> {
        let mut t = Tracker::default();
        let mut out: Vec<Act> = (0..=10u64).filter_map(|i| t.frame(1000 + ms * i / 10, &three(0.5 + dx * i as f32 / 10.0, 0.4 + dy * i as f32 / 10.0))).collect();
        out.extend(t.frame(1000 + ms + 8, &[]));
        out
    }

    #[test]
    fn a_tap_is_three_fingers_down_and_up_again_quickly_in_place() {
        let mut t = Tracker::default();
        let (all, two) = (three(0.5, 0.4), [(0.4, 0.4), (0.5, 0.4)]);
        // they land and lift one after another, and drift a little
        assert_eq!(play(&mut t, &[(1000, &two[..1]), (1010, &two), (1020, &all), (1100, &three(0.51, 0.41)), (1110, &two), (1120, &two[..1]), (1130, &[])]), [Act::Search]);
        assert_eq!(play(&mut t, &[(2000, &all), (2050, &[])]), [Act::Search], "and again");
    }

    #[test]
    fn resting_or_moving_slowly_is_no_tap() {
        let mut t = Tracker::default();
        let all = three(0.5, 0.4);
        assert_eq!(play(&mut t, &[(1000, &all), (1400, &all), (1410, &[])]), [], "held too long");
        // the time runs from the first finger: two that scrolled a while and a third that joined them is no tap
        assert_eq!(play(&mut t, &[(2000, &all[..2]), (2900, &all), (2950, &[])]), []);
        assert_eq!(play(&mut t, &[(3000, &all), (3100, &three(0.57, 0.4)), (3150, &all), (3200, &[])]), [], "moved away and back");
        assert_eq!(swipe(0.0, 0.08, 2000), [], "a slow creep short of a swipe");
        assert_eq!(swipe(0.0, 0.4, 2000), [Act::Desktop], "a slow swipe is still a swipe");
    }

    #[test]
    fn swipes_down_and_sideways() {
        assert_eq!(swipe(0.0, 0.4, 100), [Act::Desktop]);
        assert_eq!(swipe(0.02, 0.2, 100), [Act::Desktop]);
        assert_eq!(swipe(0.0, -0.4, 100), [], "up is Task view: not the bar's");
        // past 0.12 it opens on the next window, past another 0.15 it goes on by one
        assert_eq!(swipe(0.35, 0.0, 200), [Act::Switch { back: false }, Act::Step { back: false }, Act::Commit]);
        assert_eq!(swipe(-0.15, 0.02, 100), [Act::Switch { back: true }, Act::Commit]);
    }

    #[test]
    fn going_back_while_switching_steps_back_and_lifting_one_by_one_commits_once() {
        let mut t = Tracker::default();
        let steps = [three(0.5, 0.4), three(0.65, 0.4), three(0.81, 0.4), three(0.74, 0.4), three(0.64, 0.4)];
        let out: Vec<Act> = steps.iter().filter_map(|f| t.frame(1000, f)).collect();
        assert_eq!(out, [Act::Switch { back: false }, Act::Step { back: false }, Act::Step { back: true }]);
        assert_eq!(play(&mut t, &[(1100, &[(0.6, 0.4)]), (1110, &[]), (1120, &[])]), [Act::Commit]);
    }

    #[test]
    fn two_and_four_fingers_are_not_ours() {
        let mut t = Tracker::default();
        for i in 0..10 {
            let y = 0.3 + i as f32 * 0.05;
            assert_eq!(t.frame(1000 + i, &[(0.4, y), (0.6, y)]), None, "scrolling");
        }
        assert_eq!(t.frame(1100, &[]), None);
        assert_eq!(play(&mut t, &[(2000, &[(0.4, 0.4), (0.6, 0.4)]), (2050, &[])]), [], "a two-finger tap");
        let four = |y: f32| [(0.2, y), (0.4, y), (0.6, y), (0.8, y)];
        assert_eq!(play(&mut t, &[(3000, &three(0.5, 0.3)), (3010, &four(0.3)), (3020, &three(0.5, 0.8)), (3030, &four(0.8)), (3040, &[])]), []);
        let switching = play(&mut t, &[(4000, &three(0.5, 0.4)), (4010, &three(0.7, 0.4)), (4020, &four(0.4)), (4030, &[])]);
        assert_eq!(switching, [Act::Switch { back: false }, Act::Cancel], "a fourth finger closes the switcher");
    }

    #[test]
    fn a_blip_keeps_the_start() {
        let mut t = Tracker::default();
        assert_eq!(play(&mut t, &[(1000, &three(0.5, 0.3)), (1010, &[(0.4, 0.35), (0.5, 0.35)]), (1020, &three(0.5, 0.5))]), [Act::Desktop]);
    }

    fn finger(x: f32, sure: bool) -> Contact {
        Contact { tip: true, sure, x, y: 0.4 }
    }

    #[test]
    fn a_palm_is_not_a_finger() {
        let mut f = Frames::default();
        assert_eq!(f.report(3, [finger(0.3, true), finger(0.5, true), finger(0.9, false)]).map(|v| v.len()), Some(2), "two fingers and a palm are two");
        assert_eq!(f.report(4, [finger(0.3, true), finger(0.4, true), finger(0.5, true), finger(0.9, false)]).map(|v| v.len()), Some(3), "a resting palm does not make them four");
    }

    #[test]
    fn a_frame_sent_one_contact_a_report_is_put_together() {
        let mut f = Frames::default();
        // five finger collections in a report, only the first `count` mean anything
        let idle = Contact { tip: false, sure: false, x: 0.0, y: 0.0 };
        assert_eq!(f.report(2, [finger(0.3, true), finger(0.5, true), idle, idle, idle]).map(|v| v.len()), Some(2));
        assert_eq!(f.report(3, [finger(0.3, true)]), None);
        assert_eq!(f.report(0, [finger(0.5, true)]), None);
        assert_eq!(f.report(0, [finger(0.7, true)]).map(|v| v.len()), Some(3));
        assert_eq!(f.report(0, [finger(0.7, true)]), None, "no frame under way");
        assert_eq!(f.report(1, [Contact { tip: false, sure: true, x: 0.3, y: 0.4 }]), Some(vec![]), "lifted");
    }

    #[test]
    fn windows_settings_and_explorer_decide_what_is_the_bars() {
        let switch = Act::Switch { back: false };
        for (slide, desktop, switches) in [(None, true, true), (Some(1), true, true), (Some(2), true, false), (Some(0), false, false), (Some(3), false, false), (Some(0xFFFF), false, false)] {
            assert_eq!((ours(Act::Desktop, slide, None, false), ours(switch, slide, None, false)), (desktop, switches), "{slide:?}");
        }
        assert!(ours(Act::Search, None, None, false) && ours(Act::Search, Some(0), Some(1), false));
        for tap in [Some(0), Some(2), Some(3), Some(4)] {
            assert!(!ours(Act::Search, None, tap, false), "{tap:?}");
        }
        // with Explorer there its search and its switcher are its own: nothing happens twice
        assert!(!ours(Act::Search, None, None, true) && !ours(switch, None, None, true));
        assert!(ours(Act::Desktop, None, None, true));
    }
}
