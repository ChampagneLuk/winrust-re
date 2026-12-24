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

/// Every page of the panel.
const PAGES: [Page; 19] = [
    Page::Look, Page::Glass, Page::Templates, Page::Layout, Page::Items, Page::AppButtons, Page::Displays, Page::Start, Page::Island, Page::Windows, Page::Keys, Page::Shot, Page::System,
    Page::Lang, Page::Upd, Page::Help, Page::Reset, Page::Rollback, Page::Calendar,
];

fn click(p: &mut SettingsPanel, g: &mut Gfx, id: i32) {
    p.click(id, Button::Left, &mut Cx::default());
    p.size(g);
}

fn has(p: &SettingsPanel, id: i32) -> bool {
    p.items.iter().any(|it| it.id == id)
}

fn at(p: &SettingsPanel, id: i32) -> Rect {
    p.items.iter().find(|it| it.id == id).unwrap_or_else(|| panic!("no item {id} on {:?}", p.page)).r
}

/// The section that is lit in the column.
fn lit_section(p: &SettingsPanel) -> Option<i32> {
    p.items.iter().find(|it| matches!(it.k, K::Nav { on: true, .. } | K::About { on: true, .. })).map(|it| it.id - SECT)
}

fn head_title(p: &SettingsPanel) -> &'static str {
    p.items.iter().find_map(|it| if let K::Head { title, .. } = it.k { Some(title) } else { None }).unwrap()
}

// ------------------------------------------------------------------------------------------------------------------
// the window: its size, the bar beside it, a low screen

#[test]
fn the_window_keeps_its_size_and_its_place_by_the_bar_on_every_page() {
    use crate::ui::panel::{Anchor, Popup};
    let mut g = gfx();
    // the bar at the bottom, on the left and on the right of a 1440 × 900 screen: the panel stands 12 px off it, in its corner
    let bars = [(Side::Bottom, (10, 846, 50, 886), (0, 846, 1440, 900)), (Side::Left, (7, 10, 47, 50), (0, 0, 54, 900)), (Side::Right, (1393, 10, 1433, 50), (1386, 0, 1440, 900))];
    for (side, button, bar) in bars {
        let anchor = Anchor { side, button, bar, screen: (1440, 900), origin: (0, 0) };
        let mut grab = |_x, _y, w: i32, h: i32| Some(vec![0xff10_1010u32; (w * h) as usize]);
        let mut p = Popup::new(&mut g, Box::new(panel(Page::Look, 0)), anchor, 0, &mut grab);
        let shown = p.frame(&mut g, 0);
        let (x, y, w, h) = p.rect();
        assert_eq!((w, h), (848, 640), "{side:?}");
        assert!(y >= 0 && y + h <= 900 && x >= 0 && x + w <= 1440, "{side:?}: {:?}", p.rect());
        match side {
            Side::Bottom => assert_eq!((x, y + h), (12, 846 - 12)),
            Side::Left => assert_eq!(x, 54 + 12),
            Side::Right => assert_eq!(x + w, 1386 - 12),
        }
        // another section (its row in the column, in client coordinates: the room around the box is in the window too)
        p.button(x - shown.win.0 + 100, y - shown.win.1 + 98 + 52 * 6 + 20, Button::Left);
        p.frame(&mut g, 16);
        p.frame(&mut g, 400);
        assert_eq!(p.rect(), (x, y, w, h), "{side:?}: the window does not jump");
    }
}

#[test]
fn a_low_screen_still_has_every_section_and_scrolls_the_page_under_the_head() {
    let mut g = gfx();
    for (screen, h) in [(1080.0, 640.0), (600.0, 522.0), (480.0, 402.0), (400.0, 322.0)] {
        let mut p = panel(Page::Items, 0);
        p.fit((1280.0, screen));
        assert_eq!(p.size(&mut g), (848.0, h));
        // each section and WinRust:RE at the foot can be clicked, none lies over another
        for n in 0..frame::SECS.len() as i32 {
            let r = at(&p, SECT + n);
            assert_eq!([r.y + 1.0, r.cy(), r.y + r.h - 1.0].map(|y| p.hit(r.cx(), y)), [Some(SECT + n); 3], "{screen}: section {n}");
            assert!(r.y + r.h <= h, "{screen}: section {n}");
        }
        // the page scrolls to its end; the head and the tabs stay
        assert!(p.over > 0.0);
        let tab = at(&p, TAB + 1);
        for _ in 0..40 {
            p.wheel(0.0, 0.0, false);
        }
        p.size(&mut g);
        assert_eq!((at(&p, TAB + 1), p.hit(tab.cx(), tab.cy())), (tab, Some(TAB + 1)));
        let last = at(&p, RECYCLE);
        assert_eq!(p.hit(last.cx(), last.cy()), Some(RECYCLE), "{screen}");
        // what has gone under the head can not be clicked there
        let gone = p.items.iter().skip(p.fixed).filter(|it| it.id != 0 && it.r.y + it.r.h < p.top).count();
        assert!(gone > 0 && (0..p.top as i32).all(|y| p.hit(X0 + 40.0, y as f32).is_none_or(|id| p.items.iter().take(p.fixed).any(|it| it.id == id))));
    }
}

