use super::*;

pub(super) fn panel(page: Page, themes: usize) -> SettingsPanel {
    let info = Info { version: "0.5.9".into(), auto: || None, act: |_| {}, system: System::default, wallpaper: String::new, displays: Vec::new, glass: || None };
    let themes = (0..themes).map(|i| Theme { name: format!("T{i}"), style: Style::Classic, colors: [u32::MAX; 7], opacity: 85, accent: Accent::Blue }).collect();
    SettingsPanel::new(info, themes, page).following("", "") // not the machine's own pair
}

pub(super) fn gfx() -> Gfx {
    // SAFETY: COM for WIC on this test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    Gfx::new(1.0).unwrap()
}

#[test]
fn pages_are_as_tall_as_the_mockups() {
    let mut g = gfx();
    // measured from the mockup's DOM: the pages whose height does not depend on a setting or on how a text wraps
    // (the templates page has one row the mockup does not: "Import templates from a file", 41)
    for (page, themes, h) in [(Page::Main, 0, 643.0), (Page::Colors, 0, 532.0), (Page::Templates, 0, 281.0), (Page::Lang, 0, 326.0), (Page::Help, 0, 260.0), (Page::Reset, 0, 230.0), (Page::Rollback, 0, 230.0)] {
        assert_eq!(panel(page, themes).size(&mut g), (392.0, h), "{page:?}");
    }
    // two templates: rows of 48 with a gap replace the empty note (56 + 8), and "delete a template" joins the save row (41);
    // under them the "Follow Windows" group: its title (4 + 15 + 7) and a card of two rows (4 + 44 + 44 + 2)
    // and "rename" and "export" come with the templates (41 each)
    assert_eq!(panel(Page::Templates, 2).size(&mut g).1, 281.0 - 64.0 + 97.0 + 3.0 * 41.0 + 26.0 + 94.0);
    // a long list scrolls under the head, the panel no taller than its view
    let mut p = panel(Page::Templates, 30);
    assert_eq!(p.size(&mut g).1, 94.0 + shot_page::VIEW + PAD);
    assert!(p.shot.over > 0.0 && p.hit(PAD + 10.0, PAD + 10.0) == Some(BACK));
}

#[test]
fn the_templates_page_offers_to_follow_windows_once_a_template_is_saved() {
    let mut g = gfx();
    let mut rows = |mut p: SettingsPanel| {
        p.size(&mut g);
        let val = |id| p.items.iter().find_map(|it| match &it.k {
            K::Row(r) if it.id == id => Some(r.val.clone()),
            _ => None,
        });
        [val(FOLLOW), val(FOLLOW_DARK), val(FIXED)]
    };
    assert!(rows(panel(Page::Templates, 0)) == [None, None, None], "nothing to choose from");
    // the two rows; "Use the fixed look" comes with the first choice
    let [light, dark, fixed] = rows(panel(Page::Templates, 2));
    assert!(light.is_some() && light == dark && fixed.is_none());
    // a row shows its template; one whose template was deleted asks to choose, like an empty one
    let [chosen, gone, fixed] = rows(panel(Page::Templates, 2).following("T1", "deleted"));
    assert!(chosen == Some(Val::Text("T1".into())) && gone == light && fixed == Some(Val::None));
    // while templates are being deleted the page is the list alone
    let mut p = panel(Page::Templates, 2).following("T1", "T0");
    p.del = true;
    assert!(rows(p) == [None, None, None]);
}

#[test]
fn a_template_is_renamed_in_its_own_row() {
    let mut g = gfx();
    let mut p = panel(Page::Templates, 2);
    let mut cx = Cx::default();
    p.size(&mut g);
    p.click(RENAME, Button::Left, &mut cx);
    p.click(TEMPLATE + 1, Button::Left, &mut cx);
    assert!(p.typing());
    p.text('\u{7f}', &mut cx);
    "Evening".chars().for_each(|ch| p.text(ch, &mut cx));
    p.text('\u{8}', &mut cx);
    p.size(&mut g);
    assert!(p.items.iter().any(|it| it.id == NAME_FIELD && matches!(&it.k, K::Name(s) if s == "Evenin")));
    // nothing to delete, export or import meanwhile; Esc drops what was typed, and the panel stays
    assert!(p.items.iter().all(|it| ![DELETE, EXPORT, IMPORT].contains(&it.id)));
    assert!(p.escape() && !p.typing() && p.themes[1].name == "T1");
}

