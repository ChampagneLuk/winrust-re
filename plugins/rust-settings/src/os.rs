//! Everything the window reads from or does to the system, behind one trait. The window only ever talks to [`os()`]: the real one
//! ([`Live`], thin calls into display.rs, audio.rs, bt.rs, power.rs, sys.rs, wu.rs, net.rs, ext.rs, menu.rs and wifi.rs) or the demo one
//! (`demo::Demo`: the mockup's data, changes kept in memory, every call written to a log). `--render`, `--bench`, `--selftest` and the
//! tests run on the demo one, so none of them can change a setting or read anything of the machine.
//!
//! Under `cargo test` the default is the demo one too, so a test that forgets to pick a source still touches nothing.
use std::{cell::RefCell, rc::Rc};

use crate::{
    audio, bt, display, ext, menu,
    more::{Assoc, Cap, Consent, DefApp, DefKind, Flag, Gauge, Layout, NotifyApp, Opt},
    net, power,
    security::{self, Run, Sec},
    sys, sysx, wifi, wu,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// What a worker thread runs when it is done (the window then reads the page again).
pub type Ping = Box<dyn FnOnce() + Send>;
/// What a worker thread tells the window when it is done (a line for the toast).
pub type Note = Box<dyn FnOnce(String) + Send>;

/// The battery as the Power page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub pct: u8,
    pub ac: bool,
    pub charging: bool,
    /// Seconds of charge left on battery, when Windows says.
    pub left: Option<u32>,
}

/// What the Windows Update row shows beyond `wu::State`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WuExtra {
    /// Windows needs a restart to finish updates.
    pub restart: bool,
    /// When Windows (or this window) last looked for updates, and when it last installed some.
    pub last_check: Option<crate::more::When>,
    pub last_install: Option<crate::more::When>,
    /// The latest of the update history.
    pub history: Vec<wu::Hist>,
    /// The hours Windows will not restart in.
    pub active: Option<(u32, u32)>,
}

pub trait Os {
    // ---- display
    fn display_current(&self) -> Option<display::Mode>;
    fn display_modes(&self) -> Vec<display::Mode>;
    fn display_orientation(&self) -> Option<u32>;
    fn display_set_orientation(&self, o: u32, save: bool) -> bool;
    fn display_apply(&self, m: display::Mode, save: bool) -> bool;
    fn display_revert(&self);
    fn display_make_primary(&self) -> bool;
    fn display_topology(&self) -> Option<display::Topo>;
    fn display_connected(&self) -> usize;
    fn display_set_topology(&self, t: display::Topo) -> bool;
    fn display_scales(&self) -> Option<(Vec<u32>, usize)>;
    fn display_scale(&self) -> Option<u32>;
    fn display_set_scale_index(&self, i: usize) -> bool;
    /// The scale chosen last is confirmed: a revert no longer takes it back.
    fn display_keep_scale(&self);
    fn display_hdr(&self) -> Option<bool>;
    fn display_set_hdr(&self, on: bool) -> bool;
    fn display_layout(&self) -> Vec<display::Mon>;
    fn display_move_monitor(&self, i: usize, x: i32, y: i32) -> bool;
    fn display_monitor_info(&self) -> Option<(usize, usize, String, bool)>;
    fn display_monitor_names(&self) -> Vec<String>;
    fn display_selected(&self) -> usize;
    fn display_select(&self, i: usize);

    // ---- sound
    fn audio_devices(&self, mic: bool) -> Vec<audio::Dev>;
    fn audio_default_name(&self, mic: bool) -> String;
    fn audio_set_default(&self, id: &str) -> bool;
    fn audio_apps(&self) -> Vec<(u32, String)>;
    fn audio_volume(&self, src: audio::Src) -> Option<f32>;
    fn audio_set_volume(&self, src: audio::Src, v: f32);
    fn audio_muted(&self, mic: bool) -> Option<bool>;
    fn audio_set_mute(&self, mic: bool, m: bool);
    /// Whether an app is muted; None: it plays nothing now.
    fn audio_app_muted(&self, pid: u32) -> Option<bool>;
    fn audio_app_set_mute(&self, pid: u32, m: bool);
    /// Starts reading the levels of the output and the apps until `meter_stop`; `changed` runs when a bar would look
    /// different. Nothing is read while the window `hwnd` is minimized or hidden.
    fn meter_start(&self, hwnd: isize, changed: Box<dyn Fn() + Send>);
    fn meter_stop(&self);
    fn meter_levels(&self) -> Vec<(audio::Src, f32)>;

    // ---- Bluetooth
    fn bt_state(&self) -> bt::State;
    fn bt_refresh(&self, done: Ping);
    fn bt_set_bluetooth(&self, on: bool, done: Ping);
    fn bt_set_airplane(&self, on: bool, done: Ping);
    fn bt_scan(&self, done: Ping);
    /// Starts pairing `id` as attempt `session`: what Windows asks comes back through `bt_pair_poll` (`notify` says there is
    /// something to read) and waits for `bt_pair_accept` or `bt_pair_cancel`; nothing is accepted on its own.
    fn bt_pair(&self, id: String, session: u32, notify: bt::Notify);
    /// What the pairing said since the last call, oldest first.
    fn bt_pair_poll(&self) -> Vec<bt::PairEvent>;
    /// Accepts the request of `session` that waits, with the PIN when the request was for one.
    fn bt_pair_accept(&self, session: u32, pin: Option<String>);
    /// Lets the request of `session` go unaccepted and cancels the pairing (also when the window closes).
    fn bt_pair_cancel(&self, session: u32);
    /// The window has closed: waits a moment for a pairing it cancelled to be over.
    fn bt_pair_settle(&self);
    fn bt_unpair(&self, id: String, done: Ping);
    /// Connects a paired device that is in range; the note (`bt_take_note`) says what came of it.
    fn bt_connect(&self, id: String, said: Ping, done: Ping);
    /// Lets a connected audio device go; the note says what came of it.
    fn bt_disconnect(&self, id: String, said: Ping, done: Ping);
    fn bt_take_note(&self) -> Option<String>;

