//! The themes of the App, and those the user makes from a colour or a picture.

use std::collections::HashMap;

use eframe::egui::Color32;

use super::image_cropper;
use crate::{
    app::{App, Window, close},
    assets,
    dom::{El, div, style},
    i18n::t,
    theme::{self, Header, Theme, rgb},
    views::menu::{Items, Menu, item},
};

/// How many own themes there is room for.
const OWN_THEMES: usize = 7;

/// Picture (with a smaller one for its tile), main colour and text colour. Without a picture the theme has one colour.
const THEMES: [(&str, u32, u32); 19] = [
    ("skin/57KJ57SF5Zue5oa2.jpg", 0xf6e6d7, 0x000000),
    ("skin/57SU55yf56ul5bm0.jpg", 0x1b71ac, 0xffffff),
    ("skin/5Y+v5oSb6LKT5ZKq.jpg", 0xefd1ab, 0x000000),
    ("skin/6YKj5LiA5bm0.jpg", 0xd4be99, 0x000000),
    ("skin/img_greenmood.jpg", 0x89c68b, 0x000000),
    ("skin/img_sunflower.jpg", 0xedd569, 0x000000),
    ("skin/img_sunset.jpg", 0x7464ad, 0x000000),
    ("skin/img_colddrink.jpg", 0xe3908f, 0x000000),
    ("skin/img_pebble.jpg", 0xa4cfd5, 0x000000),
    ("skin/img_love.jpg", 0xaa7a52, 0x000000),
    ("skin/img_hamburger.jpg", 0x591234, 0xffffff),
    ("skin/img_coastline.jpg", 0x313131, 0xffffff),
    ("", 0x0073c6, 0xffffff),
    ("skin/img_darkblue.png", 0x6d95da, 0xffffff),
    ("skin/img_green.png", 0x91b719, 0xffffff),
    ("skin/img_naturals.png", 0xd7aa35, 0xffffff),
    ("skin/img_paleyellow.png", 0xf3c89a, 0xffffff),
    ("skin/img_red.png", 0xd74a33, 0xffffff),
    ("skin/img_pink.png", 0xae6b73, 0xffffff),
];
// images: skin/*.jpg
// images: skin/*.png

const NAMES: [&str; 4] = ["pink-memory", "pure-childhood", "cute-cat", "that-year"];
const TILE: &str = "cursor-pointer bg-no-repeat bg-cover border border-transparent hover:border-border-highlight";

fn use_theme(theme: Theme) {
    theme::set(theme);
    style::clear_cache();
}

fn add_theme(app: &mut App, theme: Theme) {
    // Older ones than there is room for come back when one of the shown is removed.
    app.themes.insert(0, theme.clone());
    use_theme(theme);
}

/// The tile of a theme that comes with the App.
fn preset((name, main, secondary): (&str, u32, u32)) -> El {
    let (main, secondary) = (rgb(main), rgb(secondary));
    let header = if name.is_empty() { Header::Gradient(main, main) } else { Header::Image(name.into()) };
    let tile = match name.rsplit_once('.') {
        Some((stem, kind)) => div(TILE).bg_image(format!("{stem}_preview.{kind}")),
        None => div(TILE).bg(main),
    };
    tile.click(move |_, _| use_theme(Theme { main, secondary, header: header.clone() }))
}

