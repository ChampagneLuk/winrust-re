use super::*;

fn audio() -> Audio {
    let d = |name: &str, current: bool| Device { id: name.into(), name: name.into(), sub: String::new(), kind: Kind::Speakers, current };
    Audio { outputs: vec![d("Speakers", true), d("WH-1000XM5", false), d("DELL U2723QE", false)], inputs: vec![d("Microphone Array", true), d("WH-1000XM5", false)] }
}

#[test]
fn the_first_page_is_the_mockups() {
    let g = geo(Sheet::CLOSED, false, 90.0, Lines::of(&audio()).shown(), false);
    assert_eq!(g.height, 508.0); // 12 + 3 tiles of 86 and 2 gaps + 8 + sound 88 + 8 + player 58 + 8 + footer 40 + 12
    assert_eq!((g.tiles[0].x, g.tiles[0].y, g.tiles[0].h), (12.0, 12.0, 86.0));
    assert!((g.tiles[1].x - (12.0 + 113.333_33 + 8.0)).abs() < 1e-3);
    assert_eq!((g.mute.x, g.mute.y, g.mute.w, g.vol.x, g.vol.y, g.vol.w, g.vol.h), (20.0, 338.0, 32.0, 62.0, 340.0, 244.0, 28.0));
    assert_eq!((g.mixer.x + g.mixer.w + 4.0, g.mixer.y, g.mixer.w), (g.device.x, g.device.y, 28.0)); // beside the device's button
    assert_eq!(g.vol_num.x + g.vol_num.w, 356.0);
    assert_eq!(g.gear.x + g.gear.w, 368.0);
    assert_eq!(geo(Sheet::CLOSED, true, 90.0, 0.0, false).height, 548.0); // a laptop's brightness row: 32 and a gap more
}

#[test]
fn the_list_of_devices_makes_the_panel_as_tall_as_the_mockups() {
    // the strip is 36 high, the card holds a list of 299 (3 outputs, 2 inputs) and its 8 of gap, the rest is as before
    let lines = Lines::of(&audio());
    assert_eq!((lines.height, lines.shown()), (303.0, 299.0));
    let g = geo(Sheet::OPEN, false, 90.0, lines.shown(), false);
    assert_eq!(g.height, 577.0);
    assert_eq!((g.tiles[8].x, g.tiles[8].y, g.tiles[8].w, g.tiles[8].h), (332.0, 12.0, 36.0, 36.0));
    assert_eq!((g.wrap.y, g.wrap.h), (66.0, 299.0));
    assert_eq!(g.device.y, 56.0 + 10.0 + 299.0 + 8.0 - 1.0);
}

#[test]
fn the_lines_of_the_list_stand_as_the_mockups_do() {
    let l = Lines::of(&audio());
    let at = |line| l.lines.iter().find(|x| x.0 == line).map(|x| (x.1, x.2));
    assert_eq!(at(Line::Title(true)), Some((0.0, 24.0)));
    assert_eq!(at(Line::Device(true, 0)), Some((26.0, 40.0)));
    assert_eq!(at(Line::Title(false)), Some((152.0, 24.0)));
    assert_eq!(at(Line::More), Some((264.0, 32.0)));
    // no input device: its title is not there either
    let only_out = Lines::of(&Audio { outputs: audio().outputs, inputs: Vec::new() });
    assert!(only_out.lines.iter().all(|x| x.0 != Line::Title(false)));
}

#[test]
fn the_strip_goes_to_its_row_tile_by_tile_and_back() {
    let mut slide = Slide::new();
    assert_eq!(slide.sheet(0).grid, 0.0);
    slide.set(true, 1000, false);
    assert!(slide.running(1100));
    // each tile starts 16 ms after the one before it, and all have arrived 500 ms after the last
    let mid = slide.sheet(1100);
    assert!(mid.tiles[0] > mid.tiles[8] && mid.grid > 0.0 && mid.grid < 1.0);
    let end = slide.sheet(1000 + 16 * 8 + 500);
    assert_eq!((end.grid, end.list, end.tiles), (1.0, 1.0, [1.0; NT]));
    assert!(!slide.running(3000));
    slide.set(false, 3000, true); // snapped, as the Wi-Fi page does
    assert_eq!(slide.sheet(3000).grid, 0.0);
}

