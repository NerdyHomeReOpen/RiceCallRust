//! Cuts a square from a picture the user chose.

use std::rc::Rc;

use eframe::egui::{Color32, Event as Input, Pos2, Rect, Vec2, epaint::RectShape, pos2, vec2};

use super::{DialogKind, Popup, button, wrapper};
use crate::{
    app::{App, Draft, Window, close},
    assets,
    dom::{El, Event, div},
    i18n::t,
};

const CANVAS: f32 = 340.0;
const MIN_SIZE: f32 = 100.0;
/// Width and height of the picture that comes out.
const RESULT: u32 = 500;
/// How much one step of the mouse wheel changes the square.
const WHEEL_STEP: f32 = 10.0;

/// The picture to cut and what happens with the square.
#[derive(Clone)]
pub struct Source {
    picture: String,
    on_submit: Rc<dyn Fn(&mut App, String)>,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.picture == other.picture
    }
}

/// The square on the canvas. `grab` is where the user holds it.
#[derive(Clone, Copy)]
pub struct Crop {
    image: Rect,
    square: Rect,
    grab: Option<Pos2>,
}

impl Crop {
    fn new(natural: Vec2) -> Self {
        let size = natural * (CANVAS / natural.x).min(CANVAS / natural.y);
        let image = Rect::from_center_size(pos2(CANVAS, CANVAS) / 2.0, size);
        let border = 20.0;
        Self { image, square: Rect::from_center_size(image.center(), Vec2::splat((size.min_elem() - border).max(border))), grab: None }
    }

    fn place(&mut self, min: Pos2, size: f32) {
        let max = (self.image.max - Vec2::splat(size)).max(self.image.min);
        self.square = Rect::from_min_size(min.clamp(self.image.min, max), Vec2::splat(size));
    }

    fn move_to(&mut self, at: Pos2) {
        if let Some(from) = self.grab {
            self.place(self.square.min + (at - from), self.square.width());
            self.grab = Some(at);
        }
    }

    /// Changes the size and keeps what is under the pointer there.
    fn resize(&mut self, change: f32, at: Pos2) {
        let old = self.square.width();
        let size = (old + change).max(MIN_SIZE).min(self.image.size().min_elem());
        self.place(at - (at - self.square.min) * (size / old), size);
    }

    /// The square as a part of the picture, 0..1.
    fn part(&self) -> Rect {
        let at = |pos: Pos2| ((pos - self.image.min) / self.image.size()).to_pos2();
        Rect::from_min_max(at(self.square.min), at(self.square.max))
    }
}

/// Lets the user choose a picture file and cut it; `on_submit` gets the name of the result.
pub fn choose(app: &mut App, on_submit: impl Fn(&mut App, String) + 'static) {
    let Some(path) = ask() else { return };
    match std::fs::read(path).ok().and_then(|data| assets::decode(&data)) {
        Some(pixels) => app.open(Popup::ImageCropper(Source { picture: assets::add(pixels), on_submit: Rc::new(on_submit) })),
        None => app.open(Popup::dialog(DialogKind::Error, t("cannot-read-image"))),
    }
}

fn ask() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().add_filter("PNG, JPG, WEBP, GIF", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file()
}

/// Asks for a picture file and puts it into an editor.
pub fn choose_for_text(app: &mut App, key: &str) {
    let Some(path) = ask() else { return };
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    match std::fs::read(path) {
        Ok(data) if assets::decode(&data).is_some() => app.send_picture(key, name, data),
        _ => app.open(Popup::dialog(DialogKind::Error, t("cannot-read-image"))),
    }
}

/// A made-up picture, for the screenshot mode.
pub fn sample() -> Source {
    let pixels = image::RgbaImage::from_fn(320, 200, |x, y| image::Rgba(if (80..200).contains(&x) && (40..160).contains(&y) { [255, 204, 102, 255] } else { [120, 170, 187, 255] }));
    Source { picture: assets::add(pixels), on_submit: Rc::new(|_, _| ()) }
}

pub fn prepare(window: &mut Window, source: &Source) {
    if let Some(pixels) = assets::pixels(&source.picture) {
        window.draft = Draft::Crop(Crop::new(vec2(pixels.width() as f32, pixels.height() as f32)));
    }
}

fn change(app: &mut App, event: &Event, act: impl FnOnce(&mut Crop, Pos2)) {
    if let Draft::Crop(crop) = &mut app.win().draft {
        act(crop, (event.pos - event.rect.min).to_pos2());
    }
}

