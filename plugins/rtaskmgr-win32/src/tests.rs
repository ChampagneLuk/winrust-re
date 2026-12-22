//! The Task Manager's window driven with no window: keys and clicks through `App` on the made-up machine (`demo`), and what the fake was
//! asked. Nothing here touches a process, a service or a registry key of this computer, and no tray icon is made.
use std::sync::Arc;

use winrust_ui::{
    core::App,
    widgets::scroll,
    frame::{Button, Cx, Mods, Req},
};

use crate::{
    app::*,
    backend::{MSG_RUN, MSG_TRAY_CMD, MSG_TRAY_SHOW},
    demo::{self, Fake},
    draw::{side_card_y, tile_cols},
    model::Page,
};

fn window(state: &str) -> (Tm, Arc<Fake>) {
    demo::build(state)
}

fn key(tm: &mut Tm, vk: u32) -> (bool, Cx) {
    let mut cx = Cx::default();
    let used = tm.key(vk, Mods::default(), &mut cx);
    (used, cx)
}

fn click(tm: &mut Tm, id: i32) -> Cx {
    let mut cx = Cx::default();
    tm.click(id, Button::Left, 0.0, 0.0, &mut cx);
    cx
}

fn dialogs(cx: &Cx) -> Vec<u32> {
    cx.reqs.iter().filter_map(|r| if let Req::Dialog { tag, .. } = r { Some(*tag) } else { None }).collect()
}

fn pick(tm: &mut Tm, key: &str) {
    let i = tm.rows.iter().position(|r| r.key == key).expect("the row");
    tm.select_at(i);
}

#[test]
fn descendants_collects_all_once() {
    let parents = std::collections::HashMap::from([(2, 1), (3, 2), (4, 1), (9, 8)]);
    let mut got = descendants(&parents, &[1]);
    got.sort_unstable();
    assert_eq!(got, vec![1, 2, 3, 4]);
    assert_eq!(descendants(&parents, &[9]), vec![9]);
}

#[test]
fn the_demo_machine_is_made_up_and_the_window_touches_none_of_this_computer() {
    let (tm, fake) = window("processes");
    assert!(tm.is_demo());
    assert!(!tm.d.is_admin && tm.d.etw.is_none());
    assert!(fake.changes().is_empty(), "a window that was only drawn has changed nothing: {:?}", fake.changes());
    assert!(!fake.tray.load(std::sync::atomic::Ordering::Relaxed), "no tray icon is made for a demo");
    assert!(tm.rows.len() > 10 && tm.d.procs.len() > 100);
}

#[test]
fn delete_on_a_group_asks_and_ends_nothing_until_the_red_button() {
    let (mut tm, fake) = window("processes");
    pick(&mut tm, "claude.exe");
    let (used, cx) = key(&mut tm, 0x2E);
    assert!(used);
    assert_eq!(dialogs(&cx), vec![TAG_END], "a group is asked about first");
    assert!(fake.changes().is_empty(), "nothing ended yet");
    // Cancel (button 0) ends nothing
    let mut cx = Cx::default();
    tm.command(TAG_END, 0, &mut cx);
    assert!(fake.changes().is_empty(), "Cancel ends nothing");
    // the red button (1) does, in the fake, for every process of the group
    pick(&mut tm, "claude.exe");
    key(&mut tm, 0x2E);
    let mut cx = Cx::default();
    tm.command(TAG_END, 1, &mut cx);
    let kills = fake.changes().iter().filter(|l| l.starts_with("kill ")).count();
    assert_eq!(kills, 18, "all 18 processes of the group");
}

#[test]
fn a_tree_is_ended_with_its_children_only_after_the_dialog() {
    let (mut tm, fake) = window("processes");
    pick(&mut tm, "msedge.exe");
    let mut cx = Cx::default();
    tm.do_act(Act::EndTree, &mut cx);
    assert_eq!(dialogs(&cx), vec![TAG_END]);
    assert!(fake.changes().is_empty());
    let mut cx = Cx::default();
    tm.command(TAG_END, 1, &mut cx);
    assert_eq!(fake.changes().iter().filter(|l| l.starts_with("kill ")).count(), 11);
}

#[test]
fn a_single_process_is_ended_at_once_and_the_critical_ones_never() {
    let (mut tm, fake) = window("processes");
    pick(&mut tm, "winhelper.exe");
    let (_, cx) = key(&mut tm, 0x2E);
    assert!(dialogs(&cx).is_empty(), "one process needs no question");
    assert_eq!(fake.changes().iter().filter(|l| l.starts_with("kill ")).count(), 1);
    // Registry is critical: protected, skipped, said so
    let before = fake.changes().len();
    pick(&mut tm, "registry");
    key(&mut tm, 0x2E);
    assert_eq!(fake.changes().len(), before, "a critical process is never ended");
    assert!(tm.toast.as_ref().is_some_and(|t| !t.text.is_empty()), "and the user is told");
}

#[test]
fn priority_efficiency_and_suspend_go_to_the_fake_and_nothing_else() {
    let (mut tm, fake) = window("processes");
    pick(&mut tm, "telegram.exe");
    let mut cx = Cx::default();
    tm.do_act(Act::Prio(0x40), &mut cx);
    tm.do_act(Act::Efficiency, &mut cx);
    tm.do_act(Act::Suspend(true), &mut cx);
    tm.do_act(Act::Affinity(true), &mut cx);
    let log = fake.changes();
    assert!(log.iter().any(|l| l.starts_with("priority ") && l.ends_with(" 64")), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("efficiency ") && l.ends_with(" true")));
    assert!(log.iter().any(|l| l.starts_with("suspend ") && l.ends_with(" true")));
    assert!(log.iter().any(|l| l.starts_with("affinity ") && l.ends_with(" true")));
    assert!(tm.d.suspended.len() > 1, "the window remembers what it suspended");
}

#[test]
fn services_and_startup_entries_change_through_the_fake_and_say_when_it_is_denied() {
    let (mut tm, fake) = window("services");
    let i = tm.rows.iter().position(|r| r.key == "WSearch").expect("a stopped service");
    tm.select_at(i);
    let mut cx = Cx::default();
    tm.do_act(Act::SvcStart, &mut cx);
    assert!(fake.changes().iter().any(|l| l == "service WSearch start"));
    fake.deny.store(true, std::sync::atomic::Ordering::Relaxed);
    tm.do_act(Act::SvcStop, &mut cx);
    assert!(tm.toast.as_ref().is_some_and(|t| t.text.contains("WSearch")), "an access denied is said");
    // startup: the switch of a row
    let (mut tm, fake) = window("startup");
    tm.select_at(0);
    let mut cx = Cx::default();
    tm.click(ID_SWITCH, Button::Left, 0.0, 0.0, &mut cx);
    assert!(fake.changes().iter().any(|l| l.starts_with("startup ")), "{:?}", fake.changes());
}

