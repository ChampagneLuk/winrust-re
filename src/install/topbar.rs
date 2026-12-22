//! topbar: the bottom bar instead of the taskbar, plus reshell hotkeys and the PowerShell profile block.
use crate::*;

pub(crate) fn bar_dir() -> PathBuf {
    program_files().join("topbar")
}

pub(crate) const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

// topbar.cfg next to topbar.exe (the bar re-reads it every few seconds). Missing file = OneDrive hidden.
pub(crate) fn cfg_path() -> PathBuf {
    bar_dir().join("topbar.cfg")
}

pub(crate) fn od_hidden() -> bool {
    fs::read_to_string(cfg_path()).map_or(true, |c| !c.contains("hide_onedrive=0"))
}

pub(crate) fn set_od_hidden(v: bool) -> Result<(), String> {
    fs::create_dir_all(bar_dir()).and_then(|_| fs::write(cfg_path(), format!("hide_onedrive={}\n", v as u8))).map_err(|e| e.to_string())
}

// PowerShell profile block (profile.ps1 next to this file: zoxide, grep->rg, ll->eza, cat->bat) that lives exactly as long as topbar is installed.
// Written to Windows PowerShell 5.1 and, if installed, pwsh 7 (each has its own $PROFILE).
// The profile is the signed-in user's (session.rs), also when UAC was answered with another administrator.
// PowerShell only says where the profile is and whether scripts may run; the file is edited here, byte for byte. Through
// Get-Content / Set-Content 5.1 read a UTF-8 file without a BOM as ANSI and wrote every non-Latin letter back as garbage.
const PS_BLOCK: &str = include_str!("profile.ps1");
const BEGIN: &str = "# >>> topbar >>>";
const END: &str = "# <<< topbar <<<";

/// What the profile should hold instead of `old`: None = leave it alone, empty = delete it (nothing but our block was in it).
/// Only the block's bytes change, spelled in the file's own encoding (UTF-8 with or without a BOM, ANSI, UTF-16 with a BOM);
/// a file whose encoding cannot be told, or with half a block, is refused.
fn edited_profile(old: Option<&[u8]>, install: bool) -> Result<Option<Vec<u8>>, String> {
    let block = |nl: &str| PS_BLOCK.lines().map(|l| format!("{l}{nl}")).collect::<String>();
    let Some(old) = old else {
        // a new profile gets a BOM: 5.1 would take what the user later writes into one without it for ANSI
        return Ok(install.then(|| [b"\xEF\xBB\xBF".as_slice(), block("\r\n").as_bytes()].concat()));
    };
    let refuse = || t!("кодировка профиля не распознана, файл не изменён", "the profile's encoding is not recognised, the file is left as it is", ja: "プロファイルの文字コードを判別できないため、ファイルは変更していません", pt: "a codificação do perfil não foi reconhecida; o arquivo não foi alterado", zh: "无法识别配置文件的编码，文件保持不变").to_string();
    // the BOM's length, and for UTF-16 whether it is little-endian
    let (bom, le) = match old {
        [0xFF, 0xFE, 0, 0, ..] | [0, 0, 0xFE, 0xFF, ..] => return Err(refuse()),
        [0xFF, 0xFE, ..] => (2, Some(true)),
        [0xFE, 0xFF, ..] => (2, Some(false)),
        _ if old.contains(&0) => return Err(refuse()), // UTF-16 without a BOM, or not text
        [0xEF, 0xBB, 0xBF, ..] => (3, None),
        _ => (0, None),
    };
    let enc = |s: &str| -> Vec<u8> {
        match le {
            None => s.as_bytes().to_vec(),
            Some(le) => s.encode_utf16().flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() }).collect(),
        }
    };
    let width = if le.is_some() { 2 } else { 1 };
    if old.len() % width != 0 {
        return Err(refuse());
    }
    let find = |needle: &[u8], from: usize| (from..old.len()).step_by(width).find(|&i| old[i..].starts_with(needle));
    let (begin, end, lf) = (enc(BEGIN), enc(END), enc("\n"));
    let mut blocks = vec![]; // our blocks, each with its line ending
    let mut at = bom;
    while let Some(a) = find(&begin, at) {
        if a != bom && !old[..a].ends_with(&lf) {
            at = a + width; // quoted inside a line of the user's
            continue;
        }
        // half a block: taking it through to a later end would take the user's lines in between
        let next = find(&begin, a + width);
        let mut b = find(&end, a).filter(|&b| next.is_none_or(|n| b < n)).ok_or_else(|| {
            t!("в профиле начало блока topbar без конца, файл не изменён", "the profile has a topbar block without its end, the file is left as it is", ja: "プロファイルの topbar ブロックに終わりがないため、ファイルは変更していません", pt: "o perfil tem um bloco topbar sem fim; o arquivo não foi alterado", zh: "配置文件中的 topbar 区块没有结束标记，文件保持不变").to_string()
        })? + end.len();
        for c in [enc("\r"), lf.clone()] {
            if old[b..].starts_with(&c) {
                b += c.len();
            }
        }
        blocks.push((a, b));
        at = b;
    }
    if !install && blocks.is_empty() {
        return Ok(None);
    }
    let nl = if find(&enc("\r\n"), bom).is_none() && find(&lf, bom).is_some() { "\n" } else { "\r\n" };
    let (mut new, mut last) = (Vec::new(), 0);
    for (i, &(a, b)) in blocks.iter().enumerate() {
        new.extend_from_slice(&old[last..a]);
        if install && i == 0 {
            new.extend(enc(&block(nl))); // where it was
        }
        last = b;
    }
    new.extend_from_slice(&old[last..]);
    if install && blocks.is_empty() {
        if new.len() > bom && !new.ends_with(&lf) {
            new.extend(enc(nl));
        }
        new.extend(enc(&block(nl)));
    }
    let blank: [Vec<u8>; 4] = [" ", "\t", "\r", "\n"].map(enc);
    if !install && new[bom..].chunks(width).all(|c| blank.iter().any(|w| w == c)) {
        return Ok(Some(vec![]));
    }
    Ok((new != old).then_some(new))
}

