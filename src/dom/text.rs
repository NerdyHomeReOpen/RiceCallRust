//! Measures and places text the way Chrome does with `font-family: arial, sans-serif`.

use std::{cell::Cell, ops::Range, sync::Arc};

use eframe::egui::{
    self, Color32, Context, FontId, Galley, Painter, Pos2, Rect, Stroke, Vec2,
    epaint::text::{LayoutJob, PlacedRow, TextFormat, TextWrapping},
    pos2, vec2,
};

use super::{
    el::{Act, Run, Stand},
    select::Line,
    style::{Align, Computed, LineHeight, Scopes, Target, TextStyle, When, sheet},
};
use crate::{
    assets,
    fonts::{self, Metrics},
    text::rich::{Look, Side},
};

fn is_wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe4f | 0xff00..=0xffef | 0x20000..=0x3ffff)
}

thread_local! {
    /// Pixels per point of the window that is being laid out.
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
    /// Size of texts that no class gives another size.
    static BASE_SIZE: Cell<f32> = const { Cell::new(12.0) };
    /// Of the fonts for Latin and for Chinese texts.
    static METRICS: Cell<[Metrics; 2]> = const { Cell::new([fonts::ARIAL, fonts::PINGFANG]) };
}

pub fn scale() -> f32 {
    SCALE.get()
}

pub fn set_base_size(size: f32) {
    BASE_SIZE.set(size);
}

pub fn base_size() -> f32 {
    BASE_SIZE.get()
}

pub fn set_metrics(metrics: [Metrics; 2]) {
    METRICS.set(metrics);
}

pub fn set_scale(pixels_per_point: f32) {
    SCALE.set(pixels_per_point);
}

/// Height over and under the baseline of a line with `line-height: normal`, in pixels: Chrome rounds each part.
fn metrics(pixels: f32, has_wide: bool) -> (f32, f32) {
    let [latin, wide] = METRICS.get().map(|[ascent, descent, gap]| {
        let gap = (gap * pixels).round();
        ((ascent * pixels).round() + (gap / 2.0).floor(), (descent * pixels).round() + (gap / 2.0).ceil())
    });
    // The other font grows every line that contains Chinese.
    if has_wide { (latin.0.max(wide.0), latin.1.max(wide.1)) } else { latin }
}

fn latin(pixels: f32) -> (f32, f32) {
    let [ascent, descent, _] = METRICS.get()[0];
    ((ascent * pixels).round(), (descent * pixels).round())
}

pub fn line_height(text: &str, style: &TextStyle) -> f32 {
    match style.line_height {
        LineHeight::Px(px) => px,
        LineHeight::Factor(factor) => style.size * factor,
        LineHeight::More(px) => style.size + px,
        LineHeight::Normal => {
            let scale = SCALE.get();
            let (ascent, descent) = metrics(style.size * scale, text.chars().any(is_wide));
            (ascent + descent) / scale
        }
    }
}

/// Distance from the top of a line to its baseline.
fn baseline(text: &str, style: &TextStyle) -> f32 {
    let scale = SCALE.get();
    let pixels = style.size * scale;
    if style.line_height == LineHeight::Normal {
        return metrics(pixels, text.chars().any(is_wide)).0 / scale;
    }
    let (ascent, descent) = latin(pixels);
    let leading = ((line_height(text, style) * scale - ascent - descent) / 2.0).floor();
    (leading + ascent) / scale
}

pub fn font_id(style: &TextStyle) -> FontId {
    FontId::new(style.size, fonts::family(style.mono, style.font, style.bold, style.italic && fonts::LIKE_WINDOWS))
}

/// Whether egui makes the letters slanted. Otherwise their font does.
fn leans(style: &TextStyle) -> bool {
    style.italic && !fonts::LIKE_WINDOWS
}

pub struct Shaped {
    pub galley: Arc<Galley>,
    pub size: Vec2,
    /// Moves the galley so that its baseline is where Chrome puts it.
    offset: f32,
    align: Align,
}

pub struct Limits {
    pub width: f32,
    pub ellipsis: bool,
    pub max_lines: Option<usize>,
}

impl Limits {
    pub const NONE: Self = Self { width: f32::INFINITY, ellipsis: false, max_lines: None };
}