// ------------------------------------------------------------------------------------------------------------------
// the sections, the tabs, the addresses of the pages

#[test]
fn a_section_opens_on_the_tab_it_was_left_on() {
    let mut g = gfx();
    let mut p = panel(Page::Look, 0);
    p.size(&mut g);
    assert_eq!(lit_section(&p), Some(0));
    click(&mut p, &mut g, SECT + 1);
    assert_eq!((p.page, lit_section(&p)), (Page::Layout, Some(1)));
    click(&mut p, &mut g, TAB + 2);
    assert_eq!((p.page, lit_section(&p)), (Page::AppButtons, Some(1)));
    click(&mut p, &mut g, SECT + 2); // Start has one page: no tabs
    assert!(p.page == Page::Start && !has(&p, TAB) && lit_section(&p) == Some(2));
    click(&mut p, &mut g, SECT + 1);
    assert_eq!(p.page, Page::AppButtons, "remembered");
    // a link of another page counts as well
    click(&mut p, &mut g, SECT + 2);
    let to_displays = frame::links(Page::Start).iter().position(|&l| l == Page::Displays).unwrap() as i32;
    click(&mut p, &mut g, REL + to_displays);
    click(&mut p, &mut g, SECT);
    click(&mut p, &mut g, SECT + 1);
    assert_eq!(p.page, Page::Displays);
    // WinRust:RE at the foot is a section too
    click(&mut p, &mut g, SECT + 7);
    assert_eq!((p.page, lit_section(&p), head_title(&p)), (Page::Upd, Some(7), "WinRust:RE"));
}

#[test]
fn a_page_without_a_tab_goes_back_to_the_page_it_belongs_to() {
    let mut g = gfx();
    for (page, sec, back) in [(Page::Calendar, 1, Page::Items), (Page::Reset, 7, Page::Help), (Page::Rollback, 7, Page::Help)] {
        // opened at once, as the calendar panel does, or from its row: the same way back
        let mut p = panel(page, 0);
        p.size(&mut g);
        assert_eq!((lit_section(&p), has(&p, TAB)), (Some(sec), false), "{page:?}");
        click(&mut p, &mut g, BACK);
        assert_eq!((p.page, has(&p, BACK)), (back, false), "{page:?}");
    }
    let mut p = panel(Page::Items, 0);
    p.size(&mut g);
    click(&mut p, &mut g, GO_CAL);
    assert_eq!(p.page, Page::Calendar);
    // "Cancel" of a question does what Back does
    let mut p = panel(Page::Help, 0);
    p.size(&mut g);
    for (go, no, page) in [(GO_RESET, CANCEL, Page::Reset), (REMOVE, UNDO, Page::Rollback)] {
        click(&mut p, &mut g, go);
        assert_eq!(p.page, page);
        click(&mut p, &mut g, no);
        assert_eq!(p.page, Page::Help);
    }
}

#[test]
fn every_page_opens_by_its_name_and_the_old_names_lead_to_where_the_rows_are() {
    let names = [
        ("look", Page::Look), ("glass", Page::Glass), ("templates", Page::Templates), ("layout", Page::Layout), ("items", Page::Items), ("apps", Page::AppButtons), ("displays", Page::Displays),
        ("start", Page::Start), ("island", Page::Island), ("windows", Page::Windows), ("keys", Page::Keys), ("shot", Page::Shot), ("system", Page::System), ("lang", Page::Lang), ("upd", Page::Upd),
        ("help", Page::Help), ("reset", Page::Reset), ("rollback", Page::Rollback), ("calendar", Page::Calendar),
    ];
    assert!(PAGES.iter().all(|p| names.iter().any(|n| n.1 == *p)), "every page has a name");
    let mut g = gfx();
    for (name, page) in names.into_iter().chain([("main", Page::Look), ("colors", Page::Look), ("buttons", Page::Items), ("widgets", Page::Items)]) {
        assert_eq!(Page::parse(name), Some(page), "{name}");
        // opened there, its section is lit and its tab is the current one
        let mut p = panel(page, 0);
        p.size(&mut g);
        assert!(lit_section(&p).is_some(), "{name}");
        let tabs: Vec<Page> = p.items.iter().filter_map(|it| if let K::Tab { page, on: true, .. } = it.k { Some(page) } else { None }).collect();
        assert!(tabs == [page] || tabs.is_empty(), "{name}: {tabs:?}");
    }
    assert_eq!(Page::parse("nope"), None);
    assert_eq!(colorref(0x62a0ea), 0xea_a0_62);
}