/// The whole new content or the old one: written next to the file and moved over it. Through a link: the file it points to.
fn replace_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = target.clone().into_os_string();
    tmp.push(".winrust-new");
    let _ = fs::remove_file(&tmp);
    // create_new: this process is elevated and the folder is the user's, so nothing already waiting there is written through
    let r = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, &target));
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Puts our block into the profile at `path`, or takes it out.
fn edit_profile(path: &Path, install: bool) -> Result<(), String> {
    let at = |e: String| format!("{}: {e}", path.display());
    let old = match fs::read(path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(at(e.to_string())),
    };
    match edited_profile(old.as_deref(), install).map_err(at)? {
        None => Ok(()),
        Some(new) if new.is_empty() => fs::remove_file(path).map_err(|e| at(e.to_string())),
        Some(new) => replace_file(path, &new).map_err(|e| at(e.to_string())),
    }
}

/// The shell's answer: the profile's path, and on the next line the execution policy in force (empty = the default).
fn parse_profile_answer(answer: &str) -> Result<(PathBuf, bool), String> {
    let mut lines = answer.trim_start_matches('\u{feff}').lines().map(str::trim);
    let (path, policy) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    if !Path::new(path).is_absolute() || path.contains('\u{fffd}') {
        return Err(format!("$PROFILE: {path:?}"));
    }
    Ok((path.into(), ["RemoteSigned", "Unrestricted", "Bypass"].contains(&policy)))
}

/// Where the shell's profile is and whether it may run one (Process scope is ours, not the user's: skipped).
fn profile_of(shell: &Path) -> Result<(PathBuf, bool), String> {
    let script = format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {} $e=Get-ExecutionPolicy -List | Where-Object {{$_.Scope -ne 'Process' -and $_.ExecutionPolicy -ne 'Undefined'}} | Select-Object -First 1; $p; [string]$e.ExecutionPolicy", profile_path());
    parse_profile_answer(&ps(shell, &script)?)
}

