//! Draws characters the way the App does on Windows, where egui would do something else.
//!
//! Old Chinese fonts have small pictures of their characters for some sizes, made by hand and without gray. Chrome shows those, also for letters
//! and digits; the outlines of the same characters would be gray and blurred. These fonts have no bold and no slanted characters either.
//! Windows makes them out of the usual ones. For fonts without any pictures Chrome does that itself, a little differently.

use eframe::egui::{
    Color32, ColorImage,
    epaint::text::{GlyphBitmap, HintingTarget, RasterizedGlyph},
    vec2,
};
use skrifa::{
    FontRef, GlyphId, MetadataProvider as _,
    bitmap::{BitmapData, BitmapStrike},
    instance::{LocationRef, Size},
    outline::{DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, Target},
    raw::{TableProvider as _, tables::gasp::GaspRangeBehavior},
    string::StringId,
};
use vello_cpu::{
    Pixmap, RenderContext, RenderSettings, Resources,
    color::{OpaqueColor, Srgb},
    kurbo::{Affine, BezPath, PathEl, Point, Rect, Stroke, flatten},
};

/// What a font has no characters of its own for.
#[derive(Clone, Copy, Debug)]
pub struct Missing {
    pub bold: bool,
    pub slant: bool,
}

/// How far a slanted character leans to the right for each pixel it is high, when Windows makes it and when Chrome does.
const SLOPES: [f32; 2] = [0.364, 0.25];

/// The strength of each pixel, and where the picture begins: to the right of the start of the character, and above the line on which letters stand.
struct Picture {
    width: usize,
    pixels: Vec<u8>,
    left: f32,
    top: f32,
}

impl Picture {
    /// egui wants at least one pixel, also for a space.
    const BLANK: Self = Self { width: 1, pixels: Vec::new(), left: 0.0, top: 0.0 };

    fn new(bounds: Rect, pixels: Vec<u8>) -> Self {
        Self { width: bounds.width() as usize, pixels, left: bounds.x0 as f32, top: -bounds.y0 as f32 }
    }

    /// Moves each row to the right, the higher ones farther, like the outlines that Windows slants.
    fn slanted(self) -> Self {
        let rows: Vec<&[u8]> = self.pixels.chunks(self.width).collect();
        let steps: Vec<f32> = (0..rows.len()).map(|row| ((self.top - row as f32 - 0.5) * SLOPES[0] - 1.0 / 3.0).round()).collect();
        let (last, first) = (steps.first().copied().unwrap_or(0.0), steps.last().copied().unwrap_or(0.0));
        let width = self.width + (last - first) as usize;
        let mut pixels = vec![0; width * rows.len()];
        for ((row, step), line) in rows.iter().zip(&steps).zip(pixels.chunks_mut(width)) {
            line[(step - first) as usize..][..row.len()].copy_from_slice(row);
        }
        Self { width, pixels, left: self.left + first, ..self }
    }

    /// Draws every pixel a second time beside itself.
    fn bold(self) -> Self {
        let mut pixels = Vec::new();
        for row in self.pixels.chunks(self.width) {
            pixels.extend((0..=row.len()).map(|x| row.get(x).copied().unwrap_or(0).max(if x > 0 { row[x - 1] } else { 0 })));
        }
        Self { width: self.width + 1, pixels, ..self }
    }
}

/// Chrome does not use the pictures in these fonts.
const WITHOUT_PICTURES: [&str; 2] = ["Calibri", "Courier New"];