#[test]
fn the_keyboard_goes_through_the_sections_into_a_page_and_down_its_rows() {
    let mut g = gfx();
    let mut p = panel(Page::Items, 0);
    p.size(&mut g);
    assert_eq!(p.nav(None, Dir::Down), Some(SECT));
    assert_eq!(p.nav(Some(SECT), Dir::Down), Some(SECT + 1));
    // Right goes into the page, Left from its first tab back to the section it is in
    assert_eq!(p.nav(Some(SECT + 1), Dir::Right), Some(TAB));
    assert_eq!(p.nav(Some(TAB), Dir::Right), Some(TAB + 1));
    assert_eq!(p.nav(Some(TAB), Dir::Left), Some(SECT + 1));
    // a page without tabs: its first control
    let mut s = panel(Page::Start, 0);
    s.size(&mut g);
    assert_eq!(s.nav(Some(SECT + 2), Dir::Right), Some(START_SIZE));
    // Down reaches every row, and the page scrolls so that the lit one can be seen
    let (mut cur, mut seen) = (TAB + 3, Vec::new());
    while let Some(next) = p.nav(Some(cur), Dir::Down).filter(|&n| n != cur) {
        cur = next;
        seen.push(cur);
        p.resized(&mut g, 0);
        let r = at(&p, cur);
        assert_eq!(p.hit(r.cx(), r.cy()), Some(cur), "row {cur} is out of sight");
        assert!(r.y + r.h <= p.size.1, "row {cur} is cut");
    }
    assert!(p.scroll > 0.0 && [DOCK_SEARCH, GPU, TRAY_DOT, GO_CAL, RECYCLE].iter().all(|id| seen.contains(id)), "{seen:?}");
    // and back up
    assert_eq!(p.nav(Some(cur), Dir::First), Some(SECT));
    p.nav(Some(GPU), Dir::Up);
    p.resized(&mut g, 0);
    let r = at(&p, BEHAVIOR + 9);
    assert_eq!(p.hit(r.cx(), r.cy()), Some(BEHAVIOR + 9));
    // the cross closes
    let mut cx = Cx::default();
    p.click(CLOSE, Button::Left, &mut cx);
    assert!(cx.close);
}

// ------------------------------------------------------------------------------------------------------------------
// the pages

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
    let r = p.items.iter().find(|it| matches!(it.k, K::Template { th: 1, .. })).unwrap().r;
    let at = |k| (tpl_act(r, k).cx(), tpl_act(r, k).cy());
    assert_eq!([at(0), at(1), at(2), (r.x + 100.0, r.cy())].map(|(x, y)| p.hit(x, y)), [Some(TPL_ACT + 3), Some(TPL_ACT + 4), Some(TPL_ACT + 5), Some(TEMPLATE + 1)]);
    p.click(TPL_ACT + 3, Button::Left, &mut cx);
    assert!(p.typing());
    p.text('\u{7f}', &mut cx);
    "Evening".chars().for_each(|ch| p.text(ch, &mut cx));
    p.text('\u{8}', &mut cx);
    p.size(&mut g);
    assert!(p.items.iter().any(|it| it.id == NAME_FIELD && matches!(&it.k, K::Name(s) if s == "Evenin")));
    assert!(p.query.is_empty(), "the letters are the name's, not the search's");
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

/// The ids of the rows `groups` hold (a switch the machine has greyed out is 0).
fn ids(groups: &[Grp]) -> Vec<i32> {
    fn id(r: &R) -> i32 {
        match r {
            R::Sw { id, .. } | R::Link(id, _) => *id,
            R::Seg { base, .. } => *base,
            R::SegOff { .. } => 0,
            R::Soft(r) => id(r),
            R::Mode => APPEARANCE,
            R::Accents => ACCENT,
            R::StartSize => START_SIZE,
        }
    }
    groups.iter().flat_map(|g| &g.rows).map(id).collect()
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
    assert_eq!(caps(&rows(&mut p)), ["Alt+Space", "Ctrl+Shift+Esc", "Win+V", "Win+."]);
    let mut p = panel(Page::Keys, 0).with_keys("search=Win+Q\nclip=Ctrl+Alt+V\nemoji=none\nscreen=none");
    let r = rows(&mut p);
    assert_eq!(caps(&r), ["Win+Q", "Ctrl+Shift+Esc", "Ctrl+Alt+V", "\u{2014}"]);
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
    let rows = |displays: Vec<Display>| {
        let mut p = panel(Page::Displays, 0);
        p.displays = displays;
        p.display_groups().iter().flat_map(|g| g.rows.iter()).filter_map(|r| match r { R::Sw { id, label, on, .. } if label.contains("Main") || label.contains("Side") => Some((*id, *on)), _ => None }).collect::<Vec<_>>()
    };
    assert!(rows(Vec::new()).is_empty() && rows(two()[..1].to_vec()).is_empty());
    // the main one is greyed (its bar is always there); the other's switch is live only with "all displays" on (the file of the
    // machine this runs on decides that, so only the greyed state is asserted for both)
    let r = rows(two());
    assert_eq!(r.len(), 2);
    assert_eq!(r[0], (0, true));
    assert!(r[1] == (BAR_MON + 1, false) || r[1] == (0, false), "{r:?}");
    // one display: its picture, a word about a second one, and nothing to press on the page
    let mut g = gfx();
    let mut p = panel(Page::Displays, 0);
    p.displays = two()[..1].to_vec();
    p.size(&mut g);
    assert_eq!(p.items.iter().filter(|it| matches!(it.k, K::Mon { .. })).count(), 1);
    assert!(p.items.iter().skip(p.fixed).all(|it| it.id == 0));
    // four displays: the main bar's row has the primary one and the three others, the one that has the bar picked
    let mut p = panel(Page::Displays, 0);
    p.displays = (0..4).map(|i| Display { key: i.to_string(), name: format!("{i} · Monitor · 2560×1440"), main: i == 2, primary: i == 0, number: i + 1, size: (2560, 1440), on: true }).collect();
    assert!(matches!(p.host_row(), Some(R::Seg { opts, cur: 2, .. }) if opts.len() == 4));
    p.size(&mut g);
    // their pictures stand side by side in the card, the main bar's is not clicked, and the words under each one are its own too
    let pics: Vec<&Item> = p.items.iter().filter(|it| matches!(it.k, K::Mon { .. })).collect();
    assert_eq!(pics.iter().map(|it| it.id).collect::<Vec<_>>(), [MON_PIC, MON_PIC + 1, 0, MON_PIC + 3]);
    assert!(pics.windows(2).all(|w| w[0].r.x + w[0].r.w <= w[1].r.x) && pics[0].r.x >= X0 && pics[3].r.x + pics[3].r.w <= X0 + CW);
}

