//! Where the main window was, for the next start. The rules are those of `main-window-state.ts` of the App.

use eframe::egui::{Rect, Vec2, pos2, vec2};
use serde_json::{Value, json};

pub const SIZE: Vec2 = vec2(900.0, 620.0);
pub const MIN_SIZE: Vec2 = vec2(806.0, 606.0);
const HEADER_HEIGHT: f32 = 43.0;

/// A user can drag the window with this much of its header.
const MIN_REACHABLE_WIDTH: f32 = 100.0;

/// Windows counts the invisible border for resizing as part of the window, so one that touches the edge of the screen reaches past it.
const INVISIBLE_BORDER: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub bounds: Rect,
    pub is_maximized: bool,
}

impl Place {
    pub fn to_json(self) -> Value {
        let Rect { min, .. } = self.bounds;
        json!({ "bounds": { "x": min.x, "y": min.y, "width": self.bounds.width(), "height": self.bounds.height() }, "isMaximized": self.is_maximized })
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let number = |name: &str| value["bounds"][name].as_f64().map(|number| number as f32);
        let bounds = Rect::from_min_size(pos2(number("x")?, number("y")?), vec2(number("width")?, number("height")?));
        Some(Self { bounds, is_maximized: value["isMaximized"] == true })
    }

    /// The place after what the window reports now. A hidden or minimized window is not where the user put it, and a maximized one keeps the bounds it goes back to.
    pub fn follow(self, outer: Option<Rect>, is_maximized: bool, is_away: bool) -> Self {
        match outer {
            Some(bounds) if !is_away => Self { bounds: if is_maximized { self.bounds } else { bounds }, is_maximized },
            _ => self,
        }
    }
}

/// Stays as the user left it unless a screen is gone or got smaller; then the whole window moves onto the nearest one.
pub fn visible(bounds: Rect, screens: &[Rect]) -> Rect {
    let Some(screen) = nearest(bounds, screens) else { return bounds };
    let is_fitting = bounds.width() <= screen.width() + INVISIBLE_BORDER && bounds.height() <= screen.height() + INVISIBLE_BORDER;
    if is_fitting && screens.iter().any(|screen| is_reachable(bounds, *screen)) {
        return bounds;
    }
    let size = bounds.size().clamp(MIN_SIZE, MIN_SIZE.max(screen.size()));
    Rect::from_min_size(bounds.min.clamp(screen.min, screen.min.max(screen.max - size)), size)
}

/// The first place of a window that nobody moved yet.
pub fn middle(near: Rect, screens: &[Rect]) -> Rect {
    Rect::from_center_size(nearest(near, screens).unwrap_or(near).center(), SIZE)
}

fn is_reachable(bounds: Rect, screen: Rect) -> bool {
    bounds.intersect(screen).width() >= MIN_REACHABLE_WIDTH && bounds.top() >= screen.top() - INVISIBLE_BORDER && bounds.top() + HEADER_HEIGHT <= screen.bottom()
}

/// The screen that shows most of the window, or else the one with the shortest way to it.
fn nearest(bounds: Rect, screens: &[Rect]) -> Option<Rect> {
    let shown = |screen: &Rect| screen.intersect(bounds).size().max(Vec2::ZERO);
    let area = |screen: &Rect| shown(screen).x * shown(screen).y;
    let way = |screen: &Rect| (screen.min - bounds.max).max(bounds.min - screen.max).max(Vec2::ZERO).length();
    screens.iter().copied().max_by(|a, b| area(a).total_cmp(&area(b)).then(way(b).total_cmp(&way(a))))
}

