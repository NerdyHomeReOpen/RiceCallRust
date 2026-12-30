//! Text uses the fonts of the operating system, in the order the App's `font-family: arial, sans-serif`
//! resolves to: Arial for Latin, then the system's Traditional Chinese font. Files are memory-mapped, not copied.

use std::sync::{Arc, LazyLock, Mutex};

use eframe::egui::{
    ColorImage, Context, FontData, FontFamily,
    epaint::text::{FallbackRequest, FontInsert, FontPriority, FontProvider, GlyphBitmap, GlyphRasterizer, InsertFontFamily, RasterizedGlyph},
    Vec2, vec2,
};
use fontique::{
    Attributes, Collection, CollectionOptions, FallbackKey, FontStyle, FontWeight, FontWidth, GenericFamily, Language, QueryFamily,
    QueryFont, QueryStatus, Script, SourceCache, SourceCacheOptions,
};
use skrifa::MetadataProvider as _;

use crate::{
    assets, strikes,
    text::rich::{FONTS, emoji_code, picture_of},
};

const LATIN: &[&str] = &["Arial", "Liberation Sans", "Arimo", "Helvetica"];
const MONOSPACE: &[&str] = &["SF Mono", "Menlo", "Cascadia Mono", "Consolas", "DejaVu Sans Mono", "Liberation Mono"];
const CHINESE: &[&str] = &["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC", "Noto Sans TC", "Heiti TC"];

/// Whether characters are drawn as [`strikes`] does it.
pub const LIKE_WINDOWS: bool = cfg!(windows);

/// The family for a look. Its name says what [`SystemFonts`] has to search.
pub fn family(is_mono: bool, choice: Option<u8>, is_bold: bool, is_slanted: bool) -> FontFamily {
    static NAMES: LazyLock<Vec<[Arc<str>; 4]>> = LazyLock::new(|| {
        let names = [String::new(), "mono".to_owned()].into_iter().chain((0..FONTS.len()).map(|index| format!("choice-{index}")));
        names.map(|name| ["", "+bold", "+slanted", "+bold+slanted"].map(|look| format!("{name}{look}").into())).collect()
    });
    let place = choice.map(|index| usize::from(index) + 2).filter(|place| *place < NAMES.len()).unwrap_or(usize::from(is_mono));
    match (place, usize::from(is_bold) + 2 * usize::from(is_slanted)) {
        (0, 0) => FontFamily::Proportional,
        (1, 0) => FontFamily::Monospace,
        (place, look) => FontFamily::Name(NAMES[place][look].clone()),
    }
}

/// What a family of [`family`] means: whether it is bold and slanted, and the fonts that come first.
fn wishes(family: &FontFamily) -> (bool, bool, Vec<&'static str>) {
    let name = match family {
        FontFamily::Name(name) => name.as_ref(),
        FontFamily::Monospace => "mono",
        FontFamily::Proportional => "",
    };
    let (name, looks) = name.split_once('+').unwrap_or((name, ""));
    let choice = name.strip_prefix("choice-").and_then(|index| index.parse::<usize>().ok());
    let fonts = match choice.and_then(|index| FONTS.get(index)) {
        Some((_, list)) => list.split(',').map(|name| name.trim().trim_matches('"')).collect(),
        None if name == "mono" => MONOSPACE.to_vec(),
        None => Vec::new(),
    };
    (looks.contains("bold"), looks.contains("slanted"), fonts)
}