#[test]
fn letters_typed_over_the_list_search_it_backspace_and_esc_take_them_back() {
    let (mut tm, _) = window("processes");
    let n = tm.rows.len();
    let mut cx = Cx::default();
    tm.text(" ", &mut cx);
    assert_eq!(tm.search.text, "", "a space alone starts no search");
    for c in ["r", "u", "s", "t", "x"] {
        tm.text(c, &mut cx);
    }
    assert_eq!(tm.search.text, "rustx");
    assert!(key(&mut tm, 0x08).0);
    assert_eq!(tm.search.text, "rust");
    assert!(tm.rows.iter().any(|r| r.key == "rustc.exe") && tm.rows.len() < n);
    tm.text("\r", &mut cx);
    assert_eq!(tm.search.text, "rust", "Enter is no letter");
    assert!(key(&mut tm, 0x1B).0);
    assert!(tm.search.text.is_empty() && tm.rows.len() == n);
}

#[test]
fn the_search_box_filters_and_ctrl_f_focuses_it() {
    let (mut tm, _) = window("processes");
    let n = tm.rows.len();
    let mut cx = Cx::default();
    assert!(tm.key(0x46, Mods { ctrl: true, shift: false }, &mut cx), "Ctrl+F");
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Focus(id) if *id == ID_SEARCH)));
    let mut cx = Cx { focus: Some(ID_SEARCH), ..Cx::default() };
    tm.text("rust", &mut cx);
    assert!(tm.rows.len() < n && !tm.rows.is_empty(), "{} rows for 'rust'", tm.rows.len());
    assert!(tm.rows.iter().any(|r| r.key == "rustc.exe"), "rustc is among them");
    tm.key(0x1B, Mods::default(), &mut cx);
    assert_eq!(tm.rows.len(), n, "Escape clears the search");
}

#[test]
fn the_arrows_walk_the_rows_and_the_chevron_keys_open_a_group() {
    let (mut tm, _) = window("processes");
    tm.sel = None;
    key(&mut tm, 0x28);
    assert_eq!(tm.sel.as_deref(), Some(tm.rows[1].key.as_str()), "Down selects the first, under the heading");
    key(&mut tm, 0x28);
    assert_eq!(tm.sel.as_deref(), Some(tm.rows[2].key.as_str()));
    key(&mut tm, 0x23);
    assert_eq!(tm.sel.as_deref(), Some(tm.rows.last().expect("rows").key.as_str()), "End");
    pick(&mut tm, "rustc.exe");
    let n = tm.rows.len();
    key(&mut tm, 0x27);
    assert_eq!(tm.rows.len(), n + 3, "Right opens the group of three");
    key(&mut tm, 0x25);
    assert_eq!(tm.rows.len(), n, "Left closes it");
}

#[test]
fn clicking_a_header_sorts_and_clicking_again_turns_the_order() {
    let (mut tm, _) = window("processes");
    assert_eq!(tm.sort_of(Page::Processes), (3, true));
    click(&mut tm, ID_PHEAD + 2); // CPU
    assert_eq!(tm.sort_of(Page::Processes), (2, true));
    let back = tm.rows.iter().position(|r| r.key == "section:background").expect("the second section");
    assert_eq!(tm.rows[back + 1].key, "rustc.exe", "the busiest first in its section");
    click(&mut tm, ID_PHEAD + 2);
    assert_eq!(tm.sort_of(Page::Processes), (2, false));
    click(&mut tm, ID_PHEAD + 5); // the network column cannot be sorted
    assert_eq!(tm.sort_of(Page::Processes), (2, false));
}

#[test]
fn a_dragged_column_border_is_saved_and_comes_back_and_a_list_of_other_columns_is_ignored() {
    use winrust_ui::widgets::list::{ColItem, col_of};
    let (mut tm, fake) = window("processes");
    tm.table_cols(Page::Processes); // what drawing the page does
    let design: Vec<f32> = tm.cols.cols.iter().map(|c| c.w).collect();
    // the border between CPU and Memory, 60 px to the left: Memory takes them
    let grip = (ID_COLS..ID_COLS + 128).find(|&i| col_of(ID_COLS, i) == Some(ColItem::Grip(2))).expect("the grip");
    let mut cx = Cx::default();
    tm.down(grip, Button::Left, 500.0, 0.0, &mut cx);
    tm.drag(grip, 440.0, 0.0, &mut cx);
    assert!(fake.changes().is_empty(), "nothing is written while the border moves");
    tm.release(grip, &mut cx);
    assert_eq!(tm.cols.cols[3].w, design[3] + 60.0);
    assert!(fake.changes().iter().any(|l| l.starts_with("save settings")), "the end of the drag saves");
    // the file's text and back: the next start has the same settings
    let cfg = crate::store::parse(&crate::store::render(&tm.d.cfg));
    assert_eq!(cfg, tm.d.cfg);
    let (mut next, _) = window("processes");
    next.d.cfg = cfg;
    next.go_page(Page::Details);
    let details: Vec<f32> = next.table_cols(Page::Details).cols.iter().map(|c| c.w).collect();
    next.go_page(Page::Processes);
    assert_eq!(next.table_cols(Page::Processes).cols[3].w, design[3] + 60.0, "the width is there on coming back to the page");
    assert_eq!(next.cols.cols[2].w, design[2], "and only that one changed");
    // a saved list of another length is of other columns; a width out of the limits is brought into them
    next.d.cfg.colw.insert(page_no(Page::Details), vec![50.0; 3]);
    next.d.cfg.colw.insert(page_no(Page::Processes), vec![0.0, 5000.0, 1.0, 104.0, 96.0, 88.0, 64.0, 124.0]);
    next.go_page(Page::Details);
    assert_eq!(next.table_cols(Page::Details).cols.iter().map(|c| c.w).collect::<Vec<_>>(), details);
    next.go_page(Page::Processes);
    let c = next.table_cols(Page::Processes);
    assert_eq!((c.cols[1].w, c.cols[2].w), (COL_MAX, c.cols[2].min));
}

#[test]
fn the_pages_of_the_sidebar_open_in_order_and_remember_the_choice() {
    let (mut tm, fake) = window("processes");
    for (i, p) in NAV_PAGES.iter().enumerate() {
        click(&mut tm, ID_NAV + i as i32);
        assert_eq!(tm.page, *p);
    }
    assert!(fake.log_of().iter().any(|l| l.starts_with("save settings view=")), "the page is saved");
}

#[test]
fn the_alert_names_the_worst_process_and_can_be_dismissed() {
    let (mut tm, fake) = window("processes");
    let pid = tm.alert_key().expect("winhelper is rated High");
    assert_eq!(tm.alert_name(pid), "winhelper.exe");
    click(&mut tm, ID_ALERT_HIDE);
    assert!(tm.alert_key().is_none());
    assert!(fake.changes().is_empty(), "dismissing touches nothing");
    let (mut tm, fake) = window("processes");
    click(&mut tm, ID_ALERT_END);
    assert_eq!(fake.changes().iter().filter(|l| l.starts_with("kill ")).count(), 1, "End task on the alert ends that one process");
}

