//! No program of Windows is started by a bare name, and no path comes from `%SystemRoot%` or `%ProgramFiles%`, outside
//! `winrust_common::system`: see there. This reads every source of the repository.

use std::{fs, path::Path};

/// (file, text on the line) that may stay, each with its reason.
const ALLOWED: &[(&str, &str)] = &[
    // Windows Terminal is a Store app: its alias has no folder of Windows' own
    ("plugins/rust-explorer/src/shellmenu.rs", r#"Command::new("wt.exe")"#),
    // not Windows' program
    ("plugins/rust-term/src/app/live.rs", r#"Command::new("git")"#),
    // the test of %windir% expansion
    ("plugins/topbar/src/launch.rs", r#"let windir = std::env::var("windir")"#),
    // topbar reads that start nothing (a sound, a version, "is it there", a filter)
    ("plugins/topbar/src/alarms_live.rs", r#"let dir = std::env::var("WINDIR")"#),
    ("plugins/topbar/src/apps.rs", r#"let pf = PathBuf::from(std::env::var_os("ProgramFiles")"#),
    ("plugins/topbar/src/apps.rs", r#"let windows = std::env::var("SystemRoot")"#),
    ("plugins/topbar/src/menus.rs", r#"let sys = std::env::var("SystemRoot")"#),
    ("plugins/topbar/src/settings.rs", r#"let file = std::env::var_os("ProgramFiles")"#),
    ("plugins/topbar/src/settings.rs", r#"let installed = std::env::var_os("ProgramFiles")"#),
    ("plugins/topbar/src/settings.rs", r#"let pf = std::env::var_os("ProgramFiles")"#),
    ("plugins/topbar/src/uninstall.rs", r#"let windows = std::env::var("windir")"#),
];

/// The text of every `"..."` and `r"..."` of a line (close enough: no line here needs escapes).
fn literals(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

fn bare(name: &str) -> bool {
    !name.contains(['\\', '/'])
}

/// What is wrong with a line of source, if anything.
fn fault(line: &str) -> Option<&'static str> {
    if line.trim_start().starts_with("//") {
        return None;
    }
    for call in ["var(\"", "var_os(\""] {
        for tail in line.split(call).skip(1) {
            let var = tail.split('"').next().unwrap_or_default().to_ascii_lowercase();
            if var.starts_with("programfiles") || ["systemroot", "windir", "systemdrive", "programw6432"].contains(&var.as_str()) {
                return Some("a folder of Windows from the environment: ask winrust_common::system");
            }
        }
    }
    let starts_by_name = ["Command::new(\"", "Command::new(r\"", "quiet(\""].iter().any(|call| line.split(call).skip(1).any(|tail| bare(tail.split('"').next().unwrap_or_default())));
    let shell_by_name = (line.contains("ShellExecute") || line.contains("shell(\""))
        && literals(line).any(|l| bare(l) && [".exe", ".com", ".msc", ".cpl"].iter().any(|ext| l.to_ascii_lowercase().ends_with(ext)));
    (starts_by_name || shell_by_name).then_some("a program started by a bare name: use winrust_common::system::tool")
}

fn scan(root: &Path, dir: &Path, found: &mut Vec<String>, read: &mut usize) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["target", ".git", ".claude", "payload", "node_modules"].contains(&name.as_str()) {
                scan(root, &path, found, read);
            }
            continue;
        }
        let file = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        // the helper itself, and this test's own examples
        if !name.ends_with(".rs") || file == "common/src/system.rs" || file == "common/tests/system_paths.rs" {
            continue;
        }
        *read += 1;
        for (n, line) in fs::read_to_string(&path).unwrap_or_default().lines().enumerate() {
            if let Some(why) = fault(line)
                && !ALLOWED.iter().any(|(f, text)| *f == file && line.contains(text))
            {
                found.push(format!("{file}:{}: {why}: {}", n + 1, line.trim()));
            }
        }
    }
}

#[test]
fn windows_programs_and_folders_are_asked_of_windows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut found, mut read) = (Vec::new(), 0);
    scan(root, root, &mut found, &mut read);
    assert!(read > 300, "only {read} sources under {}", root.display());
    assert!(found.is_empty(), "{}\n{}", found.len(), found.join("\n"));
}

#[test]
fn the_guard_sees_what_it_is_for() {
    for line in [
        r#"Command::new("reg").args(args)"#,
        r#"let _ = std::process::Command::new("explorer.exe").arg(p).spawn();"#,
        r#"quiet("schtasks").args(["/run"])"#,
        r#"ShellExecuteW(h, wide("runas").as_ptr(), wide("taskkill.exe").as_ptr(), null());"#,
        r#"Do::Show(path) => shell("open", "explorer.exe", None),"#,
        // the elevated bar's four
        r#"let p = std::path::PathBuf::from(std::env::var_os("ProgramFiles")?).join(rel);"#,
        r#"std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(exe)"#,
        r#"let notepad = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");"#,
        r#"let rs = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"rs-search\rs.exe");"#,
        r#"let base = env::var("ProgramFiles(x86)");"#,
    ] {
        assert!(fault(line).is_some(), "{line}");
    }
    for line in [
        r#"tool("reg").args(args)"#,
        r#"Command::new(exe).spawn()"#,
        r#"Command::new(r"C:\x\a.exe")"#,
        r#"std::env::var_os("ProgramData")"#,
        r#"// Command::new("reg")"#,
    ] {
        assert!(fault(line).is_none(), "{line}");
    }
}