/// Whether nobody sees the character.
fn is_empty(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// The font that all texts have, empty for the usual ones.
static CHOSEN: Mutex<String> = Mutex::new(String::new());

struct SystemFonts(Mutex<(Collection, SourceCache)>);

fn can_render(font: &QueryFont, c: char) -> bool {
    let Ok(face) = skrifa::FontRef::from_index(font.blob.as_ref(), font.index) else { return false };
    let Some(glyph) = face.charmap().map(c) else { return false };
    face.outline_glyphs().get(glyph).is_some()
        || face.color_glyphs().get(glyph).is_some()
        || face.bitmap_strikes().glyph_for_size(skrifa::instance::Size::unscaled(), glyph).is_some()
}

impl SystemFonts {
    fn new() -> Self {
        Self(Mutex::new((Collection::new(CollectionOptions { shared: false, system_fonts: true }), SourceCache::new(SourceCacheOptions::default()))))
    }

    /// The first font that has this character: the chosen one, then those of the look, `names` and what the system has.
    fn query(&self, c: char, family: &FontFamily, names: &[&str], chosen: &str) -> Option<(QueryFont, String)> {
        let mut fonts = self.0.lock().unwrap();
        let (collection, cache) = &mut *fonts;
        let (is_bold, is_slanted, first) = wishes(family);
        let weight = if is_bold { FontWeight::BOLD } else { FontWeight::NORMAL };
        let style = if is_slanted { FontStyle::Italic } else { FontStyle::Normal };

        let mut found = None;
        let mut query = collection.query(cache);
        let generic = [GenericFamily::SansSerif, GenericFamily::SystemUi, GenericFamily::Emoji, GenericFamily::Serif];
        let chosen = Some(chosen).filter(|name| !name.is_empty() && first.is_empty());
        query.set_families(chosen.iter().chain(&first).chain(names).map(|n| QueryFamily::Named(n)).chain(generic.map(QueryFamily::Generic)));
        query.set_attributes(Attributes::new(FontWidth::NORMAL, style, weight));
        query.set_fallbacks(FallbackKey::new(Script::from_bytes(*b"Hani"), Language::parse("zh-TW").ok().as_ref()));
        query.matches_with(|font| {
            if !can_render(font, c) {
                return QueryStatus::Continue;
            }
            found = Some(font.clone());
            QueryStatus::Stop
        });
        drop(query);

        let font = found?;
        let name = format!("{}:{}:{}", collection.family_name(font.family.0).unwrap_or("?"), font.family.1, font.index);
        Some((font, name))
    }

    fn find(&self, c: char, family: &FontFamily, names: &[&str]) -> Option<FontInsert> {
        let chosen = CHOSEN.lock().unwrap().clone();
        let (font, name) = self.query(c, family, names, &chosen)?;
        let (blob, _) = font.blob.into_raw_parts();
        Some(FontInsert {
            name,
            data: FontData::from_blob(blob, font.index),
            families: vec![InsertFontFamily { family: family.clone(), priority: FontPriority::Lowest }],
        })
    }

    /// Draws a character like Windows, or nothing when egui does that, too.
    fn draw(&self, cluster: &str, family: &FontFamily, size: f32, chosen: &str) -> Option<RasterizedGlyph> {
        let (font, c) = self.font_of(cluster, family, chosen)?;
        let draw = |font: &QueryFont| {
            let missing = strikes::Missing { bold: font.synthesis.embolden(), slant: font.synthesis.skew().is_some() };
            strikes::draw(font.blob.as_ref(), font.index, c, size, missing)
        };
        draw(&font).or_else(|| {
            // The ")" of MingLiU cannot be read. The font beside it in the same file helps, or nothing would be there.
            let advance_px = strikes::broken_width(font.blob.as_ref(), font.index, c, size)?;
            let (other, _) = self.query(c, family, CHINESE, "PMingLiU")?;
            Some(RasterizedGlyph { advance_px, ..draw(&other)? })
        })
    }

    /// The font for a character that is not left to egui.
    fn font_of(&self, cluster: &str, family: &FontFamily, chosen: &str) -> Option<(QueryFont, char)> {
        let mut chars = cluster.chars();
        // egui knows the width of special spaces and the characters without any.
        let c = chars.next().filter(|c| (matches!(c, ' ' | '\u{3000}') || !is_empty(*c)) && chars.next().is_none())?;
        // The same font that egui takes: one of the two that a family starts with, or another one.
        let usual = [('a', LATIN), ('語', CHINESE)].into_iter().filter_map(|(c, names)| self.query(c, family, names, chosen));
        let (font, _) = usual.into_iter().find(|(font, _)| can_render(font, c)).or_else(|| self.query(c, family, CHINESE, chosen))?;
        Some((font, c))
    }

    /// The heights of the fonts for Latin and for Chinese texts.
    fn heights(&self, chosen: &str) -> [Metrics; 2] {
        [('a', LATIN, ARIAL), ('語', CHINESE, PINGFANG)].map(|(c, names, usual)| {
            let height = self.query(c, &FontFamily::Proportional, names, chosen).and_then(|(font, _)| {
                let metrics = skrifa::FontRef::from_index(font.blob.as_ref(), font.index).ok()?.metrics(skrifa::instance::Size::new(1.0), skrifa::instance::LocationRef::default());
                Some([metrics.ascent, -metrics.descent, metrics.leading])
            });
            height.unwrap_or(usual)
        })
    }
}

impl FontProvider for SystemFonts {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let latin = self.find('a', family, LATIN);
        let chinese = self.find('語', family, CHINESE);
        latin.into_iter().chain(chinese).collect()
    }

    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        self.find(request.cluster.chars().next()?, request.family, CHINESE)
    }
}

