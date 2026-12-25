use super::*;

fn view(apps: usize) -> View {
    View {
        glass: None,
        style: Style::Classic,
        side: Side::Bottom,
        size: 1,
        align_left: false,
        fit: false,
        shrink: true,
        start_left: false,
        buttons: [true; 6],
        recycle: false,
        hibernate: false,
        start: true,
        clock: true,
        tray_dot: Vec::new(),
        chevron_dot: false,
        app_gap: 0.0,
        tray_px: 18.0,
        icon: 0,
        screen: (1440.0, 900.0),
        full: true,
        op: 0.85,
        apps: (0..apps).map(|_| AppView { icon: HICON(std::ptr::null_mut()), wins: 1, active: false, flash: false, color: Rgba::hex(0x62a0ea), mark: None, overlay: HICON(std::ptr::null_mut()), count: 0 }).collect(),
        tray: vec![],
        battery: None,
        effects: true,
        vol: (50, false),
        net: Net::Wifi(80),
        lang: "RUS".into(),
        time: "03:57".into(),
        date: "11/26/2026".into(),
        unread: 0,
        dnd: false,
        rec: None,
        alarm: None,
        desk_on: false,
        mon: Vec::new(),
        mon_graph: false,
        tray2: false,
        chevron: true,
        blink: Vec::new(),
        devs: Vec::new(),
    }
}

#[test]
fn classic_bar_matches_the_mockup_numbers() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("direct2d");
    let v = view(8);
    let sh = shape(v.style, v.side, v.size);
    let lay = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), 0.0);
    let cx = |k: i32| lay.rect_of(k).map(|r| r.cx()).unwrap();
    assert!((cx(0) - 573.5).abs() < 0.6, "start {}", cx(0));
    for (i, want) in [636.5, 682.5, 728.5, 774.5, 820.5, 866.5, 912.5, 958.5].into_iter().enumerate() {
        assert!((cx(i as i32 + 1) - want).abs() < 0.6, "app {i}: {} vs {want}", cx(i as i32 + 1));
    }
    assert_eq!(lay.rect_of(GEAR).map(|r| (r.x, r.w, r.h)), Some((10.0, 40.0, 40.0)));
    assert_eq!(lay.hit(cx(3), 27.0), 3);
    assert_eq!(lay.hit(cx(3) + 23.0, 27.0), NONE); // the 4 px gap between two buttons
    let clock = lay.rect_of(CLOCK).unwrap();
    assert!((clock.x + clock.w - 1416.0).abs() < 0.5, "the clock ends 14 px earlier than it did: the show-desktop button's room");
}

#[test]
fn the_clock_makes_room_for_its_badge_and_the_rest_of_the_bar_gives_way() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("direct2d");
    let v = view(8);
    let sh = shape(v.style, v.side, v.size);
    let plain = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), 0.0);
    let wide = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), BADGE_ROOM);
    let (a, b) = (plain.rect_of(CLOCK).unwrap(), wide.rect_of(CLOCK).unwrap());
    assert!((b.w - a.w - 24.0).abs() < 1e-3, "padding 10 -> 34 on the right");
    assert!((a.x + a.w - (b.x + b.w)).abs() < 1e-3, "the clock stays at the bar's end");
    let (qs_a, qs_b) = (plain.rect_of(SYS_GRP).unwrap(), wide.rect_of(SYS_GRP).unwrap());
    assert!((qs_a.x - qs_b.x - 24.0).abs() < 1e-3, "the group before it moves left by the same");
}

/// The Recycle Bin button, the space between the icons and the tray icons' size (#956, #866, #615).
#[test]
fn the_recycle_bin_the_icon_space_and_the_tray_size_change_the_layout() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("direct2d");
    let sh = |v: &View| shape(v.style, v.side, v.size);
    let mut lay = |v: &View| layout(&mut g, v, &sh(v), sh(v).thick, Some(1440.0), 0.0);
    let base = view(4);
    let plain = lay(&base);
    assert!(plain.rect_of(TRASH).is_none(), "off by default");
    // the very small bar (#1132): 36 px (the dock 46), and nothing on it is taller than it
    for (mode, thick) in [(Style::Classic, 36.0), (Style::Floating, 36.0), (Style::Dock, 46.0)] {
        assert_eq!(shape(mode, Side::Bottom, style::TINY).thick, thick);
        let tiny = lay(&View { style: mode, size: style::TINY, ..view(4) });
        assert!(tiny.items.iter().all(|i| i.rect.y >= 0.0 && i.rect.y + i.rect.h <= thick), "{mode:?} {:?}", tiny.items);
        // its centre buttons are all as small as the app buttons, and the clock is one line: the date beside the time
        let want = if mode == Style::Dock { (38.0, 38.0) } else { (34.0, 32.0) };
        assert!([SEARCH, TASKVIEW, 0, 1].iter().all(|&k| tiny.rect_of(k).is_some_and(|r| (r.w, r.h) == want)), "{mode:?}");
        let normal = lay(&View { style: mode, ..view(4) });
        assert_eq!(tiny.rect_of(CLOCK).unwrap().w > normal.rect_of(CLOCK).unwrap().w + 30.0, mode != Style::Dock);
    }
    // another monitor's bar without Start and the clock (#1329): neither is there, the apps still are
    let less = lay(&View { start: false, clock: false, ..view(4) });
    assert!(less.rect_of(0).is_none() && less.rect_of(CLOCK).is_none() && less.rect_of(4).is_some());
    // the Hibernate button stands between Restart and Shut down, only when asked for
    let hib = lay(&View { hibernate: true, ..view(4) });
    let x = |key: i32| hib.rect_of(key).map(|r| r.x).unwrap();
    assert!(x(POW_R) < x(POW_H) && x(POW_H) < x(POW_S));
    assert!(lay(&view(4)).rect_of(POW_H).is_none());
    let with = lay(&View { recycle: true, ..view(4) });
    // the Recycle Bin stands before the arrow of the tray icons, after the app buttons
    let (arrow, bin) = (with.rect_of(TAPP).unwrap(), with.rect_of(TRASH).unwrap());
    assert_eq!((bin.w, bin.h), (38.0, 40.0));
    assert!((arrow.x - (bin.x + bin.w + 2.0)).abs() < 1e-3, "{arrow:?} after {bin:?}");
    assert!(with.rect_of(4).unwrap().x < bin.x, "the apps come before it");
    // the app buttons are as far apart as the row says: 8 px less and 12 px more than the design's 42
    for (gap, w) in [(-8.0, 34.0), (-4.0, 38.0), (0.0, 42.0), (6.0, 48.0), (12.0, 54.0)] {
        let l = lay(&View { app_gap: gap, ..view(4) });
        assert!((l.rect_of(1).unwrap().w - w).abs() < 1e-3, "{gap}: {:?}", l.rect_of(1));
    }
    // a bigger tray icon has a bigger button, the design's own 18 keeps the 32
    let mut tray = |px: f32| lay(&View { tray_px: px, tray: vec![HICON(std::ptr::null_mut())], ..view(4) }).rect_of(TAPP + 1).unwrap().w;
    assert_eq!((tray(18.0), tray(24.0)), (32.0, 38.0));
}

fn live(now: u64) -> Live {
    Live { now, hot: NONE, press: NONE, ..Default::default() }
}

fn bar() -> Bar {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    Bar::new(1.0).expect("direct2d")
}

#[test]
fn windows_sit_where_the_mockup_puts_the_bar() {
    let mut b = bar();
    let mut v = view(8);
    b.frame(&v, &live(0));
    let p = b.frame(&v, &live(10_000));
    // classic: the whole width, 54 high at the bottom, the 14 px strip for jumping icons above it; no shadow
    assert_eq!((p.bar, p.win, p.alpha, p.shadow), ((0, 846, 1440, 54), (0, 832, 1440, 68), 255, None));
    v.style = Style::Floating;
    b.frame(&v, &live(10_000));
    let p = b.frame(&v, &live(20_000));
    assert_eq!((p.bar, p.rest), ((8, 838, 1424, 54), (8, 838, 1424, 54)));
    assert_eq!(p.shadow, Some((8 - 75, 838 - 75, 1424 + 150, 54 + 150 + 20)));
    v.style = Style::Dock;
    b.frame(&v, &live(20_000));
    let p = b.frame(&v, &live(30_000));
    let (x, y, w, h) = p.bar;
    assert_eq!((y, h), (900 - 10 - 64, 64));
    assert!((x * 2 + w - 1440).abs() <= 1, "centred");
    assert!(p.shadow.is_some());
    v.side = Side::Left;
    v.style = Style::Classic;
    b.frame(&v, &live(30_000));
    let p = b.frame(&v, &live(40_000));
    assert_eq!(p.bar, (0, 0, 54, 900));
}

#[test]
fn hiding_slides_the_bar_out_and_back() {
    let mut b = bar();
    let v = view(3);
    b.frame(&v, &live(0));
    let shown = b.frame(&v, &live(10_000));
    let hide = Live { hidden: true, ..live(10_000) };
    let first = b.frame(&v, &hide);
    assert_eq!(first.bar, shown.bar, "starts from where it stands");
    let mid = b.frame(&v, &Live { hidden: true, ..live(10_150) });
    assert!(mid.bar.1 > shown.bar.1 && !mid.gone && mid.busy);
    let end = b.frame(&v, &Live { hidden: true, ..live(10_400) });
    assert!(end.gone && end.bar.1 >= 900 - 54 + 54 + 14 - 1, "{end:?}");
    assert_eq!(end.rest, shown.rest);
    b.frame(&v, &live(11_000));
    let back = b.frame(&v, &live(11_400));
    assert_eq!(back.bar, shown.bar);
}

