use super::paint::shrink;
use super::*;

fn facts() -> Facts {
    Facts { time: "03:57".into(), date: "Thu, 26 Nov".into(), battery: Some((98, false)), volume: Some((72, false)), reminder: None, notch: false, thin: false, hidden: false, motion: Anim::Full, opacity: 85, keep: false, max_line: false, pc: None }
}

fn track(title: &str, playing: bool, stamp: u64) -> Option<Track> {
    Some(Track { title: title.into(), artist: "Queen".into(), playing, place: Some(Place { at: 60_000, len: 225_000, stamp }), cover: None })
}

fn gfx() -> Gfx {
    // SAFETY: COM for WIC on this test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    Gfx::new(1.0).unwrap()
}

#[test]
fn which_size_when() {
    let w = |hover, pin, peek, folded| Want { hover, pin, peek, folded };
    let none = Want::default();
    // (thin, music): compact at rest; the line only when the setting asks for it and there is no music
    assert_eq!([(false, false), (false, true), (true, true), (true, false)].map(|(t, m)| size_of(none, t, m)), [Size::Compact, Size::Compact, Size::Compact, Size::Line]);
    // the pointer, a click and a new track each open it, whatever else is
    for want in [w(true, false, false, false), w(false, true, false, false), w(false, false, true, false), w(true, false, false, true), w(false, false, true, true)] {
        for (thin, music) in [(false, false), (true, false), (true, true)] {
            assert_eq!(size_of(want, thin, music), Size::Open, "{want:?}");
        }
    }
    // folded by a right click: a line, with music too
    assert_eq!(size_of(w(false, false, false, true), false, true), Size::Line);
}

#[test]
fn both_shapes_have_the_mockups_sizes() {
    let all = [(Size::Line, true), (Size::Compact, false), (Size::Compact, true), (Size::Open, false), (Size::Open, true)];
    let of = |notch| all.map(|(s, m)| form(s, m, notch)).map(|f| (f.w, f.h, f.top, f.r, f.pt));
    assert_eq!(of(false), [(96.0, 6.0, 8.0, 3.0, 0.0), (150.0, 32.0, 8.0, 16.0, 0.0), (230.0, 32.0, 8.0, 16.0, 0.0), (300.0, 84.0, 8.0, 38.0, 0.0), (380.0, 148.0, 8.0, 38.0, 0.0)]);
    assert_eq!(of(true), [(96.0, 10.0, 0.0, 3.0, 4.0), (150.0, 36.0, 0.0, 16.0, 4.0), (230.0, 36.0, 0.0, 16.0, 4.0), (300.0, 88.0, 0.0, 26.0, 4.0), (380.0, 152.0, 0.0, 26.0, 4.0)]);
    // the largest one and its shadow fit the window, in the middle of it
    let tall = Island::new(Facts { notch: true, pc: Some(Default::default()), ..facts() }, 0).form_of(Size::Open);
    assert_eq!((form(Size::Open, true, true).h + PC_ROW, tall.h), (188.0, 88.0 + PC_ROW));
    let b = hit_box(Size::Open, Form { h: 188.0, ..form(Size::Open, true, true) });
    assert!(b.cx() == WIN.0 / 2.0 && b.x >= 42.0 && b.y + b.h + 10.0 + 42.0 <= WIN.1 + 1e-3);
    // what catches the mouse is the island alone, and a margin round the line
    assert_eq!(hit_box(Size::Compact, form(Size::Compact, false, false)), Rect::new(159.0, 8.0, 150.0, 32.0));
    assert_eq!(hit_box(Size::Line, form(Size::Line, false, false)), Rect::new(186.0 - 12.0, 8.0, 96.0 + 24.0, 6.0 + 12.0));
    assert_eq!(hit_box(Size::Line, form(Size::Line, false, true)), Rect::new(174.0, 0.0, 120.0, 22.0));
}