pub fn shape(ctx: &Context, text: &str, style: &TextStyle, limits: &Limits) -> Shaped {
    let height = line_height(text, style);
    let format = TextFormat {
        font_id: font_id(style),
        color: Color32::PLACEHOLDER,
        line_height: Some(height),
        italics: leans(style),
        underline: if style.underline { Stroke::new(1.0, style.color) } else { Stroke::NONE },
        strikethrough: if style.strike { Stroke::new(1.0, style.color) } else { Stroke::NONE },
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    let one_line = style.nowrap;
    job.wrap = if one_line && !limits.ellipsis {
        TextWrapping::no_max_width()
    } else {
        TextWrapping {
            // A hair more than measured, so that rounding never wraps the last character.
            max_width: limits.width + 0.05,
            max_rows: if one_line { 1 } else { limits.max_lines.unwrap_or(usize::MAX) },
            break_anywhere: one_line || style.break_all,
            overflow_character: Some('…'),
        }
    };
    job.halign = match style.align {
        Align::Left => egui::Align::LEFT,
        Align::Center => egui::Align::Center,
        Align::Right => egui::Align::RIGHT,
    };
    let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
    let first = galley.rows.iter().find_map(|row| row.row.glyphs.first().map(|glyph| glyph.pos.y));
    let offset = first.map_or(0.0, |y| baseline(text, style) - y);
    let size = vec2(galley.rect.width(), galley.rows.len().max(1) as f32 * height);
    Shaped { galley, size, offset, align: style.align }
}

/// The text of an input field. Its lines are as high as elsewhere, but the widest one may grow past the field.
pub fn shape_for_edit(ctx: &Context, text: &str, style: &TextStyle, width: f32) -> Arc<Galley> {
    let sample = if text.is_empty() { "a" } else { text };
    let format = TextFormat { font_id: font_id(style), color: style.color, line_height: Some(line_height(sample, style)), italics: leans(style), ..Default::default() };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = TextWrapping { max_width: width, ..Default::default() };
    job.break_on_newline = width.is_finite();
    ctx.fonts_mut(|fonts| fonts.layout_job(job))
}

/// The text of an editor, each character with its look.
pub fn shape_rich(ctx: &Context, chars: &[(char, Look)], base: &TextStyle, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob { wrap: TextWrapping { max_width: width, break_anywhere: base.break_all, ..Default::default() }, ..Default::default() };
    let picture = |c: char| crate::text::rich::picture_of(c).map(|picture| crate::fonts::picture_size(&picture.address).y + 4.0);
    for run in chars.chunk_by(|a, b| Look { side: None, ..a.1 } == Look { side: None, ..b.1 } && picture(a.0).is_none() && picture(b.0).is_none()) {
        let look = run[0].1;
        let style = TextStyle {
            size: if look.code { 11.0 } else { look.size.unwrap_or(base.size) },
            color: look.color.unwrap_or(base.color),
            bold: base.bold || look.bold || look.code,
            italic: base.italic || look.italic,
            mono: base.mono || look.code,
            font: look.font.or(base.font),
            ..base.clone()
        };
        let text: String = run.iter().map(|(c, _)| *c).collect();
        let line = |is_on: bool| if is_on { Stroke::new(1.0, style.color) } else { Stroke::NONE };
        let format = TextFormat {
            font_id: font_id(&style),
            color: style.color,
            line_height: Some(picture(run[0].0).unwrap_or_else(|| line_height(&text, &style))),
            italics: leans(&style),
            underline: line(look.underline),
            strikethrough: line(look.strike),
            background: if look.code { crate::theme::color("background-secondary") } else { Color32::TRANSPARENT },
            ..Default::default()
        };
        job.append(&text, 0.0, format);
    }
    if chars.is_empty() {
        job.append("", 0.0, TextFormat { font_id: font_id(base), line_height: Some(line_height("a", base)), ..Default::default() });
    }
    let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
    if chars.iter().all(|(_, look)| matches!(look.side, None | Some(Side::Left))) {
        return galley;
    }
    let mut galley = Arc::unwrap_or_clone(galley);
    let mut place = 0;
    for row in &mut galley.rows {
        let share = match chars.get(place).and_then(|(_, look)| look.side) {
            Some(Side::Center) => 0.5,
            Some(Side::Right) => 1.0,
            _ => 0.0,
        };
        row.pos.x += ((width - row.row.size.x) * share).max(0.0);
        place += row.char_count_including_newline().0;
    }
    Arc::new(galley)
}

impl Shaped {
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Where the galley is drawn in `rect`.
    fn place(&self, rect: Rect) -> Pos2 {
        let x = match self.align {
            Align::Left => rect.left(),
            Align::Center => rect.center().x,
            Align::Right => rect.right(),
        };
        pos2(x, rect.top() + self.offset)
    }

    /// Its lines in `rect`, for selecting. `start` characters of the element come before it.
    pub fn lines(&self, rect: Rect, start: usize) -> Vec<Line> {
        let pos = self.place(rect);
        let height = self.size.y / self.galley.rows.len().max(1) as f32;
        let mut before = start;
        let line = |(row, placed): (usize, &PlacedRow)| {
            let left = pos.x + placed.pos.x;
            let top = rect.top() + height * row as f32;
            let line = Line { rect: Rect::from_min_size(pos2(left, top), vec2(placed.row.size.x, height)), start: before, galley: self.galley.clone(), row, pos };
            before += placed.char_count_including_newline().0;
            line
        };
        self.galley.rows.iter().enumerate().map(line).collect()
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, style: &TextStyle, opacity: f32) {
        let pos = self.place(rect);
        if let Some(glow) = style.glow {
            for (radius, strength) in [(4.0f32, 0.05), (3.0, 0.08), (2.0, 0.12), (1.0, 0.18)] {
                for step in 0..12 {
                    let angle = step as f32 / 12.0 * std::f32::consts::TAU;
                    let offset = Vec2::angled(angle) * radius;
                    painter.galley_with_override_text_color(pos + offset, self.galley.clone(), glow.gamma_multiply(strength * opacity));
                }
            }
        }
        if let Some(shadow) = style.shadow {
            painter.galley_with_override_text_color(pos + vec2(0.0, 1.0), self.galley.clone(), shadow.gamma_multiply(opacity));
        }
        painter.galley_with_override_text_color(pos, self.galley.clone(), style.color.gamma_multiply(opacity));
    }
}

/// Whether a line may end between these two characters.
fn may_break(before: char, after: char) -> bool {
    let is_open = "（「『【《([{".contains(before);
    let is_closing = "，。、！？：；）」』】》,.!?:;)]}%".contains(after);
    before == ' ' || (!is_open && !is_closing && (is_wide(before) || is_wide(after)))
}

/// Splits text at the places where a line may break.
fn words(text: &str) -> Vec<&str> {
    let (mut words, mut start) = (Vec::new(), 0);
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let end = index + c.len_utf8();
        if chars.peek().is_none_or(|(_, next)| may_break(c, *next)) {
            words.push(&text[start..end]);
            start = end;
        }
    }
    words
}