#[test]
fn a_frame_reaches_a_layered_window() {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP};
    use windows::core::w;
    let mut b = bar();
    b.frame(&view(3), &live(0));
    // SAFETY: a popup that is never shown, destroyed again below.
    unsafe {
        let hw = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None).expect("window");
        assert!(b.surfaces().0.present(hw, 0, 0, 255));
        let _ = DestroyWindow(hw);
    }
}

#[test]
fn a_frame_reaches_a_composed_window() {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
    use windows::core::w;
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    if !gfx::compose_windows() {
        return; // no DirectComposition on this machine: the layered path above is the one that runs
    }
    let mut b = bar();
    b.frame(&view(3), &live(0));
    let p = b.frame(&view(3), &live(10_000));
    // SAFETY: a popup that is never shown, destroyed again below.
    unsafe {
        let hw = CreateWindowExW(WINDOW_EX_STYLE(gfx::window_ex()), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None).expect("window");
        assert!(b.surfaces().0.present(hw, 0, 0, 255), "the frame did not reach the window's visual");
        gfx::shape(hw, b.shape());
        gfx::commit();
        assert_eq!(b.surfaces().0.size(), (p.win.2, p.win.3));
        assert!(b.surfaces().0.pixels().is_empty(), "a composed frame lives on the GPU, not in a DIB");
        // the GPU goes away: the next frame makes a device, surfaces and the window's visual anew, and the frame is shown again
        gfx::lose_device();
        assert!(!b.surfaces().0.is_current(), "the lost device took the pixels");
        b.frame(&view(3), &live(10_016));
        assert!(b.surfaces().0.is_current() && b.surfaces().0.present(hw, 0, 0, 255), "the frame after the loss did not reach the window");
        gfx::commit();
        let _ = DestroyWindow(hw);
    }
    gfx::compose_off();
}

#[test]
fn the_region_is_the_bar_and_a_column_over_each_lifted_icon() {
    // a bottom bar: the 14 px strip above it gets a column per lifted icon, nothing else
    let r = bar_region((0, 14, 1440, 54), 16, 14, &[(100, 160), (-5, 30), (1400, 1500)]);
    assert_eq!(r[0], Rgn { x: 0, y: 14, w: 1440, h: 54, r: 16 });
    assert_eq!(&r[1..], &[Rgn { x: 100, y: 0, w: 60, h: 14, r: 0 }, Rgn { x: 0, y: 0, w: 30, h: 14, r: 0 }, Rgn { x: 1400, y: 0, w: 40, h: 14, r: 0 }]);
    // a side bar's window is the bar: no strip
    assert_eq!(bar_region((0, 0, 54, 900), 16, 0, &[(0, 40)]), vec![Rgn { x: 0, y: 0, w: 54, h: 900, r: 16 }]);
}

#[test]
fn hovering_an_app_lifts_it_out_of_the_region_and_leaving_takes_it_back() {
    let mut b = bar();
    let v = view(8);
    b.frame(&v, &live(0));
    b.frame(&v, &live(10_000));
    let at_rest = b.shape().map(<[Rgn]>::to_vec).expect("a shape at rest");
    assert_eq!(at_rest, vec![Rgn { x: 0, y: 14, w: 1440, h: 54, r: 0 }], "a flat bar at rest: its rectangle, the strip above it clicks through");
    // the pointer on app 3: its icon jumps up, and the column over it (the button and 10 px each side) is part of the region
    let hot = Live { hot: 3, ..live(10_000) };
    b.frame(&v, &hot);
    b.frame(&v, &Live { now: 10_450, ..hot });
    let r = b.layout().rect_of(3).expect("app 3");
    let lifted = b.shape().map(<[Rgn]>::to_vec).expect("a shape");
    assert_eq!(lifted.len(), 2, "the bar and one column over app 3 and its neighbours (they zoom a little too, the columns touch): {lifted:?}");
    assert!(lifted.iter().any(|g| g.y == 0 && (g.x as f32) <= r.x - 10.0 && ((g.x + g.w) as f32) >= r.x + r.w + 10.0), "{lifted:?}");
    // away again: the columns are gone once the icons are home
    b.frame(&v, &Live { now: 10_450, ..live(10_450) });
    b.frame(&v, &live(11_800));
    assert_eq!(b.shape().map(<[Rgn]>::to_vec), Some(at_rest));
    // the dock's and the floating bar's corners are round
    let mut f = view(8);
    f.style = Style::Floating;
    b.frame(&f, &live(12_000));
    assert_eq!(b.shape(), None, "the theme is changing: the whole window until it has settled");
    b.frame(&f, &live(13_000));
    assert_eq!(b.shape().map(|s| s[0].r), Some(16));
}

#[test]
fn a_dragged_app_button_follows_the_pointer_and_the_rest_of_the_bar_steps_back() {
    let mut b = bar();
    let v = view(8);
    b.frame(&v, &live(0));
    b.frame(&v, &live(10_000));
    let mid = |b: &Bar, key: i32| b.layout().rect_of(key).expect("an app button").cx();
    let (m2, m3, m8) = (mid(&b, 2), mid(&b, 3), mid(&b, 8));
    let shift = |b: &Bar, l: &Live, key: i32| app_shift(&b.lay, &b.motion, l, b.lay.items.iter().find(|it| it.key == key).unwrap(), false);
    let near = |a: f32, to: f32| (a - to).abs() < 1e-3;
    assert!(near(b.motion.val(BAR_KEY, DIM, 10_000), 0.0) && near(shift(&b, &live(10_000), 2), 0.0), "at rest nothing is dimmed or moved");

    // app 2 is picked up and carried 10 to the right, with the pointer still over it
    let d = Live { hot: 2, drag: Some((2, m2 + 10.0)), ..live(10_000) };
    b.frame(&v, &d);
    b.frame(&v, &Live { now: 10_500, ..d });
    assert!(near(b.motion.val(BAR_KEY, DIM, 10_500), 1.0), "the rest of the bar has stepped back");
    assert!(near(b.motion.val(2, CARRY, 10_500), 1.0) && near(b.motion.val(2, MARK, 10_500), 1.0), "the button is lifted and its slot marked");
    assert!(near(b.motion.val(3, CARRY, 10_500), 0.0) && near(b.motion.val(3, MARK, 10_500), 0.0));
    assert!(near(b.motion.val(2, LIFT, 10_500), 0.0) && near(b.motion.val(2, PLATE, 10_500), 0.0), "nothing lights up under the pointer while it carries");
    assert!(near(shift(&b, &Live { now: 10_500, ..d }, 2), 10.0), "it is where the pointer has it");

    // it passes app 3: the list is reordered, so slot 3 is its own now and slot 2 shows the app that stood in 3, which
    // starts from where it stood and glides over
    let d = Live { drag: Some((3, m3 - 5.0)), ..live(10_500) };
    b.frame(&v, &d);
    assert!(near(b.motion.val(2, SLIDE, 10_500), m3 - m2), "{}", b.motion.val(2, SLIDE, 10_500));
    assert!(near(b.motion.val(3, CARRY, 10_500), 1.0) && near(b.motion.val(2, CARRY, 10_500), 0.0), "the lift went with the button");
    assert!(near(b.motion.val(3, MARK, 10_500), 1.0) && near(b.motion.val(2, MARK, 10_500), 0.0), "and so did the mark");
    let d = Live { now: 11_500, ..d };
    b.frame(&v, &d);
    assert!(near(b.motion.val(2, SLIDE, 11_500), 0.0), "the neighbour has arrived");
    assert!(near(shift(&b, &d, 3), -5.0));
    // the rest of the bar is no place for an app button: it stops at the last one
    assert!(near(shift(&b, &Live { drag: Some((3, 5000.0)), ..d }, 3), m8 - m3));
    assert!(near(shift(&b, &Live { drag: Some((3, -5000.0)), ..d }, 3), mid(&b, 1) - m3));

    // let go: it glides into its slot from where the pointer left it, and the bar comes back
    b.frame(&v, &live(11_500));
    assert!(near(b.motion.val(3, SLIDE, 11_500), -5.0));
    b.frame(&v, &live(13_000));
    assert!(near(b.motion.val(3, SLIDE, 13_000), 0.0) && near(b.motion.val(3, CARRY, 13_000), 0.0) && near(b.motion.val(3, MARK, 13_000), 0.0));
    assert!(near(b.motion.val(BAR_KEY, DIM, 13_000), 0.0));
    assert!(!b.frame(&v, &live(13_000)).busy, "nothing moves any more");
}

#[test]
fn shapes() {
    let s = shape(Style::Dock, Side::Bottom, 2);
    assert_eq!((s.thick, s.inset, s.radius, s.outer(), s.reserve()), (72.0, 10.0, 22.0, 82.0, 82.0));
    let s = shape(Style::Floating, Side::Left, 0);
    assert_eq!((s.thick, s.outer(), s.reserve(), s.vert, s.left), (46.0, 54.0, 54.0, true, true));
}

