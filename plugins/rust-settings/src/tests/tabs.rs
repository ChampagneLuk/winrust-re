//! The sections of the sidebar and their tabs, "Defaults" and "Undo", the cards and the pictures of themes, the links between pages.

use super::*;

fn dots(s: &Settings) -> Vec<usize> {
    (0..PAGES).filter(|&p| s.changed[p]).collect()
}

fn values(page: usize) -> Vec<String> {
    crate::page(page).groups.iter().flat_map(|g| g.hid.iter().chain(&g.rows)).map(|l| format!("{} {:?} {:?} {}", l.key, l.on, l.cur, l.val)).collect()
}

#[test]
fn every_page_is_one_tab_of_one_section() {
    let mut all: Vec<usize> = sections::order().collect();
    assert_eq!(all.len(), PAGES);
    all.sort_unstable();
    assert!(all.iter().copied().eq(0..PAGES), "each page once: {all:?}");
}

#[test]
fn a_section_opens_on_the_tab_it_was_left_on() {
    let (mut s, _d) = win("display");
    click(&mut s, ID_NAV + 5);
    assert_eq!(s.page, KEYBOARD_PAGE, "the first tab, the first time");
    click(&mut s, ID_TAB + 1);
    assert_eq!(s.page, MOUSE_PAGE);
    click(&mut s, ID_NAV + 1);
    assert_eq!(s.page, NET_PAGE);
    click(&mut s, ID_NAV + 5);
    assert_eq!(s.page, MOUSE_PAGE, "the tab it was left on");
    // a page reached by a link or an address is the tab of its section as well
    s.goto(page_for("ms-settings:notifications"), true);
    click(&mut s, ID_NAV);
    click(&mut s, ID_NAV + 4);
    assert_eq!(s.page, NOTIFY_PAGE);
    // a tab the section does not have is nothing
    click(&mut s, ID_TAB + 5);
    assert_eq!(s.page, NOTIFY_PAGE);
}

#[test]
fn the_addresses_other_programs_use_open_their_page_in_its_section() {
    for (arg, page) in [
        ("display", 0),
        ("ms-settings:sound", SOUND_PAGE),
        ("network", NET_PAGE),
        ("bluetooth", BT_PAGE),
        ("power", POWER_PAGE),
        ("storage", STORAGE_PAGE),
        ("personalization", PERSONAL_PAGE),
        ("apps", APPS_PAGE),
        ("defaultapps", DEFAULTS_PAGE),
        ("notification", NOTIFY_PAGE),
        ("keyboard", KEYBOARD_PAGE),
        ("mouse", MOUSE_PAGE),
        ("privacy", PRIVACY_PAGE),
        ("dateandtime", TIME_PAGE),
        ("region", REGION_PAGE),
        ("update", WU_PAGE),
        ("about", ABOUT_PAGE),
    ] {
        assert_eq!(page_for(arg), page, "{arg}");
        let (mut s, _d) = win("display");
        s.goto(page_for(arg), true);
        assert_eq!(s.page, page);
        // its section is the one that is lit, and its tab
        let tabs = sections::pages_of(sections::of(page));
        click(&mut s, ID_TAB + tabs.iter().position(|&p| p == page).unwrap() as Id);
        assert_eq!(s.page, page, "{arg}: the tab of the page itself");
    }
}

#[test]
fn ctrl_and_the_arrows_walk_every_tab_in_the_order_they_are_seen() {
    let (mut s, _d) = win("display");
    let down = Mods { ctrl: true, shift: false };
    let mut seen = vec![s.page];
    for _ in 1..PAGES {
        assert!(s.key(0x28, down, &mut Cx::default()));
        seen.push(s.page);
    }
    assert!(seen.iter().copied().eq(sections::order()), "{seen:?}");
    let last = s.page;
    s.key(0x28, down, &mut Cx::default());
    assert_eq!(s.page, last, "the end is the end");
    s.key(0x26, down, &mut Cx::default());
    assert_eq!(s.page, seen[seen.len() - 2]);
}

#[test]
fn defaults_put_back_what_was_changed_and_undo_brings_it_again() {
    let (mut s, d) = win("changed");
    assert_eq!(s.reset_shows(), Some(false), "the plan is not the one Windows starts with");
    let before = values(POWER_PAGE);
    click(&mut s, ID_DEF);
    assert_eq!(d.log(), vec!["power_set_plan 1", "power_set_timeout screen=true 2"], "only what differs is set");
    assert_eq!(s.reset_shows(), Some(true), "now it can be undone");
    assert!(!dots(&s).contains(&POWER_PAGE) && values(POWER_PAGE) != before);
    d.clear_log();
    click(&mut s, ID_DEF);
    assert_eq!(d.log(), vec!["power_set_timeout screen=true 4", "power_set_plan 2"], "the last thing first");
    assert_eq!(values(POWER_PAGE), before);
    assert_eq!(s.reset_shows(), Some(false), "and the button is Defaults again");
}