#[test]
fn the_buttons_are_where_they_are_drawn() {
    let mut i = Island::new(facts(), 0);
    i.set_track(track("A", true, 0), 0);
    let at = |i: &Island, x: f32, y: f32| i.zone(44.0 + x, y);
    assert_eq!(at(&i, 190.0, 8.0 + 120.0), None, "the compact view has none");
    i.wants(0, |w| w.pin = true);
    assert_eq!([131.0, 161.0, 167.0, 173.0, 207.0, 219.0, 249.0, 255.0].map(|x| at(&i, x, 128.0)), [Some(Zone::Prev), Some(Zone::Prev), None, Some(Zone::Play), Some(Zone::Play), Some(Zone::Next), Some(Zone::Next), None]);
    assert_eq!(at(&i, 380.0 - 54.0, 8.0 + 30.0), Some(Zone::Pin));
    assert_eq!(at(&i, 350.0, 128.0), None, "the battery is there");
    i.set_facts(Facts { battery: None, notch: true, ..facts() }, 0);
    assert_eq!((at(&i, 350.0, 124.0), at(&i, 190.0, 4.0 + 102.5)), (Some(Zone::Volume), Some(Zone::Play)), "the notch's contents stand 4 px lower");
    // a click counts where it began
    i.point(Some(Zone::Play), 0);
    i.press(0);
    assert_eq!(i.release(50), Some(Some(1)));
    i.press(60);
    i.point(None, 70);
    assert_eq!((i.release(80), i.release(90)), (None, None));
    i.press(100);
    assert_eq!(i.release(110), Some(None), "the island itself");
}

#[test]
fn the_date_of_the_open_clock_is_a_button_that_opens_the_month() {
    let mut g = gfx();
    let mut i = Island::new(Facts { battery: None, ..facts() }, 0);
    i.wants(0, |w| w.pin = true);
    assert_eq!(i.zone(222.0, 62.0), None, "there is no date to point at before it is painted");
    i.frame(&mut g, 5000);
    let d = i.date.get();
    assert!(d.w > 20.0 && d.h > 16.0, "the painter says where the date is: {d:?}");
    assert_eq!(i.zone(d.cx(), d.cy()), Some(Zone::Date));
    assert_eq!(i.zone(d.x - 2.0, d.y - 20.0), None, "the clock above it is not the button");
    // a click that goes down and comes up on the date is a date click, and one that began elsewhere is not
    assert!(i.point(Some(Zone::Date), 5100));
    i.press(5100);
    assert_eq!(i.release(5150), Some(None));
    assert!(i.date_clicked());
    i.point(None, 5200);
    i.press(5200);
    i.point(Some(Zone::Date), 5210);
    i.release(5250);
    assert!(!i.date_clicked(), "it went down on the island itself");
    // a hovered date survives the island being asked again what it wants
    i.point(Some(Zone::Date), 5300);
    i.wants(5300, |w| w.peek = false);
    assert_eq!(i.hot, Some(Zone::Date));
    // with music the clock is not there: no date button
    i.set_track(track("A", true, 0), 5400);
    assert_ne!(i.zone(d.cx(), d.cy()), Some(Zone::Date));
}

#[test]
fn a_title_runs_only_when_it_does_not_fit() {
    let mut g = gfx();
    let mut long = |title: &str, open: bool| {
        let mut i = Island::new(facts(), 0);
        i.set_track(track(title, true, 0), 0);
        i.wants(0, |w| w.pin = open);
        (i.long(&mut g), i.pace(&mut g, 5000))
    };
    let (short, wide) = ("Bohemian", "Several Species of Small Furry Animals Gathered Together in a Cave");
    assert_eq!([long(short, false), long(short, true)], [(false, Pace::Every(EQ_MS)); 2]);
    assert_eq!([long(wide, false), long(wide, true)], [(true, Pace::Every(RUN_MS)); 2]);
    assert_eq!([long("Bohemian Rhapsody Live", false).0, long("Bohemian Rhapsody Live", true).0], [true, false], "the open view has more room");
    // the mockup's speeds: round(25 * .19 + 3) and round(91 * .2 + 3) seconds for one pass, after a rest of 1.6 s
    assert_eq!((run_ms(25, false), run_ms(91, true)), (8000.0, 21000.0));
    assert_eq!([0, 1600, 1600 + 4000, 1600 + 8000].map(|t| run_at(t, 8000.0, 200.0)), [0.0, 0.0, 100.0, 0.0]);
}