#[test]
fn the_main_page_answers_hits_and_keys() {
    let mut g = gfx();
    let mut p = panel(Page::Main, 0);
    p.size(&mut g);
    // the tiles: two columns of 183 with 6 between, rows of 58 with 6 between, from y 335; the first row is Colors, Templates
    assert_eq!([(11.0, 336.0), (192.0, 392.0), (200.0, 350.0)].map(|(x, y)| p.hit(x, y)), [Some(GO_COLORS), Some(GO_COLORS), Some(GO_TEMPLATES)]);
    assert_eq!(p.hit(196.0, 350.0), None); // between the columns
    let grid = [[GO_COLORS, GO_TEMPLATES], [GO_LAYOUT, GO_WIDGETS], [GO_WINDOWS, GO_KEYS], [GO_SYSTEM, GO_LANG]];
    for (row, ids) in grid.into_iter().enumerate() {
        assert_eq!([100.0, 290.0].map(|x| p.hit(x, 360.0 + row as f32 * 64.0)), ids.map(Some), "row {row}");
    }
    // under them Updates and Troubleshooting share the row
    assert_eq!([20.0, 370.0].map(|x| p.hit(x, 612.0)), [Some(GO_UPD), Some(GO_HELP)]);
    assert_eq!(p.hit(100.0, 150.0), Some(THEME)); // the first theme card
    assert_eq!(p.hit(100.0, 324.5), None); // the rule
    assert_eq!(p.hit(100.0, 86.0), None); // the search field: typing goes to it, a click does nothing
    // the Appearance row: Light, Dark, Auto in a 262 px control that ends 6 px short of the panel's padding
    assert_eq!([120.0, 250.0, 374.0].map(|x| p.hit(x, 294.0)), [Some(APPEARANCE), Some(APPEARANCE + 1), Some(APPEARANCE + 2)]);
    assert_eq!(p.hit(112.0, 294.0), None);
    assert_eq!(p.nav(None, Dir::Down), Some(THEME));
    assert_eq!(p.nav(Some(GO_HELP), Dir::Down), Some(GO_HELP));
}

/// The ids of the rows `groups` hold (a switch the machine has greyed out is 0).
fn ids(groups: &[Grp]) -> Vec<i32> {
    groups.iter().flat_map(|g| &g.rows).map(|r| match r {
        R::Sw { id, .. } | R::Link(id, _) => *id,
        R::Seg { base, .. } => *base,
        R::SegOff { .. } => 0,
    }).collect()
}