pub fn view(window: &Window, source: &Source) -> El {
    let Draft::Crop(crop) = window.draft else { return wrapper("", div("popup-content"), vec![button("close", close)]) };
    let part = crop.part();
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

    let picture = source.picture.clone();
    let canvas = div("w-[340px] h-[340px]")
        .paint(move |painter, rect| {
            let to_screen = |inner: Rect| inner.translate(rect.min.to_vec2());
            if let Some(texture) = assets::texture(painter.ctx(), &picture, false) {
                painter.image(texture.id, to_screen(crop.image), whole, Color32::WHITE);
            }
            let hole = to_screen(crop.square);
            for shade in [
                Rect::from_min_max(rect.min, pos2(rect.right(), hole.top())),
                Rect::from_min_max(pos2(rect.left(), hole.bottom()), rect.max),
                Rect::from_min_max(pos2(rect.left(), hole.top()), hole.left_bottom()),
                Rect::from_min_max(hole.right_top(), pos2(rect.right(), hole.bottom())),
            ] {
                painter.rect_filled(shade, 0.0, Color32::from_black_alpha(128));
            }
        })
        .drag(|app, event| {
            let is_start = event.ctx.input(|i| i.pointer.primary_pressed());
            change(app, event, |crop, at| {
                if is_start {
                    crop.grab = crop.square.contains(at).then_some(at);
                }
                // Whoever leaves the canvas has to take the square again.
                if !Rect::from_min_size(Pos2::ZERO, Vec2::splat(CANVAS)).contains(at) {
                    crop.grab = None;
                }
                crop.move_to(at);
            });
        })
        .hover(|app, event| {
            let turns = event.ctx.input(|i| i.events.iter().filter_map(|event| if let Input::MouseWheel { delta, .. } = event { Some(delta.y) } else { None }).collect::<Vec<_>>());
            for turn in turns.into_iter().filter(|turn| *turn != 0.0) {
                change(app, event, |crop, at| crop.resize(-WHEEL_STEP * turn.signum(), at));
                event.ctx.request_repaint();
            }
        });

    let picture = source.picture.clone();
    let preview = div("w-full h-full border border-border-secondary rounded-[8px]").paint(move |painter, rect| {
        if let Some(texture) = assets::texture(painter.ctx(), &picture, false) {
            painter.add(RectShape::filled(rect.shrink(1.0), 7.0, Color32::WHITE).with_texture(texture.id, part));
        }
    });

    let source = source.clone();
    wrapper(
        "",
        div("popup-content row items-center justify-between py-[14px]")
            .child(div("shrink-0 border border-text-color").child(canvas))
            .child(div("col w-auto!").child(div("input-box col w-[150px] h-[150px] p-[5px] bg-popup-background border border-border-secondary rounded-[12px] shadow-drop").child(preview))),
        vec![
            button("upload", move |app, _| {
                app.close();
                if let Some(result) = cut(&source.picture, part) {
                    (source.on_submit)(app, assets::add(result));
                }
            }),
            button("close", close),
        ],
    )
}

fn cut(picture: &str, part: Rect) -> Option<image::RgbaImage> {
    let pixels = assets::pixels(picture)?;
    let (width, height) = (pixels.width() as f32, pixels.height() as f32);
    let side = ((part.width() * width).round() as u32).max(1);
    let square = image::imageops::crop_imm(&pixels, (part.left() * width).round() as u32, (part.top() * height).round() as u32, side, side).to_image();
    Some(image::imageops::resize(&square, RESULT, RESULT, image::imageops::FilterType::Triangle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_square_stays_on_the_picture() {
        let mut crop = Crop::new(vec2(800.0, 400.0));
        assert_eq!(crop.image, Rect::from_min_max(pos2(0.0, 85.0), pos2(340.0, 255.0)));
        assert_eq!(crop.square.width(), 150.0);
        crop.grab = Some(pos2(200.0, 200.0));
        crop.move_to(pos2(900.0, 900.0));
        assert_eq!(crop.square.max, crop.image.max);
        crop.resize(500.0, pos2(200.0, 200.0));
        assert_eq!(crop.square.width(), 170.0);
        crop.resize(-500.0, pos2(200.0, 200.0));
        assert_eq!(crop.square.width(), MIN_SIZE);
        assert!(crop.image.contains_rect(crop.square));
    }

    #[test]
    fn the_result_is_a_square_of_the_same_size() {
        let result = cut("skin/img_sunset_preview.jpg", Rect::from_min_max(pos2(0.0, 0.0), pos2(0.5, 0.5))).unwrap();
        assert_eq!((result.width(), result.height()), (RESULT, RESULT));
    }
}