#[test]
fn a_paused_title_stands_where_it_was() {
    let mut i = Island::new(facts(), 0);
    i.set_track(track("A", true, 0), 1000);
    i.set_track(track("A", false, 0), 5000);
    assert_eq!(i.ran, (4000, None));
    i.set_track(track("A", true, 0), 9000);
    assert_eq!(i.ran, (4000, Some(9000)));
    i.set_track(track("B", true, 0), 9500);
    assert_eq!(i.ran, (0, Some(9500)), "another title starts anew");
}

#[test]
fn another_track_that_plays_is_worth_a_look() {
    assert_eq!((LEAVE_MS, PEEK_MS), (220, 3000));
    let mut i = Island::new(facts(), 0);
    assert!(i.set_track(track("A", true, 0), 0));
    assert!(!i.set_track(track("A", false, 0), 10) && !i.set_track(track("A", true, 0), 20), "paused and resumed");
    assert!(i.set_track(track("B", true, 0), 30));
    assert!(!i.set_track(track("C", false, 0), 40), "changed while it is paused");
    assert!(!i.set_track(track("", true, 0), 50), "a player between two tracks");
    assert!(!i.set_track(None, 60));
    i.flip(70);
    assert!(!i.music, "no session: nothing to flip");
}

#[test]
fn at_rest_nothing_is_painted() {
    let mut g = gfx();
    let mut i = Island::new(facts(), 0);
    assert_eq!(i.pace(&mut g, 100), Pace::Screen, "it fades in");
    let _ = i.frame(&mut g, 100);
    assert!(i.frame(&mut g, 2000), "the last frame of the motion");
    for s in 0..60 {
        i.set_facts(facts(), 3000 + s * 1000);
        assert!(!i.frame(&mut g, 3000 + s * 1000));
    }
    assert_eq!(i.pace(&mut g, 63_000), Pace::Rest);
    i.set_facts(Facts { time: "03:58".into(), ..facts() }, 63_000);
    assert!(i.frame(&mut g, 63_000) && !i.frame(&mut g, 64_000), "the minute changed: one frame");
}

#[test]
fn music_moves_only_while_it_can_be_seen() {
    let mut g = gfx();
    let mut i = Island::new(facts(), 0);
    i.set_track(track("A", true, 0), 0);
    let mut pace = |i: &Island| i.pace(&mut g, 10_000);
    assert_eq!(pace(&i), Pace::Every(50));
    i.set_facts(Facts { hidden: true, ..facts() }, 0);
    assert_eq!(pace(&i), Pace::Rest, "behind a full-screen program");
    i.set_facts(Facts { motion: Anim::Off, ..facts() }, 0);
    assert_eq!(pace(&i), Pace::Rest, "motion is off");
    i.set_facts(facts(), 0);
    i.wants(0, |w| w.folded = true);
    assert_eq!(pace(&i), Pace::Rest, "the line shows no equalizer");
    i.wants(0, |w| w.folded = false);
    i.set_track(track("A", false, 0), 0);
    assert_eq!(pace(&i), Pace::Rest, "paused");
}

#[test]
fn without_motion_a_change_is_there_at_once_and_the_seconds_still_count() {
    let mut g = gfx();
    let mut i = Island::new(Facts { motion: Anim::Off, ..facts() }, 0);
    i.set_track(track("A", true, 0), 0);
    i.wants(0, |w| w.pin = true);
    assert!((i.w.value(0), i.h.value(0)) == (380.0, 148.0) && !i.moving(0) && i.fade(0) == (1.0, 0.0));
    assert!(i.frame(&mut g, 0) && !i.frame(&mut g, 900) && i.frame(&mut g, 1000), "a frame for each second of the track");
}

