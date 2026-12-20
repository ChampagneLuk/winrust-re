//! What is on the clipboard as files, as the window shows it (upstream #681): a file that was cut is dimmed until it is pasted, a file that
//! was copied wears a thin outline. The window asks the machine for the list when the clipboard changes, and looks a row up by its path.
use std::{collections::HashSet, path::{Path, PathBuf}};

/// How a row stands to the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    None,
    Copied,
    Cut,
}

#[derive(Default)]
pub struct ClipCue {
    set: HashSet<String>,
    cut: bool,
}

/// The form two paths of one file have in common: lower case, one kind of slash, no `\\?\`, no slash at the end (a drive's root keeps its own).
fn key(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    let s = s.strip_prefix(r"\\?\").filter(|r| !r.starts_with("unc\\")).unwrap_or(&s);
    let t = s.trim_end_matches('\\');
    if t.len() == 2 && t.ends_with(':') { format!("{t}\\") } else { t.to_string() }
}

impl ClipCue {
    /// The cue of what the clipboard holds: (the files, cut or copied), or nothing.
    #[must_use]
    pub fn new(clip: Option<(Vec<PathBuf>, bool)>) -> Self {
        clip.map_or_else(Self::default, |(paths, cut)| Self { set: paths.iter().map(|p| key(p)).collect(), cut })
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    #[must_use]
    pub fn mark(&self, p: &Path) -> Mark {
        if self.set.is_empty() || !self.set.contains(&key(p)) {
            Mark::None
        } else if self.cut {
            Mark::Cut
        } else {
            Mark::Copied
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_found_whatever_its_case_slashes_and_prefix_and_the_clipboard_decides_cut_or_copy() {
        let p = PathBuf::from;
        let cue = ClipCue::new(Some((vec![p(r"C:\Users\Ann\Report.TXT"), p(r"\\?\D:\Data\"), p("E:/x/y/"), p(r"\\?\C:\Temp\z")], true)));
        assert_eq!(cue.mark(&p(r"c:\users\ann\report.txt")), Mark::Cut);
        assert_eq!(cue.mark(&p(r"C:/Users/Ann/Report.TXT")), Mark::Cut);
        assert_eq!(cue.mark(&p(r"D:\Data")), Mark::Cut, "a trailing slash and the long-path prefix do not matter");
        assert_eq!(cue.mark(&p(r"E:\x\y")), Mark::Cut);
        assert_eq!(cue.mark(&p(r"C:\Temp\z")), Mark::Cut);
        assert_eq!(cue.mark(&p(r"C:\Users\Ann\Report.docx")), Mark::None);
        assert_eq!(cue.mark(&p(r"C:\Users\Ann")), Mark::None, "the folder is not what was taken, a file in it is");
        let copy = ClipCue::new(Some((vec![p(r"C:\")], false)));
        assert_eq!(copy.mark(&p(r"c:")), Mark::Copied, "a drive's root is the same with or without its slash");
        assert_eq!(copy.mark(&p(r"C:\")), Mark::Copied);
        // nothing on the clipboard, or no files: no row is marked
        assert!(ClipCue::new(None).is_empty());
        assert_eq!(ClipCue::new(None).mark(&p(r"C:\")), Mark::None);
    }
}