#[test]
fn a_pointer_under_the_knob_means_its_value() {
    let t = Rect::new(62.0, 300.0, 244.0, 28.0);
    assert_eq!(slider_value(t, 62.0), 0.0);
    assert_eq!(slider_value(t, 62.0 + 14.0), 0.0); // the knob's centre at the left end
    assert_eq!(slider_value(t, 62.0 + 244.0 - 14.0), 1.0);
    assert!((slider_value(t, 62.0 + 14.0 + 108.0) - 0.5).abs() < 1e-6);
    assert_eq!(slider_value(t, 1000.0), 1.0);
}

/// A machine that only writes down what the panel asks of it.
#[derive(Default)]
struct Log {
    clicks: Vec<usize>,
    saved: Vec<Order>,
    scans: usize,
    vpn: Vec<bool>,
    night: Vec<Option<usize>>,
    levels: Vec<(String, i32, bool)>,
    picks: Vec<String>,
    reads: usize,
    power: Vec<bool>,
}

struct Fake {
    log: Rc<std::cell::RefCell<Log>>,
    order: Order,
    hidden: Vec<usize>,
    vpn: bool,
}

impl Host for Fake {
    fn tick(&mut self, _wifi_page: bool) {}
    fn state(&mut self) -> State {
        let tiles = (0..NT).map(|i| Tile { status: String::new(), on: false, hidden: self.hidden.contains(&i), more: i == 7 }).collect();
        // the VPN's row is only there on a machine that has a client (`vpn`)
        State { tiles, vpn: self.vpn.then(|| Vpn { name: "Work".into(), status: String::new(), state: VpnState::Off }), vol: Some((50, false)), bright: None, media: None, battery: None, audio: Rc::new(audio()) }
    }
    fn tile(&mut self, i: usize, _cx: &mut Cx) {
        self.log.borrow_mut().clicks.push(i);
    }
    fn order(&mut self) -> Order {
        self.order
    }
    fn reorder(&mut self, order: &Order) {
        self.log.borrow_mut().saved.push(*order);
    }
    fn volume(&mut self, _percent: i32) {}
    fn mute(&mut self) {}
    fn vpn(&mut self, settings: bool, _cx: &mut Cx) {
        self.log.borrow_mut().vpn.push(settings);
    }
    fn night(&mut self) -> Night {
        Night { on: false, step: 2 }
    }
    fn night_set(&mut self, step: Option<usize>) {
        self.log.borrow_mut().night.push(step);
    }
    fn mix(&mut self) -> Vec<MixApp> {
        (0..10).map(|i| MixApp { key: format!("app{i}"), name: format!("App {i}"), icon: windows::Win32::UI::WindowsAndMessaging::HICON(std::ptr::null_mut()), vol: 50, muted: false }).collect()
    }
    fn mix_set(&mut self, key: &str, vol: i32) {
        self.log.borrow_mut().levels.push((key.into(), vol, false));
    }
    fn mix_mute(&mut self, key: &str, mute: bool) {
        self.log.borrow_mut().levels.push((key.into(), -1, mute));
    }
    fn audio_set(&mut self, _input: bool, _id: &str) {}
    fn brightness(&mut self, _percent: i32, _done: bool) {}
    fn media(&mut self, _cmd: u8) {}
    fn settings(&mut self, _uri: &'static str, _cx: &mut Cx) {}
    fn wifi_open(&mut self) {}
    fn wifi_scan(&mut self) {
        self.log.borrow_mut().scans += 1;
    }
    fn wifi(&mut self) -> Wifi {
        Wifi { on: true, nets: Vec::new(), link: None, status: None, joining: None, offline: false }
    }
    fn wifi_power(&mut self, _on: bool) {}
    fn wifi_pick(&mut self, _ssid: &str) -> Join {
        Join::Started
    }
    fn wifi_join(&mut self, _ssid: &str, _password: &str) {}
    fn wifi_leave(&mut self) {}
    fn wifi_forget(&mut self, _ssid: &str) {}
    fn bt_open(&mut self) {
        self.log.borrow_mut().reads += 1;
    }
    fn bt(&mut self) -> Bt {
        Bt { on: true, loaded: true, paired: bt_devs(), ..Bt::default() }
    }
    fn bt_power(&mut self, on: bool) {
        self.log.borrow_mut().power.push(on);
    }
    fn bt_pick(&mut self, key: &str) {
        self.log.borrow_mut().picks.push(key.into());
    }
}

/// A headset and a mouse that are connected, a speaker and a keyboard that are not.
fn bt_devs() -> Vec<crate::ui::devs::Dev> {
    use crate::ui::devs::{Dev, Kind};
    let d = |name: &str, kind, connected, audio| Dev { key: name.into(), name: name.into(), kind, connected, audio, charge: None };
    vec![d("headset", Kind::Headphones, true, true), d("mouse", Kind::Mouse, true, false), d("speaker", Kind::Speaker, false, true), d("keyboard", Kind::Keyboard, false, false)]
}

#[test]
fn the_focus_goes_with_its_device_when_the_bluetooth_list_reorders() {
    let old = bt_devs();
    let mut new = bt_devs();
    new.swap(0, 2);
    assert_eq!(bt::same_device(Some(BT_DEV + 2), &old, &new), Some(BT_DEV), "the speaker is the first now");
    new.remove(0);
    assert_eq!(bt::same_device(Some(BT_DEV + 2), &old, &new), None, "it left: Enter acts on nobody");
    assert_eq!(bt::same_device(Some(BACK), &old, &new), Some(BACK));
    assert_eq!(bt::same_device(None, &old, &new), None);
}

fn panel(order: Order, hidden: &[usize]) -> (QuickPanel, Rc<std::cell::RefCell<Log>>) {
    panel_of(order, hidden, false)
}

fn panel_of(order: Order, hidden: &[usize], vpn: bool) -> (QuickPanel, Rc<std::cell::RefCell<Log>>) {
    let log = Rc::new(std::cell::RefCell::new(Log::default()));
    (QuickPanel::new(Box::new(Fake { log: Rc::clone(&log), order, hidden: hidden.to_vec(), vpn }), Side::Bottom, false), log)
}

/// The middle of slot `s` of the grid.
fn mid(s: usize) -> (f32, f32) {
    let r = grid_rect(cell(s));
    (r.cx(), r.cy())
}

/// Where tile `i` will stand once every glide has ended.
fn rests(p: &mut QuickPanel, i: usize) -> (f32, f32) {
    p.now += 5000;
    let r = p.geo().tiles[i];
    (r.cx(), r.cy())
}

#[test]
fn the_tiles_stand_in_the_saved_order_and_are_hit_where_they_stand() {
    let (mut p, _) = panel([8, 7, 0, 1, 2, 3, 4, 5, 6], &[]);
    assert_eq!(rests(&mut p, 8), mid(0));
    assert_eq!(rests(&mut p, 0), mid(2));
    assert_eq!(p.hit(mid(0).0, mid(0).1), Some(8));
    assert_eq!(p.hit(mid(1).0, mid(1).1), Some(7));
    // the arrows walk them as they stand, and the chevron of Wi-Fi went with its tile
    assert_eq!(p.nav(Some(8), Dir::Right), Some(7));
    assert_eq!(p.nav(Some(7), Dir::Right), Some(0));
    let wifi = p.geo().tiles[0];
    assert_eq!(p.hit(wifi.x + wifi.w - 18.0, wifi.y + 26.0), Some(MORE));
    // the panel is as tall as ever: the cards below have not moved
    assert_eq!(p.geo().height, 508.0);
}

#[test]
fn the_mixer_opens_from_the_sound_card_and_every_program_has_its_level() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).unwrap();
    let ((mut p, log), mut cx) = (panel(qs_order::DEFAULT, &[]), Cx::default());
    let m = p.geo().mixer;
    assert_eq!(p.hit(m.cx(), m.cy()), Some(MIXER));
    p.click(MIXER, Button::Left, &mut cx);
    assert_eq!(shown_page(), Page::Mix);
    // ten rows of 48 scroll in 456, under the head of 40
    assert_eq!(p.size(&mut g).1, 12.0 + 40.0 + 8.0 + 456.0 + 12.0);
    assert_eq!([(40.0, 84.0), (200.0, 95.0), (350.0, 84.0), (200.0, 143.0)].map(|(x, y)| p.hit(x, y)), [Some(MIX_MUTE), Some(MIX_VOL), None, Some(MIX_VOL + 1)]);
    // the slider runs from 72 to 300; a level set by hand is heard, the icon mutes
    p.click(MIX_MUTE + 1, Button::Left, &mut cx);
    p.drag(MIX_VOL + 1, 129.0, 143.0);
    assert_eq!(log.borrow().levels, [("app1".to_string(), -1, true), ("app1".to_string(), 25, false)]);
    // the arrows bring the last row into sight and move its slider
    assert_eq!(p.nav(None, Dir::Last), Some(MIX_VOL + 9));
    assert_eq!(p.bt_scroll.get(), 480.0 - 456.0);
    assert!(p.key(0x27, &mut cx) && log.borrow().levels.last() == Some(&("app9".to_string(), 55, false)));
    p.click(BACK, Button::Left, &mut cx);
    assert!(shown_page() == Page::Main && !p.key(0x27, &mut cx), "on the first page the arrows walk");
}

