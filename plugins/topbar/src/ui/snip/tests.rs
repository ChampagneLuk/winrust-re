use super::*;

use crate::ui::gfx::Gfx;

const M: IRect = IRect::new(0, 0, 2560, 1440);
const M2: IRect = IRect::new(2560, 0, 4480, 1080);

#[test]
fn a_new_selection_is_kept_to_the_monitor_whichever_way_it_is_dragged() {
    assert_eq!(drag_new((100, 200), (50, 30), M), IRect::new(50, 30, 100, 200));
    assert_eq!(drag_new((100, 200), (-40, 5000), M), IRect::new(0, 200, 100, 1440));
    // dragging onto the next monitor stops at the edge of the first
    assert_eq!(drag_new((2500, 100), (3000, 300), M), IRect::new(2500, 100, 2560, 300));
    assert_eq!(drag_new((3000, 100), (2000, 300), M2), IRect::new(2560, 100, 3000, 300));
}

#[test]
fn handles_resize_and_flip_and_the_body_moves_within_the_monitor() {
    let s = IRect::new(100, 100, 300, 200);
    assert_eq!(drag_grip(s, Grip::E, (50, 999), M), IRect::new(100, 100, 350, 200));
    assert_eq!(drag_grip(s, Grip::Nw, (-30, -20), M), IRect::new(70, 80, 300, 200));
    // dragging the right edge past the left one flips the rectangle
    assert_eq!(drag_grip(s, Grip::E, (-250, 0), M), IRect::new(50, 100, 100, 200));
    // the bottom edge stops at the monitor
    assert_eq!(drag_grip(s, Grip::S, (0, 5000), M), IRect::new(100, 100, 300, 1440));
    assert_eq!(drag_grip(s, Grip::Move, (-500, 3000), M), IRect::new(0, 1340, 200, 1440));
    // a selection bigger than the monitor stays pinned to its corner
    assert_eq!(IRect::new(-10, -10, 3000, 1500).moved_into(M), IRect::new(0, 0, 3010, 1510));
}

#[test]
fn a_recording_area_has_even_sides() {
    assert_eq!(IRect::new(10, 20, 651, 381).even(), IRect::new(10, 20, 650, 380));
    assert_eq!(IRect::new(0, 0, 640, 360).even(), IRect::new(0, 0, 640, 360));
}

#[test]
fn the_monitor_of_a_point_and_the_window_under_it() {
    let mons = [Mon { rect: M, scale: 1.0 }, Mon { rect: M2, scale: 1.0 }];
    assert_eq!(mon_at(&mons, (10, 10)), 0);
    assert_eq!(mon_at(&mons, (3000, 500)), 1);
    assert_eq!(mon_at(&mons, (3000, 1300)), 1, "below the shorter monitor: the nearest one");
    let wins = [Win { rect: IRect::new(100, 100, 500, 400), title: "front".into(), hwnd: 0 }, Win { rect: IRect::new(0, 0, 2560, 1440), title: "back".into(), hwnd: 0 }];
    assert_eq!(window_at(&wins, (200, 200)), Some(0));
    assert_eq!(window_at(&wins, (600, 600)), Some(1));
    assert_eq!(window_at(&wins, (3000, 600)), None);
}

#[test]
fn the_choices_survive_a_round_trip_and_bad_lines_keep_the_defaults() {
    let o = Opts { kind: Kind::Rec, mode: Mode::Window, clip: false, save: true, notify: false, delay: 5, mic: false, countdown: 0, ink: 2, width: 0 };
    assert_eq!(Opts::parse(&o.to_text()), o);
    assert_eq!((Opts::parse("ink=9\nwidth=3").ink, Opts::parse("ink=9\nwidth=3").width), (0, 1), "a colour and a width the popover does not have");
    let odd = Opts::parse("kind=rec\ndelay=7\nclip=maybe\nnonsense\nmode=full\ncountdown=5");
    assert_eq!((odd.kind, odd.mode, odd.delay, odd.clip, odd.countdown), (Kind::Rec, Mode::Full, 0, true, 5));
    assert_eq!(Opts::parse(""), Opts::default());
}

#[test]
fn the_popover_works_on_the_switches_and_the_wait_of_the_current_kind() {
    let mut o = Opts::default();
    assert_eq!(o.switches().len(), 3);
    o.toggle(1);
    o.set_wait(5);
    assert!(!o.save && o.delay == 5 && o.wait() == 5);
    o.kind = Kind::Rec;
    assert_eq!(o.switches().len(), 1);
    o.toggle(0);
    o.set_wait(0);
    assert!(!o.mic && o.countdown == 0 && o.delay == 5, "the other kind's choices stay");
}

fn picker(mode: Mode) -> Snip {
    let mons = vec![Mon { rect: M, scale: 1.0 }, Mon { rect: M2, scale: 1.25 }];
    let wins = vec![Win { rect: IRect::new(100, 100, 700, 500), title: "A".into(), hwnd: 0 }, Win { rect: IRect::new(2800, 100, 3400, 600), title: "B".into(), hwnd: 0 }];
    Snip::new(mons, wins, Opts { mode, ..Opts::default() }, 0, 0)
}

fn text_w(s: &str, f: Font) -> f32 {
    s.chars().count() as f32 * f.size * 0.55
}

