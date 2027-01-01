//! Measuring goes on after the window was closed, if the user wants that. The window with its web view is really gone
//! then, which saves most of the memory. An icon next to the clock brings it back, and only then it is there.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use glowping_core::{Level, Seen};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::{measure::Measure, settings::Settings, store::Store, system, toast, window};

const TRAY: &str = "glowping";

#[derive(Default)]
pub struct Background(AtomicBool);

pub fn active(app: &AppHandle) -> bool {
    app.state::<Background>().0.load(Ordering::Relaxed)
}

fn say(app: &AppHandle, key: &str) -> String {
    app.state::<Arc<Settings>>().texts().plain(&format!("core.background.{key}"))
}

/// The window is being closed while something is measured. Without an icon Glowping still goes on; starting it again
/// brings the window back in any case.
pub fn enter(app: &AppHandle) {
    app.state::<Background>().0.store(true, Ordering::Relaxed);
    let first = app.state::<Arc<Settings>>().explain_background();
    if system::shows_icons() {
        let _ = show_icon(app);
        if first {
            let _ = toast::show(app, &say(app, "title"), &say(app, "text"), TRAY, None, true);
        }
    } else {
        let _ = toast::stand_in(app, &say(app, "title"), &say(app, "again"), TRAY, &say(app, "open"), &say(app, "quit"));
    }
    // By then the window is really gone.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(3));
        system::give_back_memory();
    });
}

pub fn leave(app: &AppHandle) {
    app.state::<Background>().0.store(false, Ordering::Relaxed);
    app.remove_tray_by_id(TRAY);
    toast::take_back(TRAY);
}

fn show_icon(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", say(app, "open"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", say(app, "quit"), true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Glowping")
        // What KDE calls it in its list of icons.
        .title("Glowping")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::come_back(app, window::Wish::default()),
            "quit" => quit_all(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::come_back(tray.app_handle(), window::Wish::default());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(drop)
}

/// Ends all measurements, with their results in the history.
pub fn finish_all(app: &AppHandle) {
    let store = app.state::<Store>();
    for (host, average, loss) in app.state::<Measure>().stop_all() {
        store.remember(&host, average, loss);
    }
    leave(app);
}

pub fn quit_all(app: &AppHandle) {
    finish_all(app);
    app.exit(0);
}

/// Icon and hint follow the measurements: with a red or yellow dot if something is wrong.
pub fn reflect(app: &AppHandle, all: &[Seen]) {
    let Some(tray) = app.tray_by_id(TRAY) else { return };
    let worst = all.iter().max_by_key(|seen| seen.statement.level);
    let level = worst.map_or(Level::Good, |seen| seen.statement.level);
    let state = worst.filter(|_| level >= Level::Warn).map_or_else(
        || match all {
            [only] => only.host.clone(),
            _ => app.state::<Arc<Settings>>().texts().say("ui.targets", &[("n", &all.len())]),
        },
        |seen| seen.statement.title.clone(),
    );
    // Under Linux the name of the program stands above it anyway.
    let hint = if cfg!(windows) { format!("Glowping\n{state}") } else { state };
    let _ = tray.set_tooltip(Some(hint));
    if let Some(icon) = app.default_window_icon() {
        let _ = tray.set_icon(Some(with_dot(icon, level)));
    }
}

/// A dot in the lower right corner, with a gap around it so that it stands out.
fn with_dot<'a>(icon: &'a Image<'a>, level: Level) -> Image<'a> {
    let color = match level {
        Level::Bad => [0xe8, 0x3b, 0x3b],
        Level::Warn => [0xf7, 0xc0, 0x2b],
        _ => return icon.clone(),
    };
    let (width, height) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let size = f64::from(width.min(height));
    let (radius, gap) = (size * 0.24, size * 0.07);
    let middle = (f64::from(width) - radius, f64::from(height) - radius);
    for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % width) as f64 + 0.5, (i as u32 / width) as f64 + 0.5);
        let distance = (x - middle.0).hypot(y - middle.1);
        if distance <= radius {
            pixel.copy_from_slice(&[color[0], color[1], color[2], 255]);
        } else if distance <= radius + gap {
            pixel[3] = 0;
        }
    }
    Image::new_owned(rgba, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_trouble_with_a_dot() {
        let plain = Image::new_owned(vec![10; 32 * 32 * 4], 32, 32);
        assert_eq!(with_dot(&plain, Level::Good).rgba(), plain.rgba());
        let marked = with_dot(&plain, Level::Bad);
        let at = |x: usize, y: usize| &marked.rgba()[(y * 32 + x) * 4..][..4];
        assert_eq!((at(2, 2), at(24, 24)), (&[10, 10, 10, 10][..], &[0xe8, 0x3b, 0x3b, 255][..]));
    }
}