pub fn install(ctx: &Context) {
    let fonts = Arc::new(SystemFonts::new());
    crate::dom::set_metrics(fonts.heights(&CHOSEN.lock().unwrap()));
    ctx.set_font_providers(vec![fonts.clone()]);
    let mut rasterizers = vec![GlyphRasterizer::new("ricecall::emoji", |request| draw_emoji(request.cluster).or_else(|| draw_picture(request.cluster)))];
    if LIKE_WINDOWS {
        rasterizers.push(GlyphRasterizer::new("ricecall::strikes", move |request| {
            let chosen = CHOSEN.lock().unwrap().clone();
            fonts.draw(request.cluster, request.family, request.font_size_px, &chosen)
        }));
    }
    ctx.set_glyph_rasterizers(rasterizers.into_iter().map(|rasterizer| rasterizer.with_priority(FontPriority::Highest)).collect());
}

/// The App's emoji as characters of an editor, see [`crate::text::rich::emoji`].
fn draw_emoji(cluster: &str) -> Option<RasterizedGlyph> {
    const SIZE: f32 = 19.0;
    /// From the baseline to the top, so that the picture stands in the middle of a line of 13 px.
    const TOP: f32 = -14.0;
    let code = emoji_code(cluster.chars().next()?)?;
    let scale = crate::dom::scale();
    let side = (SIZE * scale).round() as u32;
    let pixels = assets::pixels(&format!("smiles/{code}.gif"))?;
    let pixels = image::imageops::resize(&pixels, side, side, image::imageops::FilterType::Triangle);
    let bitmap = GlyphBitmap {
        image: ColorImage::from_rgba_unmultiplied([side as usize; 2], pixels.as_raw()),
        offset_px: vec2(0.0, (TOP * scale).round()),
        is_color: true,
    };
    Some(RasterizedGlyph { bitmap, advance_px: side as f32 })
}

/// Width and height of a picture within an editor.
pub fn picture_size(address: &str) -> Vec2 {
    const MOST: Vec2 = vec2(240.0, 160.0);
    let size = assets::pixels(address).map_or(Vec2::splat(24.0), |pixels| vec2(pixels.width() as f32, pixels.height() as f32));
    size * (MOST / size).min_elem().min(1.0)
}

fn draw_picture(cluster: &str) -> Option<RasterizedGlyph> {
    let address = picture_of(cluster.chars().next()?)?.address;
    let scale = crate::dom::scale();
    let size = picture_size(&address) * scale;
    let [width, height] = [size.x, size.y].map(|side| side.round().max(1.0) as u32);
    let pixels = match assets::pixels(&address) {
        Some(pixels) => image::imageops::thumbnail(&pixels, width, height),
        // Until it is here, or when it cannot be read.
        None => image::RgbaImage::from_pixel(width, height, image::Rgba([128, 128, 128, 80])),
    };
    let bitmap = GlyphBitmap {
        image: ColorImage::from_rgba_unmultiplied([width as usize, height as usize], pixels.as_raw()),
        offset_px: vec2(0.0, (-12.0 * scale).round()),
        is_color: true,
    };
    Some(RasterizedGlyph { bitmap, advance_px: width as f32 })
}

