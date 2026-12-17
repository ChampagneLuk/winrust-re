//! The Windows tools that open in place of Windows' own: rs-notepad, rs-calc, rs-regedit, rs-events, rs-devices and rs-diskmgmt, each in
//! a Program Files folder of its own name with a Start menu shortcut, and rs-mmc, mmc.exe's stand-in, which the three consoles share
//! (devmgmt.msc, diskmgmt.msc and eventvwr.msc reach Windows only through mmc.exe). The stand-in of a program is the IFEO `Debugger`
//! value, as for the task manager (taskmgr.rs), written through the plugin's journal (journal.rs): the value that was there before,
//! another program's or none, comes back on uninstall, and no other value of the IFEO key is touched.
//!
//! rs-mmc is not an IFEO Debugger of mmc.exe: Windows refuses to start an auto-elevated console (eventvwr.msc, compmgmt.msc, ..) whose
//! mmc.exe has one, so none of them would open. It is the `open` command of the `.msc` file type instead (`MSCFile`, `"rs-mmc.exe" "%1" %*`);
//! the command that was there is saved under `HKLM\SOFTWARE\plugin-launcher\rs-mmc`, with its type, and written back on uninstall.
//! An earlier install's Debugger of ours on mmc.exe is taken back when rs-mmc is installed again.
//!
//! A mistake here leaves Windows without Notepad, regedit or mmc, so the order is fixed and tested: on install the exe is put in place
//! and started once with `--version` before the Debugger (or the `.msc` command) points at it; on uninstall that goes first and the exe
//! after it; and `repair` (run after every install and uninstall, and by the daily update) takes back a Debugger or command of ours
//! whose exe is gone.
use crate::*;

const IFEO: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";

/// One program that stands in for Windows' own.
pub(crate) struct Tool {
    /// Its name in `PLUGINS`, its folder under Program Files and the name of its journal.
    pub plugin: &'static str,
    pub exe: &'static str,
    /// The Start menu shortcut.
    pub lnk: Option<&'static str>,
    /// The Windows programs it is started in place of (the IFEO keys it writes `Debugger` in).
    pub images: &'static [&'static str],
    /// It is reached through mmc.exe too (a console): rs-mmc comes with it.
    pub mmc: bool,
}

pub(crate) const TOOLS: [Tool; 6] = [
    Tool { plugin: "rs-notepad", exe: "rs-notepad.exe", lnk: Some("WinRust Notepad"), images: &["notepad.exe"], mmc: false },
    Tool { plugin: "rs-calc", exe: "rs-calc.exe", lnk: Some("WinRust Calculator"), images: &["calc.exe"], mmc: false },
    Tool { plugin: "rs-regedit", exe: "rs-regedit.exe", lnk: Some("WinRust Registry Editor"), images: &["regedit.exe"], mmc: false },
    Tool { plugin: "rs-events", exe: "rs-events.exe", lnk: Some("WinRust Event Viewer"), images: &["eventvwr.exe"], mmc: true },
    Tool { plugin: "rs-devices", exe: "rs-devices.exe", lnk: Some("WinRust Device Manager"), images: &[], mmc: true },
    Tool { plugin: "rs-diskmgmt", exe: "rs-diskmgmt.exe", lnk: Some("WinRust Disk Management"), images: &[], mmc: true },
];

/// mmc.exe's stand-in: installed with the first of the consoles' programs, removed with the last. It hooks the `.msc` file type
/// (`hook_msc`), no IFEO key.
pub(crate) const MMC: Tool = Tool { plugin: "rs-mmc", exe: "rs-mmc.exe", lnk: None, images: &[], mmc: false };

/// What earlier installs made of rs-mmc: the IFEO Debugger of mmc.exe, taken back wherever it is found.
const OLD_MMC: Tool = Tool { plugin: "rs-mmc", exe: "rs-mmc.exe", lnk: None, images: &["mmc.exe"], mmc: false };