#[test]
fn start_can_stand_at_the_far_end_before_the_gear_while_the_apps_stay_centred() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let mut v = view(8);
    let among = layout(&mut g, &v, &sh, 54.0, Some(1920.0), 0.0);
    let (start, gear) = (among.rect_of(0).expect("start"), among.rect_of(GEAR).expect("gear"));
    assert!(start.x > gear.x + 100.0, "Start is among the buttons: {start:?}");
    v.start_left = true;
    let left = layout(&mut g, &v, &sh, 54.0, Some(1920.0), 0.0);
    let (start, gear) = (left.rect_of(0).expect("start"), left.rect_of(GEAR).expect("gear"));
    assert!(start.x < 20.0 && gear.x > start.x + start.w - 1.0, "Start at the corner, the gear after it: {start:?} {gear:?}");
    let (first, last) = (left.rect_of(SEARCH).expect("search"), left.rect_of(8).expect("app 8"));
    assert!(((first.x + last.x + last.w) / 2.0 - 960.0).abs() < 1.0, "the rest stays centred: {first:?} {last:?}");
    assert_eq!(left.hit(start.cx(), start.cy()), 0, "a press on the corner button is Start");
    let dock = shape(Style::Dock, Side::Bottom, 1);
    let d = layout(&mut g, &v, &dock, 64.0, None, 0.0);
    assert!(d.rect_of(0).expect("start").x > d.rect_of(SEARCH).expect("search").x, "a dock keeps Start among its buttons");
}

#[test]
fn a_bar_on_another_monitor_holds_start_search_task_view_apps_and_the_clock_only() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let mut v = view(8);
    v.battery = Some((80, false));
    v.rec = Some("0:24".into());
    v.tray = vec![HICON(std::ptr::null_mut()); 2];
    let full = layout(&mut g, &v, &sh, 54.0, Some(1920.0), 0.0);
    v.full = false;
    let light = layout(&mut g, &v, &sh, 54.0, Some(1920.0), 0.0);
    let kinds = |l: &Layout| l.items.iter().map(|i| i.kind).collect::<Vec<_>>();
    for gone in [Kind::Gear, Kind::Chevron, Kind::Tray, Kind::Lang, Kind::Qs, Kind::Restart, Kind::Power, Kind::Rec] {
        assert!(kinds(&full).contains(&gone), "the whole bar has {gone:?}");
        assert!(!kinds(&light).contains(&gone), "the lighter bar has no {gone:?}");
    }
    let want = [Kind::Search, Kind::TaskView, Kind::Start, Kind::Clock, Kind::ShowDesk];
    assert!(want.iter().all(|k| kinds(&light).contains(k)));
    assert_eq!(kinds(&light).iter().filter(|k| **k == Kind::App).count(), 8);
    // the clock is at the end of the bar like the whole bar's; the apps stay in the middle of the 1920
    let clock = light.rect_of(CLOCK).expect("the clock");
    // ...less the show-desktop button's 12 px of room, and the 2 px gap before it
    assert!((clock.x + clock.w - 1896.0).abs() < 0.5, "{clock:?}");
    let sliver = light.rect_of(SHOWDESK).expect("the show-desktop button");
    assert_eq!((sliver.x, sliver.y, sliver.w, sliver.h), (1900.0, 0.0, 20.0, 54.0), "20 wide and the bar's height, to the bar's end");
    assert_eq!(light.hit(sliver.cx(), sliver.cy()), SHOWDESK);
    assert_eq!(light.hit(clock.x + clock.w + 1.0, clock.cy()), NONE, "the margin and the gap between the clock and the button");
    let (first, last) = (light.rect_of(SEARCH).expect("search"), light.rect_of(8).expect("app 8"));
    assert!(((first.x + last.x + last.w) / 2.0 - 960.0).abs() < 1.0, "the group is centred: {first:?} {last:?}");
    assert_eq!(light.hit(clock.cx(), clock.cy()), CLOCK);
    assert_eq!(light.hit(10.0, 27.0), NONE, "where the gear was there is nothing");
    // left-aligned like Windows 10: Start comes after a plain margin, there is no gear to make room for
    v.align_left = true;
    let left = layout(&mut g, &v, &sh, 54.0, Some(1920.0), 0.0);
    assert!(left.rect_of(SEARCH).expect("search").x < 30.0, "{:?}", left.rect_of(SEARCH));
    // the dock of a lighter bar is just as short as its content
    let dock = shape(Style::Dock, Side::Bottom, 1);
    v.align_left = false;
    let d = layout(&mut g, &v, &dock, 64.0, None, 0.0);
    v.full = true;
    let d_full = layout(&mut g, &v, &dock, 64.0, None, 0.0);
    assert!(d.bar.w < d_full.bar.w - 200.0, "{} vs {}", d.bar.w, d_full.bar.w);
}

#[test]
fn a_bar_stands_where_its_monitor_is_on_the_virtual_screen() {
    let mut b = bar();
    let v = view(3);
    b.frame(&v, &live(0));
    let at_origin = b.frame(&v, &live(10_000));
    // the monitor to the left of the primary one: its corner is at negative x; windows are placed there, the picture is the same
    b.set_origin((-1440, 0));
    let moved = b.frame(&v, &live(10_000));
    assert_eq!(moved.bar, (-1440 + at_origin.bar.0, at_origin.bar.1, at_origin.bar.2, at_origin.bar.3));
    assert_eq!(moved.win, (-1440, at_origin.win.1, at_origin.win.2, at_origin.win.3));
    assert_eq!(moved.rest.0, -1440 + at_origin.rest.0);
    let r = b.screen_rect(0).expect("start");
    let r0 = (r.0 + 1440, r.1, r.2 + 1440, r.3);
    b.set_origin((0, 0));
    b.frame(&v, &live(10_000));
    assert_eq!(b.screen_rect(0), Some(r0), "buttons are found where the windows are");
    // a monitor below the primary one
    b.set_origin((100, 900));
    let below = b.frame(&v, &live(10_000));
    assert_eq!((below.bar.0, below.bar.1), (100 + at_origin.bar.0, 900 + at_origin.bar.1));
}

#[test]
fn a_vertical_bars_show_desktop_button_is_its_width_and_18_high_at_the_bottom() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Left, 1);
    let lay = layout(&mut g, &view(3), &sh, 54.0, Some(900.0), 0.0);
    let s = lay.rect_of(SHOWDESK).expect("the button");
    // the column's end is 900 - 10 of padding; `margin: 4px 0 -2px` lets the button reach 2 px past it
    assert_eq!((s.x, s.w, s.h, s.y + s.h), (0.0, 54.0, 18.0, 892.0), "{s:?}");
    let clock = lay.rect_of(CLOCK).expect("the clock");
    assert!(clock.y + clock.h <= s.y - 4.0, "4 px of margin and the column's gap above it: {clock:?} {s:?}");
}

#[test]
fn the_show_desktop_button_lights_on_hover_and_on_and_the_pill_grows() {
    let mut b = bar();
    let v = view(3);
    b.frame(&v, &live(0));
    let at = |b: &Bar| b.layout().rect_of(SHOWDESK).expect("the button");
    let m = &b.motion;
    let rest = (m.val(SHOWDESK, BG, 0), m.val(SHOWDESK, SHD_PILL, 0));
    assert_eq!(rest, (0.0, 16.0));
    let r = at(&b);
    assert!((r.w - 20.0).abs() < 0.1, "{r:?}");
    b.frame(&v, &Live { hot: SHOWDESK, ..live(1_000) });
    b.frame(&v, &Live { hot: SHOWDESK, ..live(2_000) });
    let m = &b.motion;
    assert_eq!((m.val(SHOWDESK, BG, 2_000), m.val(SHOWDESK, SHD_PILL, 2_000)), (1.0, 26.0), "hover");
    b.frame(&v, &Live { hot: SHOWDESK, press: SHOWDESK, ..live(3_000) });
    b.frame(&v, &Live { hot: SHOWDESK, press: SHOWDESK, ..live(4_000) });
    assert_eq!(b.motion.val(SHOWDESK, SHD_PILL, 4_000), 20.0, "pressed");
    let on = View { desk_on: true, ..v };
    b.frame(&on, &live(5_000));
    b.frame(&on, &live(6_000));
    let m = &b.motion;
    assert_eq!((m.val(SHOWDESK, BG, 6_000), m.val(SHOWDESK, SHD_ON, 6_000), m.val(SHOWDESK, SHD_PILL, 6_000)), (1.0, 1.0, 26.0), "on, pointer away");
    b.frame(&on, &Live { hot: SHOWDESK, press: SHOWDESK, ..live(7_000) });
    b.frame(&on, &Live { hot: SHOWDESK, press: SHOWDESK, ..live(8_000) });
    assert_eq!(b.motion.val(SHOWDESK, SHD_PILL, 8_000), 26.0, "no pressed look while on");
}

#[test]
fn the_recording_button_stands_before_the_clock_and_takes_room_only_while_recording() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let mut v = view(3);
    let plain = layout(&mut g, &v, &sh, 54.0, Some(1440.0), 0.0);
    assert!(plain.rect_of(REC_I).is_none());
    v.rec = Some("0:24".into());
    let on = layout(&mut g, &v, &sh, 54.0, Some(1440.0), 0.0);
    let (rec, clock) = (on.rect_of(REC_I).expect("the button"), on.rect_of(CLOCK).expect("the clock"));
    assert_eq!(rec.h, 30.0, "`recbar` is 30 high");
    assert!((clock.x - (rec.x + rec.w) - 8.0).abs() < 0.01, "6 px of margin and the row's 2 px gap before the clock: {rec:?} {clock:?}");
    assert!(rec.w > 55.0 && rec.w < 70.0, "dot, time and padding: {}", rec.w);
    assert_eq!(on.hit(rec.cx(), rec.cy()), REC_I);
}

