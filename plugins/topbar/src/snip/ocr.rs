//! The text of a picture, read by Windows itself (`Windows.Media.Ocr`): on this PC, in the languages of the user's profile that have
//! a recognition pack. The words go on the clipboard; what came of it is said by a toast, and by a card when there is something to do.
use super::*;
use std::sync::mpsc;
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

/// How the reading goes, for the bar's thread to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    /// It takes longer than a moment.
    Reading,
    Copied,
    Nothing,
    /// Windows has no recognition pack for any of the user's languages.
    NoPack,
    /// Windows' own words, and the code.
    Failed(String),
    /// The words are there and the clipboard did not take them.
    NotCopied,
}

/// Said when it takes longer than this.
const SLOW: Duration = Duration::from_millis(500);
/// After a failure the picture is kept this long for "Try again" (or until the next one is read), and then it is gone.
const KEPT: Duration = Duration::from_secs(120);

/// Asks the thread that holds the last picture to read it again.
static AGAIN: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);

/// Reads the opaque picture `px` on a thread of its own and copies what it says.
pub(super) fn read(px: Vec<u32>, w: i32, h: i32) {
    let (tx, again) = mpsc::channel();
    *AGAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx); // the thread of an older picture sees its end closed and lets it go
    let spawned = thread::Builder::new().name("snip-text".into()).spawn(move || {
        // SAFETY: COM for this thread alone.
        let _ = unsafe { CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        loop {
            let (done, wait) = mpsc::channel::<()>();
            let slow = thread::spawn(move || {
                if wait.recv_timeout(SLOW) == Err(mpsc::RecvTimeoutError::Timeout) {
                    outcome(Outcome::Text(Text::Reading));
                }
            });
            let said = match recognise(&px, w, h) {
                Ok(s) if s.is_empty() => Text::Nothing,
                // SAFETY: the bar's window owns what goes on the clipboard, as for the pictures of this tool.
                Ok(s) if unsafe { hist::set_text(BAR.load(Relaxed) as HWND, &s) } => Text::Copied,
                Ok(_) => Text::NotCopied,
                Err(t) => t,
            };
            drop(done);
            let _ = slow.join(); // "Reading" is never said after the answer
            let failed = matches!(said, Text::Failed(_) | Text::NotCopied);
            outcome(Outcome::Text(said));
            if !failed || again.recv_timeout(KEPT).is_err() {
                return;
            }
        }
    });
    if spawned.is_err() {
        outcome(Outcome::Text(Text::Failed(String::new())));
    }
}

/// "Try again" on the card of a failure.
pub(crate) fn again() {
    let asked = AGAIN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|t| t.send(()).is_ok());
    if !asked {
        crate::alarms_live::say(t!("Снимок уже не хранится, сделайте новый", "The picture is no longer kept, take a new one", ja: "画像はもう保持されていません。撮り直してください", pt: "A captura não está mais guardada, faça outra", zh: "图片已不再保留，请重新截取"));
    }
}

/// The bar's thread: the toast or the card.
pub(super) fn tell(t: Text) {
    use crate::alarms_live::say_as;
    use ui::toast::{self, Sign};
    if !matches!(t, Text::Reading) {
        toast::done();
    }
    match t {
        Text::Reading => say_as(Sign::Wait, t!("Распознаём текст…", "Reading text…", ja: "テキストを読み取っています…", pt: "Lendo o texto…", zh: "正在识别文字…")),
        Text::Copied => say_as(Sign::Done, t!("Текст скопирован", "Text copied", ja: "テキストをコピーしました", pt: "Texto copiado", zh: "文字已复制")),
        Text::Nothing => say_as(Sign::Nothing, t!("Текст не найден", "No text found", ja: "テキストが見つかりません", pt: "Nenhum texto encontrado", zh: "未找到文字")),
        Text::NoPack | Text::Failed(_) | Text::NotCopied => notify::post(notify::text_note(&t)),
    }
}

/// The least and the most side of a picture the engine is given. Under the least it finds nothing even in clear letters.
const LEAST: i32 = 64;

/// The lines of the picture, without the empty ones.
pub(crate) fn recognise(px: &[u32], w: i32, h: i32) -> Result<String, Text> {
    let failed = |e: windows::core::Error| Text::Failed(format!("{} (0x{:08X})", e.message().trim().trim_end_matches('.'), e.code().0).trim().to_string());
    // no engine and no error: none of the user's languages has a pack
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| if e.code().is_ok() { Text::NoPack } else { failed(e) })?;
    let most = OcrEngine::MaxImageDimension().map_or(4096, |m| m as i32);
    let (px, w, h) = fitted(px, w, h, most);
    let lines = || -> windows::core::Result<Vec<String>> {
        let writer = DataWriter::new()?;
        // SAFETY: `w * h` pixels of four bytes, read here and copied by the call.
        writer.WriteBytes(unsafe { std::slice::from_raw_parts(px.as_ptr().cast::<u8>(), px.len() * 4) })?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, w, h)?;
        drop(writer);
        let found = engine.RecognizeAsync(&bmp)?.join()?;
        found.Lines()?.into_iter().map(|l| Ok(line_of(l.Words()?.into_iter().filter_map(|w| w.Text().ok()).map(|t| t.to_string())))).collect()
    };
    let lines = lines().map_err(failed)?;
    Ok(lines.into_iter().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\r\n"))
}

