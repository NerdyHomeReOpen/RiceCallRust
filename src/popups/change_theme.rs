//! The themes of the App, and those the user makes from a colour or a picture.

use std::collections::HashMap;

use eframe::egui::Color32;

use super::image_cropper;
use crate::{
    app::{App, Window},
    assets,
    dom::{El, div, style},
    i18n::t,
    theme::{self, Header, Theme, rgb},
    views::menu::{Items, Menu, item},
};

/// How many own themes there is room for.
const OWN_THEMES: usize = 7;

/// Picture in `skin/`, main colour and text colour.
const PICTURES: [(&str, u32, u32); 12] = [
    ("57KJ57SF5Zue5oa2", 0xf6e6d7, 0x000000),
    ("57SU55yf56ul5bm0", 0x1b71ac, 0xffffff),
    ("5Y+v5oSb6LKT5ZKq", 0xefd1ab, 0x000000),
    ("6YKj5LiA5bm0", 0xd4be99, 0x000000),
    ("img_greenmood", 0x89c68b, 0x000000),
    ("img_sunflower", 0xedd569, 0x000000),
    ("img_sunset", 0x7464ad, 0x000000),
    ("img_colddrink", 0xe3908f, 0x000000),
    ("img_pebble", 0xa4cfd5, 0x000000),
    ("img_love", 0xaa7a52, 0x000000),
    ("img_hamburger", 0x591234, 0xffffff),
    ("img_coastline", 0x313131, 0xffffff),
];
// images: skin/*.svg

/// Colours at the top and the bottom; the first one is the main colour.
const GRADIENTS: [(u32, u32); 7] = [
    (0x0073c6, 0x0073c6),
    (0x6d95da, 0x6d95da),
    (0x91b719, 0x729714),
    (0xd7aa35, 0xc79c2d),
    (0xf3c89a, 0xedc193),
    (0xd74a33, 0xc8412b),
    (0xae6b73, 0xab6a72),
];

const NAMES: [&str; 4] = ["pink-memory", "pure-childhood", "cute-cat", "that-year"];
const TILE: &str = "relative cursor-pointer bg-no-repeat bg-position-[0_0] bg-cover border border-border hover:border-border-highlight";

fn use_theme(theme: Theme) {
    theme::set(theme);
    style::clear_cache();
}

fn add_theme(app: &mut App, theme: Theme) {
    app.themes.insert(0, theme.clone());
    app.themes.truncate(OWN_THEMES);
    use_theme(theme);
}

fn picture(index: usize) -> El {
    let (name, main, secondary) = PICTURES[index];
    div(TILE).bg_image(format!("skin/{name}_preview.svg")).click(move |_, _| {
        use_theme(Theme { main: rgb(main), secondary: rgb(secondary), header: Header::Image(format!("skin/{name}.svg")) });
    })
}

pub fn view(app: &App, window: &Window) -> El {
    let big = PICTURES.iter().zip(NAMES).enumerate().map(|(index, (_, name))| {
        let cover = div("absolute top-0 left-0 opacity-0 group-hover:opacity-100 flex items-center justify-center w-full h-full text-text-inverse bg-overlay-backdrop border border-border-highlight");
        picture(index).class("group h-[120px]").child(cover.text(t(name)))
    });
    let gradients = GRADIENTS.into_iter().map(|(top, bottom)| {
        div(TILE).gradient(rgb(top), rgb(bottom)).click(move |_, _| {
            use_theme(Theme { main: rgb(top), secondary: Color32::WHITE, header: Header::Gradient(rgb(top), rgb(bottom)) });
        })
    });
    let palette = div(TILE).bg_image("palette.png").click(|app, _| app.win().toggle("palette"));
    let own = (0..OWN_THEMES).map(|index| match app.themes.get(index) {
        Some(theme) => own_theme(index, theme),
        None => div(TILE),
    });
    let upload = div(TILE).class("min-w-[60px] hover:bg-position-[-58px_0] active:bg-position-[-116px_0]").bg_image("user_defined.png").click(|app, _| {
        image_cropper::choose(app, |app, name| {
            let color = dominant_color(&name);
            add_theme(app, Theme::of_color(color, Header::Image(name)));
        });
    });
    let small = (NAMES.len()..PICTURES.len()).map(picture).chain(gradients).chain([palette]).chain(own).chain([upload]);
    div("popup-wrapper").child(
        div("popup-body").child(
            div("relative flex flex-col w-full h-full p-px")
                .child(div("grid grid-cols-[repeat(4,1fr)] shrink-0").children(big))
                .child(div("grid grid-cols-[repeat(8,1fr)] gap-px w-full mt-px shrink-0").children(small.map(|tile| tile.class("h-[60px]"))))
                .when(window.is("palette"), |el| el.child(color_picker(window))),
        ),
    )
}

fn own_theme(index: usize, theme: &Theme) -> El {
    let tile = div(TILE).bg(theme.main);
    let tile = match &theme.header {
        Header::Plain => tile,
        Header::Image(name) => tile.bg_image(name.clone()),
        Header::Gradient(top, bottom) => tile.gradient(*top, *bottom),
    };
    let theme = theme.clone();
    tile.click(move |_, _| use_theme(theme)).menu(move |app, event| {
        let delete = item("delete", move |app: &mut App, _| {
            app.themes.remove(index);
        });
        app.win().menu = Some(Menu::at_pointer(event, Items::default().add(delete).build()));
    })
}

fn color_picker(window: &Window) -> El {
    let color = rgb(window.get("color") as u32);
    let button = |classes: &'static str| div("w-[56px] h-[25px] cursor-pointer border border-border bg-no-repeat bg-center bg-auto hover:bg-hover").class(classes);
    div("absolute top-[100px] left-[100px] z-10 p-[5px] bg-background shadow-box-shadow")
        .child(div("w-[270px] h-[105px] cursor-crosshair bg-[url('/skin_palette.png')] bg-no-repeat bg-position-[0_0] bg-cover").drag(|app, event| {
            let place = ((event.pos - event.rect.min) / event.rect.size()).to_pos2();
            if let Some(color) = assets::pixel("skin_palette.png", place.clamp(eframe::egui::Pos2::ZERO, eframe::egui::pos2(1.0, 1.0))) {
                let [r, g, b, _] = color.to_array().map(i64::from);
                app.win().set("color", r << 16 | g << 8 | b);
            }
        }))
        .child(
            div("flex items-center justify-between mt-[5px]")
                .child(div("w-[60px] h-[25px]").bg(color))
                .child(
                    div("flex items-center justify-between")
                        .child(button("mr-[3px] bg-[url('/palette_ok.png')]").click(move |app, _| {
                            add_theme(app, Theme::of_color(color, Header::Gradient(color, color)));
                            app.win().set("palette", 0);
                        }))
                        .child(button("bg-[url('/palette_cancel.png')]").click(|app, _| app.win().set("palette", 0))),
                ),
        )
}

/// The colour most pixels of a picture have.
fn dominant_color(name: &str) -> Color32 {
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    for pixel in assets::pixels(name).iter().flat_map(|pixels| pixels.pixels()) {
        let [r, g, b, _] = pixel.0;
        *counts.entry([r, g, b]).or_default() += 1;
    }
    let [r, g, b] = counts.into_iter().max_by_key(|(color, count)| (*count, *color)).map_or([0; 3], |(color, _)| color);
    Color32::from_rgb(r, g, b)
}