fn segs(cpu: i32, ram: i32) -> Vec<MonSeg> {
    vec![MonSeg { key: MON_CPU, pct: cpu, bars: [0.5; 12], net: None }, MonSeg { key: MON_RAM, pct: ram, bars: [0.5; 12], net: None }]
}

#[test]
fn the_load_capsule_stands_before_the_trays_arrow_in_the_sizes_of_the_design() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    // (bar size, the capsule's height, a ring segment's width, a graph segment's width)
    for (size, h, ring, graph) in [(0u8, 32.0, 68.0, 82.0), (1, 36.0, 78.0, 94.0), (2, 42.0, 93.0, 113.0)] {
        let sh = shape(Style::Classic, Side::Bottom, size);
        let mut v = View { size, mon: segs(23, 48), ..view(3) };
        let lay = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), 0.0);
        let (cpu, ram, arrow) = (lay.rect_of(MON_CPU).expect("cpu"), lay.rect_of(MON_RAM).expect("ram"), lay.rect_of(TAPP).expect("the arrow"));
        assert_eq!((cpu.w, cpu.h, ram.w), (ring, h - 4.0, ring), "size {size}: the segments are the capsule less its 2 px of padding");
        assert!((ram.x - (cpu.x + cpu.w) - 5.0).abs() < 0.01, "5 px between the segments");
        assert!((cpu.cy() - sh.thick / 2.0).abs() < 0.01, "in the middle of the bar");
        // after the capsule: its 2 px of padding, the group's gap, the rule with its 6 px margins, the gap again
        assert!((arrow.x - (ram.x + ram.w) - (2.0 + 2.0 + 6.0 + 1.0 + 6.0 + 2.0)).abs() < 0.01, "{ram:?} {arrow:?}");
        assert_eq!((lay.hit(cpu.cx(), cpu.cy()), lay.hit(ram.cx(), ram.cy()), lay.hit(cpu.x + cpu.w + 2.5, cpu.cy())), (MON_CPU, MON_RAM, NONE));
        v.mon_graph = true;
        let wide = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), 0.0);
        assert_eq!(wide.rect_of(MON_CPU).unwrap().w, graph, "size {size}: the graph is wider than the ring");
        // the number's column is fixed: 9 %, 10 % and 100 % take the same room
        let widths: Vec<f32> = [9, 10, 100].into_iter().map(|p| layout(&mut g, &View { mon: segs(p, p), ..v.clone() }, &sh, sh.thick, Some(1440.0), 0.0).rect_of(MON_RAM).unwrap().w).collect();
        assert!(widths.iter().all(|w| *w == graph), "{widths:?}");
        let d = mon_dim(size);
        assert_eq!((d.h, d.ring, d.graph, d.text, d.num, d.label), [(32.0, 18.0, (32.0, 17.0), 28.0, 11.5, 9.0), (36.0, 22.0, (38.0, 20.0), 31.0, 12.5, 9.5), (42.0, 26.0, (46.0, 24.0), 36.0, 14.5, 10.5)][usize::from(size)]);
    }
    // one widget on: one segment; none: no capsule and no rule of its own
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let one = layout(&mut g, &View { mon: segs(23, 48)[..1].to_vec(), ..view(3) }, &sh, sh.thick, Some(1440.0), 0.0);
    assert!(one.rect_of(MON_CPU).is_some() && one.rect_of(MON_RAM).is_none());
    let (none, with) = (layout(&mut g, &view(3), &sh, sh.thick, Some(1440.0), 0.0), layout(&mut g, &View { mon: segs(1, 1), ..view(3) }, &sh, sh.thick, Some(1440.0), 0.0));
    assert!(none.items.iter().all(|i| i.kind != Kind::Mon));
    assert_eq!(with.lines.len(), none.lines.len() + 1);
    assert_eq!(none.rect_of(TAPP).map(|r| r.x), with.rect_of(TAPP).map(|r| r.x), "the rest of the right group stays where it was");
}

#[test]
fn a_vertical_bar_stacks_the_segments_and_never_draws_the_graph() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Left, 1);
    let ring = layout(&mut g, &View { side: Side::Left, mon: segs(23, 48), ..view(3) }, &sh, sh.thick, Some(900.0), 0.0);
    let graph = layout(&mut g, &View { side: Side::Left, mon: segs(23, 48), mon_graph: true, ..view(3) }, &sh, sh.thick, Some(900.0), 0.0);
    let (cpu, ram) = (ring.rect_of(MON_CPU).unwrap(), ring.rect_of(MON_RAM).unwrap());
    assert_eq!(graph.rect_of(MON_CPU), Some(cpu), "the graph switch changes nothing on a vertical bar");
    // the capsule is the bar less 4 px each side, the segments 2 px inside it: the ring (22), 3 px, the number and the label
    assert_eq!((cpu.x, cpu.w), (6.0, sh.thick - 12.0));
    assert!((cpu.h - (7.0 + 22.0 + 3.0 + (12.5 + 9.5) * 1.1 + 1.0 + 6.0)).abs() < 0.01, "{cpu:?}");
    assert!((ram.y - (cpu.y + cpu.h) - 5.0).abs() < 0.01 && ram.x == cpu.x, "one under the other, 5 px apart");
    assert!(ram.y + ram.h < ring.rect_of(TAPP).unwrap().y, "above the tray's arrow");
}

#[test]
fn the_arc_glides_to_a_new_reading_and_only_a_segment_under_high_load_keeps_asking_for_frames() {
    if style::anim() != style::Anim::Full {
        return; // the timings below are the full motion's (the machine's own choice is read, like every frame does)
    }
    let mut b = bar();
    let calm = View { mon: segs(20, 48), ..view(3) };
    let p = b.frame(&calm, &live(0));
    assert!(!p.pulse);
    assert_eq!(b.motion.val(MON_CPU, ARC, 0), 20.0, "the first sight is where it is");
    b.frame(&View { mon: segs(60, 48), ..view(3) }, &live(10_000));
    let (mid, p) = (b.motion.val(MON_CPU, ARC, 10_350), b.frame(&View { mon: segs(60, 48), ..view(3) }, &live(10_350)));
    assert!(mid > 20.0 && mid < 60.0 && p.glide && !p.busy, "half way after .35 s, and not at every refresh: {mid}");
    let p = b.frame(&View { mon: segs(60, 48), ..view(3) }, &live(10_701));
    assert_eq!((b.motion.val(MON_CPU, ARC, 10_701), p.busy, p.glide, p.pulse), (60.0, false, false, false), "there after .7 s, and the bar is at rest");
    // the bars take .5 s where they are shown; behind the ring they ask for nothing
    let mut tall = segs(60, 48);
    tall[0].bars = [1.0; 12];
    assert!(!b.frame(&View { mon: tall.clone(), ..view(3) }, &live(15_000)).glide);
    tall[0].bars = [0.5; 12];
    let graph = |tall: &[MonSeg]| View { mon: tall.to_vec(), mon_graph: true, ..view(3) };
    b.frame(&graph(&tall), &live(19_000));
    tall[0].bars = [1.0; 12];
    assert!(b.frame(&graph(&tall), &live(20_000)).glide);
    assert!(b.motion.val(MON_CPU, BAR0 + 11, 20_250) < 1.0);
    assert_eq!(b.motion.val(MON_CPU, BAR0 + 11, 20_500), 1.0);
    // 85 % is high load: the segment breathes, so the bar wants its slow pulse (and nothing else)
    let hot = View { mon: segs(85, 48), ..view(3) };
    b.frame(&hot, &live(30_000));
    let p = b.frame(&hot, &live(40_000));
    assert!(p.pulse && !p.busy, "a pulse ten times a second, not a frame at every refresh");
    assert!(!b.frame(&View { mon: segs(84, 84), ..view(3) }, &live(50_000)).pulse);
    assert!(!b.frame(&view(3), &live(60_000)).pulse, "no widget: nothing pulses");
}

