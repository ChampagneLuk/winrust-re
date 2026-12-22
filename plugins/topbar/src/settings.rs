//! topbar: the gear's panel (the Obsidian "Bar settings") and what it asks of the bar (split out of main.rs; shares its items
//! through `super::*`). The panel itself is `ui::settings_panel`; it writes the look through `winrust_common::style` and asks
//! for everything that needs the bar through [`act`].
use super::*;
use std::sync::atomic::{AtomicU64, AtomicU8};
use ui::settings_panel::{Act, Info, Page, SettingsPanel, System};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};


/// 0 not read yet, 1 on, 2 off, 3 there is no task.
static AUTO: AtomicU8 = AtomicU8::new(0);

/// The gear was clicked: open the settings panel above it, or close it.
pub(crate) unsafe fn settings_toggle() {
    ui::panel::toggle(ui::panel::Id::Bar, || {
        let a = anchor(if i18n::style::SHOW_GEAR.get() { GEAR } else { 0 })?;
        thread::spawn(auto_update_read); // Task Scheduler is slow to answer: the panel shows the switch when it knows
        Some((Box::new(SettingsPanel::new(info(), i18n::style::themes(), Page::Main)), a))
    });
}

/// The island's menu asked for its settings: the panel opens on "Widgets and tray", where the island's group is.
pub(crate) unsafe fn island_settings() {
    open_page(Page::Widgets);
}

/// A note about a screenshot asked for its settings.
pub(crate) unsafe fn shot_settings() {
    open_page(Page::Shot);
}

/// The calendar panel asked for the calendars' settings.
pub(crate) unsafe fn calendar_settings() {
    open_page(Page::Calendar);
}

unsafe fn open_page(page: Page) {
    if ui::panel::is_open(ui::panel::Id::Bar) {
        ui::panel::close();
    }
    let Some(a) = anchor(if i18n::style::SHOW_GEAR.get() { GEAR } else { 0 }) else { return };
    thread::spawn(auto_update_read);
    ui::panel::open(Box::new(SettingsPanel::new(info(), i18n::style::themes(), page)), a);
}

/// Windows' own "choose a folder" window; `None` when it was closed without a choice.
unsafe fn pick_folder() -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
    d.Show(None).ok()?;
    let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = name.to_string().ok();
    CoTaskMemFree(Some(name.0.cast()));
    path
}

/// Windows' own "save as" (`save`: the name it offers) or "open" window for a file of looks; `None` when it was closed without a
/// choice.
unsafe fn looks_file(save: Option<&str>) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH};
    use windows::core::w;
    let d: IFileDialog = CoCreateInstance(if save.is_some() { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
    d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM).ok()?;
    // (.txt: what the list of all templates was saved as before each had its own button)
    let (own, all) = (COMDLG_FILTERSPEC { pszName: w!("*.winrust-look"), pszSpec: w!("*.winrust-look") }, COMDLG_FILTERSPEC { pszName: w!("*.winrust-look, *.txt"), pszSpec: w!("*.winrust-look;*.txt") });
    d.SetFileTypes(&[if save.is_some() { own } else { all }]).ok()?;
    d.SetDefaultExtension(w!("winrust-look")).ok()?;
    if let Some(name) = save {
        let name: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
        d.SetFileName(&windows::core::HSTRING::from(format!("{name}.winrust-look"))).ok()?;
    }
    d.Show(None).ok()?;
    let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = name.to_string().ok();
    CoTaskMemFree(Some(name.0.cast()));
    path.map(PathBuf::from)
}

/// Saved look `n` into a file the user names; the note to show afterwards.
unsafe fn export_look(n: usize) -> Option<String> {
    let look = i18n::style::themes().into_iter().nth(n)?;
    let path = looks_file(Some(&look.name))?;
    Some(match std::fs::write(path, i18n::style::export_looks(&[look])) {
        Ok(()) => t!("Шаблон сохранён в файл", "The template was saved to the file", ja: "テンプレートをファイルに保存しました", pt: "O modelo foi salvo no arquivo", zh: "模板已保存到文件").into(),
        Err(_) => t!("Не удалось записать файл", "Could not write the file", ja: "ファイルに書き込めませんでした", pt: "Não foi possível gravar o arquivo", zh: "无法写入文件").into(),
    })
}

