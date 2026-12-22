//! The Security page: what each state shows and what a click asks of the source. The source here is the demo one, so nothing
//! reads Windows Security, the Defender log or the quarantine, and nothing is scanned or restored.
use super::*;
use crate::security::{Health, Log, Run};

fn line<'a>(s: &'a Settings, key: &str) -> &'a Line {
    s.pg.groups.iter().flat_map(|g| &g.rows).find(|l| l.key == key).unwrap_or_else(|| panic!("no line {key}"))
}

fn hero(s: &Settings) -> &Hero {
    s.pg.groups.iter().find_map(|g| if let Extra::Hero(h) = &g.extra { Some(h) } else { None }).expect("the summary card")
}

fn badge(s: &Settings, key: &str) -> (String, Tone) {
    line(s, key).badge.clone().unwrap_or_else(|| panic!("no badge on {key}"))
}

#[test]
fn the_page_says_what_the_source_reports() {
    let (s, _) = win("security");
    assert_eq!(s.page, SECURITY_PAGE);
    assert_eq!(s.pg.groups.len(), 5);
    assert!(hero(&s).tone == Tone::Good && hero(&s).cmd.is_none());
    assert_eq!(badge(&s, "sp:av").1, Tone::Good);
    assert_eq!(badge(&s, "sp:rt").1, Tone::Good);
    assert_eq!(line(&s, "sp:sig").val, "1.421.316.0");
    assert_eq!(line(&s, "sd:tpm").val, "2.0");
    // five detections of eight; only the two in quarantine can be put back
    let log = &s.pg.groups[4];
    assert_eq!(log.rows.len(), 5);
    assert!(log.note.contains('5') && log.note.contains('8'), "{}", log.note);
    let restorable: Vec<&str> = log.rows.iter().filter(|l| matches!(l.row, Row::Item(_, _, Cmd::SecRestore(..)))).map(|l| l.key.as_str()).collect();
    assert_eq!(restorable, ["lg:t1", "lg:t4"]);
    assert!(line(&s, "lg:t1").sub.ends_with("setup_helper.exe"), "{}", line(&s, "lg:t1").sub);
    // the states of the design
    let (s, _) = win("security-attention");
    assert!(hero(&s).tone == Tone::Warn && matches!(hero(&s).cmd, Some((_, Cmd::Sec(Run::Update)))));
    assert_eq!((badge(&s, "sp:fw").1, badge(&s, "sd:hvci").1, line(&s, "sp:sig").tone), (Tone::Warn, Tone::Warn, Tone::Warn));
    let (s, _) = win("security-off");
    assert!(hero(&s).tone == Tone::Bad && matches!(hero(&s).cmd, Some((_, Cmd::OpenSecurity))));
    assert_eq!((badge(&s, "sp:av").1, badge(&s, "sp:rt").1), (Tone::Warn, Tone::Warn));
    let (s, _) = win("security-log-loading");
    assert!(line(&s, "lg:l").busy && s.pg.groups[4].act.as_ref().is_some_and(|a| a.busy));
    let (s, _) = win("security-log-empty");
    assert_eq!(s.pg.groups[4].rows.len(), 1);
    let (s, _) = win("security-log-error");
    assert_eq!(s.pg.groups[4].rows[0].key, "lg:e");
    let (s, _) = win("security-restored");
    assert!(matches!(line(&s, "lg:t1").row, Row::Info(..)) && line(&s, "lg:t1").badge.is_some(), "a restored file has no Restore button");
    let (s, _) = win("security-restoring");
    assert!(line(&s, "lg:t1").busy && line(&s, "lg:t4").dis, "one file at a time");
}

