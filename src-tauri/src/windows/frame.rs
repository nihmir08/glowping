//! The frame of the window and what lies behind it.

use glowping_shared::settings::Mode;
use tauri::{
    window::{Color, Effect, EffectsBuilder},
    AppHandle, LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow, WebviewWindowBuilder, Wry,
};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};

use super::appearance;
pub use super::snap::Snap as Frame;
use crate::window::{small, Buttons};

pub fn buttons() -> Buttons {
    Buttons::default()
}

/// Lets Windows paint the background if it can. `mode` is what the window should look like; `None` follows Windows.
pub fn dress<'a>(builder: WebviewWindowBuilder<'a, Wry, AppHandle>, mode: Option<Mode>) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    if appearance::mica() {
        // Without a color of its own the window would paint itself white, on top of Mica.
        return builder
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .effects(EffectsBuilder::new().effect(Effect::Mica).build());
    }
    builder.background_color(if mode.map_or_else(appearance::dark, |mode| mode == Mode::Dark) {
        Color(32, 32, 32, 255)
    } else {
        Color(243, 243, 243, 255)
    })
}

pub fn inner_size(window: &WebviewWindow) -> tauri::Result<PhysicalSize<u32>> {
    window.inner_size()
}

pub fn outer_position(window: &WebviewWindow) -> tauri::Result<PhysicalPosition<i32>> {
    window.outer_position()
}

/// Moves the window and changes its size. On its way to the small shape it has to take its size first, and otherwise its
/// place: the other way round Windows gets the size wrong, and the webview stays slow afterwards.
pub fn place(window: &WebviewWindow, at: Option<PhysicalPosition<i32>>, size: PhysicalSize<u32>) -> tauri::Result<()> {
    let shrinks = small(window);
    if shrinks {
        window.set_size(size)?;
    }
    if let Some(at) = at {
        window.set_position(at)?;
    }
    if !shrinks {
        window.set_size(size)?;
    }
    Ok(())
}

/// The smallest and the largest size, in logical pixels. The smallest must never be above the largest, not even in between.
pub fn limit(window: &WebviewWindow, least: (f64, f64), most: Option<(f64, f64)>) -> tauri::Result<()> {
    if most.is_none() {
        window.set_max_size(None::<LogicalSize<f64>>)?;
    }
    window.set_min_size(Some(LogicalSize::new(least.0, least.1)))?;
    if let Some(most) = most {
        window.set_max_size(Some(LogicalSize::new(most.0, most.1)))?;
    }
    Ok(())
}

/// Returns whether the window really stays on top.
pub fn stay_on_top(window: &WebviewWindow, wanted: bool) -> bool {
    window.set_always_on_top(wanted).is_ok()
}

/// Brings the window to the front and gives it the keyboard.
pub fn come_forward(window: &WebviewWindow) {
    let _ = window.set_focus();
}

/// The webview of Windows cleans up by itself.
pub fn let_go(_: &WebviewWindow) {}

/// A cloaked window counts as visible and is drawn, but does not appear on the screen.
pub fn cloak(window: &WebviewWindow, hidden: bool) -> bool {
    let Ok(hwnd) = window.hwnd() else {
        return false;
    };
    let value = i32::from(hidden);
    // SAFETY: The window belongs to this program; the value is passed with its real size.
    unsafe { DwmSetWindowAttribute(hwnd.0.cast(), DWMWA_CLOAK as u32, (&raw const value).cast(), size_of::<i32>() as u32) == 0 }
}