/// Draws a character with the picture that the font has for exactly this size in pixels.
/// Windows never slants the pictures. For the sizes with pictures it draws the outlines without gray, too.
/// At other sizes a character is drawn only when something is missing or its width has to change: egui draws the usual ones.
pub fn draw(font: &[u8], index: u32, c: char, size: f32, missing: Missing) -> Option<RasterizedGlyph> {
    let font = FontRef::from_index(font, index).ok()?;
    let (glyph, strikes) = (font.charmap().map(c)?, font.bitmap_strikes());
    let is_colored = strikes.glyph_for_size(Size::new(size), glyph).is_some_and(|found| !matches!(found.data, BitmapData::Mask(_)));
    if is_colored || font.color_glyphs().get(glyph).is_some() {
        return None;
    }
    let is_whole = has_whole_widths(&font, size);
    let strike = strikes.iter().find(|strike| is_whole && (strike.ppem() - size).abs() < 0.01);
    let found = strike.as_ref().and_then(|strike| self::picture(strike, glyph));
    let edges = match (&strike, is_whole) {
        (Some(_), _) => Gray::Nowhere,
        (None, true) => Gray::Sides,
        (None, false) => Gray::Everywhere,
    };
    let (mut picture, mut advance_px) = match found {
        Some(found) if !missing.slant => found,
        found if is_whole || missing.bold || missing.slant => match (outline(&font, glyph, size, missing, edges), found) {
            (Some((picture, advance)), found) => {
                let whole = found.map_or(advance.round(), |(_, advance)| advance);
                (picture, if is_whole { whole } else { advance })
            }
            // A few outlines cannot be read.
            (None, Some((picture, advance))) => (picture.slanted(), advance),
            (None, None) => return None,
        },
        _ => return None,
    };
    if missing.bold && !strikes.is_empty() {
        picture = picture.bold();
        advance_px += 1.0;
    }
    picture.pixels.resize(picture.pixels.len().max(picture.width), 0);
    let bitmap = GlyphBitmap {
        image: ColorImage::new([picture.width, picture.pixels.len() / picture.width], picture.pixels.into_iter().map(Color32::from_white_alpha).collect()),
        offset_px: vec2(picture.left, -picture.top),
        is_color: false,
    };
    Some(RasterizedGlyph { bitmap, advance_px })
}

/// The width of a character when the font has an outline for it that cannot be read. Windows is less strict than what reads fonts here.
pub fn broken_width(font: &[u8], index: u32, c: char, size: f32) -> Option<f32> {
    let font = FontRef::from_index(font, index).ok()?;
    let (glyph, usual) = (font.charmap().map(c)?, LocationRef::default());
    let outline = font.outline_glyphs().get(glyph)?;
    let is_broken = outline.draw(DrawSettings::unhinted(Size::new(size), usual), &mut Pen(BezPath::new())).is_err();
    let units = f32::from(font.metrics(Size::unscaled(), usual).units_per_em);
    let advance = font.glyph_metrics(Size::unscaled(), usual).advance_width(glyph)?;
    is_broken.then(|| (advance * size / units).round())
}

/// Whether Chrome wants characters as wide as whole pixels at this size. It does so in the whole range of sizes for which a font asks for steps
/// without gray, if the font has pictures for one of them.
fn has_whole_widths(font: &FontRef, size: f32) -> bool {
    let name = font.localized_strings(StringId::FAMILY_NAME).english_or_first().map(|name| name.to_string());
    if name.is_some_and(|name| WITHOUT_PICTURES.contains(&name.as_str())) {
        return false;
    }
    let size = size as u16;
    let mut sizes = size..=size;
    if let Ok(gasp) = font.gasp() {
        let mut first = 0;
        for range in gasp.gasp_ranges() {
            let last = range.range_max_ppem();
            if (first..=last).contains(&size) {
                if range.range_gasp_behavior() == GaspRangeBehavior::GASP_GRIDFIT {
                    sizes = first..=last;
                }
                break;
            }
            first = last.saturating_add(1);
        }
    }
    font.bitmap_strikes().iter().any(|strike| sizes.contains(&(strike.ppem() as u16)))
}

/// The picture of the font, and how wide the character is.
fn picture(strike: &BitmapStrike, glyph: GlyphId) -> Option<(Picture, f32)> {
    let found = strike.get(glyph)?;
    let BitmapData::Mask(mask) = &found.data else { return None };
    let picture = match found.width {
        0 => Picture::BLANK,
        width => Picture { width: width as usize, pixels: mask.decode(width, found.height).ok()?, left: found.inner_bearing_x, top: found.inner_bearing_y },
    };
    Some((picture, found.advance?))
}