#[test]
fn every_setting_of_the_old_pages_is_on_a_page() {
    let p = panel(Page::Main, 0);
    let cats = p.cats();
    assert_eq!(cats.iter().map(|c| c.page).collect::<Vec<_>>(), [Page::Layout, Page::Widgets, Page::Windows, Page::Keys, Page::System, Page::Help, Page::Buttons, Page::Displays, Page::AppButtons, Page::Glass]);
    let on = |page: Page| ids(&cats.iter().find(|c| c.page == page).unwrap().groups);
    // (a switch that the dock or a vertical bar greys out answers 0, so the count is what is asserted for those)
    assert_eq!(on(Page::Layout).len(), 10); // position, size; hide, no room from windows, buttons left, Start left; the links to the buttons' page and the displays'; the glass and its page
    for id in [SIDE, SIZE, AUTOHIDE, GO_BUTTONS, GO_DISPLAYS, GLASS_ON, GO_GLASS] {
        assert!(on(Page::Layout).contains(&id), "{id}");
    }
    // the displays page: all displays, apps on, other bars, then the other monitors' tray (and a switch per display, see below)
    assert_eq!(on(Page::Displays), [SHOW_ALL, APPS_ON, OTHER_BARS, WIN_D, SECOND_START, SECOND_PINS, SECOND_CLOCK, BEHAVIOR + 11]);
    // auto-hide is a choice of three now (Off, Under windows, Always) in place of the switch
    let mut g = gfx();
    let mut p = panel(Page::Layout, 0);
    let h = p.size(&mut g).1;
    assert_eq!(p.items.iter().filter(|it| (AUTOHIDE..AUTOHIDE + 3).contains(&it.id)).count(), 3);
    assert!(p.items.iter().all(|it| it.id != BEHAVIOR), "the old switch is gone");
    // and the page still fits a 900 px screen over its 54 px bar and the 12 px between them (16 more: the notes under the two
    // switches that a dock or a vertical bar greys out)
    assert!(h <= 900.0 - 54.0 - 12.0 + 16.0, "{h}");
    assert_eq!(on(Page::Buttons), (BEHAVIOR + 12..BEHAVIOR + 18).chain([0, RECYCLE, APP_ICON, ICON_GAP, TRAY_PX, CLOCK_SEC, FIT, SHRINK]).collect::<Vec<_>>()); // the buttons and the Recycle Bin, then the app icons' size, the space between them, the tray icons' size, seconds in the clock, the bar's length, and the icons that shrink before "+N"
    assert_eq!(on(Page::Widgets)[..12], [ISLAND, ISLAND_SHAPE, ISLAND_FOLD, ISLAND_MAX, ISLAND_KEEP, ISLAND_DELAY, ISLAND_FULL, GO_CAL, BEHAVIOR + 8, BEHAVIOR + 9, GPU, NET]); // the island; processor, memory, graphics card, network; then the graph
    assert_eq!(on(Page::Widgets).len(), 13);
    assert_eq!(on(Page::Windows), [BEHAVIOR + 4, DRAG_SNAP, TILE, BEHAVIOR + 3, BEHAVIOR + 5, GO_APPBTN, ANIM]);
    assert_eq!(on(Page::AppButtons), [MARK, DISCORD, ATT_DOT, TRAY_DOT, BEHAVIOR + 6, GROUP_CLICK, BEHAVIOR + 18, BEHAVIOR + 19, MIDDLE_NEW]); // + 18: never combine, + 19: End process
    assert_eq!(on(Page::Keys), [ALT_SPACE, 0, 0, 0, BEHAVIOR + 7, GO_SHOT]); // Ctrl+Shift+Esc and Win+V are the installer's, Win+. the bar's own; the capture keys are let go on the Screenshots page (#611)
    assert_eq!(on(Page::System), [0, 0, WIN_I, 0, 0]); // what the installer set up, and what Win+I opens
    assert_eq!(on(Page::Help), [OPEN_LOG, RESTART, GO_RESET]);
    // every page with the rows of v0.8.4 still fits a 900 px screen
    // (the displays and the app buttons have pages of their own: with a switch for each of two displays, and the drag-snap
    // and group-click rows, the layout, widgets and windows pages would not)
    for page in [Page::Layout, Page::Widgets, Page::Windows, Page::Buttons, Page::Displays, Page::AppButtons] {
        let mut p = panel(page, 0);
        let h = p.size(&mut g).1;
        assert!(h <= 900.0 - 54.0 - 12.0 + 16.0, "{page:?} {h}");
    }
}

/// The displays page has a switch for each display, once there are two; one display has none (#691).
#[test]
fn each_display_has_its_switch_once_there_are_two() {
    let two = || {
        vec![
            Display { key: "a".into(), name: "1 · Main".into(), main: true, primary: true, number: 1, on: true },
            Display { key: "b".into(), name: "2 · Side".into(), main: false, primary: false, number: 2, on: false },
        ]
    };
    let rows = |displays: fn() -> Vec<Display>| {
        let mut p = panel(Page::Displays, 0);
        p.displays = displays();
        p.cats().iter().find(|c| c.page == Page::Displays).map(|c| c.groups.iter().flat_map(|g| g.rows.iter()).filter_map(|r| match r { R::Sw { id, label, on, .. } if label.contains("Main") || label.contains("Side") => Some((*id, *on)), _ => None }).collect::<Vec<_>>()).unwrap()
    };
    assert!(rows(Vec::new).is_empty());
    // the main one is greyed (its bar is always there); the other's switch is live only with "all displays" on (the file of the
    // machine this runs on decides that, so only the greyed state is asserted for both)
    let r = rows(two);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0], (0, true));
    assert!(r[1] == (BAR_MON + 1, false) || r[1] == (0, false), "{r:?}");
    // a desk with four displays still has its page on a 900 px screen
    let mut p = panel(Page::Displays, 0);
    p.displays = (0..4).map(|i| Display { key: i.to_string(), name: format!("{i} · Monitor · 2560×1440"), main: i == 2, primary: i == 0, number: i + 1, on: true }).collect();
    // the main bar's row: the primary display and the three others, the one that has the bar picked
    assert!(matches!(p.host_row(), Some(R::Seg { opts, cur: 2, .. }) if opts.len() == 4));
    let h = p.size(&mut gfx()).1;
    assert!(h <= 900.0 - 54.0 - 12.0 + 16.0, "{h}");
}

