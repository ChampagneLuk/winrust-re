//! The model (the old tests that still apply).

use super::*;
use crate::app::Fid;

#[test]
fn toggle_state_follows_value_and_default() {
    assert!(is_on(Some(0), 0, 1)); // dark theme: value 0 is "on"
    assert!(!is_on(Some(1), 0, 1));
    assert!(!is_on(None, 0, 1)); // no value: light theme
    assert!(!is_on(None, 1, 0)); // accent on title bars is off by default
}

#[test]
fn every_page_has_its_keys_and_its_title() {
    assert_eq!(pages().len(), PAGE_KEYS.len());
    assert_eq!(page_for("ms-settings:network-status"), 3);
    assert!((0..PAGES).all(|p| !page_title(p).is_empty()));
}

#[test]
fn the_arrangement_picture_maps_both_ways_and_keeps_displays_inside() {
    let mons = [display::Mon { x: 0, y: 0, w: 1920, h: 1080, primary: true }, display::Mon { x: 1920, y: 0, w: 1280, h: 1024, primary: false }];
    let bx = Box4 { left: 100, top: 20, right: 500, bottom: 180 };
    let m = arr_map(&mons, bx);
    let (x0, y0) = m.dev(0, 0);
    let (x1, y1) = m.dev(3200, 1080);
    assert!(x0 >= bx.left && y0 >= bx.top && x1 <= bx.right && y1 <= bx.bottom);
    let (bx2, by2) = m.dev(1920, 500);
    assert!((m.desk(bx2, by2).0 - 1920).abs() <= 8 && (m.desk(bx2, by2).1 - 500).abs() <= 8); // round trip within a few pixels
}

#[test]
fn slider_maps_position_to_whole_percent() {
    assert_eq!(slider_value(100, 100, 300), 0.0);
    assert_eq!(slider_value(200, 100, 300), 0.5);
    assert_eq!(slider_value(900, 100, 300), 1.0); // dragged past the end
    assert_eq!(slider_value(-5, 100, 300), 0.0);
}

#[test]
fn names_and_pages() {
    assert_eq!(os_name("Windows 10 Pro", 26100), "Windows 11 Pro");
    assert_eq!(os_name("Windows 10 Pro", 19045), "Windows 10 Pro");
    assert_eq!(gb(16 << 30), "16.0 GB");
    assert_eq!((page_for("ms-settings:about"), page_for("more"), page_for("ms-settings:display"), page_for("")), (ABOUT_PAGE, 0, 0, 0));
    assert_eq!((page_for("ms-settings:notifications"), page_for("ms-settings:privacy-microphone"), page_for("ms-settings:keyboard"), page_for("ms-settings:dateandtime")), (NOTIFY_PAGE, PRIVACY_PAGE, KEYBOARD_PAGE, TIME_PAGE));
    assert_eq!((page_for("ms-settings:sound"), page_for("ms-settings:personalization-colors")), (1, PERSONAL_PAGE));
    assert_eq!((page_for("bluetooth"), page_for("apps"), page_for("update"), page_for("network")), (BT_PAGE, APPS_PAGE, WU_PAGE, NET_PAGE));
    assert_eq!((page_for("ms-settings:powersleep"), page_for("ms-settings:storagesense")), (POWER_PAGE, STORAGE_PAGE));
    assert_eq!((page_for("ms-settings:mousetouchpad"), page_for("ms-settings:regionformatting")), (MOUSE_PAGE, REGION_PAGE));
}

#[test]
fn the_network_card_says_how_the_pc_is_connected_or_what_to_do() {
    // the demo's adapters: [0] Wi-Fi, [1] Ethernet
    let set = |wifi_up: bool, cable_up: bool| {
        let mut a = os().net_adapters();
        (a[0].up, a[0].internet) = (wifi_up, wifi_up.then_some(true));
        (a[1].up, a[1].internet) = (cable_up, cable_up.then_some(true));
        a
    };
    let h = network_hero(&set(true, true), Some((true, true)), None, Some(false));
    assert_eq!(h.tone, Tone::Good);
    assert!(h.title.contains("Ethernet") || h.title.contains("Ethernet"), "the cable wins over Wi-Fi");
    assert!(h.act.is_none());
    let h = network_hero(&set(false, false), Some((false, true)), None, Some(false));
    assert_eq!((h.tone, h.act.map(|a| a.1)), (Tone::Bad, Some(Op::Radio)), "Wi-Fi is off: the card offers to turn it on");
    let h = network_hero(&set(false, false), Some((false, true)), None, Some(true));
    assert_eq!(h.act.map(|a| a.1), Some(Op::Air), "airplane mode: the card offers to turn that off");
    let h = network_hero(&set(false, false)[1..], None, None, Some(false));
    assert!(h.act.is_none(), "no Wi-Fi adapter: nothing to turn on");
}

