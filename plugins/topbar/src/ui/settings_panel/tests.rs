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
    for (page, themes, h) in [(Page::Main, 0, 707.0), (Page::Colors, 0, 532.0), (Page::Templates, 0, 281.0), (Page::Lang, 0, 326.0), (Page::Help, 0, 260.0), (Page::Reset, 0, 230.0), (Page::Rollback, 0, 230.0)] {
        assert_eq!(panel(page, themes).size(&mut g), (392.0, h), "{page:?}");
    }
    // two templates: rows of 48 with a gap replace the empty note (56 + 8); under them the "Follow Windows" group: its title
    // (4 + 15 + 7) and a card of two rows (4 + 44 + 44 + 2)
    assert_eq!(panel(Page::Templates, 2).size(&mut g).1, 281.0 - 64.0 + 97.0 + 26.0 + 94.0);
    // a long list scrolls under the head, the panel no taller than its view
    let mut p = panel(Page::Templates, 30);
    assert_eq!(p.size(&mut g).1, 94.0 + shot_page::VIEW + PAD);
    assert!(p.shot.over > 0.0 && p.hit(PAD + 10.0, PAD + 10.0) == Some(BACK));
    // on a screen of 1080 at 150 % the main page scrolls under its search field, and every page ends above the top
    for (page, top) in [(Page::Main, 110.0), (Page::Layout, shot_page::TOP)] {
        let mut p = panel(page, 0);
        p.fit((1280.0, 720.0));
        assert_eq!(p.size(&mut g).1, 720.0 - AROUND, "{page:?}");
        assert!(p.shot.over > 0.0 && p.hit(100.0, top + 1.0) != Some(CLEAR));
        p.wheel(0.0, 0.0, false);
        assert_eq!(p.shot.scroll, 64.0);
    }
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
}

#[test]
fn a_template_is_renamed_in_its_own_row() {
    let mut g = gfx();
    let mut p = panel(Page::Templates, 2);
    let mut cx = Cx::default();
    p.size(&mut g);
    // the row's three buttons stand at its end; the rest of the row puts the look on
    let r = Rect::new(PAD, 94.0 + 21.0 + 49.0, CW, 48.0);
    let at = |k| (tpl_act(r, k).cx(), tpl_act(r, k).cy());
    assert_eq!([at(0), at(1), at(2), (100.0, r.cy())].map(|(x, y)| p.hit(x, y)), [Some(TPL_ACT + 3), Some(TPL_ACT + 4), Some(TPL_ACT + 5), Some(TEMPLATE + 1)]);
    assert_eq!(at(2).0, 384.0 - 8.0 - 14.0);
    p.click(TPL_ACT + 3, Button::Left, &mut cx);
    assert!(p.typing());
    p.text('\u{7f}', &mut cx);
    "Evening".chars().for_each(|ch| p.text(ch, &mut cx));
    p.text('\u{8}', &mut cx);
    p.size(&mut g);
    assert!(p.items.iter().any(|it| it.id == NAME_FIELD && matches!(&it.k, K::Name(s) if s == "Evenin")));
    // Esc drops what was typed, and the panel stays
    assert!(p.escape() && !p.typing() && p.themes[1].name == "T1");
}

#[test]
fn a_template_goes_with_the_second_click_on_its_bin() {
    let mut p = panel(Page::Templates, 3);
    let mut cx = Cx::default();
    let bin = |n: i32| TPL_ACT + 3 * n + 2;
    p.click(bin(1), Button::Left, &mut cx);
    assert_eq!(p.arm, Some((1, None)));
    assert!(p.tip(bin(1)).is_none(), "nothing is laid out yet");
    p.size(&mut gfx());
    assert_ne!(p.tip(bin(1)).map(|t| t.0), p.tip(bin(0)).map(|t| t.0), "it says what the next click does");
    // another one's bin takes the question over, any other click and Esc drop it
    p.click(bin(2), Button::Left, &mut cx);
    assert_eq!(p.arm, Some((2, None)));
    assert!(p.escape() && p.arm.is_none());
    p.click(bin(2), Button::Left, &mut cx);
    p.click(TPL_ACT, Button::Left, &mut cx); // renaming the first
    assert!(p.arm.is_none() && p.themes.len() == 3);
}