#[test]
fn the_night_lights_page_sets_a_strength_when_the_knob_is_let_go() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).unwrap();
    let ((mut p, log), mut cx) = (panel(qs_order::DEFAULT, &[]), Cx::default());
    let night = p.geo().tiles[7];
    assert_eq!(p.hit(night.x + 20.0, night.y + 40.0), Some(7));
    let id = p.hit(night.x + night.w - 18.0, night.y + 26.0);
    assert_eq!(id, Some(CORNER + 7), "the chevron in the corner is its own button");
    p.click(id.unwrap(), Button::Left, &mut cx);
    assert_eq!((shown_page(), p.size(&mut g).1), (Page::Night, 12.0 + 40.0 + 8.0 + 100.0 + 12.0));
    // the knob's middle goes from 36 to 344: a fifth for each strength
    assert_eq!(p.hit(200.0, 110.0), Some(NIGHT_V));
    p.drag(NIGHT_V, 340.0, 110.0);
    assert!(p.night.step == 4 && log.borrow().night.is_empty(), "not while it is carried");
    p.released(NIGHT_V, &mut cx);
    p.click(SWITCH, Button::Left, &mut cx);
    assert_eq!(p.nav(Some(SWITCH), Dir::Down), Some(NIGHT_V));
    p.key(0x25, &mut cx);
    assert_eq!(log.borrow().night, [Some(4), None, Some(3)], "a strength chosen by hand switches it on");
}

