//! The emoji picker and, for the message field, its font bar and colour palette.

use eframe::egui::{Color32, Pos2, vec2};

use crate::{
    app::App,
    assets,
    dom::{Anchor, El, div, image, select},
    text::{EMOJI, rich},
};

/// Faces of the second tab. The App loads pictures of all of them from the web; here the system font draws them.
const FACES: &str = "😀😃😄😁😆😅🤣😂🙂🙃😉😊😇🥰😍🤩😘😗😚😙😋😛😜🤪😝🤑🤗🤭🤫🤔🤐🤨😐😑😶😏😒🙄😬🤥😌😔😪🤤😴😷🤒🤕🤢🤮\
🤧🥵🥶🥴😵🤯🤠🥳😎🤓🧐😕😟🙁😮😯😲😳🥺😦😧😨😰😥😢😭😱😖😣😞😓😩😫🥱😤😡😠🤬😈👿💀💩🤡👻👽🤖😺😸😹😻👋👌✌🤞👍👎👏🙏💪🎉🎁🎵🌹🍚🍉🍰🍺⚽🎮🎤🎧";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tools {
    /// Only the emoji.
    None,
    /// Font size and colour too, for a message field.
    Font,
    /// Nothing but the colours.
    Palette,
}

pub struct Picker {
    tab: usize,
    tools: Tools,
    /// Where the palette over the font bar opened.
    palette_at: Option<Pos2>,
    /// The place under the pointer in the colour field, from 0 to 1, while the button is down.
    marker: Option<Pos2>,
    /// The field that gets the emoji.
    key: String,
}

fn insert(app: &mut App, key: &str, code: u32) {
    let is_rich = app.inputs.is_rich(key);
    app.inputs.insert(key, &if is_rich { rich::emoji(code).to_string() } else { format!(":{code}:") });
}

/// The picker that is open in the window where something happens.
fn picker(app: &mut App) -> Option<&mut Picker> {
    app.win().menu.as_mut().and_then(|menu| menu.emoji_mut())
}

impl Picker {
    pub fn new(tools: Tools, key: impl Into<String>) -> Self {
        Self { tab: 0, tools, palette_at: None, marker: None, key: key.into() }
    }

