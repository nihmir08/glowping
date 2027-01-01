//! The window in its two shapes: the full one, and a small one that stays on top of everything else.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
    },
    thread,
    time::Duration,
};

use glowping_core::Texts;
use serde::Serialize;
use serde_json::Value;
use tauri::{
    window::{Color, Effect, EffectsBuilder},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};

use crate::{
    appearance::{self, Accent},
    background,
    cli::Open,
    languages::Language,
    measure::{Measure, Started},
    settings::{Care, Settings, View},
    snap::Snap,
    store::{Place, Recent, Shape, Store},
    themes::{self, Look, Mode},
};

/// If the interface does not report by then, the window is shown anyway: rather an empty window than none.
const PATIENCE: Duration = Duration::from_secs(5);
/// The same when the window changes its shape.
const PATIENCE_SHAPE: Duration = Duration::from_secs(1);

const SMALLEST: (f64, f64) = (640.0, 420.0);
/// Height of a target in the small window and what its border adds, as in `Mini.svelte`.
const MINI_ROW: f64 = 52.0;
const MINI_BORDER: f64 = 8.0;
const MINI_ROWS: u32 = 8;
const MINI_WIDTH: f64 = 380.0;
const MINI_WIDTHS: (f64, f64) = (300.0, 640.0);
/// Distance to the corner of the screen at first.
const MINI_MARGIN: f64 = 16.0;

/// Whether the window is small right now.
#[derive(Default)]
pub struct Mini {
    active: AtomicBool,
    /// Where the full window was.
    full: Mutex<Option<Place>>,
    /// Whether the current window has been shown already.
    shown: Mutex<Arc<AtomicBool>>,
}

impl Mini {
    fn active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    fn shown(&self) -> MutexGuard<'_, Arc<AtomicBool>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn full(&self) -> MutexGuard<'_, Option<Place>> {
        self.full.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the interface needs for its first picture. It is already there when the page loads, without asking first.
#[derive(Serialize)]
struct Boot {
    version: &'static str,
    mica: bool,
    accent: Option<Accent>,
    recent: Vec<Recent>,
    texts: Spoken,
    /// What is set; `None` follows Windows.
    language: Option<String>,
    languages: Vec<Language>,
    view: View,
    care: Care,
    /// Whether the command works in terminals; `None` if this copy cannot offer it.
    terminal: Option<bool>,
    look: Look,
    theme: String,
    mode: Option<Mode>,
    /// Measurements that went on without a window.
    running: Vec<Started>,
    #[serde(flatten)]
    wish: Wish,
}

/// All texts of the window in one language.
#[derive(Serialize)]
pub struct Spoken {
    code: String,
    ui: Value,
}

impl From<Arc<Texts>> for Spoken {
    fn from(texts: Arc<Texts>) -> Self {
        Self {
            code: texts.code().into(),
            ui: texts.for_window().clone(),
        }
    }
}

/// What the window should show first.
#[derive(Clone, Default, Serialize)]
pub struct Wish {
    /// A target from the command line.
    pub open: Option<Open>,
    /// A measurement that is running already.
    pub focus: Option<u64>,
}

/// Blocks until the window is there. Except at the very beginning it must not be called on the main thread.
pub fn open(app: &AppHandle, wish: Wish) -> tauri::Result<()> {
    let store = app.state::<Store>();
    let settings = app.state::<Arc<Settings>>();
    let mica = appearance::mica();
    let look = themes::current(app);
    let boot = Boot {
        version: env!("CARGO_PKG_VERSION"),
        mica,
        accent: appearance::accent(),
        recent: store.recent(),
        texts: settings.texts().into(),
        languages: settings.languages(),
        language: settings.language(),
        view: settings.view(),
        care: settings.care(),
        terminal: crate::terminal::active(),
        look: look.clone(),
        theme: settings.theme(),
        mode: settings.mode(),
        running: app.state::<Measure>().running(),
        wish,
    };
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Glowping")
        .inner_size(1120.0, 720.0)
        .min_inner_size(SMALLEST.0, SMALLEST.1)
        .center()
        .decorations(false)
        .shadow(true)
        .visible(false)
        .theme(look.mode.map(Into::into))
        .initialization_script(format!("window.__GLOWPING__={}", serde_json::to_string(&boot)?));
    if let Some(dir) = crate::portable_dir() {
        builder = builder.data_directory(dir.join("webview"));
    }
    builder = if mica {
        // Without a color of its own the window would paint itself white, on top of Mica.
        builder
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .effects(EffectsBuilder::new().effect(Effect::Mica).build())
    } else {
        builder.background_color(if look.mode.map_or_else(appearance::dark, |mode| mode == Mode::Dark) {
            Color(32, 32, 32, 255)
        } else {
            Color(243, 243, 243, 255)
        })
    };
    let window = builder.build()?;
    if let Some(place) = store.place(Shape::Full) {
        restore(&window, place);
    }

    background::leave(app);
    let shown = Arc::new(AtomicBool::new(false));
    *app.state::<Mini>().shown() = shown.clone();

    let snap: Arc<OnceLock<Snap>> = Arc::default();
    let (given, owner) = (snap.clone(), window.clone());
    window.run_on_main_thread(move || {
        if let Some(snap) = Snap::attach(&owner) {
            let _ = given.set(snap);
        }
    })?;
    let watched = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) => {
            watched.state::<Measure>().sleep(watched.is_minimized().unwrap_or(false));
            if let (Some(snap), Ok(scale)) = (snap.get(), watched.scale_factor()) {
                if watched.state::<Mini>().active() {
                    snap.hide();
                } else {
                    snap.place(scale);
                }
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            if let Some(snap) = snap.get().filter(|_| !watched.state::<Mini>().active()) {
                snap.place(*scale_factor);
            }
        }
        WindowEvent::CloseRequested { .. } => {
            let (store, measure) = (watched.state::<Store>(), watched.state::<Measure>());
            if watched.state::<Arc<Settings>>().care().background && measure.detach() > 0 {
                background::enter(watched.app_handle());
            } else {
                for (host, average, loss) in measure.stop_all() {
                    store.remember(&host, average, loss);
                }
            }
            if watched.state::<Mini>().active() {
                keep_mini(&watched);
                if let Some(place) = watched.state::<Mini>().full().take() {
                    store.save_place(Shape::Full, place);
                }
                watched.state::<Mini>().active.store(false, Ordering::Relaxed);
            } else if let Some(place) = current(&watched, store.place(Shape::Full)) {
                store.save_place(Shape::Full, place);
            }
        }
        _ => {}
    });