#[test]
fn the_search_finds_switches_by_page_and_they_switch_where_they_are_found() {
    let mut g = gfx();
    let p = panel(Page::Main, 0);
    // the group's name finds its rows, a key finds its shortcut, a page without switches is a link to it
    assert_eq!(ids(&p.found("alt+tab")), [BEHAVIOR + 3, BEHAVIOR + 5]);
    assert_eq!(ids(&p.found("prtsc")), [BEHAVIOR + 7]);
    assert_eq!(ids(&p.found("v0.5.9")), [GO_UPD]);
    assert!(p.found("no such setting").is_empty());
    // the rows stand under the field with the ids they have on their page
    let mut p = p.typed("Alt+Tab");
    let (_, h) = p.size(&mut g);
    assert_eq!(h, 116.0 + 26.0 + 4.0 + 42.0 + 2.0 + 42.0 + 4.0 + 4.0 + 8.0);
    assert_eq!([150.0, 190.0].map(|y| p.hit(100.0, y)), [Some(BEHAVIOR + 3), Some(BEHAVIOR + 5)]);
    assert_eq!(p.hit(360.0, 86.0), Some(CLEAR));
    // nothing found: the hub does not come back, a line says so
    let mut p = p.typed("no such setting");
    p.size(&mut g);
    assert!(p.items.iter().all(|it| it.id == 0 || it.id == CLEAR));
    assert!(p.escape() && p.query.is_empty() && !p.escape()); // Esc empties the field, the next one closes the panel
}

#[test]
fn a_page_change_resizes_the_panel_and_keeps_its_bottom_against_the_bar() {
    use crate::ui::panel::{Anchor, Popup};
    let mut g = gfx();
    let anchor = Anchor { side: Side::Bottom, button: (10, 846, 50, 886), bar: (0, 846, 1440, 900), screen: (1440, 900), origin: (0, 0) };
    let mut grab = |_x, _y, w: i32, h: i32| Some(vec![0xff10_1010u32; (w * h) as usize]);
    let mut p = Popup::new(&mut g, Box::new(panel(Page::Main, 0)), anchor, 0, &mut grab);
    let shown = p.frame(&mut g, 0);
    let (x, y, w, h) = p.rect();
    assert_eq!((w, h, y + h), (392, 643, 846 - 12)); // 12 above the bar, as the mockup's `bottom: var(--pb)`
    assert_eq!(x, 12);
    // a click on the Colors tile (client coordinates: the room m around the box is in the window)
    p.button(x - shown.win.0 + 100, y - shown.win.1 + 360, Button::Left);
    p.frame(&mut g, 16);
    let (x2, y2, w2, h2) = p.rect();
    assert_eq!((x2, w2, h2), (12, 392, 532));
    assert_eq!(y2 + h2, 846 - 12);
    p.frame(&mut g, 400);
}

#[test]
fn every_page_has_its_own_ids() {
    let mut g = gfx();
    let pages = [Page::Main, Page::Colors, Page::Templates, Page::Lang, Page::Layout, Page::Buttons, Page::Displays, Page::AppButtons, Page::Widgets, Page::Windows, Page::Keys, Page::System, Page::Help, Page::Reset, Page::Upd, Page::Rollback];
    // and the main page with a search that finds rows of every page at once
    for (page, q) in pages.into_iter().map(|p| (p, "")).chain([(Page::Main, "a"), (Page::Main, "o")]) {
        let mut p = panel(page, 2).typed(q);
        p.open = Some(0);
        p.size(&mut g);
        let mut ids: Vec<i32> = p.items.iter().map(|it| it.id).filter(|&i| i != 0).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "{page:?} reuses an id");
        // the colour chips own a range of their own: the opacity segments and the reset row must not fall into it
        for id in ids.iter().filter(|&&i| (CHIP..CHIP + 140).contains(&i)) {
            assert!(matches!(p.items.iter().find(|it| it.id == *id).map(|it| &it.k), Some(K::Chip { .. } | K::ChipReset(_))), "{page:?}: {id}");
        }
    }
}