#[test]
fn the_progress_jumps_smoothly_only_where_the_player_jumped() {
    let mut i = Island::new(facts(), 0);
    i.set_track(track("A", true, 0), 0);
    let at = |at, stamp| Some(Track { place: Some(Place { at, len: 225_000, stamp }), ..track("A", true, 0).unwrap() });
    i.set_track(at(65_100, 5000), 5000);
    assert!(!i.jump.running(5001), "the player's clock and ours agree");
    i.set_track(at(165_000, 6000), 6000);
    assert!(i.jump.running(6001) && i.jump.value(6000) < -0.4 && i.jump.value(6500) == 0.0);
    assert_eq!([0, 84_900, 3_723_000].map(clock), ["0:00", "1:24", "1:02:03"]);
}

#[test]
fn a_cover_is_made_small_by_its_means() {
    let c = Cover { side: 4, px: (0..16).map(|i| 0xff00_0000 | if i % 4 < 2 { 100 } else { 200 } | (i / 8 * 80) << 8).collect() };
    assert_eq!(shrink(&c, 2, 2, (0.0, 0.0, 1.0, 1.0)), [0xff00_0064, 0xff00_00c8, 0xff00_5064, 0xff00_50c8]);
    assert_eq!(shrink(&c, 1, 1, (0.0, 0.0, 1.0, 1.0)), [0xff00_2896]);
    assert_eq!(shrink(&c, 8, 8, (0.0, 0.25, 1.0, 0.75)).len(), 64, "larger than the cover");
}

#[test]
fn the_equalizer_stays_in_its_box() {
    for ms in (0..1800).step_by(7) {
        assert!((0..4).all(|i| (0.25..=1.0).contains(&eq_bar(i, ms))));
    }
    assert_eq!((eq_bar(0, 0), eq_bar(0, 450), eq_bar(0, 900)), (0.25, 1.0, 0.25));
}

#[test]
fn a_maximized_window_makes_it_the_line_near_the_edge_and_music_may_keep_it_open() {
    let mut isl = Island::new(Facts { max_line: true, ..facts() }, 0);
    isl.set_track(track("Bohemian Rhapsody", true, 0), 0);
    assert_eq!(isl.size(), Size::Line);
    assert_eq!(isl.hit_box().y, 0.0, "the pointer stopped at the screen's edge is on it");
    isl.wants(0, |w| w.hover = true); // the pointer rested on it
    assert_eq!(isl.size(), Size::Open);
    // "Stay open while music plays" does not hold it open over the window (the board's island folds whatever plays)...
    let mut isl = Island::new(Facts { max_line: true, keep: true, ..facts() }, 0);
    isl.set_track(track("Bohemian Rhapsody", true, 0), 0);
    assert_eq!(isl.size(), Size::Line);
    assert_eq!((isl.form_of(Size::Line).top, isl.hit_box().h), (3.0, 3.0 + 6.0 + 4.0), "3 from the edge, 4 under it catch the pointer");
    isl.wants(0, |w| w.peek = true); // ...a new track still shows itself for its 3 s
    assert_eq!(isl.size(), Size::Open);
    // the notch folds to the same line
    let notch = Island::new(Facts { max_line: true, notch: true, ..facts() }, 0);
    assert_eq!((notch.size(), notch.form_of(Size::Line)), (Size::Line, isl.form_of(Size::Line)));
    let mut isl = Island::new(Facts { keep: true, ..facts() }, 0);
    isl.set_track(track("Bohemian Rhapsody", true, 0), 0);
    assert_eq!(isl.size(), Size::Open, "it plays: it stays open");
    isl.wants(0, |w| w.folded = true);
    assert_eq!(isl.size(), Size::Line, "folded by hand, it folds");
    isl.wants(0, |w| w.folded = false);
    isl.flip(0);
    assert_eq!(isl.size(), Size::Compact, "paused: it rests again");
}