/// Where the edges of a character are gray.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gray {
    Nowhere,
    /// Only on the left and the right, so that horizontal lines stay clear.
    Sides,
    Everywhere,
}

struct Pen(BezPath);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x, -y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x, -y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to((x1, -y1), (x, -y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.curve_to((x1, -y1), (x2, -y2), (x, -y));
    }

    fn close(&mut self) {
        self.0.close_path();
    }
}

/// The outline of a character, and how wide it is. It is made bold here only when Chrome does that.
fn outline(font: &FontRef, glyph: GlyphId, size: f32, missing: Missing, edges: Gray) -> Option<(Picture, f32)> {
    let is_for_chrome = font.bitmap_strikes().is_empty();
    let (outlines, usual) = (font.outline_glyphs(), LocationRef::default());
    let units = font.metrics(Size::unscaled(), usual).units_per_em;
    let advance = font.glyph_metrics(Size::unscaled(), usual).advance_width(glyph)? * (size / f32::from(units));
    // Without instructions in the font, egui looks at all of its characters to find some. That takes too long for a single one.
    let options = HintingOptions { engine: Engine::Interpreter, target: if edges == Gray::Nowhere { Target::Mono } else { HintingTarget::default().into() } };
    let hinting = outlines.prefer_interpreter().then(|| HintingInstance::new(&outlines, Size::new(size), usual, options).ok()).flatten();
    let settings = hinting.as_ref().map_or(DrawSettings::unhinted(Size::new(size), usual), |hinting| DrawSettings::hinted(hinting, false));
    let mut pen = Pen(BezPath::new());
    outlines.get(glyph)?.draw(settings, &mut pen).ok()?;
    let mut path = pen.0;
    if missing.slant {
        // Without gray, a small move decides in which row the next step begins. With this one the steps are where Windows has them.
        let left = if edges == Gray::Nowhere { 1.0 / 3.0 } else { 0.0 };
        path.apply_affine(Affine::new([1.0, 0.0, -f64::from(SLOPES[usize::from(is_for_chrome)]), 1.0, -left, 0.0]));
    }
    // From 1/24 of the size for small characters to 1/32 for those of 36 pixels.
    let part = ((size - 9.0) / 27.0).clamp(0.0, 1.0);
    let line = if missing.bold && is_for_chrome { f64::from(size * (1.0 / 24.0 - part * (1.0 / 24.0 - 1.0 / 32.0))) } else { 0.0 };
    Some((if edges == Gray::Everywhere { gray(&path, line) } else { by_rows(&path, edges) }, advance))
}

/// Draws an outline like egui does it, with a line of this width around it.
fn gray(path: &BezPath, line: f64) -> Picture {
    let bounds = path.control_box().inflate(line / 2.0, line / 2.0).expand();
    let (width, height) = (bounds.width() as u16, bounds.height() as u16);
    if path.is_empty() || width == 0 || height == 0 {
        return Picture::BLANK;
    }
    let mut context = RenderContext::new_with(width, height, RenderSettings { num_threads: 0, ..Default::default() });
    context.set_transform(Affine::translate((-bounds.x0, -bounds.y0)));
    context.set_paint(OpaqueColor::<Srgb>::WHITE);
    context.fill_path(path);
    if line > 0.0 {
        context.set_stroke(Stroke::new(line));
        context.stroke_path(path);
    }
    context.flush();
    let mut pixels = Pixmap::new(width, height);
    context.render(&mut pixels, &mut Resources::new());
    Picture::new(bounds, pixels.data_as_u8_slice().as_chunks::<4>().0.iter().map(|pixel| pixel[3]).collect())
}

