//! What was copied, for the menu of the text fields. egui can be asked for it, too, but eframe answers only in the main window.

use std::sync::Arc;

use eframe::egui::{ColorImage, Event};

/// What the keys for pasting would do now: the text that was copied, or else the picture.
pub fn read() -> Option<Event> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    if let Some(text) = clipboard.get_text().ok().filter(|text| !text.is_empty()) {
        return Some(Event::Paste(text.replace("\r\n", "\n")));
    }
    let picture = clipboard.get_image().ok()?;
    Some(Event::PasteImage(Arc::new(ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.bytes))))
}