/// Width of the widest part that cannot break.
pub fn min_content(ctx: &Context, text: &str, style: &TextStyle) -> f32 {
    if style.nowrap {
        return shape(ctx, text, style, &Limits::NONE).size.x;
    }
    if style.break_all {
        return style.size;
    }
    text.lines().flat_map(words).map(|word| shape(ctx, word.trim_end(), style, &Limits::NONE).size.x).fold(0.0, f32::max)
}

/// One line-sized part of a run.
pub struct Piece {
    pub rect: Rect,
    run: usize,
    text: Option<(String, TextStyle)>,
    /// How many characters come before it, see [`string`].
    start: usize,
}

/// The text of the runs, as it is copied. Pictures have none.
pub fn string(runs: &[Run]) -> String {
    runs.iter()
        .map(|run| match run {
            Run::Text { text, .. } => text.as_str(),
            Run::Break => "\n",
            Run::Image { .. } => "",
        })
        .collect()
}

pub struct Flow {
    pub pieces: Vec<Piece>,
    pub size: Vec2,
}

fn run_style(classes: &str, base: &TextStyle) -> (TextStyle, Color32) {
    let mut computed = Computed { text: base.clone(), ..Default::default() };
    for rule in &sheet(classes, Scopes::default()).rules {
        if rule.target == Target::Own && rule.when == When::Always {
            (rule.apply)(&mut computed);
        }
    }
    (computed.text, computed.bg)
}

