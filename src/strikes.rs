//! Old Chinese fonts have small pictures of their characters for some sizes, made by hand and without gray. Chrome shows those on Windows,
//! where the outlines of the same characters would be gray and blurred.

use eframe::egui::{
    Color32, ColorImage,
    epaint::text::{GlyphBitmap, RasterizedGlyph},
    vec2,
};
use skrifa::{
    FontRef, MetadataProvider as _,
    bitmap::BitmapData,
    instance::{LocationRef, Size},
};

/// Whether the character belongs to a Chinese text, with its punctuation: letters and digits keep their outlines.
pub fn is_chinese(c: char) -> bool {
    matches!(c, '\u{2010}'..='\u{2027}' | '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// Draws a character with the picture that the font has for exactly this size in pixels, as wide as its outline.
/// `is_bold` makes it bold, like Windows does it: drawn a second time one pixel further right.
pub fn draw(font: &[u8], index: u32, c: char, size: f32, is_bold: bool) -> Option<RasterizedGlyph> {
    let font = FontRef::from_index(font, index).ok()?;
    let strike = font.bitmap_strikes().iter().find(|strike| (strike.ppem() - size).abs() < 0.01)?;
    let glyph = font.charmap().map(c)?;
    let picture = strike.get(glyph)?;
    let BitmapData::Mask(mask) = &picture.data else { return None };
    let old = mask.decode(picture.width, picture.height).ok()?;
    let mut pixels = Vec::new();
    for row in old.chunks(picture.width.max(1) as usize) {
        if is_bold {
            pixels.extend((0..=row.len()).map(|x| row.get(x).copied().unwrap_or(0).max(if x > 0 { row[x - 1] } else { 0 })));
        } else {
            pixels.extend(row);
        }
    }
    let width = picture.width as usize + usize::from(is_bold);
    let bitmap = GlyphBitmap {
        image: ColorImage::new([width, picture.height as usize], pixels.into_iter().map(Color32::from_white_alpha).collect()),
        offset_px: vec2(picture.inner_bearing_x, -picture.inner_bearing_y),
        is_color: false,
    };
    // In this way egui, too, finds how wide an outline is.
    let units = font.metrics(Size::unscaled(), LocationRef::default()).units_per_em;
    let advance_px = font.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(glyph)? * (size / f32::from(units));
    Some(RasterizedGlyph { bitmap, advance_px })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font with 米, 飯 and 國. Only 米 has a picture, of 3 x 2 pixels for the size 12.
    fn font() -> Vec<u8> {
        let words = |words: &[u16]| words.iter().flat_map(|word| word.to_be_bytes()).collect::<Vec<u8>>();
        let longs = |longs: &[u32]| longs.iter().flat_map(|long| long.to_be_bytes()).collect::<Vec<u8>>();
        // 1000 units are as high as a line. The first glyph stands for all characters that are missing.
        let mut head = vec![0; 54];
        head[..4].copy_from_slice(&[0, 1, 0, 0]);
        head[12..16].copy_from_slice(&longs(&[0x5f0f_3cf5]));
        head[18..20].copy_from_slice(&words(&[1000]));
        let mut hhea = vec![0; 36];
        hhea[..4].copy_from_slice(&[0, 1, 0, 0]);
        hhea[34..].copy_from_slice(&words(&[4]));
        let maxp = [longs(&[0x5000]), words(&[4])].concat();
        let hmtx = words(&[1000, 0].repeat(4));
        let groups = [('國', 3), ('米', 1), ('飯', 2)].map(|(c, glyph)| longs(&[c.into(), c.into(), glyph])).concat();
        let cmap = [words(&[0, 1, 3, 10]), longs(&[12]), words(&[12, 0]), longs(&[16 + 36, 0, 3]), groups].concat();
        // One size with one group of pictures, for the glyph 1 only.
        let size = [longs(&[56, 8 + 16, 1, 0]), vec![0; 24], words(&[1, 1]), vec![12, 12, 1, 1]].concat();
        let group = [words(&[1, 1]), longs(&[8]), words(&[1, 1]), longs(&[4, 0, 7])].concat();
        let eblc = [longs(&[0x2_0000, 1]), size, group].concat();
        // Height, width, how far it is to the right and above the line, the width of the character, and the pixels: # . # and . # #
        let ebdt = [longs(&[0x2_0000]), vec![2, 3, 1, 9, 12, 0b1010_0000, 0b0110_0000]].concat();

        let tables: [(&[u8; 4], Vec<u8>); 7] = [(b"EBDT", ebdt), (b"EBLC", eblc), (b"cmap", cmap), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"maxp", maxp)];
        let mut font = [longs(&[0x1_0000]), words(&[7, 64, 2, 48])].concat();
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

    #[test]
    fn a_character_is_drawn_with_the_picture_for_its_size() {
        let glyph = draw(&font(), 0, '米', 12.0, false).expect("a picture");
        assert_eq!(rows(&glyph), ["#.#", ".##"]);
        // The picture begins one pixel to the right, and nine above the line.
        assert_eq!((glyph.bitmap.offset_px.x, glyph.bitmap.offset_px.y), (1.0, -9.0));
        assert_eq!((glyph.advance_px, glyph.bitmap.is_color), (12.0, false));
    }

    #[test]
    fn a_bold_character_is_drawn_twice_beside_itself() {
        let glyph = draw(&font(), 0, '米', 12.0, true).expect("a picture");
        assert_eq!(rows(&glyph), ["####", ".###"]);
        assert_eq!((glyph.bitmap.offset_px.x, glyph.advance_px), (1.0, 12.0));
    }

    #[test]
    fn without_a_picture_for_the_size_the_outline_is_left_to_others() {
        let font = font();
        assert!(draw(&font, 0, '米', 12.0, false).is_some());
        // Another size, one between two sizes, no picture, not in the font, and no font.
        assert!([18.0, 12.4].iter().all(|size| draw(&font, 0, '米', *size, false).is_none()));
        assert!(['飯', '國', '家'].iter().all(|c| draw(&font, 0, *c, 12.0, false).is_none()));
        assert!(draw(&font[..40], 0, '米', 12.0, false).is_none());
    }

    #[test]
    fn letters_and_digits_keep_their_outlines() {
        assert!("窗終層龜〇，。、！（）「」…—".chars().all(is_chinese));
        assert!(!"aZ09 .,!?()éßЖ가😀".chars().any(is_chinese));
    }
}