#[test]
fn undo_belongs_to_the_page_and_ends_with_the_next_change() {
    let (mut s, _d) = win("changed");
    click(&mut s, ID_DEF);
    s.goto(STORAGE_PAGE, true);
    assert_ne!(s.reset_shows(), Some(true), "another page has nothing to undo");
    s.goto(POWER_PAGE, true);
    assert_eq!(s.reset_shows(), Some(true), "back on the page it is still there");
    // a change made by hand after it: there is something to bring to its default again
    s.pick_value(Op::Screen, 0, &mut Cx::default());
    assert_eq!(s.reset_shows(), Some(false));
}

#[test]
fn a_page_as_windows_starts_with_it_has_no_button_and_one_without_known_defaults_never_has() {
    for p in 0..PAGES {
        let (mut s, d) = win("display");
        s.goto(p, false);
        if s.reset_shows() == Some(false) {
            click(&mut s, ID_DEF);
        }
        assert_ne!(s.reset_shows(), Some(false), "{}: after Defaults nothing is left to put back", page_title(p));
        d.clear_log();
        s.goto(0, false);
        s.goto(p, false);
        assert!(!dots(&s).contains(&p), "{}: and no dot", page_title(p));
    }
    // the button does nothing where it is not shown
    let (mut s, d) = win("display");
    d.clear_log();
    click(&mut s, ID_DEF);
    assert!(d.log().is_empty(), "{:?}", d.log());
}

#[test]
fn defaults_windows_refuses_are_told_and_nothing_is_claimed() {
    let (mut s, d) = win("storage");
    assert_eq!(s.reset_shows(), Some(false));
    d.deny_reg();
    let cx = click(&mut s, ID_DEF);
    assert_eq!(toasts(&cx).len(), 1, "a refusal is said");
    assert_eq!(s.reset_shows(), Some(false), "it is still changed: no Undo of what was not done");
}

#[test]
fn the_dots_of_the_sidebar_follow_a_change_made_on_the_page() {
    let (mut s, _d) = win("mouse");
    assert!(!dots(&s).contains(&MOUSE_PAGE), "as Windows starts with it");
    press(&mut s, |l| matches!(&l.row, Row::Flag(_, Flag::MouseAccel)), P_CTL);
    assert!(dots(&s).contains(&MOUSE_PAGE));
    press(&mut s, |l| matches!(&l.row, Row::Flag(_, Flag::MouseAccel)), P_CTL);
    assert!(!dots(&s).contains(&MOUSE_PAGE));
}

#[test]
fn a_theme_picture_sets_both_halves_and_defaults_and_undo_go_round_it() {
    let (mut s, d) = win("personal");
    for i in 0..THEMES.len() {
        click(&mut s, ID_THEME + i as Id);
        assert_eq!(theme_now(), i, "{}", theme_name(i));
        assert_eq!(d.log().iter().filter(|l| *l == "announce_theme").count(), i + 1, "told once for a click");
    }
    let before = theme_now();
    click(&mut s, ID_DEF);
    assert_eq!(theme_now(), 1, "Windows starts light");
    click(&mut s, ID_DEF);
    assert_eq!(theme_now(), before);
    // the switches the pictures stand for are found by their names
    let f = search::search(&pages(), "тёмная тема");
    assert!(f.iter().any(|f| f.page == PERSONAL_PAGE && f.hits.len() == 2), "{f:?}");
}

#[test]
fn a_card_of_a_sound_device_makes_it_the_one_that_plays() {
    let (mut s, d) = win("sound");
    let on = |s: &Settings| s.pg.groups.iter().find_map(|g| if let Extra::Devs(v) = &g.extra { v.cards.iter().position(|c| c.on) } else { None });
    assert_eq!(on(&s), Some(0));
    click(&mut s, ID_CARD + 1);
    assert_eq!(d.log(), via_choose("sound", Op::OutDev, 1), "the same call as the list made");
    let (mut s, _d) = win("sound");
    click(&mut s, ID_CARD + 1);
    assert_eq!(on(&s), Some(1));
    // no device at all: the page says so, and there is nothing to click
    let (s, _d) = win("sound-none");
    assert!(on(&s).is_none());
    let r = Rig::new("sound-none");
    assert!(r.core.hits().get(ID_CARD).is_none());
}

