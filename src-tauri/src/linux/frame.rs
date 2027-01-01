//! The frame of the window. GTK draws the shadow and lets the edges be pulled; the page rounds the corners itself.

use std::{
    cell::Cell,
    rc::Rc,
    sync::{Mutex, Once, OnceLock, PoisonError},
    time::Duration,
};

use glowping_shared::settings::Mode;
use gtk::{
    gdk,
    gdk::WindowState,
    glib::{translate::ToGlibPtr, SignalHandlerId},
    prelude::*,
};
use tauri::{window::Color, AppHandle, LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow, WebviewWindowBuilder, Wry};

use webkit2gtk::{CacheModel, WebContextExt, WebViewExt};

use super::{desktop, kwin};
use crate::window::{self, Buttons};

/// As `--titlebar-height` in `theme.css`.
const TITLE: f64 = 44.0;
/// By then a window has the size it was told to have.
const SETTLED: Duration = Duration::from_millis(1500);
/// Right mouse button.
const RIGHT: u32 = 3;

/// Rounds the shadow like the page (`--radius-window` in `app.css`). The window itself paints nothing behind the page.
const STYLE: &str = "
window.glowping { background: none; }
window.glowping:not(.maximized):not(.fullscreen):not(.tiled):not(.tiled-top):not(.tiled-right):not(.tiled-bottom):not(.tiled-left) decoration {
  border-radius: 12px;
}";

/// As the desktop wants them, which is asked only once: later windows are not opened on the main thread.
pub fn buttons() -> Buttons {
    static KNOWN: OnceLock<Buttons> = OnceLock::new();
    let ask = || {
        let settings = gtk::is_initialized_main_thread().then(gtk::Settings::default).flatten();
        arrange(settings.and_then(|settings| settings.gtk_decoration_layout()).as_deref().unwrap_or_default())
    };
    KNOWN.get_or_init(ask).clone()
}

/// Understands `icon:minimize,maximize,close`, with the left side before the colon.
fn arrange(layout: &str) -> Buttons {
    let pick = |side: &str| {
        let names = side
            .split(',')
            .filter_map(|name| ["minimize", "maximize", "close"].into_iter().find(|known| *known == name.trim()));
        names.collect::<Vec<_>>()
    };
    let (left, right) = layout.split_once(':').unwrap_or_default();
    let buttons = Buttons {
        left: pick(left),
        right: pick(right),
    };
    if buttons.left.is_empty() && buttons.right.is_empty() {
        return Buttons::default();
    }
    buttons
}

fn add_style(frame: &gtk::ApplicationWindow) {
    static ONCE: Once = Once::new();
    frame.style_context().add_class("glowping");
    ONCE.call_once(|| {
        let style = gtk::CssProvider::new();
        if let (Ok(()), Some(screen)) = (style.load_from_data(STYLE.as_bytes()), gdk::Screen::default()) {
            gtk::StyleContext::add_provider_for_screen(&screen, &style, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    });
}

pub fn dress<'a>(builder: WebviewWindowBuilder<'a, Wry, AppHandle>, _: Option<Mode>) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    builder.transparent(true).background_color(Color(0, 0, 0, 0))
}

#[derive(Clone, Copy)]
pub struct Frame;