const MSC_OPEN: &str = r"HKLM\SOFTWARE\Classes\MSCFile\shell\open\command";
/// The `.msc` command Windows ships with; written back when none was saved.
const MSC_WINDOWS: (&str, &str) = ("REG_EXPAND_SZ", r#"%SystemRoot%\system32\mmc.exe "%1" %*"#);
/// Where the command that was there before ours is kept (as taskmgr.rs keeps its Debugger): `Open` is the data, `Type` its registry type.
const MSC_STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rs-mmc";

/// What the steps ask of the machine: the real one below, a fake in the tests.
pub(crate) trait Sys {
    fn program_files(&self) -> PathBuf;
    fn is_file(&self, p: &Path) -> bool;
    /// The `Debugger` value of `image`'s IFEO key.
    fn debugger(&self, image: &str) -> Option<String>;
    /// Writes `value` as `image`'s Debugger, the value before it journaled first in `plugin`'s journal.
    fn set_debugger(&mut self, plugin: &str, image: &str, value: &str) -> Result<(), String>;
    /// Puts back what `plugin`'s journal holds, newest first, and drops the journal.
    fn restore(&mut self, plugin: &str) -> Result<(), String>;
    /// Deletes `image`'s Debugger value (only that value).
    fn delete_debugger(&mut self, image: &str) -> Result<(), String>;
    /// The default value of the `.msc` open command as (REG_SZ or REG_EXPAND_SZ, data).
    fn msc_open(&self) -> Option<(String, String)>;
    /// The command saved before ours, as (type, data).
    fn msc_saved(&self) -> Option<(String, String)>;
    fn msc_save(&mut self, ty: &str, data: &str) -> Result<(), String>;
    /// Writes the `.msc` open command (its default value only).
    fn msc_write(&mut self, ty: &str, data: &str) -> Result<(), String>;
    /// Drops the saved command.
    fn msc_forget(&mut self);
    /// Drops `plugin`'s journal without putting anything back.
    fn forget(&mut self, plugin: &str);
    /// The exe out of the payload into its folder, and the shortcut.
    fn put(&mut self, t: &Tool) -> Result<(), String>;
    /// Starts `exe --version` and waits for it to end well.
    fn smoke(&mut self, exe: &Path) -> Result<(), String>;
    /// The shortcut and the folder go.
    fn remove(&mut self, t: &Tool) -> Result<(), String>;
}

pub(crate) fn exe_of(pf: &Path, t: &Tool) -> PathBuf {
    pf.join(t.plugin).join(t.exe)
}

/// A Debugger value that starts `t`'s exe (ours, wherever Program Files was): another program's is never touched.
fn ours(value: Option<String>, t: &Tool) -> bool {
    value.is_some_and(|v| v.trim().trim_matches('"').to_lowercase().ends_with(&format!(r"\{}", t.exe)))
}

/// An open command that starts our rs-mmc (its first word is the exe, wherever Program Files was): another program's is never touched.
fn msc_ours(data: &str) -> bool {
    let d = data.trim_start();
    let exe = match d.strip_prefix('"') {
        Some(r) => r.split('"').next().unwrap_or(""),
        None => d.split([' ', '\t']).next().unwrap_or(""),
    };
    exe.to_lowercase().ends_with(r"\rs-mmc.exe")
}

pub(crate) fn tool(plugin: &str) -> &'static Tool {
    TOOLS.iter().find(|t| t.plugin == plugin).expect("a tool of TOOLS")
}

/// Install (also an update): the exe in place, a smoke start, then the Debugger; then rs-mmc the same way when `t` is a console's.
pub(crate) fn install_steps(s: &mut impl Sys, t: &Tool) -> Result<(), String> {
    let exe = exe_of(&s.program_files(), t);
    s.put(t)?;
    s.smoke(&exe)?;
    let value = format!("\"{}\"", exe.display());
    for img in t.images {
        // already ours (an update): written again, the journal would keep our own value as "the one before"
        if !ours(s.debugger(img), t) {
            s.set_debugger(t.plugin, img, &value)?;
        }
    }
    if t.mmc {
        install_steps(s, &MMC)?;
        leave_old_mmc(s)?; // before the command: rs-mmc starts mmc.exe, which an old Debugger would send back to rs-mmc
        hook_msc(s, &exe_of(&s.program_files(), &MMC))?;
    }
    Ok(())
}

