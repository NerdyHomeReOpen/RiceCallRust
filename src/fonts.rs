//! Text uses the fonts of the operating system, in the order the App's `font-family: arial, sans-serif`
//! resolves to: Arial for Latin, then the system's Traditional Chinese font. Files are memory-mapped, not copied.

use std::sync::{Arc, Mutex};

use eframe::egui::{
    Context, FontData, FontFamily,
    epaint::text::{FallbackRequest, FontInsert, FontPriority, FontProvider, InsertFontFamily},
};
use fontique::{
    Attributes, Collection, CollectionOptions, FallbackKey, FontStyle, FontWeight, FontWidth, GenericFamily, Language, QueryFamily,
    QueryFont, QueryStatus, Script, SourceCache, SourceCacheOptions,
};
use skrifa::MetadataProvider as _;

const LATIN: &[&str] = &["Arial", "Liberation Sans", "Arimo", "Helvetica"];
const MONOSPACE: &[&str] = &["SF Mono", "Menlo", "Cascadia Mono", "Consolas", "DejaVu Sans Mono", "Liberation Mono"];
const CHINESE: &[&str] = &["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC", "Noto Sans TC", "Heiti TC"];

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The font of the settings, empty for the usual ones.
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
    fn find(&self, c: char, family: &FontFamily, names: &[&str]) -> Option<FontInsert> {
        let mut fonts = self.0.lock().unwrap();
        let (collection, cache) = &mut *fonts;
        let weight = if *family == bold() { FontWeight::BOLD } else { FontWeight::NORMAL };

        let mut found = None;
        let mut query = collection.query(cache);
        let generic = [GenericFamily::SansSerif, GenericFamily::SystemUi, GenericFamily::Emoji, GenericFamily::Serif];
        let chosen = CHOSEN.lock().unwrap().clone();
        let chosen = Some(chosen.as_str()).filter(|name| !name.is_empty() && *family != FontFamily::Monospace);
        query.set_families(chosen.iter().chain(names).map(|n| QueryFamily::Named(n)).chain(generic.map(QueryFamily::Generic)));
        query.set_attributes(Attributes::new(FontWidth::NORMAL, FontStyle::Normal, weight));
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
        let (blob, _) = font.blob.into_raw_parts();
        Some(FontInsert {
            name,
            data: FontData::from_blob(blob, font.index),
            families: vec![InsertFontFamily { family: family.clone(), priority: FontPriority::Lowest }],
        })
    }
}

impl FontProvider for SystemFonts {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let latin = self.find('a', family, if *family == FontFamily::Monospace { MONOSPACE } else { LATIN });
        let chinese = self.find('語', family, CHINESE);
        latin.into_iter().chain(chinese).collect()
    }

    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        self.find(request.cluster.chars().next()?, request.family, CHINESE)
    }
}

pub fn install(ctx: &Context) {
    let collection = Collection::new(CollectionOptions { shared: false, system_fonts: true });
    let cache = SourceCache::new(SourceCacheOptions::default());
    ctx.set_font_providers(vec![Arc::new(SystemFonts(Mutex::new((collection, cache))))]);
}

/// Uses `family` for all texts; an empty name goes back to the usual fonts.
pub fn choose(ctx: &Context, family: &str) {
    let is_new = std::mem::replace(&mut *CHOSEN.lock().unwrap(), family.to_owned()) != family;
    if is_new {
        crate::dom::set_metrics(measure(family).unwrap_or(ARIAL));
        install(ctx);
    }
}

/// Ascent, descent and line gap of a font for a size of 1.
pub type Metrics = (f32, f32, f32);

pub const ARIAL: Metrics = (0.905, 0.212, 0.033);

fn measure(family: &str) -> Option<Metrics> {
    let mut collection = Collection::new(CollectionOptions { shared: false, system_fonts: true });
    let mut cache = SourceCache::new(SourceCacheOptions::default());
    let mut found = None;
    let mut query = collection.query(&mut cache);
    query.set_families([QueryFamily::Named(family)]);
    query.matches_with(|font| {
        found = skrifa::FontRef::from_index(font.blob.as_ref(), font.index).ok().map(|face| {
            let metrics = face.metrics(skrifa::instance::Size::new(1.0), skrifa::instance::LocationRef::default());
            (metrics.ascent, -metrics.descent, metrics.leading)
        });
        QueryStatus::Stop
    });
    found
}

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