impl Frame {
    /// Must be called on the thread of the window.
    pub fn attach(window: &WebviewWindow) -> Option<Self> {
        let frame = window.gtk_window().ok()?;
        // With an empty title bar of its own, GTK draws a frame but leaves everything inside to us.
        if frame.titlebar().is_none() {
            frame.set_titlebar(Some(&gtk::EventBox::new()));
        }
        frame.set_decorated(true);
        add_style(&frame);
        // At the edges of the screen there is nothing to round.
        let page = window.clone();
        frame.connect_window_state_event(move |_, event| {
            let square = event.new_window_state().intersects(WindowState::MAXIMIZED | WindowState::FULLSCREEN | WindowState::TILED);
            let _ = page.eval(format!("document.documentElement.toggleAttribute('data-square', {square})"));
            gtk::glib::Propagation::Proceed
        });
        let page = window.clone();
        let _ = window.with_webview(move |view| {
            // There is only one page, so nothing has to be kept for going back.
            if let Some(context) = view.inner().context() {
                context.set_cache_model(CacheModel::DocumentViewer);
            }
            view.inner().connect_button_press_event(move |_, event| {
                let (_, y) = event.position();
                let ours = window::small(&page) || y < TITLE;
                // The menu of the desktop: under Wayland it is the only way for some things, such as staying on top.
                let show = || {
                    let inner = page.gtk_window().ok()?.window()?;
                    Some(inner.show_window_menu(&mut gdk::Event::clone(event)))
                };
                if event.button() == RIGHT && ours && show() == Some(true) {
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        });
        Some(Self)
    }

    pub fn hide(self) {}

    pub fn place(self, _: f64) {}
}

/// Without the shadow, which GTK draws within the window. Must be called on the thread of the window.
pub fn inner_size(window: &WebviewWindow) -> tauri::Result<PhysicalSize<u32>> {
    let (width, height) = window.gtk_window()?.size();
    Ok(LogicalSize::new(width, height).to_physical(window.scale_factor()?))
}

/// The same place that `set_position` takes, without the shadow. Wayland keeps it to itself and says zero.
pub fn outer_position(window: &WebviewWindow) -> tauri::Result<PhysicalPosition<i32>> {
    let (x, y) = window.gtk_window()?.position();
    Ok(LogicalPosition::new(x, y).to_physical(window.scale_factor()?))
}

/// Moves the window and changes its size. Must be called on the thread of the window, or before it is shown.
pub fn place(window: &WebviewWindow, at: Option<PhysicalPosition<i32>>, size: PhysicalSize<u32>) -> tauri::Result<()> {
    window.set_size(size)?;
    let Some(at) = at else { return Ok(()) };
    window.set_position(at)?;
    // While the window is still large, the desktop does not let it go to a corner. So once more as soon as it has its size.
    let wanted = size.to_logical::<i32>(window.scale_factor()?);
    let (owner, window) = (window.clone(), window.clone());
    owner.clone().run_on_main_thread(move || {
        let Ok(frame) = owner.gtk_window() else { return };
        let handler: Rc<Cell<Option<SignalHandlerId>>> = Rc::default();
        let own = handler.clone();
        let id = frame.connect_configure_event(move |frame, _| {
            if frame.size() == (wanted.width, wanted.height) {
                if let Some(id) = own.take() {
                    frame.disconnect(id);
                    let _ = owner.set_position(at);
                }
            }
            false
        });
        handler.set(Some(id));
        // If that does not happen soon, the user may have moved it meanwhile.
        gtk::glib::timeout_add_local_once(SETTLED, move || {
            if let (Some(id), Ok(frame)) = (handler.take(), window.gtk_window()) {
                frame.disconnect(id);
            }
        });
    })
}

/// The smallest size, in logical pixels. GTK counts a part of the shadow as well when it limits a window, so the size is
/// that of the content. There is no largest one for the same reason.
pub fn limit(window: &WebviewWindow, least: (f64, f64), _most: Option<(f64, f64)>) -> tauri::Result<()> {
    let owner = window.clone();
    window.run_on_main_thread(move || {
        if let Ok(content) = owner.default_vbox() {
            content.set_size_request(least.0 as i32, least.1 as i32);
        }
    })
}

/// Returns whether the window really stays on top. Must be called on the thread of the window.
pub fn stay_on_top(window: &WebviewWindow, wanted: bool) -> bool {
    let _ = window.set_always_on_top(wanted);
    let wayland = window.gtk_window().is_ok_and(|window| window.display().backend().is_wayland());
    !wayland || (desktop("KDE") && kwin::keep_above(wanted))
}

static TOKEN: Mutex<Option<String>> = Mutex::new(None);

/// Keeps the permission to come to the front until it is needed a moment later.
pub fn remember_token(token: String) {
    *TOKEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(token);
}

/// Brings the window to the front and gives it the keyboard. Desktops only allow that if the user has just asked for it,
/// and the token proves it.
pub fn come_forward(window: &WebviewWindow) {
    let token = TOKEN.lock().unwrap_or_else(PoisonError::into_inner).take();
    let owner = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let (Some(token), Ok(frame)) = (token, owner.gtk_window()) {
            let display = frame.display();
            if display.backend().is_wayland() {
                // SAFETY: The display is one of Wayland, and GDK makes a copy of the terminated text.
                unsafe {
                    let display: *mut gdk::ffi::GdkDisplay = display.to_glib_none().0;
                    gdk_wayland_sys::gdk_wayland_display_set_startup_notification_id(display.cast(), token.to_glib_none().0);
                }
            } else {
                frame.set_startup_id(&token);
            }
        }
        let _ = owner.set_focus();
    });
}

/// The window is being closed for good. Newer webviews would keep the process of the page for the next one, and with it
/// most of the memory. Tests need it a moment longer to get to the next window.
pub fn let_go(window: &WebviewWindow) {
    let _ = window.with_webview(|view| {
        if !view.inner().is_controlled_by_automation() {
            view.inner().terminate_web_process();
        }
    });
}

/// Not possible here: the window is only shown once the page is ready.
pub fn cloak(_: &WebviewWindow, _: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_buttons_where_the_desktop_wants_them() {
        let all = Buttons::default();
        assert_eq!(arrange(":minimize,maximize,close"), all);
        assert_eq!(arrange("icon,menu:minimize,maximize,close"), all);
        assert_eq!((arrange(""), arrange("menu:"), arrange("nonsense")), (all.clone(), all.clone(), all));
        let only = |left: &[&'static str], right: &[&'static str]| Buttons {
            left: left.into(),
            right: right.into(),
        };
        assert_eq!(arrange("appmenu:close"), only(&[], &["close"]));
        assert_eq!(arrange("close, minimize:"), only(&["close", "minimize"], &[]));
    }
}