/// Uses `family` for all texts; an empty name stands for the usual fonts of the language.
pub fn choose(ctx: &Context, family: &str, locale: &str) {
    let family = if family.is_empty() { default_font(locale, cfg!(windows)) } else { family };
    if std::mem::replace(&mut *CHOSEN.lock().unwrap(), family.to_owned()) != family {
        install(ctx);
    }
}

/// The font of a user who has not chosen one, empty for the usual ones.
fn default_font(locale: &str, is_windows: bool) -> &'static str {
    match locale {
        "zh-TW" if is_windows => "PMingLiU",
        "zh-CN" if is_windows => "SimSun",
        _ => "",
    }
}

/// Ascent, descent and line gap of a font for a size of 1.
pub type Metrics = [f32; 3];

pub const ARIAL: Metrics = [0.905, 0.212, 0.033];
pub const PINGFANG: Metrics = [1.06, 0.34, 0.0];

/// Names of the installed font families in alphabetical order.
pub fn families() -> Vec<String> {
    static NAMES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let mut collection = Collection::new(CollectionOptions { shared: false, system_fonts: true });
        // Names that start with a dot are for the system itself.
        let mut names: Vec<String> = collection.family_names().filter(|name| !name.starts_with('.')).map(str::to_owned).collect();
        names.sort_unstable();
        names.dedup();
        names
    });
    NAMES.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_has_a_font_of_its_own_on_windows() {
        assert_eq!(["zh-TW", "zh-CN", "en-US"].map(|locale| default_font(locale, true)), ["PMingLiU", "SimSun", ""]);
        assert_eq!(default_font("zh-TW", false), "");
    }

    #[test]
    fn a_family_says_how_its_characters_look() {
        let looks = |is_mono, choice, is_bold, is_slanted| {
            let (bold, slanted, fonts) = wishes(&family(is_mono, choice, is_bold, is_slanted));
            (bold, slanted, fonts.first().copied().unwrap_or_default())
        };
        assert_eq!(family(false, None, false, false), FontFamily::Proportional);
        assert_eq!(looks(false, None, true, true), (true, true, ""));
        assert_eq!(looks(true, None, false, true), (false, true, MONOSPACE[0]));
        assert_eq!(looks(true, None, true, false), (true, false, MONOSPACE[0]));
        let first = FONTS[1].1.split(',').next().unwrap().trim_matches('"');
        assert_eq!(looks(false, Some(1), false, false), (false, false, first));
        assert_eq!(looks(false, Some(1), true, true), (true, true, first));
    }

    #[test]
    fn colors_and_characters_that_nobody_sees_are_left_to_egui() {
        let (fonts, family) = (SystemFonts::new(), family(false, None, true, true));
        for text in ["😀", "\t", "\u{ad}", "\u{200b}", "\u{2009}", "\u{202f}", "\u{feff}", "語\u{fe00}"] {
            assert!(fonts.draw(text, &family, 12.0, "PMingLiU").is_none(), "{text:?}");
        }
    }

    /// With the fonts of Windows that this computer has. The size is 12 or 15 pixels, for a scale of 100% and 125%.
    #[test]
    fn texts_in_the_fonts_of_windows_have_no_gray_and_whole_widths() {
        let fonts = SystemFonts::new();
        let mut wrong = Vec::new();
        for name in ["PMingLiU", "MingLiU", "SimSun"] {
            for (size, is_bold, is_slanted) in [12.0, 15.0].into_iter().flat_map(|size| [(false, false), (true, false), (false, true), (true, true)].map(|(bold, slanted)| (size, bold, slanted))) {
                let family = family(false, None, is_bold, is_slanted);
                let is_here = fonts.query('語', &family, &[], name).is_some_and(|(_, found)| found.starts_with(&format!("{name}:")));
                if !is_here {
                    println!("{name} is not here");
                    continue;
                }
                let is_clear = |glyph: &RasterizedGlyph| glyph.bitmap.image.pixels().iter().all(|pixel| [0, 255].contains(&pixel.a()));
                let mut count = 0;
                for c in ('\u{4e00}'..='\u{9fff}').step_by(7) {
                    let Some(glyph) = fonts.draw(&c.to_string(), &family, size, name).filter(is_clear) else { continue };
                    count += 1;
                    assert_eq!(glyph.advance_px, size + f32::from(is_bold), "{name} {c}");
                }
                let clear = |c: char| fonts.draw(&c.to_string(), &family, size, name).filter(is_clear);
                let letters: Vec<RasterizedGlyph> = (' '..='~').filter_map(clear).collect();
                println!("{name} {size} {is_bold} {is_slanted}: {count} Chinese characters, {} letters and signs", letters.len());
                assert!(count > 2900, "{name} {size}: only {count}");
                // Some versions of SimSun have no pictures of letters.
                assert!(letters.iter().all(|glyph| glyph.advance_px.fract() == 0.0), "{name} {size}");
                for c in (' '..='~').filter(|c| name != "SimSun" && clear(*c).is_none()) {
                    let font = fonts.font_of(&c.to_string(), &family, name).map(|(font, _)| strikes::describe(font.blob.as_ref(), font.index, c, size));
                    let drawn = fonts.draw(&c.to_string(), &family, size, name).map(|glyph| glyph.bitmap.image.pixels().iter().filter(|pixel| ![0, 255].contains(&pixel.a())).count());
                    wrong.push(format!("{name} {size}, bold {is_bold}, slanted {is_slanted}: {c:?} has {drawn:?} gray pixels, or is not drawn; {}", font.unwrap_or("without a font".into())));
                }
                // There are no pictures for this size, but the widths are the same kind. Large characters are left to egui.
                let widths: Vec<Option<f32>> = "語RiceCall 09".chars().map(|c| fonts.draw(&c.to_string(), &family, 18.0, name).map(|glyph| glyph.advance_px)).collect();
                let is_right = widths[0] == Some(18.0 + f32::from(is_bold)) && widths.iter().all(|width| width.is_some_and(|width| width.fract() == 0.0));
                let (font, _) = fonts.font_of("語", &family, name).unwrap();
                // SimSun has whole widths up to 24 pixels or up to 17, as its version says.
                if !is_right && (name != "SimSun" || strikes::has_whole_widths_at(font.blob.as_ref(), font.index, 18.0)) {
                    wrong.push(format!("{name} 18, bold {is_bold}, slanted {is_slanted}: {widths:?} wide; {}", strikes::rules(font.blob.as_ref(), font.index)));
                }
                // No character is lost at a size without pictures.
                for c in ('!'..='~').filter(|c| fonts.draw(&c.to_string(), &family, 18.0, name).is_none()) {
                    let (font, _) = fonts.font_of(&c.to_string(), &family, name).unwrap();
                    if strikes::broken_width(font.blob.as_ref(), font.index, c, 18.0).is_some() {
                        wrong.push(format!("{name} 18, bold {is_bold}, slanted {is_slanted}: {c:?} is lost"));
                    }
                }
                assert_eq!(fonts.draw("語", &family, 60.0, name).is_some(), is_bold || is_slanted);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Lines with Chinese are as high as the font they are drawn with needs.
    #[test]
    #[cfg(target_os = "macos")]
    fn the_height_of_a_line_comes_from_its_fonts() {
        let [latin, chinese] = SystemFonts::new().heights("");
        assert_eq!(latin.map(|part| (part * 1000.0).round()), [905.0, 212.0, 33.0]);
        assert_eq!(chinese.map(|part| (part * 100.0).round()), [106.0, 34.0, 0.0]);
    }
}
