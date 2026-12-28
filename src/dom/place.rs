//! Where floating things go, `utils/menu-position.ts` of the App.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// Menus stay this far away from the edge of the window.
const MARGIN: f32 = 10.0;

/// A menu opens from a point to the given direction and stays in the window.
pub fn menu(from: Pos2, is_right: bool, is_down: bool, size: Vec2, window: Rect) -> Pos2 {
    let corner = from - vec2(if is_right { 0.0 } else { size.x }, if is_down { 0.0 } else { size.y });
    keep(corner, size, window.shrink(MARGIN))
}

/// A submenu opens to the right of the menu it belongs to, or to the left when the window ends before. It may touch the edge of the
/// window, and covers its menu only when neither side has room.
pub fn submenu(parent: Rect, top: f32, size: Vec2, window: Rect) -> Pos2 {
    let room = window.right() - parent.right();
    let is_right = room >= size.x || room >= parent.left() - window.left();
    let left = if is_right { parent.right() } else { parent.left() - size.x };
    keep(pos2(left, top), size, window.shrink2(vec2(0.0, MARGIN)))
}

/// A tooltip is below the pointer, or above it when the window ends before. It may touch the edge of the window.
pub fn tooltip(pointer: Pos2, size: Vec2, window: Rect) -> Pos2 {
    let below = pointer.y + 21.0;
    let top = if below + size.y <= window.bottom() { below } else { pointer.y - 4.0 - size.y };
    keep(pos2(pointer.x - 2.0, top), size, window)
}

/// Moves a box into the area. When it is too large, its start stays visible.
fn keep(corner: Pos2, size: Vec2, area: Rect) -> Pos2 {
    corner.min(area.max - size).max(area.min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(900.0, 620.0) };

    #[test]
    fn menus_open_from_the_pointer_and_stay_in_the_window() {
        let size = vec2(100.0, 200.0);
        assert_eq!(menu(pos2(300.0, 300.0), true, true, size, WINDOW), pos2(300.0, 300.0));
        assert_eq!(menu(pos2(300.0, 300.0), false, false, size, WINDOW), pos2(200.0, 100.0));
        assert_eq!(menu(pos2(890.0, 610.0), true, true, size, WINDOW), pos2(790.0, 410.0));
        assert_eq!(menu(pos2(5.0, 5.0), true, true, vec2(1000.0, 10.0), WINDOW), pos2(10.0, 10.0));
    }

    #[test]
    fn submenus_change_the_side_only_without_room() {
        let size = vec2(100.0, 200.0);
        let parent = |left: f32| Rect::from_min_size(pos2(left, 50.0), vec2(150.0, 300.0));
        assert_eq!(submenu(parent(300.0), 80.0, size, WINDOW), pos2(450.0, 80.0));
        assert_eq!(submenu(parent(700.0), 80.0, size, WINDOW), pos2(600.0, 80.0));
        // It may touch the edge, but not at the bottom.
        assert_eq!(submenu(parent(650.0), 500.0, size, WINDOW), pos2(800.0, 410.0));
        // Neither side has room: the larger one, and over the menu.
        assert_eq!(submenu(parent(60.0), 80.0, vec2(300.0, 10.0), Rect::from_min_size(Pos2::ZERO, vec2(400.0, 620.0))), pos2(100.0, 80.0));
    }

    #[test]
    fn tooltips_are_below_the_pointer_or_above_it() {
        let size = vec2(80.0, 20.0);
        assert_eq!(tooltip(pos2(100.0, 100.0), size, WINDOW), pos2(98.0, 121.0));
        assert_eq!(tooltip(pos2(100.0, 600.0), size, WINDOW), pos2(98.0, 576.0));
        assert_eq!(tooltip(pos2(890.0, 100.0), size, WINDOW), pos2(820.0, 121.0));
        assert_eq!(tooltip(pos2(1.0, 100.0), size, WINDOW), pos2(0.0, 121.0));
    }
}