#[test]
fn dragging_a_region_selects_it_then_the_handles_and_the_body_edit_it() {
    let mut s = picker(Mode::Region);
    assert_eq!(s.press((100, 100), Hit::Canvas, 0), Act::None);
    s.move_to((400, 300), 1);
    assert_eq!(s.target(), Some(IRect::new(100, 100, 400, 300)));
    assert!(!s.ready(), "still dragging: no action bar");
    s.release(2);
    assert!(s.ready());
    // the east handle
    assert_eq!(s.grip_at((400, 200)), Some(Grip::E));
    s.press((400, 200), Hit::Canvas, 3);
    s.move_to((500, 260), 4);
    s.release(5);
    assert_eq!(s.target(), Some(IRect::new(100, 100, 500, 300)));
    // inside it moves
    assert_eq!(s.grip_at((300, 200)), Some(Grip::Move));
    s.press((300, 200), Hit::Canvas, 6);
    s.move_to((310, 210), 7);
    s.release(8);
    assert_eq!(s.target(), Some(IRect::new(110, 110, 510, 310)));
    // a click outside starts afresh; one that drags nothing selects nothing
    s.press((900, 900), Hit::Canvas, 9);
    s.release(10);
    assert_eq!(s.target(), None);
}

#[test]
fn a_selection_starts_on_the_monitor_where_it_was_pressed_and_the_toolbar_follows() {
    let mut s = picker(Mode::Region);
    s.press((3000, 200), Hit::Canvas, 0);
    s.move_to((200, 900), 1);
    s.release(2);
    assert_eq!(s.active, 1);
    assert_eq!(s.target(), Some(IRect::new(2560, 200, 3000, 900)));
}

#[test]
fn window_mode_takes_the_window_under_the_pointer_and_full_screen_the_monitor() {
    let mut s = picker(Mode::Window);
    s.move_to((200, 200), 0);
    assert_eq!(s.showing(0), Some(IRect::new(100, 100, 700, 500)));
    assert_eq!(s.label_text(), "A · 600 × 400");
    s.move_to((1500, 900), 1);
    assert_eq!(s.showing(1), None);
    s.move_to((3000, 300), 2);
    assert_eq!(s.press((3000, 300), Hit::Canvas, 3), Act::Capture { copy_only: false });
    assert_eq!(s.target(), Some(IRect::new(2800, 100, 3400, 600)));
    let mut f = picker(Mode::Full);
    f.move_to((3000, 300), 0);
    assert_eq!(f.press((3000, 300), Hit::Canvas, 1), Act::Capture { copy_only: false });
    assert_eq!(f.target(), Some(M2));
}

#[test]
fn the_keys_and_the_controls_do_what_the_mockup_does() {
    let mut s = picker(Mode::Region);
    assert_eq!(s.key(Key::Char('v'), 0), Act::None);
    assert_eq!(s.opts.kind, Kind::Rec);
    s.key(Key::Char('F'), 1);
    assert_eq!((s.opts.mode, s.target()), (Mode::Full, Some(M)));
    s.key(Key::Char('w'), 2);
    assert_eq!(s.target(), None);
    s.press((0, 0), Hit::Ctl(Ctl::Gear), 3);
    assert!(s.opts_open);
    assert_eq!(s.key(Key::Esc, 4), Act::None, "Esc closes the popover first");
    assert!(!s.opts_open);
    assert_eq!(s.key(Key::Esc, 5), Act::Cancel);
    assert_eq!(s.press((0, 0), Hit::Ctl(Ctl::Close), 6), Act::Cancel);
    s.key(Key::Char('f'), 7);
    assert_eq!(s.key(Key::Enter, 8), Act::Capture { copy_only: false });
    assert_eq!(s.press((0, 0), Hit::Ctl(Ctl::Copy), 9), Act::Capture { copy_only: true });
}

#[test]
fn the_chrome_stands_where_the_mockup_puts_it() {
    let mut s = picker(Mode::Region);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    // the toolbar: 550 x 48, 16 down, in the middle of a 2560 wide monitor
    assert_eq!(lay.tool, Some(Rect::new(1005.0, 16.0, 550.0, 48.0)));
    assert_eq!(lay.rect_of(Ctl::Kind(Kind::Shot)), Some(Rect::new(1014.0, 23.0, 40.0, 34.0)));
    assert_eq!(lay.rect_of(Ctl::Mode(Mode::Window)), Some(Rect::new(1005.0 + 109.0 + 3.0 + 112.0, 23.0, 112.0, 34.0)));
    assert_eq!(lay.rect_of(Ctl::Gear), Some(Rect::new(1005.0 + 468.0, 22.0, 36.0, 36.0)));
    assert_eq!(lay.hit(1070.0, 30.0), Hit::Ctl(Ctl::Kind(Kind::Rec)));
    assert_eq!(lay.hit(10.0, 500.0), Hit::Canvas);
    assert_eq!(s.layout(1, &mut |t, f| text_w(t, f)).tool, None, "the other monitor has no toolbar");
    // a selection: the action bar below it, the size label above
    s.press((100, 100), Hit::Canvas, 0);
    s.move_to((400, 300), 1);
    s.release(2);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    let bar = lay.bar.expect("the action bar");
    assert_eq!((bar.y, bar.h), (312.0, 40.0));
    assert_eq!(lay.label.map(|l| l.y), Some(68.0));
    assert!(lay.rect_of(Ctl::Copy).is_some() && lay.rect_of(Ctl::Go).is_some() && lay.rect_of(Ctl::Cancel).is_some());
    // a selection at the bottom puts the bar above it
    s.press((100, 1300), Hit::Canvas, 3);
    s.move_to((400, 1400), 4);
    s.release(5);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    assert_eq!(lay.bar.map(|b| b.y), Some(1248.0));
    // the popover opens under the toolbar, right-aligned to it, 251 high with three switches
    s.opts_open = true;
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    let pop = lay.pop.expect("the popover");
    assert_eq!((pop.x + pop.w, pop.y, pop.h), (1555.0, 72.0, 251.0));
}

