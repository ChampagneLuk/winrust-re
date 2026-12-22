//! The file types of the folder menu's "New", as Windows registers them (`HKCR\.ext\ShellNew`, or under the extension's ProgID):
//! an empty file, bytes kept in the registry, or a copy of a template. A registered command or handler is never run: such a type is
//! left out. Read once, on a worker (every extension of the machine is looked at).
use std::{
    io::Write,
    path::{Path, PathBuf},
};

use winrust_common::{reg, tf};

/// How the new file is filled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Make {
    Empty,
    Data(Vec<u8>),
    /// A template file: a full path, or a name in one of the Templates folders.
    Template(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewType {
    /// ".docx"
    pub ext: String,
    /// What Explorer calls such a file.
    pub name: String,
    pub make: Make,
}

/// How many types the menu lists (a longer one would not fit the screen).
pub const MAX: usize = 24;

/// What the values of a `ShellNew` key say to do; None when it asks for a program to be run (or says nothing we can do).
#[must_use]
pub fn make_of(values: &[(String, u32, Vec<u8>)]) -> Option<Make> {
    let value = |name: &str| values.iter().find(|v| v.0.eq_ignore_ascii_case(name));
    if value("Command").is_some() || value("Handler").is_some() {
        return None;
    }
    if let Some((_, ty, b)) = value("FileName") {
        return reg::text(*ty, b).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(Make::Template);
    }
    // REG_SZ and REG_EXPAND_SZ are written as their text, REG_BINARY as it is
    if let Some((_, ty, b)) = value("Data") {
        return match ty {
            3 => Some(Make::Data(b.clone())),
            _ => reg::text(*ty, b).map(|s| Make::Data(s.into_bytes())),
        };
    }
    value("NullFile").map(|_| Make::Empty)
}

/// Every type registered on this machine that can be made without running anything, sorted by name. Plain text is left out (the menu
/// has its own), and so are shortcuts.
#[must_use]
pub fn scan() -> Vec<NewType> {
    let mut out: Vec<NewType> = Vec::new();
    for ext in reg::subkeys("HKCR").into_iter().filter(|k| k.starts_with('.') && k.len() > 1) {
        if ext.eq_ignore_ascii_case(".txt") || ext.eq_ignore_ascii_case(".lnk") {
            continue;
        }
        let key = format!(r"HKCR\{ext}");
        let progid = reg::get_text(&key, "").filter(|p| !p.trim().is_empty() && !p.starts_with('.'));
        let mut at = vec![format!(r"{key}\ShellNew")];
        if let Some(p) = &progid {
            // Office and its like put it under the ProgID
            at.push(format!(r"{key}\{p}\ShellNew"));
            at.push(format!(r"HKCR\{p}\ShellNew"));
        }
        let Some(make) = at.iter().find(|k| reg::exists(k, None)).and_then(|k| make_of(&reg::values(k))) else { continue };
        let Some(name) = type_name(&ext) else { continue };
        out.push(NewType { ext, name, make });
    }
    out.sort_by_cached_key(|t| t.name.to_lowercase());
    out.dedup_by(|a, b| a.name == b.name);
    out.truncate(MAX);
    out
}

/// The name the shell gives files of this extension.
fn type_name(ext: &str) -> Option<String> {
    use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW};
    let file = crate::w(&format!("x{ext}"));
    // SAFETY: a NUL-terminated name that is not opened (USEFILEATTRIBUTES) and a zeroed struct of the size given.
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        if SHGetFileInfoW(file.as_ptr(), 0x80, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) == 0 {
            return None;
        }
        Some(crate::wstr(info.szTypeName.as_ptr())).filter(|s| !s.is_empty())
    }
}

/// Where a template named without a path is looked for.
fn template_dirs() -> Vec<PathBuf> {
    let var = |v: &str, tail: &str| std::env::var_os(v).map(|r| PathBuf::from(r).join(tail));
    [var("APPDATA", r"Microsoft\Windows\Templates"), var("ProgramData", r"Microsoft\Windows\Templates"), Some(winrust_common::system::windows_dir().join("ShellNew"))].into_iter().flatten().collect()
}

/// Makes a new file of type `t` in `dir` under a free name ("New <type>.ext"), over nothing; the name it got.
pub fn make(dir: &Path, t: &NewType) -> Result<String, String> {
    let kind: String = t.name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    let base = tf!("Новый {}{}", "New {}{}", ja: "新規 {}{}", pt: "Novo {}{}", zh: "新建 {}{}", kind, t.ext);
    // the template is opened first: without it no file is made
    let mut from = match &t.make {
        Make::Template(name) => {
            let full = Path::new(name);
            let found = if full.is_absolute() { Some(full.to_path_buf()) } else { template_dirs().into_iter().map(|d| d.join(name)).find(|p| p.is_file()) };
            Some(std::fs::File::open(found.ok_or_else(|| name.clone())?).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let (mut file, path) = crate::jobs::create_free_file(&dir.join(&base)).map_err(|e| e.to_string())?;
    let filled = match (&t.make, from.as_mut()) {
        (Make::Data(b), _) => file.write_all(b),
        (_, Some(from)) => std::io::copy(from, &mut file).map(|_| ()),
        _ => Ok(()),
    };
    if let Err(e) = filled {
        drop(file);
        let _ = std::fs::remove_file(&path); // our own half-made file
        return Err(e.to_string());
    }
    drop(file); // the time of its last write is set when it closes: what the undo compares with
    crate::undo::record_made(&path, false);
    Ok(path.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sz(name: &str, text: &str) -> (String, u32, Vec<u8>) {
        (name.into(), 1, text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())
    }

    #[test]
    fn a_shell_new_key_says_how_to_fill_the_file_and_a_command_is_never_taken() {
        assert_eq!(make_of(&[sz("NullFile", "")]), Some(Make::Empty));
        assert_eq!(make_of(&[("Data".into(), 3, vec![1, 2, 3])]), Some(Make::Data(vec![1, 2, 3])));
        assert_eq!(make_of(&[sz("data", "hi")]), Some(Make::Data(b"hi".to_vec())));
        assert_eq!(make_of(&[sz("FileName", "excel12.xlsx"), sz("NullFile", "")]), Some(Make::Template("excel12.xlsx".into())));
        assert_eq!(make_of(&[sz("Command", "calc.exe"), sz("NullFile", "")]), None);
        assert_eq!(make_of(&[sz("Handler", "{0}"), sz("NullFile", "")]), None);
        assert_eq!(make_of(&[sz("MenuText", "x")]), None);
        assert_eq!(make_of(&[]), None);
    }

    #[test]
    fn a_new_file_is_filled_as_its_type_says_and_takes_no_other_files_name() {
        let d = std::env::temp_dir().join(format!("rx-newtype-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("tpl.bin"), "from a template").unwrap();
        let t = |make| NewType { ext: ".abc".into(), name: "A/B: thing".into(), make };
        let first = make(&d, &t(Make::Data(b"bytes".to_vec()))).unwrap();
        let second = make(&d, &t(Make::Template(d.join("tpl.bin").to_string_lossy().into_owned()))).unwrap();
        assert!(first.ends_with("AB thing.abc") && first != second, "{first} {second}");
        assert_eq!(std::fs::read_to_string(d.join(&first)).unwrap(), "bytes");
        assert_eq!(std::fs::read_to_string(d.join(&second)).unwrap(), "from a template");
        assert!(make(&d, &t(Make::Template("no-such-template.xyz".into()))).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 3, "a missing template leaves no empty file");
        let _ = std::fs::remove_dir_all(&d);
    }
}