#[test]
fn a_volume_key_shows_the_volume_in_the_compact_island_for_a_moment() {
    let mut g = gfx();
    let still = |f: Facts| Facts { motion: Anim::Off, ..f };
    // over the clock, the music, the line and an island that only the music keeps open; then each is what it was
    for (f, music, before) in [(facts(), false, Size::Compact), (Facts { thin: true, ..facts() }, false, Size::Line), (Facts { max_line: true, ..facts() }, true, Size::Line), (Facts { keep: true, ..facts() }, true, Size::Open)] {
        let mut i = Island::new(still(f), 0);
        i.set_track(track("A", true, 0).filter(|_| music), 0);
        assert_eq!(i.size(), before);
        assert!(i.show_volume(Some((40, false)), 0));
        assert_eq!((i.size(), i.w.value(0), i.level.value(0)), (Size::Compact, 230.0, 0.4));
        assert!(i.layer[C_VOL].op.value(0) == 1.0 && i.layer[C_MUSIC].op.value(0) == 0.0 && i.layer[C_CLOCK].op.value(0) == 0.0);
        assert_eq!(i.pace(&mut g, 10_000), Pace::Rest, "the volume stands still, whatever plays");
        i.show_volume(None, 1200);
        assert_eq!(i.size(), before);
    }
    // open for the pointer it has no place for it (the pill shows it then), but on a desktop PC the music's view has
    let mut i = Island::new(facts(), 0);
    i.wants(0, |w| w.pin = true);
    assert!(!i.show_volume(Some((40, false)), 0) && i.size() == Size::Open);
    i.set_facts(Facts { battery: None, ..facts() }, 0);
    i.set_track(track("A", true, 0), 0);
    assert!(i.show_volume(Some((44, false)), 0) && i.facts().volume == Some((44, false)));
}

#[test]
fn the_pcs_readings_stand_beside_the_clock_and_under_the_open_island_and_the_music_goes_first() {
    let mut g = gfx();
    let pc = |s: &str| Some(["CPU", "40%", "2K", s].map(String::from));
    let f = |s: &str| Facts { thin: true, motion: Anim::Off, pc: pc(s), ..facts() };
    let mut i = Island::new(f("1K"), 0);
    // with "Fold to a thin line" too: there is something to see
    assert_eq!((i.size(), i.hit_box()), (Size::Compact, Rect::new(WIN.0 / 2.0 - 166.0, 8.0, 332.0, 32.0)));
    assert!(i.layer[C_PC].op.value(0) == 1.0 && i.layer[C_CLOCK].op.value(0) == 0.0);
    assert!(i.frame(&mut g, 0) && !i.frame(&mut g, 1000), "the same values: nothing is painted");
    i.set_facts(f("2K"), 2000);
    assert!(i.frame(&mut g, 2000));
    i.wants(2000, |w| w.pin = true);
    assert_eq!((i.hit_box().w, i.hit_box().h), (300.0, 84.0 + 36.0));
    // the music takes the compact island, and a new reading is no reason to paint; open, both are there
    i.set_track(track("A", false, 0), 3000);
    assert_eq!((i.hit_box().w, i.hit_box().h), (380.0, 148.0 + 36.0));
    i.wants(3000, |w| w.pin = false);
    assert_eq!(i.hit_box().w, 230.0);
    assert!(i.layer[C_MUSIC].op.value(3000) == 1.0 && i.layer[C_PC].op.value(3000) == 0.0);
    i.frame(&mut g, 3000);
    i.set_facts(f("3K"), 4000);
    assert!(!i.frame(&mut g, 4000));
    // beside a maximized window it is the line
    i.set_track(None, 5000);
    i.set_facts(Facts { max_line: true, ..f("4K") }, 5000);
    assert_eq!(i.size(), Size::Line);
}