    // ---- power and storage
    fn power_battery(&self) -> Option<Battery>;
    fn power_drives(&self) -> Vec<(char, u64, u64)>;
    /// Reads the disks behind the drives and their recycle bins, off the window's thread; `done` says they are in.
    fn storage_probe(&self, done: Ping);
    /// Measures Windows' own share of the drives (once a run), off the window's thread.
    fn storage_system(&self, done: Ping);
    /// The disk behind a drive ("model · SSD"); None until `storage_probe` has found it.
    fn drive_model(&self, letter: char) -> Option<String>;
    /// (Windows' own bytes, bytes the cleanup rows could free) of a drive, as far as they are measured.
    fn drive_parts(&self, letter: char) -> (u64, u64);
    fn power_plan_text(&self) -> String;
    fn power_plans(&self) -> (Vec<String>, Option<usize>);
    fn power_set_plan(&self, i: usize);
    fn power_timeouts(&self, t: power::Timeout) -> (Vec<String>, Option<usize>);
    fn power_timeout_text(&self, t: power::Timeout) -> String;
    fn power_set_timeout(&self, t: power::Timeout, i: usize);
    /// What Windows starts with: the plan, the screen's and the sleep's time (places in the lists above; None: not known).
    fn power_defaults(&self) -> Option<(usize, Option<usize>, Option<usize>)>;
    fn temp_text(&self) -> String;
    fn temp_measured(&self) -> bool;
    fn temp_measure(&self, done: Ping);
    fn temp_clean(&self, done: Note);
    /// The recycle bin's size; None while it is being measured (off the window's thread, see `bin_measure`).
    fn bin_bytes(&self) -> Option<u64>;
    fn bin_measure(&self, done: Ping);
    fn bin_empty(&self, owner: isize) -> bool;

    // ---- network
    fn net_adapters(&self) -> Vec<net::Adapter>;
    fn wifi_radio(&self) -> Option<(bool, bool)>;
    fn wifi_list(&self) -> Vec<wifi::Net>;
    fn wifi_scan(&self);
    fn wifi_set_radio(&self, on: bool);
    fn wifi_connect(&self, profile: &str, iface: &windows_sys::core::GUID) -> bool;
    fn wifi_disconnect(&self, iface: &windows_sys::core::GUID) -> bool;
    /// The adapter that has a saved profile of this name already.
    fn wifi_saved(&self, profile: &str) -> Option<windows_sys::core::GUID>;
    fn wifi_forget(&self, profile: &str, iface: Option<&windows_sys::core::GUID>) -> bool;
    /// The password goes into the profile Windows keeps, nowhere else.
    fn wifi_add_and_connect(&self, ssid: &str, raw: &[u8], sec: wifi::Sec, key: &str, hidden: bool, iface: Option<&windows_sys::core::GUID>) -> Result<String, String>;
    #[allow(clippy::too_many_arguments)]
    fn wifi_add_eap_and_connect(&self, ssid: &str, raw: &[u8], auth: &str, user: &str, pass: &str, hidden: bool, iface: Option<&windows_sys::core::GUID>) -> Result<String, String>;
    fn vpns(&self) -> Vec<ext::Vpn>;
    /// Connects a VPN (the real one waits for the modem layer, so it runs off the window's thread); `done` gets the line to show.
    fn vpn_dial(&self, name: String, pbk: Option<String>, done: Note);
    fn vpn_hang_up(&self, name: String, done: Note);
    fn proxy_text(&self) -> String;
    fn pac_text(&self) -> String;
    fn proxy_set(&self, pac: bool, v: &str) -> bool;
    fn proxy_changed(&self);

    // ---- apps, update
    fn programs(&self) -> Vec<ext::App>;
    /// A program's icon (an `HICON`) once it has been loaded; None while it has not, or when the program has none.
    fn app_icon(&self, src: &[crate::appicon::Src]) -> Option<isize>;
    /// Loads the icons of these programs that are not loaded yet, off the window's thread, a batch at a time; `done` says a batch is in.
    fn app_icons_load(&self, want: Vec<Vec<crate::appicon::Src>>, done: Ping);
    /// Starts the program's own uninstaller off the window's thread (it can wait for Windows' prompt); `failed` runs when
    /// nothing was started.
    fn uninstall(&self, program: &ext::App, failed: Ping);
    fn wu_state(&self) -> wu::State;
    fn wu_extra(&self) -> WuExtra;
    /// Restarts the PC now (the user confirmed); false when Windows refused.
    fn restart_now(&self) -> bool;
    fn wu_check(&self, done: Ping);
    /// Downloads and installs the updates with these ids; `accepted`: those whose licence terms the person accepted.
    fn wu_install(&self, ids: Vec<String>, accepted: Vec<String>, done: Ping);
    /// Stops a search or a download that is going on.
    fn wu_cancel(&self);
    /// Sets a restart for later (`shutdown /r /t`); false when Windows refused.
    fn wu_schedule(&self, s: wu::Sched) -> bool;
    /// Whether Windows took the scheduled restart back (the page forgets the schedule either way).
    fn wu_unschedule(&self) -> bool;
    /// This window runs with administrator rights.
    fn wu_admin(&self) -> bool;
    /// The apps with a window open now: what a restart would close.
    fn restart_apps(&self) -> Vec<String>;
    /// Opens an address (a web page, a shell location, a window of Windows) the way the shell does; false: it did not open.
    fn open_link(&self, target: &str) -> bool;

