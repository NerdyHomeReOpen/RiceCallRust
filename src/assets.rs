//! Embedded images. Names are the paths under `public/` of the App, e.g. `channel/ID.svg`;
//! `tools/convert_assets.py` turned the SVG sprites into PNG files.
//!
//! A texture is uploaded the first time it is drawn, so unused images cost no memory beyond the binary.

use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    sync::Arc,
    time::Duration,
};

use eframe::egui::{Color32, ColorImage, Context, Pos2, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use image::{AnimationDecoder, RgbaImage};

include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// One drawable picture; animated GIF files give a different texture as time passes.
#[derive(Clone, Copy)]
pub struct Texture {
    pub id: TextureId,
    pub size: Vec2,
}

struct Loaded {
    frames: Vec<(TextureHandle, f32)>,
    size: Vec2,
}

pub const OWN_PREFIX: &str = "own/";

thread_local! {
    static CACHE: RefCell<HashMap<(String, bool), Option<Arc<Loaded>>>> = RefCell::default();
    /// Pictures the user chose.
    static OWN: RefCell<HashMap<String, RgbaImage>> = RefCell::default();
    /// Pictures of the service by their address.
    static WEB: RefCell<HashMap<String, Web>> = RefCell::default();
}

enum Web {
    /// Something on the screen needs it.
    Wanted,
    Asked,
    Here(RgbaImage),
    Missing,
}

fn is_web(name: &str) -> bool {
    name.starts_with("http://") || name.starts_with("https://")
}

/// The addresses of the pictures that nobody asked the service for yet.
pub fn wanted() -> Vec<String> {
    WEB.with_borrow_mut(|web| {
        let wanted = web.iter_mut().filter(|(_, state)| matches!(state, Web::Wanted));
        wanted.map(|(address, state)| {
            *state = Web::Asked;
            address.clone()
        }).collect()
    })
}

/// Keeps what the service answered for an address.
pub fn put(address: String, data: Option<Vec<u8>>) {
    let state = data.and_then(|data| decode(&data)).map_or(Web::Missing, Web::Here);
    WEB.with_borrow_mut(|web| web.insert(address, state));
}

/// Whether a message may show this picture instead of its address.
pub fn is_readable(address: &str) -> bool {
    crate::net::http::is_here(address) || address.starts_with(OWN_PREFIX)
}

/// Pictures that did not come before the session ended are asked for again in the next one.
pub fn forget_missing() {
    WEB.with_borrow_mut(|web| web.retain(|_, state| matches!(state, Web::Here(_))));
}

/// Width and height of a picture of the service, once it is here.
pub fn web_size(address: &str) -> Option<Vec2> {
    if address.starts_with(OWN_PREFIX) {
        return OWN.with_borrow(|own| own.get(address).map(|pixels| vec2(pixels.width() as f32, pixels.height() as f32)));
    }
    WEB.with_borrow_mut(|web| match web.entry(address.to_owned()).or_insert(Web::Wanted) {
        Web::Here(pixels) => Some(vec2(pixels.width() as f32, pixels.height() as f32)),
        _ => None,
    })
}

fn bytes(name: &str) -> Option<&'static [u8]> {
    let file = name.trim_start_matches('/');
    let png = file.strip_suffix(".svg").map(|stem| format!("{stem}.png"));
    let file = png.as_deref().unwrap_or(file);
    FILES.binary_search_by(|(key, _)| (*key).cmp(file)).ok().map(|index| FILES[index].1)
}

/// Larger pictures than this do not fit into the memory of every graphics card.
const MAX_SIDE: u32 = 2048;

#[cfg(test)]
pub fn forget_own() {
    OWN.with_borrow_mut(HashMap::clear);
}

/// Reads a picture file of any type the App accepts.
pub fn decode(data: &[u8]) -> Option<RgbaImage> {
    let image = image::load_from_memory(data).ok()?;
    let image = if image.width().max(image.height()) > MAX_SIDE { image.thumbnail(MAX_SIDE, MAX_SIDE) } else { image };
    Some(image.into_rgba8())
}

pub fn png(pixels: &RgbaImage) -> Vec<u8> {
    let mut file = Cursor::new(Vec::new());
    // Writing to memory does not fail.
    let _ = pixels.write_to(&mut file, image::ImageFormat::Png);
    file.into_inner()
}

/// Every pixel of a still picture.
pub fn pixels(name: &str) -> Option<RgbaImage> {
    if name.starts_with(OWN_PREFIX) {
        if let Some(pixels) = OWN.with_borrow(|own| own.get(name).cloned()) {
            return Some(pixels);
        }
        let pixels = crate::storage::load_picture(name)?;
        OWN.with_borrow_mut(|own| own.insert(name.to_owned(), pixels.clone()));
        return Some(pixels);
    }
    if is_web(name) {
        return WEB.with_borrow(|web| if let Some(Web::Here(pixels)) = web.get(name) { Some(pixels.clone()) } else { None });
    }
    Some(image::load_from_memory(bytes(name)?).ok()?.into_rgba8())
}

/// Keeps a picture the user chose. The name works everywhere the name of an embedded picture does.
pub fn add(pixels: RgbaImage) -> String {
    let mut hasher = DefaultHasher::new();
    (pixels.dimensions(), pixels.as_raw()).hash(&mut hasher);
    let name = format!("{OWN_PREFIX}{:016x}", hasher.finish());
    OWN.with_borrow_mut(|own| own.insert(name.clone(), pixels));
    name
}