#[test]
fn the_control_makes_room_for_the_hours() {
    let w = |t: &str| pill_width(&mut |s, f| text_w(s, f), true, t);
    assert_eq!((w("0:07"), w("9:59")), (w("0:00"), w("0:00")));
    assert_eq!(w("12:34"), w("0:00"), "the box has a minimum that holds minutes");
    assert!(w("1:02:03") > w("0:00"), "hours do not fit it");
    assert_eq!(w("1:02:03"), w("9:59:59"));
}

#[test]
fn the_toolbar_on_a_narrow_monitor_keeps_its_close_button_on_screen() {
    let mons = vec![Mon { rect: IRect::new(0, 0, 1000, 800), scale: 2.0 }]; // 500 DIPs wide: narrower than the 550 toolbar
    let s = Snip::new(mons, vec![], Opts::default(), 0, 0);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    let close = lay.rect_of(Ctl::Close).expect("close");
    assert!(close.x >= 0.0 && close.x + close.w <= 500.0, "{close:?}");
}

#[test]
fn the_countdown_shows_each_second_and_fires_when_the_last_one_is_gone() {
    let mut c = Countdown::new(3);
    assert_eq!(c.shown(), 3);
    assert!(!c.tick());
    assert_eq!(c.shown(), 2);
    assert!(!c.tick());
    assert!(c.tick(), "the third second ends it");
    assert!(Countdown::new(0).tick(), "no wait fires at the first tick");
    // the choices of the popover are what start it: 0, 3 or 5 seconds, each kind with its own
    let mut o = Opts::default();
    o.set_wait(5);
    assert_eq!(Countdown::new(o.wait()).shown(), 5);
    o.kind = Kind::Rec;
    assert_eq!(Countdown::new(o.wait()).shown(), 3, "a recording counts down 3 s by default");
}

#[test]
fn the_clock_text_is_short_and_the_meter_follows_the_level() {
    assert_eq!(clock_text(24), "0:24");
    assert_eq!(clock_text(75), "1:15");
    assert_eq!(clock_text(3723), "1:02:03");
    let silent = meter_bars(0.0, 1.0);
    assert!(silent.iter().all(|&b| b == 0.0));
    assert!(meter_bars(1.0, 0.3).iter().all(|&b| (0.0..=1.0).contains(&b) && b > 0.4));
}

#[test]
fn the_recording_control_goes_under_the_area_only_when_the_area_touches_the_top() {
    assert_eq!(pill_top(Rect::new(300.0, 120.0, 840.0, 560.0), 900.0, false), 16.0);
    assert_eq!(pill_top(Rect::new(300.0, 0.0, 840.0, 400.0), 900.0, false), 414.0);
    assert_eq!(pill_top(Rect::new(0.0, 0.0, 1440.0, 900.0), 900.0, true), 16.0);
}

// ---- the strip of windows

fn raw(hwnd: isize, title: &str, r: (i32, i32, i32, i32), minimized: bool) -> RawWin {
    RawWin { hwnd, title: title.into(), rect: IRect::new(r.0, r.1, r.2, r.3), minimized }
}

/// Two monitors (2560 x 1440 and 1920 x 1080) and these windows, topmost first.
fn desktop() -> Vec<RawWin> {
    vec![
        raw(1, "P", (0, 600, 100, 1000), false),       // a small window in front of G: 10 % of it
        raw(2, "A", (100, 100, 700, 500), false),      // in sight
        raw(3, "B", (200, 150, 600, 450), false),      // behind A, wholly
        raw(4, "C", (300, 300, 900, 700), true),       // minimized
        raw(5, "D", (2800, 100, 3400, 600), false),    // on the other monitor
        raw(6, "E", (1000, 100, 1800, 800), false),    // in sight
        raw(7, "F", (1400, 100, 2200, 800), false),    // half of it behind E
        raw(8, "G", (0, 600, 1000, 1000), false),      // 90 % in sight
    ]
}

fn titles(strip: &[PickWin]) -> Vec<&str> {
    strip.iter().map(|w| w.title.as_str()).collect()
}

#[test]
fn the_strip_lists_what_is_in_sight_then_covered_then_minimized_then_other_monitors() {
    let mons = [Mon { rect: M, scale: 1.0 }, Mon { rect: M2, scale: 1.0 }];
    let strip = strip_of(&desktop(), &mons, 0);
    assert_eq!(titles(&strip), ["P", "A", "E", "G", "B", "F", "C", "D"], "z-order inside each group");
    let at: Vec<Where> = strip.iter().map(|w| w.at).collect();
    assert_eq!(at[..4], [Where::Visible; 4]);
    assert_eq!(at[4..], [Where::Covered, Where::Covered, Where::Minimized, Where::Monitor(1)]);
    assert_eq!(Where::Visible.tag(), None);
    assert!(Where::Monitor(1).tag().is_some_and(|t| t.ends_with('2')), "the tag counts monitors from 1");
    // seen from the other monitor: its own window is in sight, the rest is "Monitor 1" (a minimized one stays minimized)
    let from_2 = strip_of(&desktop(), &mons, 1);
    assert_eq!(titles(&from_2), ["D", "C", "P", "A", "B", "E", "F", "G"]);
    assert_eq!((from_2[0].at, from_2[1].at, from_2[2].at), (Where::Visible, Where::Minimized, Where::Monitor(0)));
}

#[test]
fn a_window_mostly_off_the_monitor_counts_by_what_is_on_it_and_one_wholly_off_is_covered() {
    let mons = [Mon { rect: M, scale: 1.0 }];
    let wins = [raw(1, "half", (2300, 100, 2820, 500), false), raw(2, "gone", (-900, 100, -300, 500), false)];
    let at: Vec<Where> = strip_of(&wins, &mons, 0).iter().map(|w| w.at).collect();
    assert_eq!(at, [Where::Visible, Where::Covered]);
}