#[test]
fn the_speed_page_switches_things_through_the_fake_and_asks_before_the_defender() {
    use crate::boost::Id as B;
    let (mut tm, fake) = window("speed");
    assert!(tm.boost_on(B::Shell) && tm.boost_on(B::MemAuto) && !tm.boost_on(B::Game));
    click(&mut tm, ID_PROF + 1); // Game
    assert!(fake.changes().iter().any(|l| l == "boost game true"));
    tm.rebuild();
    assert!(tm.boost_on(B::Game));
    click(&mut tm, ID_PROF); // Normal again
    assert!(fake.changes().iter().any(|l| l == "boost game false"));
    let before = fake.changes().len();
    let cx = click(&mut tm, ID_TWEAK + 2 * 2 + 1); // the Defender switch
    assert_eq!(dialogs(&cx), vec![TAG_BOOST], "exclusions in Defender are asked about");
    assert_eq!(fake.changes().len(), before, "and not made until it is said yes");
    let mut cx = Cx::default();
    tm.command(TAG_BOOST, 1, &mut cx);
    assert!(fake.changes().iter().any(|l| l == "boost defender true"));
}

#[test]
fn a_tweak_that_is_already_set_by_something_else_shows_on_and_is_not_switched() {
    use crate::boost::{Id as B, State};
    let (mut tm, fake) = window("speed");
    {
        let mut m = fake.boost.lock().unwrap();
        m.insert(B::Ntfs.key(), State::AlreadySet);
        m.insert(B::Defender.key(), State::Unavailable("Microsoft Defender is not installed".into()));
    }
    tm.rebuild();
    assert!(tm.boost_on(B::Ntfs), "set already counts as on");
    assert!(!tm.boost_on(B::Defender), "Defender is not installed: nothing is on");
}

#[test]
fn the_performance_page_has_a_menu_a_summary_view_and_copies_the_device() {
    let (mut tm, fake) = window("performance");
    assert!(!tm.d.cfg.summary);
    // a right click on the card opens the menu of the page, nothing else happens
    let mut cx = Cx::default();
    tm.click(ID_PERF_CARD, Button::Right, 10.0, 10.0, &mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Menu { tag, items, .. } if *tag == TAG_ROW_MENU && items.len() == 11)));
    let act = |a: Act| tm.menu_acts.iter().position(|x| *x == a).expect("in the menu");
    let (summary, range, low, picture, monitor) = (act(Act::PerfSummary), act(Act::PerfRange(1800)), act(Act::Speed(2)), act(Act::PerfPicture), act(Act::ResourceMonitor));
    let mut cx = Cx::default();
    tm.click(ID_CHART, Button::Left, 10.0, 10.0, &mut cx);
    assert!(!cx.reqs.iter().any(|r| matches!(r, Req::Menu { .. })), "a left click opens no menu");
    // the summary view: from the menu, saved; a double click on the chart takes it back
    let mut cx = Cx::default();
    tm.command(TAG_ROW_MENU, summary, &mut cx);
    assert!(tm.d.cfg.summary && fake.changes().iter().any(|l| l.starts_with("save settings")));
    tm.double(ID_CHART, &mut cx);
    assert!(!tm.d.cfg.summary);
    // Ctrl+C: the title, the device and the numbers of the chosen device, tab-separated
    let mut cx = Cx::default();
    assert!(tm.key(0x43, Mods { ctrl: true, shift: false }, &mut cx));
    let text = cx.reqs.iter().find_map(|r| if let Req::Clipboard(t) = r { Some(t.clone()) } else { None }).expect("the clipboard");
    assert!(text.lines().count() > 3 && text.contains('\t'), "{text}");
    // the range of the charts, the update speed (the next look is that far away), the picture and Windows' own monitor
    tm.command(TAG_ROW_MENU, range, &mut cx);
    assert_eq!(tm.d.cfg.range, 1800);
    let mut cx = Cx::default();
    tm.command(TAG_ROW_MENU, low, &mut cx);
    assert!(tm.d.cfg.speed == 2 && cx.reqs.iter().any(|r| matches!(r, Req::Wake(4000))));
    // SAFETY: COM for the renderer on this thread.
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    tm.command(TAG_ROW_MENU, picture, &mut cx);
    tm.command(TAG_ROW_MENU, monitor, &mut cx);
    let log = fake.changes();
    assert!(log.iter().any(|l| l.starts_with("export ") && l.ends_with(".png")) && log.iter().any(|l| l == "resource monitor"), "{log:?}");
    // on another page Ctrl+C is not taken
    let (mut tm, _) = window("processes");
    assert!(!tm.key(0x43, Mods { ctrl: true, shift: false }, &mut Cx::default()));
}

#[test]
fn rules_come_from_the_menu_and_go_with_delete() {
    let (mut tm, _) = window("processes");
    pick(&mut tm, "winhelper.exe");
    let mut cx = Cx::default();
    let before = tm.d.rules.len(); // the design's three
    tm.do_act(Act::RuleLower, &mut cx);
    assert_eq!(tm.d.rules.len(), before + 1);
    tm.do_act(Act::RuleLower, &mut cx);
    assert_eq!(tm.d.rules.len(), before + 1, "the same rule twice is said, not added");
    tm.go_page(Page::Rules);
    tm.select_at(0);
    key(&mut tm, 0x2E);
    assert_eq!(tm.d.rules.len(), before);
    assert!(tm.sel.is_none(), "the rows moved up: nothing stays picked to be deleted by the next Delete");
}

