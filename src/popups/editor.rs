//! The field in which announcements are written, with its toolbar and the field of the video, and the preview.

use eframe::egui::Color32;

use super::parts::check;
use crate::{
    app::{App, Window},
    dom::{El, Event, div, icon, input, select, textarea},
    i18n::t,
    text::rich::{self, Char, FONTS, Look, Side},
    video::{
        Video,
        field::{USUAL_SIZE, join, limit, split},
    },
    views::{
        emoji::{self, Tools},
        markdown,
        menu::Menu,
    },
};

/// Puts an announcement into the fields of `window`. With `has_video_field` its first video gets a field of its own.
pub fn prepare(app: &mut App, window: &mut Window, announcement: &str, has_video_field: bool) {
    let (video, text) = if has_video_field { split(announcement) } else { (None, announcement.to_owned()) };
    app.inputs.set_rich(window.key("announcement"), &rich::from_html(&text), None);
    if has_video_field {
        let (width, height) = video.as_ref().and_then(|video| video.size).unwrap_or(USUAL_SIZE);
        window.set("video-auto-size", i64::from(video.as_ref().is_none_or(|video| video.size.is_none())));
        app.inputs.set(window.key("video-link"), video.map_or(String::new(), |video| video.address()));
        app.inputs.set(window.key("video-width"), width.to_string());
        app.inputs.set(window.key("video-height"), height.to_string());
    }
}

/// The announcement with the changes of the user; what stayed the same keeps its old form.
pub fn result(app: &App, window: &Window, old: &str, has_video_field: bool) -> String {
    let chars = app.inputs.rich(&window.key("announcement"));
    if has_video_field { edited(old, video(app, window), &chars) } else { rich::edited(old, &chars) }
}

fn edited(old: &str, video: Option<Video>, chars: &[Char]) -> String {
    let (old_video, old_text) = split(old);
    let text = rich::edited(&old_text, chars);
    if video == old_video && text == old_text { old.to_owned() } else { join(video.as_ref(), &text) }
}

fn video(app: &App, window: &Window) -> Option<Video> {
    let video = Video::from_address(app.inputs.get(&window.key("video-link")))?;
    Some(Video { size: (!window.is("video-auto-size")).then(|| size(app, window)), ..video })
}

/// The nearest size that is allowed; an empty field stands for the usual one.
fn size(app: &App, window: &Window) -> (u32, u32) {
    let read = |name: &str, usual: u32| match app.inputs.get(&window.key(name)) {
        "" => usual,
        text => text.parse().unwrap_or(u32::MAX),
    };
    limit(read("video-width", USUAL_SIZE.0), read("video-height", USUAL_SIZE.1))
}

/// Whether the field of the video is empty or has an address of a video.
pub fn is_video_valid(app: &App, window: &Window) -> bool {
    let link = app.inputs.get(&window.key("video-link"));
    link.trim().is_empty() || Video::from_address(link).is_some()
}

/// `old` is the announcement as it was saved.
pub fn view(app: &App, window: &Window, old: &str, is_preview: bool, has_video_field: bool) -> El {
    let key = window.key("announcement");
    if is_preview {
        let text = markdown::view(&result(app, window, old, has_video_field));
        return div("flex-1 min-w-0 h-full p-[2px] overflow-auto bg-card-background border border-popup-box-border").child(text);
    }
    let look = app.inputs.look(&key);
    let toggle = |is_on: bool, name: &str, classes: &'static str, change: fn(&mut Look, bool)| {
        let key = key.clone();
        tool(name, classes).class_if(is_on, "pressed").click(move |app, _| app.inputs.change_look(&key, |look| change(look, !is_on)))
    };
    let align = |side: Side, name: &str, classes: &'static str| {
        let (key, is_on) = (key.clone(), look.side == Some(side));
        tool(name, classes).class_if(is_on, "pressed").click(move |app, _| app.inputs.set_side(&key, side))
    };
    // The first font is that of the system, whose name is the only one that is translated.
    let mut fonts = FONTS.map(|(name, _)| name.to_owned());
    fonts[0] = t("default-font");
    let first = fonts[0].clone();
    let current = look.font.map_or(0, usize::from);
    let sizes = (8..=24).map(|size| format!("{size}px")).collect();
    let size = look.size.map_or(12, |size| size as usize).clamp(8, 24);
    let space = |classes: &'static str| div("shrink-99 min-w-[3px]").class(classes);
    // The boxes grow with the size of the texts.
    let em = app.settings.get("fontSize") as f32;
    let toolbar = div("announcement-toolbar")
        // The box grows for the first name, which is long in some languages, but not for the name of a font.
        .child(
            div("relative shrink-0 w-max h-[22px]")
                .min_w(7.75 * em)
                .title(fonts[current].clone())
                .child(div("h-0 pr-[20px] pl-[5px] overflow-hidden whitespace-nowrap").text(first))
                .child(select("absolute! inset-0 w-full! min-w-0!", fonts.to_vec(), current, |app, index| {
                    let key = app.win().key("announcement");
                    app.inputs.change_look(&key, |look| look.font = Some(index as u8));
                })),
        )
        .child(space("w-[8px]"))
        .child(select("min-w-0!", sizes, size - 8, |app, index| {
            let key = app.win().key("announcement");
            app.inputs.change_look(&key, |look| look.size = Some(index as f32 + 8.0));
        }).w(4.2 * em))
        .child(space("w-[13px]"))
        .child(toggle(look.bold, "bold", "mr-[6px]", |look, is_on| look.bold = is_on))
        .child(toggle(look.italic, "italic", "mr-[7px]", |look, is_on| look.italic = is_on))
        .child(toggle(look.underline, "underline", "mr-[5px]", |look, is_on| look.underline = is_on))
        .child(align(Side::Left, "align-left", "mr-[5px]"))
        .child(align(Side::Center, "align-center", "mr-[5px]"))
        .child(align(Side::Right, "align-right", "mr-[10px]"))
        .child(div("tool-button mr-px").child(div("w-[16px] h-[16px] rounded-[2px]").bg(look.color.unwrap_or(Color32::BLACK))).click(|app, event| open_picker(app, event, Tools::Palette)))
        .child(tool("smile", "mr-px").click(|app, event| open_picker(app, event, Tools::None)));
    div("flex flex-1 flex-col min-w-0 min-h-0")
        .child(
            div("flex flex-1 flex-col min-h-0 border border-popup-box-border")
                .child(toolbar)
                .child(textarea(key, "flex-1 w-full min-h-0 p-[2px] bg-card-background border-t border-t-popup-box-border").styled()),
        )
        .when(has_video_field, |el| el.child(video_field(app, window)))
}