/// The picture as the engine takes it: a small one on a ground of its corner's colour, one that is too big made a whole number of
/// times smaller (averaged).
fn fitted(px: &[u32], w: i32, h: i32, most: i32) -> (std::borrow::Cow<'_, [u32]>, i32, i32) {
    let n = (w.max(h) + most - 1) / most;
    if n > 1 {
        let (sw, sh) = (w / n, h / n);
        let small = (0..sw * sh)
            .map(|i| {
                let mut sum = [0u32; 3];
                for y in 0..n {
                    for x in 0..n {
                        let p = px[((i / sw * n + y) * w + i % sw * n + x) as usize];
                        sum = [sum[0] + ((p >> 16) & 255), sum[1] + ((p >> 8) & 255), sum[2] + (p & 255)];
                    }
                }
                sum.iter().fold(0xff, |p, s| p << 8 | s / (n * n) as u32)
            })
            .collect();
        return (std::borrow::Cow::Owned(small), sw, sh);
    }
    let (fw, fh) = (w.max(LEAST), h.max(LEAST));
    if (fw, fh) == (w, h) {
        return (std::borrow::Cow::Borrowed(px), w, h);
    }
    let mut big = vec![px[0]; (fw * fh) as usize];
    let (x0, y0) = ((fw - w) / 2, (fh - h) / 2);
    for y in 0..h {
        let (from, to) = ((y * w) as usize, ((y + y0) * fw + x0) as usize);
        big[to..to + w as usize].copy_from_slice(&px[from..from + w as usize]);
    }
    (std::borrow::Cow::Owned(big), fw, fh)
}

/// The words of a line with spaces between them, but not between the characters of Chinese and Japanese: the engine gives every one
/// of those as a word.
fn line_of(words: impl Iterator<Item = String>) -> String {
    let dense = |c: char| matches!(c as u32, 0x3000..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef);
    words.fold(String::new(), |mut line, w| {
        if let (Some(a), Some(b)) = (line.chars().last(), w.chars().next())
            && !(dense(a) && dense(b))
        {
            line.push(' ');
        }
        line + &w
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_parted_by_spaces_and_characters_are_not() {
        let line = |w: &[&str]| line_of(w.iter().map(|s| (*s).to_string()));
        assert_eq!(line(&["Hello", "world"]), "Hello world");
        assert_eq!(line(&["日", "本", "語", "Windows", "版"]), "日本語 Windows 版");
        assert_eq!(line(&["价", "格", "：", "10", "元"]), "价格： 10 元");
        assert_eq!(line(&[]), "");
    }

    #[test]
    fn a_picture_is_fitted_to_what_the_engine_takes() {
        // a small one stands in the middle of a ground of its own colour
        let (px, w, h) = fitted(&[0xff11_1111, 0xff22_2222], 2, 1, 1000);
        assert_eq!((w, h, px.len()), (64, 64, 64 * 64));
        assert_eq!((px[0], px[31 * 64 + 31], px[31 * 64 + 32]), (0xff11_1111, 0xff11_1111, 0xff22_2222));
        // one over the limit is halved, averaged
        let wide: Vec<u32> = (0..200 * 100).map(|i| if i % 2 == 0 { 0xff00_0000 } else { 0xfffe_fefe }).collect();
        let (px, w, h) = fitted(&wide, 200, 100, 100);
        assert_eq!((w, h, px[0]), (100, 50, 0xff7f_7f7f));
        // and one that fits is given as it is
        assert!(matches!(fitted(&wide, 200, 100, 200).0, std::borrow::Cow::Borrowed(_)));
    }

    /// Windows' engine reads what our renderer wrote, off the window thread and with whatever rights the test has. A PC without a
    /// recognition pack says so and nothing else.
    #[test]
    fn windows_reads_the_text_of_a_picture_or_says_that_it_has_no_pack() {
        use ui::gfx::{Align, Font, Rect, Rgba};
        let said = thread::spawn(|| {
            // SAFETY: COM for the test's own thread.
            let _ = unsafe { CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            let mut g = Gfx::new(1.0).unwrap();
            let mut s = Surface::new();
            g.paint(&mut s, 420, 90, |c| {
                c.fill(Rect::new(0.0, 0.0, 420.0, 90.0), 0.0, Rgba::pure_white(1.0));
                c.text("Release 2026", Rect::new(20.0, 10.0, 380.0, 30.0), Font::new(22.0, 500), Rgba::new(0.0, 0.0, 0.0, 1.0), Align::Start);
                c.text("Window 740", Rect::new(20.0, 48.0, 380.0, 30.0), Font::new(22.0, 500), Rgba::new(0.0, 0.0, 0.0, 1.0), Align::Start);
            })
            .unwrap();
            (recognise(s.pixels(), 420, 90), recognise(&vec![0xffff_ffff; 40 * 30], 40, 30))
        })
        .join()
        .unwrap();
        match said {
            (Ok(text), empty) => {
                assert_eq!(empty, Ok(String::new()), "a blank picture has no text");
                assert!(text.contains("2026") && text.contains("740") && text.contains("\r\n"), "{text:?}");
            }
            (no, _) => assert_eq!(no, Err(Text::NoPack)),
        }
    }
}