/// Lays out runs from left to right and wraps them at `width`.
pub fn flow(ctx: &Context, runs: &[Run], base: &TextStyle, width: f32) -> Flow {
    struct Item {
        run: usize,
        text: Option<(String, TextStyle)>,
        size: Vec2,
        /// A line may not end before it.
        is_glued: bool,
    }
    let mut paragraphs: Vec<Vec<Item>> = vec![Vec::new()];
    for (index, run) in runs.iter().enumerate() {
        match run {
            Run::Break => paragraphs.push(Vec::new()),
            Run::Image { size, stand, .. } => {
                let room = match stand {
                    Stand::Letters => 0.0,
                    Stand::Top(shift) => shift.x,
                    Stand::Mark { after, .. } => *after,
                };
                paragraphs.last_mut().unwrap().push(Item { run: index, text: None, size: *size + vec2(room, 0.0), is_glued: false });
            }
            Run::Text { text, classes, .. } => {
                let (style, _) = run_style(classes, base);
                for (number, line) in text.split('\n').enumerate() {
                    if number > 0 {
                        paragraphs.push(Vec::new());
                    }
                    let paragraph = paragraphs.last_mut().unwrap();
                    for word in words(line) {
                        let before = paragraph.last().and_then(|item| item.text.as_ref()).and_then(|(text, _)| text.chars().last());
                        let is_glued = before.zip(word.chars().next()).is_some_and(|(before, after)| !may_break(before, after));
                        let width = shape(ctx, word, &style, &Limits::NONE).size.x;
                        paragraph.push(Item { run: index, text: Some((word.to_owned(), style.clone())), size: vec2(width, 0.0), is_glued });
                    }
                }
            }
        }
    }

    // Spaces at the end of a line take no room.
    let room_for = |item: &Item| match &item.text {
        Some((text, style)) if text.ends_with(' ') => shape(ctx, text.trim_end_matches(' '), style, &Limits::NONE).size.x,
        _ => item.size.x,
    };
    let is_full = |x: f32, items: &[Item]| {
        let (last, others) = items.split_last().unwrap();
        let can_wrap = !items[0].text.as_ref().is_some_and(|(_, style)| style.nowrap);
        x > 0.0 && can_wrap && x + others.iter().map(|item| item.size.x).sum::<f32>() + room_for(last) > width + 0.05
    };
    let mut lines: Vec<Vec<Item>> = Vec::new();
    for mut rest in paragraphs {
        lines.push(Vec::new());
        let mut x = 0.0;
        while !rest.is_empty() {
            let end = rest.iter().skip(1).position(|item| !item.is_glued).map_or(rest.len(), |place| place + 1);
            let after = rest.split_off(end);
            let mut starts_line = is_full(x, &rest);
            for item in std::mem::replace(&mut rest, after) {
                // What stays together but is wider than a whole line breaks after all.
                if starts_line || is_full(x, std::slice::from_ref(&item)) {
                    lines.push(Vec::new());
                    x = 0.0;
                }
                starts_line = false;
                x += item.size.x;
                let line = lines.last_mut().unwrap();
                match (line.last_mut(), item) {
                    (Some(Item { run, text: Some((joined, _)), size, .. }), Item { run: same, text: Some((word, _)), size: more, .. }) if *run == same => {
                        joined.push_str(&word);
                        size.x += more.x;
                    }
                    (_, item) => line.push(item),
                }
            }
        }
    }

    // The letters themselves begin here above their line, without the room between lines.
    let letters_top = latin(base.size * SCALE.get()).0 / SCALE.get();
    let (mut pieces, mut y, mut widest) = (Vec::new(), 0.0, 0.0f32);
    for line in lines {
        let line_width: f32 = line.iter().map(|item| item.size.x).sum();
        // How far each part goes above and below the line on which the letters stand.
        let reach = |item: &Item| match (&item.text, &runs[item.run]) {
            (Some((text, style)), _) => (baseline(text, style), line_height(text, style) - baseline(text, style)),
            (_, Run::Image { size, stand: Stand::Letters, .. }) => (size.y, 0.0),
            (_, Run::Image { size, stand: Stand::Top(_), .. }) => (letters_top, size.y - letters_top),
            _ => (0.0, 0.0),
        };
        // An empty line, and one with only small letters or pictures, is as high as one with text of the usual size.
        let usual = (baseline("", base), line_height("", base) - baseline("", base));
        let (above, below) = line.iter().map(reach).fold(usual, |a, b| (a.0.max(b.0), a.1.max(b.1)));
        let mut x = match base.align {
            _ if !width.is_finite() => 0.0,
            Align::Left => 0.0,
            Align::Center => (width - line_width) / 2.0,
            Align::Right => width - line_width,
        };
        for item in line {
            let mut corner = pos2(x, y + above - reach(&item).0);
            let mut size = vec2(item.size.x, item.text.as_ref().map_or(item.size.y, |(text, style)| line_height(text, style)));
            if let Run::Image { size: picture, stand, .. } = &runs[item.run] {
                size = *picture;
                match stand {
                    Stand::Letters => {}
                    Stand::Top(shift) => corner += *shift,
                    Stand::Mark { top, .. } => corner.y = y + top,
                }
            }
            x += item.size.x;
            pieces.push(Piece { rect: Rect::from_min_size(corner, size), run: item.run, text: item.text, start: 0 });
        }
        widest = widest.max(line_width);
        y += above + below;
    }
    // The pieces are in the order of the runs. Only line breaks are left out.
    let whole: Vec<char> = string(runs).chars().collect();
    let mut next = 0;
    for piece in &mut pieces {
        let Some((text, _)) = &piece.text else { continue };
        while whole.get(next) == Some(&'\n') && !text.starts_with('\n') {
            next += 1;
        }
        piece.start = next;
        next += text.chars().count();
    }
    Flow { pieces, size: vec2(widest, y) }
}

