//! Windows' own folders, asked of Windows. An environment variable is the user's to change and an elevated start of this
//! program inherits it, so no program is started and no file is trusted by `%SystemRoot%` or `%ProgramFiles%`.
use std::{path::PathBuf, ptr::null_mut};
use windows_sys::{
    Win32::{
        System::{Com::CoTaskMemFree, SystemInformation::GetSystemDirectoryW},
        UI::Shell::{FOLDERID_LocalAppData, FOLDERID_ProgramFiles, SHGetKnownFolderPath},
    },
    core::GUID,
};

/// `C:\Windows\System32`.
pub fn system32() -> PathBuf {
    let mut buf = [0u16; 260];
    // SAFETY: the path goes into a local buffer of the size given.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

fn known(id: &GUID) -> Option<PathBuf> {
    let mut p: *mut u16 = null_mut();
    // SAFETY: Windows allocates the text, which is read up to its NUL and freed once, whatever came of the call.
    unsafe {
        let ok = SHGetKnownFolderPath(id, 0, null_mut(), &mut p) >= 0 && !p.is_null();
        let path = ok.then(|| {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast());
        path
    }
}

/// `C:\Program Files` (empty when Windows does not say: nothing is found under it then, as a relative path is not used).
pub fn program_files() -> PathBuf {
    known(&FOLDERID_ProgramFiles).unwrap_or_default()
}

/// The user's local application data.
pub fn local_app_data() -> Option<PathBuf> {
    known(&FOLDERID_LocalAppData)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_names_its_folders() {
        assert!(system32().join("cmd.exe").is_file() && program_files().is_dir());
        assert!(local_app_data().is_some_and(|p| p.is_dir()));
    }

    #[test]
    fn no_program_is_found_through_an_environment_variable() {
        for (file, text) in [("security.rs", include_str!("security.rs")), ("sysx.rs", include_str!("sysx.rs")), ("wu.rs", include_str!("wu.rs")), ("ext.rs", include_str!("ext.rs"))] {
            for var in ["SystemRoot", "windir", "ProgramFiles", "SystemDrive"] {
                assert!(!text.contains(&format!("var_os(\"{var}\")")) && !text.contains(&format!("var(\"{var}\")")), "{file} takes {var} from the environment");
            }
        }
    }
}