#[test]
fn always_use_priority_is_a_rule_per_program_with_the_class_ticked_and_greyed_with_a_reason_where_it_cannot_be() {
    let below = crate::sys::PRIORITIES[1].1;
    // one program with a rule: the five classes (the highest first, as "Priority" has them), the one it keeps ticked, "Don't set"
    let (mut tm, fake) = window("priority-menu");
    let items = tm.row_menu();
    let always = items.iter().find(|m| m.icon == Some(crate::look::I_CLOCK)).expect("the row");
    assert!(!always.disabled && always.sub.len() == 6);
    let ticked: Vec<usize> = always.sub.iter().enumerate().filter(|(_, m)| m.radio == Some(true)).map(|(i, _)| i).collect();
    assert_eq!(ticked, vec![3], "Below normal, the fourth from the top");
    assert!(always.sub[5].radio.is_none(), "Don't set is a row of its own");
    let n = tm.menu_acts.iter().filter(|a| matches!(a, Act::RulePrio(_))).count();
    let leaves: usize = items.iter().map(|m| if m.sub.is_empty() { usize::from(!m.sep) } else { m.sub.len() }).sum();
    assert_eq!((n, tm.menu_acts.iter().filter(|a| **a == Act::RuleNone).count(), tm.menu_acts.len()), (5, 1, leaves), "an act for every leaf, the sub-menus' too");
    // a program without one gets no "Don't set"
    pick(&mut tm, "claude.exe");
    let items = tm.row_menu();
    assert_eq!(items.iter().find(|m| m.icon == Some(crate::look::I_CLOCK)).map(|m| m.sub.len()), Some(5));
    // choosing one makes the rule, says it and keeps it; the real priority of nothing is touched here
    let mut cx = Cx::default();
    tm.do_act(Act::RulePrio(below), &mut cx);
    let r = tm.d.rules.iter().find(|r| r.proc == "claude.exe").expect("the rule");
    assert!(r.enabled && r.act == crate::store::RuleAct::Priority(below));
    assert!(tm.toast.as_ref().is_some_and(|t| t.text.contains("claude.exe") && t.text.contains('\u{2192}') && t.text.contains(crate::sys::PRIORITIES[1].0)));
    assert!(fake.changes().iter().all(|l| !l.starts_with("priority ")), "the rule is kept at the next refresh, not by the menu");
    // another class edits it; "Don't set" ends it
    tm.do_act(Act::RulePrio(crate::sys::PRIORITIES[0].1), &mut cx);
    assert_eq!(tm.d.rules.iter().filter(|r| r.proc == "claude.exe").count(), 1);
    tm.do_act(Act::RuleNone, &mut cx);
    assert!(tm.d.rules.iter().all(|r| r.proc != "claude.exe"));
    // Windows' own, and a pick of several programs: greyed, with the reason, and no rule
    for (state, key) in [("priority-system", "svchost.exe"), ("priority-several", "notes.exe")] {
        let (mut tm, _) = window(state);
        pick(&mut tm, key);
        let items = tm.row_menu();
        let always = items.iter().find(|m| m.icon == Some(crate::look::I_CLOCK)).expect("the row stays");
        assert!(always.disabled && always.sub.is_empty() && !always.kbd.is_empty(), "{state}: greyed, with its reason beside it");
        let n = tm.d.rules.len();
        tm.do_act(Act::RulePrio(below), &mut Cx::default());
        assert_eq!(tm.d.rules.len(), n, "{state}: and no rule is made even when asked");
    }
}

#[test]
fn a_rule_that_is_off_is_dimmed_in_its_row_and_comes_back_with_the_menu_and_the_button() {
    let (mut tm, _) = window("rule-off");
    let rule = tm.selected_rule().cloned().expect("the picked rule");
    assert!(!rule.enabled && rule.proc == "discord.exe");
    // the row says the condition as it is, and the action as "Off ·" the class it keeps; the pill's text is the model's
    let cells = &tm.selected_row().expect("row").cells;
    assert!(cells[2].contains(crate::sys::PRIORITIES[0].0) && cells[2] != crate::model::rule_action(&crate::store::Rule { enabled: true, ..rule.clone() }));
    // the rule's menu: Priority (one of five ticked), turn on, a line, Delete
    let items = tm.row_menu();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].sub.iter().filter(|m| m.radio == Some(true)).count(), 1);
    assert!(items[2].sep && items[3].danger);
    assert_eq!(tm.head_actions().iter().filter(|a| a.0 == HeadAct::Do(Act::RuleToggle)).count(), 1);
    // another class keeps it off; turning it on and off again goes by the menu act and the head's button alike
    let mut cx = Cx::default();
    tm.do_act(Act::RulePrio(crate::sys::PRIORITIES[3].1), &mut cx);
    assert!(!tm.selected_rule().expect("rule").enabled);
    tm.do_act(Act::RuleToggle, &mut cx);
    assert!(tm.selected_rule().expect("rule").enabled);
    click(&mut tm, ID_ACT);
    assert!(!tm.selected_rule().expect("rule").enabled, "the first button of the Rules head is the on/off one");
    // a CPU rule can go off too, and has no Priority in its menu
    tm.select_at(0);
    let items = tm.row_menu();
    assert!(items.iter().all(|m| m.sub.is_empty()) && items.len() == 3);
    tm.do_act(Act::RuleToggle, &mut cx);
    assert!(!tm.d.rules[0].enabled);
    let (cpu_rule, now) = (tm.d.rules[0].clone(), tm.selected_row().expect("row").cells[2].clone());
    assert_ne!(now, crate::model::rule_action(&crate::store::Rule { enabled: true, ..cpu_rule }), "its action says it is off");
}

#[test]
fn close_asks_once_then_goes_to_the_tray_or_quits_and_the_tray_commands_work() {
    let (mut tm, fake) = window("tray-question");
    let mut cx = Cx::default();
    assert!(!tm.close(&mut cx), "the first close does not close");
    assert_eq!(dialogs(&cx), vec![TAG_TRAY], "it asks: keep it in the tray, or quit?");
    // "Keep in tray" (2): the window is hidden, the program runs on
    let mut cx = Cx::default();
    tm.command(TAG_TRAY, 2, &mut cx);
    assert!(fake.log_of().iter().any(|l| l == "window: hide"));
    assert!(tm.d.cfg.to_tray && tm.d.cfg.tray_asked);
    // from now on a close hides without asking
    let mut cx = Cx::default();
    assert!(!tm.close(&mut cx) && dialogs(&cx).is_empty());
    // the icon, or Show in its menu: the window comes back
    let mut cx = Cx::default();
    tm.message(MSG_TRAY_SHOW, 0, 0, &mut cx);
    assert!(fake.log_of().iter().any(|l| l == "window: show"));
    tm.m.hide_window(0);
    tm.message(MSG_TRAY_CMD, 1, 0, &mut cx);
    assert_eq!(fake.shown.load(std::sync::atomic::Ordering::Relaxed), 2);
    // the tray menu's Exit quits for real
    tm.message(MSG_TRAY_CMD, 6, 0, &mut cx);
    assert!(tm.quitting && cx.reqs.iter().any(|r| matches!(r, Req::Close)));
    assert!(tm.close(&mut cx), "and the close that follows is let through");
    assert!(fake.log_of().iter().any(|l| l == "window: tray remove"));
    // "Quit" (1) in the first question quits the same way
    let (mut tm, _) = window("tray-question");
    let mut cx = Cx::default();
    tm.close(&mut cx);
    let mut cx = Cx::default();
    tm.command(TAG_TRAY, 1, &mut cx);
    assert!(tm.quitting && !tm.d.cfg.to_tray);
}

#[test]
fn a_tick_while_the_window_is_away_keeps_the_numbers_and_draws_nothing() {
    let (mut tm, fake) = window("processes");
    tm.m.hide_window(0);
    let mut cx = Cx::default();
    tm.wake(&mut cx);
    assert!(tm.away);
    assert!(!cx.reqs.iter().any(|r| matches!(r, Req::Invalidate)), "nothing to draw for a window nobody sees");
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Wake(ms) if *ms >= 4000)), "the tray looks every 5 s");
    assert!(fake.log_of().iter().any(|l| l == "read: refresh"));
    tm.m.show_window(0);
    let mut cx = Cx::default();
    tm.wake(&mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Invalidate)) && cx.reqs.iter().any(|r| matches!(r, Req::Wake(1000))), "shown again: a frame a second");
}