/// The Glass page: what can not act now is greyed out (the design's disabled rows), and the note says why glass is solid. (No
/// setting is written here: a test leaves the machine's as they are.)
#[test]
fn the_glass_page_greys_out_what_can_not_act_and_says_why_glass_is_solid() {
    let rows = |on: bool, flat: bool| ids(&[grp("", SettingsPanel::glass_rows(on, flat))]);
    assert_eq!(rows(false, false), [GLASS_ON + 1, 0, 0, 0, 0]);
    assert_eq!(rows(true, false), [GLASS_ON + 1, GLASS_DENSITY, GLASS_TINT, GLASS_FLAG, GLASS_FLAG + 1]);
    // solid: density and the lit edge have nothing to act on, the tint still colours the plate
    assert_eq!(rows(true, true), [GLASS_ON + 1, 0, GLASS_TINT, 0, GLASS_FLAG + 1]);
    // each reason has its own words; on battery the page's own switch is the reason, and there is no note
    use crate::glass::Why;
    assert_eq!(glass_note(Why::Remote), Some("В удалённом сеансе нет фона, док сплошной"));
    assert!(glass_note(Why::NoTransparency).is_some_and(|s| s.contains("Windows")) && glass_note(Why::Refused).is_some() && glass_note(Why::Battery).is_none());
    assert!(glass_note(Why::NoTransparency) != glass_note(Why::Refused));
    let mut p = panel(Page::Glass, 0);
    p.size(&mut gfx());
    assert!(p.items.iter().any(|it| matches!(it.k, K::GlassPreview { .. })));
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

// ------------------------------------------------------------------------------------------------------------------
// the search

#[test]
fn the_search_finds_settings_by_their_words_and_says_where_they_are() {
    let mut g = gfx();
    let p = panel(Page::Look, 0);
    // the group's name finds its rows, a key finds its shortcut, a page without switches is a link to it
    let found = p.found("alt+tab");
    assert!([BEHAVIOR + 3, BEHAVIOR + 5].iter().all(|id| ids(&found).contains(id)));
    assert!(ids(&p.found("prtsc")).contains(&GO_SHOT));
    assert_eq!(ids(&p.found("v0.5.9")), [GO_UPD]);
    assert!(p.found("no such setting").is_empty());
    // the path is "section › page"; a section of one page is its name alone
    let title = |q: &str, id: i32| p.found(q).into_iter().find(|g| ids(std::slice::from_ref(g)).contains(&id)).map(|g| g.title);
    assert_eq!(title("discord", DISCORD), Some("Панель › Кнопки приложений"));
    assert_eq!(title("папки из", START_FOLD), Some("Пуск"));
    // letters start it wherever nothing else takes them
    let mut p = panel(Page::Items, 0);
    p.size(&mut g);
    let mut cx = Cx::default();
    "discord".chars().for_each(|ch| p.text(ch, &mut cx));
    p.size(&mut g);
    assert!(p.typing() && has(&p, DISCORD) && lit_section(&p).is_none() && !has(&p, TAB));
    let r = at(&p, DISCORD);
    assert_eq!(p.hit(r.cx(), r.cy()), Some(DISCORD), "the row works where it is found");
    // the name over the rows leads to their page
    click(&mut p, &mut g, FOUND + Page::AppButtons as i32);
    assert!(p.page == Page::AppButtons && p.query.is_empty() && lit_section(&p) == Some(1));
    // nothing found: the page does not come back, a line says so
    let mut p = p.typed("no such setting");
    p.size(&mut g);
    assert!(p.items.iter().skip(p.fixed).all(|it| it.id == 0) && p.items.iter().any(|it| matches!(&it.k, K::Text { s, .. } if s.contains("no such setting"))));
    assert!(p.escape() && p.query.is_empty() && !p.escape()); // Esc empties the field, the next one closes the panel
}

#[test]
fn the_search_field_focuses_on_click_and_supports_select_all_and_keywords() {
    let mut g = gfx();
    let mut p = panel(Page::Look, 0);
    let mut cx = Cx::default();
    p.size(&mut g);
    assert_eq!(p.pulse(), 0);
    p.click(SEARCH_FIELD, Button::Left, &mut cx);
    assert!(p.search_focus && p.pulse() == 106);
    t!("непрозрачность", "opacity", ja: "不透明度", pt: "opacidade", zh: "不透明度").chars().for_each(|ch| p.text(ch, &mut cx));
    assert!(ids(&p.found(&p.query)).contains(&OPACITY));
    assert!(ids(&p.found(t!("настроение", "mood", ja: "気分", pt: "humor", zh: "随心"))).contains(&GO_TEMPLATES));
    p.text('\u{1}', &mut cx); // Ctrl+A
    assert!(p.search_all);
    p.text('x', &mut cx);
    assert_eq!(p.query, "x");
    p.click(CLEAR, Button::Left, &mut cx);
    assert!(p.query.is_empty() && p.search_focus && p.pulse() == 106);
    p.click(TAB, Button::Left, &mut cx);
    assert!(!p.search_focus && p.pulse() == 0);
}

#[test]
fn every_page_has_its_own_ids() {
    let mut g = gfx();
    // and the search that finds rows of every page at once
    for (page, q) in PAGES.into_iter().map(|p| (p, "")).chain([(Page::Look, "а"), (Page::Look, "о")]) {
        let mut p = panel(page, 2).typed(q);
        p.open = Some(0);
        p.size(&mut g);
        let mut ids: Vec<i32> = p.items.iter().map(|it| it.id).filter(|&i| i != 0).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "{page:?} {q} reuses an id");
        // the colour chips own a range of their own: the opacity segments and the reset row must not fall into it
        for id in ids.iter().filter(|&&i| (CHIP..CHIP + 140).contains(&i)) {
            assert!(matches!(p.items.iter().find(|it| it.id == *id).map(|it| &it.k), Some(K::Chip { .. } | K::ChipReset(_))), "{page:?}: {id}");
        }
    }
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
        "GO_LOOK" GO_LOOK, 1; "GO_TEMPLATES" GO_TEMPLATES, 1; "GO_LANG" GO_LANG, 1; "TILE" TILE, 1;
        "GO_UPD" GO_UPD, 1; "GO_RESET" GO_RESET, 1; "CLEAR" CLEAR, 1; "GO_SHOT" GO_SHOT, 1; "GO_CAL" GO_CAL, 1; "SEARCH_FIELD" SEARCH_FIELD, 1;
        "SECT" SECT, frame::SECS.len(); "TAB" TAB, 4; "CLOSE" CLOSE, 1; "DEFAULTS" DEFAULTS, 1; "UNDO_RESET" UNDO_RESET, 1; "REL" REL, 4;
        "STRIP" STRIP, stage::strip_flags().len(); "GHOST" GHOST, 3; "FOUND" FOUND, 20;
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
    for (prefix, file) in [("", "settings_panel.rs"), ("shot::", "settings_panel/shot_page.rs"), ("cal::", "settings_panel/cal_page.rs"), ("", "settings_panel/paint.rs"), ("", "settings_panel/frame.rs"), ("", "settings_panel/pages.rs"), ("", "settings_panel/look_page.rs"), ("", "settings_panel/about.rs"), ("", "settings_panel/defaults.rs"), ("", "settings_panel/stage.rs"), ("", "settings_panel/press.rs")] {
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
const OWN: &[(i32, usize, &[&str])] = {
    const LOOK: &[&str] = &["style.txt", "colors.txt", "bar-opacity.txt", "accent.txt", "follow-looks.txt"];
    &[
        (THEME, 3, &["style.txt", "follow-looks.txt"]), (ACCENT, 5, &["accent.txt", "colors.txt"]), (APPEARANCE, 3, &["mode.txt"]),
        (GLASS_ON + 1, 1, &["glass.txt"]), (GLASS_FLAG, 1, &["glass-rim.txt"]), (GLASS_FLAG + 1, 1, &["glass-battery.txt"]),
        (GLASS_FLAG + 2, 1, &["dock-lift.txt"]), (GLASS_FLAG + 3, 1, &["dock-label.txt"]), (GLASS_DENSITY, 3, &["glass-density.txt"]),
        (GLASS_TINT, 3, &["glass-tint.txt"]), (DOCK_ICON, 4, &["dock-icon.txt"]), (DOCK_SEARCH, 3, &["dock-search.txt", "show-search.txt"]),
        (DOCK_FULL, 3, &["dock-full.txt"]), (CHIP, 140, &["colors.txt"]), (OPACITY, 7, &["bar-opacity.txt"]),
        (RESET_COLORS, 1, &["colors.txt", "bar-opacity.txt"]), (TEMPLATE, MAX_TEMPLATES, LOOK), (SAVE, 1, &["themes.txt"]),
        (FOLLOW, 2, LOOK), (FIXED, 1, LOOK), (LANG, 5, &["lang.txt"]), (SIDE, 3, &["side.txt"]), (SIZE, 4, &["bar-size.txt"]),
        (BEHAVIOR + 1, 1, &["align-left.txt"]), (BEHAVIOR + 2, 1, &["start-left.txt"]), (BEHAVIOR + 3, 1, &["alttab-monitor.txt"]),
        (BEHAVIOR + 4, 1, &["topbar-stick.txt"]), (BEHAVIOR + 5, 1, &["alttab-hover.txt"]), (BEHAVIOR + 6, 1, &["preview-click.txt"]),
        (BEHAVIOR + 7, 1, &["prtsc-region.txt"]), (BEHAVIOR + 8, 1, &["widget-cpu.txt"]), (BEHAVIOR + 9, 1, &["widget-ram.txt"]),
        (BEHAVIOR + 10, 1, &["widget-graph.txt"]), (BEHAVIOR + 11, 1, &["second-tray.txt", "tray-other-monitors.txt"]),
        (BEHAVIOR + 12, 1, &["show-gear.txt"]), (BEHAVIOR + 14, 1, &["show-taskview.txt"]),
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
        (MON_PIC, 8, &["topbar-hidden-monitors.txt", "all-bars.txt"]), (SHOW_TRAY, 1, &["show-tray.txt"]), (START_SIZE, 2, &["start-compact.txt"]), (START_FOLD, 1, &["start-folders.txt"]),
        (STRIP, 1, &["dock-search.txt", "show-search.txt"]), (STRIP + 1, 1, &["show-taskview.txt"]), (STRIP + 2, 1, &["widget-cpu.txt"]),
        (STRIP + 3, 1, &["widget-ram.txt"]), (STRIP + 4, 1, &["widget-gpu.txt"]), (STRIP + 5, 1, &["widget-net.txt"]),
        (STRIP + 6, 1, &["show-tray.txt"]), (STRIP + 7, 1, &["show-input-language.txt"]), (STRIP + 8, 1, &["show-restart.txt"]),
        (STRIP + 9, 1, &["show-shutdown.txt"]), (STRIP + 10, 1, &["show-hibernate.txt"]), (STRIP + 11, 1, &["show-recycle.txt"]),
        (STRIP + 12, 1, &["show-gear.txt"]), (GHOST, 3, &["side.txt"]),
    ]
};

fn own(id: i32) -> &'static [&'static str] {
    OWN.iter().find(|(first, n, _)| (*first..*first + *n as i32).contains(&id)).map_or(&[], |r| r.2)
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

/// Runs test `name` in a process of its own, whose settings are files in a temporary folder. In that process: the folder; in the
/// one that started it, once the test is over: `None`.
fn alone(name: &str) -> Option<std::path::PathBuf> {
    const CHILD: &str = "WINRUST_CLICK_TEST";
    if let Some(dir) = std::env::var_os(CHILD).map(std::path::PathBuf::from) {
        assert!(winrust_common::data_file("x").is_some_and(|f| f.starts_with(&dir)), "not the machine's settings");
        style::quiet(); // (and the desktop is not told of thousands of changes)
        return Some(dir);
    }
    let dir = std::env::temp_dir().join(format!("winrust-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let test = format!("{}::{name}", module_path!().split_once("::").unwrap().1);
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact", "--nocapture"])
        .env(CHILD, &dir).env("ProgramData", &dir).env("APPDATA", &dir).env("LOCALAPPDATA", &dir).env_remove("WINRUST_STYLE")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    None
}

/// A machine where everything can be set: two displays (which have a bar and which is the main one's: as the files say).
fn full() -> Info {
    let displays = || {
        let (hidden, main) = (winrust_common::bar_displays::list(), winrust_common::bar_displays::main_choice());
        let on = |key: &str| !winrust_common::bar_displays::listed(&hidden, key);
        vec![
            Display { key: "a".into(), name: "1".into(), main: main != "b", primary: true, number: 1, size: (2560, 1440), on: on("a") || main != "b" },
            Display { key: "b".into(), name: "2".into(), main: main == "b", primary: false, number: 2, size: (1920, 1080), on: on("b") || main == "b" },
        ]
    };
    Info {
        version: "0.5.9".into(),
        auto: || Some(true),
        act: |_| {},
        system: || System { shell: true, tray: Some(true), search_key: true, taskmgr_key: true, clipboard: true, hibernate: true, wsearch_off: Some(false), taskbar_hidden: false, ..System::default() },
        wallpaper: String::new,
        displays,
        glass: || None,
    }
}

/// What the rows of a page show: every switch and every choice.
fn shown(p: &SettingsPanel) -> Vec<String> {
    p.items
        .iter()
        .filter_map(|it| match &it.k {
            K::Switch { label, on, .. } => Some(format!("{} = {on}", label.join(" "))),
            K::Seg { labels, cur, base } => (!labels.is_empty()).then(|| format!("{} = {cur}", base.abs())),
            K::Dot(a) => Some(format!("{a:?} = {}", *a == style::accent())),
            K::ColorRow { i, .. } => Some(format!("colour {i} = {:?}", style::custom_colors().map(|c| c[*i]))),
            K::Mon { number, main, bar } => Some(format!("display {number} = {main} {bar}")),
            K::Stage(stage::P::StartName { compact, on }) => Some(format!("compact {compact} = {on}")),
            _ => None,
        })
        .collect()
}

/// The pages with "Defaults".
const WITH_DEFAULTS: [Page; 9] = [Page::Look, Page::Glass, Page::Layout, Page::Items, Page::AppButtons, Page::Displays, Page::Start, Page::Island, Page::Windows];

#[test]
fn defaults_put_every_setting_of_a_page_back_and_the_undo_brings_it_again() {
    if alone("defaults_put_every_setting_of_a_page_back_and_the_undo_brings_it_again").is_none() {
        return;
    }
    let mut g = gfx();
    let open = |g: &mut Gfx, page: Page| {
        let mut p = SettingsPanel::new(full(), Vec::new(), page);
        p.size(g);
        p
    };
    // a fresh install has nothing changed anywhere: what "Defaults" puts back is what the program starts with
    for page in PAGES {
        let p = open(&mut g, page);
        assert!(!has(&p, DEFAULTS) && !has(&p, UNDO_RESET), "{page:?}");
        assert!(p.items.iter().all(|it| !matches!(it.k, K::Nav { dot: true, .. } | K::Tab { dot: true, .. })), "{page:?}");
    }
    // the settings as they are now, and with the glass, the island, the dock and the same bar everywhere: other rows are live
    let base = |on: bool| {
        style::reset_all();
        style::set_anim(style::standard::ANIM);
        crate::set_stick(false);
        crate::set_drag_snap(true);
        winrust_common::bar_displays::clear();
        if on {
            style::GLASS.set(true);
            style::ISLAND.set(true);
            style::set_style(Style::Dock);
            style::set_other_bars(style::OtherBars::Same);
        }
    };
    let mut changed = 0;
    for on in [false, true] {
        for page in WITH_DEFAULTS {
            base(on);
            let mut p = open(&mut g, page);
            let ids: Vec<i32> = p.items.iter().skip_while(|it| it.id != CLOSE).map(|it| it.id).filter(|id| OWN.iter().any(|o| (o.0..o.0 + o.1 as i32).contains(id))).collect();
            if has(&p, DEFAULTS) {
                click(&mut p, &mut g, DEFAULTS);
            }
            assert!(!has(&p, DEFAULTS));
            let standard = shown(&p);
            // the theme and light or dark are a choice, not a change
            for id in ids.into_iter().filter(|id| !(THEME..THEME + 3).contains(id) && !(APPEARANCE..APPEARANCE + 3).contains(id)) {
                base(on);
                let mut p = open(&mut g, page);
                click(&mut p, &mut g, id);
                let mine = shown(&p);
                if !has(&p, DEFAULTS) {
                    assert_eq!(mine, standard, "{page:?} on={on}: {id} is a change without \"Defaults\"");
                    continue;
                }
                changed += 1;
                let dots = |p: &SettingsPanel| p.items.iter().any(|it| it.id == SECT + frame::section(page) as i32 && matches!(it.k, K::Nav { dot: true, .. }));
                assert!(dots(&p), "{page:?}: {id}");
                click(&mut p, &mut g, DEFAULTS);
                assert_eq!(shown(&p), standard, "{page:?} on={on}: {id} is not put back");
                assert!(!has(&p, DEFAULTS) && has(&p, UNDO_RESET));
                click(&mut p, &mut g, UNDO_RESET);
                assert_eq!(shown(&p), mine, "{page:?} on={on}: {id} does not come again");
                assert!(has(&p, DEFAULTS) && !has(&p, UNDO_RESET));
            }
        }
    }
    assert!(changed > 100, "{changed}");
    // the undo stays while the user looks at other pages, and is gone once the page is changed by hand
    base(false);
    let mut p = open(&mut g, Page::Items);
    click(&mut p, &mut g, CLOCK_SEC);
    click(&mut p, &mut g, DEFAULTS);
    click(&mut p, &mut g, SECT);
    assert!(!has(&p, UNDO_RESET), "it is the other page's");
    click(&mut p, &mut g, SECT + 1);
    assert!(has(&p, UNDO_RESET));
    click(&mut p, &mut g, NET);
    click(&mut p, &mut g, NET);
    assert!(!has(&p, UNDO_RESET) && !has(&p, DEFAULTS) && !style::CLOCK_SECONDS.get());
    // "Reset everything" leaves no undo behind either
    click(&mut p, &mut g, NET);
    click(&mut p, &mut g, DEFAULTS);
    p.go(Page::Reset, Way::Fwd);
    click(&mut p, &mut g, YES);
    click(&mut p, &mut g, SECT + 1);
    assert!(p.page == Page::Items && !has(&p, UNDO_RESET) && !has(&p, DEFAULTS));
}

#[test]
fn a_setting_changes_where_the_search_found_it() {
    if alone("a_setting_changes_where_the_search_found_it").is_none() {
        return;
    }
    let mut g = gfx();
    let mut p = SettingsPanel::new(full(), Vec::new(), Page::System).typed("секунды");
    p.size(&mut g);
    let was = style::CLOCK_SECONDS.get();
    click(&mut p, &mut g, CLOCK_SEC);
    assert!(style::CLOCK_SECONDS.get() != was && has(&p, CLOCK_SEC) && p.query == "секунды", "changed, and the results stay");
    // a choice as well
    let mut p = p.typed("метка запущенной");
    p.size(&mut g);
    click(&mut p, &mut g, MARK + 1);
    assert!(style::mark() == style::Mark::ALL[1] && has(&p, MARK));
    // the picture of the bar and the row under it are the same setting
    let mut p = SettingsPanel::new(full(), Vec::new(), Page::Items);
    p.size(&mut g);
    let (row, cpu) = (style::CPU_WIDGET.get(), stage::strip_flags().iter().position(|f| std::ptr::eq(*f, &style::CPU_WIDGET)).unwrap() as i32);
    click(&mut p, &mut g, STRIP + cpu);
    assert!(style::CPU_WIDGET.get() != row && shown(&p).contains(&format!("Процессор = {}", !row)));
}

#[test]
fn the_words_fit_in_every_language() {
    if alone("the_words_fit_in_every_language").is_none() {
        return;
    }
    let mut g = gfx();
    let mut wrong = Vec::new();
    for l in [Lang::En, Lang::Ru, Lang::Ja, Lang::Pt, Lang::Zh] {
        winrust_common::set_lang(l);
        for on in [false, true] {
            style::GLASS.set(on);
            style::ISLAND.set(on);
            for page in PAGES {
                let mut p = SettingsPanel::new(full(), panel(page, 2).themes.clone(), page);
                p.size(&mut g);
                for it in &p.items {
                    let r = it.r;
                    if r.x < 0.0 || r.x + r.w > W || matches!(it.k, K::Tab { .. } | K::Rel(_)) && r.x + r.w > X0 + CW {
                        wrong.push(format!("{l:?} {page:?}: an item leaves the panel, {r:?}"));
                    }
                    if let K::Seg { labels, .. } = &it.k {
                        let room = (r.w - 6.0) / labels.len() as f32;
                        wrong.extend(labels.iter().filter(|s| g.measure(s, LABEL) > room).map(|s| format!("{l:?} {page:?}: “{s}” is wider than {room}")));
                    }
                }
                let over = |a: &Item, b: &Item| a.r.x < b.r.x + b.r.w && b.r.x < a.r.x + a.r.w && a.r.y < b.r.y + b.r.h && b.r.y < a.r.y + a.r.h;
                let tabs: Vec<&Item> = p.items.iter().filter(|it| matches!(it.k, K::Tab { .. } | K::Rel(_) | K::HeadBtn { .. } | K::IconBtn { .. })).collect();
                if tabs.iter().enumerate().any(|(i, a)| tabs[i + 1..].iter().any(|b| over(a, b))) {
                    wrong.push(format!("{l:?} {page:?}: buttons lie over each other"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_row_of_every_page_changes_only_its_own_setting() {
    let Some(dir) = alone("every_row_of_every_page_changes_only_its_own_setting") else { return };
    // what greys rows out or not: everything off, and then the glass, the island, the dock and the same bar everywhere
    let base = |on: bool| {
        style::set_side(Side::Bottom);
        style::set_bar_on_all_displays(true);
        style::GLASS.set(on);
        style::ISLAND.set(on);
        style::set_style(if on { Style::Dock } else { Style::Classic });
        style::set_other_bars(if on { style::OtherBars::Same } else { style::OtherBars::Win11 });
        style::CPU_WIDGET.set(on); // (the graph waits for a meter, and the theme's colours for one of the user's own)
        style::set_custom_color(1, on.then_some(0x30_2010));
    };
    type Setup = fn(SettingsPanel) -> SettingsPanel;
    let plain: Setup = |p| p;
    let mut pages: Vec<(Page, Setup)> = PAGES.map(|p| (p, plain)).into();
    pages.push((Page::Look, |p| p.typed("а")));
    pages.push((Page::Templates, |mut p| {
        p.arm = Some((1, None));
        p
    }));
    pages.push((Page::Templates, |p| p.renaming(0, "x")));
    pages.push((Page::Templates, |p| p.following("T0", "T1")));
    pages.push((Page::Calendar, |p| p.with_cal("form")));
    pages.push((Page::Shot, |p| p.with_shot("format = jpg\r\nupload = 1\r\n", (true, true, false), "", None)));
    let colors: [Setup; 7] = [|p| opened(p, 0), |p| opened(p, 1), |p| opened(p, 2), |p| opened(p, 3), |p| opened(p, 4), |p| opened(p, 5), |p| opened(p, 6)];
    pages.extend(colors.map(|s| (Page::Look, s)));
    let mut g = gfx();
    let ranges = id_ranges();
    let (mut wrong, mut seen): (Vec<String>, Vec<i32>) = (Vec::new(), Vec::new());
    for on in [false, true] {
        for (n, (page, setup)) in pages.iter().enumerate() {
            let make = |g: &mut Gfx| {
                base(on);
                let mut p = setup(SettingsPanel::new(full(), panel(*page, 2).themes.clone(), *page).following("", ""));
                p.size(g);
                p
            };
            let mut ids: Vec<i32> = make(&mut g).items.iter().map(|it| it.id).filter(|&i| i != 0).collect();
            ids.dedup();
            for id in ids {
                assert!(ranges.iter().any(|r| (r.1..r.1 + r.2 as i32).contains(&id)), "{page:?}: {id} is in no range");
                seen.push(id);
                // (Reset everything writes everything, "Defaults" its page's; Paste would read this machine's clipboard)
                if matches!(id, YES | DEFAULTS | UNDO_RESET) || *page == Page::Calendar && id == cal_page::PASTE {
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
    // and no setting has been left without a page
    let lost: Vec<_> = OWN.iter().filter(|o| !seen.iter().any(|id| (o.0..o.0 + o.1 as i32).contains(id))).map(|o| (o.0, o.2)).collect();
    assert!(lost.is_empty(), "{lost:?}");
}