#[test]
fn a_vpn_has_a_row_of_its_own_under_the_tiles() {
    let (p, _) = panel(qs_order::DEFAULT, &[]);
    assert_eq!((p.count(), p.geo().height, p.geo().vpn.h), (9, 508.0, 0.0));
    let (mut p, log) = panel_of(qs_order::DEFAULT, &[], true);
    assert_eq!((p.count(), p.geo().height), (9, 508.0 + 60.0));
    let r = p.geo().vpn;
    assert_eq!((r.x, r.y, r.w, r.h), (12.0, 294.0, 356.0, 52.0));
    assert_eq!(p.hit(r.cx(), r.cy()), Some(VPN_ROW));
    let mut cx = Cx::default();
    p.click(VPN_ROW, Button::Left, &mut cx);
    p.click(VPN_ROW, Button::Right, &mut cx);
    assert_eq!(log.borrow().vpn, [false, true]);
    // it goes while the list of devices is open, and the panel is as tall as without it
    p.slide.set(true, p.now, true);
    assert_eq!((p.geo().vpn.h, p.geo().height), (0.0, 577.0));
}

#[test]
fn a_press_that_stays_on_the_spot_is_a_click_when_the_button_comes_up() {
    let (mut p, log) = panel(qs_order::DEFAULT, &[]);
    let (x, y) = mid(4);
    assert!(p.grab(4, x, y));
    assert!(log.borrow().clicks.is_empty(), "nothing happens on the way down: it may become a drag");
    p.drag(4, x + 3.0, y - 2.0); // a hand is never quite still
    assert!(!p.held.unwrap().live);
    p.released(4, &mut Cx::default());
    assert_eq!(log.borrow().clicks, [4]);
    assert!(log.borrow().saved.is_empty());
    assert!(p.held.is_none());
    // the keyboard's click (Enter, Space) has no way up to wait for: it acts at once
    p.click(2, Button::Left, &mut Cx::default());
    assert_eq!(log.borrow().clicks, [4, 2]);
    // and what is not a tile is never held
    assert!(!p.grab(MUTE, 30.0, 350.0));
    assert!(!p.grab(MORE, 100.0, 30.0));
}