#[test]
fn words_wrap_at_the_width() {
    let mut g = gfx();
    let mut m = |s: &str, f: Font| g.measure(s, f);
    let lines = wrap(&mut m, "Each release is checked against the WinRust key before it is installed", SMALL, 302.0);
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| m(l, SMALL) <= 302.5));
    assert_eq!(wrap(&mut m, "short", SMALL, 302.0), ["short"]);
    // a text with no spaces breaks between letters
    let cjk = "每个版本在安装之前都会与密钥核对每个版本在安装之前都会与密钥核对每个版本在安装之前都会与密钥核对";
    assert!(wrap(&mut m, cjk, SMALL, 200.0).len() >= 2);
}

#[test]
fn pages_parse_by_name() {
    assert_eq!(Page::parse("rollback"), Some(Page::Rollback));
    assert_eq!(["layout", "buttons", "displays", "apps", "widgets", "windows", "keys", "system", "help"].map(Page::parse), [Page::Layout, Page::Buttons, Page::Displays, Page::AppButtons, Page::Widgets, Page::Windows, Page::Keys, Page::System, Page::Help].map(Some));
    assert_eq!(Page::parse("nope"), None);
    assert_eq!(colorref(0x62a0ea), 0xea_a0_62);
}

/// The "Glass and icons" page: what can not act now is greyed out (the design's disabled rows), the note says why glass is
/// solid, and the page scrolls under its head. (No setting is written here: a test leaves the machine's as they are.)
#[test]
fn the_glass_page_greys_out_what_can_not_act_and_says_why_glass_is_solid() {
    let rows = |on: bool, flat: bool, dock: bool| ids(&SettingsPanel::glass_page(on, flat, dock).groups);
    // off: density, tint, the lit edge and the dock's icon size wait for the glass; the rest can be set beforehand
    assert_eq!(rows(false, false, true), [GLASS_ON + 1, 0, 0, 0, 0, GLASS_FLAG + 2, GLASS_FLAG + 3, DOCK_SEARCH, DOCK_FULL, GLASS_FLAG + 1]);
    // on, on the dock: everything answers; another style has no icon size of its own
    assert_eq!(rows(true, false, true), [GLASS_ON + 1, GLASS_DENSITY, GLASS_TINT, GLASS_FLAG, DOCK_ICON, GLASS_FLAG + 2, GLASS_FLAG + 3, DOCK_SEARCH, DOCK_FULL, GLASS_FLAG + 1]);
    assert_eq!(rows(true, false, false)[4], 0);
    // solid: density and the lit edge have nothing to act on, the tint still colours the plate
    assert_eq!(rows(true, true, true)[..4], [GLASS_ON + 1, 0, GLASS_TINT, 0]);
    // what the layout page's link says
    assert_eq!([(false, false), (true, true)].map(|(on, flat)| SettingsPanel::glass_word(on, flat)), ["Выключено", "Сплошной фон"]);
    assert!(["Прозрачное", "Обычное", "Плотное"].contains(&SettingsPanel::glass_word(true, false)));
    // each reason has its own words; on battery the page's own switch is the reason, and there is no note
    use crate::glass::Why;
    assert_eq!(glass_note(Why::Remote), Some("В удалённом сеансе нет фона, док сплошной"));
    assert!(glass_note(Why::NoTransparency).is_some_and(|s| s.contains("Windows")) && glass_note(Why::Refused).is_some() && glass_note(Why::Battery).is_none());
    assert!(glass_note(Why::NoTransparency) != glass_note(Why::Refused));
    // the page has its preview, is longer than a 900 px screen lets a panel be, and scrolls under its head
    let mut g = gfx();
    let mut p = panel(Page::Glass, 0);
    let h = p.size(&mut g).1;
    assert!(p.items.iter().any(|it| matches!(it.k, K::GlassPreview { .. })));
    assert!(h <= shot_page::TOP + shot_page::VIEW + PAD && p.shot.over > 0.0, "{h}");
    p.wheel(0.0, 0.0, false);
    assert_eq!(p.shot.scroll, 64.0);
    // what has scrolled under the head is not there to click; Back is
    assert_eq!(p.hit(PAD + 10.0, PAD + 10.0), Some(BACK));
    assert_eq!(p.hit(100.0, 60.0), None);
    assert_eq!(Page::parse("glass"), Some(Page::Glass));
    assert_eq!(Page::parse("calendar"), Some(Page::Calendar));
}