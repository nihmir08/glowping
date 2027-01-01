//! Pictures for the clipboard. The webview of Linux only accepts text from the page.

use gtk::{gdk, gdk_pixbuf::Pixbuf};

/// Takes a PNG. Must be called on the main thread.
pub fn set_picture(png: &[u8]) -> bool {
    let Ok(picture) = Pixbuf::from_read(std::io::Cursor::new(png.to_vec())) else {
        return false;
    };
    gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_image(&picture);
    true
}