#[test]
fn a_dragged_tile_follows_the_pointer_and_lands_where_the_others_made_room() {
    let (mut p, log) = panel(qs_order::DEFAULT, &[]);
    let (from, to) = (mid(0), mid(4));
    assert!(p.grab(0, from.0, from.1));
    p.drag(0, from.0 + 40.0, from.1 + 30.0);
    let h = p.held.unwrap();
    assert!(h.live && h.to == 0, "picked up, still nearer to its own slot");
    let r = p.geo().tiles[0];
    assert!((r.cx() - (from.0 + 40.0)).abs() < 1e-3 && (r.cy() - (from.1 + 30.0)).abs() < 1e-3);
    // over the middle slot: the tiles between step back one slot each, the rest stay
    p.drag(0, to.0, to.1);
    assert_eq!(p.held.unwrap().to, 4);
    assert_eq!(p.ghost, 4);
    assert_eq!(p.drawn_order(), [1, 2, 3, 4, 0, 5, 6, 7, 8]);
    assert_eq!(p.order, qs_order::DEFAULT, "nothing is saved before the drop");
    // it cannot be carried out of the grid, onto the cards below
    p.drag(0, to.0, 400.0);
    assert_eq!(p.geo().tiles[0].y, grid_rect(cell(6)).y);
    p.drag(0, to.0, to.1);
    p.released(0, &mut Cx::default());
    assert!(log.borrow().clicks.is_empty(), "a drag is not a click");
    assert_eq!(log.borrow().saved, [[1, 2, 3, 4, 0, 5, 6, 7, 8]]);
    assert_eq!(rests(&mut p, 0), mid(4));
    assert_eq!(rests(&mut p, 1), mid(0));
    assert_eq!(rests(&mut p, 5), mid(5));
    assert_eq!(p.geo().height, 508.0);
}

#[test]
fn a_drag_that_comes_home_changes_nothing_and_clicks_nothing() {
    let (mut p, log) = panel(qs_order::DEFAULT, &[]);
    let (a, b) = (mid(3), mid(5));
    assert!(p.grab(3, a.0, a.1));
    p.drag(3, b.0, b.1);
    p.drag(3, a.0 + 1.0, a.1);
    p.released(3, &mut Cx::default());
    assert!(log.borrow().clicks.is_empty() && log.borrow().saved.is_empty());
    assert_eq!(p.order, qs_order::DEFAULT);
}

