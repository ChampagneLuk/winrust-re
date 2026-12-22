//! topbar: the blur behind the glass bar, drawn by the system's own compositor (Windows.UI.Composition: no GPU library of
//! ours, no frame of ours). A window gets one visual that fills it, painted with what DWM shows behind the window, blurred
//! and saturated by the design's numbers.
//!
//! The older way, DWM's accent policy (`SetWindowCompositionAttribute`), says yes on Windows build 28000 and draws black.
use super::*;
use i18n::style::GlassDensity;
use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl},
    System::DispatcherQueueController,
    UI::Composition::{CompositionEffectSourceParameter, Compositor, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG},
        System::WinRT::{
            Composition::ICompositorDesktopInterop,
            CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
            Graphics::Direct2D::{GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl},
        },
    },
    core::{GUID, HSTRING, Interface, PCWSTR, Result, implement},
};

/// The design's `backdrop-filter`: the blur's deviation in pixels and the saturation. (DWM hands over a picture that is
/// already soft, so "Clear" is as clear as the system lets it be.)
pub(crate) fn filter(density: GlassDensity) -> (f32, f32) {
    match density {
        GlassDensity::Clear => (8.0, 1.4),
        GlassDensity::Regular => (24.0, 1.5),
        GlassDensity::Frosted => (48.0, 1.3),
    }
}

/// Direct2D's effects by their ids (d2d1effects.h).
const GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);
const SATURATION: GUID = GUID::from_u128(0x5cb2d9cf_327d_459f_a0ce_40c0b2086bf7);

/// A Direct2D effect described to the compositor, which draws it itself.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    props: Vec<IPropertyValue>,
    source: IGraphicsEffectSource,
    name: RefCell<HSTRING>,
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> Result<()> {
        self.name.replace(name.clone());
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into()) // nothing of ours is animated by name
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.props.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        self.props.get(i as usize).cloned().ok_or_else(|| E_BOUNDS.into())
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        if i == 0 { Ok(self.source.clone()) } else { Err(E_BOUNDS.into()) }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// What one window shows: the target holds the visual on the window until it is dropped.
struct Backdrop {
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
}

thread_local! {
    /// The compositor of the bar's thread and the queue it needs, made with the first glass bar and kept.
    static COMPOSITOR: RefCell<Option<(DispatcherQueueController, Compositor)>> = const { RefCell::new(None) };
    static SHOWN: RefCell<HashMap<isize, Backdrop>> = RefCell::new(HashMap::new());
}

fn compositor() -> Result<Compositor> {
    COMPOSITOR.with_borrow_mut(|c| {
        if let Some((_, c)) = c {
            return Ok(c.clone());
        }
        // SAFETY: plain call; the thread has its COM apartment and runs a message loop, which is all the queue needs.
        let queue = unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE }) }?;
        let new = Compositor::new()?;
        *c = Some((queue, new.clone()));
        Ok(new)
    })
}

fn paint(c: &Compositor, visual: &SpriteVisual, density: GlassDensity) -> Result<()> {
    let (blur, saturation) = filter(density);
    let behind = HSTRING::from("behind");
    let single = |v: f32| PropertyValue::CreateSingle(v)?.cast::<IPropertyValue>();
    let word = |v: u32| PropertyValue::CreateUInt32(v)?.cast::<IPropertyValue>();
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(&behind)?.cast()?;
    let vivid: IGraphicsEffectSource = Effect { id: SATURATION, props: vec![single(saturation)?], source, name: RefCell::default() }.into();
    // the deviation, "balanced", and a hard border: the edge of the bar is not faded towards nothing
    let soft: IGraphicsEffect = Effect { id: GAUSSIAN_BLUR, props: vec![single(blur)?, word(1)?, word(1)?], source: vivid, name: RefCell::default() }.into();
    let brush = c.CreateEffectFactory(&soft)?.CreateBrush()?;
    brush.SetSourceParameter(&behind, &c.CreateHostBackdropBrush()?)?;
    visual.SetBrush(&brush)
}

/// Shows the blur of `density` in window `h` (one without a redirection bitmap), or changes the one it has.
pub(crate) fn show(h: HWND, density: GlassDensity) -> Result<()> {
    let c = compositor()?;
    if let Some(done) = SHOWN.with_borrow(|s| s.get(&(h as isize)).map(|b| paint(&c, &b.visual, density))) {
        return done;
    }
    allow(h);
    // SAFETY: a window of this thread.
    let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(whwnd(h), false) }?;
    let visual = c.CreateSpriteVisual()?;
    visual.SetRelativeSizeAdjustment(windows_numerics::Vector2 { X: 1.0, Y: 1.0 })?;
    paint(&c, &visual, density)?;
    target.SetRoot(&visual)?;
    SHOWN.with_borrow_mut(|s| s.insert(h as isize, Backdrop { _target: target, visual }));
    Ok(())
}

/// Before the window `h` is destroyed.
pub(crate) fn forget(h: HWND) {
    let gone = SHOWN.with_borrow_mut(|s| s.remove(&(h as isize)));
    drop(gone); // outside the borrow: letting go of a target may run code of ours
}

/// Lets the window ask for what is behind it: an attribute of Windows 11, the accent policy's state for the same on Windows 10.
fn allow(h: HWND) {
    let on = 1i32;
    // SAFETY: a window of ours, a value that outlives the call.
    unsafe {
        if windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, 17 /* DWMWA_USE_HOSTBACKDROPBRUSH */, (&raw const on).cast(), 4) < 0 {
            glass::accent(h, 5 /* ACCENT_ENABLE_HOSTBACKDROP */);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_is_the_designs() {
        assert_eq!([GlassDensity::Clear, GlassDensity::Regular, GlassDensity::Frosted].map(filter), [(8.0, 1.4), (24.0, 1.5), (48.0, 1.3)]);
    }

    /// The compositor takes our description of the effect, for every density and again for the same window (the window is never shown).
    #[test]
    fn the_system_takes_the_effect() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED, wide("Static").as_ptr(), null(), WS_POPUP, 0, 0, 64, 64, null_mut(), null_mut(), null_mut(), null());
            assert!(!h.is_null());
            for d in [GlassDensity::Regular, GlassDensity::Clear, GlassDensity::Frosted] {
                show(h, d).unwrap();
            }
            assert_eq!(SHOWN.with_borrow(|s| s.len()), 1);
            forget(h);
            assert_eq!(SHOWN.with_borrow(|s| s.len()), 0);
            DestroyWindow(h);
        }
    }
}