/// Draws an outline like Windows, which looks only at the middle of each row. Without gray, a pixel is black when its center is inside.
/// Where a thin line passes between two centers, the pixel in its middle is black, so that no line has gaps.
fn by_rows(path: &BezPath, edges: Gray) -> Picture {
    let bounds = path.control_box().expand();
    let (width, height) = (bounds.width() as usize, bounds.height() as usize);
    if path.is_empty() || width == 0 || height == 0 {
        return Picture::BLANK;
    }
    let mut lines: Vec<[Point; 2]> = Vec::new();
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    let origin = bounds.origin().to_vec2();
    flatten(path, 0.02, |part| {
        let next = match part {
            PathEl::MoveTo(point) => {
                start = point - origin;
                last = start;
                return;
            }
            PathEl::LineTo(point) => point - origin,
            _ => start,
        };
        lines.push([last, next]);
        last = next;
    });
    let mut pixels = vec![0u8; width * height];
    for y in 0..height {
        let row = &mut pixels[y * width..][..width];
        for (from, to) in inside(&lines, y as f64 + 0.5) {
            if edges == Gray::Sides {
                for (x, pixel) in row.iter_mut().enumerate().take(to.ceil() as usize).skip(from as usize) {
                    let part = to.min(x as f64 + 1.0) - from.max(x as f64);
                    *pixel = pixel.saturating_add((part * 255.0).round() as u8);
                }
                continue;
            }
            let (first, end) = ((from - 0.5).ceil() as usize, (to - 0.5).ceil() as usize);
            let (first, end) = if first < end { (first, end) } else { (middle(from, to, width), middle(from, to, width) + 1) };
            row[first..end].fill(255);
        }
    }
    // The same from top to bottom, only for the thin lines.
    lines.iter_mut().flatten().for_each(|point| *point = Point::new(point.y, point.x));
    for x in 0..width {
        for (from, to) in inside(&lines, x as f64 + 0.5) {
            if (from - 0.5).ceil() >= (to - 0.5).ceil() {
                pixels[middle(from, to, height) * width + x] = 255;
            }
        }
    }
    Picture::new(bounds, pixels)
}

fn middle(from: f64, to: f64, end: usize) -> usize {
    (f64::midpoint(from, to) as usize).min(end - 1)
}

/// The parts of a row at the height `y` that are inside of the outline.
fn inside(lines: &[[Point; 2]], y: f64) -> Vec<(f64, f64)> {
    let crosses = lines.iter().filter(|[a, b]| (a.y <= y) != (b.y <= y));
    let mut crossings: Vec<(f64, i32)> = crosses.map(|[a, b]| (a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x), if a.y < b.y { 1 } else { -1 })).collect();
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut parts, mut from, mut depth) = (Vec::new(), 0.0, 0);
    for (x, turn) in crossings {
        if depth == 0 {
            from = x;
        }
        depth += turn;
        if depth == 0 {
            parts.push((from, x));
        }
    }
    parts
}

#[cfg(test)]
pub fn has_whole_widths_at(font: &[u8], index: u32, size: f32) -> bool {
    FontRef::from_index(font, index).is_ok_and(|font| has_whole_widths(&font, size))
}

/// For which sizes a font wants steps, gray or both, the sizes of its pictures, and the sizes with whole widths.
#[cfg(test)]
pub fn rules(font: &[u8], index: u32) -> String {
    let Ok(font) = FontRef::from_index(font, index) else { return "the font cannot be read".into() };
    let ranges: Vec<String> = font.gasp().iter().flat_map(|gasp| gasp.gasp_ranges()).map(|range| format!("to {} {:?}", range.range_max_ppem(), range.range_gasp_behavior())).collect();
    let pictures: Vec<f32> = font.bitmap_strikes().iter().map(|strike| strike.ppem()).collect();
    let whole: Vec<u16> = (6..=60).filter(|size| has_whole_widths(&font, f32::from(*size))).collect();
    format!("gasp {ranges:?}, pictures {pictures:?}, whole widths {whole:?}")
}