#[test]
fn the_settings_and_the_more_menu_reach_the_fake_not_the_registry() {
    let (mut tm, fake) = window("settings");
    click(&mut tm, ID_SETSW + 2); // start with Windows
    assert!(fake.changes().iter().any(|l| l == "autostart true"));
    click(&mut tm, ID_SETBTN); // restart as administrator
    assert!(fake.changes().iter().any(|l| l == "relaunch as administrator"));
    click(&mut tm, ID_SETSW + 3); // per-process network: needs rights
    assert!(tm.toast.is_some() && fake.changes().iter().all(|l| !l.starts_with("etw")), "without rights ETW is not started");
    let (mut tm, fake) = window("processes");
    let items = tm.more_menu();
    assert!(items.iter().any(|i| i.text.contains("CSV")));
    let mut cx = Cx::default();
    tm.do_act(Act::Export, &mut cx);
    assert!(fake.changes().iter().any(|l| l.starts_with("export rtaskmgr-")), "the CSV goes to the fake's Desktop");
    tm.run_answers(&mut cx); // the Save dialog answers from its own thread: where it went
    assert!(tm.toast.as_ref().is_some_and(|t| t.text.contains("Desktop\\rtaskmgr-")), "the toast says where the file went");
    let n = fake.changes().len();
    tm.do_act(Act::RunTask, &mut cx);
    assert!(tm.run.is_some() && fake.changes().len() == n, "Run new task is a dialog of our own: nothing is started yet");
}

#[test]
fn a_history_deleted_is_the_programs_own_file_through_the_fake() {
    let (mut tm, fake) = window("history");
    assert!(!tm.rows.is_empty());
    let mut cx = Cx::default();
    tm.do_act(Act::ClearHistory, &mut cx);
    assert!(tm.rows.is_empty() && fake.changes().iter().any(|l| l == "clear history"));
}

#[test]
fn the_tips_of_the_flagged_say_why_on_one_line() {
    assert_eq!(crate::draw::tip_line("Why flagged:\nHigh — Unsigned\nHigh — runs from %TEMP%"), "Unsigned · runs from %TEMP%");
    assert_eq!(crate::draw::tip_line(""), "");
}

#[test]
fn every_table_page_has_columns_the_rows_fill() {
    for p in [Page::History, Page::Startup, Page::Details, Page::Services, Page::Rules] {
        let (mut tm, _) = window("processes");
        tm.go_page(p);
        let spec = table_spec(p);
        assert!(spec.iter().filter(|s| s.1 == 0.0).count() == 1, "{p:?}: one column takes what the others leave");
        let cols = tm.table_cols(p).cols.len();
        assert_eq!(cols, spec.len());
        for r in &tm.rows {
            assert!(spec.iter().all(|s| s.0 == SWITCH_COL || s.0 < r.cells.len()), "{p:?}: every column has its cell");
        }
    }
}

#[test]
fn whats_slow_is_in_the_sidebar_between_speed_and_rules_and_counts_what_is_slow() {
    let order: Vec<Page> = NAV_PAGES.to_vec();
    let at = |p: Page| order.iter().position(|x| *x == p).expect("in the sidebar");
    assert_eq!((at(Page::Boost) + 1, at(Page::Insights) + 1), (at(Page::Insights), at(Page::Rules)));
    let (tm, _fake) = window("slow");
    assert_eq!(tm.page, Page::Insights);
    assert_eq!(tm.slow.n, 1, "the startup is slow in the design's data");
    let (tm, _fake) = window("slow-ok");
    assert_eq!(tm.slow.n, 0, "nothing: no badge");
    let (tm, _fake) = window("slow-app");
    assert_eq!(tm.slow.n, 2);
}

#[test]
fn turning_off_a_startup_app_goes_through_the_fake_and_undo_turns_it_on_again() {
    use crate::draw::slowpage::{ID_SLOW, ID_SLOW_ALL, ID_SLOW_DEL};
    let (mut tm, fake) = window("slow");
    let claude = tm.slow.boot.delays.iter().position(|d| d.name == "Claude").expect("a row");
    assert!(tm.slow.boot.delays[claude].on);
    click(&mut tm, ID_SLOW_DEL + claude as i32);
    assert_eq!(fake.changes(), vec!["startup Claude false"], "one entry, nothing else");
    assert!(!tm.slow.boot.delays[claude].on, "the row is read again: it is off");
    assert!(tm.toast.is_some());
    click(&mut tm, ID_SLOW_DEL + claude as i32);
    assert_eq!(fake.changes(), vec!["startup Claude false", "startup Claude true"]);
    assert!(tm.slow.boot.delays[claude].on);
    // Defender and what has no entry have no button: the click does nothing
    let n = fake.changes().len();
    click(&mut tm, ID_SLOW_DEL);
    assert_eq!(fake.changes().len(), n);
    // turn off what is left: the verdict changes and the badge goes
    for i in 0..tm.slow.boot.delays.len() {
        if tm.slow.boot.delays[i].can && tm.slow.boot.delays[i].on {
            click(&mut tm, ID_SLOW_DEL + i as i32);
        }
    }
    assert!(!tm.slow.boot.bad && tm.slow.n == 0);
    // a denied change says so and keeps the row
    let (mut tm, fake) = window("slow");
    fake.deny.store(true, std::sync::atomic::Ordering::Relaxed);
    click(&mut tm, ID_SLOW_DEL + 1);
    assert!(tm.slow.boot.delays[1].on && tm.toast.as_ref().is_some_and(|t| t.text.contains("Claude")));
    // the cards fold: the one that is wrong is open, the others are not
    assert!(tm.slow_open.is_empty());
    click(&mut tm, ID_SLOW);
    assert_eq!(tm.slow_open.get(&0), Some(&false));
    click(&mut tm, ID_SLOW + 1);
    assert_eq!(tm.slow_open.get(&1), Some(&true));
    // "All startup apps"
    click(&mut tm, ID_SLOW_ALL);
    assert_eq!(tm.page, Page::Startup);
}

#[test]
fn check_again_reads_the_entries_once_and_waits_a_moment() {
    let (mut tm, fake) = window("slow");
    let reads = |f: &Fake| f.log_of().iter().filter(|l| *l == "read: startup").count();
    let before = reads(&fake);
    let acts = tm.head_actions();
    assert_eq!(acts.len(), 1);
    assert!(acts[0].3, "enabled");
    let mut cx = Cx::default();
    tm.do_act(Act::CheckSlow, &mut cx);
    assert!(tm.slow_chk.is_some());
    assert_eq!(reads(&fake), before + 1);
    tm.do_act(Act::CheckSlow, &mut cx);
    assert_eq!(reads(&fake), before + 1, "not again while it runs");
    assert!(!tm.head_actions()[0].3, "the button waits");
    assert!(fake.changes().is_empty(), "reading changes nothing");
}

