//! What the interface takes over from the desktop. Light and dark it learns from the webview itself.

use std::{sync::mpsc, thread, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use zbus::zvariant::OwnedValue;

use super::portal::Settings;

const KEY: &str = "accent-color";
/// The window does not wait longer for the color. It follows a moment later then.
const PATIENCE: Duration = Duration::from_millis(250);
/// How light the color has to be to stand out from a dark background, and how dark from a light one. The same values as
/// in GNOME.
const LIGHTNESS: (f64, f64) = (0.85, 0.5);

/// Two shades of the accent color of the desktop, as `#rrggbb`: for a dark and for a light background.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Accent {
    dark: String,
    light: String,
}

/// Lightness and the two color axes of Oklab, in which equal steps look equal.
fn to_oklab(color: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = color.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_994_0 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn from_oklab([l, a, b]: [f64; 3]) -> [f64; 3] {
    let long = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let medium = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let short = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short,
        -1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short,
        -0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701_0 * short,
    ]
    .map(|c| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 })
}

fn shades(color: [f64; 3]) -> Accent {
    let [l, a, b] = to_oklab(color);
    let text = |l: f64| {
        let [r, g, b] = from_oklab([l, a, b]).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    Accent {
        dark: text(l.max(LIGHTNESS.0)),
        light: text(l.min(LIGHTNESS.1)),
    }
}

/// Values outside of 0 to 1 mean that no color is set.
fn understand(value: OwnedValue) -> Option<Accent> {
    let (r, g, b) = <(f64, f64, f64)>::try_from(value).ok()?;
    [r, g, b].iter().all(|c| (0.0..=1.0).contains(c)).then(|| shades([r, g, b]))
}

pub fn accent() -> Option<Accent> {
    let (answer, answered) = mpsc::channel();
    thread::spawn(move || answer.send(Settings::open().ok().and_then(|settings| settings.read(KEY)).and_then(understand)));
    answered.recv_timeout(PATIENCE).ok().flatten()
}

/// Tells the interface about a new accent color as soon as it is chosen in the settings of the desktop.
pub fn follow_accent(app: AppHandle) {
    thread::spawn(move || {
        let settings = Settings::open()?;
        if let Some(accent) = settings.read(KEY).and_then(understand) {
            let _ = app.emit("accent", accent);
        }
        settings.watch(KEY, |value| drop(app.emit("accent", understand(value))))
    });
}

/// There is nothing that shines through windows here.
pub fn mica() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_way_there_and_back() {
        for color in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.208, 0.518, 0.894], [0.914, 0.329, 0.125]] {
            let back = from_oklab(to_oklab(color));
            assert!(color.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-3), "{color:?} {back:?}");
        }
    }

    #[test]
    fn shades_stand_out() {
        // The blue of GNOME. Its own shades for text are #81d0ff and #0461be.
        let Accent { dark, light } = shades([0x35, 0x84, 0xe4].map(|c| f64::from(c) / 255.0));
        assert_eq!((dark.as_str(), light.as_str()), ("#81d0ff", "#0461be"));
    }
}