#[test]
fn the_battery_card_words() {
    let on = |pct, ac, charging, left| os::Battery { pct, ac, charging, left };
    let (label, sub, low) = draw::battery_words(&on(14, false, false, Some(38 * 60)));
    assert_eq!(label, "14%");
    assert!(low && sub.contains("38"), "{sub}");
    let (_, sub, low) = draw::battery_words(&on(64, false, false, Some(4 * 3600 + 20 * 60)));
    assert!(!low && sub.contains('4') && sub.contains("20"), "{sub}");
    let (_, _, low) = draw::battery_words(&on(14, true, true, None));
    assert!(!low, "plugged in is never low");
}

#[test]
fn about_lists_each_drive_with_how_much_of_it_is_used() {
    assert_eq!(page_rows::drive_used(200 << 30, 500 << 30), "300.0 GB из 500.0 GB занято");
    assert_eq!(page_rows::drive_used(600 << 30, 500 << 30), "0.0 GB из 500.0 GB занято", "more free than the whole: nothing used, not a wrap-around");
    let (s, _d) = win("about");
    let g = s.pg.groups.iter().find(|g| g.title == "Хранилище").expect("a Storage group");
    assert_eq!(g.rows.iter().map(|l| l.row.label().to_string()).collect::<Vec<_>>(), ["Диск C:", "Диск D:"]);
    assert_eq!(g.rows[0].val, "604.0 GB из 953.0 GB занято", "349 GB of 953 GB are free");
}
#[test]
fn the_power_times_say_which_source_they_are_of() {
    let note = |state: &str| {
        win(state);
        page(POWER_PAGE).groups[1].note.clone()
    };
    assert!(note("battery-charging").ends_with(t!("от сети", "plugged in")));
    assert!(note("battery-on-battery").ends_with(t!("от батареи", "on battery")));
    assert_eq!(note("battery-none"), "", "one source only: nothing to tell apart");
}

#[test]
fn the_drive_bar_has_three_parts_that_add_up_to_what_is_used() {
    const GB: u64 = 1 << 30;
    let parts = page_rows::drive_bar(600 * GB, 1000 * GB, (120 * GB, 3 * GB));
    assert_eq!(parts.iter().map(|p| p.1).collect::<Vec<_>>(), [Hue::Accent, Hue::Soft, Hue::Yellow]);
    assert!((parts.iter().map(|p| p.0).sum::<f32>() - 0.6).abs() < 1e-4);
    assert!(parts[0].2.ends_with("477.0 GB") && parts[1].2.ends_with("120.0 GB"), "{parts:?}");
    // nothing measured yet, or a drive that is not Windows': one part
    assert_eq!(page_rows::drive_bar(600 * GB, 1000 * GB, (0, 0)).len(), 1);
    // what was measured can be newer than what is used: no part goes below nothing
    assert!(page_rows::drive_bar(GB, 1000 * GB, (120 * GB, 3 * GB)).iter().all(|p| p.0 >= 0.0));
}

#[test]
fn a_drive_is_shown_with_its_disk() {
    let (s, _d) = win("storage");
    let names = s.pg.groups.iter().find_map(|g| if let Extra::Drives(d) = &g.extra { Some(d.iter().map(|d| d.name.clone()).collect::<Vec<_>>()) } else { None }).unwrap();
    assert!(names[0].ends_with("Samsung SSD 990 PRO 1TB \u{b7} SSD") && names[1].ends_with("HDD"), "{names:?}");
}

#[test]
fn the_built_in_screen_has_a_brightness_slider_and_a_monitor_has_none() {
    let has = |s: &Settings| s.flat_of(|l| l.key == "brightness").is_some();
    let (mut s, d) = win("display");
    assert!(has(&s));
    let flat = s.flat_of(|l| l.key == "brightness").unwrap();
    s.set_slider(flat, 30.0, 0.0, 100.0, &mut Cx::default());
    assert_eq!(d.log(), vec!["gauge_set Brightness 0.30"]);
    os().display_select(1);
    s.hold = None;
    s.reread();
    assert!(!has(&s), "the second display is a monitor on a cable");
}