/// The looks of a file the user picks, added to the saved ones; the note to show afterwards. No more of the file is read than
/// the limit, and nothing of it is taken unless all of it is looks.
unsafe fn import_looks() -> Option<String> {
    use std::io::Read;
    let path = looks_file(None)?;
    let mut text = String::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(i18n::style::LOOKS_MAX_BYTES + 1).read_to_string(&mut text));
    if text.len() as u64 > i18n::style::LOOKS_MAX_BYTES {
        return Some(t!("Файл не принят: он больше 64 КБ", "File refused: it is larger than 64 KB", ja: "ファイルは受け付けられません: 64 KB を超えています", pt: "Arquivo recusado: maior que 64 KB", zh: "文件被拒绝：超过 64 KB").into());
    }
    Some(match read.ok().map(|_| i18n::style::import_looks(&text)) {
        None => t!("Файл не принят: это не текстовый файл шаблонов", "File refused: it is not a text file of templates", ja: "ファイルは受け付けられません: テンプレートのテキスト ファイルではありません", pt: "Arquivo recusado: não é um arquivo de texto de modelos", zh: "文件被拒绝：不是模板文本文件").into(),
        Some(Err(line)) => tf!("Файл не принят: строка {line} — не шаблон WinRust", "File refused: line {line} is not a WinRust template", ja: "ファイルは受け付けられません: {line} 行目は WinRust のテンプレートではありません", pt: "Arquivo recusado: a linha {line} não é um modelo do WinRust", zh: "文件被拒绝：第 {line} 行不是 WinRust 模板"),
        Some(Ok(new)) => {
            let mut list = i18n::style::themes();
            let n = i18n::style::merge_looks(&mut list, new, ui::settings_panel::MAX_TEMPLATES);
            if n == 0 {
                t!("В файле нет новых шаблонов", "No new templates in the file", ja: "ファイルに新しいテンプレートはありません", pt: "Nenhum modelo novo no arquivo", zh: "文件中没有新模板").into()
            } else {
                i18n::style::save_themes(&list);
                tf!("Добавлено шаблонов: {n}", "Templates added: {n}", ja: "追加したテンプレート: {n}", pt: "Modelos adicionados: {n}", zh: "已添加模板：{n}")
            }
        }
    })
}

/// What the panel needs to know about the program around it.
fn info() -> Info {
    Info { version: version(), auto: auto_update, act, system, wallpaper, displays: || unsafe { bars::displays() }, glass: || match unsafe { glass::now() } { glass::Material::Solid(why) => Some(why), _ => None } }
}

/// The desktop wallpaper's file, for the previews.
fn wallpaper() -> String {
    // SAFETY: a plain system query into a local buffer.
    unsafe { vdesk::system_wallpaper() }
}

/// The version of the root crate (the installer's `CARGO_PKG_VERSION`, read from its manifest at build time).
fn release() -> &'static str {
    include_str!("../../../Cargo.toml").lines().find_map(|l| l.strip_prefix("version = \"")?.split('"').next()).unwrap_or("0")
}

/// The installed WinRust version: the one the updater wrote when it last swapped files, else this release's.
pub(crate) fn version() -> String {
    let file = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"WinRust\version.txt"));
    file.and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| s.trim().trim_start_matches('v').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| release().to_string())
}

fn auto_update() -> Option<bool> {
    match AUTO.load(Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Reads the installer's own AutoUpdate flag (missing = on), the one place the choice is kept (`src/update`). Not the task:
/// it runs as SYSTEM, and a user's `schtasks /query` of it is refused, which showed the switch off on every PC.
fn auto_update_read() {
    let installed = std::env::var_os("ProgramFiles").is_some_and(|p| PathBuf::from(p).join(r"WinRust\WinRust.exe").is_file());
    let off = reg_dword(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust", "AutoUpdate") == Some(0);
    AUTO.store(if !installed { 3 } else if off { 2 } else { 1 }, Relaxed);
}

fn reg_dword(path: &str, name: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut n = 4u32;
    // SAFETY: reads one DWORD into a local; the strings are NUL-terminated.
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut _, &mut n) };
    (r == 0).then_some(v)
}

/// %ProgramData%\WinRust\alt-space.txt: `0` leaves Alt+Space to the program in front (and to rs-launcher's own hotkey), anything
/// else, or no file, lets the bar's hook open its search with it. Read again at most once a second: the hook asks on each Alt+Space.
fn alt_space_file() -> Option<PathBuf> {
    winrust_common::data_file("alt-space.txt")
}

static ALT_SPACE_ON: AtomicU8 = AtomicU8::new(0); // 0 not read yet, 1 on, 2 off
static ALT_SPACE_AT: AtomicU64 = AtomicU64::new(0);

/// What [`alt_space`] said last, without reading anything: for the keyboard hook.
pub(crate) fn alt_space_on() -> bool {
    ALT_SPACE_ON.load(Relaxed) != 2
}

pub(crate) fn alt_space() -> bool {
    // SAFETY: a plain clock read.
    let now = unsafe { GetTickCount64() };
    if ALT_SPACE_ON.load(Relaxed) == 0 || now.saturating_sub(ALT_SPACE_AT.load(Relaxed)) > 1000 {
        // what the Shortcuts page of the settings says about the search is before this switch
        let (keys, search) = (winrust_common::keys::now(), winrust_common::keys::Act::Search);
        let off = if keys.said(search).is_some() { keys.moved(search) } else { alt_space_file().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|s| s.trim() == "0") };
        ALT_SPACE_ON.store(if off { 2 } else { 1 }, Relaxed);
        ALT_SPACE_AT.store(now, Relaxed);
    }
    ALT_SPACE_ON.load(Relaxed) == 1
}