#[test]
fn a_lighter_bar_shows_the_chosen_tray_icons_and_an_arrow_before_its_clock_when_asked() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let icons = |n: usize| vec![HICON(std::ptr::null_mut()); n];
    let lighter = |tray2: bool, n: usize| View { full: false, tray2, tray: icons(n), screen: (1920.0, 1080.0), ..view(3) };
    let lay = layout(&mut g, &lighter(true, 3), &sh, sh.thick, Some(1920.0), 0.0);
    let x = |k: i32| lay.rect_of(k).unwrap_or_else(|| panic!("{k}")).x;
    let (a, arrow, clock) = (lay.rect_of(TAPP2 + 1).unwrap(), lay.rect_of(TAPP2).unwrap(), lay.rect_of(CLOCK).unwrap());
    assert_eq!((a.w, a.h, arrow.w, arrow.h), (34.0, 40.0, 32.0, 40.0), "`.ti` and the arrow");
    assert!(x(TAPP2 + 1) < x(TAPP2 + 2) && x(TAPP2 + 2) < x(TAPP2 + 3) && x(TAPP2 + 3) < arrow.x && arrow.x < clock.x, "icons, arrow, clock");
    assert!((x(TAPP2 + 2) - x(TAPP2 + 1) - 36.0).abs() < 0.01, "2 px apart");
    assert!((clock.x - (arrow.x + arrow.w) - (2.0 + 6.0 + 1.0 + 6.0 + 2.0)).abs() < 0.01, "a rule between the arrow and the clock");
    assert_eq!((lay.hit(a.cx(), a.cy()), lay.hit(arrow.cx(), arrow.cy())), (TAPP2 + 1, TAPP2));
    assert!(lay.rect_of(TAPP).is_none() && lay.rect_of(LANG).is_none(), "still the lighter bar: no main tray, no language");
    // nothing chosen: only the arrow
    let none = layout(&mut g, &lighter(true, 0), &sh, sh.thick, Some(1920.0), 0.0);
    assert!(none.rect_of(TAPP2).is_some() && none.rect_of(TAPP2 + 1).is_none());
    assert_eq!(none.rect_of(TAPP2).map(|r| r.x), Some(arrow.x), "the arrow keeps its place, the icons grow to its left");
    // the switch off: neither the icons nor the arrow, and the clock where it always was
    let off = layout(&mut g, &lighter(false, 3), &sh, sh.thick, Some(1920.0), 0.0);
    assert!(off.items.iter().all(|i| !matches!(i.kind, Kind::Tray | Kind::Chevron)));
    assert_eq!(off.rect_of(CLOCK).map(|r| r.x), Some(clock.x));
    // the whole bar is not touched by the switch: its own tray, under its own keys
    let full = layout(&mut g, &View { tray2: true, tray: icons(2), ..view(3) }, &sh, sh.thick, Some(1440.0), 0.0);
    assert!(full.rect_of(TAPP2).is_none() && full.rect_of(TAPP + 2).is_some());
    // nothing only in the tray's panel: no arrow, the kept icons stay (#596)
    let bare = layout(&mut g, &View { chevron: false, tray: icons(2), ..view(3) }, &sh, sh.thick, Some(1440.0), 0.0);
    assert!(bare.rect_of(TAPP).is_none() && bare.rect_of(TAPP + 1).is_some() && bare.rect_of(TAPP + 2).is_some());
    // a vertical lighter bar: the same, one under the other
    let vsh = shape(Style::Classic, Side::Left, 1);
    let v = layout(&mut g, &View { side: Side::Left, ..lighter(true, 2) }, &vsh, vsh.thick, Some(1080.0), 0.0);
    let (i1, i2, ar, cl) = (v.rect_of(TAPP2 + 1).unwrap(), v.rect_of(TAPP2 + 2).unwrap(), v.rect_of(TAPP2).unwrap(), v.rect_of(CLOCK).unwrap());
    assert!(i1.y < i2.y && i2.y < ar.y && ar.y < cl.y);
}

#[test]
fn a_blinking_icon_of_a_lighter_bar_asks_for_the_slow_pulse() {
    if style::anim() != style::Anim::Full {
        return; // nothing flickers under reduced motion
    }
    let mut b = bar();
    let v = View { full: false, tray2: true, tray: vec![HICON(std::ptr::null_mut()); 2], blink: vec![false, true], ..view(3) };
    b.frame(&v, &live(0));
    assert!(b.frame(&v, &live(10_000)).pulse);
    assert!(!b.frame(&View { blink: vec![false, false], ..v.clone() }, &live(20_000)).pulse, "it stopped blinking");
    assert!(!b.frame(&View { tray2: false, ..v }, &live(30_000)).pulse, "the switch is off: the icon is not shown");
}

#[test]
fn optional_buttons_follow_visibility_and_keep_overflow_safe() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("direct2d");
    for style in style::ALL {
        for side in [Side::Bottom, Side::Left, Side::Right] {
            for mask in 0u32..64 {
                let v = View { style, side, buttons: std::array::from_fn(|i| mask & (1 << i) != 0), ..view(3) };
                let sh = shape(v.style, v.side, v.size);
                let lay = layout(&mut g, &v, &sh, sh.thick, Some(1440.0), 0.0);
                for (i, key) in [GEAR, SEARCH, TASKVIEW, LANG, POW_R, POW_S].into_iter().enumerate() {
                    assert_eq!(lay.rect_of(key).is_some(), v.buttons[i]);
                }
                assert!(lay.rect_of(0).is_some());
                let crowded = View { start_left: true, ..View { apps: view(80).apps, ..v } };
                let _ = layout(&mut g, &crowded, &sh, sh.thick, Some(800.0), 0.0);
            }
        }
    }
}

/// "Never combine": the bar's buttons are the windows'. Each is an app button like any other, so several windows of two apps
/// stand side by side in place, and more windows than the bar has room for shrink and then leave off the last, as too many apps do:
/// on every side, in every style, on the whole bar and on another monitor's lighter one.
#[test]
fn a_button_for_every_window_is_laid_out_like_any_app_button_and_too_many_give_way() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("direct2d");
    // Start, a pin with three windows, a pin that is not running, a pin with two windows, then `more` apps of four windows each
    let buttons = |more: usize, split: bool| -> Vec<AppView> {
        let b = |pin, n: usize, at: usize| crate::Btn { pin, wins: (0..n).map(|k| (at + k + 1) as _).collect(), icon: std::ptr::null_mut(), app: 0 };
        let mut apps = vec![b(None, 0, 0), b(Some(0), 3, 0), b(Some(1), 0, 0), b(Some(2), 2, 10)];
        apps.extend((0..more).map(|i| b(Some(3 + i), 4, 100 + 10 * i)));
        let btns = crate::btns_of(apps, split, &mut Vec::new(), |_| std::ptr::null_mut());
        btns.iter().skip(1).map(|b| AppView { wins: b.wins.len(), ..view(1).apps.remove(0) }).collect()
    };
    assert_eq!(buttons(0, false).iter().map(|a| a.wins).collect::<Vec<_>>(), [3, 0, 2]);
    assert_eq!(buttons(0, true).iter().map(|a| a.wins).collect::<Vec<_>>(), [1, 1, 1, 0, 1, 1], "one window a button; the idle pin stays");
    for style in style::ALL {
        for side in [Side::Bottom, Side::Left, Side::Right] {
            for full in [true, false] {
                let sh = shape(style, side, 1);
                let along = if sh.vert { 900.0 } else { 1440.0 };
                let lay_of = |g: &mut Gfx, apps: Vec<AppView>| layout(g, &View { style, side, full, apps, ..view(0) }, &sh, sh.thick, (!sh.dock).then_some(along), 0.0);
                // (start, length) of the app buttons along the bar, in order
                let spans = |l: &Layout| l.items.iter().filter(|i| i.kind == Kind::App).map(|i| if sh.vert { (i.rect.y, i.rect.h) } else { (i.rect.x, i.rect.w) }).collect::<Vec<_>>();
                let at = format!("{style:?} {side:?} full: {full}");
                let few = lay_of(&mut g, buttons(0, true));
                let s = spans(&few);
                assert_eq!(s.len(), 6, "{at}");
                assert!(s.iter().all(|x| x.1 == s[0].1) && s[0].1 >= 38.0, "all of one full size: {at} {s:?}");
                assert_eq!((1..=6).map(|k| few.hit(few.rect_of(k).unwrap().cx(), few.rect_of(k).unwrap().cy())).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6], "{at}");
                // 5 + 4 * 30 windows: no bar has room for them
                let many = lay_of(&mut g, buttons(30, true));
                let s = spans(&many);
                assert!(!s.is_empty() && s.len() < 126, "the last are left off: {at} {}", s.len());
                assert!(s.iter().all(|x| x.1 >= 20.0), "none thinner than a button can be: {at} {s:?}");
                assert!(s.windows(2).all(|w| w[1].0 >= w[0].0 + w[0].1), "none over another: {at} {s:?}");
                let clock = many.rect_of(CLOCK).map(|r| if sh.vert { r.y } else { r.x }).expect("the clock");
                let end = s.last().map_or(0.0, |x| x.0 + x.1);
                assert!(end <= clock, "clear of the right group: {at} {end} {clock}");
                assert!(if sh.vert { many.bar.h } else { many.bar.w } <= along, "the bar stays on its screen: {at} {:?}", many.bar);
            }
        }
    }
}
#[test]
fn a_charging_battery_fills_bar_by_bar_and_wants_a_frame_only_at_its_steps() {
    let charging = Some((40, true));
    // none to four, one more every 400 ms, then over again
    assert_eq!((0..6).map(|i| charge_bars(charging, true, i * CHARGE_STEP_MS)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), Some(3), Some(4), Some(0)]);
    assert_eq!(charge_bars(charging, true, CHARGE_STEP_MS - 1), Some(0));
    // it stands still: full on the charger, on its own power, no battery, the motion switched off
    assert_eq!(charge_bars(Some((100, true)), true, 800), None);
    assert_eq!(charge_bars(Some((40, false)), true, 800), None);
    assert_eq!(charge_bars(None, true, 800), None);
    assert_eq!(charge_bars(charging, false, 800), None);
    // the bar asks for its slow steps while the bars show, never for a frame at every refresh, and for nothing without them
    let mut b = bar();
    let v = View { battery: charging, ..view(3) };
    b.frame(&v, &live(10_000));
    let p = b.frame(&v, &live(20_000));
    assert_eq!(p.steps, style::anim() == style::Anim::Full, "the bar's own animations decide (the machine's choice is read)");
    assert!(!p.busy && !p.pulse);
    assert!(!b.frame(&View { effects: false, ..v.clone() }, &live(30_000)).steps, "Windows' animation effects are off");
    assert!(!b.frame(&View { battery: Some((100, true)), ..v.clone() }, &live(40_000)).steps, "full: a steady state");
    assert!(!b.frame(&view(3), &live(50_000)).steps, "no battery is shown: nothing to step");
}