#[test]
fn esc_or_leaving_the_panel_calls_the_drag_off() {
    const ESCAPE: u32 = 0x1B;
    let (mut p, log) = panel(qs_order::DEFAULT, &[]);
    let (a, b) = (mid(0), mid(8));
    // Esc without a drag is not the panel's: the frame closes on it
    assert!(!p.key(ESCAPE, &mut Cx::default()));
    assert!(p.grab(0, a.0, a.1));
    p.drag(0, b.0, b.1);
    assert_eq!(p.drawn_order()[8], 0);
    assert!(p.key(ESCAPE, &mut Cx::default()), "Esc puts the tile back and the panel stays");
    assert_eq!(p.drawn_order(), qs_order::DEFAULT);
    // the button is still down: moving on does not pick the tile up again, and its release is not a click
    p.drag(0, b.0, b.1);
    assert!(!p.held.unwrap().live);
    p.released(0, &mut Cx::default());
    assert_eq!(rests(&mut p, 0), mid(0));
    assert_eq!(rests(&mut p, 8), mid(8));
    // the pointer leaves the box with a tile
    assert!(p.grab(1, mid(1).0, mid(1).1));
    p.drag(1, b.0, b.1);
    assert!(p.held.unwrap().live);
    p.drag(1, W + 40.0, b.1);
    assert!(p.held.unwrap().over);
    p.drag(1, b.0, b.1); // coming back does not take it up again
    p.released(1, &mut Cx::default());
    assert_eq!(p.order, qs_order::DEFAULT);
    assert!(log.borrow().clicks.is_empty() && log.borrow().saved.is_empty());
}