fn set_alt_space(on: bool) {
    winrust_common::keys::forget("search");
    ALT_SPACE_ON.store(if on { 1 } else { 2 }, Relaxed);
    // SAFETY: a plain clock read.
    ALT_SPACE_AT.store(unsafe { GetTickCount64() }, Relaxed);
    if let Some(f) = alt_space_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, if on { "1" } else { "0" });
    }
}

/// What the advanced page can tell about this machine (it only shows it: the installer changes these).
fn system() -> System {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_default();
    System {
        shell: !EXPLORER_UP.load(Relaxed),
        tray: None,
        search_key: alt_space(),
        taskmgr_key: pf.join(r"rtaskmgr\rtaskmgr-win32.exe").is_file(),
        clipboard: true, // the bar itself keeps the history (hist.rs)
        keys: winrust_common::keys::now(),
        capture: shot::cfg().key,
        hibernate: winrust_common::power::can_hibernate(),
        wsearch_off: reg_dword(r"SYSTEM\CurrentControlSet\Services\WSearch", "Start").map(|s| s == 4),
        taskbar_hidden: true, // while the bar runs, Windows' own taskbar is hidden (hide_taskbar)
    }
}

/// What the panel asks the bar for; runs after the click that asked, with the panel still open.
fn act(a: Act) {
    // SAFETY: the bar's own UI thread (the panel's window procedure runs the click).
    unsafe {
        match a {
            Act::Relook => relook(),
            Act::Language => bars::invalidate_all(),
            Act::Mode => {
                follow_windows();
                theme_changed();
            }
            Act::Tile => tile_windows(),
            Act::OpenLog => open_log(),
            Act::Restart => restart_bar(),
            Act::Remove => remove_plugins(),
            Act::CheckUpdate => check_update(),
            Act::AutoUpdate(on) => set_auto_update(on),
            Act::AltSpace(on) => {
                set_alt_space(on);
                say(if on {
                    t!("Alt+Space открывает поиск WinRust:RE", "Alt+Space opens WinRust:RE search", ja: "Alt+Space で WinRust:RE 検索を開きます", pt: "Alt+Space abre a busca do WinRust:RE", zh: "Alt+Space 打开 WinRust:RE 搜索")
                } else {
                    t!("Alt+Space оставлен программам", "Alt+Space is left to other programs", ja: "Alt+Space は他のプログラムに任せます", pt: "Alt+Space fica para outros programas", zh: "Alt+Space 交给其他程序")
                });
            }
            Act::Say(text) => say(text),
            Act::ShotEdit => shot::edit_cfg(),
            Act::ShotOpenFolder => {
                let dir = shot::folder(&shot::cfg());
                let _ = std::fs::create_dir_all(&dir);
                let _ = Command::new(winrust_common::proc::system_explorer()).arg(dir).spawn();
            }
            Act::LookExport(n) => {
                let msg = export_look(n);
                open_page(Page::Templates); // the file window took the focus, and the panel closed
                if let Some(m) = msg {
                    say(&m);
                }
            }
            Act::LooksImport => {
                let msg = import_looks();
                open_page(Page::Templates);
                if let Some(m) = msg {
                    say(&m);
                }
            }
            Act::ShotFolder => {
                // the window takes the focus, so the panel closes: it comes back on the same page with the new folder
                if let Some(dir) = pick_folder() {
                    shot::set("folder", &dir);
                }
                shot_settings();
            }
        }
    }
}

/// Puts the bar in the new look: its place and size may have changed (the renderer glides to them), the colours too; the panel
/// follows the bar.
pub(crate) unsafe fn relook() {
    reload_resized(); // the "App icons" row: the icons at the new size
    refresh_buttons(); // "never combine" may have been switched: the buttons are the apps' or the windows' at once
    bars::sync(); // every bar: the place and size, and the bars of the other monitors that the settings ask for or no longer do
    if let Some(a) = anchor(if i18n::style::SHOW_GEAR.get() { GEAR } else { 0 }) {
        ui::panel::reanchor(ui::panel::Id::Bar, a);
    }
    island::tick(); // switched on or off, another shape, another opacity
}

