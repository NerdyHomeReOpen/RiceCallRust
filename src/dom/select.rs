//! Selecting text with the mouse, like in a browser, wherever a class says `select-text`.

use std::{ops::Range, sync::Arc};

use eframe::egui::{Color32, Galley, Id, Painter, Pos2, Rect, epaint::text::CharIndex, pos2};

/// The colour behind selected text and that of the text itself, if it changes: those of Chrome.
pub const COLORS: (Color32, Option<Color32>) =
    if cfg!(target_os = "macos") { (Color32::from_rgb(0xb3, 0xd7, 0xff), None) } else { (Color32::from_rgb(0x19, 0x67, 0xd2), Some(Color32::WHITE)) };

/// A place between two characters of an element.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub element: Id,
    pub at: usize,
}

/// What is selected: from where the button went down to where the pointer is or was released.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Selection {
    pub anchor: Spot,
    pub focus: Spot,
}

/// A part of a text that stands on one line.
pub struct Line {
    pub rect: Rect,
    /// How many characters of the element come before it.
    pub start: usize,
    pub galley: Arc<Galley>,
    pub row: usize,
    /// Where the galley is drawn.
    pub pos: Pos2,
}

impl Line {
    fn left(&self) -> f32 {
        self.pos.x + self.galley.rows[self.row].pos.x
    }

    pub fn end(&self) -> usize {
        self.start + self.galley.rows[self.row].char_count_excluding_newline().0
    }

    /// The place between two characters that is next to the pointer.
    fn at(&self, pointer: Pos2) -> usize {
        if pointer.y < self.rect.top() {
            self.start
        } else if pointer.y >= self.rect.bottom() {
            self.end()
        } else {
            self.start + self.galley.rows[self.row].char_at(pointer.x - self.left()).0
        }
    }

    /// The box around the characters of `range` in this line.
    fn part(&self, range: &Range<usize>) -> Option<Rect> {
        let (from, to) = (range.start.max(self.start), range.end.min(self.end()));
        let x = |at: usize| self.left() + self.galley.rows[self.row].x_offset(CharIndex(at - self.start));
        (from < to).then(|| Rect::from_min_max(pos2(x(from), self.rect.top()), pos2(x(to), self.rect.bottom())))
    }

    /// Draws the colour behind the selected part.
    pub fn mark(&self, painter: &Painter, range: &Range<usize>) {
        if let Some(part) = self.part(range) {
            painter.rect_filled(part, 0.0, COLORS.0);
        }
    }

    /// Draws the selected characters again in their own colour, if they have one.
    pub fn repaint(&self, painter: &Painter, range: &Range<usize>) {
        if let (Some(part), Some(color)) = (self.part(range), COLORS.1) {
            painter.with_clip_rect(part.intersect(painter.clip_rect())).galley_with_override_text_color(self.pos, self.galley.clone(), color);
        }
    }
}

/// How far a point is from a box, first up and down and then to the side.
pub fn distance(rect: Rect, point: Pos2) -> (f32, f32) {
    let beside = |min: f32, max: f32, at: f32| (min - at).max(at - max).max(0.0);
    (beside(rect.top(), rect.bottom(), point.y), beside(rect.left(), rect.right(), point.x))
}

/// The place in these lines that is next to the pointer.
pub fn place(lines: &[Line], pointer: Pos2) -> usize {
    let near = lines.iter().min_by(|a, b| distance(a.rect, pointer).partial_cmp(&distance(b.rect, pointer)).unwrap_or(std::cmp::Ordering::Equal));
    near.map_or(0, |line| line.at(pointer))
}

/// The word at this place: characters of the same kind.
pub fn word(text: &str, at: usize) -> Range<usize> {
    let kind = |c: &char| match c {
        c if c.is_whitespace() => 0,
        '_' => 1,
        c if c.is_ascii_alphanumeric() => 1,
        c if c.is_alphanumeric() => 2,
        _ => 3,
    };
    let chars: Vec<char> = text.chars().collect();
    let Some(this) = chars.get(at.min(chars.len().saturating_sub(1))).map(kind) else { return 0..0 };
    let at = at.min(chars.len() - 1);
    let start = (0..at).rev().take_while(|i| kind(&chars[*i]) == this).last().unwrap_or(at);
    let end = (at..chars.len()).take_while(|i| kind(&chars[*i]) == this).last().unwrap_or(at) + 1;
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_takes_a_word() {
        assert_eq!(word("see rice_call, 大家好。", 6), 4..13);
        assert_eq!(word("see rice_call, 大家好。", 16), 15..18);
        assert_eq!(word("ab", 9), 0..2);
        assert_eq!(word("", 0), 0..0);
    }
}
