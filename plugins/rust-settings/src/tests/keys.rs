//! The Shortcuts page: a line waits for a combination, takes it or says why not, and what is written to the file (the demo's: no
//! keyboard is hooked and no file of the user's is touched).

use super::*;
use crate::{app::MSG_KEY, keyspage};
use winrust_common::keys::{ALT, Act, CTRL, Keys, NONE, SHIFT, WIN};

const D: u32 = 0x44;
const E: u32 = 0x45;
const ESC: u32 = 0x1B;

fn is(act: Act) -> impl Fn(&Line) -> bool {
    move |l| matches!(l.row, Row::Key(_, a, _) if a == act)
}

fn line(s: &Settings, act: Act) -> &Line {
    s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| is(act)(l)).expect("the action is on the page")
}

/// The hook says `combo` was pressed.
fn pressed(s: &mut Settings, combo: u32) -> Cx {
    let mut cx = Cx::default();
    s.message(MSG_KEY, combo as usize, 0, &mut cx);
    cx
}

fn focused(cx: &Cx) -> Option<Id> {
    cx.reqs.iter().rev().find_map(|r| if let Req::Focus(i) = r { Some(*i) } else { None })
}

fn file(d: &Demo) -> String {
    os::Os::keys_text(d)
}

fn waits(s: &Settings) -> Option<Act> {
    s.rec.map(|r| r.0)
}

#[test]
fn the_page_stands_after_date_and_time_and_lists_every_action_with_its_keys() {
    assert_eq!((KEYS_PAGE, WU_PAGE), (TIME_PAGE + 1, KEYS_PAGE + 1));
    assert_eq!((page_for("shortcuts"), page_for("hotkeys"), page_for("keyboard"), page_for("time")), (KEYS_PAGE, KEYS_PAGE, KEYBOARD_PAGE, TIME_PAGE));
    let (s, _d) = win("keys");
    assert_eq!(s.pg.groups.iter().map(|g| g.rows.len()).collect::<Vec<_>>(), [0, 16, 3, 6], "and the choice for Win+I under the apps");
    assert_eq!(line(&s, Act::NextDisplay).opts, ["Win", "Shift", "\u{2192}"]);
    assert!(line(&s, Act::Disk).opts.is_empty() && !line(&s, Act::Disk).val.is_empty(), "not set");
    assert!(s.pg.groups[0].act.is_none(), "nothing to reset");
}

#[test]
fn a_line_waits_takes_a_combination_and_writes_only_what_differs() {
    let (mut s, d) = win("keys");
    let cx = press(&mut s, is(Act::Desktop), P_CTL);
    assert_eq!(waits(&s), Some(Act::Desktop));
    assert_eq!(focused(&cx), Some(id(&s, is(Act::Desktop), P_CTL + 1)), "the focus is on Cancel, not on Disable");
    let cx = pressed(&mut s, CTRL | ALT | D);
    assert_eq!((waits(&s), file(&d).as_str()), (None, "desk = Ctrl+Alt+D\r\n"));
    assert_eq!(d.log(), ["keys_record true", "keys_record false", "keys_save desk = Ctrl+Alt+D | "]);
    assert!(toasts(&cx)[0].contains("Ctrl + Alt + D"));
    assert_eq!(line(&s, Act::Desktop).opts, ["Ctrl", "Alt", "D"]);
    // the default pressed again is no line at all
    press(&mut s, is(Act::Desktop), P_CTL + 1);
    pressed(&mut s, WIN | D);
    assert_eq!(file(&d), "");
    assert_eq!(line(&s, Act::Desktop).on, Some(false));
}