/// An IFEO Debugger of ours on mmc.exe (an earlier install) goes, the value before it comes back; another program's stays.
fn leave_old_mmc(s: &mut impl Sys) -> Result<(), String> {
    if ours(s.debugger("mmc.exe"), &OLD_MMC) { take_back(s, &OLD_MMC) } else { Ok(()) }
}

/// The `.msc` open command is rs-mmc's, its type kept; the one before is saved first, once (an update does not save our own).
fn hook_msc(s: &mut impl Sys, exe: &Path) -> Result<(), String> {
    let now = s.msc_open();
    if let Some((ty, data)) = &now
        && !msc_ours(data)
        && s.msc_saved().is_none()
    {
        s.msc_save(ty, data)?;
    }
    s.msc_write(now.as_ref().map_or(MSC_WINDOWS.0, |n| &n.0), &format!("\"{}\" \"%1\" %*", exe.display()))
}

/// The command saved before ours is back (Windows' own when none was saved); a command another program wrote since stays theirs.
fn unhook_msc(s: &mut impl Sys) -> Result<(), String> {
    if s.msc_open().is_some_and(|(_, d)| msc_ours(&d)) {
        let (ty, data) = s.msc_saved().unwrap_or((MSC_WINDOWS.0.into(), MSC_WINDOWS.1.into()));
        s.msc_write(&ty, &data)?;
    }
    s.msc_forget();
    Ok(())
}

/// What was there before comes back in place of our Debugger values; a journal that knew nothing (or failed to say it) leaves none of
/// ours behind either.
fn take_back(s: &mut impl Sys, t: &Tool) -> Result<(), String> {
    if t.images.iter().any(|i| ours(s.debugger(i), t)) {
        s.restore(t.plugin)?;
        for img in t.images {
            if ours(s.debugger(img), t) {
                s.delete_debugger(img)?;
            }
        }
    } else {
        s.forget(t.plugin); // another program took the value over since: it stays theirs
    }
    Ok(())
}

/// Uninstall: the Debugger first (a Debugger pointing at a missing exe would leave Windows without the program), the files after
/// it; rs-mmc goes with the last console's program. On a failure the exe stays, so uninstalling again retries.
pub(crate) fn uninstall_steps(s: &mut impl Sys, t: &Tool) -> Result<(), String> {
    take_back(s, t)?;
    s.remove(t)?;
    let pf = s.program_files();
    if t.mmc && !TOOLS.iter().any(|o| o.mmc && o.plugin != t.plugin && s.is_file(&exe_of(&pf, o))) {
        unhook_msc(s)?;
        leave_old_mmc(s)?;
        s.remove(&MMC)?;
    }
    Ok(())
}

/// A Debugger of ours whose exe is missing (a folder deleted by hand, an update cut off) is taken back. True when something was.
pub(crate) fn repair_steps(s: &mut impl Sys) -> Result<bool, String> {
    let pf = s.program_files();
    let mut fixed = false;
    for t in TOOLS.iter().chain([&OLD_MMC]) {
        if !s.is_file(&exe_of(&pf, t)) && t.images.iter().any(|i| ours(s.debugger(i), t)) {
            take_back(s, t)?;
            fixed = true;
        }
    }
    if !s.is_file(&exe_of(&pf, &MMC)) && s.msc_open().is_some_and(|(_, d)| msc_ours(&d)) {
        unhook_msc(s)?;
        fixed = true;
    }
    // an install from before 0.8.10 (an update swaps files only): the mmc.exe Debugger gives way to the .msc command
    let mmc = exe_of(&pf, &MMC);
    if s.is_file(&mmc) && ours(s.debugger("mmc.exe"), &OLD_MMC) {
        leave_old_mmc(s)?;
        hook_msc(s, &mmc)?;
        fixed = true;
    }
    Ok(fixed)
}

/// The machine itself.
struct Real;

fn ifeo_key(image: &str) -> String {
    format!(r"{IFEO}\{image}")
}