    pub fn view(&self, app: &App) -> El {
        if self.tools == Tools::Palette {
            return self.palette(app);
        }
        let cell = |inside: El| div("flex items-center justify-center cursor-pointer border-r border-b border-r-border-subtle border-b-border-subtle hover:outline-main-color").child(inside);
        let faces: Vec<El> = if self.tab == 0 {
            // images: smiles/*.gif
            let own = |code: u32| {
                let key = self.key.clone();
                cell(image(format!("smiles/{code}.gif"), "w-[19px] h-[19px]")).click(move |app, _| insert(app, &key, code))
            };
            EMOJI.filter(|code| *code != 28).map(own).collect()
        } else {
            let face = |face: char| {
                let key = self.key.clone();
                cell(div("text-[19px] leading-[19px]").text(face)).click(move |app, _| app.inputs.insert(&key, &face.to_string()))
            };
            FACES.chars().map(face).collect()
        };
        let tab = |index: usize, classes: &'static str| {
            div("emoji-tab").class(classes).class_if(self.tab == index, "selected").click(move |app, _| {
                if let Some(picker) = picker(app) {
                    picker.tab = index;
                }
            })
        };
        div("floating fixed z-10000 flex flex-col gap-[5px] w-[300px] px-px pt-[11px] pb-px bg-background outline-floating-border rounded-[2px]")
            .when(self.tools == Tools::Font, |el| el.child(self.font_bar(app)))
            .child(div("h-[170px] pl-[8px]").child(div("emoji-grid").key(self.tab).children(faces)))
            .child(
                div("flex gap-[8px] h-[32px] mt-[6px] pl-[10px] bg-background-secondary border-t border-t-floating-line")
                    .child(tab(0, "bg-[url('/im/deftab.png')]"))
                    .child(tab(1, "bg-[url('/im/vipEm_Sign.png')]"))
                    .child(div("emoji-tab unavailable bg-[url('/im/viptab.png')]")),
            )
            .when_some(self.palette_at, |el, pos| el.child(self.palette(app).anchor(Anchor::At { pos, is_right: false, is_down: false })))
    }

    fn font_bar(&self, app: &App) -> El {
        let look = app.inputs.look(&self.key);
        let sizes = TEXT_SIZES.map(|size| format!("{size}px")).collect();
        let key = self.key.clone();
        let size = look.size.unwrap_or(DEFAULT_SIZE) as usize - TEXT_SIZES.start();
        div("flex gap-[5px] items-center h-[24px] pl-[10px]")
            .child(div("flex-[0_0_12px] w-[12px] h-[12px] mr-[8px] ml-[10px] bg-[url('/channel/FontButton.png')] bg-no-repeat bg-center bg-contain"))
            .child(select("w-[65px]!", sizes, size, move |app, index| app.inputs.change_look(&key, |look| look.size = Some((index + TEXT_SIZES.start()) as f32))))
            .child(
                div("select-box w-[90px]! ml-[8px] cursor-pointer")
                    .child(div("color-box flex items-center w-full h-[23px] pl-[5px]").child(div("w-[50px] h-[13px] border border-border").bg(look.color.unwrap_or(Color32::BLACK))))
                    .click(|app, event| {
                        if let Some(picker) = picker(app) {
                            picker.palette_at = if picker.palette_at.is_some() { None } else { Some(event.rect.right_top()) };
                        }
                    }),
            )
    }

    /// The colour field, where releasing the button takes the colour, and the colours that were used last.
    fn palette(&self, app: &App) -> El {
        let key = self.key.clone();
        let recent = (0..RECENT_COLORS).map(|index| match app.recent_colors.get(index) {
            Some(color) => {
                let (key, color) = (self.key.clone(), *color);
                let [r, g, b, _] = color.to_array();
                div("h-[20px] cursor-pointer border border-border hover:border-border-highlight")
                    .bg(color)
                    .title(format!("#{r:02x}{g:02x}{b:02x}"))
                    .click(move |app, _| choose_color(app, &key, color))
            }
            None => div("h-[20px] border border-border"),
        });
        let field = div("relative w-[270px] h-[105px] cursor-crosshair bg-[url('/skin_palette.png')] bg-no-repeat bg-cover")
            .when_some(self.marker, |el, place| {
                let color = assets::pixel("skin_palette.png", place).unwrap_or(Color32::BLACK);
                el.child(div("absolute w-[12px] h-[12px] -translate-x-1/2 -translate-y-1/2 pointer-events-none border-2 border-text-inverse rounded-full shadow-marker").left(270.0 * place.x).top(105.0 * place.y).bg(color))
            })
            .drag(move |app, event| {
                // Dragging past an edge keeps the colour at that edge.
                let place = ((event.pos - event.rect.min) / event.rect.size()).clamp(vec2(0.0, 0.0), vec2(0.999, 0.999)).to_pos2();
                let is_down = event.ctx.input(|i| i.pointer.primary_down());
                if let Some(picker) = picker(app) {
                    picker.marker = is_down.then_some(place);
                }
                if !is_down && let Some(color) = assets::pixel("skin_palette.png", place) {
                    choose_color(app, &key, color);
                }
            });
        div("floating menu-box fixed z-10000 p-[5px]").child(field).child(div("grid grid-cols-[repeat(8,1fr)] gap-[4px] mt-[5px]").children(recent))
    }
}

/// The sizes that a text in a message or an announcement can have, in pixels.
pub const TEXT_SIZES: std::ops::RangeInclusive<usize> = 8..=24;
pub const DEFAULT_SIZE: f32 = 12.0;

/// How many colours the palette remembers.
const RECENT_COLORS: usize = 8;

fn choose_color(app: &mut App, key: &str, color: Color32) {
    app.recent_colors.retain(|other| *other != color);
    app.recent_colors.insert(0, color);
    app.recent_colors.truncate(RECENT_COLORS);
    app.inputs.change_look(key, |look| look.color = Some(color));
    match picker(app) {
        Some(picker) if picker.tools == Tools::Font => picker.palette_at = None,
        _ => app.win().menu = None,
    }
}

/// Makes an element open the picker, over it or below it.
pub fn opens(el: El, is_above: bool, tools: Tools, key: impl Into<String>) -> El {
    let key = key.into();
    el.click(move |app, event| {
        let menu = super::menu::Menu::emoji(event, is_above, Picker::new(tools, key));
        app.win().menu = Some(menu);
    })
}

/// The button that opens the picker.
pub fn button(is_above: bool, tools: Tools, key: impl Into<String>) -> El {
    let look = "w-[18px] min-w-[18px] h-[18px] cursor-pointer bg-[url('/channel/FaceButton.png')] bg-no-repeat bg-[position:0_0] hover:bg-[position:-18px_0] active:bg-[position:-36px_0]";
    opens(div(look), is_above, tools, key)
}
