//! Pictures as frames, like CSS's `border-image`: the corners keep their size, the edges are stretched along the box, and the middle
//! is stretched both ways.

use std::rc::Rc;

use eframe::egui::{Rect, Vec2, pos2, vec2};

/// Sides are in the order top, right, bottom, left.
#[derive(Clone, PartialEq, Debug)]
pub struct Frame {
    pub picture: Rc<str>,
    /// How much of the picture belongs to each side, in its pixels.
    pub slice: [f32; 4],
    /// How wide that is drawn.
    pub width: [f32; 4],
    /// How far the frame reaches over the box.
    pub outset: [f32; 4],
    /// The middle is drawn, too.
    pub is_filled: bool,
}

impl Frame {
    /// Reads `picture,slice,width,outset`, where the last two may be missing: `ctrl/edit_bg.png,5_fill` or `a.png,1_2_3_4_fill,2,5`.
    pub fn parse(value: &str) -> Option<Self> {
        let mut fields = value.split(',');
        let picture = fields.next()?.trim_start_matches('/').into();
        let slice = fields.next()?;
        let (slice, is_filled) = slice.strip_suffix("_fill").map_or((slice, false), |slice| (slice, true));
        let slice = sides(slice)?;
        let width = fields.next().map_or(Some(slice), sides)?;
        let outset = fields.next().map_or(Some([0.0; 4]), sides)?;
        Some(Self { picture, slice, width, outset, is_filled })
    }

    /// The parts of the picture (from 0 to 1) and where they go in a box.
    pub fn parts(&self, rect: Rect, picture: Vec2, scale: f32) -> Vec<(Rect, Rect)> {
        let ([top, right, bottom, left], outset) = (self.width, self.outset);
        let area = Rect::from_min_max(rect.min - vec2(outset[3], outset[0]), rect.max + vec2(outset[1], outset[2]));
        // Like in CSS, sides that do not fit into the box shrink together.
        let share = (area.width() / (left + right)).min(area.height() / (top + bottom)).min(1.0);
        let snap = |edge: f32| (edge * scale).round() / scale;
        let columns = [area.left(), area.left() + left * share, area.right() - right * share, area.right()].map(snap);
        let rows = [area.top(), area.top() + top * share, area.bottom() - bottom * share, area.bottom()].map(snap);
        let [top, right, bottom, left] = self.slice;
        let from_columns = [0.0, left / picture.x, 1.0 - right / picture.x, 1.0];
        let from_rows = [0.0, top / picture.y, 1.0 - bottom / picture.y, 1.0];
        let part = |columns: &[f32; 4], rows: &[f32; 4], x: usize, y: usize| Rect::from_min_max(pos2(columns[x], rows[y]), pos2(columns[x + 1], rows[y + 1]));
        (0..3)
            .flat_map(|y| (0..3).map(move |x| (x, y)))
            .filter(|place| self.is_filled || *place != (1, 1))
            .map(|(x, y)| (part(&columns, &rows, x, y), part(&from_columns, &from_rows, x, y)))
            .filter(|(place, from)| place.is_positive() && from.is_positive())
            .collect()
    }
}

/// One to four numbers for the sides, like in CSS.
fn sides(value: &str) -> Option<[f32; 4]> {
    let numbers: Option<Vec<f32>> = value.split('_').map(|number| number.parse().ok()).collect();
    Some(match numbers?[..] {
        [all] => [all; 4],
        [y, x] => [y, x, y, x],
        [top, x, bottom] => [top, x, bottom, x],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    }

    #[test]
    fn a_frame_is_read_like_in_css() {
        let frame = Frame::parse("ctrl/edit_bg.png,5_fill").unwrap();
        assert_eq!((&*frame.picture, frame.slice, frame.width, frame.outset, frame.is_filled), ("ctrl/edit_bg.png", [5.0; 4], [5.0; 4], [0.0; 4], true));
        let frame = Frame::parse("a.png,5_10_10,0_10_10,0_5_5").unwrap();
        assert_eq!((frame.slice, frame.width, frame.outset, frame.is_filled), ([5.0, 10.0, 10.0, 10.0], [0.0, 10.0, 10.0, 10.0], [0.0, 5.0, 5.0, 5.0], false));
        assert_eq!(Frame::parse("a.png,3_18_2_2_fill").unwrap().slice, [3.0, 18.0, 2.0, 2.0]);
        assert_eq!(Frame::parse("a.png,1_0").unwrap().slice, [1.0, 0.0, 1.0, 0.0]);
        assert_eq!(Frame::parse("a.png"), None);
    }

    #[test]
    fn corners_keep_their_size_and_the_middle_is_stretched() {
        let frame = Frame::parse("a.png,5_fill").unwrap();
        let parts = frame.parts(rect(10.0, 20.0, 100.0, 30.0), vec2(20.0, 20.0), 1.0);
        assert_eq!(parts.len(), 9);
        assert_eq!(parts[0], (rect(10.0, 20.0, 5.0, 5.0), rect(0.0, 0.0, 0.25, 0.25)));
        assert_eq!(parts[4], (rect(15.0, 25.0, 90.0, 20.0), rect(0.25, 0.25, 0.5, 0.5)));
        assert_eq!(parts[8].0, rect(105.0, 45.0, 5.0, 5.0));
    }

    #[test]
    fn sides_without_width_and_an_empty_middle_are_left_out() {
        let area = rect(0.0, 0.0, 50.0, 30.0);
        // Only the line at the bottom.
        let parts = Frame::parse("a.png,0_0_2").unwrap().parts(area, vec2(4.0, 10.0), 1.0);
        assert_eq!(parts, [(rect(0.0, 28.0, 50.0, 2.0), Rect::from_min_max(pos2(0.0, 0.8), pos2(1.0, 1.0)))]);
        // Without `fill` the middle stays empty.
        assert_eq!(Frame::parse("a.png,5").unwrap().parts(area, vec2(20.0, 20.0), 1.0).len(), 8);
        // The picture as a whole.
        assert_eq!(Frame::parse("a.png,0_fill").unwrap().parts(area, vec2(20.0, 20.0), 1.0), [(area, rect(0.0, 0.0, 1.0, 1.0))]);
    }

    #[test]
    fn a_frame_reaches_over_its_box_and_shrinks_in_a_small_one() {
        let parts = Frame::parse("a.png,12,12,5").unwrap().parts(rect(10.0, 10.0, 40.0, 40.0), vec2(30.0, 30.0), 1.0);
        assert_eq!(parts[0].0, rect(5.0, 5.0, 12.0, 12.0));
        // 5 + 5 pixels do not fit into 8.
        let parts = Frame::parse("a.png,5_fill").unwrap().parts(rect(0.0, 0.0, 100.0, 8.0), vec2(20.0, 20.0), 1.0);
        assert_eq!(parts[0].0, rect(0.0, 0.0, 4.0, 4.0));
        assert!(parts.iter().all(|(place, _)| place.is_positive()));
    }

    #[test]
    fn edges_lie_on_whole_pixels_of_the_screen() {
        let parts = Frame::parse("a.png,5_fill").unwrap().parts(rect(0.4, 0.0, 30.0, 30.0), vec2(20.0, 20.0), 1.5);
        for (place, _) in parts {
            for edge in [place.left(), place.right(), place.top(), place.bottom()] {
                assert!((edge * 1.5 - (edge * 1.5).round()).abs() < 0.001, "{edge}");
            }
        }
    }
}
