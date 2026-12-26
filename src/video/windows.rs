//! The web view in a window of Windows, where it is a window inside the window. Its region leaves out what the lists around the card
//! cut off and what the App draws over it, like menus.
//!
//! Only compiled so far, never tried.

use eframe::egui::{Context, Rect};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, HRGN, RGN_DIFF, SetWindowRgn},
    UI::Input::KeyboardAndMouse::EnableWindow,
};
use wry::{
    WebView, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::HasWindowHandle,
};

use super::{Place, Tell, Video, page};

pub struct View {
    web: WebView,
    ctx: Context,
    place: Option<(Place, f32)>,
}

impl View {
    pub fn new(video: &Video, place: &Place, window: &impl HasWindowHandle, tell: Tell, _is_test: bool) -> Result<Self, String> {
        let ctx = tell.ctx.clone();
        let web = page::web_view(video, tell)?.build_as_child(window).map_err(|error| error.to_string())?;
        let mut view = Self { web, ctx, place: None };
        view.put(place);
        Ok(view)
    }

    pub fn put(&mut self, place: &Place) {
        let scale = self.ctx.pixels_per_point();
        let new = Some((place.clone(), scale));
        if self.place == new {
            return;
        }
        let pixels = |rect: Rect| [rect.left(), rect.top(), rect.right(), rect.bottom()].map(|side| (side * scale).round() as i32);
        let [x, y, right, bottom] = pixels(place.rect);
        let bounds = wry::Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(right - x, bottom - y).into() };
        if let Err(problem) = self.web.set_bounds(bounds) {
            eprintln!("the video stays where it is: {problem}");
        }
        let window: HWND = self.web.hwnd();
        let inside = |rect: Rect| pixels(rect.translate(-place.rect.min.to_vec2()));
        // SAFETY: the window belongs to the web view, and its region belongs to the system once it is set.
        unsafe {
            let [left, top, right, bottom] = inside(place.visible);
            let region: HRGN = CreateRectRgn(left, top, right.max(left), bottom.max(top));
            for (cover, radius) in &place.covers {
                let [left, top, right, bottom] = inside(*cover);
                let round = (radius * scale * 2.0) as i32;
                let hole = CreateRoundRectRgn(left, top, right + 1, bottom + 1, round, round);
                CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF);
                let _ = DeleteObject(hole.into());
            }
            SetWindowRgn(window, Some(region), true);
            // While a menu is open the mouse belongs to the App, so that a click on the video closes the menu.
            let _ = EnableWindow(window, place.covers.is_empty());
        }
        self.place = new;
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let _ = self.web.focus_parent();
    }
}