impl Flow {
    /// Its lines, for selecting. A line with several looks has several parts.
    pub fn lines(&self, ctx: &Context, rect: Rect) -> Vec<Line> {
        let part = |piece: &Piece| {
            let (text, style) = piece.text.as_ref()?;
            let style = TextStyle { align: Align::Left, ..style.clone() };
            shape(ctx, text, &style, &Limits::NONE).lines(piece.rect.translate(rect.min.to_vec2()), piece.start).pop()
        };
        self.pieces.iter().filter_map(part).collect()
    }

    /// Draws the runs and returns the handler of the link that was clicked.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        runs: &mut [Run],
        base: &TextStyle,
        opacity: f32,
        pointer: Option<(egui::Pos2, bool)>,
        selected: Option<&Range<usize>>,
    ) -> Option<Act> {
        let ctx = painter.ctx();
        let mut clicked = None;
        for piece in &self.pieces {
            let area = piece.rect.translate(rect.min.to_vec2());
            let hovered = pointer.is_some_and(|(pos, _)| area.contains(pos));
            let is_link = match &runs[piece.run] {
                Run::Text { click, .. } => click.is_some(),
                _ => false,
            };
            match (&piece.text, &runs[piece.run]) {
                (Some((text, style)), Run::Text { classes, .. }) => {
                    let mut style = style.clone();
                    style.underline |= is_link && hovered;
                    style.align = Align::Left;
                    let background = run_style(classes, base).1;
                    if background != Color32::TRANSPARENT {
                        painter.rect_filled(area.expand2(vec2(2.0, 0.0)), 3.0, background);
                    }
                    let shaped = shape(ctx, text, &style, &Limits::NONE);
                    let marks = selected.map(|range| (shaped.lines(area, piece.start), range));
                    marks.iter().for_each(|(lines, range)| lines.iter().for_each(|line| line.mark(painter, range)));
                    shaped.paint(painter, area, &style, opacity);
                    marks.iter().for_each(|(lines, range)| lines.iter().for_each(|line| line.repaint(painter, range)));
                }
                (None, Run::Image { name, column, size, .. }) => {
                    if let Some(texture) = assets::photo(ctx, name, false) {
                        let uv = match column {
                            Some(x) => Rect::from_min_size(pos2(x / texture.size.x, 0.0), *size / texture.size),
                            None => Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        };
                        painter.image(texture.id, area, uv, Color32::WHITE.gamma_multiply(opacity));
                    }
                }
                _ => {}
            }
            if is_link && hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                if pointer.is_some_and(|(_, click)| click)
                    && let Run::Text { click, .. } = &mut runs[piece.run]
                {
                    clicked = click.take();
                }
            }
        }
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(runs: Vec<Run>) -> Flow {
        let ctx = Context::default();
        let base = TextStyle { size: 12.0, line_height: LineHeight::Factor(1.5), ..Default::default() };
        let mut result = None;
        ctx.run_ui(Default::default(), |ui| result = Some(flow(ui.ctx(), &runs, &base, 200.0))).textures_delta.clear();
        result.unwrap()
    }

    #[test]
    fn pictures_stand_on_the_line_of_the_letters() {
        // Letters stand 13 px below the top of an 18 px line.
        let flow = lines(vec![Run::text("a", ""), Run::image("smiles/1.gif", vec2(19.0, 19.0))]);
        assert_eq!(flow.size.y, 24.0);
        assert_eq!(flow.pieces.iter().map(|piece| piece.rect.top()).collect::<Vec<_>>(), [6.0, 0.0]);
    }

    #[test]
    fn a_mark_takes_room_beside_the_text_but_no_height() {
        let plain = lines(vec![Run::text("a", "")]).size;
        let marked = lines(vec![Run::mark("channel/NT_NOTIFY.png", 12.0, 3.0, -1.0), Run::text("a", "")]);
        assert_eq!(marked.size, plain + vec2(15.0, 0.0));
        assert_eq!(marked.pieces[0].rect, Rect::from_min_size(pos2(0.0, -1.0), vec2(12.0, 12.0)));
    }

    #[test]
    fn a_line_height_that_is_no_whole_number_rounds_down() {
        // In Chrome 12 px * 4 / 3 are a little less than 16 px, and so there is no whole pixel above the letters.
        let style = run_style("leading-[calc(4/3)]", &TextStyle { size: 12.0, ..Default::default() }).0;
        assert_eq!((baseline("a", &style), line_height("a", &style).round()), (11.0, 16.0));
    }

    #[test]
    fn brackets_stay_with_what_they_enclose() {
        assert_eq!(words("甲（乙丙）。丁"), ["甲", "（乙", "丙）。", "丁"]);
    }

    #[test]
    fn a_line_does_not_break_between_letters_of_different_looks() {
        let ctx = Context::default();
        let base = TextStyle { size: 12.0, ..Default::default() };
        let wrapped = |parts: [&str; 3], room_for: &str| {
            let runs = [Run::text(parts[0], ""), Run::text(parts[1], "italic"), Run::text(parts[2], "")];
            let mut lines = Vec::<(f32, String)>::new();
            ctx.run_ui(Default::default(), |ui| {
                let width = shape(ui.ctx(), room_for, &base, &Limits::NONE).size.x + 1.0;
                for piece in flow(ui.ctx(), &runs, &base, width).pieces {
                    let text = piece.text.unwrap().0;
                    match lines.last_mut() {
                        Some((bottom, line)) if *bottom == piece.rect.bottom() => line.push_str(&text),
                        _ => lines.push((piece.rect.bottom(), text)),
                    }
                }
            })
            .textures_delta
            .clear();
            lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>()
        };
        assert_eq!(wrapped(["my own ", "risk", ") ok"], "my own risk"), ["my own ", "risk) ok"]);
        assert_eq!(wrapped(["my own ", "risk", " ok"], "my own risk "), ["my own risk ", "ok"]);
        // A word that is wider than the whole line breaks where the look changes.
        assert_eq!(wrapped(["aaaaaa", "bbbbbb", ""], "aaaaaa"), ["aaaaaa", "bbbbbb"]);
    }

    #[test]
    fn small_letters_do_not_make_a_line_lower() {
        assert_eq!(lines(vec![Run::text("a", "text-[8px]")]).size.y, 18.0);
        assert_eq!(lines(vec![Run::text("a", "text-[24px]")]).size.y, 36.0);
    }
}