impl Sys for Real {
    fn program_files(&self) -> PathBuf {
        program_files()
    }
    fn is_file(&self, p: &Path) -> bool {
        p.is_file()
    }
    fn debugger(&self, image: &str) -> Option<String> {
        reg_str(&ifeo_key(image), "Debugger")
    }
    fn set_debugger(&mut self, plugin: &str, image: &str, value: &str) -> Result<(), String> {
        Journal::open(plugin, Vec::new)?.set_reg(&ifeo_key(image), "Debugger", "REG_SZ", value)
    }
    fn restore(&mut self, plugin: &str) -> Result<(), String> {
        let j = Journal::open(plugin, Vec::new)?;
        j.restore()?;
        j.remove();
        Ok(())
    }
    fn delete_debugger(&mut self, image: &str) -> Result<(), String> {
        run("reg", &["delete", &ifeo_key(image), "/v", "Debugger", "/f"])
    }
    fn forget(&mut self, plugin: &str) {
        if let Ok(j) = Journal::open(plugin, Vec::new) {
            j.remove();
        }
    }
    fn msc_open(&self) -> Option<(String, String)> {
        let (_, ty, b) = i18n::reg::values(MSC_OPEN).into_iter().find(|(n, _, _)| n.is_empty())?;
        Some((if ty == 2 { "REG_EXPAND_SZ" } else { "REG_SZ" }.into(), i18n::reg::text(ty, &b)?))
    }
    fn msc_saved(&self) -> Option<(String, String)> {
        let ty = i18n::reg::get_text(MSC_STATE, "Type").filter(|t| t == "REG_SZ" || t == "REG_EXPAND_SZ")?;
        Some((ty, i18n::reg::get_text(MSC_STATE, "Open")?))
    }
    fn msc_save(&mut self, ty: &str, data: &str) -> Result<(), String> {
        run("reg", &["add", MSC_STATE, "/v", "Open", "/t", "REG_SZ", "/d", data, "/f"])?;
        run("reg", &["add", MSC_STATE, "/v", "Type", "/t", "REG_SZ", "/d", ty, "/f"]) // the last: a saved command is whole or not there
    }
    fn msc_write(&mut self, ty: &str, data: &str) -> Result<(), String> {
        run("reg", &["add", MSC_OPEN, "/ve", "/t", ty, "/d", data, "/f"])
    }
    fn msc_forget(&mut self) {
        let _ = run("reg", &["delete", MSC_STATE, "/f"]);
    }
    fn put(&mut self, t: &Tool) -> Result<(), String> {
        tool_install(t.exe, &program_files().join(t.plugin), t.lnk)
    }
    fn smoke(&mut self, exe: &Path) -> Result<(), String> {
        smoke(exe)
    }
    fn remove(&mut self, t: &Tool) -> Result<(), String> {
        tool_remove(t.exe, &program_files().join(t.plugin), t.lnk)
    }
}

/// `exe --version`: it must print its name and end with 0 within 10 s (a program that opened a window instead is ended).
fn smoke(exe: &Path) -> Result<(), String> {
    use std::process::Stdio;
    let fail = |why: String| tf!("{}: пробный запуск не прошёл: {why}", "{}: the trial start failed: {why}", ja: "{}: 試験起動に失敗しました: {why}", pt: "{}: a execução de teste falhou: {why}", zh: "{}：试运行失败：{why}", exe.display());
    let mut c = Command::new(exe).arg("--version").stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn().map_err(|e| fail(e.to_string()))?;
    for _ in 0..100 {
        if c.try_wait().map_err(|e| fail(e.to_string()))?.is_some() {
            let o = c.wait_with_output().map_err(|e| fail(e.to_string()))?;
            let stem = exe.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_lowercase());
            let said = String::from_utf8_lossy(&o.stdout).to_lowercase();
            return if o.status.success() && said.starts_with(&stem) { Ok(()) } else { Err(fail(format!("{} {}", o.status, said.trim()))) };
        }
        thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = c.kill();
    Err(fail("> 10 s".into()))
}

pub(crate) fn standin_installed(plugin: &str) -> bool {
    exe_of(&program_files(), tool(plugin)).is_file()
}

pub(crate) fn standin_install(plugin: &str) -> Result<(), String> {
    install_steps(&mut Real, tool(plugin))
}

pub(crate) fn standin_uninstall(plugin: &str) -> Result<(), String> {
    uninstall_steps(&mut Real, tool(plugin))
}

