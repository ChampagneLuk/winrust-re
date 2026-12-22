//! No text of the repository is double-encoded: UTF-8 read as Windows-1252 and saved as UTF-8 again, which shows the user
//! a row of accented letters in place of Russian, Japanese or Chinese words. This reads every file that is UTF-8 text.

use std::{fs, path::Path};

/// The byte of Windows-1252 that reads as `c` (its five unused bytes read as the control characters of the same number).
fn byte_of(c: char) -> Option<u8> {
    const HIGH: &str = "\u{20ac}\u{81}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\u{2030}\u{160}\u{2039}\u{152}\u{8d}\u{17d}\u{8f}\u{90}\u{2018}\u{2019}\u{201c}\u{201d}\u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{9d}\u{17e}\u{178}";
    match u32::from(c) {
        0..0x80 => None,
        n @ 0xa0..=0xff => Some(n as u8),
        _ => HIGH.chars().position(|h| h == c).map(|i| 0x80 + i as u8),
    }
}

/// Whether some characters in a row are the Windows-1252 reading of one UTF-8 character.
fn double_encoded(line: &str) -> bool {
    let bytes: Vec<u8> = line.chars().map(|c| byte_of(c).unwrap_or(0)).collect();
    (0..bytes.len()).any(|i| {
        let len = match bytes[i] {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return false,
        };
        bytes.get(i..i + len).is_some_and(|s| std::str::from_utf8(s).is_ok())
    })
}

fn scan(root: &Path, dir: &Path, found: &mut Vec<String>, read: &mut usize) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !["target", ".git", ".claude", "payload", "node_modules"].contains(&entry.file_name().to_string_lossy().as_ref()) {
                scan(root, &path, found, read);
            }
            continue;
        }
        // (a picture or a program is not UTF-8)
        let Ok(text) = fs::read_to_string(&path) else { continue };
        if text.contains('\0') {
            continue;
        }
        *read += 1;
        for (n, line) in text.lines().enumerate() {
            if double_encoded(line) {
                found.push(format!("{}:{}: {}", path.strip_prefix(root).unwrap().display(), n + 1, line.trim().chars().take(120).collect::<String>()));
            }
        }
    }
}

#[test]
fn no_text_is_double_encoded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut found, mut read) = (Vec::new(), 0);
    scan(root, root, &mut found, &mut read);
    assert!(read > 300, "only {read} texts under {}", root.display());
    assert!(found.is_empty(), "{}\n{}", found.len(), found.join("\n"));
}

#[test]
fn the_guard_sees_what_it_is_for() {
    // Russian, Japanese, Chinese and Portuguese words read as Windows-1252, written here by their code points
    for bad in ["\u{d0}\u{2014}\u{d0}\u{b0}", "\u{e3}\u{192}\u{90}", "\u{e5}\u{203a}\u{ba}", "m\u{c3}\u{aa}s"] {
        assert!(double_encoded(bad), "{bad:?}");
    }
    for good in ["Закрепить на панели", "バーに固定する", "固定到任务栏", "mês, você, é \u{2014} «ação»", "\u{d0}ng, \u{c3}O, 100 \u{d7} 2 \u{b7} 5\u{a0}\u{b0}"] {
        assert!(!double_encoded(good), "{good:?}");
    }
}
