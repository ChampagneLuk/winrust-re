//! The file manager without a window: every key of the old window's list (`main.rs` header), the tabs, the address and search boxes, the
//! menus, drops and drags, driven through `App` on the made-up machine of the design, which records what it was asked to do. The tests
//! run in Russian (`lang!()`), so what they look at is structure and calls, not words.
use std::{path::PathBuf, sync::Arc};

use winrust_ui::{
    core::{App, DropFx},
    frame::{Button, Cx, Id, Mods, Req, Stand},
    gfx::Rect,
    widgets::{list::row_id, overlay::MenuItem},
};

use super::{
    backend::{Backend, BinDone, BinItem, BinOp, Clock, Do, Facts, Flag, Found, How, JobEnd, JobView, NewType, Opts, Places, Scope, Wait},
    bin::{F_BIN_EMPTY, F_BIN_RESTORE_ALL, I_BIN_RESTORE, sort_bin},
    demo::{Fake, build},
    live::{MSG_BIN_DONE, MSG_CLIPCUE, MSG_DRAG_DONE, MSG_MENU_OWN, MSG_PLACES, MSG_RELOAD, MSG_TAB_HOP, MSG_TICK},
    model::*,
    ops::*,
    text,
};
use crate::Row;

/// A window and its fake machine, with the keyboard focus the way the host keeps it between calls.
struct T {
    fm: Fm,
    fake: Arc<Fake>,
    focus: Option<Id>,
    menu: Option<(u32, Vec<MenuItem>)>,
    toasts: Vec<String>,
    /// The last question the window put up: its tag and what it said.
    dialog: Option<(u32, winrust_ui::widgets::overlay::Dialog)>,
    /// How many times the window asked to be closed.
    closed: usize,
    /// The keys that follow are auto-repeats of a key held down.
    repeat: bool,
    /// What the window asked of how it stands on the screen (F11).
    stands: Vec<Stand>,
}

impl T {
    fn new(state: &str) -> Self {
        let (fm, fake) = build(state);
        Self { fm, fake, focus: None, menu: None, toasts: Vec::new(), dialog: None, closed: 0, repeat: false, stands: Vec::new() }
    }

    fn cx(&self, alt: bool) -> Cx {
        Cx { alt, repeat: self.repeat, focus: self.focus, scale: 1.0, ..Cx::default() }
    }

    /// What the host does with what the app asked for.
    fn settle(&mut self, cx: Cx) {
        for r in cx.reqs {
            match r {
                Req::Focus(id) => self.focus = Some(id),
                Req::Menu { tag, items, .. } => self.menu = Some((tag, items)),
                Req::Toast { text, .. } => self.toasts.push(text),
                Req::Dialog { tag, dialog } => self.dialog = Some((tag, dialog)),
                Req::Close => self.closed += 1,
                Req::Stand(s) => self.stands.push(s),
                _ => {}
            }
        }
    }

    fn key(&mut self, vk: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        let mut cx = self.cx(alt);
        let used = self.fm.key(vk, Mods { ctrl, shift }, &mut cx);
        self.settle(cx);
        used
    }

    fn press(&mut self, vk: u32) -> bool {
        self.key(vk, false, false, false)
    }

    fn ctrl(&mut self, vk: u32) -> bool {
        self.key(vk, true, false, false)
    }

    fn alt(&mut self, vk: u32) -> bool {
        self.key(vk, false, false, true)
    }

    fn text(&mut self, s: &str) {
        let mut cx = self.cx(false);
        self.fm.text(s, &mut cx);
        self.settle(cx);
    }

    fn click(&mut self, id: Id, b: Button) {
        let mut cx = self.cx(false);
        self.fm.down(id, b, 10.0, 10.0, &mut cx);
        self.fm.click(id, b, 10.0, 10.0, &mut cx);
        self.fm.release(id, &mut cx);
        self.settle(cx);
    }

    fn message(&mut self, msg: u32) {
        let mut cx = self.cx(false);
        self.fm.message(msg, 0, 0, &mut cx);
        self.settle(cx);
    }

    /// The Recycle Bin's worker says it is done (the box is the window's to take back).
    fn bin_done(&mut self, d: BinDone) {
        let mut cx = self.cx(false);
        self.fm.message(MSG_BIN_DONE, Box::into_raw(Box::new(d)) as usize, 0, &mut cx);
        self.settle(cx);
    }

    /// The names of the items the Recycle Bin shows, in order.
    fn bin_names(&self) -> Vec<String> {
        self.fm.bin.iter().map(BinItem::name).collect()
    }

    /// Picks the bin's rows by the names the items had.
    fn pick(&mut self, names: &[&str]) {
        let ids: Vec<String> = self.fm.bin.iter().filter(|i| names.contains(&i.name().as_str())).map(|i| i.info.to_string_lossy().into_owned()).collect();
        assert_eq!(ids.len(), names.len(), "{names:?} are all in the bin");
        self.fm.select_names(&ids);
    }

    /// What the machine was asked since the last time (a listing's own housekeeping, `Navigated` and `Sizes`, is not looked at).
    fn calls(&self) -> Vec<String> {
        quiet(self.fake.take_calls())
    }

    fn names(&self) -> Vec<String> {
        self.fm.rows.iter().map(|r| r.name.clone()).collect()
    }

    fn row(&self, name: &str) -> usize {
        self.fm.rows.iter().position(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}"))
    }

    fn select(&mut self, name: &str) {
        self.fm.select_names(&[name.to_string()]);
    }

    fn one(&self) -> Option<String> {
        self.fm.one().map(|i| self.fm.rows[i].name.clone())
    }

    fn dir(&self) -> String {
        self.fm.dir.to_string_lossy().into_owned()
    }
}

fn quiet(calls: Vec<String>) -> Vec<String> {
    calls.into_iter().filter(|c| !c.starts_with("Navigated(") && !c.starts_with("Sizes {") && c != "Unwatch").collect()
}

const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_INSERT: u32 = 0x2D;
const VK_DELETE: u32 = 0x2E;
const VK_F2: u32 = 0x71;
const VK_F3: u32 = 0x72;
const VK_F4: u32 = 0x73;
const VK_F5: u32 = 0x74;
const VK_F11: u32 = 0x7A;
const VK_APPS: u32 = 0x5D;
const A: u32 = 0x41;
const C: u32 = 0x43;
const D: u32 = 0x44;
const F: u32 = 0x46;
const H: u32 = 0x48;
const L: u32 = 0x4C;
const M: u32 = 0x4D;
const N: u32 = 0x4E;
const T_: u32 = 0x54;
const V: u32 = 0x56;
const W: u32 = 0x57;
const X: u32 = 0x58;
const Y: u32 = 0x59;
const Z: u32 = 0x5A;