    // ---- the right-click menu
    /// The extensions programs have added to the right-click menu; None while they are still being read.
    fn menu_exts(&self) -> Option<Vec<menu::Entry>>;
    /// Shows (true) or hides an extension for this user; false when nothing was changed (it is not ours to change).
    fn menu_set(&self, clsid: &str, on: bool) -> bool;

    /// The bar's own menu, as the person arranged it (`%APPDATA%\WinRust\bar-menu.txt`).
    fn bar_menu(&self) -> winrust_common::barmenu::Menu;
    /// Writes it; the bar reads it when its menu opens. False when it could not be written.
    fn bar_menu_save(&self, m: &winrust_common::barmenu::Menu) -> bool;
    /// The program behind an item is installed: without it the bar leaves the item out.
    fn bar_has(&self, i: winrust_common::barmenu::Item) -> bool;

    // ---- the Search page (excl.rs)
    /// The text of `%APPDATA%\WinRust\search-exclude.txt` (empty when there is none).
    fn excl_text(&self) -> String;
    /// Writes the file back whole; false when it could not be written (or when it exists and is not text we could read).
    fn excl_save(&self, text: &str) -> bool;
    /// The drives of this PC.
    fn excl_drives(&self) -> Vec<char>;
    /// What to call a drive in the list ("Local disk", "Data", "Network drive").
    fn excl_drive_label(&self, d: char) -> String;
    /// The folder chooser; None when it was cancelled.
    fn excl_pick_folder(&self, owner: isize) -> Option<String>;
    /// A search service that does not know exclusions runs (as `search_probe` found it).
    fn search_old(&self) -> bool;
    /// Looks for such a service off the window's thread; `done` says it is known.
    fn search_probe(&self, done: Ping);

    // ---- the Shortcuts page (keyspage.rs)
    /// The text of `%APPDATA%\WinRust\shortcuts.txt` (empty when there is none, or it is no text of ours).
    fn keys_text(&self) -> String;
    /// Writes the file whole; the bar reads it within a second. False when it could not be written.
    fn keys_save(&self, text: &str) -> bool;
    /// Who has the default keys now, and what the bar's own settings say of some.
    fn keys_env(&self) -> crate::keyspage::Env;
    /// The window `hwnd` starts or stops waiting for a combination: until it stops, keys pressed in it come as `MSG_KEY`.
    fn keys_record(&self, hwnd: isize, on: bool);

    // ---- personalization, about
    fn night_kelvin(&self) -> u32;
    fn night_text(&self) -> String;
    /// The strength on the screens when Windows refused the one asked for.
    fn night_limit(&self) -> Option<u32>;
    fn night_set(&self, k: u32);
    fn reg_dword(&self, key: &str, name: &str) -> Option<u32>;
    fn reg_set_dword(&self, key: &str, name: &str, v: u32) -> bool;
    fn announce_theme(&self);
    fn wallpaper_name(&self) -> String;
    fn wallpaper_pick(&self, owner: isize) -> Result<(), ()>;
    /// The pictures the Personalization page offers besides the picker (the demo's).
    fn wallpapers(&self) -> Vec<crate::Wall>;
    /// The product / build values of `HKLM\...\Windows NT\CurrentVersion`.
    fn windows_value(&self, name: &str) -> String;
    fn ram_text(&self) -> String;
    fn computer_name(&self) -> String;
    /// Processor, memory, graphics, system type, build revision, WinRust version, a rename waiting for a restart.
    fn about_info(&self) -> crate::more::AboutInfo;
    /// The apps Windows has registered for a kind of file or link and the index of the default (None: nothing is linked).
    fn assoc_apps(&self, a: &Assoc) -> (Vec<DefApp>, Option<usize>);
    /// The user chose app `i` of `assoc_apps`: Windows' own Default apps page opens, where the choice is made (Windows lets no app set a
    /// default itself).
    fn assoc_pick(&self, a: &Assoc, i: usize, owner: isize, done: Note);
    /// What WinRust's own file manager or terminal is here (not a Windows setting).
    fn own_default(&self, k: DefKind) -> String;
    /// A program is registered with Windows' Default apps under this name, for the whole PC.
    fn registered_app(&self, name: &str) -> bool;
    /// Sets the computer's name (applies after a restart); the error is a line for the user.
    fn rename_pc(&self, name: &str) -> Result<(), String>;
    fn user_name(&self) -> String;
    fn set_lang(&self, l: winrust_common::Lang) -> bool;
    /// Picks the demo's picture `k` of the Personalization page (nothing in the real one: it has only the picker).
    /// Picks tile `k` of `wallpapers()`; a preset is drawn and set off the window's thread and `done` says what came of it.
    fn wallpaper_select(&self, k: usize, done: Note);
    /// Decodes the thumbnail of the picture that is the wallpaper (off the window's thread); `done` says it is ready.
    fn wall_prepare(&self, done: Ping);