#[test]
fn an_app_far_over_its_usual_can_be_ended_from_the_page_and_the_dialog_asks_for_a_group() {
    use crate::draw::slowpage::ID_SLOW_END;
    let (mut tm, fake) = window("slow-app");
    let first = &tm.slow.apps.rows[0];
    assert!(first.bad && first.name == "Discord" && first.pids.len() > 1);
    let cx = click(&mut tm, ID_SLOW_END);
    assert_eq!(dialogs(&cx), vec![TAG_END], "six processes: asked first");
    assert!(fake.changes().is_empty(), "nothing is ended until the red button");
}

#[test]
fn the_users_page_ends_the_app_whose_row_was_clicked() {
    let (mut tm, fake) = window("users");
    click(&mut tm, ID_UMET + 1); // by CPU: the rows are no longer in the order the processes came in
    let rows: Vec<Vec<u32>> = crate::draw::sorted_apps(&tm.users()[0], tm.u_metric).iter().map(|a| a.pids.clone()).collect();
    assert_ne!(rows[1], tm.users()[0].apps[1].pids, "the order differs, or this test proves nothing");
    click(&mut tm, ID_UEND + 1);
    assert_eq!(fake.changes(), vec![format!("kill {}", rows[1][0])]);
}

#[test]
fn a_second_start_shows_the_window_and_one_for_the_startup_apps_opens_that_page() {
    let (mut tm, fake) = window("processes");
    tm.m.hide_window(0);
    let mut cx = Cx::default();
    tm.message(MSG_TRAY_SHOW, 0, 0, &mut cx);
    assert!(fake.log_of().iter().any(|l| l == "window: show"));
    assert_eq!(tm.page, Page::Processes, "a plain second start keeps the page");
    tm.m.hide_window(0);
    tm.message(MSG_TRAY_SHOW, crate::single::SHOW_STARTUP, 0, &mut cx);
    assert_eq!(fake.shown.load(std::sync::atomic::Ordering::Relaxed), 2);
    assert_eq!(tm.page, Page::Startup, "`taskmgr /0 /startup` from Settings");
    tm.message(MSG_TRAY_SHOW, crate::single::SHOW_PERFORMANCE, 0, &mut cx);
    assert_eq!(tm.page, Page::Performance, "`taskmgr /performance` from the bar's load widgets");
}

/// "Run new task" opened, `s` typed into its field, and the answers of the fake's workers heard.
fn run_typed(s: &str) -> (Tm, Arc<Fake>) {
    let (mut tm, fake) = window("processes");
    let mut cx = Cx::default();
    tm.do_act(Act::RunTask, &mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Focus(ID_RUN_FIELD))), "the caret is in the field at once");
    tm.text(s, &mut in_field());
    tm.message(MSG_RUN, 0, 0, &mut cx);
    (tm, fake)
}

fn in_field() -> Cx {
    Cx { focus: Some(ID_RUN_FIELD), ..Cx::default() }
}

fn run_key(tm: &mut Tm, vk: u32) -> Cx {
    let mut cx = in_field();
    assert!(tm.key(vk, Mods::default(), &mut cx), "key {vk:#x}");
    let mut after = Cx::default();
    tm.message(MSG_RUN, 0, 0, &mut after);
    cx.reqs.extend(after.reqs);
    cx
}

const ENTER: u32 = 0x0D;
const ESC: u32 = 0x1B;
const DOWN: u32 = 0x28;

#[test]
fn a_started_line_closes_the_dialog_and_goes_to_the_top_of_the_saved_history() {
    let (mut tm, fake) = run_typed(" notepad.exe ");
    tm.d.cfg.run = vec!["cmd".into(), "NOTEPAD.exe".into()];
    assert_eq!(tm.run.as_ref().and_then(|r| r.look().cloned()), Some(crate::run::Look::App("Notepad".into())));
    run_key(&mut tm, ENTER);
    assert!(fake.changes().contains(&"run notepad.exe".to_string()), "{:?}", fake.changes());
    assert!(tm.run.as_ref().is_some_and(|r| r.out), "it fades");
    assert!(tm.toast.as_ref().is_some_and(|t| t.text.contains("notepad.exe")));
    assert_eq!(tm.d.cfg.run, vec!["notepad.exe", "cmd"], "no line twice");
    assert!(fake.changes().last().is_some_and(|l| l.starts_with("save settings")));
    // while it fades nothing in it answers, and no key falls through to the page
    let n = fake.changes().len();
    run_key(&mut tm, ENTER);
    click(&mut tm, ID_RUN_OK);
    tm.text("x", &mut in_field());
    assert_eq!(fake.changes().len(), n);
}

#[test]
fn a_line_that_does_not_start_keeps_the_dialog_the_text_and_says_so_until_it_is_edited() {
    let (mut tm, fake) = run_typed("notepd.exe");
    run_key(&mut tm, ENTER);
    let r = tm.run.as_ref().expect("the dialog");
    assert!(!r.out && r.busy.is_none() && r.err.contains("notepd.exe"), "{}", r.err);
    assert_eq!(r.field.text, "notepd.exe");
    assert!(tm.d.cfg.run.is_empty() && tm.toast.is_none(), "what did not start is not remembered");
    tm.text("x", &mut in_field());
    assert!(tm.run.as_ref().is_some_and(|r| r.err.is_empty()));
    // an empty line starts nothing
    let (mut tm, fake2) = run_typed("  ");
    run_key(&mut tm, ENTER);
    click(&mut tm, ID_RUN_OK);
    assert!(fake2.changes().is_empty());
    assert_eq!(fake.changes(), vec!["run notepd.exe"]);
}

#[test]
fn a_declined_administrator_prompt_closes_nothing_and_shows_no_error() {
    let (mut tm, fake) = run_typed("regedit");
    fake.deny.store(true, std::sync::atomic::Ordering::Relaxed);
    click(&mut tm, ID_RUN_ADMIN);
    run_key(&mut tm, ENTER);
    assert_eq!(fake.changes(), vec!["run regedit (administrator)"]);
    assert!(tm.run.as_ref().is_some_and(|r| !r.out && r.busy.is_none() && r.err.is_empty() && r.admin && r.field.text == "regedit"));
    assert!(tm.toast.is_none() && tm.d.cfg.run.is_empty());
}