#[test]
fn a_card_of_a_bluetooth_device_unfolds_its_actions_under_the_cards() {
    let (mut s, d) = win("bluetooth");
    let first = |l: &Line| matches!(&l.row, Row::Item(_, _, Cmd::BtUnpair(_)));
    let flat = s.flat_of(first).unwrap();
    let key = s.line(flat).unwrap().key.clone();
    click(&mut s, ID_CARD);
    assert_eq!(s.open.as_deref(), Some(key.as_str()));
    let acts = s.expansion(s.line(flat).unwrap());
    assert!(matches!(acts.first(), Some(draw::ExpItem::Acts(a)) if !a.is_empty()), "{acts:?}");
    assert!(d.log().is_empty(), "opening a card changes nothing");
    click(&mut s, ID_CARD);
    assert!(s.open.is_none(), "and a second click folds it");
    // drawn: the actions can be reached by a click and by Tab, and a folded device has none
    let r = Rig::new("bt-device-open");
    let act = r.core.hits().all().iter().find(|h| h.id >= app::ID_ROW && h.id < ID_HIT && (h.id - app::ID_ROW) % 32 >= P_ACT).expect("an action").id;
    assert!(r.focusable().contains(&act) && r.focusable().contains(&ID_CARD));
    let r = Rig::new("bluetooth");
    assert!(!r.core.hits().all().iter().any(|h| h.id == act));
}

#[test]
fn the_link_under_a_page_opens_the_related_one_and_back_returns() {
    for p in (0..PAGES).filter(|&p| sections::related(p).is_some()) {
        let to = sections::related(p).unwrap().0;
        assert_ne!(to, p);
        let (mut s, _d) = win("display");
        s.goto(p, true);
        click(&mut s, ID_REL);
        assert_eq!(s.page, to);
        click(&mut s, app::ID_BACK);
        assert_eq!(s.page, p);
    }
    // a page without one: the click is nothing
    let (mut s, _d) = win("network");
    click(&mut s, ID_REL);
    assert_eq!(s.page, NET_PAGE);
}

#[test]
fn while_a_search_is_on_there_are_no_tabs_and_a_section_ends_it() {
    let (mut s, _d) = win("display");
    s.text("gb", &mut Cx { focus: Some(app::ID_SEARCH), ..Cx::default() });
    assert!(!s.found.is_empty() && s.reset_shows().is_none(), "no button of a page over the results");
    click(&mut s, ID_NAV + 2);
    assert!(s.q.text.is_empty(), "the box is cleared");
    assert_eq!(s.page, POWER_PAGE);
    let r = Rig::new("search");
    assert!(r.core.hits().get(ID_TAB).is_none() && r.core.hits().get(ID_DEF).is_none() && r.core.hits().get(ID_HIT).is_some());
}

#[test]
fn tab_goes_from_the_sections_to_the_tabs_and_into_the_page() {
    let r = Rig::new("personal");
    let order = r.focusable();
    let at = |id: Id| order.iter().position(|&i| i == id).unwrap_or_else(|| panic!("{id} takes the focus: {order:?}"));
    assert!(at(app::ID_SEARCH) < at(ID_NAV) && at(ID_NAV) < at(ID_NAV + sections::PC as Id));
    assert!(at(ID_NAV + sections::PC as Id) < at(ID_TAB) && at(ID_TAB) < at(ID_TAB + 2));
    assert!(order.contains(&ID_DEF) && order.contains(&ID_THEME) && order.contains(&(ID_THEME + 3)));
}

#[test]
fn in_a_narrow_window_choices_side_by_side_become_a_list_that_does_the_same() {
    let mut r = Rig::sized("display", (736, 780));
    r.click(app::ID_FIRST_SELECT);
    assert!(r.core.ov.modal(), "the row's list is open");
    r.click(winrust_ui::widgets::overlay::menu_row_id(0, 1));
    let log = r.demo.log();
    assert_eq!(log, via_choose("display", Op::Topology, 1), "Duplicate");
    assert!(!log.is_empty());
}

#[test]
fn in_the_smallest_window_everything_of_the_frame_is_there_and_nothing_covers_the_windows_buttons() {
    use winrust_ui::frame::{WIN_CLOSE, WIN_MAX, WIN_MIN};
    let (w, h) = (736, 560);
    for st in demo::STATES {
        let (s, _d) = win(st);
        let tabs = if s.q.text.trim().is_empty() { sections::pages_of(sections::of(s.page)).len() } else { 0 };
        let r = Rig::sized(st, (w, h));
        let hits = r.core.hits();
        let ids = (0..sections::SECTIONS as Id).map(|i| ID_NAV + i).chain((0..tabs as Id).map(|i| ID_TAB + i)).chain([app::ID_BACK, app::ID_SEARCH, WIN_MIN, WIN_MAX, WIN_CLOSE]);
        let mut last: Option<winrust_ui::gfx::Rect> = None;
        for id in ids {
            let q = hits.get(id).unwrap_or_else(|| panic!("{st}: {id} is named")).r;
            assert!(q.x >= 0.0 && q.y >= 0.0 && q.x + q.w <= w as f32 && q.y + q.h <= h as f32, "{st}: {id} is inside the window: {q:?}");
            if (ID_TAB..ID_DEF).contains(&id) {
                assert!(last.is_none_or(|l| l.x + l.w <= q.x), "{st}: the tabs do not overlap");
                last = Some(q);
            }
        }
        if let Some(b) = hits.get(ID_DEF) {
            assert!(b.r.x + b.r.w <= hits.get(WIN_MIN).unwrap().r.x, "{st}");
        }
    }
}