/// Where to draw in a window. On Windows, winit moves the inside of a window without a frame down by one pixel of the screen, because that gives
/// the window its shadow: a line of the system is above it, and the last row is cut off. Drawing one pixel higher puts everything in its place again.
pub fn canvas(window: Rect, is_windows: bool, is_maximized: bool, pixels_per_point: f32) -> Rect {
    let up = if is_windows && !is_maximized { 1.0 / pixels_per_point } else { 0.0 };
    window.translate(vec2(0.0, -up))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    }

    const SCREEN: Rect = Rect { min: pos2(0.0, 25.0), max: pos2(1440.0, 900.0) };

    #[test]
    fn a_place_survives_the_file() {
        let place = Place { bounds: rect(-120.0, 40.0, 900.0, 620.0), is_maximized: true };
        assert_eq!(Place::from_json(&place.to_json()), Some(place));
        assert_eq!(Place::from_json(&Value::Null), None);
        assert_eq!(Place::from_json(&json!({ "bounds": { "x": 1, "y": 2, "width": "wide", "height": 4 } })), None);
    }

    #[test]
    fn a_window_that_can_be_dragged_stays() {
        for bounds in [rect(100.0, 100.0, 900.0, 620.0), rect(-800.0, 100.0, 900.0, 620.0), rect(1340.0, 857.0, 900.0, 620.0)] {
            assert_eq!(visible(bounds, &[SCREEN]), bounds);
        }
        // Without knowing the screens nothing is changed.
        assert_eq!(visible(rect(5000.0, 0.0, 900.0, 620.0), &[]), rect(5000.0, 0.0, 900.0, 620.0));
    }

    #[test]
    fn a_window_of_a_screen_that_is_gone_moves_onto_the_nearest() {
        assert_eq!(visible(rect(1600.0, 100.0, 900.0, 620.0), &[SCREEN]), rect(540.0, 100.0, 900.0, 620.0));
        assert_eq!(visible(rect(-801.0, 100.0, 900.0, 620.0), &[SCREEN]), rect(0.0, 100.0, 900.0, 620.0));
        assert_eq!(visible(rect(100.0, 858.0, 900.0, 620.0), &[SCREEN]), rect(100.0, 280.0, 900.0, 620.0));
        let left = rect(-1920.0, 0.0, 1920.0, 1080.0);
        assert_eq!(visible(rect(-3000.0, 50.0, 900.0, 620.0), &[SCREEN, left]), rect(-1920.0, 50.0, 900.0, 620.0));
    }

    #[test]
    fn a_window_that_is_larger_than_the_screen_gets_smaller() {
        assert_eq!(visible(rect(0.0, 25.0, 2000.0, 1200.0), &[SCREEN]), rect(0.0, 25.0, 1440.0, 875.0));
        // But never smaller than its least size.
        assert_eq!(visible(rect(0.0, 0.0, 900.0, 620.0), &[rect(0.0, 0.0, 640.0, 480.0)]), rect(0.0, 0.0, 806.0, 606.0));
    }

    #[test]
    fn the_first_place_is_the_middle_of_the_screen() {
        let left = rect(-1920.0, 0.0, 1920.0, 1080.0);
        assert_eq!(middle(rect(-900.0, 200.0, 610.0, 450.0), &[SCREEN, left]), rect(-1410.0, 230.0, 900.0, 620.0));
        assert_eq!(middle(rect(145.0, 85.0, 610.0, 450.0), &[]), rect(0.0, 0.0, 900.0, 620.0));
    }

    #[test]
    fn only_a_window_the_user_sees_is_remembered() {
        let first = Place { bounds: rect(10.0, 30.0, 900.0, 620.0), is_maximized: false };
        let moved = first.follow(Some(rect(50.0, 60.0, 1000.0, 700.0)), false, false);
        assert_eq!(moved, Place { bounds: rect(50.0, 60.0, 1000.0, 700.0), is_maximized: false });
        assert_eq!(moved.follow(Some(rect(0.0, 0.0, 900.0, 620.0)), false, true), moved);
        assert_eq!(moved.follow(None, false, false), moved);
        assert_eq!(moved.follow(Some(SCREEN), true, false), Place { is_maximized: true, ..moved });
    }

    #[test]
    fn the_title_bar_begins_at_the_edge_of_the_window() {
        let window = rect(0.0, 0.0, 800.0, 600.0);
        // One pixel of the screen, however large the texts are.
        assert_eq!(canvas(window, true, false, 1.0), rect(0.0, -1.0, 800.0, 600.0));
        assert_eq!(canvas(window, true, false, 1.25), rect(0.0, -0.8, 800.0, 600.0));
        assert_eq!(canvas(window, true, true, 1.0), window);
        assert_eq!(canvas(window, false, false, 2.0), window);
    }
}