#[test]
fn the_dialog_takes_one_start_at_a_time_and_a_late_failure_is_still_said() {
    let (mut tm, fake) = run_typed("notepd.exe");
    let mut cx = in_field();
    tm.key(ENTER, Mods::default(), &mut cx); // the answer has not come yet
    tm.key(ENTER, Mods::default(), &mut cx);
    tm.text("x", &mut cx);
    assert_eq!(fake.changes().len(), 1, "a second Enter waits for the first start");
    assert_eq!(tm.run.as_ref().map(|r| r.field.text.as_str()), Some("notepd.exe"), "and the line it is about stays");
    // closed and opened again meanwhile: the answer is not this dialog's
    tm.key(ESC, Mods::default(), &mut cx);
    tm.do_act(Act::RunTask, &mut cx);
    tm.message(MSG_RUN, 0, 0, &mut cx);
    assert!(tm.run.as_ref().is_some_and(|r| r.err.is_empty() && !r.out));
    assert!(tm.toast.as_ref().is_some_and(|t| t.text.contains("notepd.exe")));
}

#[test]
fn the_history_filters_is_walked_with_the_arrows_and_escape_closes_it_first() {
    let (mut tm, fake) = run_typed("");
    tm.d.cfg.run = ["notepad.exe", "cmd", "regedit", "calc", "control", "powershell"].map(String::from).to_vec();
    run_key(&mut tm, DOWN);
    let rows = |tm: &Tm| tm.run_rows(tm.run.as_ref().expect("the dialog"));
    assert!(tm.run.as_ref().is_some_and(|r| r.hist));
    assert_eq!(rows(&tm).len(), 5, "five at most");
    tm.text("C", &mut in_field());
    assert_eq!(rows(&tm), vec!["cmd", "calc", "control"]);
    run_key(&mut tm, DOWN);
    run_key(&mut tm, DOWN);
    run_key(&mut tm, ENTER);
    assert!(fake.changes().is_empty(), "Enter on a row only picks it");
    assert!(tm.run.as_ref().is_some_and(|r| r.field.text == "calc" && !r.hist));
    click(&mut tm, ID_RUN_HIST);
    run_key(&mut tm, ESC);
    assert!(tm.run.as_ref().is_some_and(|r| !r.hist && !r.out), "Escape closes the history");
    run_key(&mut tm, ESC);
    assert!(tm.run.as_ref().is_some_and(|r| r.out), "then the dialog");
}

#[test]
fn tab_stays_in_the_dialog_and_browse_fills_the_field() {
    let (mut tm, fake) = run_typed("");
    let tab = |tm: &mut Tm, from: i32, shift: bool| {
        let mut cx = Cx { focus: Some(from), ..Cx::default() };
        assert!(tm.key(0x09, Mods { ctrl: false, shift }, &mut cx));
        cx.reqs.iter().find_map(|r| if let Req::Focus(id) = r { Some(*id) } else { None }).expect("a focus")
    };
    let mut at = ID_RUN_FIELD;
    for want in [ID_RUN_HIST, ID_RUN_ADMIN, ID_RUN_BROWSE, ID_RUN_CANCEL, ID_RUN_OK, ID_RUN_CLOSE, ID_RUN_FIELD] {
        at = tab(&mut tm, at, false);
        assert_eq!(at, want);
    }
    assert_eq!(tab(&mut tm, ID_RUN_FIELD, true), ID_RUN_CLOSE);
    assert_eq!(tab(&mut tm, ID_SEARCH, false), ID_RUN_FIELD, "from the page behind it: into the field");
    // Enter on a button is the window's to press, and keys of the page do nothing
    let mut cx = Cx { focus: Some(ID_RUN_CANCEL), ..Cx::default() };
    assert!(!tm.key(ENTER, Mods::default(), &mut cx) && !tm.key(0x2E, Mods::default(), &mut cx));
    click(&mut tm, ID_RUN_BROWSE);
    let mut cx = Cx::default();
    tm.message(MSG_RUN, 0, 0, &mut cx);
    tm.message(MSG_RUN, 0, 0, &mut cx); // what the picked file is
    let r = tm.run.as_ref().expect("the dialog");
    assert_eq!((r.field.text.as_str(), r.busy), (r"C:\Program Files\WinRust\winrust-disk.exe", None));
    assert!(r.look().is_some() && fake.changes().is_empty(), "a picked file is not started yet");
    click(&mut tm, ID_RUN); // beside the dialog
    assert!(tm.run.as_ref().is_some_and(|r| r.out));
}

#[test]
fn ending_a_tree_spares_critical_children_and_processes_older_than_their_parent_pid() {
    let (mut tm, fake) = window("processes");
    pick(&mut tm, "msedge.exe");
    let root = tm.d.procs.iter_mut().find(|p| p.name.eq_ignore_ascii_case("msedge.exe")).unwrap();
    root.started = 1000; // the made-up machine gives this app no start times
    let root = root.clone();
    let extra = |pid: u32, name: &str, started: u64| {
        let mut p = root.clone();
        (p.pid, p.ppid, p.name, p.started) = (pid, root.pid, name.into(), started);
        p
    };
    // csrss under the tree (ending it is a blue screen), and a process that started before the one now wearing its parent's PID
    tm.d.procs.push(extra(90_001, "csrss.exe", root.started + 1));
    tm.d.procs.push(extra(90_002, "older.exe", root.started.saturating_sub(1)));
    tm.d.procs.push(extra(90_003, "child.exe", root.started + 1));
    let mut cx = Cx::default();
    tm.do_act(Act::EndTree, &mut cx);
    tm.command(TAG_END, 1, &mut cx);
    let log = fake.changes();
    assert!(log.contains(&"kill 90003".to_string()), "a real child goes: {log:?}");
    assert!(!log.contains(&"kill 90001".to_string()), "csrss is never ended: {log:?}");
    assert!(!log.contains(&"kill 90002".to_string()), "a reused parent PID adopts nothing: {log:?}");
}

/// The window drawn at `w` x `h` with no window: what it names is where the pointer finds it.
struct Drawn {
    core: winrust_ui::core::Core,
    gfx: winrust_ui::gfx::Gfx,
    surf: winrust_ui::gfx::Surface,
    t: u64,
}

impl Drawn {
    fn new(state: &str, (w, h): (f32, f32)) -> Self {
        // SAFETY: COM for WIC on this thread.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let core = winrust_ui::core::Core::new(Box::new(window(state).0), (w, h), 1.0, 0);
        // the window's own clock: a wheel's glide starts on it
        let mut d = Self { core, gfx: winrust_ui::gfx::Gfx::new(1.0).expect("direct2d"), surf: winrust_ui::gfx::Surface::new(), t: winrust_ui::anim::now_ms() };
        d.frame();
        d
    }
    fn frame(&mut self) {
        self.t += 1000; // every glide has arrived
        let (w, h) = (self.core.size.0 as i32, self.core.size.1 as i32);
        let (core, t) = (&mut self.core, self.t);
        self.gfx.paint(&mut self.surf, w, h, |c| core.draw(c, t)).expect("a frame");
    }
    fn rect(&self, id: i32) -> winrust_ui::gfx::Rect {
        self.core.hits().get(id).map(|h| h.r).unwrap_or_else(|| panic!("no item {id}"))
    }
    fn has(&self, id: i32) -> bool {
        self.core.hits().get(id).is_some()
    }
    fn wheel_at(&mut self, x: f32, y: f32) {
        self.core.pointer_move(x, y, self.t);
        self.core.wheel(0.0, -5.0, Mods::default(), self.t);
        self.frame();
        self.frame();
    }
}

