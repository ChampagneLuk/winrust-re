//! Every address the pages hand to the shell passes the address check: a refused one would be a row that does nothing.
use super::*;
use crate::sysx::{Link, link_kind};

fn asked(d: &Demo) -> impl Iterator<Item = String> {
    d.log().into_iter().filter_map(|l| l.strip_prefix("open_link ").map(String::from))
}

/// The addresses that a click on any part of any line, a group's button or the summary card, in any state of the demo, asks the
/// source to open. A fresh window for each: one click (a pairing, a dialog) must not keep the next from reaching its line.
fn handed_out() -> Vec<String> {
    let mut out = Vec::new();
    for state in demo::STATES {
        let first = win(state).0;
        let n = first.pg.groups.iter().map(|g| g.rows.len()).sum::<usize>();
        let lines = (0..n).flat_map(|flat| [P_BODY, P_CTL, P_ACT].map(|part| row_id(flat, part)));
        let heads = (0..first.pg.groups.len()).map(|g| ID_GACT + g as Id);
        for id in lines.chain(heads).chain([crate::app::ID_HERO]) {
            let (mut s, d) = win(state);
            click(&mut s, id);
            out.extend(asked(&d));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[test]
fn no_address_a_page_hands_out_is_refused() {
    let all = handed_out();
    for a in &all {
        assert_ne!(link_kind(a), Link::Refused, "{a}");
    }
    // one of each place in the window that opens an address: a new place has to show up here too
    let places = ["windowsdefender:", "ms-settings:bluetooth", "ms-settings:windowsupdate-options", "ms-settings:defaultapps?", "shell:::{", "https://support.microsoft.com/"];
    for p in places {
        assert!(all.iter().any(|a| a.starts_with(p)), "no click reached {p}: {all:?}");
    }
    let app = include_str!("../app.rs");
    assert_eq!(app.matches("os().open_link(").count(), 1, "every address goes through follow_link, which says when it fails");
    assert_eq!(app.matches("self.follow_link(").count(), places.len(), "app.rs opens addresses in as many places as are listed here");
}

#[test]
fn an_address_that_is_refused_says_so() {
    for bad in ["http://example.com/", "file:///C:/x.exe", "calc.exe", "ms-settings:x y", "windowsdefender:\"", "https://support.microsoft.com.evil.test/"] {
        assert_eq!(link_kind(bad), Link::Refused, "{bad}");
    }
    let (mut s, _) = win("security");
    let mut cx = Cx::default();
    assert!(!s.follow_link("calc.exe", &mut cx));
    assert_eq!(toasts(&cx).len(), 1, "{:?}", toasts(&cx));
    let mut cx = Cx::default();
    assert!(s.follow_link("windowsdefender://threatsettings", &mut cx));
    assert!(toasts(&cx).is_empty());
}