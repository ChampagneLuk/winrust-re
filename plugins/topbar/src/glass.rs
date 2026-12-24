//! topbar: the glass material of the bar (the design's "Glass dock (Oxid)"): whether the bar is glass or solid now and why
//! (pure, tested), the thin probing of the machine around that, and the window that blurs.
//!
//! The blur is the system's, not ours: a window of its own right under the bar, exactly as large as the bar and cut to its
//! rounded shape, filled by the system's compositor with what is behind it (`backdrop`). It holds nothing of ours; the bar paints the tint, the sheen and the lit edge in its own window above it.
//!
//! Why a third window and not the blur in the bar's own: the bar's window is larger than the bar. The strip above a bottom
//! bar, where hovered icons jump, is part of it; its click region grows a column over every lifted icon and is dropped whole
//! while the theme morphs; and the window fades in as one. The blur fills whatever the window is, so the blur would stand
//! in boxes over the icons and at full strength under a bar that is still fading. A window that is the bar and nothing else
//! needs none of that care, and a solid bar simply hides it.
//!
//! Nothing here runs by itself: no timer and no frame. The window is moved from `frame::redraw`, when the bar was painted
//! anyway, and the machine is asked again only when Windows says something changed (`probe`). If anything about the blur
//! fails, the bar is solid: it never counts on a blur it did not get.
use super::*;
use i18n::style::{DOCK_LIFT, GLASS, GLASS_BATTERY, GLASS_RIM, GlassDensity};

/// Why the glass is solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Why {
    /// A remote session has no backdrop (the settings page says "Glass is unavailable").
    Remote,
    /// Windows' transparency effects are switched off.
    NoTransparency,
    /// The system refused the blur.
    Refused,
    /// On battery, with "No blur on battery".
    Battery,
}

/// What the bar is made of now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Material {
    /// The glass is switched off: the bar of its colour and opacity.
    Off,
    Glass,
    /// The shape of the glass, filled.
    Solid(Why),
}

/// Glass or solid, and why. What cannot change while the session lasts comes first, the battery last: the reason is what the
/// settings page shows, and "on battery" is the only one the user can do something about there.
pub(crate) fn material(on: bool, save_on_battery: bool, on_battery: bool, remote: bool, transparency: bool, backdrop_ok: bool) -> Material {
    match () {
        () if !on => Material::Off,
        () if remote => Material::Solid(Why::Remote),
        () if !transparency => Material::Solid(Why::NoTransparency),
        () if !backdrop_ok => Material::Solid(Why::Refused),
        () if save_on_battery && on_battery => Material::Solid(Why::Battery),
        () => Material::Glass,
    }
}

thread_local! {
    /// What the machine said when it was last asked: (a remote session, transparency effects are on). `None`: not asked yet.
    static ENV: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
    /// The system refused the blur since the machine was last asked.
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}

unsafe fn read() -> (bool, bool) {
    // a missing value is Windows' default: the effects are on
    (GetSystemMetrics(SM_REMOTESESSION) != 0, winrust_common::reg::get_dword(i18n::style::PERSONALIZE, "EnableTransparency") != Some(0))
}

/// Windows said something changed (colours and transparency, the displays, the session): the machine is asked again, a blur
/// that was refused is tried once more, and a glass bar is painted again.
pub(crate) unsafe fn probe() {
    ENV.set(Some(read()));
    REFUSED.set(false);
    if GLASS.get() {
        bars::invalidate_all();
    }
}

/// What the bar is made of now, with the reason when it is solid (for the settings page too).
pub(crate) unsafe fn now() -> Material {
    let (remote, transparency) = ENV.get().unwrap_or_else(|| {
        let e = read();
        ENV.set(Some(e));
        e
    });
    let (pct, ac) = BAT.get();
    material(GLASS.get(), GLASS_BATTERY.get(), pct >= 0 && !ac, remote, transparency, !REFUSED.get())
}

/// The glass of a card that opens over the bar and blurs what is behind it by itself (the compact Start): the bar's density and
/// tint. `None` while the bar is not of glass, or is solid for now.
pub(crate) unsafe fn sheet() -> Option<barui::Glass> {
    (now() == Material::Glass).then(|| barui::Glass { density: i18n::style::glass_density(), tint: i18n::style::glass_tint(), rim: GLASS_RIM.get(), ..Default::default() })
}

/// The glass a frame of `bar` draws (`None`: off). The blur is made sure of here, before the frame counts on it: a bar whose
/// blur the system refuses is solid in this very frame.
pub(crate) unsafe fn view(bar: &bars::BarCx) -> Option<barui::Glass> {
    let material = now();
    if material == Material::Off {
        return None;
    }
    let density = i18n::style::glass_density();
    let solid = material != Material::Glass || !backdrop(bar, density);
    let field = i18n::style::dock_search() == i18n::style::DockSearch::Field;
    Some(barui::Glass { density, tint: i18n::style::glass_tint(), rim: GLASS_RIM.get(), solid, icon: i18n::style::dock_icon(), lift: DOCK_LIFT.get(), field })
}