#[test]
fn the_level_meter_runs_only_on_the_sound_page_and_repaints_only_on_a_change() {
    let (mut s, d) = win("display");
    s.goto(SOUND_PAGE, true);
    assert_eq!(d.log(), vec!["meter_start"]);
    s.number_lines();
    let level = |s: &Settings, src| s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| matches!(l.row, Row::Slider(_, x) if x == src)).and_then(|l| l.level);
    assert_eq!(level(&s, audio::Src::App(101)), Some(0.66));
    assert_eq!(level(&s, audio::Src::Mic), None, "no bar for the microphone");
    let meter = |s: &mut Settings| {
        let mut cx = Cx::default();
        s.message(app::MSG_METER, 0, 0, &mut cx);
        invalidated(&cx)
    };
    assert!(!meter(&mut s), "the same levels: no frame");
    d.set_levels(vec![(audio::Src::App(101), 0.2)]);
    assert!(meter(&mut s), "another level: a frame");
    assert_eq!(level(&s, audio::Src::App(101)), Some(0.2));
    s.goto(0, true);
    s.goto(SOUND_PAGE, true);
    s.close(&mut Cx::default());
    assert_eq!(d.log(), vec!["meter_start", "meter_stop", "meter_start", "meter_stop"]);
}

#[test]
fn an_app_is_muted_by_the_button_of_its_line_and_dragging_its_slider_lets_it_be_heard() {
    let app = |l: &Line| l.key == "app:101";
    let (mut s, d) = win("sound");
    press(&mut s, app, P_MUTE);
    assert_eq!(d.log(), vec!["audio_app_set_mute 101 true"]);
    s.number_lines();
    assert_eq!(s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| app(l)).unwrap().mute.map(|m| m.1), Some(true));
    let flat = s.flat_of(app).unwrap();
    s.set_slider(flat, 50.0, 0.0, 100.0, &mut Cx::default());
    assert_eq!(os().audio_app_muted(101), Some(false));
    press(&mut s, app, P_MUTE);
    press(&mut s, app, P_MUTE);
    assert_eq!(d.log().last().map(String::as_str), Some("audio_app_set_mute 101 false"));
}

#[test]
fn a_connected_device_shows_its_charge_and_only_an_audio_one_can_be_let_go() {
    let line = |key: &'static str| move |l: &Line| l.key == key;
    let (mut s, d) = win("bt-paired");
    let sub = |s: &Settings, key| s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| l.key == key).unwrap().sub.clone();
    assert!(sub(&s, "bt:xm5").ends_with("80%") && sub(&s, "bt:mx").ends_with("55%"));
    assert!(!sub(&s, "bt:k3").contains('%'), "not connected: no charge to show");
    press(&mut s, line("bt:xm5"), P_ACT);
    assert_eq!(d.log(), vec!["bt_disconnect xm5"]);
    // a mouse has nothing to let go: its first button is Remove, which asks twice
    let (mut s, d) = win("bt-paired");
    press(&mut s, line("bt:mx"), P_ACT);
    assert!(d.log().is_empty() && s.armed.as_deref() == Some("bt:mx"));
}

