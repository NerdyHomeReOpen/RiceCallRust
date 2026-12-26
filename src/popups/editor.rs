//! The field in which announcements are written, with its toolbar, and the preview.

use eframe::egui::{Painter, Rect, Shape, Stroke, pos2, vec2};

use crate::{
    app::{App, Window},
    dom::{El, div, select, textarea},
    theme,
    views::{emoji, markdown, menu::Menu},
};

const BUTTON: &str = "flex shrink-0 items-center justify-center w-[26px] h-[26px] px-[4px] text-text-color cursor-pointer bg-background border border-border rounded-[3px] hover:bg-hover active:bg-selected";
const FONTS: [&str; 6] = ["Arial", "Arial Black", "Comic Sans MS", "Courier New", "Georgia", "Impact"];

/// The text is in the field `announcement` of the window.
pub fn view(app: &App, window: &Window, is_preview: bool) -> El {
    let key = window.key("announcement");
    if is_preview {
        let text = markdown::view(app.inputs.get(&key), markdown::Size::Big);
        return div("w-full h-[380px] p-[2px] overflow-y-auto bg-background border border-border").child(text);
    }
    let wrap = |before: &'static str, after: &'static str| {
        let key = key.clone();
        move |app: &mut App, _: &crate::dom::Event| app.inputs.wrap(&key, before, after)
    };
    let align = |lines: [(f32, f32); 4], before: &'static str| {
        div(BUTTON).child(div("w-[16px] h-[16px]").paint(move |painter, rect| paint_lines(painter, rect, lines))).click(wrap(before, "</p>"))
    };
    let size = emoji::font_size(window);
    let toolbar = div("relative flex flex-wrap shrink-0 gap-[8px] p-[4px]")
        .child(select("", FONTS.map(str::to_owned).to_vec(), window.get("font") as usize, |app, index| app.win().set("font", index as i64)))
        .child(select("", (8..=24).map(|size| format!("{size}px")).collect(), size as usize - 8, |app, index| {
            let key = app.win().key("announcement");
            app.win().set("font-size", index as i64 + 8);
            app.inputs.wrap(&key, &format!("<span style=\"font-size: {}px\">", index + 8), "</span>");
        }))
        .child(align([(2.0, 11.0), (2.0, 7.0), (2.0, 11.0), (2.0, 7.0)], "<p style=\"text-align: left\">"))
        .child(align([(2.0, 11.0), (4.0, 7.0), (2.0, 11.0), (4.0, 7.0)], "<p style=\"text-align: center\">"))
        .child(align([(2.0, 11.0), (6.0, 7.0), (2.0, 11.0), (6.0, 7.0)], "<p style=\"text-align: right\">"))
        .child(div(BUTTON).child(div("text-[14px] font-bold").text("B")).click(wrap("**", "**")))
        .child(div(BUTTON).child(div("text-[14px] italic").text("I")).click(wrap("*", "*")))
        .child(div(BUTTON).child(div("text-[14px] underline").text("U")).click(wrap("<u>", "</u>")))
        .child(div(BUTTON).child(div("w-[16px] h-[16px] rounded-[2px]").bg(emoji::text_color(window))).click(open_picker))
        .child(div(BUTTON).child(div("w-[16px] h-[16px]").paint(paint_face)).click(open_picker))
        .child(div(BUTTON).child(div("w-[16px] h-[16px]").paint(paint_video)).class("disabled"));
    div("flex flex-col w-full h-[380px] border border-border")
        .child(toolbar)
        .child(textarea(key, "flex-1 w-full p-[2px] bg-background border-t border-t-border").max_len(1000))
}

fn open_picker(app: &mut App, event: &crate::dom::Event) {
    let picker = emoji::Picker::new(true, |app, code| {
        let key = app.win().key("announcement");
        app.inputs.insert(&key, code);
    });
    app.win().menu = Some(Menu::emoji(event, false, picker));
}

/// The pictures of the alignment buttons: four lines, each with its start and length.
fn paint_lines(painter: &Painter, rect: Rect, lines: [(f32, f32); 4]) {
    for (index, (start, length)) in lines.into_iter().enumerate() {
        let from = rect.min + vec2(start, 3.0 + 3.0 * index as f32);
        painter.rect_filled(Rect::from_min_size(from, vec2(length + 1.0, 1.0)), 0.5, theme::color("text-color"));
    }
}

fn paint_face(painter: &Painter, rect: Rect) {
    let stroke = Stroke::new(1.0, theme::color("text-color"));
    painter.circle_stroke(rect.center(), 7.5, stroke);
    for x in [-2.0, 2.0] {
        painter.circle_filled(rect.center() + vec2(x, -1.5), 1.2, stroke.color);
    }
    let smile = (0..=8).map(|step| {
        let angle = (30.0 + 15.0 * step as f32).to_radians();
        rect.center() + 4.0 * vec2(angle.cos(), angle.sin())
    });
    painter.add(Shape::line(smile.collect(), stroke));
}

fn paint_video(painter: &Painter, rect: Rect) {
    let color = theme::color("text-color");
    painter.rect_filled(Rect::from_center_size(rect.center(), vec2(16.0, 12.0)), 3.0, color);
    let play = [(6.4, 5.2), (10.6, 7.6), (6.4, 10.0)].map(|(x, y)| pos2(rect.left() + x, rect.top() + y));
    painter.add(Shape::convex_polygon(play.to_vec(), theme::color("background"), Stroke::NONE));
}