/// Every shell's profile. Where scripts are not allowed (the Windows default is Restricted) a profile only prints an error in
/// every new window, so there the block is not written and an earlier one is taken out (after upstream v0.8.7).
/// Only Windows PowerShell (always present) can fail the call: a missing pwsh is not an error.
fn profiles(install: bool) -> Result<(), String> {
    let windows = profile_of(&winrust_common::system::powershell_exe());
    match winrust_common::system::pwsh_exe() {
        Some(exe) => {
            if let Ok((p, scripts)) = profile_of(&exe) {
                soft("pwsh", edit_profile(&p, install && scripts));
            }
        }
        // a Store or per-user pwsh is not started elevated; a block an earlier version wrote there is still taken out
        None if !install => {
            if let Some(p) = windows.as_ref().ok().and_then(|(p, _)| pwsh_profile(p)) {
                soft("pwsh", edit_profile(&p, false));
            }
        }
        None => {}
    }
    windows.and_then(|(p, scripts)| edit_profile(&p, install && scripts))
}

/// pwsh's profile from Windows PowerShell's: the same file in `PowerShell` beside `WindowsPowerShell`.
fn pwsh_profile(windows: &Path) -> Option<PathBuf> {
    Some(windows.parent()?.parent()?.join("PowerShell").join(windows.file_name()?))
}

pub(crate) fn profile_install() -> Result<(), String> {
    profiles(true)
}

