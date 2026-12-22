//! The live wallpapers of the Personalization page.

use super::*;
use winrust_common::live_wallpaper::Live;

fn card(s: &Settings) -> &crate::live::Card {
    s.pg.groups.iter().find_map(|g| if let Extra::Live(c) = &g.extra { Some(&**c) } else { None }).expect("the card")
}

/// The videos of the list: name, plays on the display picked, where else.
fn list(s: &Settings) -> Vec<(String, bool, String)> {
    s.pg.groups.iter().flat_map(|g| &g.rows).filter_map(|l| if let Row::Video(i) = &l.row { Some((i.v.name.clone(), i.on, i.elsewhere.clone())) } else { None }).collect()
}

fn named(n: &'static str) -> impl Fn(&Line) -> bool {
    move |l| matches!(&l.row, Row::Video(i) if i.v.name == n)
}

#[test]
fn nothing_is_chosen_by_default_and_without_videos_there_is_only_the_card() {
    assert!(!Live::default().active());
    assert_eq!((Live::default().volume, Live::default().speed, Live::default().pause), (0, 100, true));
    let (mut s, d) = win("live-none");
    let g = &s.pg.groups[1];
    assert!(g.rows.is_empty() && g.note.is_empty() && !card(&s).off);
    assert!(card(&s).still.is_some(), "the wallpaper as it is");
    assert_eq!(s.pg.groups[2].rows.len(), 5, "then Appearance");
    click(&mut s, ID_LIVE_ADD);
    assert_eq!(d.log(), vec!["live_add Some(0)"]);
    // the section is found by its name although it has no lines
    let f = search::search(&pages(), &g_title());
    assert!(f.iter().any(|f| f.page == PERSONAL_PAGE), "{f:?}");
}

fn g_title() -> String {
    t!("Живые обои", "Live wallpapers").to_lowercase()
}