/// #730: in a short window the load card lay over the bottom of the menu; now it follows the menu and the column scrolls. The small
/// window has a column of icons, all of them in view at its least height.
#[test]
fn a_short_window_scrolls_the_sidebar_and_the_smallest_has_icons_that_all_fit() {
    let settings = ID_NAV + 10;
    let mut d = Drawn::new("performance", (1000.0, 560.0));
    assert!(side_card_y(560.0) >= d.rect(settings).y + d.rect(settings).h, "the card starts under the last page");
    let at = d.rect(settings).y;
    d.wheel_at(100.0, 300.0);
    assert!(d.rect(settings).y < at, "the sidebar scrolls");
    let d = Drawn::new("performance", (860.0, 560.0));
    let r = d.rect(settings);
    assert!(r.x + r.w <= 60.0 && r.y + r.h <= 560.0 && !d.has(scroll::bar_id(ID_SCROLL_SIDE)), "{r:?}");
    // the normal size is as designed: the card at the bottom, nothing to scroll
    let mut d = Drawn::new("performance", (1280.0, 780.0));
    assert_eq!(side_card_y(780.0), 780.0 - 155.0);
    let at = d.rect(settings).y;
    d.wheel_at(100.0, 300.0);
    assert_eq!(d.rect(settings).y, at);
}

/// The last column of every table ends inside the smallest window, and the widths dragged in a wider one come back with it.
#[test]
fn every_table_fits_the_smallest_window_and_the_widths_of_the_user_are_kept_for_the_wider_one() {
    for (state, page) in [("processes", Page::Processes), ("details", Page::Details), ("startup", Page::Startup), ("history", Page::History), ("rules", Page::Rules), ("services", Page::Services)] {
        let (mut tm, _) = window(state);
        tm.d.cfg.colw.insert(page_no(page), vec![300.0; table_spec(page).len()]);
        tm.size = (860.0, 560.0);
        let room = 800.0 - if page == Page::Processes { 32.0 } else { 44.0 };
        let used: f32 = tm.table_cols(page).layout(room).iter().map(|c| c.1).sum();
        assert!(used <= room + 0.5, "{state}: {used} of {room}");
        tm.keep_widths();
        assert_eq!(tm.d.cfg.colw[&page_no(page)][1], 300.0, "nothing of the small window is kept");
        tm.size = (1280.0, 780.0);
        assert!(tm.table_cols(page).cols.iter().filter(|c| c.w == 300.0).count() > 1, "{state}: the user's are back");
    }
}

#[test]
fn a_section_folds_with_a_click_on_its_heading_and_a_search_looks_in_it_all_the_same() {
    let (mut tm, _) = window("processes");
    assert!(tm.rows[0].header && tm.rows[0].expanded);
    let (all, windows) = (tm.rows.len(), tm.rows[0].cells[1].parse::<usize>().unwrap());
    let mut cx = Cx::default();
    tm.click(ID_PROW, Button::Left, 100.0, 100.0, &mut cx);
    assert_eq!(tm.rows.len(), all - windows, "its rows are gone, the heading stays");
    assert!(tm.rows[0].header && !tm.rows[0].expanded && tm.sel.as_deref() != Some("section:windows"));
    tm.search.set_text("spotify");
    tm.rebuild();
    assert!(tm.rows.iter().any(|r| r.key == "spotify.exe"));
    tm.search.set_text("");
    tm.click(ID_PROW, Button::Left, 100.0, 100.0, &mut cx);
    assert_eq!(tm.rows.len(), all);
}

#[test]
fn paused_stops_the_numbers_of_a_window_that_is_looked_at_and_not_of_one_in_the_tray() {
    use std::sync::atomic::Ordering::Relaxed;
    let (mut tm, fake) = window("performance");
    tm.d.cfg.speed = 3;
    let reads = |f: &crate::demo::Fake| f.log_of().iter().filter(|l| *l == "read: refresh").count();
    let before = reads(&fake);
    tm.wake(&mut Cx::default());
    assert_eq!(reads(&fake), before);
    fake.hidden.store(true, Relaxed);
    tm.wake(&mut Cx::default());
    assert_eq!(reads(&fake), before + 1, "the rules and the history go on");
    // and the next start is not paused
    let kept = crate::store::parse(&crate::store::render(&tm.d.cfg));
    assert_eq!((kept.speed, kept.range), (1, 60));
}

/// Half an hour in 500 steps of the screen: every step is the highest of its seconds, the newest at the right edge.
#[test]
fn a_long_chart_keeps_its_peaks() {
    let mut q = std::collections::VecDeque::from(vec![0.0f32; 1800]);
    q[700] = 100.0;
    let r = winrust_ui::gfx::Rect::new(0.0, 0.0, 500.0, 100.0);
    let pts = Tm::chart_points(&q, r, 1800, 100.0, 0.0);
    assert!(pts.len() <= 500 && pts.last().unwrap().0 == 500.0 && pts[0].0 >= 0.0);
    assert_eq!(pts.iter().filter(|p| p.1 == 0.0).count(), 1, "one second at the top is seen");
    // a minute of it: a point a second
    assert_eq!(Tm::chart_points(&q, r, 60, 100.0, 0.0).len(), 60);
}

/// #730: the four tiles of the Performance card were 68 wide at the smallest window (every value cut), and what did not fit
/// was out of reach.
#[test]
fn the_performance_page_keeps_tiles_readable_and_reaches_what_does_not_fit() {
    assert_eq!((tile_cols(296.0), tile_cols(716.0)), (2, 4), "the card at 1000 and at 1280 wide");
    // too short for the card: it scrolls, and the chart still takes the right click
    let mut d = Drawn::new("performance", (860.0, 400.0));
    let chart = d.rect(ID_CHART);
    assert!(d.has(scroll::bar_id(ID_SCROLL_PERF)));
    d.wheel_at(chart.cx(), chart.cy());
    assert!(d.rect(ID_CHART).y < chart.y);
    // too short for the five devices at a readable height: the list scrolls
    let mut d = Drawn::new("performance", (860.0, 340.0));
    let tab = d.rect(ID_PERF);
    assert!(tab.h >= 52.0, "{tab:?}");
    d.wheel_at(tab.cx(), tab.cy());
    assert!(d.rect(ID_PERF + 1).y < tab.y + tab.h + 6.0);
    // at the normal size neither has a bar
    let d = Drawn::new("performance", (1280.0, 780.0));
    assert!(!d.has(scroll::bar_id(ID_SCROLL_PERF)) && !d.has(scroll::bar_id(ID_SCROLL_PERF_LIST)) && !d.has(scroll::bar_id(ID_SCROLL_SIDE)));
    assert_eq!(d.rect(ID_PERF).h, 68.0);
}