pub(crate) fn profile_uninstall() -> Result<(), String> {
    profiles(false)
}
/// Waits up to 10 s until no process runs `exe`: `taskkill` returns before the process is gone.
fn gone(exe: &Path) -> bool {
    (0..100).any(|_| {
        let gone = winrust_common::proc::running(exe).is_empty();
        if !gone {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        gone
    })
}

pub(crate) fn bar_install() -> Result<(), String> {
    with_payload(&["topbar.exe", "rs-du.exe", "reshell.exe"], |d| {
        let dst = bar_dir().join("topbar.exe");
        let _ = run("taskkill", &["/f", "/im", "topbar.exe"]);
        fs::create_dir_all(bar_dir()).map_err(|e| e.to_string())?;
        put(&d.join("topbar.exe"), &dst)?;
        fs::create_dir_all(tm_dir()).map_err(|e| e.to_string())?;
        put(&d.join("rs-du.exe"), &tm_dir().join("rs-du.exe"))?; // topbar menu "Чистильщик диска"
        let rsh = bar_dir().join("reshell.exe"); // Win+1/2/3 desktop hotkeys, no args = hotkeys
        let _ = run("taskkill", &["/f", "/im", "reshell.exe"]);
        put(&d.join("reshell.exe"), &rsh)?;
        if logon_task("reshell", &rsh) {
            let _ = run("reg", &["delete", RUN_KEY, "/v", "reshell", "/f"]);
        } else {
            run("reg", &["add", RUN_KEY, "/v", "reshell", "/t", "REG_SZ", "/d", &format!("\"{}\"", rsh.display()), "/f"])?; // fallback
        }
        let _ = winrust_common::launch::program(&rsh.to_string_lossy());
        run(dst.to_str().unwrap(), &["--restore"])?; // clean state in case a killed instance left the taskbar hidden
        // The bar runs elevated (a task with the highest run level starts it at logon without a UAC prompt): that lets it close
        // elevated windows and click elevated apps' tray icons. It starts everything else through explorer, i.e. unelevated.
        // Fallback when the task cannot be made: the plain Run key and a normal-rights bar.
        let started = || {
            // as after an update: the task is run once the old bar is gone (the Task Scheduler drops a start while it still
            // counts an instance as running), and again until a bar is there
            crate::update::restart(
                || gone(&dst),
                || _ = crate::task::run("topbar"),
                || {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    !winrust_common::proc::running(&dst).is_empty()
                },
            )
        };
        if user_task("topbar", &dst, "", true, crate::task::When::Logon).is_ok() && started().is_ok() {
            let _ = run("reg", &["delete", RUN_KEY, "/v", "topbar", "/f"]);
        } else {
            WARN.lock().unwrap().push(t!("задача topbar не создана: запуск через Run, без прав администратора", "topbar task was not created: it starts via Run, without administrator rights", ja: "topbar タスクを作成できませんでした: 管理者権限なしで Run 経由で起動します", pt: "a tarefa topbar não foi criada: ela inicia pelo Run, sem direitos de administrador", zh: "topbar 计划任务未创建：它将通过 Run 启动，没有管理员权限").into());
            run("reg", &["add", RUN_KEY, "/v", "topbar", "/t", "REG_SZ", "/d", &format!("\"{}\"", dst.display()), "/f"])?;
            let _ = winrust_common::launch::program(&dst.to_string_lossy()); // normal user token, like rs-launcher
        }
        soft(t!("профиль PowerShell не записан", "PowerShell profile was not written", ja: "PowerShell プロファイルを書き込めませんでした", pt: "o perfil do PowerShell não foi gravado", zh: "PowerShell 配置文件未写入"), profile_install()); // a shell nicety, must not fail the bar install
        Ok(())
    })
}

/// What the installed bar is asked when it is removed (uninstall, "Remove all", rollback): the taskbar back and every hidden window
/// of its desktops shown.
const UNINSTALL_RESTORE: [&str; 2] = ["--restore", "--show-hidden"];

pub(crate) fn bar_uninstall() -> Result<(), String> {
    let _ = run("reg", &["delete", RUN_KEY, "/v", "topbar", "/f"]);
    let _ = crate::task::delete("topbar");
    let _ = run("reg", &["delete", RUN_KEY, "/v", "reshell", "/f"]);
    let _ = crate::task::delete("reshell");
    let _ = run("taskkill", &["/f", "/im", "reshell.exe"]);
    let _ = run("taskkill", &["/f", "/im", "topbar.exe"]);
    soft(t!("профиль PowerShell не изменён", "PowerShell profile was not changed", ja: "PowerShell プロファイルは変更されませんでした", pt: "o perfil do PowerShell não foi alterado", zh: "PowerShell 配置文件未更改"), profile_uninstall());
    let bar = bar_dir().join("topbar.exe");
    // a killed bar cannot restore the taskbar itself; the bar goes for good, so the windows it hid for its own desktops are shown
    // too (the update above runs a plain --restore: the new bar takes them back onto their desktops)
    let r = if bar.is_file() { run(bar.to_str().unwrap(), &UNINSTALL_RESTORE) } else { Ok(()) };
    let r = r.and_then(|()| winrust_common::proc::repair_shell_explorer().map_err(|e| e.to_string()));
    // topbar.exe is the only thing that can show the taskbar again, and its presence is what marks the plugin installed: a failed
    // restore keeps it, so the uninstall can be repeated instead of leaving the taskbar hidden with nothing to undo it
    if r.is_ok() {
        let _ = fs::remove_dir_all(bar_dir());
    }
    cleaner_release(tm_dir().join("rtaskmgr-win32.exe").is_file());
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str, le: bool) -> Vec<u8> {
        let units = s.encode_utf16().flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() });
        [if le { [0xFF, 0xFE] } else { [0xFE, 0xFF] }].concat().into_iter().chain(units).collect()
    }

    /// Install then uninstall on a real file: the user's bytes come back exactly, and our block is in between.
    #[test]
    fn a_profile_in_any_encoding_keeps_its_bytes() {
        let d = env::temp_dir().join(format!("winrust-profile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let p = d.join("Microsoft.PowerShell_profile.ps1");
        let text = "$x = 'привет'\r\n";
        let cases: [(&str, Vec<u8>); 7] = [
            ("UTF-8 without a BOM", text.into()),
            ("UTF-8 with a BOM", [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat()),
            ("ANSI 1251", b"$x = '\xEF\xF0\xE8\xE2\xE5\xF2'\r\n".to_vec()),
            ("LF only", b"$x = 1\n".to_vec()),
            ("UTF-16 LE", utf16(text, true)),
            ("UTF-16 BE", utf16(text, false)),
            ("bytes that are no text in UTF-8", b"# \xFF\x80\r\n".to_vec()),
        ];
        for (name, user) in cases {
            fs::write(&p, &user).unwrap();
            edit_profile(&p, false).unwrap();
            assert_eq!(fs::read(&p).unwrap(), user, "{name}: no block of ours, not touched");
            edit_profile(&p, true).unwrap();
            let with = fs::read(&p).unwrap();
            assert!(with.starts_with(&user) && with.len() > user.len(), "{name}: the user's bytes, then ours");
            edit_profile(&p, true).unwrap();
            assert_eq!(fs::read(&p).unwrap(), with, "{name}: once");
            edit_profile(&p, false).unwrap();
            assert_eq!(fs::read(&p).unwrap(), user, "{name}");
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file stays");
        // a profile that was only ours goes; a new one has a BOM
        fs::remove_file(&p).unwrap();
        edit_profile(&p, false).unwrap();
        assert!(!p.exists());
        edit_profile(&d.join("new").join("p.ps1"), true).unwrap();
        assert!(fs::read(d.join("new").join("p.ps1")).unwrap().starts_with(b"\xEF\xBB\xBF# >>> topbar >>>\r\n"));
        edit_profile(&d.join("new").join("p.ps1"), false).unwrap();
        assert!(!d.join("new").join("p.ps1").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// The installer is elevated (and may run from Downloads): PowerShell is never found by name.
    #[test]
    fn powershell_is_started_through_the_shared_helper_only() {
        for (file, text) in [("mod.rs", include_str!("mod.rs")), ("topbar.rs", include_str!("topbar.rs"))] {
            for bare in [concat!("run(\"", "powershell\""), concat!("out(\"", "powershell\""), concat!("[\"", "powershell\""), concat!("new(\"", "powershell\"")] {
                assert!(!text.contains(bare), "{file}: {bare}");
            }
        }
        assert_eq!(pwsh_profile(Path::new(r"D:\Docs\WindowsPowerShell\p.ps1")).unwrap(), Path::new(r"D:\Docs\PowerShell\p.ps1"));
    }

    #[test]
    fn an_old_block_is_replaced_where_it_is() {
        let old = "a\r\n# >>> topbar >>>\r\nold line\r\n# <<< topbar <<<\r\nb\r\n";
        let new = edited_profile(Some(old.as_bytes()), true).unwrap().unwrap();
        let new = String::from_utf8(new).unwrap();
        assert!(new.starts_with("a\r\n# >>> topbar >>>\r\n# managed by") && new.ends_with("# <<< topbar <<<\r\nb\r\n") && !new.contains("old line"), "{new}");
        assert_eq!(edited_profile(Some(old.as_bytes()), false).unwrap().unwrap(), b"a\r\nb\r\n");
    }

    #[test]
    fn what_cannot_be_told_is_refused() {
        for bad in [
            b"$\0x\0".to_vec(),                                    // UTF-16 without a BOM
            b"\xFF\xFE\0\0$\0\0\0".to_vec(),                       // UTF-32
            b"# >>> topbar >>>\r\nmine\r\n".to_vec(),              // a block with no end
            b"# >>> topbar >>>\r\nmine\r\n# >>> topbar >>>\r\n# <<< topbar <<<\r\n".to_vec(), // half a block before a whole one
        ] {
            for install in [true, false] {
                assert!(edited_profile(Some(&bad), install).is_err(), "{bad:?}");
            }
        }
        // the marker quoted in the middle of a line is the user's text
        assert_eq!(edited_profile(Some(b"echo '# >>> topbar >>>'\r\n"), false).unwrap(), None);
    }

    #[test]
    fn the_shells_answer_is_a_path_and_a_policy() {
        assert_eq!(parse_profile_answer("\u{feff}C:\\Users\\a\\p.ps1\r\nRemoteSigned\r\n").unwrap(), (PathBuf::from(r"C:\Users\a\p.ps1"), true));
        assert!(!parse_profile_answer("C:\\p.ps1\r\n\r\n").unwrap().1, "no policy set = Restricted");
        assert!(!parse_profile_answer("C:\\p.ps1\r\nAllSigned").unwrap().1);
        assert!(parse_profile_answer("").is_err() && parse_profile_answer("RemoteSigned\r\n").is_err());
    }
}