/// What a font has for a character, for a test that finds something wrong on another computer.
#[cfg(test)]
pub fn describe(font: &[u8], index: u32, c: char, size: f32) -> String {
    let Ok(font) = FontRef::from_index(font, index) else { return "the font cannot be read".into() };
    let Some(glyph) = font.charmap().map(c) else { return "no glyph".into() };
    let (outlines, usual) = (font.outline_glyphs(), LocationRef::default());
    let advance = font.glyph_metrics(Size::unscaled(), usual).advance_width(glyph);
    let picture = font.bitmap_strikes().glyph_for_size(Size::new(size), glyph).map(|found| (found.width, found.height, found.advance));
    let options = HintingOptions { engine: Engine::Interpreter, target: Target::Mono };
    let hinting = HintingInstance::new(&outlines, Size::new(size), usual, options);
    let draw = |settings: DrawSettings| {
        let mut pen = Pen(BezPath::new());
        outlines.get(glyph).map(|outline| outline.draw(settings, &mut pen).map(|_| (pen.0.elements().len(), pen.0.control_box())).map_err(|error| error.to_string()))
    };
    let hinted = hinting.as_ref().map(|hinting| draw(DrawSettings::hinted(hinting, false))).map_err(ToString::to_string);
    format!("glyph {glyph}, {advance:?} wide, picture {picture:?}, hinted {hinted:?}, unhinted {:?}", draw(DrawSettings::unhinted(Size::new(size), usual)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vello_cpu::kurbo::Shape as _;

    const NONE: Missing = Missing { bold: false, slant: false };
    const BOLD: Missing = Missing { bold: true, slant: false };
    const SLANT: Missing = Missing { bold: false, slant: true };

    /// A font with 米, a, a space, 飯 and 國. The first three have pictures for the size 12, 米 one of 3 x 2 pixels. 飯 has only an outline, and 國 nothing.
    fn font() -> Vec<u8> {
        make_font(true, "Rice")
    }

    fn make_font(has_pictures: bool, name: &str) -> Vec<u8> {
        make_font_with(has_pictures, name, false)
    }

    /// `is_broken`: the outlines of 米 and 飯 are cut off.
    fn make_font_with(has_pictures: bool, name: &str, is_broken: bool) -> Vec<u8> {
        let words = |words: &[u16]| words.iter().flat_map(|word| word.to_be_bytes()).collect::<Vec<u8>>();
        let longs = |longs: &[u32]| longs.iter().flat_map(|long| long.to_be_bytes()).collect::<Vec<u8>>();
        // 1000 units are as high as a line. The first glyph stands for all characters that are missing.
        let mut head = vec![0; 54];
        head[..4].copy_from_slice(&[0, 1, 0, 0]);
        head[12..16].copy_from_slice(&longs(&[0x5f0f_3cf5]));
        head[18..20].copy_from_slice(&words(&[1000]));
        let mut hhea = vec![0; 36];
        hhea[..4].copy_from_slice(&[0, 1, 0, 0]);
        hhea[34..].copy_from_slice(&words(&[6]));
        let maxp = [longs(&[0x1_0000]), words(&[6, 4, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0])].concat();
        // The outline of a is wider than its picture, and that of the space narrower.
        let hmtx = words(&[1000, 0, 1000, 0, 560, 0, 240, 0, 1000, 250, 960, 0]);
        // An upright bar, from 250 to 500 units and 750 high.
        let bar = [words(&[1, 250, 0, 500, 750, 3, 0]), vec![1; 4], words(&[250, 250, 0, 0u16.wrapping_sub(250)]), words(&[0, 0, 750, 0])].concat();
        // Places in pairs of bytes: only the fifth glyph has an outline.
        let end = bar.len() as u16 / 2;
        let (bar, loca) = if is_broken { (bar[..14].repeat(2), words(&[0, 0, 7, 7, 7, 14, 14])) } else { (bar, words(&[0, 0, 0, 0, 0, end, end])) };
        let groups = [(' ', 3), ('a', 2), ('國', 5), ('米', 1), ('飯', 4)].map(|(c, glyph)| longs(&[c.into(), c.into(), glyph])).concat();
        let cmap = [words(&[0, 1, 3, 10]), longs(&[12]), words(&[12, 0]), longs(&[16 + 60, 0, 5]), groups].concat();
        // One size with one group of pictures, for the glyphs 1 to 3.
        let size = [longs(&[56, 8 + 24, 1, 0]), vec![0; 24], words(&[1, 3]), vec![12, 12, 1, 1]].concat();
        let group = [words(&[1, 3]), longs(&[8]), words(&[1, 1]), longs(&[4, 0, 7, 14, 19])].concat();
        let eblc = [longs(&[0x2_0000, 1]), size, group].concat();
        // Height, width, how far it is to the right and above the line, the width of the character, and the pixels: # . # and . # #
        let rice = vec![2, 3, 1, 9, 12, 0b1010_0000, 0b0110_0000];
        let a = vec![2, 2, 0, 5, 6, 0b0100_0000, 0b1100_0000];
        let ebdt = [longs(&[0x2_0000]), rice, a, vec![0, 0, 0, 0, 3]].concat();

        // Up to 8 pixels gray without steps, up to 24 steps without gray, and then both.
        let gasp = words(&[0, 3, 8, 2, 24, 1, 0xffff, 3]);
        let letters: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let names = [words(&[0, 1, 18, 3, 1, 0x409, 1, letters.len() as u16, 0]), letters].concat();
        let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
            (b"EBDT", ebdt),
            (b"EBLC", eblc),
            (b"cmap", cmap),
            (b"gasp", gasp),
            (b"glyf", bar),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"loca", loca),
            (b"maxp", maxp),
            (b"name", names),
        ];
        if !has_pictures {
            tables.drain(..2);
        }
        let mut font = [longs(&[0x1_0000]), words(&[tables.len() as u16, 0, 0, 0])].concat();
        let mut place = 12 + 16 * tables.len();
        for (name, table) in &tables {
            font.extend([name.to_vec(), longs(&[0, place as u32, table.len() as u32])].concat());
            place += table.len().next_multiple_of(4);
        }
        for (_, mut table) in tables {
            table.resize(table.len().next_multiple_of(4), 0);
            font.extend(table);
        }
        font
    }

    /// The rows of a picture, with a sign for each pixel.
    fn rows(glyph: &RasterizedGlyph) -> Vec<String> {
        let image = &glyph.bitmap.image;
        let sign = |pixel: &eframe::egui::Color32| match pixel.to_array() {
            [0, 0, 0, 0] => '.',
            [255, 255, 255, 255] => '#',
            _ => '?',
        };
        image.pixels().chunks(image.width()).map(|row| row.iter().map(sign).collect()).collect()
    }

    /// The ")" of MingLiU on Windows is like that.
    #[test]
    fn a_character_with_a_broken_outline_is_not_lost() {
        let font = make_font_with(true, "Rice", true);
        assert_eq!(['米', '飯'].map(|c| broken_width(&font, 0, c, 18.0)), [Some(18.0), Some(18.0)]);
        assert_eq!(['米', '飯'].map(|c| broken_width(&make_font(true, "Rice"), 0, c, 18.0)), [None, None]);
        // Its picture is slanted instead: the row that is higher moves farther.
        let upright = draw(&font, 0, '米', 12.0, NONE).unwrap();
        let slanted = draw(&font, 0, '米', 12.0, SLANT).expect("its picture");
        assert_eq!(slanted.advance_px, upright.advance_px);
        let count = |glyph: &RasterizedGlyph| glyph.bitmap.image.pixels().iter().filter(|pixel| pixel.a() == 255).count();
        assert_eq!((count(&slanted), slanted.bitmap.image.height()), (count(&upright), upright.bitmap.image.height()));
        assert!(slanted.bitmap.offset_px.x > upright.bitmap.offset_px.x);
        // Without a picture somebody else has to help.
        assert!(draw(&font, 0, '飯', 12.0, NONE).is_none());
    }

    #[test]
    fn a_character_is_drawn_with_the_picture_for_its_size() {
        let glyph = draw(&font(), 0, '米', 12.0, NONE).expect("a picture");
        assert_eq!(rows(&glyph), ["#.#", ".##"]);
        // The picture begins one pixel to the right, and nine above the line.
        assert_eq!((glyph.bitmap.offset_px.x, glyph.bitmap.offset_px.y), (1.0, -9.0));
        assert_eq!((glyph.advance_px, glyph.bitmap.is_color), (12.0, false));
    }

    #[test]
    fn letters_and_spaces_are_as_wide_as_their_pictures_say() {
        let glyph = draw(&font(), 0, 'a', 12.0, NONE).expect("a picture");
        assert_eq!((rows(&glyph), glyph.advance_px), (vec![".#".to_owned(), "##".to_owned()], 6.0));
        // egui wants at least one pixel.
        let space = draw(&font(), 0, ' ', 12.0, NONE).expect("a picture");
        assert_eq!((rows(&space), space.advance_px), (vec![".".to_owned()], 3.0));
    }

    #[test]
    fn a_bold_character_is_drawn_twice_and_takes_one_pixel_more() {
        let glyph = draw(&font(), 0, '米', 12.0, BOLD).expect("a picture");
        assert_eq!(rows(&glyph), ["####", ".###"]);
        assert_eq!((glyph.bitmap.offset_px.x, glyph.advance_px), (1.0, 13.0));
    }

    #[test]
    fn at_a_size_with_pictures_the_other_characters_are_black_too() {
        let glyph = draw(&font(), 0, '飯', 12.0, NONE).expect("an outline");
        assert_eq!((rows(&glyph), glyph.advance_px), (vec!["###".to_owned(); 9], 12.0));
        assert_eq!((glyph.bitmap.offset_px.x, glyph.bitmap.offset_px.y), (3.0, -9.0));
        // Nothing to see, but as wide as whole pixels.
        let empty = draw(&font(), 0, '國', 12.0, BOLD).expect("its room");
        assert_eq!((rows(&empty), empty.advance_px), (vec!["..".to_owned()], 13.0));
    }

    #[test]
    fn a_slanted_character_has_steps_instead_of_gray() {
        let glyph = draw(&font(), 0, '飯', 12.0, SLANT).expect("an outline");
        // Where the bar begins in each row, from the top. Upright it begins at 3.
        let starts: Vec<f32> = rows(&glyph).iter().map(|row| row.find("###").expect("three pixels") as f32 + glyph.bitmap.offset_px.x).collect();
        assert_eq!((starts, glyph.advance_px), (vec![6.0, 5.0, 5.0, 5.0, 4.0, 4.0, 4.0, 3.0, 3.0], 12.0));
        assert!(rows(&glyph).iter().all(|row| row.matches('#').count() == 3 && !row.contains('?')));
        // Its picture is not used, because Windows does not do that either.
        assert!(rows(&draw(&font(), 0, '米', 12.0, SLANT).expect("an outline")).iter().all(|row| !row.contains('#')));
        let bold = draw(&font(), 0, '飯', 12.0, Missing { bold: true, slant: true }).expect("an outline");
        assert_eq!((rows(&bold)[8].trim_matches('.'), bold.advance_px), ("####", 13.0));
    }

    #[test]
    fn a_slanted_character_is_as_wide_as_the_usual_one() {
        // The outlines alone would be 6.7 and 2.9 pixels wide.
        assert_eq!(draw(&font(), 0, 'a', 12.0, SLANT).expect("its room").advance_px, 6.0);
        assert_eq!(draw(&font(), 0, ' ', 12.0, Missing { bold: true, slant: true }).expect("its room").advance_px, 4.0);
    }

    #[test]
    fn near_the_sizes_with_pictures_all_widths_are_whole() {
        // 9.6 pixels, and the bar has gray edges.
        let glyph = draw(&font(), 0, '國', 10.0, NONE).expect("its room");
        assert_eq!(glyph.advance_px, 10.0);
        let bar = draw(&font(), 0, '飯', 10.0, NONE).expect("an outline");
        assert!(rows(&bar).iter().any(|row| row.contains('?')), "{:?}", rows(&bar));
        assert_eq!((bar.advance_px, draw(&font(), 0, '國', 10.0, BOLD).expect("its room").advance_px), (10.0, 11.0));
    }

    #[test]
    fn near_the_sizes_with_pictures_only_the_sides_are_gray() {
        // The bar goes from 3.25 to 6.5 and is 9.75 high.
        let bar = draw(&font(), 0, '飯', 13.0, NONE).expect("an outline").bitmap.image;
        let strengths: Vec<Vec<u8>> = bar.pixels().chunks(bar.width()).map(|row| row.iter().map(|pixel| pixel.a()).collect()).collect();
        assert_eq!(strengths, vec![vec![191, 255, 255, 128]; 10]);
        // Large characters are smooth everywhere.
        let bar = draw(&font(), 0, '飯', 25.0, BOLD).expect("an outline").bitmap.image;
        assert!((1..255).contains(&bar.pixels()[2].a()), "{:?}", bar.pixels()[2]);
    }

    #[test]
    fn two_fonts_never_use_their_pictures() {
        for name in ["Calibri", "Courier New"] {
            assert!(draw(&make_font(true, name), 0, '米', 12.0, NONE).is_none());
        }
        assert!(draw(&make_font(true, "Calibri Light"), 0, '米', 12.0, NONE).is_some());
    }

    #[test]
    fn thin_lines_do_not_vanish_between_the_pixels() {
        let line = |x0: f64, y0: f64, x1: f64, y1: f64| {
            let picture = by_rows(&Rect::new(x0, y0, x1, y1).to_path(0.1), Gray::Nowhere);
            picture.pixels.iter().filter(|pixel| **pixel == 255).count()
        };
        assert_eq!(line(0.0, 0.6, 5.0, 0.9), 5);
        assert_eq!(line(1.1, 0.0, 1.4, 7.0), 7);
        assert_eq!(line(0.0, 0.0, 4.0, 3.0), 12);
    }

    #[test]
    fn an_outline_becomes_bold_like_a_picture() {
        let glyph = draw(&font(), 0, '飯', 8.0, BOLD).expect("an outline");
        assert_eq!(rows(&glyph), ["###"; 6]);
        assert_eq!((glyph.bitmap.offset_px.x, glyph.bitmap.offset_px.y, glyph.advance_px), (2.0, -6.0, 9.0));
    }

    #[test]
    fn an_outline_leans_to_the_right() {
        let glyph = draw(&font(), 0, '飯', 8.0, SLANT).expect("an outline");
        let rows = rows(&glyph);
        assert!(rows[0].ends_with('?') && rows[0].starts_with("."), "{rows:?}");
        assert!(rows[5].ends_with("..") && !rows[5].starts_with('.'), "{rows:?}");
        assert_eq!((glyph.bitmap.offset_px.x, glyph.advance_px), (2.0, 8.0));
    }

    #[test]
    fn a_font_without_any_pictures_gets_the_looks_of_chrome() {
        let font = make_font(false, "Rice");
        assert!(draw(&font, 0, '飯', 8.0, NONE).is_none());
        // The outline grows by a sixth of a pixel to all sides, and the character stays as wide as it was.
        let bold = draw(&font, 0, '飯', 8.0, BOLD).expect("an outline");
        assert_eq!((bold.bitmap.offset_px.x, bold.bitmap.offset_px.y, bold.advance_px), (1.0, -7.0, 8.0));
        assert!(rows(&bold)[1..7].iter().all(|row| row == "?##?"), "{:?}", rows(&bold));
        // One pixel to the right for four up.
        let width = |font: &[u8]| rows(&draw(font, 0, '飯', 8.0, SLANT).expect("an outline"))[0].len();
        assert_eq!((width(&font), width(&self::font())), (4, 5));
    }

    #[test]
    fn what_is_not_missing_is_left_to_others() {
        let font = font();
        assert!(draw(&font, 0, '米', 12.0, NONE).is_some());
        // A small and a large size, not in the font, and no font.
        assert!([8.0, 25.0].iter().all(|size| draw(&font, 0, '米', *size, NONE).is_none()));
        assert!([NONE, BOLD, SLANT].iter().all(|missing| draw(&font, 0, '家', 12.0, *missing).is_none()));
        assert!(draw(&font[..40], 0, '米', 12.0, NONE).is_none());
    }
}