    // ---- live wallpapers
    fn live_state(&self) -> crate::live::State;
    /// Reads the videos again off the window's thread (`opened`: the subscriptions of Wallpaper Engine too); `done` says they are read.
    fn live_refresh(&self, opened: bool, done: Ping);
    /// Plays the video `id` on display `on` (None: all), or takes away what plays there; `said` has why not.
    fn live_play(&self, on: Option<usize>, id: Option<&str>, said: Note, done: Ping);
    /// Wallpaper Engine's own window. False when it could not be started.
    fn live_open_engine(&self) -> bool;
    /// How the videos play. False when it could not be saved.
    fn live_set(&self, l: winrust_common::live_wallpaper::Live) -> bool;
    /// "Add video…": asks for a file, copies it (`started`), plays it on `on` (`done`), or says why not.
    fn live_add(&self, owner: isize, on: Option<usize>, started: Ping, said: Note, done: Ping);
    /// The picture of a video; Err: nobody has asked for it yet (`live_thumbs` does).
    fn live_thumb(&self, w: &crate::live::Want) -> Result<Option<std::sync::Arc<crate::wall::Thumb>>, ()>;
    fn live_thumbs(&self, want: Vec<crate::live::Want>, done: Ping);
    /// The WinRust accent now (an index of `style::Accent::ALL`) and setting it (the bar and every program follow).
    fn accent(&self) -> usize;
    fn accent_set(&self, i: usize);

    // ---- Notifications, Privacy & security, Keyboard & mouse, Date & time (more.rs)
    /// The entries of a list and the current one.
    fn opt_list(&self, o: Opt) -> (Vec<String>, Option<usize>);
    /// Picks entry `i`; false when Windows did not take it (usually: it needs administrator rights).
    fn opt_set(&self, o: Opt, i: usize) -> bool;
    /// The entry Windows starts with; None: not known.
    fn opt_default(&self, o: Opt) -> Option<usize>;
    fn gauge(&self, g: Gauge) -> Option<f32>;
    fn gauge_set(&self, g: Gauge, v: f32);
    /// Asks the built-in panel for its brightness off the window's thread; `done` runs when it is another than before.
    fn brightness_read(&self, done: Ping);
    fn flag(&self, f: &Flag) -> Option<bool>;
    fn flag_set(&self, f: &Flag, on: bool) -> bool;
    fn notify_apps(&self) -> Vec<NotifyApp>;
    /// Counts each app's notifications in the centre, off the window's thread; `done` runs when a count changed.
    fn notify_count(&self, done: Ping);
    fn notify_set(&self, id: &str, mode: usize) -> bool;
    fn consent(&self, cap: Cap) -> Consent;
    fn open_security(&self);
    // ---- the Security page (security.rs)
    /// The last reading of the protection state and the threat history; nothing is read by this call.
    fn sec(&self) -> Sec;
    /// Reads the state again, off the window's thread; `done` says it is in.
    fn sec_read(&self, done: Ping);
    /// Reads the threat history again, off the window's thread; `done` says it is in.
    fn sec_log(&self, done: Ping);
    /// Starts a scan or an update of the definitions (one at a time), off the window's thread; `done` gets what to say.
    fn sec_run(&self, what: Run, done: Note);
    /// Stops the quick or full scan that runs; `done` gets what to say only when it could not be stopped.
    fn sec_stop(&self, done: Note);
    /// Puts the quarantined file of detection `id` back to `path`: Windows asks for administrator rights.
    fn sec_restore(&self, id: String, path: String, done: Note);
    fn layouts(&self) -> Vec<Layout>;
    /// The bar's clock as the formats say it now.
    fn clock_text(&self) -> String;
    /// The user's short-date pattern, "dd.MM.yyyy".
    fn date_pat(&self) -> String;
    fn region_text(&self) -> String;
    fn numbers_text(&self) -> String;
    /// The line under "Sync now".
    fn time_server(&self) -> String;
    fn time_sync(&self, done: Note);
    /// (year, month, day, hour, minute) of the local clock now.
    fn local_now(&self) -> (u16, u16, u16, u16, u16);
    /// Sets the clock to "2026-12-01T10:30" (Windows asks for administrator rights), off the window's thread.
    fn set_clock(&self, at: String, done: Note);

    // ---- the window
    /// Called once at the start of a normal run (COM for the volume).
    fn init(&self);
    /// The window exists: the Wi-Fi events are posted to it from now on.
    fn start(&self, hwnd: isize);
    /// Shows the number of every display on it for a moment (the Identify button).
    fn identify(&self, mons: &[display::Mon]);
}

thread_local! {
    static OS: RefCell<Option<Rc<dyn Os>>> = const { RefCell::new(None) };
}

/// The source this thread's window uses.
#[must_use]
pub fn os() -> Rc<dyn Os> {
    OS.with(|o| {
        o.borrow_mut()
            .get_or_insert_with(|| if cfg!(test) { Rc::new(crate::demo::Demo::new()) as Rc<dyn Os> } else { Rc::new(Live) })
            .clone()
    })
}

/// Picks the source of this thread (the renderers and the tests pick the demo one, a normal start the real one).
pub fn set_os(o: Rc<dyn Os>) {
    OS.with(|s| *s.borrow_mut() = Some(o));
}

/// The real system.
pub struct Live;

fn hw(owner: isize) -> HWND {
    owner as HWND
}

