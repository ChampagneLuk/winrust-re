//! `--render` and `--selftest`: the player's own surfaces on windows off the screen that stand in for the desktop. Nothing here looks for the
//! real desktop, reads or writes the settings, or changes the wallpaper.
use super::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;

/// A stand-in for the desktop's window, off the screen: `raised` as Explorer's of 24H2 (a DWM-composed parent that takes a layered child).
fn stage(w: i32, h: i32, raised: bool) -> HWND {
    register("WinRustWallpaperStage", Some(DefWindowProcW));
    // SAFETY: a window of our own, never activated and far from every display.
    unsafe {
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if raised { WS_EX_NOREDIRECTIONBITMAP } else { 0 };
        let s = CreateWindowExW(ex, wide("WinRustWallpaperStage").as_ptr(), null(), WS_POPUP, -30000, -30000, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        ShowWindow(s, SW_SHOWNA);
        s
    }
}

/// Runs the thread's messages until `done` has what it waits for or `ms` have passed; `done` sees the engine's words (number, event).
fn until<T>(ms: u64, mut done: impl FnMut(Option<(usize, i32)>) -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_millis(ms);
    // SAFETY: this thread's own messages.
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while Instant::now() < end {
            let mut said = None;
            if PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_ENGINE {
                    said = Some((m.wParam, m.lParam as i32));
                } else {
                    DispatchMessageW(&m);
                }
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
            if let Some(v) = done(said) {
                return Some(v);
            }
        }
    }
    None
}

/// What the window shows, as DWM composes it: BGRA rows from the top.
fn picture(w: HWND, cw: i32, ch: i32) -> Vec<u32> {
    let mut px = vec![0u32; (cw * ch) as usize];
    // SAFETY: a memory DC and bitmap of the size of the buffer, freed here.
    unsafe {
        let screen = GetDC(null_mut());
        let (dc, bmp) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, cw, ch));
        let old = SelectObject(dc, bmp);
        PrintWindow(w, dc, 2); // PW_RENDERFULLCONTENT: also what a swap chain drew
        SelectObject(dc, old);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: cw, biHeight: -ch, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        GetDIBits(dc, bmp, 0, ch as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
    px
}

fn write_bmp(path: &str, w: i32, h: i32, px: &[u32]) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(54 + px.len() * 4);
    b.extend(b"BM");
    for v in [54 + px.len() as u32 * 4, 0, 54, 40, w as u32, (-h) as u32, 0x0020_0001, 0, 0, 0, 0, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    px.iter().for_each(|p| b.extend(p.to_le_bytes()));
    std::fs::write(path, b)
}

/// How many different colours there are, coarsely: a black or an empty window has one.
fn colours(px: &[u32]) -> usize {
    px.iter().map(|p| p & 0x00c0_c0c0).collect::<std::collections::HashSet<_>>().len()
}

struct Shown {
    stage: HWND,
    s: Surface,
}

/// `video` on a stage of `w` × `h` with its first frame shown; Err: what the engine did instead.
fn show(video: &str, w: i32, h: i32, raised: bool, live: &Live) -> Result<Shown, String> {
    let stage = stage(w, h, raised);
    // the stage hears the engine: `until` reads the messages before any window procedure does
    let d = Display { key: "stage".into(), rect: (-30000, -30000, -30000 + w, -30000 + h), primary: true, nth: 0 };
    let s = Surface::new(Host { parent: stage, under: null_mut(), layered: raised }, d, video, 1, stage).map_err(|e| e.to_string())?;
    let r = until(10_000, |said| match MF_MEDIA_ENGINE_EVENT(said?.1) {
        MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
            s.apply(live, true);
            None
        }
        MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => {
            s.first_frame();
            Some(Ok(()))
        }
        _ => Some(Err("the engine says the file cannot be played".to_string())),
    });
    match r {
        Some(Ok(())) => Ok(Shown { stage, s }),
        Some(Err(e)) => Err(e),
        None => Err("no first frame in 10 s".into()),
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // SAFETY: our own window; the surface in it goes with it, and its own drop finds it gone.
        unsafe { DestroyWindow(self.stage) };
    }
}

