//! The bar's menu being arranged on the Right-click menu page (the demo's menu: nothing here writes a file).

use super::*;
use crate::{
    app::{B_DOWN, B_OUT, B_RULE, B_UP, ID_BAR_OUT, bar_id},
    os::Os,
};
use winrust_common::barmenu::{Item, Menu, Row as MenuRow};

fn items(d: &Demo) -> Vec<Item> {
    d.bar_menu().rows.iter().map(|r| r.item).collect()
}

/// A click of the pointer on a button of a row (the press comes first, as from the window).
fn point(s: &mut Settings, id: Id) -> Cx {
    let mut cx = Cx::default();
    s.down(id, Button::Left, 0.0, 0.0, &mut cx);
    s.release(id, &mut cx);
    s.click(id, Button::Left, 0.0, 0.0, &mut cx);
    cx
}

fn focus(cx: &Cx) -> Option<Id> {
    cx.reqs.iter().find_map(|r| if let Req::Focus(id) = r { Some(*id) } else { None })
}

#[test]
fn the_switch_at_the_top_changes_between_the_two_menus() {
    let (mut s, d) = win("menu");
    let pick = |s: &mut Settings, i: Id| press(s, |l| matches!(l.row, Row::Cycle(_, _, Op::MenuOf)), P_SEG + i);
    pick(&mut s, 1);
    assert!(matches!(&s.pg.groups[1].extra, Extra::BarMenu(rows) if rows.len() == 12));
    assert!(matches!(&s.pg.groups[2].extra, Extra::BarOut(out) if out.len() == 6 && out[0] == Item::Cascade));
    assert!(s.pg.groups[1].act.is_none(), "it is the default: nothing to reset");
    pick(&mut s, 0);
    assert!(matches!(s.pg.groups[1].extra, Extra::Menu(_)));
    assert!(d.log().is_empty());
}

#[test]
fn the_buttons_of_a_row_move_it_part_it_and_take_it_out() {
    let (mut s, d) = win("barmenu");
    assert_eq!(focus(&point(&mut s, bar_id(1, B_UP))), None, "the pointer leaves the focus alone");
    assert_eq!(items(&d)[..2], [Item::WindowsSettings, Item::BarSettings]);
    point(&mut s, bar_id(0, B_DOWN));
    assert_eq!(d.bar_menu(), Menu::default());
    point(&mut s, bar_id(2, B_RULE));
    assert!(d.bar_menu().rows[2].rule);
    point(&mut s, bar_id(11, B_OUT));
    assert_eq!(items(&d).last(), Some(&Item::Purge));
    assert_eq!(d.log().len(), 4, "each is written at once");
    // what cannot be done does nothing: over the first, under the last, Bar settings out
    for id in [bar_id(0, B_RULE), bar_id(0, B_UP), bar_id(10, B_DOWN), bar_id(0, B_OUT), bar_id(40, B_OUT)] {
        point(&mut s, id);
    }
    assert_eq!(d.log().len(), 4);
}

#[test]
fn with_the_keyboard_the_focus_goes_with_the_row() {
    let (mut s, d) = win("barmenu");
    assert_eq!(focus(&click(&mut s, bar_id(2, B_UP))), Some(bar_id(1, B_UP)));
    assert_eq!(focus(&click(&mut s, bar_id(1, B_UP))), Some(bar_id(0, B_DOWN)), "there is no further up: the button that works");
    assert_eq!(focus(&click(&mut s, bar_id(10, B_DOWN))), Some(bar_id(11, B_UP)));
    assert_eq!(items(&d)[0], Item::Personalize);
    assert_eq!(focus(&click(&mut s, bar_id(0, B_OUT))), Some(bar_id(0, B_DOWN)), "Bar settings is there now, and it cannot go");
    assert_eq!(focus(&click(&mut s, bar_id(10, B_OUT))), Some(bar_id(9, B_OUT)));
}