#[test]
fn the_clock_is_set_by_hand_only_when_windows_does_not_and_only_to_a_moment_that_exists() {
    assert_eq!(more::parse_clock("2028-02-29", "23:59"), Some((2028, 2, 29, 23, 59)));
    for (d, t) in [("2026-02-29", "10:00"), ("2026-13-01", "10:00"), ("2026-04-31", "10:00"), ("1999-01-01", "10:00"), ("2026-01-01", "24:00"), ("2026-01-01", "10:60"), ("2026-01", "10:00"), ("2026-01-01-1", "10:00"), ("2026-01-01", "10"), ("+026-01-01", "10:00"), ("", "")] {
        assert_eq!(more::parse_clock(d, t), None, "{d} {t}");
    }
    // typed in the order of the user's own dates, or year first; the parts may stand apart by a dot, a slash, a dash or a space
    let day = |pat, date| more::typed_clock(pat, date, "9:05");
    for (pat, date) in [("dd.MM.yyyy", "27.11.2026"), ("M/d/yyyy", "11/27/2026"), ("dd/MM/yyyy", "27-11-2026"), ("yyyy-MM-dd", "27 11 2026"), ("M/d/yyyy", "2026-11-27")] {
        assert_eq!(day(pat, date), Ok((2026, 11, 27, 9, 5)), "{pat} {date}");
    }
    assert_eq!([day("dd.MM.yyyy", "31.02.2026"), day("dd.MM.yyyy", "27.11.26"), day("dd.MM.yyyy", "27.11"), more::typed_clock("dd.MM.yyyy", "27.11.2026", "25:00")], [Err(true), Err(true), Err(true), Err(false)]);
    assert_eq!(more::typed_date("d/M/yy", 2026, 11, 7), "7/11/2026", "the field has the whole year");
    let clock = |l: &Line| l.key == "clock";
    let (s, _d) = win("time");
    assert!(s.flat_of(clock).is_none(), "Windows sets the time: nothing to change by hand");
    let (mut s, d) = win("time-manual");
    assert_eq!((s.fields.date.text.as_str(), s.fields.time.text.as_str()), ("27.11.2026", "09:14"), "the fields start from the clock");
    s.fields.date.set_text("30.02.2026");
    press(&mut s, clock, P_ACT);
    assert!(d.log().is_empty() && s.field_err.contains("27.11.2026") && s.field_bad == Some(Fid::Date), "{}", s.field_err);
    s.fields.date.set_text("01.12.2026");
    s.fields.time.set_text("24:30");
    press(&mut s, clock, P_ACT);
    assert!(d.log().is_empty() && s.field_bad == Some(Fid::Time));
    s.fields.time.set_text("10:30");
    press(&mut s, clock, P_ACT);
    assert_eq!(d.log(), vec!["set_clock 2026-12-01T10:30"]);
    assert!(s.open.is_none());
}

#[test]
fn the_night_light_strength_shows_what_is_on_the_screen() {
    let strength = |state: &str| {
        let (s, _) = win(state);
        let l = s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| l.key == "night-strength").expect("the strength");
        (l.cur, l.val.clone(), l.sub.clone())
    };
    let (cur, val, sub) = strength("display-night-limited");
    assert_eq!((cur, val.as_str()), (Some(5), "3600 K"), "the slider stands where it was put, the number is the one Windows took");
    assert!(sub.contains("2500") && sub.contains("3600"), "{sub}");
    let (cur, val, sub) = strength("appearance-night-light");
    assert_eq!((cur, val.as_str(), sub.as_str()), (Some(2), "4800 K", ""));
}

#[test]
fn an_automatic_time_zone_is_shown_and_not_picked() {
    let zone_is_a_list = |s: &Settings| s.flat_of(|l| matches!(l.row, Row::Cycle(_, _, Op::Opt(Opt::Zone)))).is_some();
    let (mut s, d) = win("time");
    assert!(zone_is_a_list(&s));
    press(&mut s, |l| matches!(&l.row, Row::Flag(_, Flag::AutoZone)), P_CTL);
    assert_eq!(d.log(), vec!["flag_set AutoZone true"]);
    assert!(!zone_is_a_list(&s), "Windows picks it now");
    assert!(s.pg.groups.iter().flat_map(|g| &g.rows).any(|l| l.key == "zone" && !l.val.is_empty()));
}

#[test]
fn use_winrust_defaults_opens_windows_page_of_our_program_and_writes_nothing() {
    let button = |s: &Settings| s.pg.groups[0].act.as_ref().map(|a| a.label.clone());
    let (mut s, d) = win("defaults");
    assert!(button(&s).is_some(), "the demo's video player is not ours yet");
    click(&mut s, ID_GACT);
    assert_eq!(d.log(), vec!["open_link ms-settings:defaultapps?registeredAppMachine=WinRust%20Video%20Player"]);
    // once ours are the defaults there is nothing to offer
    d.set_default("video", 1);
    s.reread();
    assert!(button(&s).is_none());
}

#[test]
fn an_apps_line_says_how_many_of_its_notifications_wait_in_the_center() {
    let (s, _d) = win("notify");
    let sub = |key: &str| s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| l.key == key).unwrap().sub.clone();
    assert!(sub("na:discord").contains("12"), "{}", sub("na:discord"));
    assert!(!sub("na:spotify").contains('\u{b7}'), "none wait: only how it notifies");
}