fn tool(name: &str, classes: &'static str) -> El {
    div("tool-button").class(classes).child(icon(name, "w-[16px] h-[16px]"))
}

fn video_field(app: &App, window: &Window) -> El {
    let is_valid = is_video_valid(app, window);
    let is_auto = window.is("video-auto-size");
    let side = |name: &'static str| {
        let key = window.key(name);
        let typed = key.clone();
        let field = input(key, "field w-[64px] h-[23px] mr-[5px]")
            .change(move |app, text| {
                if text.contains(|c: char| !c.is_ascii_digit()) {
                    app.inputs.set(typed, text.chars().filter(char::is_ascii_digit).collect::<String>());
                }
            })
            // Only when the user leaves the field, since a number is too small until all of its digits are there.
            .blur(|app, _| {
                let (width, height) = size(app, app.window());
                let [wide, high] = ["video-width", "video-height"].map(|name| app.win().key(name));
                app.inputs.set(wide, width.to_string());
                app.inputs.set(high, height.to_string());
            });
        if is_auto { div("disabled").child(field.read_only()) } else { field }
    };
    let name = |key: &str| div("setting-label").text(format!("{}:", t(key)));
    div("flex shrink-0 flex-col mt-[5px] border border-popup-box-border")
        .child(
            div("flex shrink-0 gap-[8px] items-center h-[36px] px-[9px] bg-popup-box-title border-b border-b-popup-box-border")
                .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/play_swf.png')] bg-no-repeat"))
                .child(div("min-w-0 truncate").text(t("video-link"))),
        )
        .child(
            div("flex flex-col pt-[6px] px-[10px]")
                .child(input(window.key("video-link"), "field w-full h-[23px]").class_if(!is_valid, "invalid").placeholder(t("video-link-placeholder")))
                .when(!is_valid, |el| el.child(div("pt-[3px] px-[3px] leading-[1.25] text-text-field-error").text(t("video-link-invalid")))),
        )
        .child(
            div("flex flex-wrap items-center gap-y-[3px] py-[5px] pr-[10px] pl-[9px]")
                .child(name("video-width"))
                .child(side("video-width"))
                .child(name("video-height"))
                .child(side("video-height"))
                .child(check(is_auto, t("video-auto-size"), |app, is_on| app.win().set("video-auto-size", i64::from(is_on))).class("ml-auto")),
        )
}

fn open_picker(app: &mut App, event: &Event, tools: Tools) {
    let picker = emoji::Picker::new(tools, app.win().key("announcement"));
    app.win().menu = Some(Menu::emoji(event, false, picker));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_announcement_with_a_video_changes_only_where_the_user_changed_it() {
        let old = "<p>a</p><yt data-yt='abc'></yt>";
        let (video, text) = split(old);
        let chars = rich::from_html(&text);
        assert_eq!(edited(old, video.clone(), &chars), old);
        assert_eq!(edited(old, None, &chars), "<p>a</p>");
        let other = Video::from_address("https://kick.com/someone");
        assert_eq!(edited(old, other, &chars), "<kick data-kick='someone'></kick><p>a</p>");
        assert_eq!(edited(old, video, &rich::from_html("<p>b</p>")), "<yt data-yt='abc'></yt><p>b</p>");
    }
}
