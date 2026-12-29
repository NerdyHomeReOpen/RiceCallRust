//! The web view in a window of Windows, where it is a window inside the window. Its region leaves out what the lists around the card
//! cut off and what the App draws over it, like menus.

use eframe::egui::{Context, Rect};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, HRGN, RGN_DIFF, SetWindowRgn},
    UI::Input::KeyboardAndMouse::EnableWindow,
};
use wry::{
    WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::HasWindowHandle,
};

use super::{Place, Tell, Video, page};
use crate::storage;

pub struct View {
    web: WebView,
    ctx: Context,
    place: Option<(Place, f32)>,
}

impl View {
    pub fn new(video: &Video, place: &Place, window: &impl HasWindowHandle, tell: Tell, _is_test: bool) -> Result<Self, String> {
        let ctx = tell.ctx.clone();
        // Without a folder WebView2 puts its files beside the program.
        let mut files = WebContext::new(storage::folder().map(|folder| folder.join("WebView2")));
        let web = page::show(WebViewBuilder::new_with_web_context(&mut files), video, tell)?.build_as_child(window).map_err(|error| error.to_string())?;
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
        let [x, y, right, bottom] = pixels(place.rect, scale);
        let bounds = wry::Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(right - x, bottom - y).into() };
        if let Err(problem) = self.web.set_bounds(bounds) {
            eprintln!("the video stays where it is: {problem}");
        }
        let window: HWND = self.web.hwnd();
        // SAFETY: the window belongs to the web view, and its region belongs to the system once it is set.
        unsafe {
            SetWindowRgn(window, Some(region(place, scale)), true);
            // While a menu is open the mouse belongs to the App, so that a click on the video closes the menu.
            let _ = EnableWindow(window, place.covers.is_empty());
        }
        self.place = new;
    }
}

fn pixels(rect: Rect, scale: f32) -> [i32; 4] {
    [rect.left(), rect.top(), rect.right(), rect.bottom()].map(|side| (side * scale).round() as i32)
}

/// The part of the web view that can be seen, counted from its corner. It has to be deleted or given to a window.
fn region(place: &Place, scale: f32) -> HRGN {
    let inside = |rect: Rect| pixels(rect.translate(-place.rect.min.to_vec2()), scale);
    // SAFETY: the regions are made here, and the holes are deleted here.
    unsafe {
        let [left, top, right, bottom] = inside(place.visible);
        let region = CreateRectRgn(left, top, right.max(left), bottom.max(top));
        for (cover, radius) in &place.covers {
            let [left, top, right, bottom] = inside(*cover);
            let round = (radius * scale * 2.0) as i32;
            let hole = CreateRoundRectRgn(left, top, right + 1, bottom + 1, round, round);
            CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF);
            let _ = DeleteObject(hole.into());
        }
        region
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let _ = self.web.focus_parent();
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Id, pos2, vec2};
    use windows::Win32::Graphics::Gdi::PtInRegion;

    use super::*;
    use crate::video::Site;

    #[test]
    fn only_what_is_cut_off_or_covered_is_missing() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 100.0));
        let menu = Rect::from_min_size(pos2(150.0, 60.0), vec2(40.0, 20.0));
        let mut place = Place { id: Id::NULL, video: Video::new(Site::Kick, "someone").unwrap(), rect, visible: rect.with_max_y(120.0), covers: vec![(menu, 5.0)] };
        // At 150 % everything is one and a half times as far away from the corner.
        let is_seen = |place: &Place, points: [(i32, i32); 5]| {
            let region = region(place, 1.5);
            // SAFETY: the region is not used after it was deleted.
            let is_seen = points.map(|(x, y)| unsafe { PtInRegion(region, x, y) }.as_bool());
            unsafe { DeleteObject(region.into()) }.unwrap();
            is_seen
        };
        // The corners, the middle of the menu, and above and below the edge of the list.
        let points = [(0, 0), (299, 0), (105, 30), (150, 104), (150, 106)];
        assert_eq!(is_seen(&place, points), [true, true, false, true, false]);
        place.covers.clear();
        assert_eq!(is_seen(&place, points), [true, true, true, true, false]);
    }
}