#[test]
fn an_item_comes_back_from_beside_the_menu() {
    let (mut s, d) = win("barmenu-only");
    click(&mut s, ID_BAR_OUT + 1);
    assert_eq!(d.bar_menu().rows, [MenuRow { item: Item::BarSettings, rule: false }, MenuRow { item: Item::Stack, rule: false }]);
    let (mut s, d) = win("barmenu-all");
    assert!(!s.pg.groups[2].empty.is_empty() && matches!(s.pg.groups[2].extra, Extra::None));
    click(&mut s, ID_BAR_OUT);
    assert!(d.log().is_empty());
}

#[test]
fn a_row_is_dragged_to_another_place_and_esc_lets_it_go() {
    let mut r = Rig::new("barmenu");
    let (x, y) = r.centre(bar_id(5, 0));
    let (_, to) = r.centre(bar_id(1, 0));
    let carry = |r: &mut Rig| {
        r.core.pointer_move(x - 200.0, y, r.t);
        r.core.down(Button::Left, x - 200.0, y, r.t);
        r.core.pointer_move(x - 200.0, to - 5.0, r.t);
        r.frame();
    };
    carry(&mut r);
    r.core.key(0x1B, Mods::default(), false, r.t);
    r.core.up(Button::Left, x - 200.0, to - 5.0, r.t);
    assert!(r.demo.log().is_empty(), "Esc: it stays where it was");
    r.frame();
    // the release went to another window (Win+L in the middle of the drag): the row goes back
    carry(&mut r);
    r.core.cancel_press(r.t);
    r.core.up(Button::Left, x - 200.0, to - 5.0, r.t);
    assert!(r.demo.log().is_empty(), "nothing was dropped");
    r.frame();
    carry(&mut r);
    r.core.up(Button::Left, x - 200.0, to - 5.0, r.t);
    r.frame();
    assert_eq!(items(&r.demo)[..3], [Item::BarSettings, Item::Terminal, Item::WindowsSettings]);
    // a press that does not leave the spot is no drag
    let (x, y) = r.centre(bar_id(3, 0));
    r.core.pointer_move(x - 200.0, y, r.t);
    r.core.down(Button::Left, x - 200.0, y, r.t);
    r.core.pointer_move(x - 198.0, y + 2.0, r.t);
    r.core.up(Button::Left, x - 198.0, y + 2.0, r.t);
    assert_eq!(r.demo.log().len(), 1);
}

#[test]
fn reset_windows_10_and_the_shortcuts() {
    let (mut s, d) = win("barmenu");
    let cx = press(&mut s, |l| matches!(l.row, Row::Item(_, _, Cmd::BarWin10)), P_CTL);
    assert_eq!((d.bar_menu().rows, toasts(&cx).len()), (Menu::windows10(), 1));
    let notes = |s: &Settings| if let Extra::BarMenu(rows) = &s.pg.groups[1].extra { rows.iter().filter(|r| !r.note.is_empty()).count() } else { 0 };
    assert_eq!(notes(&s), 2, "the task manager and Windows' settings");
    press(&mut s, |l| matches!(l.row, Row::Switch(_, _, Op::BarKeys)), P_CTL);
    assert!(!d.bar_menu().keys && notes(&s) == 0);
    let cx = click(&mut s, ID_GACT + 1);
    assert_eq!((d.bar_menu(), toasts(&cx).len()), (Menu { keys: false, ..Menu::default() }, 1), "the shortcuts are a choice of their own");
    assert!(s.pg.groups[1].act.is_none());
}

#[test]
fn a_menu_that_could_not_be_written_is_said_and_stays_as_it_was() {
    let (mut s, d) = win("barmenu");
    d.set_keys_ok(false);
    let cx = point(&mut s, bar_id(1, B_OUT));
    assert_eq!((toasts(&cx).len(), d.bar_menu()), (1, Menu::default()));
    assert!(matches!(&s.pg.groups[1].extra, Extra::BarMenu(rows) if rows.len() == 12));
}

#[test]
fn an_item_this_bar_does_not_have_says_so() {
    let (s, _d) = win("barmenu-missing");
    let Extra::BarMenu(rows) = &s.pg.groups[1].extra else { panic!("the menu") };
    assert_eq!(rows.iter().map(|r| r.here).collect::<Vec<_>>(), [true, true, false, true]);
    assert!(!rows[2].note.is_empty());
}