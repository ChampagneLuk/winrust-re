//! Automatic updates without a UAC prompt: a scheduled task runs `WinRust.exe autoupdate` as SYSTEM at boot and once a day.
//! It reads the latest release's signed manifest (manifest.rs), downloads only the exes whose hash differs from the
//! installed copy, checks each against the manifest and swaps it in. Nothing new is installed and no setting is changed:
//! only files that are already in Program Files get replaced.
//!
//! A running exe cannot be overwritten but can be renamed: the old one becomes `<name>.exe.old` (deleted on the next run)
//! and the new one is used from the program's next start (sign-in, reboot, or when rs-shell restarts it).
use crate::*;
mod manifest;
pub(crate) mod swap;
pub(crate) use manifest::{is_not_found, sha256_hex, ver}; // also the terminal's download (install/terminal.rs)
use manifest::{marker_outdated, own_version, verify};
pub(crate) use swap::swap_all; // also the installer's update of the terminal, which must not end the open windows

/// The owner's ed25519 public key (`winrust-sign keygen`). The private half never enters the repository.
const KEY: &str = include_str!("../../update-key.pub");
pub(crate) const BASE: &str = "https://github.com/limeflash/winrust-re/releases";
const TASK: &str = "WinRust-update";
/// The "Installed apps" entry: WinRust can be removed from Windows Settings even when the downloaded exe is gone (#178).
const ARP: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust";

fn home() -> PathBuf {
    program_files().join("WinRust")
}

fn self_exe() -> PathBuf {
    home().join("WinRust.exe")
}

/// Where a released file lives once installed (debloat.exe in two places). Names are the ones in payload.txt.
pub(crate) fn targets(name: &str) -> Vec<PathBuf> {
    let pf = program_files();
    match name {
        "WinRust.exe" => vec![self_exe()],
        "rs.exe" | "rs-launcher.exe" => vec![prog_dir().join(name)],
        "Task manager.exe" => vec![tm_dir().join("rtaskmgr-win32.exe")],
        "rs-du.exe" => vec![tm_dir().join(name)],
        "rs-wallpaper.exe" => vec![st_dir().join(name)], // Settings starts it, from its own folder
        "debloat.exe" => vec![tm_dir().join(name), db_dir().join(name)],
        "topbar.exe" | "reshell.exe" => vec![bar_dir().join(name)],
        "rust-explorer.exe" => vec![rx_dir().join(name), files_dir().join(FILES_EXE)], // and the copy that is the app alone
        "rs-shell.exe" => vec![rx_dir().join(name)],
        "winrust-disk.exe" | "photoview.exe" | "videoview.exe" | "rust-settings.exe" | "rs-term.exe" | "purge.exe" => vec![pf.join(name.trim_end_matches(".exe")).join(name)],
        // the Windows tools and mmc's stand-in (install/standin.rs): each in a folder of its own name
        "rs-notepad.exe" | "rs-calc.exe" | "rs-events.exe" | "rs-devices.exe" | "rs-regedit.exe" | "rs-diskmgmt.exe" | "rs-mmc.exe" => vec![pf.join(name.trim_end_matches(".exe")).join(name)],
        _ => vec![],
    }
}

/// curl.exe ships with Windows 10 1803+ and Windows 11 (schannel TLS, the system's certificates).
/// shortcut: no proxy from the user's settings (the task runs as SYSTEM); switch to WinHTTP if someone needs one.
fn fetch(url: &str, dst: &Path) -> Result<(), String> {
    let curl = winrust_common::system::tool_path("curl");
    run(&curl.to_string_lossy(), &["-fsSL", "--retry", "2", "--max-time", "600", "-o", &dst.to_string_lossy(), url])
}

/// Leftovers of earlier swaps whose program has exited since.
fn sweep() {
    for t in PAYLOAD.iter().map(|(n, _)| *n).chain(["WinRust.exe"]).flat_map(targets) {
        if swap::restore_missing(&t) {
            log(&format!("autoupdate: {} was missing after an interrupted update, the previous copy is back", t.display()));
        }
        if let Err(e) = swap::sweep_target(&t) {
            log(&format!("autoupdate: {e}"));
        }
    }
}