impl Os for Live {
    fn display_current(&self) -> Option<display::Mode> {
        display::current()
    }
    fn display_modes(&self) -> Vec<display::Mode> {
        display::modes()
    }
    fn display_orientation(&self) -> Option<u32> {
        display::orientation()
    }
    fn display_set_orientation(&self, o: u32, save: bool) -> bool {
        display::set_orientation(o, save)
    }
    fn display_apply(&self, m: display::Mode, save: bool) -> bool {
        display::apply(m, save)
    }
    fn display_revert(&self) {
        display::revert();
    }
    fn display_make_primary(&self) -> bool {
        display::make_primary()
    }
    fn display_topology(&self) -> Option<display::Topo> {
        display::topology()
    }
    fn display_connected(&self) -> usize {
        display::connected()
    }
    fn display_set_topology(&self, t: display::Topo) -> bool {
        display::set_topology_to(t)
    }
    fn display_scales(&self) -> Option<(Vec<u32>, usize)> {
        display::scales()
    }
    fn display_scale(&self) -> Option<u32> {
        display::scale()
    }
    fn display_keep_scale(&self) {
        display::keep_scale();
    }
    fn display_set_scale_index(&self, i: usize) -> bool {
        display::set_scale_index(i)
    }
    fn display_hdr(&self) -> Option<bool> {
        display::hdr()
    }
    fn display_set_hdr(&self, on: bool) -> bool {
        display::set_hdr(on)
    }
    fn display_layout(&self) -> Vec<display::Mon> {
        display::layout()
    }
    fn display_move_monitor(&self, i: usize, x: i32, y: i32) -> bool {
        display::move_monitor(i, x, y)
    }
    fn display_monitor_info(&self) -> Option<(usize, usize, String, bool)> {
        display::monitor_info()
    }
    fn display_monitor_names(&self) -> Vec<String> {
        display::monitor_names()
    }
    fn display_selected(&self) -> usize {
        display::selected_index()
    }
    fn display_select(&self, i: usize) {
        display::select_monitor(i);
    }