fn upload(ctx: &Context, name: &str, mut pixels: RgbaImage, gray: bool, smooth: bool) -> TextureHandle {
    if gray {
        for pixel in pixels.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            let luma = (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) as u8;
            pixel.0 = [luma, luma, luma, a];
        }
    }
    let size = [pixels.width() as usize, pixels.height() as usize];
    let options = if smooth { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
    ctx.load_texture(name, ColorImage::from_rgba_unmultiplied(size, pixels.as_raw()), options)
}

fn load(ctx: &Context, name: &str, gray: bool) -> Option<Loaded> {
    let frames: Vec<_> = if name.ends_with(".gif") {
        let data = bytes(name)?;
        let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(data)).ok()?;
        decoder
            .into_frames()
            .filter_map(Result::ok)
            .map(|frame| {
                let seconds = Duration::from(frame.delay()).as_secs_f32().max(0.02);
                (upload(ctx, name, frame.into_buffer(), gray, true), seconds)
            })
            .collect()
    } else {
        vec![(upload(ctx, name, pixels(name)?, gray, name.starts_with("icon/") || name.starts_with(OWN_PREFIX) || is_web(name)), 0.0)]
    };
    let [width, height] = frames.first()?.0.resolution();
    Some(Loaded { frames, size: vec2(width as f32, height as f32) })
}

/// How long to wait for the next frame of an animation, for a frame shown for `shown` seconds with `left` to go.
///
/// Animations change at common moments, so that one repaint of the window is enough for all of them.
fn until_next(now: f64, shown: f64, left: f64) -> f64 {
    const STEP: f64 = 0.1;
    /// A little later than the moment itself: a repaint that comes too early would only be repeated.
    const LATER: f64 = 0.002;
    if shown < 0.08 {
        return left.max(0.0) + LATER;
    }
    ((now + left) / STEP - 0.001).ceil() * STEP - now + LATER
}

/// Loads `name` and picks the frame for the current time. Unknown names give `None` and are reported once.
pub fn texture(ctx: &Context, name: &str, gray: bool) -> Option<Texture> {
    if name.is_empty() || is_web(name) && web_size(name).is_none() {
        return None;
    }
    let loaded = CACHE.with_borrow_mut(|cache| {
        cache
            .entry((name.to_owned(), gray))
            .or_insert_with(|| {
                let loaded = load(ctx, name, gray);
                if loaded.is_none() {
                    eprintln!("missing image: {name}");
                }
                loaded.map(Arc::new)
            })
            .clone()
    })?;
    let total: f32 = loaded.frames.iter().map(|(_, seconds)| seconds).sum();
    let mut index = 0;
    if loaded.frames.len() > 1 {
        let mut time = ctx.input(|i| i.time as f32) % total;
        while index + 1 < loaded.frames.len() && time >= loaded.frames[index].1 {
            time -= loaded.frames[index].1;
            index += 1;
        }
        let shown = loaded.frames[index].1;
        // While another program is used, animations only move on when the window is painted for something else.
        if ctx.input(|i| i.focused) {
            ctx.request_repaint_after(Duration::from_secs_f64(until_next(ctx.input(|i| i.time), shown.into(), (shown - time).into())));
        }
    }
    Some(Texture { id: loaded.frames[index].0.id(), size: loaded.size })
}

/// The colour at a place of a picture, with 0..1 coordinates.
pub fn pixel(name: &str, place: Pos2) -> Option<Color32> {
    let image = pixels(name)?;
    let at = |place: f32, size: u32| ((place * size as f32) as u32).min(size - 1);
    let [r, g, b, a] = image.get_pixel(at(place.x, image.width()), at(place.y, image.height())).0;
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often the window is painted within ten seconds for animations with these seconds per frame.
    fn repaints(animations: &[f64]) -> usize {
        let (mut now, mut count) = (0.013, 0);
        while now < 10.0 {
            let next = animations.iter().map(|shown| until_next(now, *shown, shown - now % shown)).fold(f64::MAX, f64::min);
            assert!(next > 0.0);
            now += next;
            count += 1;
        }
        count
    }

    /// How long the window sleeps while it shows an animation.
    fn sleep(is_focused: bool) -> Duration {
        let ctx = Context::default();
        let mut delay = Duration::ZERO;
        for step in 1..5 {
            let input = eframe::egui::RawInput { focused: is_focused, time: Some(f64::from(step)), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| assert!(texture(ui.ctx(), "loading.gif", false).is_some()));
            delay = output.viewport_output[&eframe::egui::ViewportId::ROOT].repaint_delay;
            output.textures_delta.clear();
        }
        CACHE.with_borrow_mut(|cache| cache.clear());
        delay
    }

    #[test]
    fn animations_rest_while_another_program_is_used() {
        assert!(sleep(true) < Duration::from_secs(1));
        assert_eq!(sleep(false), Duration::MAX);
    }

    #[test]
    fn animations_share_their_repaints() {
        assert!((99..=101).contains(&repaints(&[0.1])));
        assert!((99..=101).contains(&repaints(&[0.09, 0.1, 0.15, 0.2, 0.35])));
        assert!((49..=51).contains(&repaints(&[0.2])));
        // Fast ones keep their speed.
        assert!((195..=205).contains(&repaints(&[0.05])));
    }
}
