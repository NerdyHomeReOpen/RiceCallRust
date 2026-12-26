//! The emoji picker and, for the message field, its font bar and colour palette.

use std::rc::Rc;

use eframe::egui::{Color32, pos2, vec2};

use crate::{
    app::{App, Window},
    assets,
    dom::{Anchor, El, div, image, select},
    i18n::t,
    theme,
};

/// The App's own emoji, by code; the message text holds `:1:`. There is no 28.
// images: smiles/*.gif
pub const CODES: std::ops::RangeInclusive<u32> = 1..=61;

const NAMES: [&str; 61] = [
    "微笑", "開懷笑", "眨眼", "驚訝", "吐舌笑臉", "生氣", "怕怕", "尷尬", "難過", "哭泣", "失望", "困了", "好好笑", "啵", "電到了", "汗",
    "流口水", "我吐", "???", "噓", "不說", "色迷迷", "可愛", "YEAH", "崩潰", "鄙視你", "開心", "", "暈", "挖鼻孔", "撒嬌", "鼓掌", "害羞",
    "欠揍", "飛吻", "大哭", "偷偷笑", "送花給你", "拍桌子", "拜拜", "抓狂", "扭捏", "嗷嗷嗷", "啾啾", "耍酷", "睫毛彎彎", "好愛你", "NO",
    "YES", "握個手", "便便", "砸死你", "工作忙", "阿彌陀佛", "玫瑰", "約會", "西瓜", "禮物", "音樂", "抱抱", "帶血的刀",
];

/// Faces of the second tab. The App loads pictures of all of them from the web; here the system font draws them.
const FACES: &str = "😀😃😄😁😆😅🤣😂🙂🙃😉😊😇🥰😍🤩😘😗😚😙😋😛😜🤪😝🤑🤗🤭🤫🤔🤐🤨😐😑😶😏😒🙄😬🤥😌😔😪🤤😴😷🤒🤕🤢🤮\
🤧🥵🥶🥴😵🤯🤠🥳😎🤓🧐😕😟🙁😮😯😲😳🥺😦😧😨😰😥😢😭😱😖😣😞😓😩😫🥱😤😡😠🤬😈👿💀💩🤡👻👽🤖😺😸😹😻👋👌✌🤞👍👎👏🙏💪🎉🎁🎵🌹🍚🍉🍰🍺⚽🎮🎤🎧";

pub fn is_emoji(code: &str) -> bool {
    code.parse::<u32>().is_ok_and(|code| CODES.contains(&code) && code != 28)
}

type Insert = Rc<dyn Fn(&mut App, &str)>;

pub struct Picker {
    tab: usize,
    /// The bar with font size and colour that the message field has.
    has_font_bar: bool,
    is_palette_open: bool,
    insert: Insert,
}

impl Picker {
    pub fn new(has_font_bar: bool, insert: impl Fn(&mut App, &str) + 'static) -> Self {
        Self { tab: 0, has_font_bar, is_palette_open: false, insert: Rc::new(insert) }
    }

    pub fn view(&self, window: &Window) -> El {
        let mut faces: Vec<El> = Vec::new();
        let cell = "flex items-center justify-center overflow-hidden cursor-pointer border-r border-b border-r-border-subtle border-b-border-subtle hover:bg-hover";
        if self.tab == 0 {
            faces.extend(CODES.filter(|code| *code != 28).map(|code| {
                let insert = self.insert.clone();
                div(cell)
                    .child(image(format!("smiles/{code}.gif"), "w-[16px] h-[16px]"))
                    .title(NAMES[code as usize - 1])
                    .click(move |app, _| insert(app, &format!(":{code}:")))
            }));
        } else {
            faces.extend(FACES.chars().map(|face| {
                let insert = self.insert.clone();
                div(cell).child(div("text-[16px]").text(face)).click(move |app, _| insert(app, &face.to_string()))
            }));
        }
        let page = if self.tab == 2 {
            div("grid place-items-center w-full h-full text-text-color-quaternary").text(t("soon"))
        } else {
            div("w-full h-full overflow-y-auto [&::-webkit-scrollbar]:hidden").key(self.tab).child(
                div("grid grid-cols-[repeat(10,1fr)] auto-rows-[24px] w-full bg-background border-t border-l border-t-border-subtle border-l-border-subtle").children(faces),
            )
        };
        let tab = |index: usize, classes: &'static str| {
            div("w-[42px] h-[32px] cursor-pointer bg-no-repeat opacity-85")
                .class(classes)
                .class(if self.tab == index { "bg-position-[0_-32px]" } else { "bg-position-[0_-1px] hover:bg-position-[-42px_-1px]" })
                .click(move |app, _| {
                    if let Some(picker) = app.win().menu.as_mut().and_then(|menu| menu.emoji_mut()) {
                        picker.tab = index;
                    }
                })
        };
        div("fixed z-10000 flex flex-col pr-px pb-px bg-background rounded-[2px] shadow-box-shadow")
            .when(self.has_font_bar, |el| el.child(font_bar(window)))
            .child(div("relative self-center w-[250px] h-[145px] m-[10px] overflow-hidden").child(page))
            .child(
                div("flex gap-[8px] items-center h-[32px] pl-[15px] bg-background-secondary border-t border-t-border")
                    .child(tab(0, "bg-[url('/im/deftab.svg')]"))
                    .child(tab(1, "bg-[url('/im/vipEm_Sign.svg')]"))
                    .child(tab(2, "bg-[url('/im/viptab.svg')]")),
            )
            .when(self.is_palette_open, |el| el.child(palette()))
    }
}

