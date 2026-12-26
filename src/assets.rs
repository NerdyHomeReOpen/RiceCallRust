//! Embedded images. Names are the paths under `public/` of the App, e.g. `channel/ID.svg`;
//! `tools/convert_assets.py` turned the SVG sprites into PNG files.
//!
//! A texture is uploaded the first time it is drawn, so unused images cost no memory beyond the binary.

use std::{cell::RefCell, collections::HashMap, io::Cursor, sync::Arc, time::Duration};

use eframe::egui::{Color32, ColorImage, Context, Pos2, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use image::AnimationDecoder;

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

thread_local! {
    static CACHE: RefCell<HashMap<(String, bool), Option<Arc<Loaded>>>> = RefCell::default();
}

fn bytes(name: &str) -> Option<&'static [u8]> {
    let file = name.trim_start_matches('/');
    let png = file.strip_suffix(".svg").map(|stem| format!("{stem}.png"));
    let file = png.as_deref().unwrap_or(file);
    FILES.binary_search_by(|(key, _)| (*key).cmp(file)).ok().map(|index| FILES[index].1)
}

fn upload(ctx: &Context, name: &str, mut pixels: image::RgbaImage, gray: bool, smooth: bool) -> TextureHandle {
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
    let data = bytes(name)?;
    let frames: Vec<_> = if name.ends_with(".gif") {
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
        let pixels = image::load_from_memory_with_format(data, image::ImageFormat::Png).ok()?.into_rgba8();
        vec![(upload(ctx, name, pixels, gray, false), 0.0)]
    };
    let [width, height] = frames.first()?.0.resolution();
    Some(Loaded { frames, size: vec2(width as f32, height as f32) })
}

/// Loads `name` and picks the frame for the current time. Unknown names give `None` and are reported once.
pub fn texture(ctx: &Context, name: &str, gray: bool) -> Option<Texture> {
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
        ctx.request_repaint_after(Duration::from_secs_f32((loaded.frames[index].1 - time).max(0.01)));
    }
    Some(Texture { id: loaded.frames[index].0.id(), size: loaded.size })
}

/// The colour at a place of a picture, with 0..1 coordinates.
pub fn pixel(name: &str, place: Pos2) -> Option<Color32> {
    let image = image::load_from_memory_with_format(bytes(name)?, image::ImageFormat::Png).ok()?.into_rgba8();
    let at = |place: f32, size: u32| ((place * size as f32) as u32).min(size - 1);
    let [r, g, b, a] = image.get_pixel(at(place.x, image.width()), at(place.y, image.height())).0;
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}