/// "Follow Windows" of the Templates page: the bar's mode changed (Windows', or the Appearance row's pick), so the saved look
/// chosen for it is put on. A template may be of another style: the bars are placed again.
pub(crate) unsafe fn follow_windows() {
    if i18n::style::follow_sync() {
        relook();
    }
}

/// A toast over the bar.
pub(crate) unsafe fn say(text: &str) {
    if let Some(a) = anchor(NONE) {
        ui::toast::show(text, a.side, a.bar, (a.origin.0, a.origin.1, a.screen.0, a.screen.1));
    }
}

unsafe fn open_log() {
    let log = std::env::var_os("ProgramData").map(|p| PathBuf::from(p).join(r"plugin-launcher\install.log")).filter(|p| p.is_file());
    match log {
        Some(p) => {
            let _ = winrust_common::system::tool("notepad.exe").arg(p).spawn();
            say(t!("Журнал открыт в Блокноте", "The log opened in Notepad", ja: "ログをメモ帳で開きました", pt: "O log foi aberto no Bloco de Notas", zh: "日志已在记事本中打开"));
        }
        None => say(t!("Журнала установки ещё нет", "There is no install log yet", ja: "インストール ログはまだありません", pt: "Ainda não há log de instalação", zh: "还没有安装日志")),
    }
}

/// Starts the bar again once this one has gone (the single-instance guard lets only one live), and closes this one after the
/// toast has been seen.
unsafe fn restart_bar() {
    let Ok(exe) = std::env::current_exe() else { return };
    let ping = winrust_common::system::tool_path("ping");
    let line = format!("/s /c \"\"{}\" -n 4 127.0.0.1 >nul & start \"\" \"{}\"\"", ping.display(), exe.display());
    if winrust_common::system::tool("cmd").raw_arg(line).creation_flags(NO_WINDOW).spawn().is_err() {
        return;
    }
    say(t!("Панель перезапущена", "The bar restarted", ja: "バーを再起動しました", pt: "A barra foi reiniciada", zh: "任务栏已重启"));
    crate::desks_win::RESTARTING.store(true, Relaxed); // the windows of the other desktops stay hidden for the bar that comes
    let bar = BAR.load(Relaxed);
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(1400));
        // SAFETY: posts WM_CLOSE to our own window (a window handle is valid from any thread to post to).
        unsafe { PostMessageW(bar as HWND, WM_CLOSE, 0, 0) };
    });
}

/// "Remove every plugin": the installer's own rollback, which asks for UAC.
unsafe fn remove_plugins() {
    let exe = winrust_common::installed(r"WinRust\WinRust.exe");
    match exe {
        Some(exe) => {
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("rollback --yes").as_ptr(), null(), SW_SHOWNORMAL);
            say(t!("Все плагины будут удалены после подтверждения UAC", "Every plugin is removed after the UAC prompt", ja: "UAC の確認後にすべてのプラグインが削除されます", pt: "Todos os plugins serão removidos após a confirmação do UAC", zh: "确认 UAC 后将删除所有插件"));
        }
        None => say(t!("Установщик WinRust не найден", "The WinRust installer was not found", ja: "WinRust インストーラーが見つかりません", pt: "O instalador do WinRust não foi encontrado", zh: "未找到 WinRust 安装程序")),
    }
}

/// "Check now": the installer's `autoupdate now`, a person's check that answers in message boxes whether the daily task is on
/// or off (running the disabled task did nothing). It installs into Program Files, hence the UAC prompt.
unsafe fn check_update() {
    match winrust_common::installed(r"WinRust\WinRust.exe") {
        Some(exe) => {
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("autoupdate now").as_ptr(), null(), SW_HIDE);
        }
        None => say(t!("Установщик WinRust не найден", "The WinRust installer was not found", ja: "WinRust インストーラーが見つかりません", pt: "O instalador do WinRust não foi encontrado", zh: "未找到 WinRust 安装程序")),
    }
}

unsafe fn set_auto_update(on: bool) {
    // through the installer, which also writes the choice where a later install or update reads it (a bare schtasks /disable was
    // undone by the next install)
    let exe = winrust_common::system::program_files().join(r"WinRust\WinRust.exe");
    let done = Command::new(exe).args(["autoupdate", if on { "on" } else { "off" }]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    auto_update_read(); // what the installer left: off where Windows refused the task
    if !done {
        say(t!("Не удалось переключить автообновление", "Automatic updates could not be switched", ja: "自動更新を切り替えられませんでした", pt: "Não foi possível alternar as atualizações automáticas", zh: "无法切换自动更新"));
    }
}