#[test]
fn the_main_page_answers_hits_and_keys() {
    let mut g = gfx();
    let mut p = panel(Page::Main, 0);
    p.size(&mut g);
    // the tiles: two columns of 183 with 6 between, rows of 58 with 6 between, from y 335; the first row is Colors, Templates
    assert_eq!([(11.0, 336.0), (192.0, 392.0), (200.0, 350.0)].map(|(x, y)| p.hit(x, y)), [Some(GO_COLORS), Some(GO_COLORS), Some(GO_TEMPLATES)]);
    assert_eq!(p.hit(196.0, 350.0), None); // between the columns
    let grid = [[GO_COLORS, GO_TEMPLATES], [GO_LAYOUT, GO_DISPLAYS], [GO_APPBTN, GO_WIDGETS], [GO_WINDOWS, GO_KEYS], [GO_SYSTEM, GO_LANG]];
    for (row, ids) in grid.into_iter().enumerate() {
        assert_eq!([100.0, 290.0].map(|x| p.hit(x, 360.0 + row as f32 * 64.0)), ids.map(Some), "row {row}");
    }
    // under them Updates and Troubleshooting share the row
    assert_eq!([20.0, 370.0].map(|x| p.hit(x, 676.0)), [Some(GO_UPD), Some(GO_HELP)]);
    // Displays and App buttons are links of other pages too: Back goes where the click was
    let mut cx = Cx::default();
    for (go, way) in [(GO_LAYOUT, false), (GO_DISPLAYS, true)] {
        p.click(go, Button::Left, &mut cx);
        if way {
            p.click(BACK, Button::Left, &mut cx);
            assert_eq!(p.page, Page::Layout);
            p.click(BACK, Button::Left, &mut cx);
        }
    }
    p.click(GO_DISPLAYS, Button::Left, &mut cx);
    p.click(BACK, Button::Left, &mut cx);
    assert_eq!(p.page, Page::Main);
    p.size(&mut g);
    assert_eq!(p.hit(100.0, 150.0), Some(THEME)); // the first theme card
    assert_eq!(p.hit(100.0, 324.5), None); // the rule
    assert_eq!(p.hit(100.0, 86.0), Some(SEARCH_FIELD)); // the search field focuses when clicked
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
    let mut p = panel(Page::Main, 0);
    p.displays = two();
    let cats = p.cats();
    assert_eq!(cats.iter().map(|c| c.page).collect::<Vec<_>>(), [Page::Layout, Page::Displays, Page::AppButtons, Page::Widgets, Page::Windows, Page::Keys, Page::System, Page::Help, Page::Buttons, Page::Glass]);
    let on = |page: Page| ids(&cats.iter().find(|c| c.page == page).unwrap().groups);
    // (a switch that the dock or a vertical bar greys out answers 0, so the count is what is asserted for those)
    assert_eq!(on(Page::Layout).len(), 14); // position, size; hide, no room from windows, buttons left, Start left, Start's size and Windows' folders in it; the links to the buttons' page and the displays'; the length, the icons that shrink; the glass and its page
    for id in [SIDE, SIZE, AUTOHIDE, START_SIZE, START_FOLD, GO_BUTTONS, GO_DISPLAYS, GLASS_ON, GO_GLASS] {
        assert!(on(Page::Layout).contains(&id), "{id}");
    }
    // the displays page: where the main bar is, all displays, apps on, other bars, then what the other monitors have and a switch
    // per display (the rows about the other bars are greyed while there is no other bar, so only what stands always is asserted)
    let d = on(Page::Displays);
    assert_eq!((d.len(), &d[..2], d[4]), (11, &[BAR_HOST, SHOW_ALL][..], WIN_D));
    // auto-hide is a choice of three now (Off, Under windows, Always) in place of the switch
    let mut g = gfx();
    let mut p = panel(Page::Layout, 0);
    let h = p.size(&mut g).1;
    assert_eq!(p.items.iter().filter(|it| (AUTOHIDE..AUTOHIDE + 3).contains(&it.id)).count(), 3);
    assert!(p.items.iter().all(|it| it.id != BEHAVIOR), "the old switch is gone");
    // and the page still fits a 900 px screen over its 54 px bar and the 12 px between them (16 more: the notes under the two
    // switches that a dock or a vertical bar greys out)
    assert!(h <= 900.0 - 54.0 - 12.0 + 16.0, "{h}");
    assert_eq!(on(Page::Buttons), (BEHAVIOR + 12..BEHAVIOR + 15).chain([SHOW_TRAY]).chain(BEHAVIOR + 15..BEHAVIOR + 18).chain([0, RECYCLE, APP_ICON, ICON_GAP, TRAY_PX, CLOCK_SEC]).collect::<Vec<_>>()); // the buttons and the Recycle Bin, then the app icons' size, the space between them, the tray icons' size, seconds in the clock
    assert_eq!(on(Page::Widgets)[..14], [ISLAND, ISLAND_SHAPE, ISLAND_FOLD, ISLAND_MAX, ISLAND_PC, ISLAND_DELAY, ISLAND_FULL, ISLAND_KEEP, GO_CAL, DEV_BATTERY, BEHAVIOR + 8, BEHAVIOR + 9, GPU, NET]); // the island; processor, memory, graphics card, network; then the graph
    assert_eq!(on(Page::Widgets).len(), 15);
    assert_eq!(on(Page::Windows), [BEHAVIOR + 4, DRAG_SNAP, TILE, BEHAVIOR + 3, BEHAVIOR + 5, GO_APPBTN, ANIM]);
    assert_eq!(on(Page::AppButtons), [MARK, DISCORD, ATT_DOT, TRAY_DOT, GROUP_CLICK, BEHAVIOR + 6, MIDDLE_NEW, BEHAVIOR + 18, BEHAVIOR + 19]); // + 18: never combine, + 19: End process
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

/// The shortcuts page prints the combinations of the settings' Shortcuts page, and an action without one is off.
#[test]
fn the_shortcuts_page_shows_the_keys_as_they_are_now() {
    let rows = |p: &mut SettingsPanel| -> Vec<(String, bool)> {
        p.size(&mut gfx());
        p.items.iter().filter_map(|it| if let K::Switch { kbd, on, .. } = &it.k { Some((kbd.join("+"), *on)) } else { None }).collect()
    };
    let caps = |r: &[(String, bool)]| r.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    let mut p = panel(Page::Keys, 0);
    assert_eq!(caps(&rows(&mut p)), ["Alt+Space", "Ctrl+Shift+Esc", "Win+V", "Win+.", "PrtSc"]);
    let mut p = panel(Page::Keys, 0).with_keys("search=Win+Q\nclip=Ctrl+Alt+V\nemoji=none\nscreen=none");
    let r = rows(&mut p);
    assert_eq!(caps(&r), ["Win+Q", "Ctrl+Shift+Esc", "Ctrl+Alt+V", "\u{2014}", "\u{2014}"]);
    assert_eq!((r[0].1, r[3].1), (true, false));
    // the search is switched off, and on again with the combination the bar gives it
    p.click(ALT_SPACE, Button::Left, &mut Cx::default());
    assert_eq!(rows(&mut p)[0], ("Alt+Space".into(), false));
    p.click(ALT_SPACE, Button::Left, &mut Cx::default());
    assert_eq!(rows(&mut p)[0], ("Alt+Space".into(), true));
}

fn two() -> Vec<Display> {
    vec![
        Display { key: "a".into(), name: "1 · Main".into(), main: true, primary: true, number: 1, size: (2560, 1440), on: true },
        Display { key: "b".into(), name: "2 · Side".into(), main: false, primary: false, number: 2, size: (1920, 1080), on: false },
    ]
}

/// The displays page has a switch for each display, once there are two; one display has none (#691).
#[test]
fn each_display_has_its_switch_once_there_are_two() {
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
    p.displays = (0..4).map(|i| Display { key: i.to_string(), name: format!("{i} · Monitor · 2560×1440"), main: i == 2, primary: i == 0, number: i + 1, size: (2560, 1440), on: true }).collect();
    // the main bar's row: the primary display and the three others, the one that has the bar picked
    assert!(matches!(p.host_row(), Some(R::Seg { opts, cur: 2, .. }) if opts.len() == 4));
    let h = p.size(&mut gfx()).1;
    assert!(h <= 900.0 - 54.0 - 12.0 + 16.0, "{h}");
    // their pictures stand side by side in the card, the main bar's is not clicked, and the words under each one are its own too
    let pics: Vec<&Item> = p.items.iter().filter(|it| matches!(it.k, K::Mon { .. })).collect();
    assert_eq!(pics.iter().map(|it| it.id).collect::<Vec<_>>(), [MON_PIC, MON_PIC + 1, 0, MON_PIC + 3]);
    assert!(pics.windows(2).all(|w| w[0].r.x + w[0].r.w <= w[1].r.x) && pics[0].r.x >= PAD && pics[3].r.x + pics[3].r.w <= PAD + CW);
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
    assert!(p.items.iter().all(|it| it.id == 0 || it.id == CLEAR || it.id == SEARCH_FIELD));
    assert!(p.escape() && p.query.is_empty() && !p.escape()); // Esc empties the field, the next one closes the panel
}

#[test]
fn the_search_field_focuses_on_click_and_supports_select_all_and_keywords() {
    let mut g = gfx();
    let mut p = panel(Page::Main, 0);
    let mut cx = Cx::default();
    p.size(&mut g);
    assert_eq!(p.pulse(), 0);
    p.click(SEARCH_FIELD, Button::Left, &mut cx);
    assert!(p.search_focus && p.pulse() == 106);
    t!("непрозрачность", "opacity", ja: "不透明度", pt: "opacidade", zh: "不透明度").chars().for_each(|ch| p.text(ch, &mut cx));
    assert_eq!(ids(&p.found(&p.query)), [GO_COLORS]);
    assert!(ids(&p.found(t!("внешний вид", "appearance", ja: "外観", pt: "aparência", zh: "外观"))).contains(&GO_TEMPLATES));
    p.text('\u{1}', &mut cx); // Ctrl+A
    assert!(p.search_all);
    p.text('x', &mut cx);
    assert_eq!(p.query, "x");
    p.click(CLEAR, Button::Left, &mut cx);
    assert!(p.query.is_empty() && p.search_focus && p.pulse() == 106);
    p.click(THEME, Button::Left, &mut cx);
    assert!(!p.search_focus && p.pulse() == 0);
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
    assert_eq!((w, h, y + h), (392, 707, 846 - 12)); // 12 above the bar, as the mockup's `bottom: var(--pb)`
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

// ------------------------------------------------------------------------------------------------------------------
// ids

/// Every id and id range of the panel and its pages: (name, first, how many). A test reads the sources for constants this
/// list does not know.
fn id_ranges() -> Vec<(&'static str, i32, usize)> {
    let mut v: Vec<(&str, i32, usize)> = Vec::new();
    macro_rules! r {
        ($($name:literal $id:expr, $n:expr;)+) => { $(v.push(($name, $id, $n));)+ };
    }
    r! {
        "BACK" BACK, 1; "THEME" THEME, style::ALL.len(); "ACCENT" ACCENT, Accent::ALL.len();
        "GO_COLORS" GO_COLORS, 1; "GO_TEMPLATES" GO_TEMPLATES, 1; "GO_LANG" GO_LANG, 1; "GO_LAYOUT" GO_LAYOUT, 1; "TILE" TILE, 1;
        "GO_WIDGETS" GO_WIDGETS, 1; "GO_UPD" GO_UPD, 1; "GO_RESET" GO_RESET, 1; "GO_WINDOWS" GO_WINDOWS, 1; "GO_KEYS" GO_KEYS, 1;
        "GO_SYSTEM" GO_SYSTEM, 1; "GO_HELP" GO_HELP, 1; "CLEAR" CLEAR, 1; "GO_BUTTONS" GO_BUTTONS, 1; "GO_DISPLAYS" GO_DISPLAYS, 1;
        "GO_APPBTN" GO_APPBTN, 1; "GO_SHOT" GO_SHOT, 1; "GO_GLASS" GO_GLASS, 1; "GO_CAL" GO_CAL, 1; "SEARCH_FIELD" SEARCH_FIELD, 1;
        "GLASS_ON" GLASS_ON, 2; "GLASS_FLAG" GLASS_FLAG, 4; "GLASS_DENSITY" GLASS_DENSITY, style::GlassDensity::ALL.len();
        "GLASS_TINT" GLASS_TINT, style::GlassTint::ALL.len(); "DOCK_ICON" DOCK_ICON, style::DockIcon::ALL.len();
        "DOCK_SEARCH" DOCK_SEARCH, style::DockSearch::ALL.len(); "DOCK_FULL" DOCK_FULL, style::DockFull::ALL.len();
        "COLOR_ROW" COLOR_ROW, 7; "CHIP" CHIP, 140; "OPACITY" OPACITY, OPACITIES.len(); "RESET_COLORS" RESET_COLORS, 1;
        "TEMPLATE" TEMPLATE, MAX_TEMPLATES; "TPL_ACT" TPL_ACT, 3 * MAX_TEMPLATES; "SAVE" SAVE, 1; "FOLLOW" FOLLOW, 1; "FOLLOW_DARK" FOLLOW_DARK, 1;
        "FIXED" FIXED, 1; "IMPORT" IMPORT, 1; "MON_PIC" MON_PIC, 8; "SHOW_TRAY" SHOW_TRAY, 1; "START_SIZE" START_SIZE, 2; "START_FOLD" START_FOLD, 1; "NAME_FIELD" NAME_FIELD, 1; "LANG" LANG, 5;
        "SIDE" SIDE, 3; "SIZE" SIZE, style::BAR_SIZES.len(); "APPEARANCE" APPEARANCE, ModePref::ALL.len();
        "BEHAVIOR" BEHAVIOR, SWITCHES as usize; "SHOW_ALL" SHOW_ALL, 1; "APPS_ON" APPS_ON, 2; "OTHER_BARS" OTHER_BARS, 2;
        "APP_ICON" APP_ICON, style::APP_ICON_SIZES.len(); "AUTOHIDE" AUTOHIDE, style::AutoHide::ALL.len(); "ISLAND" ISLAND, 1;
        "ISLAND_FOLD" ISLAND_FOLD, 1; "ISLAND_SHAPE" ISLAND_SHAPE, 2; "CAPTURE_KEYS" CAPTURE_KEYS, 1; "CANCEL" CANCEL, 1; "YES" YES, 1;
        "ANIM" ANIM, Anim::ALL.len(); "MARK" MARK, style::Mark::ALL.len(); "DISCORD" DISCORD, 1; "ATT_DOT" ATT_DOT, 1; "NET" NET, 1;
        "ISLAND_KEEP" ISLAND_KEEP, 1; "FIT" FIT, 1; "GPU" GPU, 1; "SHRINK" SHRINK, 1; "RECYCLE" RECYCLE, 1; "CLOCK_SEC" CLOCK_SEC, 1;
        "DRAG_SNAP" DRAG_SNAP, 1; "ICON_GAP" ICON_GAP, style::ICON_GAPS.len(); "TRAY_PX" TRAY_PX, style::TRAY_ICON_SIZES.len();
        "GROUP_CLICK" GROUP_CLICK, style::GroupClick::ALL.len(); "BAR_MON" BAR_MON, 8; "ISLAND_MAX" ISLAND_MAX, style::IslandMax::ALL.len();
        "ALT_SPACE" ALT_SPACE, 1; "MIDDLE_NEW" MIDDLE_NEW, 1; "HIBERNATE" HIBERNATE, 1; "WIN_I" WIN_I, 2; "WIN_D" WIN_D, 2;
        "SECOND_START" SECOND_START, 1; "SECOND_PINS" SECOND_PINS, 1; "SECOND_CLOCK" SECOND_CLOCK, 1; "TRAY_DOT" TRAY_DOT, 1;
        "ISLAND_DELAY" ISLAND_DELAY, style::IslandDelay::ALL.len(); "ISLAND_FULL" ISLAND_FULL, 1; "ISLAND_PC" ISLAND_PC, 1; "DEV_BATTERY" DEV_BATTERY, style::DeviceBattery::ALL.len(); "BAR_OVER" BAR_OVER, 1; "BAR_HOST" BAR_HOST, 6;
        "OPEN_LOG" OPEN_LOG, 1; "RESTART" RESTART, 1; "CHECK_NOW" CHECK_NOW, 1; "AUTO_UPDATE" AUTO_UPDATE, 1; "REMOVE" REMOVE, 1;
        "UNDO" UNDO, 1; "REMOVE_YES" REMOVE_YES, 1; "PREVIEW" PREVIEW, 1;
        "shot::KEY" shot_page::KEY, 1; "shot::ALWAYS" shot_page::ALWAYS, 1; "shot::CLIP" shot_page::CLIP, 1; "shot::FILE_ON" shot_page::FILE_ON, 1;
        "shot::OPEN" shot_page::OPEN, 1; "shot::CHANGE" shot_page::CHANGE, 1; "shot::NAME" shot_page::NAME, 1; "shot::UPLOAD" shot_page::UPLOAD, 1;
        "shot::EDIT" shot_page::EDIT, 1; "shot::EDIT_LINK" shot_page::EDIT_LINK, 1; "shot::TOKEN" shot_page::TOKEN, shot_page::TOKENS.len();
        "shot::FMT" shot_page::FMT, 3; "shot::QUALITY" shot_page::QUALITY, crate::shotcfg::QUALITIES.len();
        "cal::ADD" cal_page::ADD, 1; "cal::SYNC" cal_page::SYNC, 1; "cal::EVERY" cal_page::EVERY, 3; "cal::PROV" cal_page::PROV, 4;
        "cal::NAME" cal_page::NAME, 1; "cal::URL" cal_page::URL, 1; "cal::PEEK" cal_page::PEEK, 1; "cal::PASTE" cal_page::PASTE, 1;
        "cal::CANCEL" cal_page::CANCEL, 1; "cal::OK" cal_page::OK, 1; "cal::SWATCH" cal_page::SWATCH, crate::calendars::COLORS.len();
        "cal::ROW" cal_page::ROW, 4 * crate::calendars::MAX_CALS;
    }
    v
}

#[test]
fn no_two_ids_of_the_panel_and_its_pages_overlap() {
    let mut v = id_ranges();
    // every `const NAME: i32` of the sources is in the list (but a count of switches and the end of the calendars' range)
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
    for (prefix, file) in [("", "settings_panel.rs"), ("shot::", "settings_panel/shot_page.rs"), ("cal::", "settings_panel/cal_page.rs"), ("", "settings_panel/paint.rs")] {
        for line in std::fs::read_to_string(dir.join(file)).unwrap().lines() {
            let line = line.strip_prefix("pub(super) ").or_else(|| line.strip_prefix("pub(crate) ")).unwrap_or(line);
            let Some((name, rest)) = line.strip_prefix("const ").and_then(|l| l.split_once(':')) else { continue };
            if rest.trim_start().starts_with("i32 ") {
                let name = format!("{prefix}{name}");
                assert!(v.iter().any(|r| r.0 == name) || ["SWITCHES", "cal::END"].contains(&name.as_str()), "{name} is not in id_ranges()");
            }
        }
    }
    v.sort_by_key(|r| r.1);
    let clashes: Vec<String> = v.iter().enumerate().flat_map(|(i, a)| v[i + 1..].iter().take_while(move |b| b.1 < a.1 + a.2 as i32).map(move |b| format!("{} / {}", a.0, b.0))).collect();
    assert!(clashes.is_empty(), "{clashes:?}");
}

/// The settings files a click on `id` may write: the row's own and nothing else's (the rows of the Screenshots and Calendars
/// pages keep theirs elsewhere, so none of these).
fn own(id: i32) -> &'static [&'static str] {
    const LOOK: &[&str] = &["style.txt", "colors.txt", "bar-opacity.txt", "accent.txt", "follow-looks.txt"];
    let table: &[(i32, usize, &[&str])] = &[
        (THEME, 3, &["style.txt", "follow-looks.txt"]), (ACCENT, 5, &["accent.txt", "colors.txt"]), (APPEARANCE, 3, &["mode.txt"]),
        (GLASS_ON, 2, &["glass.txt"]), (GLASS_FLAG, 1, &["glass-rim.txt"]), (GLASS_FLAG + 1, 1, &["glass-battery.txt"]),
        (GLASS_FLAG + 2, 1, &["dock-lift.txt"]), (GLASS_FLAG + 3, 1, &["dock-label.txt"]), (GLASS_DENSITY, 3, &["glass-density.txt"]),
        (GLASS_TINT, 3, &["glass-tint.txt"]), (DOCK_ICON, 4, &["dock-icon.txt"]), (DOCK_SEARCH, 3, &["dock-search.txt"]),
        (DOCK_FULL, 3, &["dock-full.txt"]), (CHIP, 140, &["colors.txt"]), (OPACITY, 7, &["bar-opacity.txt"]),
        (RESET_COLORS, 1, &["colors.txt", "bar-opacity.txt"]), (TEMPLATE, MAX_TEMPLATES, LOOK), (SAVE, 1, &["themes.txt"]),
        (FOLLOW, 2, LOOK), (FIXED, 1, LOOK), (LANG, 5, &["lang.txt"]), (SIDE, 3, &["side.txt"]), (SIZE, 4, &["bar-size.txt"]),
        (BEHAVIOR + 1, 1, &["align-left.txt"]), (BEHAVIOR + 2, 1, &["start-left.txt"]), (BEHAVIOR + 3, 1, &["alttab-monitor.txt"]),
        (BEHAVIOR + 4, 1, &["topbar-stick.txt"]), (BEHAVIOR + 5, 1, &["alttab-hover.txt"]), (BEHAVIOR + 6, 1, &["preview-click.txt"]),
        (BEHAVIOR + 7, 1, &["prtsc-region.txt"]), (BEHAVIOR + 8, 1, &["widget-cpu.txt"]), (BEHAVIOR + 9, 1, &["widget-ram.txt"]),
        (BEHAVIOR + 10, 1, &["widget-graph.txt"]), (BEHAVIOR + 11, 1, &["second-tray.txt", "tray-other-monitors.txt"]),
        (BEHAVIOR + 12, 1, &["show-gear.txt"]), (BEHAVIOR + 13, 1, &["show-search.txt"]), (BEHAVIOR + 14, 1, &["show-taskview.txt"]),
        (BEHAVIOR + 15, 1, &["show-input-language.txt"]), (BEHAVIOR + 16, 1, &["show-restart.txt"]), (BEHAVIOR + 17, 1, &["show-shutdown.txt"]),
        (BEHAVIOR + 18, 1, &["never-combine.txt"]), (BEHAVIOR + 19, 1, &["show-kill.txt"]), (SHOW_ALL, 1, &["all-bars.txt"]),
        (APPS_ON, 2, &["apps-on.txt"]), (OTHER_BARS, 2, &["other-bars.txt"]), (APP_ICON, 6, &["app-icon.txt"]),
        (AUTOHIDE, 3, &["autohide.txt"]), (ISLAND, 1, &["island.txt"]), (ISLAND_FOLD, 1, &["island-thin.txt"]),
        (ISLAND_SHAPE, 2, &["island-notch.txt"]), (CAPTURE_KEYS, 1, &["capture-keys.txt"]), (ANIM, 3, &["anim.txt"]), (MARK, 3, &["mark.txt"]),
        (DISCORD, 1, &["discord-count.txt"]), (ATT_DOT, 1, &["attention-dot.txt"]), (NET, 1, &["widget-net.txt"]),
        (ISLAND_KEEP, 1, &["island-keep.txt"]), (FIT, 1, &["fit-content.txt"]), (GPU, 1, &["widget-gpu.txt"]),
        (SHRINK, 1, &["shrink-icons.txt"]), (RECYCLE, 1, &["show-recycle.txt"]), (CLOCK_SEC, 1, &["clock-seconds.txt"]),
        (DRAG_SNAP, 1, &["topbar-no-drag-snap.txt"]), (ICON_GAP, 5, &["icon-gap.txt"]), (TRAY_PX, 5, &["tray-icon.txt"]),
        (GROUP_CLICK, 3, &["group-click.txt"]), (BAR_MON, 8, &["topbar-hidden-monitors.txt"]), (ISLAND_MAX, 3, &["island-max.txt"]),
        (MIDDLE_NEW, 1, &["middle-new.txt"]), (HIBERNATE, 1, &["show-hibernate.txt"]), (WIN_I, 2, &["win-i-windows.txt"]),
        (WIN_D, 2, &["win-d-primary.txt"]), (SECOND_START, 1, &["second-start.txt"]), (SECOND_PINS, 1, &["second-pins.txt"]),
        (SECOND_CLOCK, 1, &["second-clock.txt"]), (TRAY_DOT, 1, &["tray-dot.txt"]), (ISLAND_DELAY, 3, &["island-delay.txt"]),
        (ISLAND_FULL, 1, &["island-full.txt"]), (ISLAND_PC, 1, &["island-pc.txt"]), (DEV_BATTERY, 3, &["device-battery.txt"]), (BAR_OVER, 1, &["bar-over.txt"]), (BAR_HOST, 6, &["topbar-bar-monitor.txt"]),
        (MON_PIC, 8, &["topbar-hidden-monitors.txt"]), (SHOW_TRAY, 1, &["show-tray.txt"]), (START_SIZE, 2, &["start-compact.txt"]), (START_FOLD, 1, &["start-folders.txt"]),
    ];
    table.iter().find(|(first, n, _)| (*first..*first + *n as i32).contains(&id)).map_or(&[], |r| r.2)
}

/// Every file under `dir`, by name; with `remove` they go.
fn files(dir: &std::path::Path, remove: bool) -> Vec<String> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            v.extend(files(&e.path(), remove));
        } else {
            v.push(e.file_name().to_string_lossy().into_owned());
            if remove {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    v
}

fn opened(mut p: SettingsPanel, row: usize) -> SettingsPanel {
    p.open = Some(row);
    p
}

#[test]
fn every_row_of_every_page_changes_only_its_own_setting() {
    const CHILD: &str = "WINRUST_CLICK_TEST";
    let Some(dir) = std::env::var_os(CHILD).map(std::path::PathBuf::from) else {
        // settings are files: the clicks run in a process of their own, whose folders are a temporary one
        let dir = std::env::temp_dir().join(format!("winrust-clicks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("{}::every_row_of_every_page_changes_only_its_own_setting", module_path!().split_once("::").unwrap().1);
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--nocapture"])
            .env(CHILD, &dir).env("ProgramData", &dir).env("APPDATA", &dir).env("LOCALAPPDATA", &dir).env_remove("WINRUST_STYLE")
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
        return;
    };
    assert!(winrust_common::data_file("x").is_some_and(|f| f.starts_with(&dir)), "not the machine's settings");
    style::quiet(); // (and the desktop is not told of thousands of changes)
    let info = || Info {
        version: "0.5.9".into(),
        auto: || Some(true),
        act: |_| {},
        system: || System { shell: true, tray: Some(true), search_key: true, taskmgr_key: true, clipboard: true, hibernate: true, wsearch_off: Some(false), taskbar_hidden: false, ..System::default() },
        wallpaper: String::new,
        displays: || vec![Display { key: "a".into(), name: "1".into(), main: true, primary: true, number: 1, size: (2560, 1440), on: true }, Display { key: "b".into(), name: "2".into(), main: false, primary: false, number: 2, size: (1920, 1080), on: true }],
        glass: || None,
    };
    // what greys rows out or not: everything off, and then the glass, the island, the dock and the same bar everywhere
    let base = |on: bool| {
        style::set_side(Side::Bottom);
        style::set_bar_on_all_displays(true);
        style::GLASS.set(on);
        style::ISLAND.set(on);
        style::set_style(if on { Style::Dock } else { Style::Classic });
        style::set_other_bars(if on { style::OtherBars::Same } else { style::OtherBars::Win11 });
    };
    type Setup = fn(SettingsPanel) -> SettingsPanel;
    let plain: Setup = |p| p;
    let mut pages: Vec<(Page, Setup)> = [Page::Main, Page::Colors, Page::Templates, Page::Lang, Page::Layout, Page::Buttons, Page::Displays, Page::Glass, Page::Calendar, Page::AppButtons, Page::Widgets, Page::Windows, Page::Keys, Page::Shot, Page::System, Page::Help, Page::Reset, Page::Upd, Page::Rollback].map(|p| (p, plain)).into();
    pages.push((Page::Main, |p| p.typed("a")));
    pages.push((Page::Templates, |mut p| {
        p.arm = Some((1, None));
        p
    }));
    pages.push((Page::Templates, |p| p.renaming(0, "x")));
    pages.push((Page::Calendar, |p| p.with_cal("form")));
    pages.push((Page::Shot, |p| p.with_shot("format = jpg\r\nupload = 1\r\n", (true, true, false), "", None)));
    let colors: [Setup; 7] = [|p| opened(p, 0), |p| opened(p, 1), |p| opened(p, 2), |p| opened(p, 3), |p| opened(p, 4), |p| opened(p, 5), |p| opened(p, 6)];
    pages.extend(colors.map(|s| (Page::Colors, s)));
    let mut g = gfx();
    let ranges = id_ranges();
    let mut wrong: Vec<String> = Vec::new();
    for on in [false, true] {
        for (n, (page, setup)) in pages.iter().enumerate() {
            let make = |g: &mut Gfx| {
                base(on);
                let mut p = setup(SettingsPanel::new(info(), panel(*page, 2).themes.clone(), *page).following("", ""));
                p.size(g);
                p
            };
            let mut ids: Vec<i32> = make(&mut g).items.iter().map(|it| it.id).filter(|&i| i != 0).collect();
            ids.dedup();
            for id in ids {
                assert!(ranges.iter().any(|r| (r.1..r.1 + r.2 as i32).contains(&id)), "{page:?}: {id} is in no range");
                // (Reset everything writes everything; Paste would read this machine's clipboard)
                if id == YES || *page == Page::Calendar && id == cal_page::PASTE {
                    continue;
                }
                let mut p = make(&mut g);
                let before = p.shot.mem.clone().unwrap_or_default();
                files(&dir, true);
                // (the templates the rows show are the saved ones: what follows Windows looks them up)
                style::save_themes(&p.themes);
                let themes = winrust_common::data_file("themes.txt").unwrap();
                let saved = std::fs::read(&themes).unwrap();
                // (the bin of a template that was asked about deletes it)
                let del = p.arm.is_some() && id == TPL_ACT + 3 + 2;
                let own: &[&str] = if del { &["themes.txt", "follow-looks.txt"] } else { own(id) };
                // (a field that loses the focus keeps what was typed)
                if p.ren.is_some() && id != NAME_FIELD {
                    continue;
                }
                p.click(id, Button::Left, &mut Cx::default());
                let mut wrote = files(&dir, false);
                wrote.retain(|f| f != "themes.txt" || std::fs::read(&themes).is_ok_and(|now| now != saved));
                if wrote.iter().any(|f| !own.contains(&f.as_str())) {
                    wrong.push(format!("{page:?}#{n} on={on} id {id} wrote {wrote:?}, its own: {own:?}"));
                }
                // a switch or a choice does write (but a choice of the default, which is a file that goes)
                if wrote.is_empty() && !own.is_empty() && ![BAR_HOST, RESET_COLORS, FIXED].contains(&id) && !((CHIP..CHIP + 140).contains(&id) && (id - CHIP) % 20 == 12) {
                    wrong.push(format!("{page:?}#{n} on={on} id {id} wrote nothing, its own: {own:?}"));
                }
                if *page == Page::Shot {
                    let after = p.shot.mem.clone().unwrap_or_default();
                    let keys: Vec<&str> = after.lines().filter(|l| !before.lines().any(|b| b == *l)).map(|l| l.split(" = ").next().unwrap_or(l)).collect();
                    let key = match id {
                        shot_page::ALWAYS => "always",
                        shot_page::CLIP => "clipboard",
                        shot_page::FILE_ON => "file",
                        shot_page::UPLOAD => "upload",
                        i if (shot_page::TOKEN..shot_page::TOKEN + 7).contains(&i) => "name",
                        i if (shot_page::FMT..shot_page::FMT + 3).contains(&i) => "format",
                        i if (shot_page::QUALITY..shot_page::QUALITY + 6).contains(&i) => "quality",
                        _ => "",
                    };
                    // (a choice that is chosen already may change nothing)
                    if keys.iter().any(|k| *k != key) || keys.is_empty() && !key.is_empty() && !before.contains(&format!("{key} = ")) {
                        wrong.push(format!("Shot#{n} on={on} id {id} changed {keys:?}, its own: {key:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}