#[test]
fn a_chosen_app_icon_size_is_drawn_and_loaded_at_that_size() {
    // Auto is the design's own: 30 dip (the dock's 40), from a 64 px picture
    assert_eq!([painter::icon_size(0, false, false), painter::icon_size(0, true, false)], [30.0, 40.0]);
    assert_eq!([crate::icon_load_px(0, 1.0), crate::icon_load_px(0, 1.5)], [64, 96]);
    // a size of the row is that size in every style, and its picture is the shell's own for it on this screen: none is stretched
    for px in winrust_common::style::APP_ICON_SIZES.into_iter().skip(1) {
        assert_eq!([painter::icon_size(px, false, false), painter::icon_size(px, true, false)], [f32::from(px); 2], "{px}");
    }
    assert_eq!([crate::icon_load_px(16, 1.0), crate::icon_load_px(20, 1.25), crate::icon_load_px(32, 1.5)], [16, 25, 48]);
}

/// The app buttons of a layout along a horizontal bar: (key, x, width, height), and the "+N" button's rect.
fn apps_of(l: &Layout) -> (Vec<(i32, f32, f32, f32)>, Option<Rect>) {
    (l.items.iter().filter(|i| i.kind == Kind::App).map(|i| (i.key, i.rect.x, i.rect.w, i.rect.h)).collect(), l.items.iter().find(|i| i.kind == Kind::More).map(|i| i.rect))
}

fn lay_1440(g: &mut Gfx, v: &View) -> Layout {
    let sh = shape(v.style, v.side, v.size);
    layout(g, v, &sh, sh.thick, (!sh.dock).then_some(1440.0), 0.0)
}

fn com() -> Gfx {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    Gfx::new(1.0).expect("direct2d")
}

/// The design's 1440 px screen: its dock holds 14 apps as they are and 16 smaller ones, its other bars 9 and 11; one more
/// and the last go under "+N".
#[test]
fn icons_get_smaller_before_any_button_goes_under_plus_n_and_the_designs_screen_holds_what_the_design_says() {
    let mut g = com();
    for (style, fit, small, (w, h), (sw, sh_), more) in [(Style::Dock, 14, 16, (52.0, 56.0), (44.0, 48.0), (44.0, 48.0)), (Style::Classic, 9, 11, (42.0, 42.0), (36.0, 42.0), (42.0, 42.0)), (Style::Floating, 9, 11, (42.0, 42.0), (36.0, 42.0), (42.0, 42.0))] {
        for n in 1..=30usize {
            let l = lay_1440(&mut g, &View { style, ..view(n) });
            let (apps, plus) = apps_of(&l);
            let at = format!("{style:?} {n}");
            assert_eq!(l.small, n > fit, "{at}");
            assert_eq!(l.hidden, if n > small { n - apps.len() } else { 0 }, "{at}");
            assert_eq!(plus.is_some(), n > small, "{at}");
            assert!(apps.iter().all(|a| (a.2, a.3) == if n > fit { (sw, sh_) } else { (w, h) }), "{at} {apps:?}");
            // the buttons that stay are the first ones, with the keys they always had
            assert_eq!(apps.iter().map(|a| a.0).collect::<Vec<_>>(), (1..=(n - l.hidden) as i32).collect::<Vec<_>>(), "{at}");
            if let Some(p) = plus {
                assert!(l.hidden >= 2, "\"+1\" would take the place of the one button it hides: {at}");
                assert_eq!((p.w, p.h), more, "{at}");
                let last = apps.last().expect("some buttons stay");
                assert!(p.x >= last.1 + last.2 && p.x + p.w <= l.rect_of(CLOCK).unwrap().x && l.bar.w <= 1440.0, "after the last button, clear of the right group, on the screen: {at}");
                // a hidden button's key leads to "+N": that is where its jump list opens and its window flies when minimized
                assert_eq!((l.rect_of(n as i32), l.hit(p.cx(), p.cy())), (Some(p), MORE), "{at}");
            }
        }
    }
}

#[test]
fn with_the_switch_off_icons_never_shrink_and_plus_n_comes_sooner() {
    let mut g = com();
    for (style, fit, size) in [(Style::Dock, 14, (52.0, 56.0)), (Style::Classic, 9, (42.0, 42.0))] {
        for n in 1..=30usize {
            let l = lay_1440(&mut g, &View { style, shrink: false, ..view(n) });
            let (apps, plus) = apps_of(&l);
            assert!(!l.small && apps.iter().all(|a| (a.2, a.3) == size), "{style:?} {n} {apps:?}");
            assert_eq!((l.hidden > 0, plus.is_some()), (n > fit, n > fit), "{style:?} {n}");
            assert!(plus.is_none_or(|p| (p.w, p.h) == if style == Style::Dock { (48.0, 56.0) } else { (42.0, 42.0) }));
        }
    }
}

/// The switch and the whole of this change are about a bar that is short of room: one whose buttons fit is laid out to the
/// pixel as it always was, whichever way the switch stands.
#[test]
fn a_bar_whose_buttons_fit_is_laid_out_as_it_always_was_whichever_way_the_switch_stands() {
    let mut g = com();
    for style in style::ALL {
        for side in [Side::Bottom, Side::Left, Side::Right] {
            for (align_left, fit) in [(false, false), (true, false), (false, true)] {
                let v = View { style, side, align_left, fit, ..view(8) };
                let sh = shape(style, side, 1);
                let lay = |g: &mut Gfx, v: &View| layout(g, v, &sh, sh.thick, (!sh.dock).then_some(if sh.vert { 900.0 } else { 1440.0 }), 0.0);
                let (on, off) = (lay(&mut g, &v), lay(&mut g, &View { shrink: false, ..v.clone() }));
                let rects = |l: &Layout| l.items.iter().map(|i| (i.key, i.rect)).collect::<Vec<_>>();
                assert_eq!((rects(&on), on.bar, on.small, on.hidden), (rects(&off), off.bar, false, 0), "{style:?} {side:?}");
                assert!(on.items.iter().all(|i| i.kind != Kind::More));
                let b = on.rect_of(1).unwrap();
                assert!(sh.vert || (b.w, b.h) == if sh.dock { (52.0, 56.0) } else { (42.0, 42.0) }, "{style:?} {side:?} {b:?}");
            }
        }
    }
    // the mockup's own bar, to the pixel: `classic_bar_matches_the_mockup_numbers` holds the numbers
}

/// The design has no "+N" for a bar on the left or the right: its buttons shrink evenly and the last are left off, as before.
#[test]
fn a_vertical_bar_has_no_plus_n() {
    let mut g = com();
    for style in style::ALL {
        for side in [Side::Left, Side::Right] {
            let sh = shape(style, side, 1);
            let l = layout(&mut g, &View { style, side, ..view(60) }, &sh, sh.thick, (!sh.dock).then_some(900.0), 0.0);
            assert!(l.items.iter().all(|i| i.kind != Kind::More) && l.hidden == 0 && !l.small, "{style:?} {side:?}");
        }
    }
}

#[test]
fn plus_n_runs_when_a_hidden_app_runs_and_asks_when_a_hidden_app_asks() {
    let mut v = view(20);
    for a in &mut v.apps {
        a.wins = 0;
    }
    assert_eq!(behind_more(&v, 9), (false, false));
    v.apps[10].flash = true; // a button that is on the bar: its own business
    v.apps[10].wins = 1;
    assert_eq!(behind_more(&v, 9), (false, false));
    v.apps[11].wins = 2;
    assert_eq!(behind_more(&v, 9), (true, false));
    v.apps[19].flash = true;
    assert_eq!(behind_more(&v, 9), (true, true));
    assert_eq!(behind_more(&v, 0), (false, false), "no \"+N\": nothing behind it");
}

#[test]
fn icons_of_shrunken_buttons_are_the_designs_26_and_32_unless_a_smaller_size_was_chosen() {
    assert_eq!((icon_size(0, false, false), icon_size(0, false, true), icon_size(0, true, false), icon_size(0, true, true)), (30.0, 26.0, 40.0, 32.0));
    assert_eq!((icon_size(20, false, true), icon_size(20, true, true), icon_size(32, false, true)), (20.0, 20.0, 26.0));
}