#[test]
fn a_click_plays_a_video_on_the_display_that_is_picked() {
    let (mut s, d) = win("live-videos");
    press(&mut s, named("Slow waves"), P_BODY);
    assert_eq!(d.log(), vec![r#"live_play Some(0) Some("C:\\Users\\Lime\\Videos\\WinRust Wallpapers\\Slow waves.mp4")"#]);
    assert_eq!((card(&s).title.as_str(), card(&s).off), ("Slow waves", true));
    assert!(!s.pg.groups[1].note.is_empty(), "who plays it");
    s.number_lines();
    // what plays there already is left alone
    d.clear_log();
    press(&mut s, named("Slow waves"), P_BODY);
    assert!(d.log().is_empty());
    // the second display: a picture there, and the list says where the video plays
    s.pick_value(Op::Live(crate::live::Set::Screen), 1, &mut Cx::default());
    s.number_lines();
    assert!(!card(&s).off);
    assert_eq!(list(&s)[1], ("Slow waves".into(), false, format!("{} 1", t!("Экран", "Display"))));
    press(&mut s, named("Bloom macro 4K"), P_BODY);
    // all of them: every video that plays anywhere is marked, and turning off takes them all
    s.pick_value(Op::Live(crate::live::Set::Screen), 2, &mut Cx::default());
    assert_eq!(list(&s).iter().map(|v| v.1).collect::<Vec<_>>(), [false, true, true]);
    d.clear_log();
    click(&mut s, ID_LIVE_OFF);
    assert_eq!(d.log(), vec!["live_play None None"]);
    assert!(list(&s).iter().all(|v| !v.1) && !card(&s).off);
}

#[test]
fn turning_off_takes_the_video_from_the_picked_display_only() {
    let (mut s, d) = win("live-second");
    click(&mut s, ID_LIVE_OFF);
    assert_eq!(d.log(), vec!["live_play Some(1) None"]);
    assert_eq!(list(&s)[0].2, format!("{} 1", t!("Экран", "Display")), "the first one plays on");
}

#[test]
fn a_display_that_is_unplugged_hands_over_to_the_first_one() {
    let (mut s, d) = win("live-second");
    d.unplug_second();
    s.reread();
    assert!(s.flat_of(|l| l.key == "live-Screen").is_none(), "one display: nothing to pick");
    assert_eq!(card(&s).title, "Northern lights over the bay");
}

#[test]
fn how_it_plays_is_picked_and_the_list_says_which_value_is_the_default() {
    let (mut s, d) = win("live-plays");
    let cx = press(&mut s, |l| l.key == "live-Volume", P_CTL);
    let (_, items) = menu(&cx).expect("the list of volumes");
    assert_eq!(items.iter().map(|i| (i.text.as_str(), i.kbd.is_empty())).collect::<Vec<_>>(), [("0%", false), ("25%", true), ("50%", true), ("75%", true), ("100%", true)]);
    s.command(TAG_PICK, 2, &mut Cx::default());
    s.number_lines();
    press(&mut s, |l| l.key == "live-Fit", P_SEG + 1);
    press(&mut s, |l| l.key == "live-pause", P_CTL);
    assert_eq!(d.log(), vec!["live_set volume=50 speed=100 fit=false pause=true", "live_set volume=50 speed=100 fit=true pause=true", "live_set volume=50 speed=100 fit=true pause=false"]);
}

#[test]
fn a_video_that_stands_still_says_why_and_one_that_does_not_open_says_so() {
    assert!(!card(&win("live-paused").0).pause.is_empty());
    assert!(card(&win("live-plays").0).pause.is_empty());
    let (s, _d) = win("live-failed");
    assert!(card(&s).sub.contains("Windows") && s.pg.groups[1].note.is_empty(), "nothing plays");
}

#[test]
fn drawn_for_real_the_cards_buttons_and_the_lines_take_clicks_and_the_focus() {
    let mut r = Rig::new("live-plays");
    r.click(ID_LIVE_OFF);
    assert_eq!(r.demo.log(), vec!["live_play Some(0) None"]);
    let hits = r.focusable();
    let line = row_id(5, P_BODY); // after the five settings of the group
    assert!(hits.contains(&ID_LIVE_ADD) && hits.contains(&line), "{hits:?}");
}

#[test]
fn with_wallpaper_engine_it_plays_everything_and_has_the_settings_of_how() {
    let (mut s, d) = win("live-we");
    for key in ["live-Fit", "live-Volume", "live-Speed", "live-pause"] {
        assert!(s.flat_of(|l| l.key == key).is_none(), "{key} is set in the program itself");
    }
    assert_eq!(list(&s).len(), 3 + 5, "the user's videos, then the subscriptions");
    assert!(s.pg.groups[1].note.is_empty(), "nothing plays");
    press(&mut s, |l| l.key == "live-engine", P_CTL);
    press(&mut s, named("Neon alley loop"), P_BODY);
    press(&mut s, named("Slow waves"), P_BODY);
    assert_eq!(d.log(), vec!["live_open_engine", r#"live_play Some(0) Some("D:\\SteamLibrary\\steamapps\\workshop\\content\\431960\\Neon alley loop\\project.json")"#, r#"live_play Some(0) Some("C:\\Users\\Lime\\Videos\\WinRust Wallpapers\\Slow waves.mp4")"#]);
    assert!(s.pg.groups[1].note.contains("Wallpaper Engine"));
    // on all displays every wallpaper that is on one of them is marked
    let (s, _d) = win("live-we-all");
    assert_eq!(list(&s).iter().filter(|v| v.1).map(|v| v.0.as_str()).collect::<Vec<_>>(), ["Slow waves", "Mountain hut at dusk"]);
}

#[test]
fn while_wallpaper_engine_starts_another_click_waits_and_one_that_does_not_start_is_told_of() {
    let (mut s, d) = win("live-we-starting");
    let starting = |s: &Settings| s.pg.groups.iter().flat_map(|g| &g.rows).filter(|l| matches!(&l.row, Row::Video(i) if i.starting)).count();
    assert_eq!(starting(&s), 1);
    press(&mut s, named("Neon alley loop"), P_BODY);
    assert!(d.log().is_empty());
    let (mut s, _d) = win("live-we-silent");
    let cx = press(&mut s, |l| l.key == "live-engine", P_CTL);
    assert_eq!(toasts(&cx), vec![crate::live::silent()]);
}

#[test]
fn a_pc_without_wallpaper_engine_does_not_hear_of_it() {
    for state in ["live-none", "live-videos", "live-plays"] {
        let (s, _d) = win(state);
        assert!(s.pg.groups.iter().all(|g| !g.title.contains("Engine") && !g.note.contains("Engine") && g.rows.iter().all(|l| l.key != "live-engine")), "{state}");
    }
    // it is there and its list is being read, or there is nothing in it: the words stand in its section
    for state in ["live-we-reading", "live-we-empty"] {
        let (s, _d) = win(state);
        let g = s.pg.groups.iter().find(|g| g.title == "Wallpaper Engine").unwrap();
        assert!(g.rows.is_empty() && !g.empty.is_empty(), "{state}");
    }
}