#[test]
fn a_picture_is_cut_for_the_card_from_its_top_left_and_averaged() {
    // a wide window: scaled to the card's height, its right part is cut off (the card shows its first 280 columns)
    let (w, h) = (560, 168);
    let px: Vec<u32> = (0..w * h).map(|i| if (i % w) < 140 { 0xff00_00ff } else { 0xffff_0000 }).collect();
    let t = thumb_of(&px, w, h, 1.0).expect("a thumb");
    assert_eq!((t.w, t.h, t.px.len()), (140, 84, 140 * 84));
    assert_eq!(t.px[0], 0xff00_00ff, "the top left corner of the window is the card's");
    // two window columns to a card column: the colour changes at the card's column 70
    assert_eq!((t.px[69], t.px[70]), (0xff00_00ff, 0xffff_0000));
    // averaged: stripes of black and white are grey, not one of them
    let stripes: Vec<u32> = (0..280 * 168).map(|i| if (i % 280) % 2 == 0 { 0xff00_0000 } else { 0xffff_ffff }).collect();
    let g = thumb_of(&stripes, 280, 168, 1.0).expect("a thumb");
    let c = g.px[10] & 255;
    assert!((120..=135).contains(&c), "{c}");
    // a small window is blown up to cover the card, and a scale of 1.5 makes a picture of 210 x 126 pixels
    let tiny = thumb_of(&[0xff12_3456; 4], 2, 2, 1.5).expect("a thumb");
    assert_eq!((tiny.w, tiny.h, tiny.px[0]), (210, 126, 0xff12_3456));
    assert!(thumb_of(&[], 0, 0, 1.0).is_none() && thumb_of(&[0; 3], 2, 2, 1.0).is_none());
}

/// A picker on a 1440 x 900 monitor with `n` windows in sight in its strip (more than 7 do not fit).
fn strip_picker(n: usize, kind: Kind) -> Snip {
    let mons = vec![Mon { rect: IRect::new(0, 0, 1440, 900), scale: 1.0 }];
    let raws: Vec<RawWin> = (0..n).map(|i| raw(i as isize + 1, &format!("w{i}"), (10 + i as i32 * 60, 100, 50 + i as i32 * 60, 140), false)).collect();
    let wins: Vec<Win> = raws.iter().map(|r| Win { rect: r.rect, title: r.title.clone(), hwnd: r.hwnd }).collect();
    let mut s = Snip::new(mons.clone(), wins, Opts { mode: Mode::Window, kind, ..Opts::default() }, 0, 0);
    s.set_strip(strip_of(&raws, &mons, 0), 0);
    s
}

#[test]
fn the_strip_stands_where_the_mockup_puts_it() {
    let lay = strip_picker(7, Kind::Shot).layout(0, &mut |t, f| text_w(t, f));
    // seven cards: 24 + 7 * 150 + 6 * 8 wide, a 32 high head, 117 high cards, 20 above the bottom edge
    assert_eq!(lay.strip, Some(Rect::new(159.0, 709.0, 1122.0, 171.0)));
    assert_eq!(lay.cards[0], (0, Rect::new(171.0, 751.0, 150.0, 117.0)));
    assert_eq!(lay.cards[1].1.x, 171.0 + 158.0);
    assert_eq!(lay.scroll_max, 0.0);
    assert_eq!(lay.hit(200.0, 800.0), Hit::Ctl(Ctl::Pick(0)));
    assert_eq!(lay.hit(163.0, 800.0), Hit::Ctl(Ctl::Strip), "the strip's padding takes the press and does nothing");
    assert_eq!(lay.hit(700.0, 300.0), Hit::Canvas);
    // eleven do not fit: the strip stops at 1160, grows a scrollbar, and the wheel moves the cards
    let mut s = strip_picker(11, Kind::Shot);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    assert_eq!(lay.strip, Some(Rect::new(140.0, 699.0, 1160.0, 181.0)));
    assert_eq!(lay.scroll_max, 11.0 * 150.0 + 10.0 * 8.0 - 1136.0);
    s.scroll_by(100.0);
    assert_eq!(s.layout(0, &mut |t, f| text_w(t, f)).cards[0].1.x, 152.0 - 100.0);
    s.scroll_by(10_000.0);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    assert_eq!(lay.cards[10].1.x + 150.0, 152.0 + 1136.0, "the last card ends at the end of the view");
    s.scroll_by(-10_000.0);
    assert_eq!(s.layout(0, &mut |t, f| text_w(t, f)).cards[0].1.x, 152.0);
}

#[test]
fn a_card_under_the_pointer_outlines_its_window_and_lights_up_and_a_click_picks_it() {
    let mut s = strip_picker(5, Kind::Shot);
    assert!(s.strip_on());
    s.move_to((700, 400), 1); // the screen under the strip: nothing there
    s.point_at(Some(Ctl::Pick(2)), 2);
    assert!(s.over_strip());
    assert_eq!(s.showing(2), Some(IRect::new(130, 100, 170, 140)), "w2's frame");
    assert_eq!(s.label_text(), "w2 · 40 × 40");
    assert!((s.val(Ani::Lit(2), 1000) - 1.0).abs() < 1e-3 && s.val(Ani::Lit(1), 1000) < 1e-3);
    // the screen under the strip is not pointed at while the pointer is on it
    s.move_to((70, 120), 3);
    assert_eq!(s.hover, None);
    assert_eq!(s.press((200, 800), Hit::Ctl(Ctl::Pick(3)), 4), Act::Window(3));
    s.release(5);
    // pointing at a window on the screen lights its card; the card is the one of that window (the strip is in z-order here)
    s.point_at(None, 6);
    s.move_to((190, 120), 7);
    assert_eq!(s.hover, Some(3));
    assert!((s.val(Ani::Lit(3), 1000) - 1.0).abs() < 1e-3 && s.val(Ani::Lit(2), 1000) < 1e-3);
    // a card chosen is the selection and the strip goes away with it
    s.choose(IRect::new(130, 100, 170, 140), 8);
    assert!(!s.strip_on() && s.ready());
    assert_eq!(s.target(), Some(IRect::new(130, 100, 170, 140)));
}