#[test]
fn scans_and_the_update_start_one_at_a_time() {
    let (mut s, d) = win("security");
    d.clear_log();
    press(&mut s, |l| l.key == "sa:quick", P_CTL);
    press(&mut s, |l| l.key == "sa:full", P_CTL);
    press(&mut s, |l| l.key == "sa:upd", P_CTL);
    assert_eq!(d.log(), vec!["sec_run Quick", "sec_run Full", "sec_run Update"]);
    d.clear_log();
    // a folder comes from the system's chooser, and goes to the tool as it is
    press(&mut s, |l| l.key == "sa:folder", P_CTL);
    assert_eq!(d.log(), vec!["excl_pick_folder".to_string(), format!("sec_run {:?}", Run::Folder(r"D:\Work\Termoland\renders".into()))]);
    d.clear_log();
    press(&mut s, |l| l.key == "sa:tgl", P_BODY);
    assert_eq!(d.log(), vec!["open_link windowsdefender://threatsettings"], "protection is turned on and off in Windows' own window only");
    // a scan under way: its line is busy, the other buttons are off and start nothing
    let (mut s, d) = win("security-scanning");
    d.clear_log();
    assert!(line(&s, "sa:quick").busy && line(&s, "sa:full").dis && line(&s, "sa:upd").dis);
    for k in ["sa:full", "sa:folder", "sa:upd"] {
        press(&mut s, |l| l.key == k, P_CTL);
    }
    assert!(d.log().is_empty(), "{:?}", d.log());
}

#[test]
fn a_running_scan_is_stopped_with_the_button_on_its_line() {
    let (mut s, d) = win("security-scanning");
    d.clear_log();
    assert!(matches!(line(&s, "sa:quick").row, Row::Item(_, _, Cmd::SecStop)) && !line(&s, "sa:quick").dis);
    press(&mut s, |l| l.key == "sa:quick", P_CTL);
    assert_eq!(d.log(), vec!["sec_stop"]);
    // asked once: the button waits for the scan to end
    s.number_lines();
    assert!(line(&s, "sa:quick").dis);
    press(&mut s, |l| l.key == "sa:quick", P_CTL);
    assert_eq!(d.log(), vec!["sec_stop"]);
    // Defender's tool cancels a quick or a full scan only: a folder's scan and an update have no button
    for what in [Run::Folder(r"C:\a".into()), Run::Update] {
        let (mut s, d) = win("security");
        d.busy(what.clone());
        s.reread();
        let k = if what == Run::Update { "sa:upd" } else { "sa:folder" };
        assert!(line(&s, k).busy && matches!(line(&s, k).row, Row::Item(_, _, Cmd::Sec(_))), "{k}");
    }
}

#[test]
fn another_antivirus_or_no_defender_starts_nothing() {
    for state in ["security-other-av", "security-no-defender"] {
        let (mut s, d) = win(state);
        d.clear_log();
        for k in ["sa:quick", "sa:full", "sa:folder", "sa:upd"] {
            assert!(line(&s, k).dis, "{state} {k}");
            press(&mut s, |l| l.key == k, P_CTL);
        }
        assert!(d.log().is_empty(), "{state}: {:?}", d.log());
        assert!(hero(&s).cmd.is_none());
    }
    let (s, _) = win("security-other-av");
    assert!(hero(&s).tone == Tone::Good && hero(&s).title.contains("Kaspersky") && line(&s, "sp:av").sub == "Kaspersky Standard");
    assert_eq!(badge(&s, "sp:rt").1, Tone::Dim, "Defender's real-time protection is not what protects here");
    let (s, _) = win("security-no-defender");
    assert_eq!((hero(&s).tone, badge(&s, "sp:av").1, badge(&s, "sp:fw").1), (Tone::Dim, Tone::Dim, Tone::Dim));
    assert_eq!(os().sec().av, Health::Unknown);
}