/// Makes sure `bar` has its blurring window with the blur this density wants. False when the system does not give it: the
/// window is taken down and the glass is solid until the machine is asked again.
unsafe fn backdrop(bar: &bars::BarCx, density: GlassDensity) -> bool {
    let want = density as u32 + 1; // 0: none yet
    let (mut h, have) = bar.glass.get();
    if !h.is_null() && have == want {
        return true;
    }
    if h.is_null() {
        h = create();
    }
    if !h.is_null() && crate::backdrop::show(h, density).is_ok() {
        bar.glass.set((h, want));
        return true;
    }
    bar.glass.set((h, 0));
    destroy(bar);
    REFUSED.set(true);
    false
}
/// The window that blurs: never a redirection bitmap (there is nothing of ours in it), and the mouse goes through it like
/// through the shadow.
unsafe fn create() -> HWND {
    let hi = GetModuleHandleW(null());
    let class = wide("topbar_glass");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_LAYERED, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
    if !h.is_null() {
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        let on = 1u32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, 12 /* DWMWA_EXCLUDED_FROM_PEEK */, std::ptr::from_ref(&on).cast(), 4);
    }
    h
}

/// `SetWindowCompositionAttribute(h, WCA_ACCENT_POLICY)`: user32 exports it without a header, so it is looked up by name, and
/// a Windows without it is one that refuses.
pub(crate) unsafe fn accent(h: HWND, state: u32) -> bool {
    #[repr(C)]
    struct Attr {
        attr: u32,
        data: *const core::ffi::c_void,
        size: usize,
    }
    let user = GetModuleHandleW(wide("user32.dll").as_ptr());
    let Some(f) = windows_sys::Win32::System::LibraryLoader::GetProcAddress(user, c"SetWindowCompositionAttribute".as_ptr().cast()) else { return false };
    let set: unsafe extern "system" fn(HWND, *const Attr) -> i32 = std::mem::transmute(f);
    // AccentState, AccentFlags (2: the gradient colour counts), GradientColor (AABBGGRR: next to nothing, but acrylic shows
    // nothing at all with an alpha of 0), AnimationId
    let policy = [state, 2, 0x0100_0000, 0];
    set(h, &Attr { attr: 19 /* WCA_ACCENT_POLICY */, data: policy.as_ptr().cast(), size: size_of_val(&policy) }) != 0
}

/// Puts the blur under the frame `bar` has just shown, or takes it away: while the bar is solid, gone, or still fading in
/// (the blur has no opacity to follow it with).
pub(crate) unsafe fn place(bar: &bars::BarCx, p: &barui::Placement) {
    let (h, _) = bar.glass.get();
    if h.is_null() {
        return;
    }
    let Some(r) = p.glass.filter(|_| !p.gone && p.alpha == 255) else {
        if IsWindowVisible(h) != 0 {
            ShowWindow(h, SW_HIDE);
        }
        return;
    };
    let (x, y, w, hh) = p.bar;
    // right under the bar (and over its shadow, whose middle is cut out anyway), as large as the bar itself
    SetWindowPos(h, bar.hwnd, x, y, w, hh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    ui::gfx::shape(whwnd(h), Some(&[cut(w, hh, r)]));
}

/// The shape of the blurring window, `w` x `h` with corners of `r`: the bar's own. (`gfx::shape` makes a rounded part a pixel
/// wider on every side, for windows that draw a smooth edge; this one draws nothing, so it asks for a pixel less.)
fn cut(w: i32, h: i32, r: i32) -> ui::gfx::Rgn {
    if r > 0 { ui::gfx::Rgn { x: 1, y: 1, w: w - 2, h: h - 2, r: r - 1 } } else { ui::gfx::Rgn { x: 0, y: 0, w, h, r: 0 } }
}

/// The bar's blurring window goes (with the bar, or because the system refused it).
pub(crate) unsafe fn destroy(bar: &bars::BarCx) {
    let (h, _) = bar.glass.replace((null_mut(), 0));
    if !h.is_null() {
        crate::backdrop::forget(h);
        DestroyWindow(h);
        ui::gfx::forget_window(whwnd(h)); // its shape is remembered by the handle's value, which is handed out again
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_glass_only_when_nothing_stands_in_the_way_and_says_why_when_it_is_solid() {
        use Material::{Glass, Off, Solid};
        // (on, "no blur on battery", on battery, remote, transparency, the system gave the blur)
        assert_eq!(material(true, true, false, false, true, true), Glass);
        assert_eq!(material(true, false, true, false, true, true), Glass, "on battery, and the user does not mind");
        assert_eq!(material(true, true, true, false, true, true), Solid(Why::Battery));
        assert_eq!(material(true, true, false, true, true, true), Solid(Why::Remote));
        assert_eq!(material(true, true, false, false, false, true), Solid(Why::NoTransparency));
        assert_eq!(material(true, true, false, false, true, false), Solid(Why::Refused));
        // off is off whatever the machine says: the bar it always was
        for bits in 0..32u8 {
            let b = |i: u8| bits & (1 << i) != 0;
            assert_eq!(material(false, b(0), b(1), b(2), b(3), b(4)), Off);
        }
        // several reasons at once: what the session cannot change is named before the battery
        assert_eq!(material(true, true, true, true, false, false), Solid(Why::Remote));
        assert_eq!(material(true, true, true, false, false, false), Solid(Why::NoTransparency));
        assert_eq!(material(true, true, true, false, true, false), Solid(Why::Refused));
    }

    #[test]
    fn the_blurring_window_is_cut_to_the_bar_itself() {
        // the flat bar: the whole rectangle
        assert_eq!(cut(1440, 54, 0), ui::gfx::Rgn { x: 0, y: 0, w: 1440, h: 54, r: 0 });
        // a rounded one: `gfx::shape` adds its pixel back on every side, and to the corner
        assert_eq!(cut(900, 64, 27), ui::gfx::Rgn { x: 1, y: 1, w: 898, h: 62, r: 26 });
    }
}
