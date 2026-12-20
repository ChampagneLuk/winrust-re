//! What dropping files on an app's button of the bar does: the app opens them, as on Windows' own taskbar (after upstream
//! #908). Pure, so it is tested on the host.

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Start the program with the files as its arguments (an app that is already running takes them over itself).
    Open,
    /// The file manager's button: dropped folders open in a window of it, files have nothing to do there.
    Folders,
    /// A button whose app cannot be started from a path (Store app, frame host, unknown): the drop does nothing.
    Nothing,
}

/// `exe` is the button's program (a pin's target or the exe of its window, "" when unknown).
pub(crate) fn plan(exe: &str, file_manager: bool) -> Plan {
    let exe = exe.trim().to_lowercase();
    let name = exe.rsplit(['\\', '/']).next().unwrap_or("");
    if file_manager || name == "rust-explorer.exe" || name == "explorer.exe" {
        return Plan::Folders;
    }
    // a Store app's exe lives in the protected package folder and starts by its app id, not by a path; the frame host stands
    // for every UWP window
    if !name.ends_with(".exe") || name == "applicationframehost.exe" || exe.contains(r"\windowsapps\") {
        return Plan::Nothing;
    }
    Plan::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ordinary_program_opens_what_is_dropped_on_it() {
        assert_eq!(plan(r"c:\program files\microsoft vs code\code.exe", false), Plan::Open);
        assert_eq!(plan(r"c:\windows\system32\notepad.exe", false), Plan::Open);
    }

    #[test]
    fn the_file_manager_only_takes_folders() {
        assert_eq!(plan(r"c:\program files\rust-explorer\rust-explorer.exe", false), Plan::Folders);
        assert_eq!(plan(r"c:\windows\explorer.exe", false), Plan::Folders);
        assert_eq!(plan("", true), Plan::Folders);
    }

    #[test]
    fn apps_without_a_startable_path_do_nothing() {
        assert_eq!(plan("", false), Plan::Nothing);
        assert_eq!(plan(r"c:\windows\system32\applicationframehost.exe", false), Plan::Nothing);
        assert_eq!(plan(r"c:\program files\windowsapps\microsoft.windowsnotepad_11\notepad.exe", false), Plan::Nothing);
        assert_eq!(plan(r"c:\users\me\shortcut.lnk", false), Plan::Nothing);
    }
}