    // Opened but cloaked, the page loads and draws as in a visible window. That way nobody sees it half finished.
    if cloak(&window, true) {
        window.show()?;
    }
    thread::spawn(move || {
        thread::sleep(PATIENCE);
        reveal_once(&window, &shown);
    });
    Ok(())
}

/// Someone wants to see the window: by starting the program again, or by clicking on its icon or on a message.
pub fn come_back(app: &AppHandle, wish: Wish) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit("wish", wish);
        let _ = window.unminimize();
        let _ = window.set_focus();
    } else {
        let app = app.clone();
        thread::spawn(move || drop(open(&app, wish)));
    }
}

/// Whoever is working with Glowping, or has its small window in view, sees trouble without a message.
pub fn in_sight(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        let small = app.state::<Mini>().active() && !window.is_minimized().unwrap_or(true);
        small || window.is_focused().unwrap_or(false)
    })
}

/// Shows the window once the picture is ready. Only the first time it also gets the keyboard: later that would take it
/// away from another program.
pub fn reveal(window: &WebviewWindow) {
    let shown = window.state::<Mini>().shown().clone();
    cloak(window, false);
    reveal_once(window, &shown);
}

fn reveal_once(window: &WebviewWindow, shown: &AtomicBool) {
    if !shown.swap(true, Ordering::Relaxed) {
        cloak(window, false);
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Makes the window small, with room for so many targets, and keeps it on top. It is hidden until the page has drawn
/// its new picture. If it is small already, only its height changes.
pub fn shrink(window: &WebviewWindow, rows: u32) -> tauri::Result<()> {
    let mini = window.state::<Mini>();
    let entering = !mini.active();
    if entering {
        veil(window);
        let maximized = window.is_maximized()?;
        if maximized {
            window.unmaximize()?;
        }
        let (at, size) = (window.outer_position()?, window.inner_size()?);
        let place = Place {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized,
        };
        *mini.full() = Some(place);
        mini.active.store(true, Ordering::Relaxed);
        window.set_maximizable(false)?;
        window.set_always_on_top(true)?;
    }

    let height = MINI_ROW * f64::from(rows.clamp(1, MINI_ROWS)) + MINI_BORDER;
    window.set_min_size(Some(LogicalSize::new(MINI_WIDTHS.0, height)))?;
    window.set_max_size(Some(LogicalSize::new(MINI_WIDTHS.1, height)))?;

    let scale = window.scale_factor()?;
    let known = window.state::<Store>().place(Shape::Mini).filter(|place| reachable(window, place));
    let (mut at, width) = if entering {
        (
            known.map(|place| (place.x, place.y)),
            known.map_or((MINI_WIDTH * scale).round() as u32, |place| place.width),
        )
    } else {
        let at = window.outer_position()?;
        (Some((at.x, at.y)), window.inner_size()?.width)
    };
    let size = PhysicalSize::new(width, (height * scale).round() as u32);
    if let Some(monitor) = window.current_monitor()?.filter(|_| at.is_none()) {
        let (area, margin) = (monitor.work_area(), (MINI_MARGIN * scale).round() as i32);
        let right = area.position.x + area.size.width as i32;
        let bottom = area.position.y + area.size.height as i32;
        at = Some((right - size.width as i32 - margin, bottom - size.height as i32 - margin));
    }
    window.set_size(size)?;
    if let Some((x, y)) = at {
        window.set_position(PhysicalPosition::new(x, above_the_edge(window, x, y, size)))?;
    }
    Ok(())
}

/// Brings the full window back to where it was.
pub fn expand(window: &WebviewWindow) -> tauri::Result<()> {
    let mini = window.state::<Mini>();
    if !mini.active() {
        return Ok(());
    }
    veil(window);
    keep_mini(window);
    mini.active.store(false, Ordering::Relaxed);
    window.set_always_on_top(false)?;
    window.set_maximizable(true)?;
    window.set_max_size(None::<LogicalSize<f64>>)?;
    window.set_min_size(Some(LogicalSize::new(SMALLEST.0, SMALLEST.1)))?;
    let place = mini.full().take();
    if let Some(place) = place {
        restore(window, place);
    }
    Ok(())
}

fn keep_mini(window: &WebviewWindow) {
    if let (Ok(at), Ok(size), Ok(false)) = (window.outer_position(), window.inner_size(), window.is_minimized()) {
        let place = Place {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized: false,
        };
        window.state::<Store>().save_place(Shape::Mini, place);
    }
}

/// With more targets the small window grows downwards. At the lower edge of the screen it moves up instead.
fn above_the_edge(window: &WebviewWindow, x: i32, y: i32, size: PhysicalSize<u32>) -> i32 {
    let middle = x + size.width as i32 / 2;
    let screen = window.available_monitors().unwrap_or_default().into_iter().find(|monitor| {
        let (at, size) = (monitor.position(), monitor.size());
        (at.x..at.x + size.width as i32).contains(&middle) && (at.y..at.y + size.height as i32).contains(&y)
    });
    let Some(area) = screen.map(|monitor| *monitor.work_area()) else { return y };
    y.min(area.position.y + area.size.height as i32 - size.height as i32).max(area.position.y)
}

/// Hides the window for the moment in which it changes its shape. `reveal` shows it again.
fn veil(window: &WebviewWindow) {
    if cloak(window, true) {
        let window = window.clone();
        thread::spawn(move || {
            thread::sleep(PATIENCE_SHAPE);
            cloak(&window, false);
        });
    }
}

/// A cloaked window counts as visible and is drawn, but does not appear on the screen.
fn cloak(window: &WebviewWindow, hidden: bool) -> bool {
    let Ok(hwnd) = window.hwnd() else {
        return false;
    };
    let value = i32::from(hidden);
    // SAFETY: The window belongs to this program; the value is passed with its real size.
    unsafe { DwmSetWindowAttribute(hwnd.0.cast(), DWMWA_CLOAK as u32, (&raw const value).cast(), size_of::<i32>() as u32) == 0 }
}

/// Is the middle of the title bar on a screen that is still there?
fn reachable(window: &WebviewWindow, place: &Place) -> bool {
    let grip = (place.x + place.width as i32 / 2, place.y + 16);
    window.available_monitors().unwrap_or_default().iter().any(|monitor| {
        let (at, size) = (monitor.position(), monitor.size());
        (at.x..at.x + size.width as i32).contains(&grip.0) && (at.y..at.y + size.height as i32).contains(&grip.1)
    })
}

/// Back to where it was, provided a screen is still there.
fn restore(window: &WebviewWindow, place: Place) {
    if reachable(window, &place) {
        let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
        let _ = window.set_size(PhysicalSize::new(place.width, place.height));
    }
    if place.maximized {
        let _ = window.maximize();
    }
}

fn current(window: &WebviewWindow, before: Option<Place>) -> Option<Place> {
    if window.is_minimized().ok()? {
        return None;
    }
    // The size of a maximized window says nothing about the size it returns to.
    if window.is_maximized().ok()? {
        return before.map(|place| Place { maximized: true, ..place });
    }
    let (at, size) = (window.outer_position().ok()?, window.inner_size().ok()?);
    Some(Place {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
        maximized: false,
    })
}
