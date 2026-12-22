//! Windows' own folders and PowerShell, for code that may run elevated. An elevated process inherits the user's
//! environment, and PowerShell reads the user's profile and modules: an unelevated process of that user could plant code
//! there that then runs as administrator. So folders are asked of Windows, PowerShell is named by its full path, runs no
//! profile and loads only the modules that came with it.

use std::{
    path::{Path, PathBuf},
    process::Command,
};
use windows_sys::{
    Win32::{
        System::{Com::CoTaskMemFree, SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW}},
        UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath},
    },
    core::PWSTR,
};

fn folder(get: unsafe extern "system" fn(PWSTR, u32) -> u32) -> PathBuf {
    let mut buf = [0u16; 260];
    // SAFETY: the path goes into a local buffer of the size given.
    let n = unsafe { get(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

/// `C:\Windows\System32`.
#[must_use]
pub fn system32() -> PathBuf {
    folder(GetSystemDirectoryW)
}

/// `C:\Windows`.
#[must_use]
pub fn windows_dir() -> PathBuf {
    folder(GetSystemWindowsDirectoryW)
}

/// `C:\Program Files` (empty when Windows does not say).
#[must_use]
pub fn program_files() -> PathBuf {
    let mut p: PWSTR = std::ptr::null_mut();
    // SAFETY: Windows allocates the text, which is read up to its NUL and freed once, whatever came of the call.
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p) >= 0 && !p.is_null();
        let path = ok.then(|| {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast());
        path.unwrap_or_default()
    }
}

/// Windows PowerShell 5.1.
#[must_use]
pub fn powershell_exe() -> PathBuf {
    system32().join(r"WindowsPowerShell\v1.0\powershell.exe")
}

/// PowerShell 7 installed for the machine. A per-user or Store install sits where the user can write: not used elevated.
#[must_use]
pub fn pwsh_exe() -> Option<PathBuf> {
    Some(program_files().join(r"PowerShell\7\pwsh.exe")).filter(|p| p.is_absolute() && p.is_file())
}

/// The first statement of an elevated script. It has to be set inside: PowerShell adds the user's module folder to the
/// `PSModulePath` it is started with.
pub const OWN_MODULES: &str = r"$env:PSModulePath=$PSHOME+'\Modules';";

/// Windows PowerShell running `script`, safe to start elevated.
#[must_use]
pub fn powershell(script: &str) -> Command {
    powershell_at(&powershell_exe(), script)
}

/// [`powershell`] with another shell's exe ([`pwsh_exe`]).
#[must_use]
pub fn powershell_at(exe: &Path, script: &str) -> Command {
    let mut c = Command::new(exe);
    c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("{OWN_MODULES} {script}")]);
    // .NET loads what these name into PowerShell, and a user sets them without any rights
    for var in ["COR_ENABLE_PROFILING", "CORECLR_ENABLE_PROFILING", "DOTNET_STARTUP_HOOKS"] {
        c.env_remove(var);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_names_its_folders() {
        assert!(system32().join("cmd.exe").is_file() && windows_dir().join("explorer.exe").is_file() && program_files().is_dir());
        assert!(powershell_exe().is_file());
    }

    /// A module planted where `PSModulePath` points runs under a plain `powershell -NoProfile`, not under ours.
    #[test]
    fn a_planted_module_is_not_loaded() {
        let d = std::env::temp_dir().join(format!("winrust-planted-{}", std::process::id()));
        let module = d.join("WinRustPlanted");
        std::fs::create_dir_all(&module).unwrap();
        std::fs::write(module.join("WinRustPlanted.psm1"), "function Get-WinRustPlanted { 'planted' }").unwrap();
        let ran = |mut c: Command| String::from_utf8_lossy(&c.env("PSModulePath", &d).output().unwrap().stdout).contains("planted");
        let mut plain = Command::new(powershell_exe());
        plain.args(["-NoProfile", "-NonInteractive", "-Command", "Get-WinRustPlanted"]);
        let (before, after) = (ran(plain), ran(powershell("Get-WinRustPlanted")));
        let _ = std::fs::remove_dir_all(&d);
        assert!(before, "the module is planted where PowerShell looks");
        assert!(!after);
    }
}