#[test]
fn plus_n_lights_under_the_pointer_and_while_its_popup_is_open() {
    let mut b = bar();
    let v = View { style: Style::Dock, ..view(26) };
    b.frame(&v, &live(0));
    let p = b.layout().rect_of(MORE).expect("26 apps: the dock has \"+N\"");
    assert_eq!(b.layout().hit(p.cx(), p.cy()), MORE);
    assert!(!b.frame(&v, &live(2_000)).busy && b.motion.val(MORE, BG, 2_000) == 0.0, "at rest it asks for no frames");
    b.frame(&v, &Live { hot: MORE, ..live(3_000) });
    assert!(!b.frame(&v, &Live { hot: MORE, ..live(4_000) }).busy && b.motion.val(MORE, BG, 4_000) == 1.0, "lit under the pointer, and still");
    b.frame(&v, &live(5_000));
    b.frame(&v, &Live { more: true, ..live(6_000) });
    assert!(!b.frame(&v, &Live { more: true, ..live(7_000) }).busy && b.motion.val(MORE, BG, 7_000) == 1.0, "lit while its popup is open, and still");
    b.frame(&v, &live(8_000));
    assert!(!b.frame(&v, &live(9_000)).busy && b.motion.val(MORE, BG, 9_000) == 0.0, "and dark again once it closed");
}

fn glass(density: style::GlassDensity, tint: style::GlassTint, solid: bool) -> Glass {
    Glass { density, tint, rim: true, solid, lift: true, ..Glass::default() }
}

#[test]
fn the_glass_plate_is_the_designs_tint_at_the_designs_density() {
    use style::{GlassDensity::{Clear, Frosted, Regular}, GlassTint::{Bar, Dark, Light}};
    let own = Rgba::new(0.2, 0.3, 0.4, 1.0);
    let of = |g: Glass| {
        let p = g.plate(own);
        ((p.r * 255.0).round() as u8, (p.g * 255.0).round() as u8, (p.b * 255.0).round() as u8, p.a)
    };
    // dark mode: the bar's own colour, or the design's dark; 20 / 42 / 62 %
    style::with_light(Some(false), || {
        assert_eq!([Clear, Regular, Frosted].map(|d| of(glass(d, Bar, false))), [(51, 77, 102, 0.2), (51, 77, 102, 0.42), (51, 77, 102, 0.62)]);
        assert_eq!(of(glass(Regular, Dark, false)), (10, 12, 18, 0.42));
        assert_eq!([Clear, Regular, Frosted].map(|d| of(glass(d, Light, false))), [(255, 255, 255, 0.3), (255, 255, 255, 0.5), (255, 255, 255, 0.7)]);
        assert!(!glass(Regular, Bar, false).light() && !glass(Regular, Dark, false).light() && glass(Regular, Light, false).light());
        // solid: the same colour, 96 % (94 % when light), and no sheen
        assert_eq!((of(glass(Clear, Bar, true)), of(glass(Frosted, Light, true))), ((51, 77, 102, 0.96), (255, 255, 255, 0.94)));
        assert_eq!((glass(Regular, Bar, false).sheen(), glass(Regular, Light, false).sheen(), glass(Regular, Bar, true).sheen()), (Some((0.07, 0.02)), Some((0.22, 0.08)), None));
    });
    // light mode: "the bar's colour" is light glass too; the dark tint stays dark
    style::with_light(Some(true), || {
        assert_eq!(of(glass(Regular, Bar, false)), (255, 255, 255, 0.5));
        assert!(glass(Regular, Bar, false).light() && !glass(Regular, Dark, false).light());
        assert_eq!(of(glass(Regular, Dark, false)), (10, 12, 18, 0.42));
    });
}

#[test]
fn a_glass_bar_wants_a_blur_of_its_own_shape_and_no_more_frames_than_a_plain_one() {
    use style::{GlassDensity::Regular, GlassTint::Bar};
    let mut b = bar();
    let rest = |b: &mut super::Bar, v: &View, t: u64| {
        b.frame(v, &live(t));
        b.frame(v, &live(t + 5_000))
    };
    // off: nothing is asked of the system, and the dock's corner is its 22
    let plain = View { style: Style::Dock, ..view(3) };
    let p = rest(&mut b, &plain, 0);
    assert_eq!((p.glass, p.busy, b.shape().map(|s| s[0].r)), (None, false, Some(22)));
    // glass: a blur behind the bar with the rounder corner, 42 % of the dock's 64; at rest it wants no frame, no pulse, no step
    let on = View { glass: Some(glass(Regular, Bar, false)), ..plain.clone() };
    let p = rest(&mut b, &on, 10_000);
    assert_eq!((p.glass, p.busy, p.pulse, p.steps), (Some(27), false, false, false));
    assert!(p.shadow.is_some() && p.alpha == 255);
    // solid: the same shape, and no blur is asked for
    let p = rest(&mut b, &View { glass: Some(glass(Regular, Bar, true)), ..plain.clone() }, 20_000);
    assert_eq!((p.glass, p.busy, b.shape().map(|s| s[0].r)), (None, false, Some(27)));
    // the flat bar: square glass, and it casts the shadow that the plain flat bar does not have
    let mut b = bar();
    assert!(rest(&mut b, &view(3), 0).shadow.is_none());
    let p = rest(&mut b, &View { glass: Some(glass(Regular, Bar, false)), ..view(3) }, 10_000);
    assert!(p.glass == Some(0) && p.shadow.is_some() && !p.busy);
}

#[test]
fn the_plate_under_the_buttons_is_the_bars_colour_without_glass_and_the_tint_with_it() {
    use style::{GlassDensity::Regular, GlassTint::Dark};
    let mut b = bar();
    // a point of the flat bar where nothing stands: between the gear and the centre group, in the middle of its height
    let at = |b: &super::Bar| {
        let px = b.surfaces().0.pixels()[((HEAD + 27.0) as usize) * 1440 + 200];
        ((px >> 24) as u8, (px >> 16) as u8, (px >> 8) as u8, px as u8)
    };
    let pre = |c: f32, a: f32| (c * a * 255.0).round() as u8;
    b.frame(&view(3), &live(0));
    b.frame(&view(3), &live(5_000));
    let bg = Palette::now().bg;
    assert_eq!(at(&b), (217, pre(bg.r, 0.85), pre(bg.g, 0.85), pre(bg.b, 0.85)), "no glass: the colour at the bar's opacity, as ever");
    let solid = View { glass: Some(glass(Regular, Dark, true)), ..view(3) };
    b.frame(&solid, &live(10_000));
    b.frame(&solid, &live(15_000));
    assert_eq!(at(&b), (245, 10, 12, 17), "solid glass: rgb(10,12,18) at 96 %, whatever the bar's opacity is");
    // glass lets the desktop through: the tint at 42 % and the sheen over it (5 % of white at the middle of the bar)
    let on = View { glass: Some(glass(Regular, Dark, false)), ..view(3) };
    b.frame(&on, &live(20_000));
    b.frame(&on, &live(25_000));
    let (a, ..) = at(&b);
    assert!((112..=118).contains(&a), "about 45 % opaque: {a}");
}

#[test]
fn only_the_dock_has_a_rule_before_its_right_group_glass_or_not() {
    use style::{GlassDensity::Regular, GlassTint::Bar};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: COM for WIC on the test thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).expect("the renderer");
    let mut rules = |style: Style, side: Side, on: bool| {
        let v = View { style, side, glass: on.then(|| glass(Regular, Bar, false)), ..view(4) };
        let sh = shape(style, side, 1);
        let l = layout(&mut g, &v, &sh, sh.thick, (!sh.dock).then_some(if sh.vert { 900.0 } else { 1440.0 }), 0.0);
        l.lines.iter().filter(|x| x.group).count()
    };
    // (the design's glass drew it on the flat and the floating bar as well; the owner found it cuts the bar in two)
    for on in [false, true] {
        for side in [Side::Bottom, Side::Left] {
            assert_eq!([Style::Classic, Style::Floating].map(|s| rules(s, side, on)), [0, 0]);
        }
        assert_eq!(rules(Style::Dock, Side::Bottom, on), 1);
    }
}

/// The design's caps do not depend on what stands in the right group: a load capsule, a battery, tray icons or a long clock
/// make the centre group slide aside, as it always did, and only buttons that do not fit beside them go further.
#[test]
fn a_wide_right_group_does_not_send_buttons_under_plus_n_while_they_fit() {
    let mut g = com();
    // (the dock is as long as its contents and has 60 px to spare on that screen beside its 14 apps: a battery fits there,
    // a load capsule does not, and then its buttons do give way)
    let wide = |style, n: usize| if style == Style::Dock { View { style, battery: Some((80, false)), ..view(n) } } else { View { style, mon: segs(90, 60), battery: Some((80, false)), unread: 2, time: "03:57:42 PM".into(), ..view(n) } };
    for (style, fit, small) in [(Style::Classic, 9, 11), (Style::Floating, 9, 11), (Style::Dock, 14, 16)] {
        for n in 1..=small + 1 {
            let (plain, l) = (lay_1440(&mut g, &View { style, ..view(n) }), lay_1440(&mut g, &wide(style, n)));
            assert!(l.bar.x + l.bar.w - group_right_start(&l) > plain.bar.x + plain.bar.w - group_right_start(&plain) + 20.0, "the right group is wider: {style:?}");
            assert_eq!((l.small, l.hidden), (n > fit, plain.hidden), "{style:?} {n}");
            let (apps, plus) = apps_of(&l);
            let end = plus.map_or_else(|| apps.last().map_or(0.0, |a| a.1 + a.2), |p| p.x + p.w);
            assert!(end <= group_right_start(&l) && l.bar.w <= 1440.0, "clear of the right group, on the screen: {style:?} {n}");
        }
    }
    // and when they do not fit beside it (a 1000 px bar), the bar goes as far as it must
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let l = layout(&mut g, &wide(Style::Classic, 8), &sh, sh.thick, Some(1000.0), 0.0);
    let (apps, plus) = apps_of(&l);
    assert!(l.small && l.hidden > 0 && plus.is_some_and(|p| p.x + p.w <= group_right_start(&l)) && !apps.is_empty(), "{apps:?} {plus:?}");
}