#[test]
fn what_cannot_be_had_is_explained_and_the_line_goes_on_waiting() {
    let (mut s, d) = win("keys");
    press(&mut s, is(Act::Desktop), P_CTL);
    for combo in [WIN | 0x4C, D, SHIFT | D, WIN | E, CTRL | ALT | 0x54, CTRL | SHIFT | ESC, 0xAF] {
        pressed(&mut s, combo);
        assert_eq!(waits(&s), Some(Act::Desktop), "{combo:x}");
        assert!(s.rec_err.as_ref().is_some_and(|(a, why)| *a == Act::Desktop && !why.is_empty()), "{combo:x}");
    }
    assert_eq!(s.rec_err.as_ref().unwrap().1, keyspage::no_text(winrust_common::keys::No::Media, 0xAF));
    assert_eq!(file(&d), "", "nothing was written");
    // Esc leaves everything as it was
    pressed(&mut s, ESC);
    assert_eq!((waits(&s), s.rec_err.is_some(), file(&d).as_str()), (None, false, ""));
    assert_eq!(d.log(), ["keys_record true", "keys_record false"]);
}

#[test]
fn the_waiting_ends_with_a_click_elsewhere_another_window_another_page_the_window_or_the_time() {
    for how in 0..5 {
        let (mut s, d) = win("keys");
        press(&mut s, is(Act::Desktop), P_CTL);
        let mut cx = Cx::default();
        match how {
            0 => _ = press(&mut s, is(Act::Start), P_BODY),
            1 => s.activate(false, &mut cx),
            2 => s.goto(0, true),
            3 => assert!(s.close(&mut cx)),
            _ => s.tick(anim::now_ms() + 16_000, &mut cx),
        }
        assert_eq!(waits(&s), None, "{how}");
        assert_eq!(d.log()[..2], ["keys_record true", "keys_record false"], "the keyboard is let go: {how}");
        // a key that was on its way is nobody's
        pressed(&mut s, CTRL | ALT | D);
        assert_eq!(file(&d), "");
    }
}

#[test]
fn without_the_hook_the_windows_own_keys_do() {
    let (mut s, d) = win("keys");
    press(&mut s, is(Act::Disk), P_CTL);
    let mut cx = Cx::default();
    assert!(!s.key(0x11, Mods { ctrl: true, ..Mods::default() }, &mut cx), "Ctrl on its way");
    assert!(!s.key(0x09, Mods::default(), &mut cx) && !s.key(0x0D, Mods::default(), &mut cx), "Tab and Enter reach the buttons");
    assert!(s.key(D, Mods { ctrl: true, ..Mods::default() }, &mut cx));
    assert_eq!(file(&d), "disk = Ctrl+D\r\n");
}

#[test]
fn an_action_is_switched_off_but_never_the_way_to_the_task_manager() {
    let (mut s, d) = win("keys");
    press(&mut s, is(Act::Clipboard), P_CTL);
    press(&mut s, is(Act::Clipboard), P_CTL);
    assert_eq!((waits(&s), file(&d).as_str()), (None, "clip = none\r\n"));
    assert!(line(&s, Act::Clipboard).opts.is_empty() && line(&s, Act::Clipboard).on == Some(true));
    press(&mut s, is(Act::TaskManager), P_CTL);
    assert_eq!(s.key_buttons(Act::TaskManager, line(&s, Act::TaskManager)), [keyspage::Do::Cancel]);
    press(&mut s, is(Act::TaskManager), P_CTL);
    assert_eq!((waits(&s), file(&d).as_str()), (None, "clip = none\r\n"));
    // Start and Alt+Tab have no buttons at all
    let n = d.log().len();
    for p in P_CTL..P_CTL + 3 {
        press(&mut s, is(Act::Start), p);
        press(&mut s, is(Act::AltTab), p);
    }
    assert_eq!(d.log().len(), n);
}

#[test]
fn reset_gives_the_default_back_unless_another_action_has_it() {
    let (mut s, d) = win("keys-reset-taken");
    s.rec_err = None;
    press(&mut s, is(Act::Files), P_CTL);
    assert_eq!(s.rec_err, Some((Act::Files, keyspage::default_taken_text(WIN | E, Act::Disk))));
    assert!(d.log().is_empty(), "nothing is written over the other's");
    press(&mut s, is(Act::Disk), P_CTL);
    assert_eq!((file(&d).as_str(), s.rec_err.is_some()), ("files = Win+F\r\n", false));
    press(&mut s, is(Act::Files), P_CTL);
    assert_eq!(file(&d), "");
}