/// Font size of the messages the user writes, in pixels.
pub fn font_size(window: &Window) -> i64 {
    match window.get("font-size") {
        0 => 13,
        size => size,
    }
}

pub fn text_color(window: &Window) -> Color32 {
    theme::rgb(window.get("text-color") as u32)
}

fn font_bar(window: &Window) -> El {
    let sizes = (8..=24).map(|size| format!("{size}px")).collect();
    div("flex gap-[5px] items-center h-[34px] pt-[10px] pl-[10px]")
        .child(div("w-[12px] h-[12px] mr-[8px] ml-[10px] bg-[url('/channel/FontButton.svg')] bg-no-repeat bg-center bg-contain"))
        .child(select("w-[65px]", sizes, font_size(window) as usize - 8, |app, index| app.win().set("font-size", index as i64 + 8)))
        .child(
            div("group relative w-[90px] ml-[8px] cursor-pointer")
                .child(
                    div("flex items-center w-full h-[28px] pr-[25px] bg-background border border-border shadow-input-inset group-hover:border-border-secondary")
                        .child(div("w-[50px] h-[17px] ml-[6px] border border-border").bg(text_color(window))),
                )
                .child(div("absolute top-[8px] right-[1px] w-[20px] h-[12px] bg-no-repeat bg-[url('/login_combobox_triangle.svg')] bg-position-[-7px_0]"))
                .click(|app, _| {
                    if let Some(picker) = app.win().menu.as_mut().and_then(|menu| menu.emoji_mut()) {
                        picker.is_palette_open = !picker.is_palette_open;
                    }
                }),
        )
}

/// The colour field: pressing takes the colour under the pointer, releasing closes it.
fn palette() -> El {
    div("fixed z-10001 p-[5px] bg-background border border-border shadow-box-shadow").anchor(Anchor::Beside { is_right: true }).child(
        div("relative w-[270px] h-[105px] cursor-crosshair bg-[url('/skin_palette.svg')] bg-no-repeat bg-cover").drag(|app, event| {
            let place = ((event.pos - event.rect.min) / event.rect.size()).clamp(vec2(0.0, 0.0), vec2(0.999, 0.999));
            if let Some(color) = assets::pixel("skin_palette.svg", pos2(place.x, place.y)) {
                let [r, g, b, _] = color.to_array();
                app.win().set("text-color", i64::from(r) << 16 | i64::from(g) << 8 | i64::from(b));
            }
            if !event.ctx.input(|i| i.pointer.primary_down())
                && let Some(picker) = app.win().menu.as_mut().and_then(|menu| menu.emoji_mut())
            {
                picker.is_palette_open = false;
            }
        }),
    )
}

/// The button that opens the picker.
pub fn button(is_above: bool, picker: impl FnOnce() -> Picker + 'static) -> El {
    div("w-[18px] min-w-[18px] h-[18px] cursor-pointer bg-[url('/channel/FaceButton.svg')] bg-no-repeat bg-[position:0_0] hover:bg-[position:-18px_0] active:bg-[position:-36px_0]")
        .click(move |app, event| {
            let menu = super::menu::Menu::emoji(event, is_above, picker());
            app.win().menu = Some(menu);
        })
}