#[test]
fn alt_and_an_arrow_move_the_focused_tile_one_slot() {
    let (mut p, log) = panel(qs_order::DEFAULT, &[]);
    let mut cx = Cx::default();
    assert!(p.alt_arrow(Some(4), Dir::Right, &mut cx));
    assert_eq!(p.order, [0, 1, 2, 3, 5, 4, 6, 7, 8]);
    assert!(p.alt_arrow(Some(4), Dir::Up, &mut cx));
    assert_eq!(p.order, [0, 1, 4, 2, 3, 5, 6, 7, 8]);
    assert!(p.alt_arrow(Some(4), Dir::Down, &mut cx));
    assert!(p.alt_arrow(Some(4), Dir::Left, &mut cx));
    assert_eq!(p.order, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(log.borrow().saved.len(), 4);
    // at an edge there is nowhere to go: the key is taken, nothing is saved
    assert!(p.alt_arrow(Some(0), Dir::Left, &mut cx));
    assert!(p.alt_arrow(Some(0), Dir::Up, &mut cx));
    assert!(p.alt_arrow(Some(8), Dir::Down, &mut cx));
    assert_eq!(log.borrow().saved.len(), 4);
    // only a tile can be moved
    assert!(!p.alt_arrow(Some(MUTE), Dir::Left, &mut cx));
    assert!(!p.alt_arrow(None, Dir::Left, &mut cx));
    // with the list of devices shown the tiles are a row: left and right still move them, up and down do not
    p.slide.set(true, p.now, true);
    assert!(p.alt_arrow(Some(0), Dir::Down, &mut cx));
    assert_eq!(p.order, qs_order::DEFAULT);
    assert!(p.alt_arrow(Some(0), Dir::Right, &mut cx));
    assert_eq!(p.order, [1, 0, 2, 3, 4, 5, 6, 7, 8]);
    p.now += 5000;
    assert_eq!(p.geo().tiles[0].x, PAD + 40.0);
    // and the row is not a place to drag in: a press there that wanders is neither a drag nor a click
    assert!(p.grab(0, 60.0, 30.0));
    p.drag(0, 150.0, 30.0);
    assert!(!p.held.unwrap().live);
    p.released(0, &mut cx);
    assert!(log.borrow().clicks.is_empty());
}

#[test]
fn a_hidden_tile_leaves_no_gap_and_keeps_its_place_in_the_saved_order() {
    // no hotspot here: Night light and Project close up, and the last slot of the grid is empty
    let (mut p, log) = panel(qs_order::DEFAULT, &[6]);
    assert_eq!(rests(&mut p, 7), mid(6));
    assert_eq!(rests(&mut p, 8), mid(7));
    assert_eq!(p.hit(mid(8).0, mid(8).1), None);
    assert!(!p.grab(6, 0.0, 0.0));
    assert_eq!(p.nav(Some(5), Dir::Right), Some(7));
    // Project dragged to the front: the hotspot is still the seventh of the list, for the day it is back
    let (a, b) = (mid(7), mid(0));
    assert!(p.grab(8, a.0, a.1));
    p.drag(8, b.0, b.1);
    p.released(8, &mut Cx::default());
    assert_eq!(log.borrow().saved, [[8, 0, 1, 2, 3, 4, 6, 5, 7]]);
    assert_eq!(p.geo().height, 508.0);
}

#[test]
fn the_refresh_button_scans_once_and_is_deaf_while_it_searches() {
    let log = Rc::new(std::cell::RefCell::new(Log::default()));
    let mut p = QuickPanel::new(Box::new(Fake { log: Rc::clone(&log), order: qs_order::DEFAULT, hidden: Vec::new(), vpn: false }), Side::Bottom, true);
    let (r, mut cx) = (QuickPanel::rescan_rect(), Cx::default());
    // it stands left of the switch and takes nothing of the switch's own room
    assert_eq!(p.hit(r.cx(), r.cy()), Some(RESCAN));
    assert_eq!(p.hit(r.x + r.w + 5.0, r.cy()), Some(SWITCH));
    assert_eq!(p.nav(Some(BACK), Dir::Right), Some(RESCAN));
    assert!(p.tip(RESCAN).is_some());
    assert!(!p.animating(0));
    p.click(RESCAN, Button::Left, &mut cx);
    assert_eq!(log.borrow().scans, 1);
    assert!(p.animating(0), "the spinner turns");
    p.click(RESCAN, Button::Left, &mut cx); // before the first frame of the search
    p.scan = Some(10_000); // that frame stamps it
    p.now = 10_000 + SCAN_MS - 1;
    p.click(RESCAN, Button::Left, &mut cx);
    assert_eq!(log.borrow().scans, 1, "a press during the search does nothing");
    p.now = 10_000 + SCAN_MS;
    p.click(RESCAN, Button::Left, &mut cx);
    assert_eq!(log.borrow().scans, 2);
    // the radio is off: there is no button, and nothing to press
    p.wifi.on = false;
    p.scan = None;
    assert_eq!(p.hit(r.cx(), r.cy()), None);
    assert_eq!(p.nav(Some(BACK), Dir::Right), Some(SWITCH));
    p.click(RESCAN, Button::Left, &mut cx);
    assert_eq!(log.borrow().scans, 2);
}

#[test]
fn the_bluetooth_page_is_as_tall_as_its_list_and_only_what_can_answer_is_clicked() {
    // SAFETY: COM for WIC on the test thread.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().ok() };
    let mut g = Gfx::new(1.0).unwrap();
    let (p, log) = panel(qs_order::DEFAULT, &[]);
    let (mut p, mut cx) = (p.at_bt(), Cx::default());
    assert!(shown_page() == Page::Bt && log.borrow().reads == 1);
    // 12, the head 40, two cards of 60, the label 21, a card of two rows, the link 40, 12; 8 between them
    assert_eq!(p.size(&mut g).1, 12.0 + 40.0 + 8.0 + 2.0 * 68.0 + 29.0 + 96.0 + 8.0 + 40.0 + 12.0);
    let row = |y: f32| p.hit(100.0, y);
    assert_eq!([80.0, 150.0, 240.0, 290.0].map(row), [Some(BT_DEV), None, Some(BT_DEV + 2), Some(BT_DEV + 3)], "a connected mouse has nothing to click");
    assert_eq!(p.bt_order(), [BACK, RESCAN, SWITCH, BT_DEV, BT_DEV + 2, BT_DEV + 3, BT_SET]);
    p.click(BT_DEV + 2, Button::Left, &mut cx);
    p.click(SWITCH, Button::Left, &mut cx);
    p.click(RESCAN, Button::Left, &mut cx);
    assert!(p.bt_loading() && p.animating(0));
    p.click(RESCAN, Button::Left, &mut cx); // it is looking already
    assert_eq!((log.borrow().picks.clone(), log.borrow().power.clone(), log.borrow().reads), (vec!["speaker".to_string()], vec![false], 2));
    // off: the words alone, no refresh, and the devices on a cable are still there
    (p.scan, p.bt) = (None, Bt { other: bt_devs(), ..Bt::default() });
    p.size(&mut g);
    assert_eq!(p.bt_order(), [BACK, SWITCH, BT_SET]);
    assert!(p.bt_height() > 12.0 + 40.0 + 8.0 + 150.0 + 8.0 + 29.0 + 192.0);
    // a long list scrolls in 456, and the arrows bring a row into sight
    p.bt = Bt { on: true, loaded: true, paired: (0..12).flat_map(|_| bt_devs().split_off(2)).collect(), ..Bt::default() };
    assert_eq!(p.size(&mut g).1, 12.0 + 40.0 + 8.0 + 456.0 + 8.0 + 40.0 + 12.0);
    assert_eq!(p.nav(Some(BT_DEV + 22), Dir::Down), Some(BT_DEV + 23));
    assert_eq!(p.bt_scroll.get(), 29.0 + 24.0 * 48.0 - 456.0, "the last row is seen");
    assert_eq!(p.hit(100.0, 60.0 + 456.0 - 10.0), Some(BT_DEV + 23));
    p.wheel(0.0, 0.0, false);
    assert_eq!(p.bt_scroll.get(), 29.0 + 24.0 * 48.0 - 456.0, "no further than its end");
    p.click(BACK, Button::Left, &mut cx);
    assert!(shown_page() == Page::Main && p.size(&mut g).1 == 508.0);
}

#[test]
fn a_held_slider_stands_under_the_pointer_and_glides_only_when_it_is_let_go() {
    let mut mo = super::super::panel::Motion::default();
    let mut at = |now: u64, press: Option<i32>, v: f32, grip: Option<(i32, f32)>| {
        let mut f = Frame { now, age: now, leaving: 0, hover: None, press, size: (380.0, 508.0), opacity: 1.0, mo: &mut mo };
        slid(&mut f, VOL, v, grip)
    };
    let anim = style::anim();
    assert_eq!(at(1000, None, 0.5, None), 0.5);
    assert_eq!(at(1016, Some(VOL), 0.5, Some((VOL, 0.813))), 0.813, "at once, and not at the nearest percent");
    assert_eq!(at(1032, Some(VOL), 0.81, Some((VOL, 0.2))), 0.2);
    // another slider's grip is not this one's, and one that was let go glides
    if anim == style::Anim::Full {
        let v = at(1048, None, 1.0, Some((VOL, 0.2)));
        assert!((0.2..1.0).contains(&v), "{v}");
    }
    assert_eq!(at(3000, Some(BRIGHT), 1.0, Some((BRIGHT, 0.4))), 1.0);
}

#[test]
fn a_dragged_level_is_set_once_for_each_percent() {
    let ((mut p, log), mut cx) = (panel(qs_order::DEFAULT, &[]), Cx::default());
    p.click(MIXER, Button::Left, &mut cx);
    // 228 px of track: half a pixel is less than a percent
    for x in [129.0, 129.5, 128.8, 186.0, 186.2] {
        p.drag(MIX_VOL, x, 95.0);
    }
    assert_eq!(log.borrow().levels.iter().map(|l| l.1).collect::<Vec<_>>(), [25, 50]);
    p.released(MIX_VOL, &mut cx);
    p.drag(MIX_VOL, 186.0, 95.0);
    assert_eq!(log.borrow().levels.len(), 3, "taken again, it is set again");
}