#[test]
fn reset_all_asks_for_a_second_click_and_leaves_the_rest_of_the_file() {
    let (mut s, d) = win("keys");
    assert!(os::Os::keys_save(&*d, "# mine\r\nterm = none\r\nwin-i = windows\r\n"));
    s.reread();
    click(&mut s, ID_GACT);
    assert_eq!(s.armed.as_deref(), Some(keyspage::RESET_ALL));
    assert!(file(&d).contains("term"), "the first click only asks");
    s.tick(anim::now_ms() + 4100, &mut Cx::default());
    assert_eq!(s.armed, None, "and not for long");
    click(&mut s, ID_GACT);
    let cx = click(&mut s, ID_GACT);
    assert_eq!(file(&d), "# mine\r\nwin-i = windows\r\n");
    assert_eq!(toasts(&cx).len(), 1);
    assert!(s.pg.groups[0].act.is_none());
}

#[test]
fn two_actions_on_one_combination_are_marked_and_the_defaults_windows_has_are_said() {
    let (s, _d) = win("keys-rows");
    let look = |a| if let Row::Key(_, _, l) = line(&s, a).row { l } else { unreachable!() };
    assert_eq!((look(Act::Centre), look(Act::Files)), (keyspage::Look::Warn, keyspage::Look::Warn));
    assert_eq!((look(Act::SnapLeft), look(Act::Desktop), look(Act::Screen)), (keyspage::Look::Dim, keyspage::Look::Plain, keyspage::Look::Warn));
    assert!(line(&s, Act::Terminal).sub.contains("Win + T"));
}

#[test]
fn what_the_bar_was_told_elsewhere_is_shown_and_a_reset_outlives_it() {
    let (mut s, d) = win("keys");
    d.set_keys_env(keyspage::Env { search_off: true, shot_key: CTRL | 0x70, ..keyspage::Env::OURS });
    s.reread();
    assert_eq!((line(&s, Act::Search).cur, line(&s, Act::Screen).cur), (Some(NONE as usize), Some((CTRL | 0x70) as usize)));
    click(&mut s, ID_GACT);
    click(&mut s, ID_GACT);
    let k = Keys::parse(&file(&d));
    assert_eq!((k.said(Act::Search), k.said(Act::Screen)), (Some(ALT | 0x20), Some(0x2C)), "said, or the bar's own setting would come back");
    assert!(s.pg.groups[0].act.is_none());
}

#[test]
fn a_file_that_cannot_be_written_is_said() {
    let (mut s, d) = win("keys");
    d.set_keys_ok(false);
    press(&mut s, is(Act::Desktop), P_CTL);
    let cx = pressed(&mut s, CTRL | ALT | D);
    assert_eq!((toasts(&cx).len(), line(&s, Act::Desktop).on), (1, Some(false)));
    assert!(!toasts(&cx)[0].contains("Ctrl"), "no word of a success");
}

#[test]
fn the_search_finds_actions_by_name_and_by_keys() {
    let (mut s, _d) = win("keys");
    s.search_apps("win + shift");
    assert_eq!(s.pg.groups.iter().map(|g| g.rows.len()).sum::<usize>(), 3, "the next display, the area, the recording");
    s.search_apps("zzzq");
    assert!(s.pg.groups.len() == 1 && !s.pg.groups[0].empty.is_empty());
}

#[test]
fn whose_settings_win_i_opens_is_a_choice_of_two() {
    let (mut s, d) = win("keys");
    press(&mut s, |l| l.key == "sc:win-i", P_SEG + 1);
    assert_eq!(file(&d), "win-i = windows\r\n");
    assert_eq!(choices(Op::WinI).unwrap().1, Some(1));
    press(&mut s, |l| l.key == "sc:win-i", P_SEG);
    assert_eq!(choices(Op::WinI).unwrap().1, Some(0));
}