/// Where the right group begins: the leftmost of its items (the capsule, the arrow, or the clock).
fn group_right_start(l: &Layout) -> f32 {
    l.items.iter().filter(|i| !matches!(i.kind, Kind::App | Kind::More) && i.rect.x > l.rect_of(0).map_or(0.0, |r| r.x)).map(|i| i.rect.x).fold(f32::INFINITY, f32::min)
}

/// The glass dock is as high as its icons ask (the design's `hP`: 56, 64, 72, 80), its buttons and icons with it; without
/// glass, and on the other bars, nothing of this changes.
#[test]
fn the_glass_dock_is_as_big_as_its_icons() {
    use style::DockIcon::{L, M, S, Xl};
    let g = |icon| Glass { icon, ..Glass::default() };
    let dock = shape(Style::Dock, Side::Bottom, 1);
    assert_eq!([S, M, L, Xl].map(|i| dock.on(Some(g(i))).thick), [56.0, 64.0, 72.0, 80.0]);
    assert_eq!([S, M, L, Xl].map(|i| g(i).dock_app()), [(44.0, 48.0, 32.0), (52.0, 56.0, 40.0), (58.0, 64.0, 46.0), (64.0, 72.0, 52.0)]);
    assert_eq!((dock.on(Some(g(M))).radius, dock.on(Some(g(Xl))).radius), (27.0, 34.0)); // 42 % of the height
    assert_eq!(dock.on(None), dock);
    let flat = shape(Style::Classic, Side::Bottom, 1);
    assert_eq!(flat.on(Some(g(Xl))), flat);
    // the buttons: the design's 14 fit the 1440 px screen at M, 16 at S, 12 at L, 11 at XL, and not one more
    let mut b = bar();
    for (icon, fit) in [(S, 16), (M, 14), (L, 12), (Xl, 11)] {
        let mut hidden = |n: usize| {
            b.frame(&View { style: Style::Dock, glass: Some(g(icon)), shrink: false, ..view(n) }, &live(0));
            let app = b.layout().rect_of(1).unwrap();
            assert_eq!((app.w, app.h), (g(icon).dock_app().0, g(icon).dock_app().1), "{icon:?}");
            b.layout().hidden
        };
        assert!(hidden(fit) == 0 && hidden(fit + 1) > 0, "{icon:?}");
    }
}

/// Search on a glass bar: a field of 216 by 40 in place of the button (a horizontal bar only), and none without the button.
#[test]
fn search_is_a_field_on_a_glass_bar_that_asks_for_one() {
    let field = Glass { field: true, ..Glass::default() };
    let mut b = bar();
    let size = |b: &mut super::Bar, v: &View| {
        b.frame(v, &live(0));
        b.layout().rect_of(SEARCH).map(|r| (r.w, r.h))
    };
    assert_eq!(size(&mut b, &view(3)), Some((42.0, 42.0)));
    assert_eq!(size(&mut b, &View { glass: Some(Glass::default()), ..view(3) }), Some((42.0, 42.0)));
    assert_eq!(size(&mut b, &View { glass: Some(field), ..view(3) }), Some((216.0, 40.0)));
    assert_eq!(size(&mut b, &View { glass: Some(field), style: Style::Dock, ..view(3) }), Some((216.0, 40.0)));
    let mut none = View { glass: Some(field), ..view(3) };
    none.buttons[1] = false;
    assert_eq!(size(&mut b, &none), None);
    let mut b = bar();
    assert_eq!(size(&mut b, &View { glass: Some(field), side: Side::Left, ..view(3) }).map(|s| s.0 < 100.0), Some(true), "a side bar keeps the button");
}

/// The icon under the pointer on glass: 4 px up and 1.14 (its neighbours 2 px and 1.05) within .2 s, nothing with "Lift on
/// hover" off, and once the pointer has left nothing moves and no frame is wanted.
#[test]
fn on_glass_the_hovered_icon_lifts_a_little_and_rests_when_the_pointer_leaves() {
    let v = |lift: bool| View { style: Style::Dock, glass: Some(Glass { lift, ..Glass::default() }), ..view(5) };
    let mut b = bar();
    b.frame(&v(true), &live(0));
    b.frame(&v(true), &live(5_000));
    let over = |t: u64, hot: i32| Live { hot, ..live(t) };
    b.frame(&v(true), &over(10_000, 3));
    let p = b.frame(&v(true), &over(10_500, 3));
    let m = &b.motion;
    assert_eq!([3, 2, 4, 1].map(|k| (m.val(k, LIFT, 10_500), m.val(k, ZOOM, 10_500))), [(-4.0, 1.14), (-2.0, 1.05), (-2.0, 1.05), (0.0, 1.0)]);
    assert!(!p.busy, "at rest under the pointer");
    // the pointer leaves: back within the design's .2 s (the shadow's key runs on a little), then no more frames
    b.frame(&v(true), &over(11_000, NONE));
    let p = b.frame(&v(true), &over(11_600, NONE));
    assert_eq!((b.motion.val(3, LIFT, 11_600), b.motion.val(3, ZOOM, 11_600), p.busy), (0.0, 1.0, false));
    // switched off: the icon stays where it is, and the strip above the bar catches nothing
    let mut b = bar();
    b.frame(&v(false), &live(0));
    b.frame(&v(false), &over(5_000, 3));
    b.frame(&v(false), &over(5_600, 3));
    assert_eq!((b.motion.val(3, LIFT, 5_600), b.motion.val(3, ZOOM, 5_600)), (0.0, 1.0));
    // without glass the hover is the one it always was
    let mut b = bar();
    let plain = View { style: Style::Dock, ..view(5) };
    b.frame(&plain, &live(0));
    b.frame(&plain, &over(5_000, 3));
    b.frame(&plain, &over(6_000, 3));
    assert_eq!((b.motion.val(3, LIFT, 6_000), b.motion.val(3, ZOOM, 6_000)), (-6.0, 1.24));
}

/// Slid away over a full-screen window, a glass bar leaves its tab: the strip above the bar stays at the screen's edge with a
/// 168 px button in its middle, and the window is not hidden. Without the tab the bar is gone as before.
#[test]
fn a_bar_that_leaves_its_tab_keeps_the_strip_at_the_edge() {
    let v = View { style: Style::Dock, glass: Some(Glass::default()), ..view(5) };
    let mut b = bar();
    b.frame(&v, &live(0));
    let rest = b.frame(&v, &live(5_000));
    let away = |tab: bool, t: u64| Live { hidden: true, tab, ..live(t) };
    b.frame(&v, &away(true, 10_000));
    let p = b.frame(&v, &away(true, 15_000));
    assert!(!p.gone && !p.busy);
    assert_eq!(p.win.1 + (HEAD as i32), 900, "the strip is the last 14 px of the screen");
    let parts = b.shape().unwrap();
    assert!(parts.iter().any(|r| (r.w, r.h, r.y) == (168, HEAD as i32, 0) && r.x == rest.win.2 / 2 - 84), "{parts:?}");
    // no tab (a plain bar, "Hidden", a game in front): gone, as it always was
    let mut b = bar();
    b.frame(&v, &live(0));
    b.frame(&v, &away(false, 10_000));
    assert!(b.frame(&v, &away(false, 15_000)).gone);
    // a side bar has no strip to draw it in
    let mut b = bar();
    let side = View { side: Side::Left, ..v.clone() };
    b.frame(&side, &live(0));
    b.frame(&side, &away(true, 10_000));
    assert!(b.frame(&side, &away(true, 15_000)).gone);
}

#[test]
fn the_charge_of_the_devices_stands_before_the_quick_settings_and_nothing_without_one() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).unwrap();
    let sh = shape(Style::Classic, Side::Bottom, 1);
    let mut lay = |v: &View, sh: &Shape, len: f32| layout(&mut g, v, sh, sh.thick, Some(len), 0.0);
    assert_eq!(lay(&view(3), &sh, 1440.0).rect_of(DEVBAT), None);
    let devs = crate::ui::devs::demo();
    let (one, all) = (View { devs: devs[1..2].to_vec(), ..view(3) }, View { devs, ..view(3) });
    let (a, b) = (lay(&one, &sh, 1440.0), lay(&all, &sh, 1440.0));
    let (r, qs) = (a.rect_of(DEVBAT).unwrap(), a.rect_of(SYS_GRP).unwrap());
    assert!(r.h == 40.0 && (qs.x - r.x - r.w - 2.0).abs() < 1e-3, "right before the quick settings: {r:?} {qs:?}");
    let w = b.rect_of(DEVBAT).unwrap().w;
    assert!(w > 20.0 + 4.0 * 23.0 + 3.0 * 12.0 && w > 3.0 * r.w, "{w}");
    assert_eq!(b.hit(b.rect_of(DEVBAT).unwrap().cx(), 27.0), DEVBAT);
    let left = View { side: Side::Left, ..all };
    let sh = shape(Style::Classic, Side::Left, 1);
    assert_eq!(lay(&left, &sh, 900.0).rect_of(DEVBAT).unwrap().h, 16.0 + 4.0 * 33.0 + 3.0 * 8.0);
}