#[test]
fn the_strip_comes_up_in_window_mode_only_and_goes_with_the_popover_and_the_countdown() {
    let mut s = strip_picker(3, Kind::Shot);
    assert!(s.strip_on());
    s.set_mode(Mode::Region, 1);
    assert!(!s.strip_on());
    s.set_mode(Mode::Window, 2);
    assert!(s.strip_on() && s.busy(100), "it slides in over .28 s");
    assert!(!s.busy(10_000));
    s.press((0, 0), Hit::Ctl(Ctl::Gear), 3);
    assert!(!s.strip_on());
    assert_eq!(s.key(Key::Esc, 4), Act::None);
    assert!(s.strip_on());
    s.counting = true;
    assert!(!s.strip_on());
    s.counting = false;
    // no windows: nothing to pick for a screenshot
    let mut none = strip_picker(0, Kind::Shot);
    assert!(!none.strip_on());
    assert_eq!(none.layout(0, &mut |t, f| text_w(t, f)).strip, None);
    // a recording offers the whole screen instead
    none.set_kind(Kind::Rec, 5);
    assert!(none.strip_on());
    let lay = none.layout(0, &mut |t, f| text_w(t, f));
    let to_full = lay.rect_of(Ctl::ToFull).expect("the button");
    assert_eq!((lay.strip.map(|r| r.h), to_full.h), (Some(56.0), 30.0));
    assert_eq!(none.press((0, 0), Hit::Ctl(Ctl::ToFull), 6), Act::None);
    assert_eq!((none.opts.mode, none.target()), (Mode::Full, Some(IRect::new(0, 0, 1440, 900))));
}

#[test]
fn a_recording_takes_what_is_on_this_screen_only() {
    let mons = vec![Mon { rect: M, scale: 1.0 }, Mon { rect: M2, scale: 1.0 }];
    let strip = strip_of(&desktop(), &mons, 0);
    let mut s = Snip::new(mons, Vec::new(), Opts { mode: Mode::Window, ..Opts::default() }, 0, 0);
    s.set_strip(strip, 0);
    let n = |s: &Snip| s.layout(0, &mut |t, f| text_w(t, f)).cards.len();
    assert_eq!(n(&s), 8);
    s.set_kind(Kind::Rec, 1);
    assert_eq!(n(&s), 7, "the window of the other monitor is not offered");
    s.set_kind(Kind::Shot, 2);
    assert_eq!(n(&s), 8);
}

// ---- marking up

/// A picker on one 1440 x 900 monitor with the region (100, 100)-(500, 400) chosen.
fn marked(k: f32) -> Snip {
    let mut s = Snip::new(vec![Mon { rect: IRect::new(0, 0, 1440, 900), scale: k }], vec![], Opts::default(), 0, 0);
    s.press((100, 100), Hit::Canvas, 0);
    s.move_to((500, 400), 1);
    s.release(2);
    s
}

fn draw(s: &mut Snip, t: Tool, pts: &[(i32, i32)]) {
    if s.tool() != Some(t) {
        s.press((0, 0), Hit::Ctl(Ctl::Tool(t)), 10);
    }
    s.press(pts[0], Hit::Canvas, 11);
    pts[1..].iter().for_each(|&p| s.move_to(p, 12));
    s.release(13);
}

#[test]
fn a_tool_draws_inside_the_selection_and_undo_and_redo_go_mark_by_mark() {
    let mut s = marked(1.0);
    draw(&mut s, Tool::Box, &[(150, 150), (250, 220)]);
    assert_eq!((s.marks()[0].rect(), s.marks()[0].ink, s.marks()[0].width), (IRect::new(150, 150, 250, 220), 0xff453a, 4));
    assert_eq!(s.target(), Some(IRect::new(100, 100, 500, 400)), "with a tool on, the selection is not dragged about");
    // a mark stays inside the selection
    draw(&mut s, Tool::Pen, &[(300, 300), (400, 350), (900, 950)]);
    assert_eq!(s.marks()[1].pts, [(300, 300), (400, 350), (500, 400)]);
    // a click, or a shape under 6 DIPs, is no mark
    draw(&mut s, Tool::Arrow, &[(300, 300), (304, 303)]);
    draw(&mut s, Tool::Pen, &[(300, 300)]);
    assert_eq!(s.marks().len(), 2);
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    assert!(lay.rect_of(Ctl::Undo).is_some(), "Undo comes with the first mark");
    s.key(Key::Ctrl('Z'), 20);
    s.key(Key::Ctrl('Z'), 21);
    s.key(Key::Ctrl('Z'), 22);
    assert!(s.marks().is_empty() && s.layout(0, &mut |t, f| text_w(t, f)).rect_of(Ctl::Undo).is_none());
    s.key(Key::Ctrl('Y'), 23);
    assert_eq!((s.marks().len(), s.marks()[0].tool), (1, Tool::Box), "the first one taken back last comes again first");
    draw(&mut s, Tool::Arrow, &[(300, 300), (350, 330)]);
    s.key(Key::Ctrl('Y'), 24);
    assert_eq!(s.marks().len(), 2, "a new mark ends what could be done again");
    // the same button switches the tool off: the selection moves again, the marks stay on the picture
    s.press((0, 0), Hit::Ctl(Ctl::Tool(Tool::Arrow)), 30);
    s.press((300, 200), Hit::Canvas, 31);
    s.move_to((310, 210), 32);
    s.release(33);
    assert_eq!(s.target(), Some(IRect::new(110, 110, 510, 410)));
    assert_eq!(s.marks()[0].rect(), IRect::new(150, 150, 250, 220));
    // another selection starts clean
    s.press((900, 700), Hit::Canvas, 40);
    s.move_to((1000, 800), 41);
    s.release(42);
    assert!(s.marks().is_empty());
}