#[test]
fn a_file_goes_back_only_after_a_second_click() {
    let (mut s, d) = win("security");
    d.clear_log();
    press(&mut s, |l| l.key == "lg:t1", P_CTL);
    assert!(d.log().is_empty(), "the first click only arms the line");
    assert_eq!(s.armed.as_deref(), Some("lg:t1"));
    // Esc takes the first click back
    assert!(s.key(0x1B, Mods::default(), &mut Cx::default()));
    assert!(s.armed.is_none());
    press(&mut s, |l| l.key == "lg:t1", P_CTL);
    assert!(d.log().is_empty());
    // fifteen seconds without the second click: a plain line again
    s.tick(anim::now_ms() + 15_001, &mut Cx::default());
    assert!(s.armed.is_none());
    press(&mut s, |l| l.key == "lg:t1", P_CTL);
    // a click on another line moves the arming there; its first button keeps the file where it is
    press(&mut s, |l| l.key == "lg:t4", P_CTL);
    assert!(d.log().is_empty() && s.armed.as_deref() == Some("lg:t4"));
    press(&mut s, |l| l.key == "lg:t4", P_CTL);
    assert!(d.log().is_empty() && s.armed.is_none());
    press(&mut s, |l| l.key == "lg:t4", P_CTL);
    press(&mut s, |l| l.key == "lg:t4", P_CTL + 1);
    assert_eq!(d.log(), vec![r"sec_restore t4 C:\Users\Lime\Documents\invoices\december\scan-2026-11-21.pdf.js"], "the path is the log's own");
    assert_eq!(os().sec().restored, ["t4"]);
    // Windows' prompt declined: nothing is marked as restored
    let (mut s, d) = win("security");
    d.deny_admin();
    press(&mut s, |l| l.key == "lg:t1", P_CTL);
    press(&mut s, |l| l.key == "lg:t1", P_CTL + 1);
    assert!(os().sec().restored.is_empty());
}

#[test]
fn what_a_scan_found_is_said_on_top_and_on_its_line_and_both_buttons_lead_to_it() {
    let (mut s, d) = win("security-found");
    d.clear_log();
    assert!(hero(&s).tone == Tone::Bad && hero(&s).title.contains('2'));
    assert!(matches!(&hero(&s).cmd, Some((_, Cmd::SecShow(id))) if id == "n1"));
    let quick = line(&s, "sa:quick");
    assert!(quick.tone == Tone::Bad && matches!(quick.row, Row::Item(_, _, Cmd::SecShow(_))), "{}", quick.sub);
    assert!(matches!(line(&s, "sa:full").row, Row::Item(_, _, Cmd::Sec(_))), "the other scans can be run");
    press(&mut s, |l| l.key == "sa:quick", P_CTL);
    assert_eq!((s.reveal.as_deref(), d.log().len()), (Some("lg:n1"), 0));
}

#[test]
fn the_summary_buttons_and_the_privacy_line() {
    let (mut s, d) = win("security-attention");
    d.clear_log();
    click(&mut s, crate::app::ID_HERO);
    assert_eq!(d.log(), vec!["sec_run Update"]);
    let (mut s, d) = win("security-off");
    d.clear_log();
    click(&mut s, crate::app::ID_HERO);
    assert_eq!(d.log(), vec!["open_security"]);
    // Reload reads the history again
    let (mut s, d) = win("security");
    d.clear_log();
    click(&mut s, ID_GACT + 4);
    assert_eq!(d.log(), vec!["sec_log"]);
    // the Privacy page keeps one line, which opens this page
    let (mut s, d) = win("privacy");
    assert_eq!(s.pg.groups[1].rows.len(), 1);
    assert!(d.log().is_empty());
    press(&mut s, |l| l.key == "sec:sum", P_BODY);
    assert_eq!((s.page, d.log()), (SECURITY_PAGE, vec!["sec_log".to_string()]));
    assert_eq!((page_for("ms-settings:windowsdefender"), page_for("security"), page_for("ms-settings:privacy")), (SECURITY_PAGE, SECURITY_PAGE, PRIVACY_PAGE));
    assert!(matches!(os().sec().log, Log::List(..)));
}

/// Whatever is clicked on the page in whatever state, the source is asked only to read, scan, update, restore or open a window of
/// Windows: there is no call that turns protection off, adds an exclusion or writes a policy.
#[test]
fn no_click_asks_for_more_than_the_page_may_do() {
    for state in demo::STATES.iter().filter(|n| n.starts_with("security")) {
        let (mut s, d) = win(state);
        let n = s.pg.groups.iter().map(|g| g.rows.len()).sum::<usize>();
        for flat in 0..n {
            for part in [P_BODY, P_CTL, P_CTL + 1, P_ACT] {
                for _ in 0..2 {
                    click(&mut s, row_id(flat, part));
                }
            }
        }
        click(&mut s, crate::app::ID_HERO);
        for l in d.log() {
            assert!(["sec_log", "sec_run ", "sec_restore ", "sec_stop", "open_security", "open_link windowsdefender://threatsettings", "excl_pick_folder"].iter().any(|p| l.starts_with(p)), "{state}: {l}");
        }
    }
}
