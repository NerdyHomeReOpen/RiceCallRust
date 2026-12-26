//! The field in which announcements are written, with its toolbar, and the preview.

use eframe::egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

use crate::{
    app::{App, Window},
    dom::{El, Event, div, select, textarea},
    text::rich::{self, FONTS, Look, Side},
    theme,
    views::{
        emoji::{self, Tools},
        markdown,
        menu::Menu,
    },
};

const BUTTON: &str = "flex shrink-0 items-center justify-center w-[26px] h-[26px] px-[4px] text-text-color cursor-pointer bg-background border border-border rounded-[3px] hover:bg-hover active:bg-selected";
/// The look of a button whose style the text at the caret has.
const PRESSED: &str = "flex shrink-0 items-center justify-center w-[26px] h-[26px] px-[4px] text-text-inverse cursor-pointer bg-popup-tab-active border border-button-primary-border rounded-[3px]";
const LEFT: [(f32, f32); 4] = [(2.0, 11.0), (2.0, 7.0), (2.0, 11.0), (2.0, 7.0)];
const CENTER: [(f32, f32); 4] = [(2.0, 11.0), (4.0, 7.0), (2.0, 11.0), (4.0, 7.0)];
const RIGHT: [(f32, f32); 4] = [(2.0, 11.0), (6.0, 7.0), (2.0, 11.0), (6.0, 7.0)];

/// The text is in the field `announcement` of the window.
pub fn view(app: &App, window: &Window, is_preview: bool) -> El {
    let key = window.key("announcement");
    if is_preview {
        let text = markdown::view(&rich::to_html(&app.inputs.rich(&key)));
        return div("w-full h-[380px] p-[2px] overflow-y-auto bg-background border border-border").child(text);
    }
    let look = app.inputs.look(&key);
    let toggle = |is_on: bool, letter: &'static str, classes: &'static str, change: fn(&mut Look, usize)| {
        let key = key.clone();
        div(if is_on { PRESSED } else { BUTTON })
            .child(div(classes).text(letter))
            .click(move |app, _| app.inputs.change_look(&key, |look| change(look, usize::from(!is_on))))
    };
    let align = |side: Side, lines: [(f32, f32); 4]| {
        let (key, is_on) = (key.clone(), look.side == Some(side));
        div(if is_on { PRESSED } else { BUTTON })
            .child(div("w-[16px] h-[16px]").paint(move |painter, rect| paint_lines(painter, rect, lines, theme::color(if is_on { "text-inverse" } else { "text-color" }))))
            .click(move |app, _| app.inputs.set_side(&key, side))
    };
    let sizes = (8..=24).map(|size| format!("{size}px")).collect();
    let size = look.size.map_or(13, |size| size as usize).clamp(8, 24);
    let toolbar = div("relative flex flex-wrap shrink-0 gap-[8px] p-[4px]")
        .child(select("", FONTS.map(|(name, _)| name.to_owned()).to_vec(), look.font.map_or(1, usize::from), |app, index| {
            let key = app.win().key("announcement");
            app.inputs.change_look(&key, |look| look.font = Some(index as u8));
        }))
        .child(select("", sizes, size - 8, |app, index| {
            let key = app.win().key("announcement");
            app.inputs.change_look(&key, |look| look.size = Some(index as f32 + 8.0));
        }))
        .child(align(Side::Left, LEFT))
        .child(align(Side::Center, CENTER))
        .child(align(Side::Right, RIGHT))
        .child(toggle(look.bold, "B", "text-[14px] font-bold", |look, on| look.bold = on == 1))
        .child(toggle(look.italic, "I", "text-[14px] italic", |look, on| look.italic = on == 1))
        .child(toggle(look.underline, "U", "text-[14px] underline", |look, on| look.underline = on == 1))
        .child(div(BUTTON).child(div("w-[16px] h-[16px] rounded-[2px]").bg(look.color.unwrap_or(Color32::BLACK))).click(|app, event| open_picker(app, event, Tools::Palette)))
        .child(div(BUTTON).child(div("w-[16px] h-[16px]").paint(paint_face)).click(|app, event| open_picker(app, event, Tools::None)))
        .child(div(BUTTON).child(div("w-[16px] h-[16px]").paint(paint_video)).class("disabled"));
    div("flex flex-col w-full h-[380px] border border-border")
        .child(toolbar)
        .child(textarea(key, "flex-1 w-full p-[2px] bg-background border-t border-t-border leading-[1.5]").styled())
}

fn open_picker(app: &mut App, event: &Event, tools: Tools) {
    let picker = emoji::Picker::new(tools, app.win().key("announcement"));
    app.win().menu = Some(Menu::emoji(event, false, picker));
}

/// The pictures of the alignment buttons: four lines, each with its start and length.
fn paint_lines(painter: &Painter, rect: Rect, lines: [(f32, f32); 4], color: Color32) {
    for (index, (start, length)) in lines.into_iter().enumerate() {
        let from = rect.min + vec2(start, 3.0 + 3.0 * index as f32);
        painter.rect_filled(Rect::from_min_size(from, vec2(length + 1.0, 1.0)), 0.5, color);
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