#[test]
fn there_are_no_tools_for_a_recording_a_window_the_full_screen_or_after_a_delay() {
    let has = |s: &Snip| s.layout(0, &mut |t, f| text_w(t, f)).items.iter().any(|(c, _)| matches!(c, Ctl::Tool(_) | Ctl::Palette | Ctl::Undo));
    let mut s = marked(1.0);
    draw(&mut s, Tool::Blur, &[(150, 150), (250, 220)]);
    assert!(has(&s) && s.marks().len() == 1);
    // with a delay the screen is taken anew: marks made on this picture neither show nor go into that one
    s.opts.delay = 3;
    assert!(!has(&s) && s.marks().is_empty() && s.tool().is_none());
    s.opts.delay = 0;
    s.set_kind(Kind::Rec, 50);
    assert!(!has(&s) && s.marks().is_empty());
    let lay = s.layout(0, &mut |t, f| text_w(t, f));
    assert!(lay.rect_of(Ctl::Pin).is_none() && lay.rect_of(Ctl::Text).is_none() && lay.rect_of(Ctl::Go).is_some());
    s.set_kind(Kind::Shot, 51);
    assert_eq!(s.marks().len(), 1, "a look at the recording does not lose them");
    s.set_mode(Mode::Full, 52);
    assert!(!has(&s));
    assert!(s.layout(0, &mut |t, f| text_w(t, f)).rect_of(Ctl::Pin).is_some(), "the full screen can be pinned and read");
    s.set_mode(Mode::Region, 53);
    assert!(s.marks().is_empty(), "another mode starts clean");
}

#[test]
fn esc_closes_the_popover_then_lets_go_of_the_region_then_leaves() {
    let mut s = marked(1.0);
    draw(&mut s, Tool::Pen, &[(150, 150), (160, 160), (170, 150)]);
    s.press((0, 0), Hit::Ctl(Ctl::Palette), 60);
    assert_eq!(s.press((0, 0), Hit::Ctl(Ctl::Ink(2)), 61), Act::None);
    s.press((0, 0), Hit::Ctl(Ctl::Width(2)), 62);
    assert_eq!((s.opts.ink, s.opts.width), (2, 2));
    assert_eq!(s.key(Key::Esc, 63), Act::None);
    assert!(s.layout(0, &mut |t, f| text_w(t, f)).palette.is_none() && s.marks().len() == 1);
    assert_eq!(s.key(Key::Esc, 64), Act::None);
    assert!(s.target().is_none() && s.marks().is_empty());
    assert_eq!(s.key(Key::Esc, 65), Act::Cancel);
}

#[test]
fn the_keyboard_goes_along_the_action_bar_and_its_shortcuts_work() {
    let mut s = marked(1.0);
    assert_eq!(s.key(Key::Ctrl('C'), 0), Act::Capture { copy_only: true });
    assert_eq!(s.key(Key::Ctrl('S'), 0), Act::Save);
    assert_eq!(s.key(Key::Enter, 0), Act::Capture { copy_only: false }, "Enter is Done until Tab has gone to a button");
    let tab = |s: &mut Snip, back| {
        s.key(Key::Tab { back }, 1);
        s.focus
    };
    assert_eq!(tab(&mut s, false), Some(Ctl::Cancel));
    assert_eq!(tab(&mut s, false), Some(Ctl::Tool(Tool::Pen)));
    s.key(Key::Space, 2);
    assert_eq!(s.tool(), Some(Tool::Pen));
    (0..4).for_each(|_| _ = tab(&mut s, false));
    assert_eq!(s.focus, Some(Ctl::Palette));
    s.key(Key::Enter, 3);
    assert_eq!(tab(&mut s, false), Some(Ctl::Ink(0)), "the open popover is next");
    s.key(Key::Esc, 4);
    assert_eq!(s.focus, Some(Ctl::Palette));
    assert_eq!(tab(&mut s, false), Some(Ctl::Pin));
    assert_eq!(s.key(Key::Enter, 5), Act::Pin);
    assert_eq!(tab(&mut s, false), Some(Ctl::Text));
    assert_eq!(s.key(Key::Enter, 5), Act::Text);
    (0..2).for_each(|_| _ = tab(&mut s, false));
    assert_eq!(s.focus, Some(Ctl::Go));
    assert_eq!(tab(&mut s, false), Some(Ctl::Cancel), "and round again");
    assert_eq!(tab(&mut s, true), Some(Ctl::Go));
    // the mouse takes over
    s.press((0, 0), Hit::Chrome, 6);
    assert_eq!(s.focus, None);
    // with nothing chosen there is nothing to copy
    s.key(Key::Esc, 7);
    assert_eq!((s.key(Key::Ctrl('C'), 8), s.key(Key::Ctrl('S'), 8), tab(&mut s, false)), (Act::None, Act::None, None));
}