pub fn view(app: &App, window: &Window) -> El {
    let header = div("flex shrink-0 items-center justify-between h-[40px] pr-[8px] pl-[5px] text-title-color")
        .window_drag()
        .child(
            div("flex items-center min-w-0")
                .child(div("shrink-0 w-[20px] h-[20px] bg-[url('/icon_skin.png')] bg-no-repeat bg-center"))
                .child(div("px-[3px] overflow-hidden text-ellipsis text-[15px] whitespace-nowrap").text(t("change-theme"))),
        )
        .child(
            div("shrink-0 w-[20px] h-[20px] cursor-pointer bg-[url('/Button_Close.png')] bg-no-repeat bg-position-[0_0] bg-cover hover:bg-position-[-20px_0] active:bg-position-[-40px_0]")
                .key("close")
                .click(close),
        );
    let (big, small) = THEMES.split_at(NAMES.len());
    let big = big.iter().zip(NAMES).map(|(theme, name)| {
        let cover = div("invisible flex items-center justify-center w-full h-full text-text-inverse bg-[url('/skin_name_bg.png')] group-hover:visible");
        preset(*theme).class("group w-[121px] h-[121px]").child(cover.text(t(name)))
    });
    let palette = div(TILE).bg_image("palette.png").key("palette").click(|app, _| app.win().toggle("palette"));
    let own = (0..OWN_THEMES).map(|index| match app.themes.get(index) {
        Some(theme) => own_theme(index, theme),
        None => div(TILE).class("bg-theme-slot"),
    });
    let upload = div("cursor-pointer bg-[url('/user_defined.png')] bg-position-[0_0] hover:bg-position-[-60px_0] active:bg-position-[-120px_0]").click(|app, _| {
        image_cropper::choose(app, |app, name| {
            let color = dominant_color(&name);
            add_theme(app, Theme::of_color(color, Header::Image(name)));
        });
    });
    let small = small.iter().copied().map(preset).chain([palette]).chain(own).chain([upload]);
    div("relative flex flex-1 flex-col min-h-0 p-px -m-px frame-[skinview_bg.png,50_3_3_fill]")
        .child(header)
        .child(
            div("flex flex-col gap-px pt-[5px] pl-[5px]")
                .child(div("flex gap-px").children(big))
                .child(div("grid grid-cols-[repeat(8,60px)] gap-px").children(small.map(|tile| tile.class("h-[60px]")))),
        )
        .when(window.is("palette"), |el| el.child(color_picker(window)))
}

fn remove_theme(app: &mut App, index: usize) {
    if index < app.themes.len() {
        app.themes.remove(index);
    }
}

fn own_theme(index: usize, theme: &Theme) -> El {
    let tile = div(TILE).class("group relative").bg(theme.main);
    let tile = match &theme.header {
        Header::Plain => tile,
        Header::Image(name) => tile.bg_image(name.clone()),
        Header::Gradient(top, bottom) => tile.gradient(*top, *bottom),
    };
    let remove = div(
        "invisible absolute top-px right-px w-[13px] h-[13px] bg-[url('/icon_del_skin.png')] bg-position-[0_0] group-hover:visible hover:bg-position-[-13px_0] \
         active:bg-position-[-26px_0]",
    );
    let theme = theme.clone();
    tile.click(move |_, _| use_theme(theme.clone()))
        .menu(move |app, event| {
            let delete = item("delete", move |app: &mut App, _| remove_theme(app, index));
            app.win().menu = Some(Menu::at_pointer(event, Items::default().add(delete).build()));
        })
        .child(remove.click(move |app, _| remove_theme(app, index)))
}

fn color_picker(window: &Window) -> El {
    let color = rgb(window.get("color") as u32);
    let button = |classes: &'static str| div("w-[56px] h-[25px] cursor-pointer bg-no-repeat bg-center border border-palette-border hover:bg-palette-button-hover").class(classes);
    let area = div("w-[270px] h-[105px] cursor-crosshair bg-[url('/skin_palette.png')] bg-no-repeat").drag(|app, event| {
        let place = ((event.pos - event.rect.min) / event.rect.size()).to_pos2();
        if let Some(color) = assets::pixel("skin_palette.png", place.clamp(eframe::egui::Pos2::ZERO, eframe::egui::pos2(1.0, 1.0))) {
            let [r, g, b, _] = color.to_array().map(i64::from);
            app.win().set("color", r << 16 | g << 8 | b);
        }
    });
    div("absolute top-[105px] left-[109px] w-[280px] h-[145px] p-[4px] bg-palette-background border border-palette-border").child(area).child(
        div("flex gap-[5px] items-center mt-[4px]")
            .child(div("w-[76px] h-[25px] mr-auto").bg(color))
            .child(button("bg-[url('/palette_ok.png')]").key("ok").click(move |app, _| {
                add_theme(app, Theme::of_color(color, Header::Gradient(color, color)));
                app.win().set("palette", 0);
            }))
            .child(button("bg-[url('/palette_cancel.png')]").key("cancel").click(|app, _| app.win().set("palette", 0))),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_its_pictures() {
        for (name, ..) in THEMES.iter().filter(|(name, ..)| !name.is_empty()) {
            let (stem, kind) = name.rsplit_once('.').unwrap();
            assert!(assets::pixels(name).is_some(), "{name}");
            assert!(assets::pixels(&format!("{stem}_preview.{kind}")).is_some(), "{name}");
        }
    }
}