    fn audio_devices(&self, mic: bool) -> Vec<audio::Dev> {
        audio::devices(mic)
    }
    fn audio_default_name(&self, mic: bool) -> String {
        audio::default_name(mic)
    }
    fn audio_set_default(&self, id: &str) -> bool {
        audio::set_default(id)
    }
    fn audio_apps(&self) -> Vec<(u32, String)> {
        audio::apps()
    }
    fn audio_volume(&self, src: audio::Src) -> Option<f32> {
        audio::volume(src)
    }
    fn audio_set_volume(&self, src: audio::Src, v: f32) {
        audio::set_volume(src, v);
    }
    fn audio_muted(&self, mic: bool) -> Option<bool> {
        audio::muted(mic)
    }
    fn audio_set_mute(&self, mic: bool, m: bool) {
        audio::set_mute(mic, m);
    }
    fn audio_app_muted(&self, pid: u32) -> Option<bool> {
        audio::app_muted(pid)
    }
    fn audio_app_set_mute(&self, pid: u32, m: bool) {
        audio::set_app_mute(pid, m);
    }
    fn meter_start(&self, hwnd: isize, changed: Box<dyn Fn() + Send>) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
        // SAFETY: plain queries of a window of this process; a handle that is gone answers "not visible".
        audio::meter_start(move || unsafe { IsIconic(hwnd as HWND) != 0 || IsWindowVisible(hwnd as HWND) == 0 }, changed);
    }
    fn meter_stop(&self) {
        audio::meter_stop();
    }
    fn meter_levels(&self) -> Vec<(audio::Src, f32)> {
        audio::levels()
    }

    fn bt_state(&self) -> bt::State {
        bt::state()
    }
    fn bt_refresh(&self, done: Ping) {
        bt::refresh(done);
    }
    fn bt_set_bluetooth(&self, on: bool, done: Ping) {
        bt::set_bluetooth(on, done);
    }
    fn bt_set_airplane(&self, on: bool, done: Ping) {
        bt::set_airplane(on, done);
    }
    fn bt_scan(&self, done: Ping) {
        bt::scan(done);
    }
    fn bt_pair(&self, id: String, session: u32, notify: bt::Notify) {
        bt::pair(id, session, notify);
    }
    fn bt_pair_poll(&self) -> Vec<bt::PairEvent> {
        bt::pair_poll()
    }
    fn bt_pair_accept(&self, session: u32, pin: Option<String>) {
        bt::pair_accept(session, pin);
    }
    fn bt_pair_cancel(&self, session: u32) {
        bt::pair_cancel(session);
    }
    fn bt_pair_settle(&self) {
        bt::pair_settle();
    }
    fn bt_unpair(&self, id: String, done: Ping) {
        bt::unpair(id, done);
    }
    fn bt_connect(&self, id: String, said: Ping, done: Ping) {
        bt::connect(id, true, said, done);
    }
    fn bt_disconnect(&self, id: String, said: Ping, done: Ping) {
        bt::connect(id, false, said, done);
    }
    fn bt_take_note(&self) -> Option<String> {
        bt::take_note()
    }

    fn power_battery(&self) -> Option<Battery> {
        power::status()
    }
    fn power_drives(&self) -> Vec<(char, u64, u64)> {
        power::drives()
    }
    fn storage_probe(&self, done: Ping) {
        crate::storage::probe(power::drives().into_iter().map(|d| d.0).collect(), done);
    }
    fn storage_system(&self, done: Ping) {
        crate::storage::measure_system(power::drives().into_iter().map(|d| d.0).collect(), done);
    }
    fn drive_model(&self, letter: char) -> Option<String> {
        crate::storage::model(letter)
    }
    fn drive_parts(&self, letter: char) -> (u64, u64) {
        crate::storage::parts(letter)
    }
    fn power_plan_text(&self) -> String {
        power::plan_text()
    }
    fn power_plans(&self) -> (Vec<String>, Option<usize>) {
        power::plans()
    }
    fn power_defaults(&self) -> Option<(usize, Option<usize>, Option<usize>)> {
        power::defaults()
    }
    fn power_set_plan(&self, i: usize) {
        power::set_plan(i);
    }
    fn power_timeouts(&self, t: power::Timeout) -> (Vec<String>, Option<usize>) {
        power::timeouts(t)
    }
    fn power_timeout_text(&self, t: power::Timeout) -> String {
        power::timeout_text(t)
    }
    fn power_set_timeout(&self, t: power::Timeout, i: usize) {
        power::set_timeout(t, i);
    }
    fn temp_text(&self) -> String {
        ext::temp_text()
    }
    fn temp_measured(&self) -> bool {
        ext::TEMP_BYTES.load(std::sync::atomic::Ordering::Relaxed) != u64::MAX
    }
    fn temp_measure(&self, done: Ping) {
        ext::measure_temp(done);
    }
    fn temp_clean(&self, done: Note) {
        ext::clean_temp(done);
    }
    fn bin_bytes(&self) -> Option<u64> {
        ext::bin_known()
    }
    fn bin_measure(&self, done: Ping) {
        ext::measure_bin(done);
    }
    fn bin_empty(&self, owner: isize) -> bool {
        let emptied = ext::empty_bin(hw(owner));
        if emptied {
            crate::storage::forget_bins();
        }
        emptied
    }

    fn net_adapters(&self) -> Vec<net::Adapter> {
        net::adapters()
    }
    fn wifi_radio(&self) -> Option<(bool, bool)> {
        wifi::radio()
    }
    fn wifi_list(&self) -> Vec<wifi::Net> {
        wifi::list()
    }
    fn wifi_scan(&self) {
        wifi::scan();
    }
    fn wifi_set_radio(&self, on: bool) {
        wifi::set_radio(on);
    }
    fn wifi_connect(&self, profile: &str, iface: &windows_sys::core::GUID) -> bool {
        wifi::connect(profile, iface)
    }
    fn wifi_disconnect(&self, iface: &windows_sys::core::GUID) -> bool {
        wifi::disconnect(iface)
    }
    fn wifi_saved(&self, profile: &str) -> Option<windows_sys::core::GUID> {
        wifi::saved(profile)
    }
    fn wifi_forget(&self, profile: &str, iface: Option<&windows_sys::core::GUID>) -> bool {
        wifi::forget(profile, iface)
    }
    fn wifi_add_and_connect(&self, ssid: &str, raw: &[u8], sec: wifi::Sec, key: &str, hidden: bool, iface: Option<&windows_sys::core::GUID>) -> Result<String, String> {
        wifi::add_and_connect(ssid, raw, sec, key, hidden, iface)
    }
    fn wifi_add_eap_and_connect(&self, ssid: &str, raw: &[u8], auth: &str, user: &str, pass: &str, hidden: bool, iface: Option<&windows_sys::core::GUID>) -> Result<String, String> {
        wifi::add_eap_and_connect(ssid, raw, auth, user, pass, hidden, iface)
    }
    fn vpns(&self) -> Vec<ext::Vpn> {
        ext::vpns()
    }
    fn vpn_dial(&self, name: String, pbk: Option<String>, done: Note) {
        std::thread::spawn(move || done(ext::dial(&name, pbk.as_deref()).map_or_else(|e| e, |_| tf!("VPN «{}» подключён", "VPN \"{}\" connected", ja: "VPN「{}」に接続しました", pt: "VPN \"{}\" conectada", zh: "VPN“{}”已连接", name))));
    }
    fn vpn_hang_up(&self, name: String, done: Note) {
        std::thread::spawn(move || {
            ext::hang_up(&name);
            done(tf!("VPN «{}» отключён", "VPN \"{}\" disconnected", ja: "VPN「{}」を切断しました", pt: "VPN \"{}\" desconectada", zh: "VPN“{}”已断开", name));
        });
    }
    fn proxy_text(&self) -> String {
        ext::proxy_text()
    }
    fn pac_text(&self) -> String {
        ext::pac_text()
    }
    fn proxy_set(&self, pac: bool, v: &str) -> bool {
        ext::set_proxy(pac, v)
    }
    fn proxy_changed(&self) {
        ext::proxy_changed();
    }

    fn programs(&self) -> Vec<ext::App> {
        ext::programs()
    }
    fn app_icon(&self, src: &[crate::appicon::Src]) -> Option<isize> {
        crate::appicon::get(src)
    }
    fn app_icons_load(&self, want: Vec<Vec<crate::appicon::Src>>, done: Ping) {
        crate::appicon::load(want, done);
    }
    fn uninstall(&self, program: &ext::App, failed: Ping) {
        let program = program.clone();
        std::thread::spawn(move || {
            use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
            // SAFETY: COM for the shell's prompt on a thread of its own, which ends right after.
            unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
            if !ext::uninstall(&program) {
                failed();
            }
        });
    }
    fn wu_state(&self) -> wu::State {
        wu::state()
    }
    fn wu_extra(&self) -> WuExtra {
        let i = wu::info();
        // our own search of this session may be newer than what Windows wrote down
        let last = i.checked.into_iter().chain(i.search).max();
        let history = i.history.iter().map(|(group, title, kb, t, ok, code)| wu::Hist { group: *group, title: title.clone(), kb: kb.clone(), when: sysx::when_unix(*t).map_or_else(String::new, crate::more::when_text), ok: *ok, code: code.clone() }).collect();
        WuExtra { restart: i.restart, last_check: last.and_then(sysx::when_unix), last_install: i.install.and_then(sysx::when_unix), history, active: i.active }
    }
    fn wu_cancel(&self) {
        wu::cancel();
    }
    fn wu_schedule(&self, s: wu::Sched) -> bool {
        wu::schedule(s)
    }
    fn wu_unschedule(&self) -> bool {
        wu::cancel_restart()
    }
    fn wu_admin(&self) -> bool {
        winrust_common::proc::elevated()
    }
    fn restart_apps(&self) -> Vec<String> {
        wu::open_apps()
    }
    fn open_link(&self, target: &str) -> bool {
        sysx::open_link(target)
    }
    fn restart_now(&self) -> bool {
        wu::restart()
    }
    fn wu_check(&self, done: Ping) {
        wu::check(done);
    }
    fn wu_install(&self, ids: Vec<String>, accepted: Vec<String>, done: Ping) {
        wu::install(ids, accepted, done);
    }

    fn menu_exts(&self) -> Option<Vec<menu::Entry>> {
        Some(menu::entries())
    }
    fn menu_set(&self, clsid: &str, on: bool) -> bool {
        menu::set(clsid, on)
    }

    fn bar_menu(&self) -> winrust_common::barmenu::Menu {
        winrust_common::barmenu::Menu::read()
    }
    fn bar_menu_save(&self, m: &winrust_common::barmenu::Menu) -> bool {
        winrust_common::barmenu::save(&m.text()).is_ok()
    }
    fn bar_has(&self, i: winrust_common::barmenu::Item) -> bool {
        i.here()
    }
    fn keys_text(&self) -> String {
        winrust_common::keys::text()
    }
    fn keys_save(&self, text: &str) -> bool {
        winrust_common::keys::save(text).is_ok()
    }
    fn keys_env(&self) -> crate::keyspage::Env {
        use winrust_common::{keys, style};
        // the bar's own files: its capture key and its switch of Alt+Space (what they say is checked as the page's own file is)
        let read = |name: &str| winrust_common::data_file(name).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let shot = read("shot.txt");
        let said = |k: &str| shot.lines().filter_map(|l| l.split_once('=')).find(|(a, _)| a.trim() == k).map(|(_, v)| v.trim());
        let running: Vec<String> = winrust_common::proc::list().into_iter().map(|p| p.1).collect();
        crate::keyspage::Env {
            explorer: winrust_common::settings::explorer_ready(),
            capture: style::CAPTURE_KEYS.get(),
            always: said("always") == Some("1"),
            shot_key: said("key").and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).filter(|&k| keys::refuse(keys::Act::Screen, k).is_none()).unwrap_or(0),
            other_capture: running.iter().any(|e| keys::takes_prtscn(e)),
            search_off: read("alt-space.txt").trim() == "0",
            reshell: running.iter().any(|e| e.eq_ignore_ascii_case("reshell.exe")),
            manager: winrust_common::replacement_file_manager().is_some(),
            terminal: winrust_common::terminal::exe().is_some(),
            win_i_windows: style::WIN_I_WINDOWS.get(),
        }
    }
    fn keys_record(&self, hwnd: isize, on: bool) {
        crate::keyrec::record(hwnd, on);
    }
    fn excl_text(&self) -> String {
        winrust_common::search::exclude_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
    }
    fn excl_save(&self, text: &str) -> bool {
        let Some(f) = winrust_common::search::exclude_file() else { return false };
        // a file that is there but is not text we can read (UTF-16, say) is not overwritten with what was read of it
        if f.exists() && std::fs::read_to_string(&f).is_err() {
            return false;
        }
        f.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&f, text).is_ok()
    }
    fn excl_drives(&self) -> Vec<char> {
        winrust_common::search::drive_letters()
    }
    fn excl_drive_label(&self, d: char) -> String {
        sys::drive_label(d)
    }
    fn excl_pick_folder(&self, owner: isize) -> Option<String> {
        sys::pick_folder(hw(owner))
    }
    fn search_old(&self) -> bool {
        crate::excl::service_is_old()
    }
    fn search_probe(&self, done: Ping) {
        crate::excl::probe(done);
    }

    fn night_kelvin(&self) -> u32 {
        ext::night_kelvin()
    }
    fn night_text(&self) -> String {
        ext::night_text()
    }
    fn night_limit(&self) -> Option<u32> {
        ext::night_limit()
    }
    fn night_set(&self, k: u32) {
        ext::set_night(k);
    }
    fn reg_dword(&self, key: &str, name: &str) -> Option<u32> {
        sys::dword(HKEY_CURRENT_USER, key, name)
    }
    fn reg_set_dword(&self, key: &str, name: &str, v: u32) -> bool {
        sys::set_hkcu_dword(key, name, v)
    }
    fn announce_theme(&self) {
        sys::announce_theme();
    }
    fn wallpaper_name(&self) -> String {
        crate::wall::name()
    }
    fn wallpaper_pick(&self, owner: isize) -> Result<(), ()> {
        sys::pick_wallpaper(hw(owner))
    }
    fn wallpapers(&self) -> Vec<crate::Wall> {
        crate::wall::walls()
    }
    fn windows_value(&self, name: &str) -> String {
        sys::string(HKEY_LOCAL_MACHINE, crate::NT, name).unwrap_or_default()
    }
    fn ram_text(&self) -> String {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: a plain query into a local.
        let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 { crate::gb(mem.ullTotalPhys) } else { "?".into() }
    }
    fn computer_name(&self) -> String {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
    fn about_info(&self) -> crate::more::AboutInfo {
        sysx::about_info()
    }
    fn assoc_apps(&self, a: &Assoc) -> (Vec<DefApp>, Option<usize>) {
        sysx::assoc_apps(a)
    }
    fn assoc_pick(&self, a: &Assoc, _i: usize, owner: isize, done: Note) {
        sysx::assoc_pick(a, owner, done);
    }
    fn own_default(&self, k: DefKind) -> String {
        sysx::own_default(k)
    }
    fn registered_app(&self, name: &str) -> bool {
        sys::string(HKEY_LOCAL_MACHINE, r"SOFTWARE\RegisteredApplications", name).is_some()
    }
    fn rename_pc(&self, name: &str) -> Result<(), String> {
        sysx::rename_pc(name)
    }
    fn user_name(&self) -> String {
        std::env::var("USERNAME").unwrap_or_default()
    }
    fn set_lang(&self, l: winrust_common::Lang) -> bool {
        winrust_common::set_lang(l)
    }
    fn wallpaper_select(&self, k: usize, done: Note) {
        crate::wall::select(k, done);
    }
    fn wall_prepare(&self, done: Ping) {
        crate::wall::prepare(done);
    }
    fn live_state(&self) -> crate::live::State {
        crate::live::state()
    }
    fn live_refresh(&self, opened: bool, done: Ping) {
        crate::live::refresh(opened, done);
    }
    fn live_play(&self, on: Option<usize>, id: Option<&str>, said: Note, done: Ping) {
        crate::live::play(on, id, said, done);
    }
    fn live_open_engine(&self) -> bool {
        crate::live::open_engine()
    }
    fn live_set(&self, l: winrust_common::live_wallpaper::Live) -> bool {
        crate::live::set(&l)
    }
    fn live_add(&self, owner: isize, on: Option<usize>, started: Ping, said: Note, done: Ping) {
        crate::live::add(owner, on, started, said, done);
    }
    fn live_thumb(&self, w: &crate::live::Want) -> Result<Option<std::sync::Arc<crate::wall::Thumb>>, ()> {
        crate::live::thumb(w)
    }
    fn live_thumbs(&self, want: Vec<crate::live::Want>, done: Ping) {
        crate::live::thumbs(want, done);
    }
    fn accent(&self) -> usize {
        winrust_common::style::accent() as usize
    }
    fn accent_set(&self, i: usize) {
        if let Some(&a) = winrust_common::style::Accent::ALL.get(i) {
            winrust_common::style::set_accent(a);
        }
    }
    fn opt_list(&self, o: Opt) -> (Vec<String>, Option<usize>) {
        sysx::opt_list(o)
    }
    fn opt_set(&self, o: Opt, i: usize) -> bool {
        sysx::opt_set(o, i)
    }
    fn opt_default(&self, o: Opt) -> Option<usize> {
        sysx::opt_default(o)
    }
    fn gauge(&self, g: Gauge) -> Option<f32> {
        sysx::gauge(g)
    }
    fn gauge_set(&self, g: Gauge, v: f32) {
        sysx::gauge_set(g, v);
    }
    fn brightness_read(&self, done: Ping) {
        crate::brightness::read(done);
    }
    fn flag(&self, f: &Flag) -> Option<bool> {
        sysx::flag(f)
    }
    fn flag_set(&self, f: &Flag, on: bool) -> bool {
        sysx::flag_set(f, on)
    }
    fn notify_apps(&self) -> Vec<NotifyApp> {
        sysx::notify_apps()
    }
    fn notify_count(&self, done: Ping) {
        sysx::notify_count(done);
    }
    fn notify_set(&self, id: &str, mode: usize) -> bool {
        sysx::notify_set(id, mode)
    }
    fn consent(&self, cap: Cap) -> Consent {
        sysx::consent(cap)
    }
    fn sec(&self) -> Sec {
        security::live::get()
    }
    fn sec_read(&self, done: Ping) {
        security::live::read(done);
    }
    fn sec_log(&self, done: Ping) {
        security::live::read_log(done);
    }
    fn sec_run(&self, what: Run, done: Note) {
        security::live::run(what, done);
    }
    fn sec_stop(&self, done: Note) {
        security::live::stop(done);
    }
    fn sec_restore(&self, id: String, path: String, done: Note) {
        security::live::restore(id, path, done);
    }
    fn open_security(&self) {
        sysx::open_security();
    }
    fn layouts(&self) -> Vec<Layout> {
        sysx::layouts()
    }
    fn date_pat(&self) -> String {
        sysx::date_pat()
    }
    fn clock_text(&self) -> String {
        sysx::clock_text()
    }
    fn region_text(&self) -> String {
        sysx::region_text()
    }
    fn numbers_text(&self) -> String {
        sysx::numbers_text()
    }
    fn time_server(&self) -> String {
        sysx::time_server()
    }
    fn time_sync(&self, done: Note) {
        sysx::time_sync(done);
    }
    fn local_now(&self) -> (u16, u16, u16, u16, u16) {
        sysx::local_now()
    }
    fn set_clock(&self, at: String, done: Note) {
        sysx::set_clock(at, done);
    }
    fn init(&self) {
        audio::init();
    }
    fn start(&self, hwnd: isize) {
        wifi::watch(hw(hwnd));
    }
    fn identify(&self, mons: &[display::Mon]) {
        crate::identify::show(mons);
    }
}