#[test]
fn the_action_bar_keeps_to_the_monitor_and_out_of_the_toolbars_way() {
    let at = |r: (i32, i32, i32, i32), size: (i32, i32), k: f32, palette: bool| {
        let mut s = Snip::new(vec![Mon { rect: IRect::new(0, 0, size.0, size.1), scale: k }], vec![], Opts::default(), 0, 0);
        s.press((r.0, r.1), Hit::Canvas, 0);
        s.move_to((r.2, r.3), 1);
        s.release(2);
        s.palette = palette;
        s.layout(0, &mut |t, f| text_w(t, f))
    };
    // below, its right end the selection's; the tools 2 apart, the groups 13
    let lay = at((452, 188, 972, 518), (1440, 900), 1.0, true);
    let (bar, pal) = (lay.bar.unwrap(), lay.palette.unwrap());
    assert_eq!((bar.x + bar.w, bar.y), (972.0, 530.0));
    let x = |c| lay.rect_of(c).unwrap().x - bar.x;
    assert_eq!((x(Ctl::Cancel), x(Ctl::Tool(Tool::Pen)), x(Ctl::Tool(Tool::Box)), x(Ctl::Palette)), (4.0, 49.0, 83.0, 185.0));
    assert_eq!((x(Ctl::Pin), x(Ctl::Text)), (230.0, 266.0));
    assert_eq!((pal.x - bar.x, pal.y - bar.y, pal.w, pal.h), (150.0, 48.0, 261.0, 40.0));
    assert_eq!(lay.hit(pal.x + 20.0, pal.y + 20.0), Hit::Ctl(Ctl::Ink(0)));
    assert_eq!(lay.hit(pal.x + 2.0, pal.y + 2.0), Hit::Chrome, "a press beside a swatch does not draw");
    // above when there is no room below, the popover above it
    let lay = at((452, 520, 972, 870), (1440, 900), 1.0, true);
    assert_eq!((lay.bar.unwrap().y, lay.palette.unwrap().y), (468.0, 420.0));
    assert_eq!(lay.label.unwrap().y, 528.0, "the size goes inside: the bar stands where it would be");
    // inside when neither end has room, or when the toolbar is there
    assert_eq!(at((300, 0, 1140, 900), (1440, 900), 1.0, false).bar.unwrap().y, 848.0);
    assert_eq!(at((300, 100, 1140, 900), (1440, 900), 1.0, false).bar.unwrap().y, 848.0);
    // a monitor of 480 DIPs: icons alone, and all of it on the screen
    let lay = at((40, 200, 900, 700), (960, 1080), 2.0, false);
    let bar = lay.bar.unwrap();
    assert!(lay.narrow && bar.x >= 8.0 && bar.x + bar.w <= 472.0, "{bar:?}");
    assert_eq!(lay.rect_of(Ctl::Copy).unwrap().w, 32.0);
}

/// Black letters' worth of noise on white: no two neighbours alike.
fn noise(w: i32, h: i32) -> Vec<u32> {
    (0..w * h).map(|i| if (i * 7919 + i / w * 104_729) % 5 < 2 { 0xff00_0000 } else { 0xffff_ffff }).collect()
}

/// What leaves the tool with a hidden part in it does not depend on what was there beyond the mean of each square: the letters are
/// gone, not covered.
#[test]
fn a_hidden_part_is_gone_from_the_picture_that_leaves_the_tool() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    let (w, h) = (300, 200);
    let mon = Mon { rect: IRect::new(0, 0, w, h), scale: 1.0 };
    let (sel, hidden) = (IRect::new(20, 10, 280, 190), IRect::new(60, 40, 180, 100));
    let mut g = Gfx::new(1.0).unwrap();
    let mut out = |screen: &[u32], lines: bool| {
        let mut s = Snip::new(vec![mon], vec![], Opts::default(), 0, 0);
        s.press((sel.l, sel.t), Hit::Canvas, 0);
        s.move_to((sel.r, sel.b), 1);
        s.release(2);
        draw(&mut s, Tool::Blur, &[(hidden.l, hidden.t), (hidden.r, hidden.b)]);
        draw(&mut s, Tool::Box, &[(200, 60), (260, 120)]);
        s.hide_parts(&[screen.to_vec()]);
        let mut px: Vec<u32> = (sel.t..sel.b).flat_map(|y| screen[(y * w + sel.l) as usize..(y * w + sel.r) as usize].to_vec()).collect();
        let was = px.clone();
        bake(&mut g, &mut px, sel, s.marks(), lines);
        (px, was)
    };
    let screen = noise(w, h);
    let (px, was) = out(&screen, true);
    let at = |x: i32, y: i32| ((y - sel.t) * sel.w() + x - sel.l) as usize;
    let inside: Vec<u32> = (hidden.t..hidden.b).flat_map(|y| (hidden.l..hidden.r).map(move |x| (x, y))).map(|(x, y)| px[at(x, y)]).collect();
    assert!(inside.iter().all(|p| p >> 24 == 255 && (60..230).contains(&(p & 255))), "no black and no white is left of the letters");
    // every square turned upside down: the same means, other letters, and the very same picture
    let mut other = screen.clone();
    for cy in 0..hidden.h() / 12 {
        for cx in 0..hidden.w() / 12 {
            for i in 0..72 {
                let p = |i: i32| ((hidden.t + cy * 12 + i / 12) * w + hidden.l + cx * 12 + i % 12) as usize;
                other.swap(p(i), p(143 - i));
            }
        }
    }
    assert!(other != screen);
    assert!(out(&other, true).0 == px, "nothing but the means of the squares is in it");
    // outside it, and away from the box, every pixel is the screen's
    assert!((sel.t..sel.b).all(|y| (sel.l..hidden.l).all(|x| px[at(x, y)] == was[at(x, y)])));
    // the box is drawn over the picture; for the reading of the text it is not, and the hidden part still is
    assert_eq!(px[at(200, 90)], 0xffff_453a, "the middle of the box's left line");
    let (plain, _) = out(&screen, false);
    assert_eq!(plain[at(200, 90)], was[at(200, 90)]);
    assert_eq!(plain[at(120, 70)], px[at(120, 70)]);
    // squares that never came: black, not the letters
    let mut px = was;
    bake(&mut g, &mut px, sel, &[Mark { pts: vec![(60, 40), (180, 100)], ..Mark::new(Tool::Blur, 0, 4, (0, 0)) }], true);
    assert!((hidden.t..hidden.b).all(|y| (hidden.l..hidden.r).all(|x| px[at(x, y)] == 0xff00_0000)));
}