/// The check after every install and uninstall (`updater_sync`) and the daily update: a failure is logged, never fatal.
pub(crate) fn standin_repair() {
    match repair_steps(&mut Real) {
        Ok(true) => log("stand-ins: a Debugger of ours whose exe is missing was taken back"),
        Ok(false) => {}
        Err(e) => log(&format!("stand-ins: a Debugger of ours whose exe is missing could not be taken back: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// A machine in memory: the IFEO Debugger values, other values of the same keys, the `.msc` open command and the one saved before
    /// ours, the files, a journal per plugin (the values before ours, as journal.rs keeps them: the first one recorded wins) and every
    /// step in order.
    #[derive(Default)]
    struct Fake {
        msc: Option<(String, String)>,
        msc_saved: Option<(String, String)>,
        debugger: BTreeMap<String, String>,
        other_values: BTreeMap<String, String>,
        files: BTreeSet<PathBuf>,
        journal: BTreeMap<String, Vec<(String, Option<String>)>>,
        steps: Vec<String>,
        smoke_fails: bool,
    }

    impl Sys for Fake {
        fn program_files(&self) -> PathBuf {
            PathBuf::from(r"C:\Program Files")
        }
        fn is_file(&self, p: &Path) -> bool {
            self.files.contains(p)
        }
        fn debugger(&self, image: &str) -> Option<String> {
            self.debugger.get(image).cloned()
        }
        fn set_debugger(&mut self, plugin: &str, image: &str, value: &str) -> Result<(), String> {
            let old = self.debugger.get(image).cloned();
            let j = self.journal.entry(plugin.into()).or_default();
            if !j.iter().any(|(i, _)| i == image) {
                j.push((image.into(), old));
            }
            self.debugger.insert(image.into(), value.into());
            self.steps.push(format!("debugger {image}"));
            Ok(())
        }
        fn restore(&mut self, plugin: &str) -> Result<(), String> {
            for (image, old) in self.journal.remove(plugin).unwrap_or_default().into_iter().rev() {
                match old {
                    Some(v) => self.debugger.insert(image.clone(), v),
                    None => self.debugger.remove(&image),
                };
                self.steps.push(format!("restore {image}"));
            }
            Ok(())
        }
        fn delete_debugger(&mut self, image: &str) -> Result<(), String> {
            self.debugger.remove(image);
            self.steps.push(format!("delete {image}"));
            Ok(())
        }
        fn forget(&mut self, plugin: &str) {
            self.journal.remove(plugin);
        }
        fn msc_open(&self) -> Option<(String, String)> {
            self.msc.clone()
        }
        fn msc_saved(&self) -> Option<(String, String)> {
            self.msc_saved.clone()
        }
        fn msc_save(&mut self, ty: &str, data: &str) -> Result<(), String> {
            self.msc_saved = Some((ty.into(), data.into()));
            self.steps.push("msc save".into());
            Ok(())
        }
        fn msc_write(&mut self, ty: &str, data: &str) -> Result<(), String> {
            self.msc = Some((ty.into(), data.into()));
            self.steps.push("msc write".into());
            Ok(())
        }
        fn msc_forget(&mut self) {
            self.msc_saved = None;
        }
        fn put(&mut self, t: &Tool) -> Result<(), String> {
            self.files.insert(exe_of(&self.program_files(), t));
            self.steps.push(format!("put {}", t.exe));
            Ok(())
        }
        fn smoke(&mut self, exe: &Path) -> Result<(), String> {
            self.steps.push(format!("smoke {}", exe.file_name().unwrap().to_string_lossy()));
            if self.smoke_fails { Err("no".into()) } else { Ok(()) }
        }
        fn remove(&mut self, t: &Tool) -> Result<(), String> {
            self.files.remove(&exe_of(&self.program_files(), t));
            self.steps.push(format!("remove {}", t.exe));
            Ok(())
        }
    }

    fn steps(f: &mut Fake) -> Vec<String> {
        std::mem::take(&mut f.steps)
    }

    #[test]
    fn the_debugger_is_written_only_after_the_exe_is_in_place_and_started() {
        let mut f = Fake::default();
        install_steps(&mut f, tool("rs-notepad")).unwrap();
        assert_eq!(steps(&mut f), ["put rs-notepad.exe", "smoke rs-notepad.exe", "debugger notepad.exe"]);
        assert_eq!(f.debugger["notepad.exe"], r#""C:\Program Files\rs-notepad\rs-notepad.exe""#);
        // a smoke start that fails writes no Debugger: Windows' own Notepad keeps working
        let mut f = Fake { smoke_fails: true, ..Fake::default() };
        assert!(install_steps(&mut f, tool("rs-regedit")).is_err());
        assert!(f.debugger.is_empty());
    }

    #[test]
    fn the_debugger_goes_before_the_exe_and_another_programs_comes_back() {
        let mut f = Fake::default();
        f.debugger.insert("calc.exe".into(), r"C:\Tools\OtherCalc.exe".into());
        f.other_values.insert("calc.exe".into(), "MitigationOptions".into());
        install_steps(&mut f, tool("rs-calc")).unwrap();
        install_steps(&mut f, tool("rs-calc")).unwrap(); // an update: the journal still holds the other program's value
        steps(&mut f);
        uninstall_steps(&mut f, tool("rs-calc")).unwrap();
        assert_eq!(steps(&mut f), ["restore calc.exe", "remove rs-calc.exe"]);
        assert_eq!(f.debugger["calc.exe"], r"C:\Tools\OtherCalc.exe");
        assert_eq!(f.other_values["calc.exe"], "MitigationOptions", "no other IFEO value is touched");
    }

    #[test]
    fn a_debugger_another_program_wrote_after_ours_stays_theirs() {
        let mut f = Fake::default();
        install_steps(&mut f, tool("rs-regedit")).unwrap();
        f.debugger.insert("regedit.exe".into(), r"C:\Other\regedit-plus.exe".into());
        uninstall_steps(&mut f, tool("rs-regedit")).unwrap();
        assert_eq!(f.debugger["regedit.exe"], r"C:\Other\regedit-plus.exe");
        assert!(f.journal.is_empty());
    }

    #[test]
    fn a_journal_that_lost_the_value_still_leaves_no_debugger_of_ours() {
        let mut f = Fake::default();
        install_steps(&mut f, tool("rs-notepad")).unwrap();
        f.journal.clear();
        steps(&mut f);
        uninstall_steps(&mut f, tool("rs-notepad")).unwrap();
        assert_eq!(steps(&mut f), ["delete notepad.exe", "remove rs-notepad.exe"]);
        assert!(f.debugger.is_empty());
    }

    const WINDOWS_MSC: &str = r#"%SystemRoot%\system32\mmc.exe "%1" %*"#;
    const OURS_MSC: &str = r#""C:\Program Files\rs-mmc\rs-mmc.exe" "%1" %*"#;

    /// A machine as Windows ships it: the `.msc` command is mmc's own, an expandable string.
    fn windows() -> Fake {
        Fake { msc: Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())), ..Fake::default() }
    }

    #[test]
    fn rs_mmc_comes_with_the_first_console_and_goes_with_the_last() {
        let mut f = windows();
        install_steps(&mut f, tool("rs-events")).unwrap();
        assert_eq!(steps(&mut f), ["put rs-events.exe", "smoke rs-events.exe", "debugger eventvwr.exe", "put rs-mmc.exe", "smoke rs-mmc.exe", "msc save", "msc write"], "the command after rs-mmc is in place and started");
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), OURS_MSC.into())), "the type stays");
        assert_eq!(f.msc_saved, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())));
        assert!(!f.debugger.contains_key("mmc.exe"), "mmc.exe has no Debugger");
        install_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(steps(&mut f), ["put rs-devices.exe", "smoke rs-devices.exe", "put rs-mmc.exe", "smoke rs-mmc.exe", "msc write"], "an update saves nothing: ours is not the one before ours");
        assert_eq!(f.msc_saved, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())));
        install_steps(&mut f, tool("rs-diskmgmt")).unwrap();
        steps(&mut f);
        uninstall_steps(&mut f, tool("rs-events")).unwrap();
        uninstall_steps(&mut f, tool("rs-diskmgmt")).unwrap();
        assert_eq!(steps(&mut f), ["restore eventvwr.exe", "remove rs-events.exe", "remove rs-diskmgmt.exe"], "rs-devices still needs rs-mmc");
        assert!(msc_ours(&f.msc.clone().unwrap().1));
        uninstall_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(steps(&mut f), ["remove rs-devices.exe", "msc write", "remove rs-mmc.exe"], "the command before the exe");
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())), "the one before ours is back, with its type");
        assert!(f.msc_saved.is_none() && f.files.is_empty());
    }

    #[test]
    fn another_programs_open_command_and_its_type_come_back() {
        let mut f = Fake { msc: Some(("REG_SZ".into(), r#"C:\Tools\mmc-plus.exe "%1""#.into())), ..Fake::default() };
        install_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(f.msc.as_ref().unwrap().0, "REG_SZ");
        install_steps(&mut f, tool("rs-devices")).unwrap();
        uninstall_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(f.msc, Some(("REG_SZ".into(), r#"C:\Tools\mmc-plus.exe "%1""#.into())));
        // another program took the command over after ours: it stays theirs
        install_steps(&mut f, tool("rs-devices")).unwrap();
        f.msc = Some(("REG_SZ".into(), r"C:\Other\msc.exe %1".into()));
        uninstall_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(f.msc, Some(("REG_SZ".into(), r"C:\Other\msc.exe %1".into())));
        assert!(f.msc_saved.is_none());
        // nothing saved (the value was lost): Windows' own command comes back
        let mut f = windows();
        install_steps(&mut f, tool("rs-devices")).unwrap();
        f.msc_saved = None;
        uninstall_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())));
    }

    #[test]
    fn a_smoke_start_that_fails_leaves_the_msc_command_alone() {
        let mut f = Fake { smoke_fails: true, ..windows() };
        assert!(install_steps(&mut f, tool("rs-devices")).is_err());
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())));
        assert!(f.msc_saved.is_none());
    }

    #[test]
    fn an_old_installs_debugger_on_mmc_is_taken_back_before_the_command_is_set() {
        // an install of before: rs-mmc is the Debugger of mmc.exe, another program's value was under it
        let mut f = windows();
        f.debugger.insert("mmc.exe".into(), r"C:\Old\mmc-hook.exe".into());
        f.journal.insert("rs-mmc".into(), vec![("mmc.exe".into(), Some(r"C:\Old\mmc-hook.exe".into()))]);
        f.debugger.insert("mmc.exe".into(), r#""C:\Program Files\rs-mmc\rs-mmc.exe""#.into());
        install_steps(&mut f, tool("rs-devices")).unwrap();
        assert_eq!(steps(&mut f), ["put rs-devices.exe", "smoke rs-devices.exe", "put rs-mmc.exe", "smoke rs-mmc.exe", "restore mmc.exe", "msc save", "msc write"]);
        assert_eq!(f.debugger["mmc.exe"], r"C:\Old\mmc-hook.exe", "the one before ours is back");
        // none before it: the value goes
        let mut f = windows();
        f.debugger.insert("mmc.exe".into(), r#""D:\PF\rs-mmc\rs-mmc.exe""#.into());
        install_steps(&mut f, tool("rs-events")).unwrap();
        assert!(!f.debugger.contains_key("mmc.exe") && msc_ours(&f.msc.clone().unwrap().1));
        // someone else's Debugger on mmc.exe is not ours to touch
        let mut f = windows();
        f.debugger.insert("mmc.exe".into(), r"C:\Other\mmc-debug.exe".into());
        install_steps(&mut f, tool("rs-events")).unwrap();
        assert_eq!(f.debugger["mmc.exe"], r"C:\Other\mmc-debug.exe");
        // an uninstall of an old install (Debugger, no command) takes the Debugger back too
        let mut f = windows();
        f.files.insert(exe_of(&f.program_files(), tool("rs-devices")));
        f.files.insert(exe_of(&f.program_files(), &MMC));
        f.debugger.insert("mmc.exe".into(), r#""C:\Program Files\rs-mmc\rs-mmc.exe""#.into());
        uninstall_steps(&mut f, tool("rs-devices")).unwrap();
        assert!(f.debugger.is_empty() && f.files.is_empty());
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())), "a command that is not ours is not touched");
    }

    #[test]
    fn a_debugger_of_ours_whose_exe_is_missing_is_taken_back() {
        let mut f = windows();
        install_steps(&mut f, tool("rs-notepad")).unwrap();
        install_steps(&mut f, tool("rs-devices")).unwrap();
        f.debugger.insert("calc.exe".into(), r"C:\Tools\OtherCalc.exe".into());
        assert_eq!(repair_steps(&mut f), Ok(false), "all in place: nothing to do");
        let pf = f.program_files();
        f.files.remove(&exe_of(&pf, tool("rs-notepad")));
        f.files.remove(&exe_of(&pf, &MMC));
        steps(&mut f);
        assert_eq!(repair_steps(&mut f), Ok(true));
        assert_eq!(steps(&mut f), ["restore notepad.exe", "msc write"]);
        assert!(!f.debugger.contains_key("notepad.exe"));
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())), "the command goes with its exe");
        assert_eq!(f.debugger["calc.exe"], r"C:\Tools\OtherCalc.exe", "another program's is not ours to check");
        assert_eq!(repair_steps(&mut f), Ok(false));
    }

    #[test]
    fn an_update_of_an_old_install_moves_the_mmc_debugger_to_the_msc_command() {
        // files swapped by an update, registry still as 0.8.9 left it
        let mut f = windows();
        f.files.insert(exe_of(&f.program_files(), &MMC));
        f.debugger.insert("mmc.exe".into(), r#""C:\Program Files\rs-mmc\rs-mmc.exe""#.into());
        assert_eq!(repair_steps(&mut f), Ok(true));
        assert!(!f.debugger.contains_key("mmc.exe"));
        assert_eq!(f.msc, Some(("REG_EXPAND_SZ".into(), OURS_MSC.into())));
        assert_eq!(f.msc_saved, Some(("REG_EXPAND_SZ".into(), WINDOWS_MSC.into())));
        assert_eq!(repair_steps(&mut f), Ok(false), "once");
    }

    #[test]
    fn our_open_command_is_known_by_its_exe_and_nothing_else() {
        assert!(msc_ours(OURS_MSC));
        assert!(msc_ours(r#""D:\PF\RS-MMC\RS-MMC.EXE" "%1" %*"#));
        assert!(msc_ours(r"D:\PF\rs-mmc\rs-mmc.exe %1"));
        assert!(!msc_ours(WINDOWS_MSC));
        assert!(!msc_ours(r#"C:\Tools\not-rs-mmc.exe "%1""#));
        assert!(!msc_ours(r#"C:\Tools\other.exe "C:\Program Files\rs-mmc\rs-mmc.exe""#));
        assert!(!msc_ours(""));
    }
    #[test]
    fn our_value_is_known_by_its_exe_and_nothing_else() {
        let t = tool("rs-notepad");
        assert!(ours(Some(r#""C:\Program Files\rs-notepad\rs-notepad.exe""#.into()), t));
        assert!(ours(Some(r"D:\PF\RS-NOTEPAD\RS-NOTEPAD.EXE".into()), t));
        assert!(!ours(Some(r"C:\Tools\notepad++.exe -notepadStyleCmdline -z".into()), t));
        assert!(!ours(Some(r"C:\x\not-rs-notepad.exe".into()), t));
        assert!(!ours(None, t));
    }

    #[test]
    fn every_tool_has_its_payload_its_update_target_and_its_plugin() {
        let payload = include_str!("../../payload.txt");
        let main = include_str!("../main.rs");
        for t in TOOLS.iter().chain([&MMC]) {
            assert!(payload.lines().any(|l| l.starts_with(&format!("{} = ", t.exe))), "{} in payload.txt", t.exe);
            assert_eq!(crate::update::targets(t.exe), [exe_of(&program_files(), t)], "{}", t.exe);
        }
        for t in &TOOLS {
            assert!(main.contains(&format!("name: \"{}\"", t.plugin)), "{} in PLUGINS", t.plugin);
        }
    }
}