/// The installed copies of `name` whose bytes differ from `sha`, and the ones that are there but cannot be read: those must not
/// count as "up to date" (the version would be recorded over a file nobody looked at). A missing copy is not installed.
fn stale_targets(name: &str, sha: &str) -> (Vec<PathBuf>, Vec<String>) {
    let (mut stale, mut unreadable) = (vec![], vec![]);
    for t in targets(name) {
        match fs::read(&t) {
            Ok(b) if sha256_hex(&b) != sha => stale.push(t),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => unreadable.push(format!("{}: {e}", t.display())),
        }
    }
    (stale, unreadable)
}

/// A machine-wide named mutex held while an update runs.
struct OneAtATime(windows_sys::Win32::Foundation::HANDLE);

impl OneAtATime {
    /// None when another update holds it.
    fn take() -> Option<Self> {
        use windows_sys::Win32::{Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError}, System::Threading::CreateMutexW};
        let name: Vec<u16> = r"Global\WinRust-autoupdate".encode_utf16().chain([0]).collect();
        // SAFETY: a plain named mutex; the handle is closed on drop, or here when it is not ours.
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return None;
            }
            Some(Self(h))
        }
    }
}

impl Drop for OneAtATime {
    fn drop(&mut self) {
        // SAFETY: closed once; the mutex goes away with its last handle.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// `autoupdate`: the scheduled check.
pub(crate) fn autoupdate() -> Result<String, String> {
    // the one switch (`autoupdate off`): while it is off nothing runs by itself; a person asks with `check_now`
    if !autoupdate_enabled() {
        return Ok(t!("автообновление отключено", "autoupdate: disabled", ja: "自動更新: 無効", pt: "autoupdate: desativado", zh: "自动更新：已禁用").into());
    }
    update(None)
}

/// A person asks for a check: the switch of the daily one does not apply, and nothing is installed without a yes to the version
/// found (`confirm`). Up to date and "no release" are answers too.
pub(crate) fn check_now(confirm: impl FnOnce(&str) -> bool) -> Result<String, String> {
    let have = installed().unwrap_or_else(|| current().to_string());
    approved_update(probe(&have), &have, confirm, |v| update(Some(v)))
}

/// Only an explicit yes gets to `apply`, and `apply` gets the version that was shown.
fn approved_update(found: Result<Option<String>, String>, have: &str, confirm: impl FnOnce(&str) -> bool, apply: impl FnOnce(&str) -> Result<String, String>) -> Result<String, String> {
    match found? {
        None => Ok(tf!("{}: всё актуально", "{}: up to date", ja: "{}: 最新です", pt: "{}: atualizado", zh: "{}：已是最新", have)),
        Some(v) if confirm(&v) => apply(&v),
        Some(_) => Ok(t!("Обновление отменено", "Update canceled", ja: "更新をキャンセルしました", pt: "Atualização cancelada", zh: "已取消更新").into()),
    }
}

/// Downloads and swaps in the latest release; `approved`: only if it still is this version.
fn update(approved: Option<&str>) -> Result<String, String> {
    // One at a time: the daily task and a manual run would delete each other's download folder and interleave the renames of a
    // swap (the failure that leaves an exe missing).
    let Some(one) = OneAtATime::take() else {
        return Ok(t!("обновление уже выполняется", "another update is already running", ja: "別の更新が実行中です", pt: "outra atualização já está em execução", zh: "另一个更新正在进行").into());
    };
    sweep();
    standin_repair();
    let work = home().join("update"); // under Program Files: a normal user cannot swap a file between check and copy
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let r = check(&work, approved);
    // A new WinRust.exe was swapped in: it brings its own plugins now, not at the next daily run. It runs while we wait and hold
    // the lock, so its result lands in this answer and nothing else swaps files meanwhile.
    let own = if r.as_ref().is_ok_and(|m| m.contains("WinRust.exe")) { run_self_apply() } else { from_self(&work) };
    let _ = fs::remove_dir_all(&work);
    let term = term_refresh(); // its own release, in its own repository (install/terminal.rs)
    for r in [&r, &own, &term] {
        match r {
            Ok(m) if m.is_empty() => {}
            Ok(m) => log(&format!("autoupdate: {m}")),
            Err(e) => log(&tf!("autoupdate: ОШИБКА {e}", "autoupdate: ERROR {e}", ja: "自動更新: エラー {e}", pt: "autoupdate: ERRO {e}", zh: "autoupdate: 错误 {e}")),
        }
    }
    // the bar (and its hotkeys) still run the exe a swap moved aside (`.old`, kept while it runs): each is started again from the
    // new one through its own logon task (the user's session and run level); before, a new bar came only with the next sign-in
    for name in ["topbar", "reshell"] {
        let moved = fs::read_dir(bar_dir()).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&format!("{name}.exe.old")));
        // without its logon task (a Run-key install) it could not be started again from here: it keeps running until the next sign-in
        if !moved || !crate::task::exists(name) {
            continue;
        }
        use winrust_common::proc;
        let exe = bar_dir().join(format!("{name}.exe"));
        let old = proc::running(&exe);
        if old.is_empty() {
            continue; // not running: ended by the user, or nobody is signed in
        }
        // ended with a code of its own: the watchdog brings such a bar back, one the user ended it leaves closed
        let again = restart(
            || old.iter().all(|&p| proc::end(p, proc::ENDED_FOR_UPDATE, 10_000)),
            || _ = crate::task::run(name),
            || {
                std::thread::sleep(std::time::Duration::from_secs(2));
                proc::running(&exe).iter().any(|p| !old.contains(p))
            },
        );
        match again {
            Ok(()) => log(&format!("autoupdate: {name} was restarted on its new exe")),
            Err(why) => log(&format!("autoupdate: {name} {why}")),
        }
    }
    // "Installed apps" kept the version of the first install
    if let Some(v) = installed() {
        let _ = run("reg", &["add", ARP, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", &shown_version(Some(&v), current()), "/f"]);
    }
    drop(one);
    combine_outcomes(r, own)
}

/// Ends the old processes of a swapped program and starts it again: only once they are gone (the Task Scheduler drops a start
/// while it still counts an instance as running), and again until a new one is there.
pub(crate) fn restart(end_old: impl FnOnce() -> bool, mut start: impl FnMut(), mut is_up: impl FnMut() -> bool) -> Result<(), &'static str> {
    if !end_old() {
        return Err("could not be ended: it runs the old exe until the next sign-in");
    }
    for _ in 0..5 {
        start();
        if is_up() {
            return Ok(());
        }
    }
    Err("did not start again: it comes with the next sign-in")
}

/// What "Installed apps" shows: the installed release (version.txt), or this build when it is newer. Without the `v`.
fn shown_version(recorded: Option<&str>, own: &str) -> String {
    recorded.map(str::trim).filter(|r| ver(r) > ver(own)).unwrap_or(own).trim_start_matches('v').to_string()
}

/// Puts this installer copy (`me`, the build `own`) where the task runs it from, in `home`, and moves version.txt forward. An
/// older downloaded installer leaves the newer updater in place: version.txt would go on calling its exe current and nothing
/// would replace it until the next release. plugins.txt goes, so that the newer copy puts back the plugins this one installed.
fn place_updater(me: &Path, home: &Path, own: &str) -> Result<(), String> {
    let (dst, marker) = (home.join("WinRust.exe"), home.join("version.txt"));
    let recorded = fs::read_to_string(&marker).unwrap_or_default();
    if dst.is_file() && marker_outdated(own, recorded.trim()) {
        let _ = fs::remove_file(home.join("plugins.txt"));
        return Ok(());
    }
    put(me, &dst)?;
    // installed by hand over an older release: the old marker kept About on it (#836); from_self now brings the other plugins
    if marker_outdated(&recorded, own) {
        soft("version.txt", fs::write(&marker, own).map_err(|e| e.to_string()));
    }
    Ok(())
}

/// Stage 1 (the release) and stage 2 (the new copy's own plugins) in one answer: `Result::and` lost the other one's message.
fn combine_outcomes(first: Result<String, String>, second: Result<String, String>) -> Result<String, String> {
    let failed = first.is_err() || second.is_err();
    let text = [first, second].into_iter().map(|r| r.unwrap_or_else(|e| e)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
    if failed { Err(text) } else { Ok(text) }
}

/// Stage 2 in the copy that was just swapped in.
fn run_self_apply() -> Result<String, String> {
    let o = Command::new(self_exe()).args(["autoupdate", "apply"]).creation_flags(0x0800_0000).output().map_err(|e| format!("autoupdate apply: {e}"))?;
    let text = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.status.success() { Ok(text) } else { Err(if text.is_empty() { format!("autoupdate apply: {}", o.status) } else { text }) }
}

/// `autoupdate apply`: stage 2 alone, for the updater that waits for it under its lock (so it takes none itself).
pub(crate) fn autoupdate_apply() -> Result<String, String> {
    let work = home().join("update-apply");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let r = from_self(&work);
    let _ = fs::remove_dir_all(&work);
    r
}

/// Where `name` belongs when it is a new part of a program that is installed: the live wallpaper's player came with v0.8.14, and Settings of
/// before that has none beside it. The updater adds nothing else (it replaces what is there).
fn missing_part(name: &str) -> Option<PathBuf> {
    let t = (name == winrust_common::live_wallpaper::PLAYER).then(|| st_dir().join(name))?;
    (st_dir().join("rust-settings.exe").is_file() && !t.exists()).then_some(t)
}

/// A release may ship WinRust.exe alone (the plugins ride inside it). Once the auto-updater has put such a release in
/// (version.txt is this copy's own version), this copy replaces installed plugins that differ from the ones it carries,
/// once per version (plugins.txt). A plugin updated by hand afterwards (`update`, a dev build) is left alone.
fn from_self(work: &Path) -> Result<String, String> {
    let own = own_version();
    let read = |f: &str| fs::read_to_string(home().join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
    let me = env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    if read("version.txt") != own || read("plugins.txt") == own || me != self_exe().canonicalize().ok() {
        return Ok(String::new());
    }
    let (mut done, mut errs) = (vec![], vec![]);
    // The disk map was renamed (wiztree -> winrust-disk). The loop below replaces only files that are installed, and the new name
    // is not yet, so a copy under the old name would never be updated again and would be a dead end. It moves over here first:
    // the new exe is written, the shortcut points at it, then the old files go (retried on the next run when the old window is
    // still open: plugins.txt is not written while there are errors).
    if let Some((_, bytes)) = PAYLOAD.iter().find(|(n, _)| *n == winrust_common::disk::EXE) {
        let pf = program_files();
        match wz_adopt(&pf, bytes) {
            Ok(false) => {}
            Ok(true) => {
                let lnk = start_lnk("WinRust Disk");
                if lnk.is_file()
                    && let Err(e) = shortcut(&lnk, &winrust_common::disk::new_exe(&pf), "")
                {
                    log(&format!("autoupdate: the Start menu shortcut 'WinRust Disk' was not pointed at the new exe: {e}"));
                }
                winrust_common::disk::carry_place_here(); // nothing to carry as SYSTEM: the program does the same at its next start
                match wz_retire_old(&pf, 1) {
                    Ok(()) => done.push("wiztree.exe -> winrust-disk.exe"),
                    Err(e) => errs.push(e),
                }
            }
            Err(e) => errs.push(e),
        }
    }
    for (name, bytes) in PAYLOAD.iter() {
        let sha = sha256_hex(bytes);
        let (stale, unreadable) = stale_targets(name, &sha);
        errs.extend(unreadable);
        let tmp = work.join(name);
        if let Some(t) = missing_part(name) {
            match fs::write(&tmp, bytes).map_err(|e| format!("{name}: {e}")).and_then(|_| put(&tmp, &t)) {
                Ok(()) => done.push(*name),
                Err(e) => errs.push(e),
            }
            continue;
        }
        if stale.is_empty() {
            continue;
        }
        match fs::write(&tmp, bytes).map_err(|e| format!("{name}: {e}")).and_then(|_| swap_all(&tmp, &stale)) {
            Ok(()) => done.push(*name),
            Err(e) => errs.push(e),
        }
    }
    // swapping debloat.exe does not touch the task it made; a failure is tried again with the rest on the next run
    errs.extend(debloat_repair().err());
    // v0.8.9 to v0.8.12 wrote a task definition Windows refused: such an install has none. Here, not in `update`: from those
    // versions the new code runs only as `autoupdate apply`
    errs.extend(register_missing(autoupdate_enabled(), crate::task::exists(TASK), enable).err());
    let msg = if done.is_empty() { String::new() } else { tf!("{own}: обновлено {}", "{own}: updated {}", ja: "{own}: {} を更新しました", pt: "{own}: atualizado {}", zh: "{own}：已更新 {}", done.join(", ")) };
    if errs.is_empty() {
        let _ = fs::write(home().join("plugins.txt"), own); // failed files are retried on the next run
        Ok(msg)
    } else { Err(format!("{msg}; {}", errs.join("; "))) }
}

/// A newer signed release than this one, found by the installer window (None until found, or when up to date).
pub(crate) static NEWER: Mutex<Option<String>> = Mutex::new(None);

/// This build's version (`v0.8.0`), not the installed one: see [`own_version`]. The updater itself still goes by version.txt
/// (`check`), so an old copy offered the newer release that is already installed reports it up to date.
pub(crate) fn current() -> &'static str {
    own_version()
}

/// The release the installed copy was last updated to (`version.txt` of the install folder), if it has one: the update choice shows
/// it as the "from" of each module.
pub(crate) fn installed() -> Option<String> {
    fs::read_to_string(home().join("version.txt")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Asks GitHub for the latest signed manifest (only to compare versions, nothing is installed); remembers a newer one in `NEWER`.
pub(crate) fn look_for_update() -> Option<String> {
    let r = probe(current()).ok().flatten();
    *NEWER.lock().unwrap() = r.clone();
    r
}

/// The latest release when it is newer than `have`. A repository with no release yet has none.
fn probe(have: &str) -> Result<Option<String>, String> {
    // a new folder with a name of its own: a folder (or link) waiting there is not written into
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let work = env::temp_dir().join(format!("winrust-vercheck-{}-{nonce}", std::process::id()));
    fs::create_dir(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let r = (|| {
        let (mt, ms) = (work.join("manifest.txt"), work.join("manifest.sig"));
        for (file, dst) in [("manifest.txt", &mt), ("manifest.sig", &ms)] {
            match fetch(&format!("{BASE}/latest/download/{file}"), dst) {
                Err(e) if is_not_found(&e) => return Ok(None),
                r => r?,
            }
        }
        let m = verify(&fs::read(&mt).map_err(|e| e.to_string())?, &fs::read_to_string(&ms).map_err(|e| e.to_string())?, KEY)?;
        Ok((ver(&m.version) > ver(have)).then_some(m.version))
    })();
    let _ = fs::remove_dir_all(&work);
    r
}

fn check(work: &Path, approved: Option<&str>) -> Result<String, String> {
    let (mt, ms) = (work.join("manifest.txt"), work.join("manifest.sig"));
    // a repository that has published no release yet (the fork before its first one) answers 404: nothing to do, not a failure
    for (url, dst) in [(format!("{BASE}/latest/download/manifest.txt"), &mt), (format!("{BASE}/latest/download/manifest.sig"), &ms)] {
        if let Err(e) = fetch(&url, dst) {
            return if is_not_found(&e) { Ok("no release published yet".into()) } else { Err(e) };
        }
    }
    let text = fs::read(&mt).map_err(|e| e.to_string())?;
    let sig = fs::read_to_string(&ms).map_err(|e| e.to_string())?;
    let m = verify(&text, &sig, KEY)?;
    if approved.is_some_and(|v| v != m.version) {
        return Err(t!("Версия изменилась, проверьте ещё раз", "The release changed, check again", ja: "リリースが変わりました。もう一度確認してください", pt: "A versão mudou; verifique novamente", zh: "版本已变化，请重新检查").into());
    }
    // Only a newer release replaces anything: an older signed manifest is a rollback attack, an equal one would
    // overwrite a local build of the same version.
    let new_v = ver(&m.version).ok_or("manifest version is not like v1.2.3")?;
    let vfile = home().join("version.txt");
    let recorded = fs::read_to_string(&vfile).ok().and_then(|s| ver(s.trim()));
    // The running build counts too: before the first update there is no version.txt, and an older signed release must not
    // replace a newer fresh install.
    if let Some(floor) = recorded.clone().max(ver(own_version()))
        && new_v < floor
    {
        return Err(tf!("{}: релиз старше установленного, отказ", "{}: older than the installed release, refused", ja: "{}: インストール済みのリリースより古いため拒否しました", pt: "{}: mais antiga que a versão instalada, recusada", zh: "{}：比已安装的版本旧，已拒绝", m.version));
    }
    if recorded.as_ref() == Some(&new_v) {
        return Ok(tf!("{}: всё актуально", "{}: up to date", ja: "{}: 最新です", pt: "{}: atualizado", zh: "{}：已是最新", m.version));
    }
    let (mut done, mut errs) = (vec![], vec![]);
    for (sha, name) in &m.files {
        let (stale, unreadable) = stale_targets(name, sha);
        errs.extend(unreadable);
        if stale.is_empty() {
            continue; // not installed, or already this version
        }
        let tmp = work.join(name);
        // GitHub turns spaces in asset names into dots
        let got = fetch(&format!("{BASE}/download/{}/{}", m.version, name.replace(' ', ".")), &tmp).and_then(|_| {
            let b = fs::read(&tmp).map_err(|e| e.to_string())?;
            if sha256_hex(&b) == *sha { Ok(()) } else { Err(tf!("{name}: хеш не совпадает с манифестом", "{name}: hash does not match the manifest", ja: "{name}: ハッシュがマニフェストと一致しません", pt: "{name}: o hash não corresponde ao manifesto", zh: "{name}：哈希与清单不匹配")) }
        });
        match got.and_then(|_| swap_all(&tmp, &stale)) {
            Ok(()) => done.push(name.as_str()),
            Err(e) => errs.push(e),
        }
    }
    let msg = if done.is_empty() { tf!("{}: всё актуально", "{}: up to date", ja: "{}: 最新です", pt: "{}: atualizado", zh: "{}：已是最新", m.version) } else { tf!("{}: обновлено {}", "{}: updated {}", ja: "{}: {} を更新しました", pt: "{}: atualizado {}", zh: "{}：已更新 {}", m.version, done.join(", ")) };
    if errs.is_empty() {
        // failed files are retried: the version is recorded only when all went through
        fs::write(&vfile, &m.version).map_err(|e| format!("{msg}; version.txt: {e}"))?;
        Ok(msg)
    } else { Err(format!("{msg}; {}", errs.join("; "))) }
}

/// After install / uninstall: the task and the installer copy exist exactly while at least one plugin is installed.
pub(crate) fn updater_sync() {
    standin_repair(); // a Debugger of ours whose exe is gone would leave Windows without that program
    if PLUGINS.iter().any(|p| (p.installed)()) {
        soft(t!("автообновление не включено", "automatic updates were not enabled", ja: "自動更新は有効になりませんでした", pt: "as atualizações automáticas não foram ativadas", zh: "未启用自动更新"), enable());
    } else {
        let _ = crate::task::delete(TASK);
        let _ = run("reg", &["delete", ARP, "/f"]);
        let _ = fs::remove_dir_all(home()); // fails harmlessly if this very copy is running
    }
}

/// Whether automatic updates are on: `HKLM\...\Uninstall\WinRust\AutoUpdate` (DWORD), the only place the choice is kept. Missing = on, so a
/// machine that never chose keeps updating. The task's own Enabled state follows this flag, never the other way round (#353).
pub(crate) fn autoupdate_enabled() -> bool {
    out("reg", &["query", ARP, "/v", "AutoUpdate"]).map_or(true, |s| flag_is_on(&s))
}

/// The `reg query` output of the AutoUpdate value: off only when it says 0.
fn flag_is_on(reg_query: &str) -> bool {
    i18n::reg::value(reg_query).is_none_or(|(_, d)| d != "0x0" && d != "0")
}

/// The `AutoUpdate` value, see [`autoupdate_enabled`].
fn write_flag(on: bool) -> Result<(), String> {
    run("reg", &["add", ARP, "/v", "AutoUpdate", "/t", "REG_DWORD", "/d", if on { "1" } else { "0" }, "/f"])
}

/// `autoupdate on|off`: keeps the choice in the flag and sets the scheduled task to match.
pub(crate) fn set_autoupdate(on: bool) -> Result<String, String> {
    write_flag(on)?;
    if on {
        enable()?; // registers the task again (and finds the flag on)
    } else {
        let _ = crate::task::set_enabled(TASK, false); // no task (nothing installed) is not an error: the flag is what counts
    }
    let msg = if on { t!("автообновление включено", "automatic updates enabled", ja: "自動更新を有効にしました", pt: "atualizações automáticas ativadas", zh: "已启用自动更新") } else { t!("автообновление отключено", "automatic updates disabled", ja: "自動更新を無効にしました", pt: "atualizações automáticas desativadas", zh: "已禁用自动更新") };
    log(&format!("autoupdate: {msg}"));
    Ok(msg.into())
}

/// Automatic updates are on and there is no task to run them: one is registered.
fn register_missing(on: bool, exists: bool, register: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    if on && !exists { register() } else { Ok(()) }
}

/// The task could not be set up and none is there: the switch, all that Settings and the bar read, must not say "on".
fn enabled_or_off(r: Result<(), String>, exists: impl FnOnce() -> bool, switch_off: impl FnOnce()) -> Result<(), String> {
    if r.is_err() && !exists() {
        switch_off();
    }
    r
}

fn enable() -> Result<(), String> {
    enabled_or_off(try_enable(), || crate::task::exists(TASK), || soft(t!("переключатель автообновления остался включённым", "the automatic update switch stayed on", ja: "自動更新のスイッチはオンのままです", pt: "a chave de atualização automática continuou ligada", zh: "自动更新开关仍为开启"), write_flag(false)))
}

fn try_enable() -> Result<(), String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    let same = me.canonicalize().ok().zip(self_exe().canonicalize().ok()).is_some_and(|(a, b)| a == b);
    if !same {
        place_updater(&me, &home(), current())?;
    }
    let version = shown_version(installed().as_deref(), current());
    let exe = self_exe().display().to_string();
    let uninstall = format!("\"{exe}\" rollback --yes");
    let vals = [("DisplayName", "REG_SZ", "WinRust"), ("DisplayVersion", "REG_SZ", &version), ("Publisher", "REG_SZ", "Lemxy"), ("DisplayIcon", "REG_SZ", &exe), ("UninstallString", "REG_SZ", &uninstall), ("NoModify", "REG_DWORD", "1"), ("NoRepair", "REG_DWORD", "1")];
    for (name, kind, data) in vals {
        soft(t!("нет записи в «Установленных приложениях»", "no entry in Installed apps", ja: "インストール済みアプリに登録されませんでした", pt: "sem entrada em Aplicativos instalados", zh: "未添加到“已安装的应用”"), run("reg", &["add", ARP, "/v", name, "/t", kind, "/d", data, "/f"]));
    }
    // switched off by the user: registering it below would make a new, enabled task of it (a re-install, an update of the installer)
    if !autoupdate_enabled() {
        let _ = crate::task::set_enabled(TASK, false);
        return Ok(());
    }
    // SYSTEM: writes Program Files without asking. At boot (after 5 min: the network is up) and daily at a random time.
    crate::task::Task { name: TASK, exe: &self_exe(), args: "autoupdate", user: None, highest: true, when: crate::task::When::BootAndDaily }.register()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swapped_program_is_started_only_after_the_old_one_is_gone_and_until_the_new_one_is_up() {
        let log = std::cell::RefCell::new(String::new());
        let tell = |c: char| log.borrow_mut().push(c);
        let mut looks = 0;
        // the first start is dropped (the old instance still counted as running): asked again
        let r = restart(|| { tell('e'); true }, || tell('s'), || { looks += 1; looks == 2 });
        assert_eq!((r, log.borrow().as_str()), (Ok(()), "ess"));
        log.borrow_mut().clear();
        assert!(restart(|| false, || tell('s'), || true).is_err() && log.borrow().is_empty(), "the old one stays: no start beside it");
        assert!(restart(|| true, || tell('s'), || false).is_err() && log.borrow().len() == 5, "given up after five tries");
    }

    #[test]
    fn a_missing_task_is_registered_while_updates_are_on() {
        let asked = std::cell::Cell::new(0);
        let register = |r: Result<(), &'static str>| {
            let asked = &asked;
            move || {
                asked.set(asked.get() + 1);
                r.map_err(str::to_string)
            }
        };
        assert!(register_missing(true, false, register(Ok(()))).is_ok() && asked.get() == 1);
        assert!(register_missing(false, false, register(Ok(()))).is_ok(), "switched off: none");
        assert!(register_missing(true, true, register(Ok(()))).is_ok() && asked.get() == 1, "there already");
        assert_eq!(register_missing(true, false, register(Err("refused"))), Err("refused".into()));
    }

    #[test]
    fn a_refused_registration_is_told_and_the_switch_does_not_stay_on() {
        let off = std::cell::Cell::new(false);
        assert!(enabled_or_off(Ok(()), || false, || off.set(true)).is_ok() && !off.get());
        // an older task still stands behind the switch
        assert!(enabled_or_off(Err("x".into()), || true, || off.set(true)).is_err() && !off.get());
        assert!(enabled_or_off(Err("x".into()), || false, || off.set(true)).is_err() && off.get());
    }

    #[test]
    fn every_released_file_has_a_place_to_be_updated_in() {
        for (name, _) in PAYLOAD {
            assert!(!targets(name).is_empty(), "{name} is in payload.txt but the updater would never replace an installed copy");
        }
    }

    #[test]
    fn an_older_installer_leaves_the_newer_updater_in_place() {
        let d = env::temp_dir().join(format!("winrust-place-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let (me, dst, marker, plugins) = (d.join("downloaded.exe"), d.join("WinRust.exe"), d.join("version.txt"), d.join("plugins.txt"));
        let read = |p: &Path| fs::read_to_string(p).unwrap_or_default();
        fs::write(&me, "downloaded").unwrap();
        fs::write(&dst, "installed").unwrap();
        fs::write(&marker, "v0.9.0\n").unwrap();
        fs::write(&plugins, "v0.9.0").unwrap();
        place_updater(&me, &d, "v0.8.12").unwrap();
        assert_eq!((read(&dst), read(&marker)), ("installed".into(), "v0.9.0\n".into()));
        assert!(!plugins.exists(), "the newer copy applies its plugins again");
        // newer than what is there: replaced, and the marker follows
        place_updater(&me, &d, "v0.10.0").unwrap();
        assert_eq!((read(&dst), read(&marker)), ("downloaded".into(), "v0.10.0".into()));
        // no updater there at all: any copy is better than none
        fs::remove_file(&dst).unwrap();
        place_updater(&me, &d, "v0.8.12").unwrap();
        assert_eq!(read(&dst), "downloaded");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn installed_apps_shows_the_installed_release() {
        assert_eq!(shown_version(Some("v0.9.0\n"), "v0.8.12"), "0.9.0", "an older installer run over a newer install");
        assert_eq!(shown_version(Some("v0.8.0"), "v0.8.12"), "0.8.12");
        assert_eq!(shown_version(None, "v0.8.12"), "0.8.12");
        assert_eq!(shown_version(Some("junk"), "v0.8.12"), "0.8.12");
    }

    #[test]
    fn a_check_asked_for_installs_only_after_a_yes_to_the_version_shown() {
        let no_apply = |_: &str| -> Result<String, String> { panic!("must not install") };
        assert_eq!(approved_update(Ok(None), "v1.0.0", |_| panic!("nothing to ask"), no_apply).unwrap().split(':').next(), Some("v1.0.0"));
        assert!(approved_update(Err("offline".into()), "v1.0.0", |_| true, no_apply).is_err());
        assert!(approved_update(Ok(Some("v1.0.1".into())), "v1.0.0", |_| false, no_apply).is_ok());
        let mut got = String::new();
        approved_update(Ok(Some("v1.0.1".into())), "v1.0.0", |v| v == "v1.0.1", |v| { got = v.into(); Ok(String::new()) }).unwrap();
        assert_eq!(got, "v1.0.1");
    }

    #[test]
    fn neither_stage_loses_the_other_ones_message() {
        let (ok, err) = (|s: &str| Ok::<_, String>(s.to_string()), |s: &str| Err::<String, _>(s.to_string()));
        assert_eq!(combine_outcomes(ok("a"), ok("b")), ok("a; b"));
        assert_eq!(combine_outcomes(ok("a"), ok("")), ok("a"));
        assert_eq!(combine_outcomes(ok("a"), err("b")), err("a; b"));
        assert_eq!(combine_outcomes(err("a"), ok("b")), err("a; b"), "what the second stage did is not dropped");
        assert_eq!(combine_outcomes(err("a"), err("b")), err("a; b"));
    }

    #[test]
    fn the_auto_update_flag_is_off_only_when_it_says_zero() {
        assert!(!flag_is_on("\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    AutoUpdate    REG_DWORD    0x0\r\n\r\n"));
        assert!(flag_is_on("\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    AutoUpdate    REG_DWORD    0x1\r\n\r\n"));
        assert!(flag_is_on("\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    DisplayName    REG_SZ    WinRust\r\n"), "no value: on");
        assert!(flag_is_on(""), "nothing read: on");
    }

    #[test]
    fn the_video_player_is_updated_where_the_installer_puts_it() {
        assert_eq!(targets("videoview.exe"), [vv_dir().join("videoview.exe")]);
    }

    #[test]
    fn the_wallpaper_player_belongs_beside_settings_and_is_the_only_part_an_update_adds() {
        assert_eq!(targets("rs-wallpaper.exe"), [st_dir().join("rs-wallpaper.exe")]);
        assert!(PAYLOAD.iter().all(|(n, _)| *n == winrust_common::live_wallpaper::PLAYER || missing_part(n).is_none()));
    }
}