#[test]
fn what_the_picker_shows_of_the_marks_is_what_leaves_it() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    for k in [1.0, 1.5] {
        let screen: Vec<u32> = (0..1440 * 900).map(|i| 0xff00_0000 | ((i % 1440) as u32 * 255 / 1440) << 16 | ((i / 1440) as u32 * 255 / 900) << 8 | 90).collect();
        let mut s = marked(k);
        draw(&mut s, Tool::Blur, &[(120, 120), (300, 200)]);
        draw(&mut s, Tool::Arrow, &[(420, 360), (330, 250)]);
        draw(&mut s, Tool::Pen, &[(130, 300), (180, 330), (230, 290)]);
        s.hide_parts(&[screen.clone()]);
        let sel = s.target().unwrap();
        let mut g = Gfx::new(k).unwrap();
        let mut px: Vec<u32> = (sel.t..sel.b).flat_map(|y| screen[(y * 1440 + sel.l) as usize..(y * 1440 + sel.r) as usize].to_vec()).collect();
        bake(&mut g, &mut px, sel, s.marks(), true);
        let mut shown = crate::ui::gfx::Surface::new();
        g.paint(&mut shown, 1440, 900, |c| {
            let p = c.pixels(&screen, 1440, 900);
            c.picture(p.as_ref().unwrap(), 0.0, 0.0);
            paint_marks(c, s.marks(), (0, 0), k);
        })
        .unwrap();
        // a few steps of the colour apart at most: the GPU's rounding
        let far = (0..sel.w() * sel.h())
            .filter(|i| {
                let (a, b) = (px[*i as usize], shown.pixels()[((sel.t + i / sel.w()) * 1440 + sel.l + i % sel.w()) as usize]);
                [16, 8, 0].iter().any(|s| ((a >> s) & 255).abs_diff((b >> s) & 255) > 6)
            })
            .count();
        assert!(far < 40, "at {k}: {far} pixels differ");
    }
}

#[test]
fn a_pinned_picture_keeps_its_proportions_and_its_least_and_greatest_size() {
    let mon = Mon { rect: IRect::new(0, 0, 1920, 1080), scale: 1.0 };
    let at = IRect::new(100, 100, 500, 300);
    let mut p = Pinned::new(at, mon);
    assert_eq!((p.zoom(), p.at), (1.0, at), "pixel for pixel where it was taken");
    // the edges resize it, the side across stays, the middle moves it
    assert_eq!([(99, 98), (300, 98), (501, 200), (300, 200), (90, 90), (496, 290)].map(|q| p.grip_at(q)), [Some(Grip::Nw), Some(Grip::N), Some(Grip::E), Some(Grip::Move), None, Some(Grip::Se)]);
    p.drag(at, Grip::E, (200, 0));
    assert_eq!(p.at, IRect::new(100, 100, 700, 400));
    p.drag(at, Grip::Nw, (-400, 0));
    assert_eq!(p.at, IRect::new(-300, -100, 500, 300));
    p.drag(at, Grip::Se, (-5000, -5000));
    assert_eq!((p.at.w(), p.at.h()), (128, 64), "not under 64");
    p.drag(at, Grip::Se, (9000, 9000));
    assert_eq!((p.at.w(), p.at.h()), (1920, 960), "not over the monitor");
    p.drag(at, Grip::Move, (10, -20));
    assert_eq!(p.at, IRect::new(110, 80, 510, 280));
    // the wheel: 10 % a notch, the point under the pointer stays
    let mut p = Pinned::new(at, mon);
    p.wheel(1.0, (300, 200));
    assert_eq!(p.at, IRect::new(80, 90, 520, 310));
    p.wheel(-1.0, (300, 200));
    assert_eq!((p.at, p.zoom()), (at, 1.0));
    // one that was taken smaller than the least size stays as it is
    let mut tiny = Pinned::new(IRect::new(0, 0, 40, 20), mon);
    tiny.wheel(-3.0, (0, 0));
    assert_eq!((tiny.at.w(), tiny.at.h()), (40, 20));
    // its chip has the size and the x; a small picture has room for the x alone
    let (chip, close) = p.chip(&mut |t, f| text_w(t, f));
    assert!(chip.x + chip.w == 392.0 && chip.w > 28.0 && close.x + close.w == 388.0);
    assert_eq!(tiny.chip(&mut |t, f| text_w(t, f)).0.w, 28.0);
}

#[test]
fn closing_stops_requesting_frames_after_fade_and_reports_closed() {
    let mut s = picker(Mode::Region);
    s.flash(1000);
    assert!(!s.flash_done(1100));
    assert!(s.flash_done(1320));
    s.close(1330);
    assert!(!s.flash_done(1400));
    assert!(!s.closed(1400));
    assert!(s.busy(1400));
    assert!(s.closed(1490));
    assert!(!s.busy(1490), "after the 160 ms fade, pacing must stop so WM_TIMER is never starved");
}