pub(super) fn render(out: &str, video: &str, more: &[&str]) -> i32 {
    let num = |k: &str, d: i32| more.iter().find_map(|a| a.strip_prefix(k)?.parse().ok()).unwrap_or(d).clamp(16, 7680);
    let (w, h) = (num("w=", 640), num("h=", 360));
    let live = Live { fit: more.contains(&"fit"), ..Live::default() };
    if let Err(e) = start_up() {
        println!("{e}");
        return 1;
    }
    match show(video, w, h, more.contains(&"raised"), &live) {
        Ok(s) => {
            until(500, |_| None::<()>); // DWM has composed it by then
            i32::from(write_bmp(out, w, h, &picture(s.stage, w, h)).inspect_err(|e| println!("{e}")).is_err())
        }
        Err(e) => {
            println!("{e}");
            1
        }
    }
}

pub(super) fn selftest(video: &str) -> i32 {
    if let Err(e) = start_up() {
        println!("FAIL start: {e}");
        return 1;
    }
    let mut bad = 0;
    let mut check = |name: &str, ok: bool, more: String| {
        println!("{} {name} {more}", if ok { "ok  " } else { "FAIL" });
        bad += i32::from(!ok);
    };
    // SAFETY: plain calls on the surface's own engine and window.
    let at = |s: &Surface| unsafe { s.engine.GetCurrentTime() };
    for raised in [false, true] {
        let name = if raised { "on a desktop as Explorer's of 24H2 (layered)" } else { "on a desktop as ours (plain)" };
        match show(video, 640, 360, raised, &Live::default()) {
            Err(e) => check(name, false, e),
            Ok(x) => {
                until(700, |_| None::<()>);
                let (t1, n) = (at(&x.s), colours(&picture(x.stage, 640, 360)));
                check(name, n > 3 && t1 > 0.1, format!("{n} colours, at {t1:.2} s"));
                x.s.pause(true);
                until(200, |_| None::<()>);
                let (t2, kept) = (at(&x.s), colours(&picture(x.stage, 640, 360)));
                until(600, |_| None::<()>);
                check("  paused: the clock stands and the last frame stays", (at(&x.s) - t2).abs() < 0.01 && kept > 3, format!("{t2:.2} s, {kept} colours"));
                x.s.pause(false);
                until(600, |_| None::<()>);
                check("  plays on", at(&x.s) != t2, format!("{:.2} s", at(&x.s)));
                // SAFETY: as above.
                let end = unsafe { x.s.engine.GetDuration() };
                // SAFETY: as above.
                let _ = unsafe { x.s.engine.SetCurrentTime(end - 0.3) };
                until(1200, |_| None::<()>);
                check("  starts over at its end", (0.05..end - 0.3).contains(&at(&x.s)), format!("{:.2} of {end:.2} s", at(&x.s)));
                // SAFETY: as above.
                let streams = |s: &Surface| unsafe { s.engine.cast::<IMFMediaEngineEx>().map_or(vec![], |e| (0..e.GetNumberOfStreams().unwrap_or(0)).filter(|&i| is_audio(&e, i)).map(|i| e.GetStreamSelection(i).is_ok_and(|b| b.as_bool())).collect()) };
                let silent = streams(&x.s);
                check("  volume 0: no sound stream is open", silent.iter().all(|on| !on), format!("{silent:?}"));
            }
        }
    }
    // a file that is no video: an error, not a black window
    let junk = std::env::temp_dir().join(format!("rs-wallpaper-junk-{}.mp4", std::process::id()));
    let _ = std::fs::write(&junk, [0x5a_u8; 5000]);
    check("a broken file is refused", show(&junk.to_string_lossy(), 64, 36, false, &Live::default()).is_err(), String::new());
    let _ = std::fs::remove_file(&junk);
    // with an empty profile nothing is chosen: the guard starts no player and is gone at once
    let t0 = Instant::now();
    // SAFETY: the engines are shut down, and no thread of ours reads the environment.
    unsafe { std::env::set_var("APPDATA", std::env::temp_dir().join("rs-wallpaper-no-such-profile")) };
    guard();
    check("nothing chosen: it ends by itself", t0.elapsed() < Duration::from_secs(1), String::new());
    println!("{}", if bad == 0 { "all good" } else { "FAILED" });
    i32::from(bad > 0)
}
