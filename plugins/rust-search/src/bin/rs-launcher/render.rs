//! `rs-launcher --render <out.png> [state=<name>] [scale=1.5] [lang=ru] [light]`: the card of one state on made-up files, drawn off
//! screen (no window, no key, no service). States: `long`, `load`, `icons` (new rows without their icons), `end`, `silent`, `cut` (the
//! service fell silent after some files), `none`, `text`, `low` (a low screen).

use super::*;

pub(crate) unsafe fn run(args: &[String]) {
    let get = |k: &str| args.iter().find_map(|a| a.strip_prefix(k));
    let (Some(out), state) = (args.first(), get("state=").unwrap_or("long")) else { return };
    // the language and the look are written to a scratch folder, never to the user's settings
    std::env::set_var("ProgramData", std::env::temp_dir().join("rs-launcher-render"));
    winrust_common::set_lang(winrust_common::Lang::parse(get("lang=").unwrap_or("en")));
    winrust_common::style::set_light(args.iter().any(|a| a == "light"));
    let mut token = 0;
    let input = GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() };
    GdiplusStartup(&mut token, &input, null_mut());

    let (query, n, doing, more) = match state {
        "load" => ("plan", 12, Doing::Paging, true),
        "end" => ("plan", 12, Doing::Done, false),
        "cut" => ("plan", 12, Doing::Silent, true),
        "silent" => ("plan", 0, Doing::Silent, false),
        "none" => ("qwerty", 0, Doing::Done, false),
        "text" => ("text: plan", 3, Doing::Reading, false),
        _ => ("plan", 12, Doing::Done, true),
    };
    let files = ["Documents\\Plan 2027.docx", "Documents\\plan.md", "Documents\\Plans.xlsx", "Projects\\WinRust\\docs\\design-specs\\port-plan-v0.8.8.md", "Documents\\Finance\\Plan budget.xlsx", "Downloads\\floorplan-01.png",
        "Downloads\\House floorplan.pdf", "Projects\\duet\\sprint-plan.md", "Documents\\Travel\\Plan trip October.docx", "Projects\\WinRust\\plugins\\rust-search\\src\\query\\planner\\planner.rs", "Projects\\WinRust\\release-plan.toml",
        "Archive\\2024\\Courses\\Materials for the second semester\\Presentations and handouts\\Week 07\\Drafts\\lesson-plan.pptx"];
    st(|s| {
        s.scale = get("scale=").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        s.fit = if state == "low" { 4 } else { MAX_ROWS };
        s.text = query.encode_utf16().collect();
        s.results = files.iter().take(n).map(|f| format!(r"C:\Users\Alice\{f}")).collect();
        s.doing = doing;
        s.more = if more { vec![('C', String::new())] } else { vec![] };
        if matches!(state, "load" | "end" | "cut" | "icons") {
            (s.sel, s.top) = (n - 1, n - s.fit);
        }
        s.sel_f = (s.sel - s.top) as f32;
        s.height = target_height(s);
        // the generic icon of each kind of file; the last three are not there yet in `icons`
        for (i, p) in s.results.iter().enumerate().filter(|(i, _)| state != "icons" || i + 3 < n) {
            let mut fi: SHFILEINFOW = zeroed();
            SHGetFileInfoW(wide(p).as_ptr(), 0x80, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES);
            s.icons.insert(s.results[i].clone(), fi.hIcon as isize);
        }
    });
    make_fonts();
    let (w, h) = st(|s| ((W as f32 * s.scale) as i32, s.height.round() as i32));
    let screen = GetDC(null_mut());
    let mem = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, h);
    let old = SelectObject(mem, bmp);
    draw(mem, w, h, &view());
    SelectObject(mem, old);
    use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromHBITMAP, GdipSaveImageToFile, GpBitmap};
    let mut img: *mut GpBitmap = null_mut();
    GdipCreateBitmapFromHBITMAP(bmp, null_mut(), &mut img);
    let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e); // GDI+'s PNG encoder
    let ok = GdipSaveImageToFile(img as _, wide(out).as_ptr(), &png, null());
    DeleteObject(bmp);
    DeleteDC(mem);
    ReleaseDC(null_mut(), screen);
    std::process::exit(ok);
}