#[test]
fn enter_opens_a_folder_backspace_and_alt_arrows_walk_the_history() {
    let mut t = T::new("folder");
    assert_eq!(t.dir(), r"C:\");
    assert!(t.press(VK_RETURN)); // Projects is picked
    assert_eq!(t.dir(), r"C:\Projects");
    assert!(t.press(VK_BACK));
    assert_eq!(t.dir(), r"C:\");
    assert!(t.alt(VK_LEFT));
    assert_eq!(t.dir(), r"C:\Projects");
    assert!(t.alt(VK_RIGHT));
    assert_eq!(t.dir(), r"C:\");
    t.select("Projects");
    t.press(VK_RETURN);
    t.select("WinRust");
    t.press(VK_RETURN);
    assert_eq!(t.dir(), r"C:\Projects\WinRust");
    assert!(t.alt(VK_UP));
    assert_eq!(t.dir(), r"C:\Projects");
    assert!(t.fm.can_back() && !t.fm.can_forward());
}

#[test]
fn enter_on_a_file_opens_it_and_up_from_a_drive_root_is_this_pc() {
    let mut t = T::new("folder");
    t.select("config.toml");
    t.press(VK_RETURN);
    assert_eq!(t.calls(), [r#"Open("C:\\config.toml")"#]);
    assert_eq!(t.dir(), r"C:\", "a file does not navigate");
    t.press(VK_BACK);
    assert!(t.fm.at_pc(), "up from C:\\ lists the drives");
    assert_eq!(t.fm.rows.len(), 4);
    assert!(!t.fm.can_up(), "there is nothing above This PC");
    t.press(VK_BACK);
    assert!(t.fm.at_pc());
    // Enter on a drive opens it
    t.fm.select_names(&[r"D:\".to_string()]);
    t.press(VK_RETURN);
    assert_eq!(t.dir(), r"D:\");
}

#[test]
fn delete_cut_copy_paste_go_to_the_machine_as_the_shell_would_get_them() {
    let mut t = T::new("folder");
    t.select("Projects");
    t.press(VK_DELETE);
    t.ctrl(C);
    t.ctrl(X);
    t.ctrl(V);
    let calls = t.calls();
    assert_eq!(calls[0], r#"Delete { paths: ["C:\\Projects"], dir: "C:\\" }"#);
    assert_eq!(calls[1], r#"Clip { paths: ["C:\\Projects"], cut: false }"#);
    assert_eq!(calls[2], r#"Clip { paths: ["C:\\Projects"], cut: true }"#);
    assert_eq!(calls[3], r#"Paste("C:\\")"#);
    // several rows
    t.fm.list.click(0, false, false);
    t.fm.list.click(2, true, false);
    t.ctrl(C);
    assert_eq!(t.calls(), [r#"Clip { paths: ["C:\\PerfLogs", "C:\\Program Files (x86)"], cut: false }"#]);
    // nothing picked: nothing to delete or copy
    t.fm.list.sel.clear();
    t.press(VK_DELETE);
    t.ctrl(C);
    assert!(t.calls().is_empty());
}

#[test]
fn ctrl_z_and_ctrl_y_ask_the_machine_to_undo_and_redo_and_leave_a_text_box_its_own_keys() {
    let mut t = T::new("folder");
    assert!(t.ctrl(Z));
    assert!(t.ctrl(Y));
    assert_eq!(t.calls(), ["Undo", "Redo"]);
    // with Shift they are not these keys, and in the address box they belong to its text
    t.key(Z, true, true, false);
    t.key(Y, true, true, false);
    assert!(t.calls().is_empty());
    t.fm.addr_begin(&mut Cx::default());
    t.focus = Some(ID_ADDR);
    t.ctrl(Z);
    t.ctrl(Y);
    assert!(t.calls().is_empty(), "the box undoes its own typing");
}

#[test]
fn shift_del_asks_the_bins_question_and_only_the_red_button_deletes_for_good() {
    let mut t = T::new("folder");
    t.select("Projects");
    assert!(t.key(VK_DELETE, false, true, false));
    let (tag, d) = t.dialog.take().expect("a question");
    assert_eq!(tag, TAG_PURGE);
    assert!(d.danger && d.cancel == 0 && d.buttons.len() == 2 && d.title.contains("Projects"), "{}", d.title);
    assert!(t.calls().is_empty(), "nothing is deleted before the answer, and nothing goes to the Recycle Bin");
    t.fm.command(TAG_PURGE, 0, &mut Cx::default());
    assert!(t.calls().is_empty(), "Cancel deletes nothing");
    // the red button deletes what was asked about, whatever is picked by then
    t.key(VK_DELETE, false, true, false);
    t.select("Temp");
    t.fm.command(TAG_PURGE, 1, &mut Cx::default());
    assert_eq!(t.calls(), [r#"Purge { paths: ["C:\\Projects"], dir: "C:\\" }"#]);
    // several: the question counts them
    t.fm.list.click(0, false, false);
    t.fm.list.click(2, true, false);
    t.key(VK_DELETE, false, true, false);
    assert!(t.dialog.take().unwrap().1.title.contains("2 объекта"));
    // where Delete does nothing, Shift+Del does nothing: This PC, and nothing picked
    t.fm.list.sel.clear();
    t.key(VK_DELETE, false, true, false);
    let mut pc = T::new("this-pc");
    pc.fm.list.click(0, false, false);
    pc.key(VK_DELETE, false, true, false);
    assert!(t.dialog.is_none() && pc.dialog.is_none() && pc.calls().is_empty());
    // in the Recycle Bin it is the bin's own question, as Delete there
    let mut b = T::new("recycle-bin");
    b.key(VK_DELETE, false, true, false);
    assert_eq!(b.dialog.take().map(|d| d.0), Some(TAG_BIN_PURGE));
}

#[test]
fn ctrl_shift_n_makes_a_folder_and_opens_its_name_for_editing() {
    let mut t = T::new("folder");
    assert!(t.key(N, true, true, false));
    assert_eq!(t.calls(), ["new_entry New folder"]);
    let r = t.fm.ren.as_ref().expect("the name is open for editing");
    assert_eq!(r.name, "New folder");
    assert_eq!(t.focus, Some(ID_REN));
    assert_eq!(t.one().as_deref(), Some("New folder"));
    // typing replaces the whole name (a folder's name has no extension to keep), Enter makes it so
    t.text("Docs");
    assert!(t.press(VK_RETURN));
    assert_eq!(t.calls(), ["rename New folder -> Docs"]);
    assert!(t.fm.ren.is_none());
    assert!(t.names().contains(&"Docs".to_string()) && !t.names().contains(&"New folder".to_string()));
    assert_eq!(t.one().as_deref(), Some("Docs"), "the renamed item stays picked");
}

#[test]
fn f2_renames_a_file_keeping_its_extension_selected_apart_and_refuses_bad_names() {
    let mut t = T::new("folder");
    t.select("config.toml");
    assert!(t.press(VK_F2));
    let r = t.fm.ren.as_ref().unwrap();
    assert_eq!((r.field.anchor, r.field.caret), (0, "config".len()), "the name without its extension is selected");
    // a name with a character Windows does not allow: the box stays, shakes, and says so
    t.fm.ren.as_mut().unwrap().field.set_text("a:b.toml");
    t.press(VK_RETURN);
    assert!(t.fm.ren.is_some() && t.fm.ren.as_ref().unwrap().bad == 1 && !t.toasts.is_empty());
    // a name that is taken
    t.fm.ren.as_mut().unwrap().field.set_text("INSTALL.log");
    t.press(VK_RETURN);
    assert_eq!(t.fm.ren.as_ref().unwrap().bad, 2);
    assert!(t.calls().is_empty(), "nothing was renamed");
    // Esc lets go
    t.press(VK_ESCAPE);
    assert!(t.fm.ren.is_none());
    assert!(t.calls().is_empty());
    // the same name again is no rename either
    t.press(VK_F2);
    t.press(VK_RETURN);
    assert!(t.fm.ren.is_none() && t.calls().is_empty());
    // not in a search
    t.fm.query = Some("x".into());
    t.press(VK_F2);
    assert!(t.fm.ren.is_none());
}

#[test]
fn tabs_open_close_and_cycle_like_the_old_window() {
    let mut t = T::new("folder");
    assert_eq!((t.fm.tabs.len(), t.fm.active), (2, 0));
    assert!(t.ctrl(T_));
    assert_eq!((t.fm.tabs.len(), t.fm.active), (3, 2), "a new tab on the same folder, and it is the one shown");
    assert_eq!(t.fm.tabs[2], PathBuf::from(r"C:\"));
    // Ctrl+N is the same new tab, and makes no folder
    t.fake.take_calls();
    assert!(t.ctrl(N));
    assert_eq!((t.fm.tabs.len(), t.fm.active), (4, 3));
    assert!(t.calls().is_empty() && t.fm.ren.is_none(), "no folder was made");
    t.ctrl(W);
    assert_eq!((t.fm.tabs.len(), t.fm.active), (3, 2));
    // Ctrl+Tab goes round
    t.ctrl(VK_TAB);
    assert_eq!(t.fm.active, 0);
    // the second tab holds Downloads
    t.fm.tab_select(1, &mut Cx::default());
    assert!(t.dir().ends_with("Downloads"));
    // Ctrl+W closes the shown one: its neighbour takes over
    t.ctrl(W);
    assert_eq!(t.fm.tabs.len(), 2);
    assert_eq!(t.fm.active, 1);
    // Ctrl+Shift+Tab goes back
    t.key(VK_TAB, true, true, false);
    assert_eq!(t.fm.active, 0);
    t.ctrl(W);
    assert_eq!((t.fm.tabs.len(), t.closed), (1, 0), "the window stays while there is a tab to close");
    // Ctrl+W on the last tab closes the window (#371)
    t.ctrl(W);
    assert_eq!((t.fm.tabs.len(), t.closed), (1, 1));
}

#[test]
fn a_held_ctrl_w_closes_one_tab_not_every_tab_and_then_the_window() {
    let mut t = T::new("folder");
    assert!(t.ctrl(W));
    assert_eq!((t.fm.tabs.len(), t.closed), (1, 0));
    // the key stays down: Windows repeats the key-down, and the repeats are used up without doing anything
    t.repeat = true;
    for _ in 0..5 {
        assert!(t.ctrl(W), "a repeat is used, so nothing else takes it");
    }
    assert_eq!((t.fm.tabs.len(), t.closed), (1, 0));
    t.repeat = false;
    // Ctrl+Shift+W is not Ctrl+W
    assert!(!t.key(W, true, true, false));
    assert_eq!((t.fm.tabs.len(), t.closed), (1, 0));
    // the tab's cross and a middle click on a tab keep the last tab, as before
    t.fm.tab_close(0, &mut Cx::default());
    assert_eq!(t.fm.tabs.len(), 1);
}

#[test]
fn a_middle_click_on_a_folder_opens_it_in_a_new_tab_and_stays() {
    let mut t = T::new("folder");
    let i = t.row("Windows");
    t.click(row_id(ID_LIST, i), Button::Middle);
    assert_eq!(t.fm.tabs.len(), 3);
    assert_eq!(t.fm.tabs[2], PathBuf::from(r"C:\Windows"));
    assert_eq!(t.fm.active, 0, "the listing stays");
    assert_eq!(t.dir(), r"C:\");
    // on a file: nothing
    let f = t.row("config.toml");
    t.click(row_id(ID_LIST, f), Button::Middle);
    assert_eq!(t.fm.tabs.len(), 3);
    // a middle click on a tab closes it
    t.click(ID_TAB + 2, Button::Middle);
    assert_eq!(t.fm.tabs.len(), 2);
}

#[test]
fn ctrl_l_and_f4_edit_the_address_a_path_goes_there_and_question_mark_searches() {
    let mut t = T::new("folder");
    assert!(t.ctrl(L));
    assert!(t.fm.addr_edit && t.focus == Some(ID_ADDR));
    assert_eq!(t.fm.addr.text, r"C:\");
    // the keys now belong to the box: Backspace edits it, it does not go up
    t.fm.addr.set_text(r"C:\Projects\atlas");
    assert!(t.press(VK_RETURN));
    assert_eq!(t.dir(), r"C:\Projects\atlas");
    assert!(!t.fm.addr_edit);
    // F4 does the same
    assert!(t.press(VK_F4));
    assert!(t.fm.addr_edit);
    // a path that is not there: the box stays and shakes
    t.fm.addr.set_text(r"C:\no\such\folder");
    t.press(VK_RETURN);
    assert!(t.fm.addr_edit && t.fm.addr_bad);
    assert_eq!(t.dir(), r"C:\Projects\atlas");
    // Esc gives the old path back
    t.press(VK_ESCAPE);
    assert!(!t.fm.addr_edit);
    assert_eq!(t.fm.addr.text, r"C:\Projects\atlas");
    // "? terms" is a search
    t.press(VK_F4);
    t.fm.addr.set_text("? readme");
    t.press(VK_RETURN);
    assert_eq!(t.fm.query.as_deref(), Some("readme"));
    assert!(t.calls().contains(&"search readme".to_string()));
}

#[test]
fn a_share_typed_in_the_address_box_that_is_not_open_asks_for_the_login_on_a_worker_and_opens_when_it_is_there() {
    let mut t = T::new("folder");
    t.ctrl(L);
    t.fm.addr.set_text(r"\\nas\media\films");
    t.press(VK_RETURN);
    // nothing is waited for here: the window asked the machine, and the box neither opened nor shook yet
    assert!(t.calls().contains(&r#"NetConnect("\\\\nas\\media\\films")"#.to_string()), "{:?}", t.calls());
    assert!(t.fm.addr_edit && !t.fm.addr_bad);
    // the login failed or was cancelled
    t.fm.net_done(PathBuf::from(r"\\nas\media\films"), false, &mut Cx::default());
    assert!(t.fm.addr_edit && t.fm.addr_bad);
    // it worked: the folder opens (a folder of the fake machine stands for the share)
    t.fm.net_done(PathBuf::from(r"C:\Projects\atlas"), true, &mut Cx::default());
    assert_eq!(t.dir(), r"C:\Projects\atlas");
    assert!(!t.fm.addr_edit);
    // a path that is no share is not sent to the login
    t.ctrl(L);
    t.fm.addr.set_text(r"C:\no\such\folder");
    t.press(VK_RETURN);
    assert!(t.fm.addr_bad && !t.calls().iter().any(|c| c.starts_with("NetConnect")));
}

#[test]
fn a_bare_server_connects_on_a_worker_lists_its_shares_and_goes_up_to_it_from_a_share() {
    let mut t = T::new("folder");
    let share = |n: &str| Row { name: n.into(), dir: true, size: 0, time: 0, icon: -1, hdr: false };
    t.fake.fs.lock().unwrap().insert(PathBuf::from(r"\\nas"), vec![share("media"), share("backup")]);
    t.fake.fs.lock().unwrap().insert(PathBuf::from(r"\\nas\media"), vec![share("films")]);
    // typed in the address box: the login and the share list come from a worker, even where the machine knows the server
    t.ctrl(L);
    t.fm.addr.set_text(r"\\nas");
    t.press(VK_RETURN);
    assert!(t.calls().contains(&r#"NetConnect("\\\\nas")"#.to_string()), "{:?}", t.calls());
    t.fm.net_done(PathBuf::from(r"\\nas"), true, &mut Cx::default());
    assert_eq!(t.dir(), r"\\nas");
    assert_eq!(t.fm.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["backup", "media"]);
    // the shares are no walk of the network: no sizes are asked for, and the address has the server as one step
    assert!(t.fake.take_calls().iter().all(|c| !c.starts_with("Sizes {")));
    assert_eq!(t.fm.crumb_list().iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Этот компьютер", r"\\nas"]);
    // into a share: the server is a step above it, and up from the server is This PC
    t.fm.go(PathBuf::from(r"\\nas\media"), &mut Cx::default());
    assert_eq!(t.fm.crumb_list().iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Этот компьютер", r"\\nas", r"\\nas\media"]);
    t.fm.up(&mut Cx::default());
    assert_eq!(t.dir(), r"\\nas");
    t.fm.up(&mut Cx::default());
    assert!(t.fm.at_pc());
}

#[test]
fn backspace_in_the_address_box_edits_it_and_does_not_go_up() {
    let mut t = T::new("folder");
    t.press(VK_RETURN); // Projects
    t.ctrl(L);
    t.press(VK_BACK);
    assert_eq!(t.dir(), r"C:\Projects");
}

#[test]
fn ctrl_f_focuses_the_search_box_enter_searches_and_escape_clears() {
    let mut t = T::new("folder");
    assert!(t.ctrl(F));
    assert_eq!(t.focus, Some(ID_SEARCH));
    t.text("read");
    assert_eq!(t.fm.srch.text, "read");
    assert!(t.press(VK_RETURN));
    assert_eq!(t.fm.query.as_deref(), Some("read"));
    assert_eq!(t.fm.rows.len(), 2);
    // a hit's name is its whole path, shown as the file name
    assert_eq!(t.fm.shown_name(0), "README.md");
    assert!(t.fm.rows[0].name.starts_with(r"C:\Projects\"));
    // Enter on a hit opens the file by its path
    t.fm.list.click(0, false, false);
    t.press(VK_RETURN);
    assert!(t.calls().iter().any(|c| c.starts_with(r#"Open("C:\\Projects\\"#)));
    // Esc (the keys are the list's again) goes back to the folder
    t.press(VK_ESCAPE);
    assert!(t.fm.query.is_none());
    assert_eq!(t.fm.rows.len(), 10);
    assert!(t.fm.srch.text.is_empty());
}

#[test]
fn alt_enter_asks_for_properties_of_the_row_or_the_folder() {
    let mut t = T::new("folder");
    t.select("Projects");
    assert!(t.alt(VK_RETURN));
    t.fm.list.sel.clear();
    t.fm.list.cursor = None;
    t.alt(VK_RETURN);
    assert_eq!(t.calls(), [r#"Props("C:\\Projects")"#, r#"Props("C:\\")"#]);
}

#[test]
fn f5_reloads_and_keeps_the_selection_ctrl_h_flips_hidden_files() {
    let mut t = T::new("folder");
    t.select("Windows");
    let era = t.fm.era;
    assert!(t.press(VK_F5));
    assert!(t.fm.era > era, "the folder was listed again");
    assert_eq!(t.one().as_deref(), Some("Windows"));
    assert!(!t.fm.hidden);
    t.ctrl(H);
    assert!(t.fm.hidden);
    t.ctrl(H);
    assert!(!t.fm.hidden);
}

#[test]
fn ctrl_m_switches_between_the_table_and_the_tiles() {
    let mut t = T::new("folder");
    assert_eq!(t.fm.view, View::List);
    t.ctrl(M);
    assert_eq!(t.fm.view, View::Icons);
    t.ctrl(M);
    assert_eq!(t.fm.view, View::List);
}

#[test]
fn the_arrows_home_end_and_shift_move_and_extend_the_selection_ctrl_a_takes_all() {
    let mut t = T::new("folder");
    t.select("PerfLogs");
    t.press(VK_DOWN);
    assert_eq!(t.one().as_deref(), Some("Program Files"));
    t.key(VK_DOWN, false, true, false);
    t.key(VK_DOWN, false, true, false);
    assert_eq!(t.fm.list.sel.len(), 3, "Shift extends from where it started");
    t.press(VK_UP);
    assert_eq!(t.fm.list.sel.len(), 1);
    t.press(VK_END);
    assert_eq!(t.fm.list.cursor, Some(9));
    t.press(VK_HOME);
    assert_eq!(t.fm.list.cursor, Some(0));
    t.ctrl(A);
    assert_eq!(t.fm.list.sel.len(), 10);
    t.press(VK_ESCAPE);
    assert!(t.fm.list.sel.is_empty(), "Esc lets go of the selection");
}

#[test]
fn typing_a_name_jumps_to_it_and_space_is_a_quick_look_at_a_file() {
    let mut t = T::new("folder");
    t.fm.list.sel.clear();
    t.fm.list.cursor = None;
    t.text("w");
    assert_eq!(t.one().as_deref(), Some("Windows"));
    t.text("i");
    t.text("n");
    assert_eq!(t.one().as_deref(), Some("Windows"));
    // a file: Space opens it (and the space character that follows is not a letter to jump to)
    t.select("install.log");
    assert!(t.press(VK_SPACE));
    t.text(" ");
    assert_eq!(t.calls(), [r#"Open("C:\\install.log")"#]);
    assert_eq!(t.one().as_deref(), Some("install.log"));
    // a folder or nothing: Space shows or hides the preview
    t.select("Windows");
    let pv = t.fm.pv;
    t.press(VK_SPACE);
    assert_ne!(t.fm.pv, pv);
}

#[test]
fn a_click_on_a_header_sorts_the_same_column_again_turns_it_over() {
    let mut t = T::new("folder");
    assert_eq!(t.fm.sort, (0, true));
    t.click(ID_COLS + 3, Button::Left); // Size
    assert_eq!(t.fm.sort, (3, true), "ascending first, as before");
    // folders stay first, the files by size
    let files: Vec<_> = t.fm.rows.iter().filter(|r| !r.dir).map(|r| r.name.clone()).collect();
    assert_eq!(files, ["config.toml", "install.log", "appverifUI.dll"]);
    t.click(ID_COLS + 3, Button::Left);
    assert_eq!(t.fm.sort, (3, false));
    let files: Vec<_> = t.fm.rows.iter().filter(|r| !r.dir).map(|r| r.name.clone()).collect();
    assert_eq!(files, ["appverifUI.dll", "install.log", "config.toml"]);
    // the selection stays on its row when the rows move
    t.select("config.toml");
    t.click(ID_COLS + 1, Button::Left);
    assert_eq!(t.one().as_deref(), Some("config.toml"));
    assert_eq!(t.fm.sort.0, 1);
}

#[test]
fn group_by_date_makes_headings_that_are_no_rows() {
    let mut t = T::new("grouped");
    assert!(t.fm.group);
    assert_eq!(t.fm.rows.len(), 10, "the headings are not rows");
    assert_eq!(t.fm.heads.len(), 7);
    assert_eq!(t.fm.heads.iter().map(|h| h.count).sum::<usize>(), 10);
    assert_eq!(t.fm.heads[0].before, 0);
    // the keys and the selection know only rows
    t.press(VK_HOME);
    t.press(VK_DOWN);
    assert_eq!(t.fm.list.cursor, Some(1));
    // the icons view has the same headings (#790), and its keys go by lines that never mix two groups
    t.ctrl(M);
    assert_eq!((t.fm.view, t.fm.rows.len(), t.fm.heads.len()), (View::Icons, 10, 7));
    t.fm.list.cols = 4;
    t.fm.geo.lines_per_page = 3;
    t.press(VK_HOME);
    t.press(VK_DOWN);
    let (heads, lines) = (t.fm.headings(), winrust_ui::widgets::list::grid_lines(10, 4, &t.fm.headings()));
    assert!(lines.len() >= heads.len(), "every group has a line of its own: {lines:?}");
    let cursor = t.fm.list.cursor.unwrap();
    assert_eq!(cursor, lines[1].first, "down from the first tile is the first tile of the next line");
    assert!(lines.iter().all(|l| heads.iter().all(|h| h.before <= l.first || h.before >= l.end)), "no line has a heading inside it: {lines:?}");
}

#[test]
fn the_status_line_counts_folders_files_and_what_is_picked() {
    let mut t = T::new("folder");
    assert_eq!(t.fm.status(), format!("{}, {}  \u{00B7}  выбрано: 1", text::folders(7), text::files(3)));
    t.fm.list.sel.clear();
    assert_eq!(t.fm.status(), format!("{}, {}", text::folders(7), text::files(3)));
    t.select("config.toml");
    assert!(t.fm.status().ends_with("(3 KB)"));
    assert_eq!(text::folders(1), "1 папка");
    assert_eq!(text::folders(2), "2 папки");
    assert_eq!(text::folders(5), "5 папок");
    assert_eq!(text::folders(11), "11 папок");
    assert_eq!(text::folders(21), "21 папка");
    assert_eq!(text::files(22), "22 файла");
    let pc = T::new("this-pc");
    assert_eq!(pc.fm.status(), text::drives(4));
}

#[test]
fn a_right_click_on_a_row_without_the_bar_shows_the_windows_own_menu_and_its_rows_ask_the_machine() {
    let mut t = T::new("folder");
    t.fm.list.sel.clear();
    let i = t.row("config.toml");
    t.click(row_id(ID_LIST, i), Button::Right);
    assert_eq!(t.fm.sel_names(), ["config.toml"], "a right click picks the row it is on");
    let (tag, items) = t.menu.take().expect("a menu");
    assert_eq!(tag, TAG_ITEM);
    let has = |c: usize| items.iter().any(|m| m.value == Some(c));
    assert!(has(I_OPEN) && has(I_CUT) && has(I_COPY) && has(I_RENAME) && has(I_ZIP) && has(I_DELETE) && has(I_PROPS) && has(I_COPY_PATH));
    assert!(!has(I_OPEN_TAB), "only a folder opens in a tab");
    assert!(!has(I_EXTRACT));
    // a folder
    let j = t.row("Projects");
    t.click(row_id(ID_LIST, j), Button::Right);
    let (_, items) = t.menu.take().unwrap();
    assert!(items.iter().any(|m| m.value == Some(I_OPEN_TAB)));
    t.fm.item_command(I_DELETE, &mut Cx::default());
    t.fm.item_command(I_ZIP, &mut Cx::default());
    t.fm.item_command(I_COPY_PATH, &mut Cx::default());
    let calls = t.calls();
    assert_eq!(calls[0], r#"Delete { paths: ["C:\\Projects"], dir: "C:\\" }"#);
    assert_eq!(calls[1], r#"Zip { dir: "C:\\", paths: ["C:\\Projects"] }"#);
    assert_eq!(calls[2], r#"CopyPaths(["C:\\Projects"])"#);
}

#[test]
fn a_picture_can_be_set_as_the_desktop_background_and_nothing_else_offers_it() {
    let mut t = T::new("folder");
    let k = t.fm.places.quick.iter().position(|p| p.title == "Pictures").unwrap();
    t.click(ID_PLACE + k as Id, Button::Left);
    let i = t.row("aurora.jpg");
    t.click(row_id(ID_LIST, i), Button::Right);
    let (_, items) = t.menu.take().unwrap();
    assert!(items.iter().any(|m| m.value == Some(I_WALLPAPER)));
    t.fm.item_command(I_WALLPAPER, &mut Cx::default());
    assert!(t.calls().iter().any(|c| c.starts_with("Wallpaper(") && c.ends_with(r#"aurora.jpg")"#)), "{:?}", t.calls());
    let j = t.row("Screenshots");
    t.click(row_id(ID_LIST, j), Button::Right);
    let (_, items) = t.menu.take().unwrap();
    assert!(!items.iter().any(|m| m.value == Some(I_WALLPAPER)), "a folder is no background");
}

#[test]
fn ctrl_shift_c_copies_the_picked_paths_and_ctrl_c_still_copies_the_files() {
    let mut t = T::new("folder");
    t.select("Projects");
    assert!(t.key(C, true, true, false));
    assert_eq!(t.calls().last().unwrap(), r#"CopyPaths(["C:\\Projects"])"#);
    assert!(t.ctrl(C));
    assert!(!t.calls().last().unwrap().starts_with("CopyPaths"));
}

/// The fake machine, with the bar there to draw the shell's menu.
struct Barred(Fake);

impl Backend for Barred {
    fn clock(&self) -> Clock {
        self.0.clock()
    }
    fn list(&self, d: &std::path::Path, o: &Opts) -> Option<Vec<Row>> {
        self.0.list(d, o)
    }
    fn sort(&self, r: &mut Vec<Row>, o: &Opts) {
        self.0.sort(r, o);
    }
    fn is_target(&self, p: &std::path::Path) -> bool {
        self.0.is_target(p)
    }
    fn bar(&self) -> bool {
        true
    }
    fn bin_items(&self, owner: isize, seq: u32) -> Option<Vec<BinItem>> {
        self.0.bin_items(owner, seq)
    }
    fn places(&self) -> Places {
        self.0.places()
    }
    fn search(&self, owner: isize, seq: u32, d: &std::path::Path, q: &str, s: Option<Scope>) -> Option<Found> {
        self.0.search(owner, seq, d, q, s)
    }
    fn flag(&self, f: Flag) -> bool {
        self.0.flag(f)
    }
    fn set_flag(&self, f: Flag, on: bool) {
        self.0.set_flag(f, on);
    }
    fn new_entry(&self, d: &std::path::Path, f: bool) -> Option<String> {
        self.0.new_entry(d, f)
    }
    fn new_typed(&self, d: &std::path::Path, t: &NewType) -> Result<String, String> {
        self.0.new_typed(d, t)
    }
    fn rename(&self, d: &std::path::Path, a: &str, b: &str) -> Result<(), String> {
        self.0.rename(d, a, b)
    }
    fn real_paths(&self, p: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
        self.0.real_paths(p)
    }
    fn facts(&self, p: &std::path::Path) -> Facts {
        self.0.facts(p)
    }
    fn job(&self) -> Option<JobView> {
        self.0.job()
    }
    fn busy(&self) -> bool {
        self.0.busy()
    }
    fn tool(&self, n: &str) -> bool {
        self.0.tool(n)
    }
    fn era(&self) -> u32 {
        self.0.era()
    }
    fn run(&self, o: isize, d: Do) {
        self.0.run(o, d);
    }
}

#[test]
fn a_right_click_on_a_row_asks_the_bar_when_there_is_one() {
    let barred = Arc::new(Barred(Fake::default()));
    let mut fm = Fm::new(barred.clone(), PathBuf::from(r"C:\"));
    let mut cx = Cx::default();
    fm.load(PathBuf::from(r"C:\"), true, false, &mut cx);
    fm.select_names(&["config.toml".to_string()]);
    let mut cx = Cx::default();
    fm.item_menu(None, &mut cx);
    assert!(cx.reqs.iter().all(|r| !matches!(r, Req::Menu { .. })), "the bar draws it, the window draws nothing");
    assert_eq!(quiet(barred.0.take_calls()), [r#"ItemMenu { dir: "C:\\", paths: ["C:\\config.toml"], at: None }"#]);
    // from the keyboard it opens at the picked row
    let mut cx = Cx::default();
    fm.item_menu(Some((300.0, 200.0)), &mut cx);
    assert!(quiet(barred.0.take_calls())[0].contains("at: Some((300.0, 200.0))"));
    // and the window's own menu comes when the bar did not answer
    let mut cx = Cx::default();
    fm.message(MSG_MENU_OWN, 0, 0, &mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Menu { tag: TAG_ITEM, .. })));
}

#[test]
fn the_menu_key_opens_the_folders_menu_when_nothing_is_picked() {
    let mut t = T::new("folder");
    t.fm.list.sel.clear();
    t.press(VK_APPS);
    let (tag, _) = t.menu.take().unwrap();
    assert_eq!(tag, TAG_FOLDER);
    // with a row picked it is the row's
    t.select("config.toml");
    t.press(VK_APPS);
    assert_eq!(t.menu.take().map(|m| m.0), Some(TAG_ITEM));
}

#[test]
fn the_folders_menu_changes_the_view_the_sort_and_the_grouping() {
    let mut t = T::new("folder");
    t.click(ID_MORE, Button::Left);
    let (tag, items) = t.menu.take().unwrap();
    assert_eq!(tag, TAG_FOLDER);
    assert!(items.len() >= 6);
    let mut cx = Cx::default();
    t.fm.folder_command(F_VIEW_ICONS, &mut cx);
    assert_eq!(t.fm.view, View::Icons);
    t.fm.folder_command(F_VIEW_LIST, &mut cx);
    // Explorer's four sizes are in the View menu, and the pick is kept for next time like Ctrl+wheel's
    t.fm.folder_command(F_SIZE + 3, &mut cx);
    assert_eq!(t.fm.size(), Some(3));
    assert_eq!(t.fake.settings.lock().unwrap().get("view-step").map(String::as_str), Some("3"));
    t.fm.folder_menu(Rect::new(0.0, 0.0, 0.0, 0.0), &mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Menu { items, .. } if format!("{items:?}").contains(&format!("{}", F_SIZE)))));
    t.fm.folder_command(F_VIEW_LIST, &mut cx);
    t.fm.folder_command(F_SORT + 3, &mut cx);
    t.fm.folder_command(F_DESC, &mut cx);
    assert_eq!(t.fm.sort, (3, false));
    t.fm.folder_command(F_GROUP, &mut cx);
    assert!(t.fm.group && t.fake.flag(Flag::Group), "the choice is kept for next time");
    assert!(!t.fm.heads.is_empty());
    t.fm.folder_command(F_FOLDERS_FIRST, &mut cx);
    assert!(!t.fm.folders_first && !t.fake.flag(Flag::FoldersFirst));
    t.fm.folder_command(F_NEW_TEXT, &mut cx);
    assert_eq!(t.fm.ren.as_ref().map(|r| r.name.as_str()), Some("New text document.txt"));
    assert_eq!(t.fm.ren.as_ref().map(|r| (r.field.anchor, r.field.caret)), Some((0, "New text document".len())));
    t.fm.folder_command(F_PASTE, &mut cx);
    t.fm.folder_command(F_TERMINAL, &mut cx);
    let calls = t.calls();
    assert!(calls.contains(&r#"Paste("C:\\")"#.to_string()) && calls.contains(&r#"Terminal("C:\\")"#.to_string()));
}

#[test]
fn paste_is_greyed_out_when_the_clipboard_has_nothing_to_paste() {
    let mut t = T::new("folder");
    let paste_off = |t: &mut T| {
        t.click(ID_MORE, Button::Left);
        let (_, items) = t.menu.take().unwrap();
        items.iter().find(|m| m.value == Some(F_PASTE)).expect("a Paste row").disabled
    };
    assert!(!paste_off(&mut t), "files on the clipboard");
    t.fake.clip_empty.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(paste_off(&mut t), "nothing to paste");
}

#[test]
fn a_drop_on_a_crumb_a_place_or_a_folder_row_moves_on_a_drive_and_copies_across() {
    let mut t = T::new("folder");
    // the frame's layout, by hand: where things are
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    t.fm.geo.crumbs = vec![(ID_CRUMB, Rect::new(180.0, 60.0, 60.0, 26.0), PathBuf::from(r"D:\"))];
    t.fm.geo.places = vec![(Rect::new(8.0, 200.0, 200.0, 32.0), PathBuf::from(r"C:\Users\Alex\Documents"))];
    let windows = t.row("Windows");
    t.fm.geo.rows = vec![(Rect::new(224.0, 400.0, 680.0, 36.0), windows)];
    let from = vec![r"C:\Temp\winhelper.exe".to_string()];
    let mut cx = Cx::default();
    // over empty space of the folder it came from: not a drop
    assert!(!t.fm.drag_over(&[r"C:\~x.txt".to_string()], 500.0, 300.0));
    // over a place on the same drive: Move
    assert!(t.fm.drag_over(&from, 20.0, 210.0));
    assert_eq!(t.fm.drag_effect(&from, false, false), DropFx::Move);
    assert_eq!(t.fm.drag_effect(&from, true, false), DropFx::Copy, "Ctrl copies");
    t.fm.drag_effect(&from, false, false);
    t.fm.drop(from.clone(), 20.0, 210.0, &mut cx);
    // over a crumb that is another drive: Copy
    assert!(t.fm.drag_over(&from, 200.0, 70.0));
    assert_eq!(t.fm.drag_effect(&from, false, false), DropFx::Copy);
    t.fm.drop(from.clone(), 200.0, 70.0, &mut cx);
    // over a folder row
    assert!(t.fm.drag_over(&from, 400.0, 410.0));
    assert!(matches!(t.fm.drop_hl, Some(DropAt::Row(..))));
    t.fm.drag_effect(&from, false, false);
    t.fm.drop(from.clone(), 400.0, 410.0, &mut cx);
    // a folder does not go into itself
    assert!(!t.fm.drag_over(&[r"C:\Windows".to_string()], 400.0, 410.0));
    let calls = t.calls();
    assert_eq!(calls[0], r#"DropOn { paths: ["C:\\Temp\\winhelper.exe"], to: "C:\\Users\\Alex\\Documents", copy: false }"#);
    assert_eq!(calls[1], r#"DropOn { paths: ["C:\\Temp\\winhelper.exe"], to: "D:\\", copy: true }"#);
    assert_eq!(calls[2], r#"DropOn { paths: ["C:\\Temp\\winhelper.exe"], to: "C:\\Windows", copy: false }"#);
    t.fm.drag_leave(&mut cx);
    assert!(t.fm.drop_hl.is_none());
}

#[test]
fn a_drop_of_several_moves_the_others_when_the_first_lies_there_already() {
    let mut t = T::new("folder");
    t.fm.geo.places = vec![(Rect::new(8.0, 200.0, 200.0, 32.0), PathBuf::from(r"C:\Users\Alex\Documents"))];
    let mut cx = Cx::default();
    let from: Vec<String> = [r"C:\users\alex\documents\here.txt", r"D:\there.txt", r"C:\Temp\winhelper.exe"].map(String::from).to_vec();
    assert!(t.fm.drag_over(&from, 20.0, 210.0));
    assert_eq!(t.fm.drag_effect(&from, false, false), DropFx::Copy, "the first that goes is on another drive");
    t.fm.drop(from, 20.0, 210.0, &mut cx);
    assert_eq!(t.calls(), [r#"DropOn { paths: ["D:\\there.txt", "C:\\Temp\\winhelper.exe"], to: "C:\\Users\\Alex\\Documents", copy: true }"#]);
    // nothing but what is there: no drop
    let there = vec![r"C:\Users\Alex\Documents\here.txt".to_string()];
    assert!(!t.fm.drag_over(&there, 20.0, 210.0));
    t.fm.drop(there, 20.0, 210.0, &mut cx);
    assert!(t.calls().is_empty());
}

#[test]
fn a_search_answer_that_comes_later_is_taken_only_for_the_search_still_on_screen() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut t = T::new("folder");
    t.fake.slow.store(true, Relaxed);
    let hit = |name: &str| Row { name: name.into(), dir: false, size: 1, time: 1, icon: -1, hdr: false };
    let found = |names: &[&str]| Found { rows: names.iter().map(|n| hit(n)).collect(), more: String::new(), scope: Scope::Pc };
    let mut cx = Cx::default();
    t.fm.run_search("one", &mut cx);
    let first = t.fm.search_seq;
    assert!(t.fm.searching() && t.fm.search_wait && t.fm.rows.is_empty(), "the window does not wait for it");
    t.fm.run_search("two", &mut cx);
    let second = t.fm.search_seq;
    t.fm.found(first, found(&[r"C:\old-one.txt"]), &mut cx);
    assert!(t.fm.search_wait && t.fm.rows.is_empty(), "the answer of the search before is dropped");
    t.fm.found(second, found(&[r"C:\b.txt", r"C:\a.txt"]), &mut cx);
    assert!(!t.fm.search_wait);
    assert_eq!(t.names(), [r"C:\a.txt", r"C:\b.txt"], "sorted like a folder");
    // F5: the same search keeps what is shown and picked until the new answer is there
    t.select(r"C:\b.txt");
    t.fm.reload(&mut cx);
    assert_eq!((t.fm.rows.len(), t.one().as_deref()), (2, Some(r"C:\b.txt")));
    t.fm.found(t.fm.search_seq, found(&[r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"]), &mut cx);
    assert_eq!((t.fm.rows.len(), t.one().as_deref()), (3, Some(r"C:\b.txt")));
    // left for a folder before the answer: the walk is told to stop and the answer changes nothing
    t.fm.run_search("three", &mut cx);
    let third = t.fm.search_seq;
    t.calls();
    t.fm.go(PathBuf::from(r"C:\Windows"), &mut cx);
    assert!(t.calls().contains(&"SearchStop".to_string()));
    let shown = t.names();
    t.fm.found(third, found(&[r"C:\late.txt"]), &mut cx);
    assert_eq!(t.names(), shown);
    assert!(!t.fm.searching());
}

#[test]
fn the_bin_is_on_screen_at_once_and_filled_when_it_has_been_read() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut t = T::new("folder");
    t.fake.slow.store(true, Relaxed);
    let mut cx = Cx::default();
    t.fm.go(bin_dir(), &mut cx);
    assert!(t.fm.at_bin() && t.fm.bin_wait && t.fm.rows.is_empty());
    let all = t.fake.bin.lock().unwrap().clone();
    let seq = t.fm.bin_seq;
    t.fm.bin_loaded(seq.wrapping_sub(1), all.clone(), &mut cx);
    assert!(t.fm.rows.is_empty(), "an older reading is dropped");
    t.fm.bin_loaded(seq, all.clone(), &mut cx);
    assert!(!t.fm.bin_wait);
    assert_eq!(t.fm.rows.len(), all.len());
    // read again after one is gone: the list stays meanwhile, then the one that took its place is picked
    let second = t.fm.row_path(1).to_string_lossy().into_owned();
    t.fm.select_names(std::slice::from_ref(&second));
    t.fm.reload(&mut cx);
    assert_eq!((t.fm.rows.len(), t.fm.one()), (all.len(), Some(1)));
    let left: Vec<BinItem> = all.iter().filter(|i| i.info.to_string_lossy() != second).cloned().collect();
    t.fm.bin_loaded(t.fm.bin_seq, left, &mut cx);
    assert_eq!((t.fm.rows.len(), t.fm.one()), (all.len() - 1, Some(1)));
    // left before the answer: nothing of the bin comes into the folder
    t.fm.reload(&mut cx);
    let seq = t.fm.bin_seq;
    t.fm.go(PathBuf::from(r"C:\Windows"), &mut cx);
    let shown = t.names();
    t.fm.bin_loaded(seq, all, &mut cx);
    assert_eq!(t.names(), shown);
    assert!(!t.fm.bin_wait && t.fm.bin.is_empty());
}

#[test]
fn a_tab_is_come_back_to_where_it_was_left() {
    let mut t = T::new("many");
    let mut cx = Cx::default();
    let (first, cursor) = (t.fm.row_path(40), 40);
    let name = first.file_name().unwrap().to_string_lossy().into_owned();
    t.fm.list.click(cursor, false, false);
    t.fm.list.scroll.set_extent(400_000.0, 600.0);
    t.fm.list.scroll.scroll_to(1234.0, 0);
    t.fm.tab_new(&mut cx);
    t.fm.go(PathBuf::from(r"C:\Windows"), &mut cx);
    assert_eq!(t.fm.list.scroll.target(), 0.0);
    t.fm.tab_select(0, &mut cx);
    assert_eq!((t.fm.list.scroll.target(), t.one()), (1234.0, Some(name.clone())));
    assert_eq!(t.fm.list.shown, t.fm.list.cursor, "the pick does not pull the list to itself");
    // the other tab keeps its own, and closing a tab before it does not shift what it remembers
    t.fm.tab_select(2, &mut cx);
    assert_eq!(t.dir(), r"C:\Windows");
    t.fm.tab_close(0, &mut cx);
    assert_eq!(t.fm.tabs.len(), 2);
    assert_eq!((t.dir().as_str(), t.fm.list.scroll.target()), (r"C:\Windows", 0.0));
}

#[test]
fn files_dropped_on_a_program_start_it_and_a_document_takes_no_drop() {
    let mut t = T::new("folder");
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    let dll = t.row("appverifUI.dll");
    t.fm.rows[dll].name = "tool.EXE".into();
    let (exe, doc) = (t.row("tool.EXE"), t.row("install.log"));
    t.fm.geo.rows = vec![(Rect::new(224.0, 400.0, 680.0, 36.0), exe), (Rect::new(224.0, 440.0, 680.0, 36.0), doc)];
    let from = vec![r"C:\a b\one.txt".to_string(), r"C:\config.toml".to_string()];
    let mut cx = Cx::default();
    assert!(t.fm.drag_over(&from, 400.0, 410.0));
    assert!(matches!(t.fm.drop_hl, Some(DropAt::Program(i, _)) if i == exe));
    for (ctrl, shift) in [(false, false), (false, true)] {
        assert_eq!(t.fm.drag_effect(&from, ctrl, shift), DropFx::Copy, "nothing is moved by starting a program");
    }
    t.fm.drop(from.clone(), 400.0, 410.0, &mut cx);
    assert_eq!(t.calls(), [r#"OpenFiles { exe: "C:\\tool.EXE", files: ["C:\\a b\\one.txt", "C:\\config.toml"] }"#]);
    assert!(!t.fm.drag_over(&[r"C:\tool.EXE".to_string()], 400.0, 410.0), "not on itself");
    // a document is no program: its row is just the folder under the pointer, where these lie already
    assert!(!t.fm.drag_over(&[r"C:\config.toml".to_string()], 400.0, 450.0));
    assert_eq!(t.fm.drag_effect(&from, false, true), DropFx::Move, "and the keys rule again");
}

#[test]
fn a_mail_attachment_is_dropped_into_a_folder_as_a_copy() {
    let mut t = T::new("folder");
    assert!(t.fm.takes_virtual());
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    t.fm.geo.places = vec![(Rect::new(8.0, 200.0, 200.0, 32.0), PathBuf::from(r"C:\Users\Alex\Documents")), (Rect::new(8.0, 240.0, 200.0, 32.0), bin_dir())];
    let drag = vec![winrust_ui::dnd::VIRTUAL_DRAG.to_string()];
    assert!(t.fm.drag_over(&drag, 20.0, 210.0));
    assert_eq!(t.fm.drag_effect(&drag, false, true), DropFx::Copy, "the mail keeps its attachment, whatever Shift says");
    assert_eq!(t.fm.virtual_target(20.0, 210.0), Some(PathBuf::from(r"C:\Users\Alex\Documents")));
    assert!(t.fm.drag_over(&drag, 500.0, 300.0), "the folder shown takes them");
    assert_eq!(t.fm.virtual_target(500.0, 300.0), Some(PathBuf::from(r"C:\")));
    assert!(!t.fm.drag_over(&drag, 20.0, 250.0), "nothing into the bin");
    assert_eq!(t.fm.virtual_target(20.0, 250.0), None);
}

#[test]
fn a_shortcut_is_shown_and_renamed_without_its_lnk() {
    assert_eq!(display_name("WinRust.LNK", false), "WinRust");
    assert_eq!(display_name("folder.lnk", true), "folder.lnk");
    assert_eq!(display_name(".lnk", false), ".lnk");
    assert_eq!(display_name("ярлык.lnk", false), "ярлык");
    let mut t = T::new("shortcuts");
    let i = t.row("WinRust.lnk");
    assert_eq!(t.fm.shown_name(i), "WinRust");
    assert!(t.press(VK_F2));
    let ren = t.fm.ren.as_ref().unwrap();
    assert_eq!((ren.field.text.as_str(), ren.field.caret), ("WinRust", 7));
    t.press(VK_RETURN);
    assert!(t.calls().is_empty(), "the same name: nothing is renamed");
    t.press(VK_F2);
    t.fm.ren.as_mut().unwrap().field.set_text("Start v1.2");
    t.press(VK_RETURN);
    assert_eq!(t.calls()[0], "rename WinRust.lnk -> Start v1.2.lnk");
}

#[test]
fn a_backtick_opens_a_terminal_in_the_folder_shown_and_is_typed_into_a_box_as_usual() {
    let mut t = T::new("folder");
    t.text("`");
    assert_eq!(t.calls(), [r#"Terminal("C:\\")"#]);
    t.focus = Some(ID_SEARCH);
    t.text("`");
    assert_eq!(t.fm.srch.text, "`");
    t.focus = None;
    t.repeat = true;
    t.text("`");
    t.repeat = false;
    t.fm.go(pc_dir(), &mut Cx::default());
    t.calls();
    t.text("`");
    assert!(t.calls().is_empty(), "held down, or on This PC: nothing");
}

#[test]
fn a_command_in_the_address_box_runs_in_the_folder_shown() {
    let mut t = T::new("folder");
    let mut cx = Cx::default();
    t.fm.addr_begin(&mut cx);
    t.fm.addr.set_text("code .");
    t.fm.addr_enter(&mut cx);
    assert_eq!(t.calls(), [r#"Command { exe: "C:\\Windows\\System32\\code.exe", args: ".", dir: "C:\\" }"#]);
    assert!(!t.fm.addr_edit, "the box closes");
    assert_eq!(t.dir(), r"C:\");
    t.fm.addr_begin(&mut cx);
    t.fm.addr.set_text("nothing-like-this");
    t.fm.addr_enter(&mut cx);
    assert!(t.calls().is_empty() && t.fm.addr_bad);
    t.fm.addr_cancel(&mut cx);
    t.fm.go(pc_dir(), &mut cx);
    t.calls();
    t.fm.addr_begin(&mut cx);
    t.fm.addr.set_text("cmd");
    t.fm.addr_enter(&mut cx);
    assert!(t.calls().is_empty(), "This PC is no folder to run it in");
}

#[test]
fn properties_of_several_items_is_one_window_for_all_of_them() {
    let mut t = T::new("folder");
    t.fm.select_names(&["config.toml".to_string(), "Projects".to_string()]);
    t.calls();
    assert!(t.alt(VK_RETURN));
    assert_eq!(t.calls(), [r#"PropsOf(["C:\\Projects", "C:\\config.toml"])"#]);
    t.select("Projects");
    t.alt(VK_RETURN);
    assert_eq!(t.calls(), [r#"Props("C:\\Projects")"#]);
}

#[test]
fn a_drag_with_alt_makes_shortcuts_and_the_folder_menu_pastes_one() {
    let mut t = T::new("folder");
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    t.fm.drag_keys(false, false, true); // what the host says before every drag_over
    let from = vec![r"C:\config.toml".to_string()];
    let mut cx = Cx::default();
    assert!(t.fm.drag_over(&from, 500.0, 300.0), "into its own folder too: a shortcut beside it");
    assert_eq!(t.fm.drag_effect(&from, false, false), DropFx::Link);
    t.fm.drop(from.clone(), 500.0, 300.0, &mut cx);
    assert_eq!(t.calls(), [r#"Shortcuts { dir: "C:\\", of: ["C:\\config.toml"] }"#]);
    // Alt let go (also while another window was in front): the next move of the drag says so, and it is no link any more
    t.fm.drag_keys(false, false, false);
    assert!(!t.fm.drag_over(&from, 500.0, 300.0));
    t.fm.drag_keys(true, true, false);
    assert!(t.fm.drag_over(&from, 500.0, 300.0), "Ctrl and Shift together, as Alt");
    assert_eq!(t.fm.drag_effect(&from, true, true), DropFx::Link);
    t.fm.drag_keys(false, false, false);
    // the menu: greyed with no files on the clipboard
    let link = |t: &T| t.menu.as_ref().unwrap().1.iter().find(|m| format!("{m:?}").contains(&format!("{}", F_PASTE_LINK))).map(|m| format!("{m:?}"));
    t.fm.folder_menu(Rect::new(0.0, 0.0, 0.0, 0.0), &mut cx);
    t.settle(std::mem::take(&mut cx));
    let greyed = link(&t).unwrap();
    *t.fake.clip.lock().unwrap() = Some((vec![PathBuf::from(r"C:\Temp\a")], false));
    t.fm.clip_refresh();
    t.fm.folder_menu(Rect::new(0.0, 0.0, 0.0, 0.0), &mut cx);
    t.settle(std::mem::take(&mut cx));
    assert_ne!(link(&t).unwrap(), greyed);
    t.fm.folder_command(F_PASTE_LINK, &mut cx);
    assert_eq!(t.calls(), [r#"Shortcuts { dir: "C:\\", of: [] }"#]);
}

#[test]
fn a_chip_over_the_results_says_where_to_look_and_is_remembered() {
    let mut t = T::new("folder");
    let mut cx = Cx::default();
    t.fm.go(PathBuf::from(r"C:\Projects"), &mut cx);
    t.calls();
    t.fm.run_search("notes", &mut cx);
    assert_eq!((t.calls(), t.fm.looked), (vec!["search notes".to_string()], Some(Scope::Folder)));
    assert_eq!(t.fm.scopes().iter().map(|s| s.0).collect::<Vec<_>>(), [Scope::Folder, Scope::Drive, Scope::Pc]);
    let here = t.fm.rows.len();
    t.click(ID_SCOPE + 2, Button::Left);
    assert_eq!((t.calls(), t.fm.looked), (vec!["search notes pc".to_string()], Some(Scope::Pc)));
    assert!(t.fm.rows.len() > here, "the other drives are looked at too");
    assert_eq!(t.fake.settings.lock().unwrap().get("search-scope").map(String::as_str), Some("pc"));
    // a window opened later starts where it was left
    let mut fm = Fm::new(t.fake.clone(), PathBuf::from(r"C:\"));
    fm.flags_from_backend();
    assert_eq!(fm.scope, Some(Scope::Pc));
}

#[test]
fn the_texts_of_a_search_say_where_it_looks() {
    let mut t = T::new("search");
    assert!(!t.fm.search_info.contains("WinRust"), "the chips say where: {}", t.fm.search_info);
    for (scope, looks, none) in [(Scope::Pc, "на всех дисках", "На этом компьютере"), (Scope::Drive, "на диске C:", "На диске C:"), (Scope::Folder, "в «WinRust»", "В «WinRust» и вложенных папках")] {
        (t.fm.scope, t.fm.looked) = (Some(scope), Some(scope));
        assert!(t.fm.looking_text().ends_with(looks) && t.fm.nowhere_text().starts_with(none), "{} / {}", t.fm.looking_text(), t.fm.nowhere_text());
    }
    t.fm.scope = None;
    assert_eq!(t.fm.looking_text(), "Ищем «read»", "not known before the services have answered");
}

#[test]
fn the_new_menu_makes_a_registered_type_and_opens_its_name() {
    let mut t = T::new("folder");
    t.fm.new_types = vec![NewType { ext: ".docx".into(), name: "Word document".into(), make: super::newtypes::Make::Empty }];
    let mut cx = Cx::default();
    t.fm.folder_menu(Rect::new(0.0, 0.0, 0.0, 0.0), &mut cx);
    t.settle(std::mem::take(&mut cx));
    assert!(format!("{:?}", t.menu.as_ref().unwrap().1).contains("Word document"));
    t.calls();
    t.fm.folder_command(F_NEW_TYPE, &mut cx);
    assert_eq!(t.calls(), ["new_typed New Word document.docx"]);
    assert_eq!(t.one().as_deref(), Some("New Word document.docx"));
    let ren = t.fm.ren.as_ref().expect("its name is open");
    assert_eq!(&ren.field.text[..ren.field.caret], "New Word document", "selected without the extension");
}

#[test]
fn a_tab_pulled_off_the_strip_leaves_for_a_window_of_its_own_and_one_let_go_here_is_taken() {
    let mut t = T::new("folder");
    t.fm.geo.tabs = vec![Rect::new(10.0, 7.0, 160.0, 32.0), Rect::new(172.0, 7.0, 160.0, 32.0)];
    t.fm.geo.size = (1100.0, 700.0);
    let id = ID_TAB + 1;
    let mut cx = Cx::default();
    t.calls();
    // a small move down is still the strip: no window
    t.fm.down(id, Button::Left, 200.0, 20.0, &mut cx);
    t.fm.drag(id, 200.0, 60.0, &mut cx);
    t.fm.release(id, &mut cx);
    assert_eq!((t.fm.tabs.len(), t.calls().len()), (2, 0));
    // far down: the tab goes, the window keeps the other
    t.fm.down(id, Button::Left, 200.0, 20.0, &mut cx);
    t.fm.drag(id, 200.0, 300.0, &mut cx);
    assert!(t.fm.tab_out);
    t.fm.release(id, &mut cx);
    assert_eq!(t.calls(), [r#"TearTab("C:\\Users\\Alex\\Downloads")"#]);
    assert_eq!((t.fm.tabs.len(), t.fm.active, t.fm.tab_out), (1, 0, false));
    // the only tab stays
    t.fm.down(ID_TAB, Button::Left, 20.0, 20.0, &mut cx);
    t.fm.drag(ID_TAB, 20.0, 500.0, &mut cx);
    t.fm.release(ID_TAB, &mut cx);
    assert_eq!(t.fm.tabs.len(), 1);
    assert!(t.calls().is_empty());
    // another window's tab, let go over this one
    t.fm.tab_take(PathBuf::from(r"C:\Windows"), &mut cx);
    assert_eq!((t.fm.tabs.len(), t.fm.active, t.dir().as_str()), (2, 1, r"C:\Windows"));
}

#[test]
fn shift_moves_across_drives_ctrl_copies_on_one_and_ctrl_wins_over_shift() {
    let mut t = T::new("folder");
    t.fm.geo.crumbs = vec![(ID_CRUMB, Rect::new(180.0, 60.0, 60.0, 26.0), PathBuf::from(r"D:\"))];
    t.fm.geo.places = vec![(Rect::new(8.0, 200.0, 200.0, 32.0), PathBuf::from(r"C:\Users\Alex\Documents"))];
    let from = vec![r"C:\Temp\winhelper.exe".to_string()];
    let mut cx = Cx::default();
    // another drive: a copy, unless Shift
    assert!(t.fm.drag_over(&from, 200.0, 70.0));
    assert_eq!(t.fm.drag_effect(&from, false, false), DropFx::Copy);
    assert_eq!(t.fm.drag_effect(&from, false, true), DropFx::Move, "Shift moves across drives");
    assert_eq!(t.fm.drag_effect(&from, true, true), DropFx::Copy, "Ctrl wins over Shift");
    t.fm.drag_effect(&from, false, true);
    t.fm.drop(from.clone(), 200.0, 70.0, &mut cx);
    // the same drive: a move, unless Ctrl
    assert!(t.fm.drag_over(&from, 20.0, 210.0));
    assert_eq!(t.fm.drag_effect(&from, false, true), DropFx::Move);
    t.fm.drag_effect(&from, true, false);
    t.fm.drop(from.clone(), 20.0, 210.0, &mut cx);
    let calls = t.calls();
    assert_eq!(calls[0], r#"DropOn { paths: ["C:\\Temp\\winhelper.exe"], to: "D:\\", copy: false }"#);
    assert_eq!(calls[1], r#"DropOn { paths: ["C:\\Temp\\winhelper.exe"], to: "C:\\Users\\Alex\\Documents", copy: true }"#);
}

#[test]
fn f3_and_alt_d_focus_the_boxes_and_f11_goes_full_screen_and_back() {
    let mut t = T::new("folder");
    assert!(t.press(VK_F3));
    assert_eq!(t.focus, Some(ID_SEARCH));
    assert!(t.alt(D));
    assert_eq!(t.focus, Some(ID_ADDR), "Alt+D works from the search box too");
    assert!(t.fm.addr_edit);
    assert!(!t.alt(0x58), "other Alt keys stay the system's");
    assert!(!t.fm.full && t.stands.is_empty());
    assert!(t.press(VK_F11) && t.fm.full);
    assert!(t.press(VK_F11) && !t.fm.full);
    assert_eq!(t.stands, [Stand::Full, Stand::Normal]);
}

#[test]
fn ctrl_insert_copies_shift_insert_pastes_and_ctrl_d_deletes_but_not_while_typing_in_a_box() {
    let mut t = T::new("folder");
    t.select("Projects");
    assert!(t.ctrl(VK_INSERT));
    assert!(t.key(VK_INSERT, false, true, false));
    assert!(t.ctrl(D));
    assert_eq!(t.calls(), [r#"Clip { paths: ["C:\\Projects"], cut: false }"#, r#"Paste("C:\\")"#, r#"Delete { paths: ["C:\\Projects"], dir: "C:\\" }"#]);
    // a box that has the focus keeps Ctrl+D: it must not delete the file picked behind it
    t.focus = Some(ID_SEARCH);
    t.ctrl(D);
    t.focus = Some(ID_REN);
    t.ctrl(D);
    assert_eq!(t.calls(), Vec::<String>::new());
}

#[test]
fn ctrl_wheel_and_ctrl_shift_numbers_change_the_size_and_it_is_kept_for_next_time() {
    use super::zoom;
    let mut t = T::new("folder");
    let wheel = |t: &mut T, dy: f32| {
        let mut cx = t.cx(false);
        t.fm.wheel(None, 0.0, dy, Mods { ctrl: true, shift: false }, &mut cx);
    };
    assert_eq!(t.fm.size(), None, "the details list is where it starts");
    wheel(&mut t, 1.0);
    assert_eq!(t.fm.size(), Some(0), "one notch up from the details: the smallest icons");
    wheel(&mut t, 2.0);
    assert_eq!(t.fm.size(), Some(2));
    wheel(&mut t, 9.0);
    assert_eq!(t.fm.size(), Some(3), "nothing is bigger than extra large");
    wheel(&mut t, -9.0);
    assert_eq!(t.fm.size(), None, "smaller than the smallest icons is the details");
    assert_eq!(t.fake.setting("view-step").as_deref(), Some("details"));
    // without Ctrl the wheel scrolls
    let mut cx = t.cx(false);
    t.fm.wheel(None, 0.0, 1.0, Mods::default(), &mut cx);
    assert_eq!(t.fm.size(), None);
    // Ctrl+Shift+1..4 are XL, L, M, S and 6 is the details
    for (vk, want) in [(0x31, Some(3)), (0x32, Some(2)), (0x33, Some(1)), (0x34, Some(0)), (0x36, None)] {
        assert!(t.key(vk, true, true, false));
        assert_eq!(t.fm.size(), want, "vk {vk:#x}");
    }
    t.key(0x31, true, true, false);
    assert_eq!(t.fake.setting("view-step").as_deref(), Some("3"));
    // a window that opens next time takes it up
    let (mut fm, _) = build("folder");
    fm.be = t.fake.clone();
    fm.flags_from_backend();
    assert_eq!((fm.view, fm.tile), (View::Icons, 3));
    // a size that is none of ours is ignored
    t.fake.set_setting("view-step", "17");
    let (mut fm, _) = build("folder");
    fm.be = t.fake.clone();
    fm.flags_from_backend();
    assert_eq!((fm.view, fm.tile), (View::List, zoom::DEFAULT));
}

#[test]
fn the_sidebar_is_dragged_between_its_limits_and_its_width_is_kept() {
    use super::draw::{SIDE_MAX, SIDE_MIN, SIDE_W, clamp_side};
    assert_eq!((clamp_side(10.0, 1200.0), clamp_side(900.0, 1200.0), clamp_side(300.0, 1200.0)), (SIDE_MIN, SIDE_MAX, 300.0));
    assert_eq!(clamp_side(480.0, 700.0), 380.0, "the content keeps 320 DIPs of a narrow window");
    assert_eq!(clamp_side(480.0, 300.0), SIDE_MIN, "and the sidebar never goes under its minimum");
    let mut t = T::new("folder");
    t.fm.geo.size = (1200.0, 800.0);
    assert_eq!(t.fm.side_w, SIDE_W);
    let mut cx = t.cx(false);
    t.fm.down(ID_SIDE_GRIP, Button::Left, 216.0, 300.0, &mut cx);
    assert!(t.fm.side_grab);
    t.fm.drag(ID_SIDE_GRIP, 300.4, 300.0, &mut cx);
    assert_eq!(t.fm.side_w, 300.0);
    t.fm.drag(ID_SIDE_GRIP, -50.0, 300.0, &mut cx);
    assert_eq!(t.fm.side_w, SIDE_MIN);
    t.fm.drag(ID_SIDE_GRIP, 330.0, 300.0, &mut cx);
    assert_eq!(t.fake.setting("nav"), None, "kept when the grip is let go, not on every step");
    t.fm.release(ID_SIDE_GRIP, &mut cx);
    assert!(!t.fm.side_grab);
    assert_eq!(t.fake.setting("nav").as_deref(), Some("330"));
    let (mut fm, _) = build("folder");
    fm.be = t.fake.clone();
    fm.flags_from_backend();
    assert_eq!(fm.side_w, 330.0);
    t.fake.set_setting("nav", "9999");
    fm.flags_from_backend();
    assert_eq!(fm.side_w, SIDE_MAX);
    t.fake.set_setting("nav", "wide");
    fm.side_w = 250.0;
    fm.flags_from_backend();
    assert_eq!(fm.side_w, 250.0, "text that is no width is ignored");
}

/// The sidebar as it was drawn: the listed places, 33 DIPs apart (`lay_out`), and the middle of the row of one.
fn lay_out(t: &mut T) {
    t.fm.geo.size = (1200.0, 800.0);
    let q = &t.fm.places.quick;
    let shown = (0..q.len() - t.fm.own_pins().0).chain(t.fm.own_pins().1);
    t.fm.geo.places = shown.enumerate().map(|(at, i)| (Rect::new(8.0, 100.0 + 33.0 * at as f32, 200.0, 32.0), q[i].path.clone())).collect();
}

fn place_named(t: &T, title: &str) -> usize {
    t.fm.places.quick.iter().position(|p| p.title == title).unwrap_or_else(|| panic!("no place {title}"))
}

fn mid_of(t: &T, title: &str) -> f32 {
    let path = &t.fm.places.quick[place_named(t, title)].path;
    t.fm.geo.places.iter().find(|(_, p)| p == path).map(|(r, _)| r.cy()).unwrap()
}

/// Takes a pin by its middle to the height `y` and lets it go there.
fn carry(t: &mut T, title: &str, y: f32) {
    lay_out(t);
    let (id, from) = (ID_PLACE + place_named(t, title) as Id, mid_of(t, title));
    let mut cx = t.cx(false);
    t.fm.down(id, Button::Left, 100.0, from, &mut cx);
    t.fm.drag(id, 100.0, y, &mut cx);
    t.fm.release(id, &mut cx);
    t.settle(cx);
    t.message(MSG_PLACES);
}

/// The titles of the two groups of the sidebar.
fn groups(t: &T) -> (Vec<&str>, Vec<&str>) {
    let (own, _) = t.fm.own_pins();
    let titles: Vec<&str> = t.fm.places.quick.iter().map(|p| p.title.as_str()).collect();
    let (a, b) = titles.split_at(titles.len() - own);
    (a.to_vec(), b.to_vec())
}

/// The list as the pins file would have it: the last part of each path.
fn pin_file(t: &T) -> Vec<String> {
    t.fake.pins.lock().unwrap().iter().map(|p| p.to_string_lossy().rsplit('\\').next().unwrap().to_string()).collect()
}

fn set_pins(t: &mut T, list: &[&str]) {
    *t.fake.pins.lock().unwrap() = list.iter().map(PathBuf::from).collect();
    t.message(MSG_PLACES);
}

const MIXED: [&str; 6] = [r"C:\Projects", r"C:\Users\Alex\Music", r"\\nas\share\Photos", r"C:\Users\Alex\Desktop", r"C:\Projects\duet", r"C:\Users\Alex\Videos"];

#[test]
fn a_pin_of_quick_access_is_dragged_into_a_gap_and_a_drag_is_no_click() {
    let mut t = T::new("folder");
    lay_out(&mut t);
    let k = place_named(&t, "duet");
    let (id, at) = (ID_PLACE + k as Id, mid_of(&t, "duet"));
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 100.0, at, &mut cx);
    t.fm.drag(id, 100.0, at - 2.0, &mut cx);
    assert_eq!(t.fm.pin_gap, None, "a pointer that has not moved far is still a click");
    let y = mid_of(&t, "atlas") - 5.0;
    t.fm.drag(id, 100.0, y, &mut cx);
    t.fm.release(id, &mut cx);
    t.fm.click(id, Button::Left, 100.0, y, &mut cx);
    assert_eq!(t.calls(), [r#"MovePin { path: "C:\\Projects\\duet", before: Some("C:\\Projects\\atlas") }"#], "moved, and it did not open");
    assert_eq!(t.dir(), r"C:\");
    t.message(MSG_PLACES);
    assert_eq!(groups(&t).1, ["Projects", "duet", "atlas"]);
    // held over the gap it is in, or off the sidebar: nothing happens
    carry(&mut t, "atlas", 790.0);
    lay_out(&mut t);
    let (id, at) = (ID_PLACE + place_named(&t, "atlas") as Id, mid_of(&t, "atlas"));
    t.fm.down(id, Button::Left, 100.0, at, &mut cx);
    t.fm.drag(id, 600.0, mid_of(&t, "Projects"), &mut cx);
    assert_eq!(t.fm.pin_gap, None);
    t.fm.release(id, &mut cx);
    assert_eq!(t.calls(), Vec::<String>::new());
    // a plain click still opens it, and a right click still has its menu after a drag
    t.click(id, Button::Left);
    assert_eq!(t.dir(), r"C:\Projects\atlas");
    t.fm.down(id, Button::Left, 100.0, at, &mut cx);
    t.fm.drag(id, 100.0, 10.0, &mut cx);
    t.fm.release(id, &mut cx);
    t.fm.down(id, Button::Right, 100.0, at, &mut cx);
    t.fm.click(id, Button::Right, 100.0, at, &mut cx);
    t.fm.release(id, &mut cx);
    t.settle(cx);
    assert!(t.menu.as_ref().is_some_and(|(tag, _)| *tag == TAG_PLACE));
    // Home is no pin: it is not held
    t.fm.down(ID_PLACE, Button::Left, 100.0, 116.0, &mut Cx::default());
    assert!(t.fm.pin_press.is_none());
    // the release went elsewhere (Win+L in the middle of the drag): the pin goes back, nothing is moved
    t.message(MSG_PLACES);
    t.calls();
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 100.0, at, &mut cx);
    t.fm.drag(id, 100.0, 10.0, &mut cx);
    assert!(t.fm.pin_gap.is_some());
    t.fm.cancel(id, &mut cx);
    assert!(t.fm.pin_press.is_none() && t.fm.pin_gap.is_none());
    assert_eq!(t.calls(), Vec::<String>::new());
}

#[test]
fn the_one_list_of_pins_is_shown_as_two_groups_each_in_its_own_order() {
    let mut t = T::new("folder");
    set_pins(&mut t, &MIXED);
    assert_eq!(groups(&t), (vec!["Home", "Music", "Desktop", "Videos"], vec!["Projects", "Photos", "duet"]));
    assert_eq!(pin_file(&t), ["Projects", "Music", "Photos", "Desktop", "duet", "Videos"], "showing it changes nothing on disk");
    // every row opens the folder it names
    for (title, dir) in [("Desktop", r"C:\Users\Alex\Desktop"), ("duet", r"C:\Projects\duet")] {
        let k = place_named(&t, title);
        t.click(ID_PLACE + k as Id, Button::Left);
        assert_eq!(t.dir(), dir);
    }
    let k = place_named(&t, "Projects");
    t.click(ID_PLACE + k as Id, Button::Middle);
    assert_eq!(t.fm.tabs.last(), Some(&PathBuf::from(r"C:\Projects")), "the middle button opens a tab");
    // no pins of the user's own: no group
    set_pins(&mut t, &[r"C:\Users\Alex\Desktop"]);
    assert_eq!(groups(&t), (vec!["Home", "Desktop"], vec![]));
    set_pins(&mut t, &[r"C:\Projects"]);
    assert_eq!(groups(&t), (vec!["Home"], vec!["Projects"]));
}

#[test]
fn a_pin_moves_within_its_group_and_the_other_group_keeps_its_order_in_the_list() {
    let others = |t: &T, own: bool| -> Vec<String> {
        let g = groups(t);
        pin_file(t).into_iter().filter(|n| if own { g.1.contains(&n.as_str()) } else { g.0.contains(&n.as_str()) }).collect()
    };
    // (the pin, over which row's middle it is let go or None for far below, the group after it)
    for (pin, over, own, want) in [
        ("duet", Some("Projects"), true, ["duet", "Projects", "Photos"]),
        ("Projects", Some("duet"), true, ["Photos", "Projects", "duet"]),
        ("Projects", None, true, ["Photos", "duet", "Projects"]),
        ("Videos", Some("Music"), false, ["Videos", "Music", "Desktop"]),
        ("Music", Some("Videos"), false, ["Desktop", "Music", "Videos"]),
        ("Music", None, false, ["Desktop", "Videos", "Music"]),
        // over the other group a pin stays in its own: at its nearer end
        ("Music", Some("duet"), false, ["Desktop", "Videos", "Music"]),
        ("duet", Some("Music"), true, ["duet", "Projects", "Photos"]),
    ] {
        let mut t = T::new("folder");
        set_pins(&mut t, &MIXED);
        lay_out(&mut t);
        let before = others(&t, !own);
        let y = over.map_or(790.0, |o| mid_of(&t, o) - 5.0);
        carry(&mut t, pin, y);
        let g = groups(&t);
        assert_eq!(if own { g.1 } else { g.0[1..].to_vec() }, want, "{pin} over {over:?}");
        assert_eq!(others(&t, !own), before, "{pin} over {over:?}: the other group");
        assert_eq!(pin_file(&t).len(), MIXED.len());
    }
    // the only one of its group has nowhere to go
    let mut t = T::new("folder");
    set_pins(&mut t, &[r"C:\Projects", r"C:\Users\Alex\Music", r"C:\Users\Alex\Desktop"]);
    t.calls();
    carry(&mut t, "Projects", 101.0);
    assert_eq!(t.calls(), Vec::<String>::new());
}

#[test]
fn the_group_of_pins_folds_to_the_folder_shown_and_the_next_window_finds_it_so() {
    let mut t = T::new("folder");
    let listed = |t: &T| t.fm.own_pins().1.iter().map(|&i| t.fm.places.quick[i].title.clone()).collect::<Vec<_>>();
    assert_eq!(listed(&t), ["Projects", "atlas", "duet"]);
    t.click(ID_PINS, Button::Right);
    assert!(!t.fm.pins_folded);
    t.click(ID_PINS, Button::Left);
    assert_eq!((listed(&t), t.fm.own_pins().0), (vec![], 3), "none is listed, all are counted");
    // the folder shown is still to be seen among the places, but there is nothing to put it in order with
    t.fm.go(PathBuf::from(r"C:\Projects\atlas"), &mut Cx::default());
    assert_eq!(listed(&t), ["atlas"]);
    t.calls();
    carry(&mut t, "atlas", 101.0);
    assert_eq!(t.calls(), Vec::<String>::new());
    // another window
    let (mut fm, _) = build("folder");
    fm.be = t.fake.clone();
    fm.flags_from_backend();
    assert!(fm.pins_folded);
    t.click(ID_PINS, Button::Left);
    assert_eq!(listed(&t), ["Projects", "atlas", "duet"]);
    fm.flags_from_backend();
    assert!(!fm.pins_folded);
}

#[test]
fn the_button_at_the_end_of_a_pin_unpins_it_only_when_it_can_be_seen() {
    let mut t = T::new("folder");
    set_pins(&mut t, &MIXED);
    let k = place_named(&t, "Photos");
    // no pointer and no focus on the row: a finger that taps its end opens the folder, as anywhere else on it
    t.click(ID_UNPIN + k as Id, Button::Middle);
    assert_eq!(pin_file(&t).len(), 6);
    let duet = place_named(&t, "duet");
    t.click(ID_UNPIN + duet as Id, Button::Left);
    assert_eq!((t.dir().as_str(), pin_file(&t).len()), (r"C:\Projects\duet", 6));
    // the pointer is on the row of the network folder
    t.fm.geo.unpin = Some(k);
    t.click(ID_UNPIN + k as Id, Button::Right);
    assert_eq!((t.menu.take().map(|m| m.0), pin_file(&t).len()), (Some(TAG_PLACE), 6), "the other buttons are the row's");
    t.click(ID_UNPIN + k as Id, Button::Left);
    assert_eq!(pin_file(&t), ["Projects", "Music", "Desktop", "duet", "Videos"]);
    assert_eq!(groups(&t).1, ["Projects", "duet"]);
    assert_eq!(t.dir(), r"C:\Projects\duet", "and it was not opened");
}

#[test]
fn a_standard_folder_is_unpinned_and_pinned_again_into_quick_access() {
    let mut t = T::new("folder");
    let docs = place_named(&t, "Documents");
    t.click(ID_PLACE + docs as Id, Button::Right);
    t.fm.command(TAG_PLACE, I_PIN, &mut Cx::default());
    assert!(!groups(&t).0.contains(&"Documents"));
    t.fm.go(PathBuf::from(r"C:\Users\Alex"), &mut Cx::default());
    t.select("Documents");
    t.fm.item_command(I_PIN, &mut Cx::default());
    assert_eq!(groups(&t).0.last(), Some(&"Documents"), "the last of its group, not among the user's own");
    assert_eq!(groups(&t).1, ["Projects", "atlas", "duet"]);
}

#[test]
fn a_pin_has_the_name_of_its_folder_a_standard_one_its_own_and_a_share_is_not_asked() {
    use super::{live::pin_title, look::{DriveKind, IconKind, Special}};
    let dirs = [Some(PathBuf::from(r"C:\Users\Alex\Desktop")), None, Some(PathBuf::from(r"D:\Docs"))];
    let of = |p: &str| pin_title(&PathBuf::from(p), &dirs);
    assert_eq!(of(r"d:\docs"), ("Документы".into(), IconKind::Folder(Some(Special::Documents))), "however its path is written");
    assert_eq!(of(r"D:\Work\Docs"), ("Docs".into(), IconKind::Folder(None)));
    assert_eq!(of(r"D:\"), (r"D:\".into(), IconKind::Folder(None)));
    assert_eq!(of(r"\\nas\share\Фото\"), ("Фото".into(), IconKind::Drive(DriveKind::Net)));
    assert_eq!(of(r"\\nas\share"), ("share".into(), IconKind::Drive(DriveKind::Net)));
}

#[test]
fn what_the_clipboard_holds_is_marked_when_it_changes_and_not_before() {
    use super::clipcue::Mark;
    let mut t = T::new("folder");
    let at = |t: &T, name: &str| t.fm.clip.mark(&t.fm.dir.join(name));
    assert_eq!(at(&t, "Projects"), Mark::None);
    *t.fake.clip.lock().unwrap() = Some((vec![PathBuf::from(r"C:\Projects"), PathBuf::from(r"c:/config.TOML")], true));
    assert_eq!(at(&t, "Projects"), Mark::None, "the window is told of a change, it does not poll");
    t.message(MSG_CLIPCUE);
    assert_eq!((at(&t, "Projects"), at(&t, "config.toml"), at(&t, "Windows")), (Mark::Cut, Mark::Cut, Mark::None));
    *t.fake.clip.lock().unwrap() = Some((vec![PathBuf::from(r"C:\Windows")], false));
    t.message(MSG_CLIPCUE);
    assert_eq!((at(&t, "Projects"), at(&t, "Windows")), (Mark::None, Mark::Copied));
    // a clipboard with no files clears it, and a paste (Ctrl+V) does not read the clipboard for the marks
    *t.fake.clip.lock().unwrap() = None;
    t.message(MSG_CLIPCUE);
    assert!(t.fm.clip.is_empty());
}

#[test]
fn up_leaves_the_folder_it_came_from_picked() {
    let mut t = T::new("folder");
    t.select("Projects");
    t.press(VK_RETURN);
    t.select("WinRust");
    t.press(VK_RETURN);
    assert_eq!(t.dir(), r"C:\Projects\WinRust");
    t.press(VK_BACK);
    assert_eq!((t.dir(), t.one()), (r"C:\Projects".to_string(), Some("WinRust".to_string())));
    t.press(VK_BACK);
    assert_eq!((t.dir(), t.one()), (r"C:\".to_string(), Some("Projects".to_string())));
    t.press(VK_BACK);
    assert!(t.fm.at_pc());
    assert_eq!(t.fm.one().map(|i| t.fm.rows[i].name.clone()), Some(r"C:\".to_string()), "the drive it left");
}

#[test]
fn files_dropped_on_a_tab_go_into_that_tabs_folder_and_a_stay_over_another_tab_shows_it_once() {
    let mut t = T::new("folder");
    t.fm.geo.tabs = vec![Rect::new(10.0, 7.0, 160.0, 32.0), Rect::new(172.0, 7.0, 160.0, 32.0)];
    let other = t.fm.tabs[1].clone();
    let from = vec![r"D:\Photos\a.jpg".to_string()];
    let mut cx = Cx::default();
    // over the other tab: it is lit, and a drop goes into its folder (another drive: a copy)
    assert!(t.fm.drag_over(&from, 200.0, 20.0));
    assert!(matches!(&t.fm.drop_hl, Some(DropAt::Tab(1, p)) if *p == other), "{:?}", t.fm.drop_hl);
    t.fm.drag_effect(&from, false, false);
    t.fm.drop(from.clone(), 200.0, 20.0, &mut cx);
    // over the shown tab: into the folder shown
    t.fm.drag_leave(&mut cx);
    assert!(t.fm.drag_over(&from, 50.0, 20.0));
    t.fm.drag_effect(&from, false, false);
    t.fm.drop(from.clone(), 50.0, 20.0, &mut cx);
    // files already in that folder, and a folder onto its own tab, are no drop
    let inside = vec![other.join("x.txt").to_string_lossy().into_owned()];
    assert!(!t.fm.drag_over(&inside, 200.0, 20.0));
    assert!(!t.fm.drag_over(&[other.to_string_lossy().into_owned()], 200.0, 20.0));
    let calls = t.calls();
    assert_eq!(calls[0], format!(r#"DropOn {{ paths: ["D:\\Photos\\a.jpg"], to: {:?}, copy: true }}"#, other.to_string_lossy()));
    assert_eq!(calls[1], r#"DropOn { paths: ["D:\\Photos\\a.jpg"], to: "C:\\", copy: true }"#);
    assert!(calls.iter().all(|c| !c.starts_with("TabHop")), "no stay long enough yet: {calls:?}");
    // This PC and the bin hold no folder to drop into
    t.fm.tabs[1] = pc_dir();
    assert!(!t.fm.drag_over(&from, 200.0, 20.0));
    t.fm.tabs[1] = bin_dir();
    assert!(!t.fm.drag_over(&from, 200.0, 20.0));
    // the stay: 700 ms over a tab that is not shown asks for it, once; leaving starts it again; the shown tab never asks
    t.fm.drag_leave(&mut cx);
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 1000), None);
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 1600), None);
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 1700), Some(1));
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 3000), None, "once for a stay");
    assert_eq!(t.fm.tab_dwell_due(500.0, 300.0, 3100), None);
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 3200), None);
    assert_eq!(t.fm.tab_dwell_due(200.0, 20.0, 3900), Some(1), "a new stay");
    assert_eq!(t.fm.tab_dwell_due(50.0, 20.0, 9000), None);
    assert_eq!(t.fm.tab_dwell_due(50.0, 20.0, 19000), None, "the shown tab is already shown");
    // the window shows the tab it was asked for
    t.fm.message(MSG_TAB_HOP, 1, 0, &mut cx);
    assert_eq!(t.fm.active, 1);
}

#[test]
fn files_from_another_folder_dropped_on_the_list_land_in_this_folder() {
    let mut t = T::new("folder");
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    let from = vec![r"D:\Photos\IMG_2031.jpg".to_string()];
    assert!(t.fm.drag_over(&from, 500.0, 300.0));
    let mut cx = Cx::default();
    t.fm.drop(from, 500.0, 300.0, &mut cx);
    assert_eq!(t.calls(), [r#"DropOn { paths: ["D:\\Photos\\IMG_2031.jpg"], to: "C:\\", copy: true }"#]);
}

#[test]
fn dragging_rows_out_starts_one_drag_after_four_pixels_and_never_a_click() {
    let mut t = T::new("folder");
    let i = t.row("config.toml");
    let id = row_id(ID_LIST, i);
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 300.0, 300.0, &mut cx);
    t.fm.drag(id, 302.0, 301.0, &mut cx);
    assert!(t.calls().is_empty(), "under four pixels it is still a click");
    t.fm.drag(id, 310.0, 301.0, &mut cx);
    t.fm.drag(id, 330.0, 305.0, &mut cx);
    assert_eq!(t.calls(), [r#"Drag(["C:\\config.toml"])"#], "one drag, not one per move");
    assert!(t.fm.dragging);
    t.fm.release(id, &mut cx);
    assert!(t.fm.dragging, "the drag runs on until the machine says it is over");
    t.fm.message(MSG_DRAG_DONE, 0, 0, &mut cx);
    assert!(!t.fm.dragging);
}

#[test]
fn a_press_on_a_picked_row_of_a_selection_waits_for_the_button() {
    let mut t = T::new("folder");
    t.fm.list.click(0, false, false);
    t.fm.list.click(1, true, false);
    let id = row_id(ID_LIST, 1);
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 300.0, 300.0, &mut cx);
    assert_eq!(t.fm.list.sel.len(), 2, "it may be the start of dragging them all");
    t.fm.click(id, Button::Left, 300.0, 300.0, &mut cx);
    assert_eq!(t.fm.list.sel.len(), 1, "a click without a drag picks the one row");
}

#[test]
fn a_job_shows_in_the_status_line_and_escape_cancels_it() {
    let mut t = T::new("folder");
    assert!(t.fm.job.is_none());
    *t.fake.job.lock().unwrap() = Some(JobView { label: "x".into(), frac: Some(0.5), ..JobView::default() });
    t.message(MSG_TICK);
    assert_eq!(t.fm.job.as_ref().and_then(|j| j.frac), Some(0.5));
    t.press(VK_ESCAPE);
    assert_eq!(t.calls(), ["JobCancel"], "Esc stops the job before it clears anything");
    t.click(ID_JOB_CANCEL, Button::Left);
    assert_eq!(t.calls(), ["JobCancel"]);
    // when it is done the window lists the folder again
    *t.fake.job.lock().unwrap() = None;
    t.message(MSG_RELOAD);
    assert!(t.fm.job.is_none());
}

#[test]
fn folder_sizes_fill_the_size_column_when_they_arrive_and_stale_ones_are_dropped() {
    let mut t = T::new("folder");
    let before = t.fm.era;
    let mut cx = Cx::default();
    let msg = |era: u32, name: &str, n: u64| Box::into_raw(Box::new((era, name.to_string(), n))) as usize;
    t.fm.message(crate::WM_DIRSIZE, msg(before, "Windows", 12345), 0, &mut cx);
    let w = t.row("Windows");
    assert_eq!(t.fm.rows[w].size, 12345);
    t.fm.message(crate::WM_DIRSIZE, msg(before.wrapping_sub(1), "Temp", 999), 0, &mut cx);
    let tmp = t.row("Temp");
    assert_eq!(t.fm.rows[tmp].size, 0, "an answer for an earlier listing is dropped");
}

#[test]
fn the_sidebar_places_the_pc_and_drives_open_their_folders() {
    let mut t = T::new("folder");
    let k = t.fm.places.quick.iter().position(|p| p.title == "Pictures").unwrap();
    t.click(ID_PLACE + k as Id, Button::Left);
    assert!(t.dir().ends_with("Pictures"));
    t.click(ID_PC, Button::Left);
    assert!(t.fm.at_pc());
    let d = t.fm.places.drives.iter().position(|d| d.root == *r"D:\").unwrap();
    t.click(ID_DRIVE + d as Id, Button::Left);
    assert_eq!(t.dir(), r"D:\");
    // a middle click opens it in a tab, a right click asks for the place's menu
    t.click(ID_PLACE + k as Id, Button::Middle);
    assert_eq!(t.fm.tabs.last().map(|p| p.to_string_lossy().ends_with("Pictures")), Some(true));
    t.click(ID_PLACE, Button::Right);
    assert_eq!(t.menu.take().map(|m| m.0), Some(TAG_PLACE));
}

#[test]
fn pinning_a_folder_from_its_menu_is_asked_of_the_machine() {
    let mut t = T::new("folder");
    t.select("Temp");
    t.fm.item_command(I_PIN, &mut Cx::default());
    assert_eq!(t.calls(), [r#"Pin("C:\\Temp")"#]);
}

#[test]
fn a_standard_folder_of_the_sidebar_can_be_unpinned_and_home_cannot() {
    let mut t = T::new("folder");
    let k = t.fm.places.quick.iter().position(|p| p.title == "Documents").unwrap();
    t.click(ID_PLACE + k as Id, Button::Right);
    assert_eq!(t.menu.take().map(|m| m.1.len()), Some(4), "Open, Open in new tab, a line, Unpin");
    t.fm.command(TAG_PLACE, I_PIN, &mut Cx::default());
    assert_eq!(t.calls(), [r#"Pin("C:\\Users\\Alex\\Documents")"#]);
    t.click(ID_PLACE, Button::Right);
    assert_eq!(t.menu.take().map(|m| m.1.len()), Some(2), "Home is no pin");
}

#[test]
fn the_toolbar_buttons_do_what_the_keys_do() {
    let mut t = T::new("folder");
    t.select("Projects");
    t.press(VK_RETURN);
    t.click(ID_BACK, Button::Left);
    assert_eq!(t.dir(), r"C:\");
    t.click(ID_FWD, Button::Left);
    assert_eq!(t.dir(), r"C:\Projects");
    t.click(ID_UP, Button::Left);
    assert_eq!(t.dir(), r"C:\");
    t.click(ID_VIEW + 1, Button::Left);
    assert_eq!(t.fm.view, View::Icons);
    t.click(ID_VIEW, Button::Left);
    assert_eq!(t.fm.view, View::List);
    let pv = t.fm.pv;
    t.click(ID_PV, Button::Left);
    assert_ne!(t.fm.pv, pv);
    t.click(ID_NEWTAB, Button::Left);
    assert_eq!(t.fm.tabs.len(), 3);
    t.click(ID_TAB, Button::Left);
    assert_eq!(t.fm.active, 0);
    t.click(ID_TAB_X + 2, Button::Left);
    assert_eq!(t.fm.tabs.len(), 2);
    // the pill's empty part edits the address
    t.click(ID_ADDR_PILL, Button::Left);
    assert!(t.fm.addr_edit);
}

#[test]
fn a_double_click_on_empty_space_goes_up_and_a_double_click_on_a_row_opens_it() {
    let mut t = T::new("folder");
    let i = t.row("Projects");
    let mut cx = Cx::default();
    t.click(row_id(ID_LIST, i), Button::Left);
    t.click(row_id(ID_LIST, i), Button::Left);
    t.fm.double(row_id(ID_LIST, i), &mut cx);
    assert_eq!(t.dir(), r"C:\Projects");
    t.fm.double(ID_LIST, &mut cx);
    assert_eq!(t.dir(), r"C:\");
}

#[test]
fn in_single_click_mode_a_click_opens_a_row_and_a_click_on_empty_space_goes_up() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut t = T::new("folder");
    t.fake.single.store(true, Relaxed);
    let i = t.row("Projects");
    // a Ctrl click only extends the selection
    let mut cx = t.cx(false);
    cx.mods = Mods { ctrl: true, shift: false };
    t.fm.down(row_id(ID_LIST, i), Button::Left, 10.0, 10.0, &mut cx);
    t.fm.click(row_id(ID_LIST, i), Button::Left, 10.0, 10.0, &mut cx);
    assert_eq!(t.dir(), r"C:\");
    t.click(row_id(ID_LIST, i), Button::Left);
    assert_eq!(t.dir(), r"C:\Projects");
    // the double click that follows opens nothing more
    let mut cx = Cx::default();
    let j = t.row(&t.names()[0].clone());
    t.fm.double(row_id(ID_LIST, j), &mut cx);
    assert_eq!(t.dir(), r"C:\Projects");
    t.click(ID_LIST, Button::Left);
    assert_eq!(t.dir(), r"C:\");
}

#[test]
fn the_empty_folder_and_the_empty_search_have_a_button_that_makes_or_clears() {
    let mut t = T::new("empty");
    assert!(t.fm.rows.is_empty());
    t.click(ID_EMPTY_BTN, Button::Left);
    assert_eq!(t.calls(), ["new_entry New folder"]);
    let mut t = T::new("nothing-found");
    assert!(t.fm.searching() && t.fm.rows.is_empty());
    t.click(ID_EMPTY_BTN, Button::Left);
    assert!(!t.fm.searching());
}

#[test]
fn this_pc_sorts_its_drives_and_has_the_drives_menu() {
    let mut t = T::new("this-pc");
    assert_eq!(t.names(), [r"C:\", r"D:\", r"E:\", r"Z:\"]);
    t.click(ID_COLS + 1, Button::Left); // free space, the least first
    assert_eq!(t.names().first().map(String::as_str), Some(r"E:\"));
    // the drives and their rows stay in step
    assert_eq!(t.fm.drives[0].root, PathBuf::from(r"E:\"));
    t.fm.list.click(0, false, false);
    t.fm.item_menu(None, &mut Cx::default());
}

#[test]
fn the_rows_of_quick_access_never_reach_the_id_of_this_pc() {
    let mut t = T::new("folder");
    let many: Vec<String> = (0..200).map(|i| format!(r"C:\Many\{i}")).chain([r"C:\Users\Alex\Music".into()]).collect();
    set_pins(&mut t, &many.iter().map(String::as_str).collect::<Vec<_>>());
    let n = t.fm.places.quick.len();
    assert_eq!((n, ID_PLACE + n as Id <= ID_PC, ID_UNPIN + n as Id <= ID_LIST), (MAX_PLACES, true, true));
    assert_eq!(groups(&t).0, ["Home", "Music"], "a standard folder is not pushed out by the user's own");
}

#[test]
fn a_watcher_reload_keeps_a_folders_size_only_while_its_time_is_the_same() {
    let mut t = T::new("images");
    let (dir, w) = (t.fm.dir.clone(), t.row("Screenshots"));
    t.fm.rows[w].size = 777; // what the size worker found
    t.fm.quiet = true;
    t.fake.take_calls();
    t.fm.load(dir.clone(), false, true, &mut Cx::default());
    assert_eq!(t.fm.rows[t.row("Screenshots")].size, 777, "nothing was written to it: the size stays");
    assert!(!t.fake.take_calls().iter().any(|c| c.starts_with("Sizes") && c.contains("Screenshots")), "and is not measured again");
    // the folder was written to since that size was measured (its time differs from the listing's): measured again, not shown stale
    let w = t.row("Screenshots");
    t.fm.rows[w].size = 777;
    t.fm.rows[w].time = t.fm.rows[w].time.wrapping_sub(10_000_000);
    t.fake.take_calls();
    t.fm.load(dir, false, true, &mut Cx::default());
    assert_ne!(t.fm.rows[t.row("Screenshots")].size, 777, "the old total is dropped");
    assert!(t.fake.take_calls().iter().any(|c| c.starts_with("Sizes") && c.contains("Screenshots")), "and measured again");
}

#[test]
fn this_pc_keeps_the_sort_of_the_header_when_it_is_read_again_and_sorts_the_type_column_by_kind() {
    let mut t = T::new("this-pc");
    t.fm.set_sort(1, false, &mut Cx::default()); // free space, the most first
    assert_eq!(t.names(), [r"D:\", r"C:\", r"Z:\", r"E:\"]);
    let d = t.fm.dir.clone();
    t.fm.load(d, false, true, &mut Cx::default()); // the window reads This PC again (F5, a USB stick arrives)
    assert_eq!(t.names(), [r"D:\", r"C:\", r"Z:\", r"E:\"], "the arrow in the header still describes the order");
    assert!(t.fm.drives.iter().map(|d| d.root.clone()).eq(t.fm.rows.iter().map(|r| PathBuf::from(&r.name))), "drives and rows in step");
    // the Type column shows the kind, so it sorts by it: SSD, HDD, USB, network
    t.fm.set_sort(2, true, &mut Cx::default());
    assert_eq!(t.names(), [r"C:\", r"D:\", r"E:\", r"Z:\"]);
    t.fm.set_sort(2, false, &mut Cx::default());
    assert_eq!(t.names(), [r"Z:\", r"E:\", r"D:\", r"C:\"]);
}

#[test]
fn the_first_listing_of_a_window_does_not_slide_but_the_next_ones_do() {
    let mut t = T::new("folder");
    assert!(!t.fm.nav_fresh && t.fm.nav_at == 0);
    t.fm.hwnd = 1; // the window exists now
    let mut cx = Cx::default();
    t.fm.load(PathBuf::from(r"C:\Windows"), true, false, &mut cx);
    assert!(t.fm.nav_fresh);
}

#[test]
fn eject_is_asked_of_the_machine_and_the_user_is_told_what_happens() {
    let mut t = T::new("folder");
    let k = t.fm.places.drives.iter().position(|d| d.removable).unwrap();
    t.click(ID_EJECT + k as Id, Button::Left);
    assert_eq!(t.calls(), [r#"Eject("E:\\")"#]);
    assert_eq!(t.toasts.len(), 1);
}

#[test]
fn a_folder_that_cannot_be_read_leaves_the_window_as_it_was() {
    let mut t = T::new("folder");
    let mut cx = Cx::default();
    t.fm.go(PathBuf::from(r"C:\no\such"), &mut cx);
    assert_eq!(t.dir(), r"C:\");
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Toast { .. })));
}

#[test]
fn a_new_tab_opens_on_the_same_folder_and_the_old_one_keeps_its_pick() {
    let mut t = T::new("folder");
    t.select("Windows");
    t.ctrl(T_);
    assert_eq!(t.fm.tabs[2], PathBuf::from(r"C:\"));
    t.fm.tab_select(0, &mut Cx::default());
    assert_eq!(t.one().as_deref(), Some("Windows"));
}

/// Scrolls the list of `t` to `y` at once, as a user's wheel and a few frames would leave it.
fn scrolled_to(t: &mut T, y: f32) {
    t.fm.list.scroll.set_extent(10_000.0 * 37.0, 600.0);
    t.fm.list.scroll.scroll_to(y, 0);
    t.fm.list.scroll.settle();
}

fn many(t: &T) -> usize {
    t.fm.rows.len()
}

#[test]
fn a_refresh_of_the_same_folder_keeps_the_scroll_and_a_deleted_row_hands_the_pick_to_its_neighbour() {
    let mut t = T::new("many");
    assert_eq!(many(&t), 10_000);
    scrolled_to(&mut t, 5000.0 * 37.0);
    t.fm.list.shown = t.fm.list.cursor; // what the frames did
    t.select("file 05001.txt");
    t.fm.list.shown = t.fm.list.cursor;
    let at = t.fm.list.scroll.target();
    let i = t.row("file 05001.txt");
    // another program deletes it: the watcher's reload
    t.fake.fs.lock().unwrap().get_mut(&PathBuf::from(r"C:\Many")).unwrap().retain(|r| r.name != "file 05001.txt");
    t.press(VK_F5);
    assert_eq!(t.fm.list.scroll.target(), at, "the list stays where it was");
    assert_eq!(t.fm.list.sel.len(), 1);
    assert_eq!(t.one().as_deref(), Some(t.fm.rows[i].name.as_str()), "the next item took the deleted one's place");
    assert_eq!(t.fm.list.cursor, Some(i));
    // the last row deleted: the one before it
    let n = many(&t);
    t.fm.list.click(n - 1, false, false);
    let last = t.fm.rows[n - 1].name.clone();
    t.fake.fs.lock().unwrap().get_mut(&PathBuf::from(r"C:\Many")).unwrap().retain(|r| r.name != last);
    t.press(VK_F5);
    assert_eq!(t.fm.list.cursor, Some(n - 2));
    // a plain refresh keeps the pick and the offset
    let (sel, off) = (t.fm.sel_names(), t.fm.list.scroll.target());
    t.press(VK_F5);
    assert_eq!((t.fm.sel_names(), t.fm.list.scroll.target()), (sel, off));
    // another folder starts at the top
    let mut cx = Cx::default();
    t.fm.go(PathBuf::from(r"C:\Windows"), &mut cx);
    assert_eq!(t.fm.list.scroll.target(), 0.0);
}

#[test]
fn show_in_folder_asks_for_the_row_to_be_centred_when_it_is_off_screen() {
    let mut t = T::new("many");
    t.fm.reveal_names(&["file 05001.txt".to_string()]);
    assert!(t.fm.list.center_next && t.fm.list.shown.is_none());
    assert_eq!(t.one().as_deref(), Some("file 05001.txt"));
    // the host's frame: the list brings the row in, in the middle, with no glide
    let mut l = std::mem::take(&mut t.fm.list);
    l.scroll.set_extent(10_000.0 * 37.0, 600.0);
    let y = 5000.0 * 37.0;
    l.bring(y, 36.0, 0);
    assert!((l.scroll.offset(0) - (y + 18.0 - 300.0)).abs() < 0.5, "{}", l.scroll.offset(0));
    assert!(!l.center_next);
    // already in view: it stays
    let off = l.scroll.target();
    l.center_next = true;
    l.bring(off + 100.0, 36.0, 0);
    assert_eq!(l.scroll.target(), off);
}

#[test]
fn the_refresh_button_reloads_like_f5_and_keeps_the_pick() {
    let mut t = T::new("folder");
    t.select("Windows");
    let era = t.fm.era;
    t.click(ID_REFRESH, Button::Left);
    assert!(t.fm.era > era, "the folder was listed again");
    assert_eq!(t.one().as_deref(), Some("Windows"));
}

fn watch(t: &mut T, gone: bool) {
    let mut cx = t.cx(false);
    t.fm.message(super::live::MSG_WATCH, usize::from(gone), 0, &mut cx);
    t.settle(cx);
}

fn add_file(t: &T, dir: &str, name: &str) {
    let r = Row { name: name.into(), dir: false, size: 5, time: 1, icon: -1, hdr: false };
    t.fake.fs.lock().unwrap().get_mut(&PathBuf::from(dir)).unwrap().push(r);
}

#[test]
fn the_watchers_reload_keeps_the_scroll_and_the_pick_and_an_unchanged_listing_is_no_reload() {
    let mut t = T::new("many");
    scrolled_to(&mut t, 4000.0 * 37.0);
    t.select("file 04100.txt");
    t.fm.list.shown = t.fm.list.cursor;
    let (at, era) = (t.fm.list.scroll.target(), t.fm.era);
    watch(&mut t, false);
    assert_eq!(t.fm.era, era, "nothing changed: no listing was taken for the window");
    add_file(&t, r"C:\Many", "zzz new.txt");
    watch(&mut t, false);
    assert_eq!(t.fm.rows.len(), 10_001);
    assert_eq!(t.fm.list.scroll.target(), at);
    assert_eq!(t.one().as_deref(), Some("file 04100.txt"));
    assert!(!t.fm.nav_fresh, "no slide-in for a refresh");
    // our own operation and the echo: the second telling finds the listing the same
    t.message(MSG_RELOAD);
    let era = t.fm.era;
    watch(&mut t, false);
    assert_eq!(t.fm.era, era);
}

#[test]
fn the_watcher_waits_for_a_rename_a_drag_or_a_menu_to_end() {
    let mut t = T::new("folder");
    t.select("config.toml");
    t.press(VK_F2);
    add_file(&t, r"C:\", "new.txt");
    watch(&mut t, false);
    assert!(t.fm.watch_pending && t.fm.ren.is_some(), "the rename box is not taken away");
    assert_eq!(t.fm.rows.len(), 10);
    t.press(VK_ESCAPE);
    let mut cx = t.cx(false);
    t.fm.wake(&mut cx);
    assert!(!t.fm.watch_pending);
    assert_eq!(t.fm.rows.len(), 11);
    // a menu open
    add_file(&t, r"C:\", "newer.txt");
    t.fm.menu_open = true;
    watch(&mut t, false);
    assert_eq!(t.fm.rows.len(), 11);
    t.fm.menu_open = false;
    t.fm.wake(&mut Cx::default());
    assert_eq!(t.fm.rows.len(), 12);
    // a drag
    add_file(&t, r"C:\", "newest.txt");
    t.fm.dragging = true;
    watch(&mut t, false);
    assert_eq!(t.fm.rows.len(), 12);
}

#[test]
fn a_watched_folder_that_goes_takes_the_window_to_the_nearest_folder_above_and_search_and_this_pc_are_not_watched() {
    let mut t = T::new("deep");
    t.fm.go(PathBuf::from(r"C:\Projects\WinRust\plugins"), &mut Cx::default());
    t.fake.fs.lock().unwrap().remove(&PathBuf::from(r"C:\Projects\WinRust\plugins"));
    t.fake.fs.lock().unwrap().remove(&PathBuf::from(r"C:\Projects\WinRust"));
    watch(&mut t, true);
    assert_eq!(t.dir(), r"C:\Projects");
    let _ = t.calls();
    t.fm.go(pc_dir(), &mut Cx::default());
    assert!(t.fake.take_calls().contains(&"Unwatch".to_string()), "This PC is not watched");
    watch(&mut t, false);
    assert!(t.fm.at_pc());
    let mut t = T::new("search");
    let era = t.fm.era;
    watch(&mut t, false);
    assert_eq!(t.fm.era, era);
}

#[test]
fn pictures_past_the_old_600_cap_are_kept_and_the_oldest_leave_when_the_budget_is_passed() {
    let mut t = T::new("folder");
    let era = t.fm.era;
    let pic = |n: usize| PathBuf::from(format!(r"C:\many\{n}.jpg"));
    // 1,500 small thumbnails: the old rule kept 601 of them and the rest never showed
    for n in 0..1500 {
        t.fm.asked.insert(pic(n));
        t.fm.got_picture(era, pic(n), false, (8, 8), vec![0; 64]);
    }
    assert_eq!(t.fm.thumbs.len(), 1500);
    assert!(t.fm.thumbs.contains_key(&pic(1499)));
    // a picture of an old listing is still refused
    t.fm.got_picture(era.wrapping_sub(1), pic(9000), false, (8, 8), vec![0; 64]);
    assert!(!t.fm.thumbs.contains_key(&pic(9000)));
    // big ones (4 MB each) pass the budget: the oldest go, are asked for again when drawn, the newest stay
    for n in 2000..2040 {
        t.fm.asked.insert(pic(n));
        t.fm.got_picture(era, pic(n), false, (1024, 1024), vec![0; 1024 * 1024]);
    }
    assert!(t.fm.thumbs.bytes() <= 48 << 20);
    assert!(t.fm.thumbs.contains_key(&pic(2039)) && !t.fm.thumbs.contains_key(&pic(0)));
    assert!(!t.fm.asked.contains(&pic(0)), "a dropped picture can be asked for again");
    assert!(t.fm.asked.contains(&pic(2039)));
}

#[test]
fn window_place_parses_and_rejects_junk() {
    let (max, r) = super::parse_place("max 10 20 1010 680").unwrap();
    assert!(max);
    assert_eq!((r.left, r.top, r.right, r.bottom), (10, 20, 1010, 680));
    assert!(!super::parse_place("normal -1900 5 -900 700").unwrap().0); // a monitor left of the primary
    assert!(super::parse_place("max 0 0 50 50").is_none()); // collapsed
    assert!(super::parse_place("max 0 0 800").is_none());
    assert!(super::parse_place("big 0 0 800 600").is_none());
    assert!(super::parse_place("").is_none());
}

#[test]
fn map_network_drive_in_the_sidebar_asks_for_windows_dialog_and_goes_nowhere() {
    let mut t = T::new("folder");
    t.fake.take_calls();
    t.click(ID_MAPDRIVE, Button::Left);
    assert_eq!(t.calls(), ["MapDrive"]);
    assert_eq!((t.dir().as_str(), t.fm.tabs.len()), (r"C:\", 2), "it is no place: the folder and the tabs stay");
    // the other buttons do nothing with it (no menu, no tab)
    t.click(ID_MAPDRIVE, Button::Middle);
    t.click(ID_MAPDRIVE, Button::Right);
    assert!(t.calls().is_empty() && t.menu.is_none() && t.fm.tabs.len() == 2);
    // the dialog closed: the drives are listed again, with the one it connected
    let before = t.fm.places.drives.len();
    t.fm.places.drives.pop();
    t.message(MSG_PLACES);
    assert_eq!(t.fm.places.drives.len(), before);
    // its id is clear of the drives' eject buttons and of the bin
    assert!(ID_EJECT + 40 <= ID_MAPDRIVE && ID_MAPDRIVE < ID_BIN);
}

// ---------------------------------------------------------------------------------------------------------------------
// the Recycle Bin

#[test]
fn the_recycle_bin_is_a_place_of_the_window_opened_from_the_sidebar_and_by_its_address() {
    let mut t = T::new("folder");
    t.fake.take_calls();
    t.click(ID_BIN, Button::Left);
    assert_eq!(t.dir(), "::bin");
    assert!(t.fm.at_bin() && t.fm.virtual_dir() && !t.fm.at_pc());
    assert_eq!(t.fm.rows.len(), 12);
    assert_eq!(t.fm.bin.len(), 12, "one item to a row");
    assert_eq!(t.fm.title, "Корзина");
    assert_eq!(t.fm.cols.cols.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Имя", "Дата удаления", "Исходное расположение", "Размер"]);
    // it is no folder: not watched, nothing to go up to, no paths to act on
    assert!(!t.fm.can_up());
    t.fm.up(&mut Cx::default());
    assert!(t.fm.at_bin());
    let raw = t.fake.take_calls();
    assert!(raw.iter().any(|c| c == "Unwatch") && raw.iter().all(|c| !c.starts_with("Navigated(") && !c.starts_with("Sizes {")), "{raw:?}");
    // back goes to where we were, and the address box takes its name and its shell addresses
    t.alt(VK_LEFT);
    assert_eq!(t.dir(), r"C:\");
    for typed in ["Корзина", "shell:RecycleBinFolder", "::{645FF040-5081-101B-9F08-00AA002F954E}"] {
        t.press(VK_BACK); // up from C:\ is This PC; the address box takes it from there
        t.ctrl(L);
        t.fm.addr.set_text(typed);
        t.press(VK_RETURN);
        assert_eq!(t.dir(), "::bin", "{typed}");
        t.alt(VK_LEFT);
    }
    // a click with the middle button opens it in a new tab
    t.click(ID_BIN, Button::Middle);
    assert_eq!(t.fm.tabs.last().map(|p| p.to_string_lossy().into_owned()).as_deref(), Some("::bin"));
}

#[test]
fn this_pc_opens_from_its_shell_addresses_in_the_address_box_and_up_from_a_drive_root_leads_to_it() {
    let mut t = T::new("folder");
    assert_eq!(t.dir(), r"C:\");
    t.press(VK_BACK);
    assert_eq!(t.dir(), "::pc");
    t.press(VK_BACK);
    assert_eq!(t.dir(), "::pc", "there is nothing above This PC");
    for typed in ["shell:MyComputerFolder", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "shell:::{20d04fe0-3aea-1069-a2d8-08002b30309d}", "\"SHELL:mycomputerfolder\""] {
        t.alt(VK_LEFT);
        assert_eq!(t.dir(), r"C:\");
        t.ctrl(L);
        t.fm.addr.set_text(typed);
        t.press(VK_RETURN);
        assert_eq!(t.dir(), "::pc", "{typed}");
        assert!(!t.fm.addr_bad, "{typed}");
        t.alt(VK_LEFT);
    }
}

#[test]
fn the_bin_lists_what_was_deleted_with_where_from_and_when_and_sorts_by_every_column() {
    let mut t = T::new("recycle-bin");
    let total: u64 = t.fm.bin.iter().map(|i| i.size).sum();
    assert_eq!(t.fm.status(), format!("{}, {} \u{00B7} {}", text::folders(1), text::files(11), crate::size_text(total)) + "  \u{00B7}  выбрано: 1 (48 KB)");
    // the name is the item's own name, the row is called by its file in the bin
    let i = t.fm.bin.iter().position(|b| b.name() == "install.log").unwrap();
    assert_eq!(t.fm.shown_name(i), "install.log");
    assert!(t.fm.rows[i].name.contains("$I"));
    assert_eq!((t.fm.rows[i].size, t.fm.rows[i].dir), (18_400, false));
    assert_eq!(t.fm.rows[i].time, t.fm.bin[i].deleted);
    // the order of the window: by name, a symbol before the letters as in the folders
    assert_eq!(t.bin_names()[..3], ["~setup.tmp", "config-old.toml", "design-v1.fig"]);
    t.click(ID_COLS + 1, Button::Left); // Date deleted: oldest first, a second click turns it over
    assert_eq!(t.bin_names()[0], "notes-2025.md");
    t.click(ID_COLS + 1, Button::Left);
    assert_eq!(t.bin_names()[0], "setup-logs.zip");
    t.click(ID_COLS + 3, Button::Left); // Size
    assert_eq!(t.bin_names()[0], "config-old.toml", "3100 bytes");
    t.click(ID_COLS + 3, Button::Left);
    assert_eq!(t.bin_names()[0], "system-2026-09-01.vhdx");
    t.click(ID_COLS + 2, Button::Left); // Original location
    assert_eq!(t.fm.bin[0].from(), r"C:\Projects");
    // the picked row stays picked when the rows move
    assert_eq!(t.fm.sel_names().len(), 1);
    assert_eq!(t.fm.bin[t.fm.one().unwrap()].name(), "Plan 2026 (draft).docx");
}

#[test]
fn bin_items_sort_by_name_in_natural_order_where_from_when_and_size_with_ties_by_name() {
    let mk = |id: &str, orig: &str, size: u64, deleted: u64| BinItem { info: PathBuf::from(format!(r"C:\$Recycle.Bin\S\$I{id}")), data: PathBuf::new(), orig: PathBuf::from(orig), size, deleted, dir: false };
    let mut v = vec![mk("1", r"C:\a\file10.txt", 5, 30), mk("2", r"D:\b\File2.txt", 5, 10), mk("3", r"C:\c\file1.txt", 1, 20)];
    let names = |v: &[BinItem]| v.iter().map(BinItem::name).collect::<Vec<_>>();
    sort_bin(&mut v, (0, true));
    assert_eq!(names(&v), ["file1.txt", "File2.txt", "file10.txt"]);
    sort_bin(&mut v, (0, false));
    assert_eq!(names(&v), ["file10.txt", "File2.txt", "file1.txt"]);
    sort_bin(&mut v, (2, true));
    assert_eq!(names(&v), ["file10.txt", "file1.txt", "File2.txt"], "C:\\a, C:\\c, D:\\b");
    sort_bin(&mut v, (1, true));
    assert_eq!(names(&v), ["File2.txt", "file1.txt", "file10.txt"]);
    sort_bin(&mut v, (3, true));
    assert_eq!(names(&v), ["file1.txt", "File2.txt", "file10.txt"], "1 byte, then the two of 5 by name");
}

#[test]
fn the_search_box_filters_the_bin_as_it_is_typed_and_asks_the_machine_for_nothing() {
    let mut t = T::new("recycle-bin");
    t.fake.take_calls();
    assert!(t.ctrl(F));
    t.text("down");
    assert_eq!(t.fm.bin_filter, "down");
    assert_eq!(t.bin_names().len(), 2, "setup-logs.zip and invoice-october.pdf were in Downloads");
    assert!(t.fm.query.is_none() && !t.fm.searching(), "a filter, not a search through the disk");
    assert_eq!(t.fm.status(), tf_of(2, 12));
    t.text("loads");
    assert_eq!(t.fm.bin.len(), 2);
    t.text("zzz");
    assert!(t.fm.rows.is_empty());
    assert_eq!(t.fm.status(), tf_of(0, 12));
    // Backspace in the box widens it again
    t.press(0x08);
    t.press(0x08);
    t.press(0x08);
    assert_eq!(t.fm.bin.len(), 2);
    // Enter filters the same way; Esc clears the box and the filter, and the list has the keys again
    t.press(VK_RETURN);
    assert_eq!(t.focus, Some(ID_LIST));
    t.press(VK_ESCAPE);
    assert!(t.fm.bin_filter.is_empty() && t.fm.srch.text.is_empty());
    assert_eq!(t.fm.bin.len(), 12);
    assert!(t.calls().iter().all(|c| !c.starts_with("search")), "the machine was never asked to search");
}

/// "2 of 12 items" as the status line says it in Russian.
fn tf_of(shown: usize, all: usize) -> String {
    format!("Найдено: {shown} из {all}")
}

#[test]
fn a_button_clicked_with_the_mouse_leaves_enter_and_space_to_the_list() {
    let mut t = T::new("main");
    for id in [ID_PV, ID_VIEW, ID_JOB_CLOSE] {
        t.focus = Some(id); // what the host does with a press on something that takes the focus
        t.click(id, Button::Left);
        assert_eq!(t.focus, Some(ID_LIST), "{id}");
    }
    // Tab went to a button: the host presses it
    t.focus = Some(ID_PV);
    assert!(!t.press(VK_RETURN) && !t.press(VK_SPACE));
    // a box that is typed in keeps the focus
    t.focus = Some(ID_SEARCH);
    t.click(ID_SEARCH, Button::Left);
    assert_eq!(t.focus, Some(ID_SEARCH));
}

#[test]
fn leaving_the_bin_empties_the_box_and_coming_back_starts_unfiltered() {
    let mut t = T::new("recycle-bin-search");
    assert_eq!(t.fm.bin.len(), 2);
    assert_eq!(t.fm.srch.text, "downloads");
    t.click(ID_PC, Button::Left);
    assert!(t.fm.bin.is_empty() && t.fm.bin_all.is_empty() && t.fm.bin_filter.is_empty() && t.fm.srch.text.is_empty());
    t.click(ID_BIN, Button::Left);
    assert_eq!(t.fm.bin.len(), 12);
}

#[test]
fn restore_goes_to_the_machine_with_the_picked_items_and_the_toast_says_what_came_back() {
    let mut t = T::new("recycle-bin");
    t.pick(&["install.log", "setup-logs.zip"]);
    let ids: Vec<String> = t.fm.bin_selected().iter().map(|p| p.to_string_lossy().into_owned()).collect();
    assert_eq!(ids.len(), 2);
    // the menu of the rows: Restore and Delete permanently, the window's own (the shell has none for these)
    let i = t.fm.one().or(t.fm.list.cursor).unwrap_or(0);
    t.fm.list.cursor = Some(i);
    t.click(row_id(ID_LIST, t.row(&ids[0])), Button::Right);
    let (tag, items) = t.menu.take().expect("the bin's menu");
    assert_eq!(tag, TAG_ITEM);
    let has = |c: usize| items.iter().any(|m| m.value == Some(c));
    assert!(has(I_BIN_RESTORE) && has(I_DELETE) && !has(I_COPY) && !has(I_CUT) && !has(I_RENAME) && !has(I_ZIP) && !has(I_OPEN));
    assert!(items.iter().any(|m| m.value == Some(I_DELETE) && m.danger));
    t.fm.item_command(I_BIN_RESTORE, &mut Cx::default());
    let calls = t.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].starts_with("BinRestore([") && calls[0].contains("$I3F9A2B.zip") && calls[0].contains("$ID9150A.log"), "{calls:?}");
    // the machine did it: the window is told, says how it went and lists the bin again
    t.bin_done(BinDone { op: BinOp::Restore, done: 2, bytes: 1_381_548, first: "install.log".into(), failed: Vec::new() });
    assert_eq!(t.toasts.last().map(String::as_str), Some("Восстановлено: 2 объекта"));
    assert_eq!(t.fm.bin.len(), 10);
    assert!(!t.bin_names().contains(&"install.log".to_string()));
    t.bin_done(BinDone { op: BinOp::Restore, done: 1, bytes: 1, first: "a.txt".into(), failed: Vec::new() });
    assert_eq!(t.toasts.last().map(String::as_str), Some("Восстановлено: «a.txt»"));
    t.bin_done(BinDone { op: BinOp::Restore, done: 1, bytes: 1, first: "a.txt".into(), failed: vec![("b.txt".into(), "Access is denied.".into()), ("c.txt".into(), "x".into())] });
    assert_eq!(t.toasts.last().map(String::as_str), Some("Не удалось восстановить «b.txt»: Access is denied. (и ещё 1)"));
}

#[test]
fn the_previews_button_restores_the_picked_item() {
    let mut t = T::new("recycle-bin");
    assert_eq!(t.fm.sel_names().len(), 1);
    t.click(ID_PV_OPEN, Button::Left);
    let calls = t.calls();
    assert!(calls.len() == 1 && calls[0].starts_with("BinRestore([") && calls[0].contains("$IC0DE41.docx"), "{calls:?}");
    assert_eq!(t.fm.bin_facts(t.fm.one().unwrap()).len(), 3, "size, when it went, where it was");
}

#[test]
fn delete_permanently_asks_first_with_cancel_focused_and_only_the_red_button_does_it() {
    let mut t = T::new("recycle-bin");
    t.pick(&["install.log"]);
    t.fm.list.cursor = t.fm.one();
    t.press(VK_DELETE);
    let (tag, d) = t.dialog.take().expect("a question");
    assert_eq!(tag, TAG_BIN_PURGE);
    assert!(d.danger && d.cancel == 0 && d.buttons.len() == 2, "red, and the button that cancels is the first (the one with the focus)");
    assert!(d.title.contains("install.log"), "{}", d.title);
    assert!(t.calls().is_empty(), "nothing is deleted before the answer");
    // Cancel (and Esc) does nothing
    t.fm.command(TAG_BIN_PURGE, 0, &mut Cx::default());
    assert!(t.calls().is_empty());
    assert_eq!(t.fm.bin.len(), 12);
    // the red button does, and only what was asked about
    t.press(VK_DELETE);
    t.pick(&["setup-logs.zip"]); // the picked row changed while the question was up: what was asked about is what goes
    t.fm.command(TAG_BIN_PURGE, 1, &mut Cx::default());
    let calls = t.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].starts_with("BinPurge([") && calls[0].contains("$ID9150A.log") && !calls[0].contains("3F9A2B"), "{calls:?}");
    t.bin_done(BinDone { op: BinOp::Purge, done: 1, bytes: 18_400, first: "install.log".into(), failed: Vec::new() });
    assert_eq!(t.toasts.last().map(String::as_str), Some("«install.log» удалён навсегда"));
    assert_eq!(t.fm.bin.len(), 11);
    // several: the question counts them
    t.pick(&["notes-2025.md", "config-old.toml", "setup-logs.zip"]);
    t.press(VK_DELETE);
    assert!(t.dialog.take().unwrap().1.title.contains("3 объекта"));
}

#[test]
fn empty_the_recycle_bin_asks_with_the_count_and_size_then_empties_and_says_how_much_was_freed() {
    let mut t = T::new("recycle-bin");
    t.click(ID_MORE, Button::Left);
    let (tag, items) = t.menu.take().unwrap();
    assert_eq!(tag, TAG_FOLDER);
    let empty = items.iter().find(|m| m.value == Some(F_BIN_EMPTY)).expect("Empty Recycle Bin");
    assert!(empty.danger && !empty.disabled && empty.kbd.contains("12"), "red, with the count");
    assert!(items.iter().any(|m| m.value == Some(F_BIN_RESTORE_ALL) && !m.disabled));
    assert!(items.iter().all(|m| !matches!(m.value, Some(F_NEW_FOLDER | F_NEW_TEXT | F_PASTE | F_TERMINAL | F_PIN | F_PROPS | F_GROUP))), "no new, paste, terminal or pin in the bin");
    t.fm.folder_command(F_BIN_EMPTY, &mut Cx::default());
    assert!(t.calls().is_empty());
    let mut cx = Cx::default();
    t.fm.folder_command(F_BIN_EMPTY, &mut cx);
    t.settle(cx);
    let (tag, d) = t.dialog.take().unwrap();
    assert_eq!(tag, TAG_BIN_EMPTY);
    assert!(d.danger && d.cancel == 0 && d.text.contains("12 объектов"), "{}", d.text);
    t.fm.command(TAG_BIN_EMPTY, 0, &mut Cx::default());
    assert!(t.calls().is_empty(), "Cancel leaves the bin alone");
    // asked again (the dialog is gone after an answer), and the red button does it
    t.fm.folder_command(F_BIN_EMPTY, &mut Cx::default());
    t.fm.command(TAG_BIN_EMPTY, 1, &mut Cx::default());
    let calls = t.calls();
    assert!(calls.len() == 1 && calls[0].starts_with("BinEmpty([") && calls[0].matches("$I").count() == 12, "{calls:?}");
    t.bin_done(BinDone { op: BinOp::Empty, done: 12, bytes: 860 << 20, first: "x".into(), failed: Vec::new() });
    assert_eq!(t.toasts.last().map(String::as_str), Some("Корзина очищена · освобождено 860.0 MB"));
    // and now it is empty: it says so, and the menu has the disabled line the design has
    assert!(t.fm.rows.is_empty() && t.fm.bin_all.is_empty());
    assert_eq!(t.fm.status(), "Пусто");
    t.click(ID_MORE, Button::Left);
    let (_, items) = t.menu.take().unwrap();
    let empty = items.iter().find(|m| m.value == Some(F_BIN_EMPTY)).unwrap();
    assert!(empty.disabled && !empty.danger && empty.text == "Очистить корзину", "{empty:?}");
    assert!(items.iter().any(|m| m.value == Some(F_BIN_RESTORE_ALL) && m.disabled));
}

#[test]
fn emptying_deletes_what_the_question_was_asked_about_and_not_what_came_into_the_bin_since() {
    let mut t = T::new("recycle-bin");
    let mut cx = Cx::default();
    t.fm.folder_command(F_BIN_EMPTY, &mut cx);
    t.settle(cx);
    assert_eq!(t.dialog.take().map(|d| d.0), Some(TAG_BIN_EMPTY));
    // while the question is up, something else goes into the bin (and the window lists it again)
    let late = super::demo::bin_item("ZZZ999.txt", r"C:\late.txt", 7, "2026-11-26 17:31", false);
    t.fake.bin.lock().unwrap().push(late.clone());
    t.fm.command(TAG_BIN_EMPTY, 1, &mut Cx::default());
    let calls = t.calls();
    assert!(calls.len() == 1 && calls[0].matches("$I").count() == 12 && !calls[0].contains("ZZZ999"), "{calls:?}");
    assert_eq!(t.fake.bin.lock().unwrap().iter().map(|i| i.info.clone()).collect::<Vec<_>>(), [late.info], "the late one is still in the bin");
}

#[test]
fn restore_all_takes_what_the_filter_leaves_and_says_so() {
    let mut t = T::new("recycle-bin-search");
    let mut cx = Cx::default();
    t.fm.folder_command(F_BIN_RESTORE_ALL, &mut cx);
    let calls = t.calls();
    assert!(calls[0].starts_with("BinRestore([") && calls[0].matches("$I").count() == 2, "{calls:?}");
    t.click(ID_MORE, Button::Left);
    let (_, items) = t.menu.take().unwrap();
    assert_eq!(items.iter().find(|m| m.value == Some(F_BIN_RESTORE_ALL)).map(|m| m.text.as_str()), Some("Восстановить найденное"));
    // without a filter it is all of them
    t.fm.clear_search(&mut Cx::default());
    t.fm.folder_command(F_BIN_RESTORE_ALL, &mut Cx::default());
    assert_eq!(t.calls()[0].matches("$I").count(), 12);
}

#[test]
fn what_belongs_to_files_does_nothing_in_the_bin() {
    let mut t = T::new("recycle-bin");
    t.pick(&["install.log"]);
    t.fm.list.cursor = t.fm.one();
    t.ctrl(C);
    t.ctrl(X);
    t.ctrl(V);
    t.ctrl(N);
    t.press(VK_F2);
    t.press(VK_RETURN);
    t.press(VK_SPACE);
    t.alt(VK_RETURN);
    t.press(VK_BACK);
    assert!(t.fm.ren.is_none() && t.fm.at_bin());
    assert!(t.calls().is_empty(), "no copy, paste, new, rename, open, quick look or properties: {:?}", t.fake.take_calls());
    // dragging the row out is a drag of its `$R` file (the folder it is dropped on puts it back), which waits for its end like any
    let i = t.fm.one().unwrap();
    let id = row_id(ID_LIST, i);
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 300.0, 300.0, &mut cx);
    t.fm.drag(id, 340.0, 305.0, &mut cx);
    assert_eq!(t.calls(), [format!("Drag([{:?}])", PathBuf::from(BIN_SID.to_string() + r"\$RD9150A.log"))]);
    assert!(t.fm.dragging);
    t.fm.release(id, &mut cx);
    t.fm.message(MSG_DRAG_DONE, 0, 0, &mut cx);
    assert!(!t.fm.dragging);
    // a double click does not open it, and nothing can be dropped here
    t.fm.double(id, &mut cx);
    assert!(t.calls().is_empty());
    t.fm.geo.content = Rect::new(0.0, 0.0, 800.0, 600.0);
    assert!(!t.fm.drag_over(&[r"C:\x\a.txt".to_string()], 100.0, 100.0));
    // even with the bar there the menu of an item is the window's own, not the shell's
    let barred = Arc::new(Barred(Fake::default()));
    let mut fm = Fm::new(barred.clone(), bin_dir());
    let mut cx = Cx::default();
    fm.load(bin_dir(), true, false, &mut cx);
    fm.select_names(&[fm.rows[0].name.clone()]);
    let mut cx = Cx::default();
    fm.item_menu(None, &mut cx);
    assert!(cx.reqs.iter().any(|r| matches!(r, Req::Menu { tag: TAG_ITEM, .. })), "the window's menu");
    assert!(quiet(barred.0.take_calls()).iter().all(|c| !c.starts_with("ItemMenu")), "the bar was not asked");
}

#[test]
fn a_watcher_message_that_comes_late_changes_nothing_in_the_bin_and_f5_lists_it_again() {
    let mut t = T::new("recycle-bin");
    t.fake.take_calls();
    t.fake.bin.lock().unwrap().pop(); // someone else emptied a bit of it
    watch(&mut t, false);
    assert_eq!(t.fm.bin.len(), 12, "not watched: the listing waits for F5 or for our own operation");
    t.press(VK_F5);
    assert_eq!(t.fm.bin.len(), 11);
    assert!(t.fm.sel_names().len() <= 1);
    t.message(MSG_RELOAD);
    assert_eq!(t.fm.bin.len(), 11);
}

#[test]
fn an_empty_bin_and_a_filter_with_no_hit_say_so() {
    let t = T::new("recycle-bin-empty");
    assert!(t.fm.rows.is_empty());
    assert_eq!(t.fm.status(), "Пусто");
    assert!(!t.fm.bin_filtering());
    let mut t = T::new("recycle-bin");
    t.fm.bin_set_filter("zzzz", &mut Cx::default());
    assert!(t.fm.rows.is_empty() && t.fm.bin_filtering() && t.fm.bin_all.len() == 12);
    t.click(ID_EMPTY_BTN, Button::Left); // "Clear search"
    assert_eq!(t.fm.bin.len(), 12);
}

// ---------------------------------------------------------------------------------------------------------------------
// starting a file: the double click, a listing between the clicks, one start at a time

/// What the host does for a double click on `id`: the first click, then the second and the `double` that follows it.
fn double_click_with(t: &mut T, id: Id, between: impl FnOnce(&mut T)) {
    t.click(id, Button::Left);
    between(t);
    t.click(id, Button::Left);
    let mut cx = t.cx(false);
    t.fm.double(id, &mut cx);
    t.settle(cx);
}

#[test]
fn a_watcher_reload_between_the_two_clicks_does_not_lose_the_open() {
    let mut t = T::new("folder");
    let id = row_id(ID_LIST, t.row("config.toml"));
    // something is written after the file in the listing: the folder is listed again between the clicks, the row keeps its number
    double_click_with(&mut t, id, |t| {
        let era = t.fm.era;
        add_file(t, r"C:\", "zzz new.txt");
        watch(t, false);
        assert!(t.fm.era > era && t.fm.rows.len() == 11, "the folder really was listed again");
        assert_eq!(t.one().as_deref(), Some("config.toml"), "and the pick is kept");
    });
    assert_eq!(t.calls(), [r#"Open("C:\\config.toml")"#], "one open, not none and not two");
}

#[test]
fn a_listing_that_moves_the_clicked_file_between_the_clicks_opens_nothing_it_was_not_asked_to() {
    let mut t = T::new("folder");
    let old = t.row("config.toml");
    let id = row_id(ID_LIST, old);
    // a file that sorts before it arrives: the second click lands on the row number of the first, on another file
    double_click_with(&mut t, id, |t| {
        add_file(t, r"C:\", "aaa new.txt");
        watch(t, false);
        assert_ne!(t.row("config.toml"), old, "the file moved down");
    });
    assert!(t.calls().is_empty(), "the file under the pointer now was clicked once, not twice");
}

#[test]
fn a_double_click_needs_two_clicks_on_one_file() {
    let mut t = T::new("folder");
    let a = row_id(ID_LIST, t.row("config.toml"));
    // a double click that was never preceded by clicks on the same file (a first click that went elsewhere) opens nothing
    let mut cx = t.cx(false);
    t.fm.double(a, &mut cx);
    assert!(t.calls().is_empty());
    t.click(row_id(ID_LIST, t.row("install.log")), Button::Left);
    t.click(a, Button::Left);
    let mut cx = t.cx(false);
    t.fm.double(a, &mut cx);
    assert!(t.calls().is_empty(), "two rows, one click each");
    t.click(a, Button::Left);
    t.fm.double(a, &mut cx);
    assert_eq!(t.calls(), [r#"Open("C:\\config.toml")"#]);
}

#[test]
fn a_press_with_the_mouse_does_not_slide_its_row_into_view() {
    let mut t = T::new("many");
    let i = t.row("file 00003.txt");
    t.click(row_id(ID_LIST, i), Button::Left);
    assert_eq!(t.fm.list.cursor, Some(i));
    assert_eq!(t.fm.list.shown, t.fm.list.cursor, "the list does not scroll to the row that was clicked: it would slide from under the pointer");
    // the keys still bring the cursor row into view
    t.press(VK_DOWN);
    assert_ne!(t.fm.list.shown, t.fm.list.cursor);
}

#[test]
fn a_file_is_started_once_while_it_is_starting_and_the_window_says_so() {
    let mut t = T::new("folder");
    t.select("config.toml");
    for _ in 0..3 {
        t.press(VK_RETURN);
    }
    assert_eq!(t.calls(), [r#"Open("C:\\config.toml")"#], "three Enters, one start");
    let now = winrust_ui::anim::now_ms();
    assert!(t.fm.launch.is_starting(&PathBuf::from(r"C:\config.toml"), now), "the row waits");
    assert!(!t.fm.launch.is_starting(&PathBuf::from(r"C:\install.log"), now));
    assert!(t.fm.launch.starting(now) && t.fm.launch_name == "config.toml");
    // another file is no repeat
    t.select("install.log");
    t.press(VK_RETURN);
    assert_eq!(t.calls(), [r#"Open("C:\\install.log")"#]);
    // the shell answered: it is no longer starting, and a repeat a moment after is still the same wish
    opened(&mut t, r"C:\install.log", 33);
    assert!(!t.fm.launch.starting(winrust_ui::anim::now_ms()));
    t.press(VK_RETURN);
    assert!(t.calls().is_empty());
    assert!(t.toasts.is_empty());
}

fn opened(t: &mut T, path: &str, code: isize) {
    let mut cx = t.cx(false);
    t.fm.message(super::live::MSG_OPENED, Box::into_raw(Box::new((PathBuf::from(path), code))) as usize, 0, &mut cx);
    t.settle(cx);
}

#[test]
fn a_start_the_shell_refused_says_so_but_a_no_to_its_question_does_not() {
    let mut t = T::new("folder");
    t.select("config.toml");
    t.press(VK_RETURN);
    opened(&mut t, r"C:\config.toml", 31); // SE_ERR_NOASSOC
    assert_eq!(t.toasts.len(), 1, "nothing may start in silence");
    t.select("install.log");
    t.press(VK_RETURN);
    opened(&mut t, r"C:\install.log", 5); // "No" to the security warning or the UAC prompt
    assert_eq!(t.toasts.len(), 1, "the user said so themselves");
}

const BIN_SID: &str = r"C:\$Recycle.Bin\S-1-5-21-1004336348-1177238915-682003330-1001";

#[test]
fn the_rows_of_the_bin_are_dragged_as_their_r_files_of_the_drive_pressed() {
    let mut t = T::new("recycle-bin");
    t.pick(&["install.log", "setup-logs.zip", "design-v1.fig"]);
    // the third one was deleted from another drive: its bin is another folder, and the shell takes one folder to a drag
    let other = t.fm.bin.iter().position(|i| i.name() == "design-v1.fig").unwrap();
    t.fm.bin[other].data = PathBuf::from(r"D:\$Recycle.Bin\S-1-5-21-1004336348-1177238915-682003330-1001\$RE44B17.fig");
    let i = t.fm.bin.iter().position(|i| i.name() == "install.log").unwrap();
    let mut got = t.fm.bin_drag_paths(i);
    got.sort();
    assert_eq!(got, [r"\$R3F9A2B.zip", r"\$RD9150A.log"].map(|n| PathBuf::from(BIN_SID.to_string() + n)), "the two on this drive, not the one on D:");
    let id = row_id(ID_LIST, i);
    let mut cx = Cx::default();
    t.fm.down(id, Button::Left, 300.0, 300.0, &mut cx);
    t.fm.drag(id, 340.0, 305.0, &mut cx);
    let calls = t.calls();
    assert!(calls.len() == 1 && calls[0].starts_with("Drag([") && calls[0].contains(r"$RD9150A.log") && calls[0].contains(r"$R3F9A2B.zip") && !calls[0].contains("E44B17") && !calls[0].contains("$I"), "{calls:?}");
    assert!(t.fm.dragging);
    t.fm.message(MSG_DRAG_DONE, 0, 0, &mut cx);
    assert!(!t.fm.dragging);
}

#[test]
fn items_of_the_bin_dropped_on_a_folder_are_put_back_there_as_a_move_and_nowhere_else() {
    let (root, d) = crate::recycle::tests::sid_bin("fm-drop", &[("AAA.txt", r"C:\old\note.txt", 5, false), ("BBB", r"C:\old\fold", 7, true)]);
    let data: Vec<String> = ["AAA.txt", "BBB"].iter().map(|i| d.join(format!("$R{i}")).to_string_lossy().into_owned()).collect();
    let infos: Vec<String> = ["AAA.txt", "BBB"].iter().map(|i| d.join(format!("$I{i}")).to_string_lossy().into_owned()).collect();
    let mut t = T::new("folder");
    // the made-up bin lies in the temp folder: "its drive" is that one, whichever it is
    let here = format!("{}\\", d.components().next().unwrap().as_os_str().to_string_lossy());
    let other = if here.eq_ignore_ascii_case(r"D:\") { r"C:\" } else { r"D:\" };
    let docs = PathBuf::from(format!(r"{here}Users\Alex\Documents"));
    t.fm.dir = PathBuf::from(&here);
    t.fm.geo.content = Rect::new(216.0, 98.0, 700.0, 600.0);
    t.fm.geo.places = vec![
        (Rect::new(8.0, 200.0, 200.0, 32.0), docs.clone()),
        (Rect::new(8.0, 240.0, 200.0, 32.0), bin_dir()),
        (Rect::new(8.0, 280.0, 200.0, 32.0), pc_dir()),
        (Rect::new(8.0, 320.0, 200.0, 32.0), PathBuf::from(other)),
    ];
    let mut cx = Cx::default();
    // a folder of a place on the drive of the bin: a move, whatever Ctrl says; and the drop tells the source nothing was moved (a worker does
    // it later), so that it takes nothing away
    assert!(t.fm.drag_over(&data, 20.0, 210.0));
    assert_eq!(t.fm.drag_effect(&data, false, false), DropFx::Move);
    assert_eq!(t.fm.drag_effect(&data, true, false), DropFx::Move, "no copy out of the bin");
    assert_eq!(t.fm.drop_effect(&data, false, false), DropFx::Handled);
    assert_eq!(t.fm.drop_effect(&[r"C:\x.txt".to_string()], false, false), DropFx::Move, "files of the disk are answered as ever");
    t.fm.drop(data.clone(), 20.0, 210.0, &mut cx);
    let calls = t.calls();
    assert_eq!(calls, [format!("BinTake {{ ids: {:?}, to: {:?} }}", infos.iter().map(PathBuf::from).collect::<Vec<_>>(), docs)], "the `$I` files are named: that is what the bin knows items by");
    // another drive is Restore's: no drop cursor, nothing done
    assert!(!t.fm.drag_over(&data, 20.0, 330.0));
    t.fm.drop(data.clone(), 20.0, 330.0, &mut cx);
    assert!(t.calls().is_empty());
    // the list of the folder shown takes them too
    assert!(t.fm.drag_over(&data, 500.0, 300.0));
    t.fm.drop(data.clone(), 500.0, 300.0, &mut cx);
    assert!(t.calls()[0].ends_with(&format!("to: {:?} }}", t.fm.dir)));
    // the bin itself and This PC are no place to drop them on: nothing is offered and nothing is done
    for y in [250.0, 290.0] {
        assert!(!t.fm.drag_over(&data, 20.0, y), "{y}");
        t.fm.drop(data.clone(), 20.0, y, &mut cx);
    }
    // a record gone (emptied by someone else): nothing to do
    std::fs::remove_file(&infos[0]).unwrap();
    std::fs::remove_file(&infos[1]).unwrap();
    t.fm.drop(data, 20.0, 210.0, &mut cx);
    assert!(t.calls().is_empty(), "{:?}", t.fake.take_calls());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn dropping_things_on_the_bins_own_list_does_nothing_and_a_deleted_folder_row_is_no_folder() {
    let mut t = T::new("recycle-bin");
    t.fm.geo.content = Rect::new(0.0, 0.0, 800.0, 600.0);
    let folder = t.fm.bin.iter().position(|i| i.dir).unwrap();
    t.fm.geo.rows = vec![(Rect::new(10.0, 100.0, 700.0, 36.0), folder)];
    t.fm.geo.places = vec![(Rect::new(8.0, 200.0, 200.0, 32.0), PathBuf::from(r"C:\Users\Alex\Documents"))];
    let mut cx = Cx::default();
    // its own items over its own list or over a row of it
    let own = vec![BIN_SID.to_string() + r"\$RD9150A.log"];
    assert!(!t.fm.drag_over(&own, 400.0, 300.0));
    assert!(!t.fm.drag_over(&own, 400.0, 110.0), "a row of the bin is no folder to put things in");
    t.fm.drop(own.clone(), 400.0, 110.0, &mut cx);
    t.fm.drop(own.clone(), 400.0, 300.0, &mut cx);
    // files of the disk over a deleted folder: not a folder to move them into
    assert!(!t.fm.drag_over(&[r"C:\x\a.txt".to_string()], 400.0, 110.0));
    t.fm.drop(vec![r"C:\x\a.txt".to_string()], 400.0, 110.0, &mut cx);
    assert!(t.calls().is_empty(), "{:?}", t.fake.take_calls());
    // a place of the sidebar is a place for them (the record is not there in this made-up bin: nothing is asked)
    assert!(t.fm.drag_over(&own, 20.0, 210.0));
}

fn waits(id: u64) -> Wait {
    Wait { id, label: format!("paste {id}"), to: PathBuf::from(r"D:\\") }
}

/// The job's worker says how it went, the box being the window's to take back.
fn job_ends(t: &mut T, end: JobEnd) {
    let _turn = crate::jobs::TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner); // what waits in the real queue is started now
    let mut cx = t.cx(false);
    t.fm.message(crate::WM_JOB, Box::into_raw(Box::new(end)) as usize, 0, &mut cx);
    t.settle(cx);
}

#[test]
fn the_buttons_of_a_job_pause_it_show_its_details_and_take_a_paste_out_of_the_queue() {
    let mut t = T::new("folder");
    *t.fake.job.lock().unwrap() = Some(JobView { label: "x".into(), frac: Some(0.5), can_pause: true, ..JobView::default() });
    t.message(MSG_TICK);
    t.click(ID_JOB_PAUSE, Button::Left);
    assert!(t.fm.job.as_ref().is_some_and(|j| j.paused), "seen at once, not at the next tick");
    t.click(ID_JOB_PAUSE, Button::Left);
    assert_eq!(t.calls(), ["JobPause(true)", "JobPause(false)"]);
    t.click(ID_JOB_MORE, Button::Left);
    assert!(t.fm.job_open);
    // the cross is of the paste that was drawn there, whatever moved up since
    *t.fake.queue.lock().unwrap() = vec![waits(8), waits(9)];
    t.fm.geo.queue = vec![7, 8, 9];
    t.click(ID_JOB_DROP + 1, Button::Left);
    assert_eq!(t.calls(), ["JobDrop(8)"]);
    // Enter and Space on a button that Tab went to are the button's: no file is opened, no name is jumped to
    t.select("config.toml");
    t.focus = Some(ID_JOB_PAUSE);
    assert!(!t.press(VK_RETURN) && !t.press(VK_SPACE), "the host clicks it");
    t.text(" ");
    assert!(t.calls().is_empty() && t.one().as_deref() == Some("config.toml"));
}

#[test]
fn a_failure_stays_until_it_is_answered_and_the_rest_is_said_for_a_moment() {
    let mut t = T::new("folder");
    let failed = |id: u64| JobEnd { id, how: How::Failed, files: vec![("a".into(), "b".into())], retry: true, ..JobEnd::default() };
    t.fm.job_open = true;
    job_ends(&mut t, JobEnd { id: 1, noun: "Temp".into(), ..JobEnd::default() });
    assert!(t.fm.ended.is_some() && t.fm.fails.is_empty() && !t.fm.job_open && t.toasts.is_empty(), "done: a word in the line, the panel is gone");
    job_ends(&mut t, failed(2));
    job_ends(&mut t, failed(3));
    assert_eq!(t.fm.fails.iter().map(|e| e.id).collect::<Vec<_>>(), [2, 3]);
    t.calls();
    t.click(ID_JOB_RETRY, Button::Left);
    assert_eq!(t.calls(), ["JobRetry(3)"]);
    t.press(VK_ESCAPE);
    assert_eq!(t.calls(), ["JobForget(2)"], "Esc closes it, and what is left of the job is let go");
    assert!(t.fm.fails.is_empty());
    job_ends(&mut t, failed(4));
    t.calls();
    t.click(ID_JOB_CLOSE, Button::Left);
    assert_eq!(t.calls(), ["JobForget(4)"]);
}

#[test]
fn the_line_and_the_panel_say_only_what_is_known() {
    use super::jobview::{meta_text, side_text};
    let j = JobView { frac: Some(0.46), rate: 112 << 20, left: Some(65), files: (315, 684), bytes: (1 << 30, 2 << 30), ..JobView::default() };
    let plain = |s: String| s.replace('\u{00A0}', " ");
    assert_eq!(side_text(&j, false), "46% \u{00B7} 112 MB/с");
    assert_eq!(side_text(&j, true), "46%", "a narrow window has no room for the speed");
    assert_eq!(plain(meta_text(&j, false)), "315 из 684 файлов \u{00B7} 1.0 GB / 2.0 GB \u{00B7} 112 MB/с \u{00B7} Осталось примерно: 1 мин 5 с");
    let paused = JobView { paused: true, ..j.clone() };
    assert_eq!((side_text(&paused, false), plain(meta_text(&paused, false))), ("Приостановлено \u{00B7} 46%".into(), "315 из 684 файлов \u{00B7} 1.0 GB / 2.0 GB".into()), "no speed and no time");
    let calc = JobView { frac: None, files: (0, 0), bytes: (0, 0), rate: 0, left: None, ..j.clone() };
    assert_eq!((side_text(&calc, false), side_text(&calc, true)), ("Расчёт…".into(), String::new()));
    assert_eq!(plain(meta_text(&calc, false)), "Расчёт оставшегося времени…");
    // one big file: it is no "0 of 1 files"; the first second has no speed yet
    let one = JobView { files: (0, 1), rate: 0, left: None, ..j };
    assert_eq!(plain(meta_text(&one, false)), "1.0 GB / 2.0 GB \u{00B7} Расчёт оставшегося времени…");
}

#[test]
fn closing_while_a_copy_runs_asks_first_and_keep_copying_is_the_default() {
    let mut t = T::new("folder");
    let close = |t: &mut T| {
        let mut cx = t.cx(false);
        let ok = t.fm.close(&mut cx);
        t.settle(cx);
        ok
    };
    let answer = |t: &mut T, choice: usize| {
        let mut cx = t.cx(false);
        t.fm.command(TAG_CLOSE, choice, &mut cx);
        t.settle(cx);
    };
    assert!(close(&mut t) && t.dialog.is_none(), "nothing runs: the window just closes");
    *t.fake.job.lock().unwrap() = Some(JobView { label: "Copying Temp".into(), frac: Some(0.4), keeps: true, ..JobView::default() });
    *t.fake.queue.lock().unwrap() = vec![waits(1), waits(2)];
    assert!(!close(&mut t), "a copy runs: not yet");
    let (tag, d) = t.dialog.take().expect("the question");
    assert_eq!(tag, TAG_CLOSE);
    assert!(!d.danger && d.cancel == 1 && d.buttons.len() == 2 && d.red == Some(0), "Enter and Esc press the main button: keep copying");
    assert!(d.text.contains("Copying Temp \u{00B7} 40%") && d.text.ends_with('2'), "what runs, how far it is and how many wait: {}", d.text);
    answer(&mut t, 1);
    assert!(t.closed == 0 && t.calls().is_empty(), "keep copying: nothing is stopped");
    // stop and close: the window waits for the job to end, then goes
    assert!(!close(&mut t));
    answer(&mut t, 0);
    assert_eq!(t.calls(), ["stop_jobs"]);
    assert_eq!(t.closed, 0, "the job still cleans up its half file");
    let _turn = crate::jobs::TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *t.fake.job.lock().unwrap() = None;
    let mut cx = t.cx(false);
    t.fm.message(crate::WM_JOB, Box::into_raw(Box::new(JobEnd { how: How::Cancelled, ..JobEnd::default() })) as usize, 0, &mut cx);
    t.settle(cx);
    assert_eq!(t.closed, 1);
    assert!(close(&mut t));
}

#[test]
fn closing_with_only_pastes_waiting_asks_too() {
    let mut t = T::new("folder");
    *t.fake.queue.lock().unwrap() = vec![waits(1)];
    let mut cx = t.cx(false);
    assert!(!t.fm.close(&mut cx));
    t.settle(cx);
    let mut cx = t.cx(false);
    t.fm.command(TAG_CLOSE, 0, &mut cx);
    t.settle(cx);
    assert_eq!(t.closed, 1, "nothing runs that would have to stop: the window goes at once");
}
