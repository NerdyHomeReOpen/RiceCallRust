use std::{borrow::Cow, hash::Hash};

use eframe::egui::{Color32, Context, Id, Painter, Pos2, Rect, Vec2};

use crate::{app::App, video::Video};

/// Where and how something happened, for handlers that open menus or drag things.
#[derive(Clone)]
pub struct Event {
    pub ctx: Context,
    /// Pointer position in the window.
    pub pos: Pos2,
    /// The element that has the handler.
    pub rect: Rect,
    /// While something is dragged, the element before that one in the same parent: a handle changes its size.
    pub before: Rect,
    /// The pointer only rests here. Such a handler asks for a new frame itself when it changed something.
    pub is_hover: bool,
}

pub type Act = Box<dyn FnOnce(&mut App, &Event)>;
pub type Change = Box<dyn FnOnce(&mut App, &str)>;
/// Gets how many steps the wheel turned, those away from the user less those towards them.
pub type Wheel = Box<dyn FnOnce(&mut App, i32)>;
pub type Paint = Box<dyn FnOnce(&Painter, Rect)>;

/// A piece of flowing text; pictures and links flow with the words.
pub enum Run {
    Text { text: String, classes: Cow<'static, str>, click: Option<Act> },
    /// `column` is the left edge of the part that is shown, in pixels of the picture; without it all of it is shown.
    Image { name: String, size: Vec2, column: Option<f32>, stand: Stand },
    Break,
}

/// How a picture stands in a line of text.
#[derive(Clone, Copy, PartialEq)]
pub enum Stand {
    /// On the line on which the letters stand.
    Letters,
    /// From the top of the letters downwards, and then moved: `align-text-top` with `left` and `top`.
    Top(Vec2),
    /// Beside the text without making the line higher, so many pixels below its top. `after` is the room to the text.
    Mark { top: f32, after: f32 },
}

impl Run {
    pub fn text(text: impl Into<String>, classes: impl Into<Cow<'static, str>>) -> Self {
        Self::Text { text: text.into(), classes: classes.into(), click: None }
    }

    pub fn link(text: impl Into<String>, classes: impl Into<Cow<'static, str>>, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        Self::Text { text: text.into(), classes: classes.into(), click: Some(Box::new(act)) }
    }

    pub fn image(name: impl Into<String>, size: Vec2) -> Self {
        Self::Image { name: name.into(), size, column: None, stand: Stand::Letters }
    }

    /// One cell of a picture with several in a row.
    pub fn cell(name: impl Into<String>, column: f32, size: Vec2, shift: Vec2) -> Self {
        Self::Image { name: name.into(), size, column: Some(column), stand: Stand::Top(shift) }
    }

    /// A square picture in front of a text.
    pub fn mark(name: impl Into<String>, side: f32, after: f32, top: f32) -> Self {
        Self::Image { name: name.into(), size: Vec2::splat(side), column: None, stand: Stand::Mark { top, after } }
    }
}

/// A text field. Its text lives in [`super::Inputs`] under `key`.
#[derive(Default, Clone)]
pub struct InputSpec {
    pub key: String,
    pub placeholder: String,
    /// The colour of the placeholder, when it is not the usual one.
    pub hint_color: Option<&'static str>,
    pub password: bool,
    pub multiline: bool,
    pub read_only: bool,
    pub max_len: Option<usize>,
    /// The characters have looks, see [`super::Inputs::rich`].
    pub rich: bool,
}

pub(super) enum Kind {
    Box,
    Text(String),
    Rich(Vec<Run>),
    Image(String),
    /// A white picture that takes the text colour.
    Icon(String),
    Input(InputSpec),
    Select { options: Vec<String>, selected: usize, on_select: Option<Box<dyn FnOnce(&mut App, usize)>> },
    Paint(Option<Paint>),
}

#[derive(Default)]
pub(super) struct Handlers {
    pub click: Option<Act>,
    pub double_click: Option<Act>,
    pub menu: Option<Act>,
    pub hover: Option<Act>,
    pub wheel: Option<Wheel>,
    pub drag: Option<Act>,
    pub drop: Option<Act>,
    pub outside: Option<Act>,
    pub enter: Option<Act>,
    pub step: Option<Box<dyn FnOnce(&mut App, i64)>>,
    pub focus: Option<Act>,
    pub blur: Option<Act>,
    pub change: Option<Change>,
}

/// Lengths that a screen computes, applied after the classes.
#[derive(Default, Clone, Copy)]
pub(super) struct Inline {
    pub width: Option<f32>,
    pub width_percent: Option<f32>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub max_height: Option<f32>,
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub bg: Option<Color32>,
    pub color: Option<Color32>,
    pub bg_pos: Option<Vec2>,
    pub opacity: Option<f32>,
    /// Top and bottom colour of the background.
    pub gradient: Option<[Color32; 2]>,
}

/// Where a floating element goes. It is moved back into the window when it would leave it.
#[derive(Clone, Copy)]
pub enum Anchor {
    /// A corner of the element is at this point; it extends to the right / down from there, or to the left / up.
    At { pos: Pos2, is_right: bool, is_down: bool },
    /// Beside the menu whose entry is the parent of this element.
    Submenu,
    /// Near the pointer at this place, like a tooltip.
    Pointer(Pos2),
}

pub struct El {
    pub(super) anchor: Option<Anchor>,
    pub(super) classes: Cow<'static, str>,
    pub(super) kind: Kind,
    pub(super) children: Vec<El>,
    pub(super) key: Option<Id>,
    pub(super) on: Handlers,
    pub(super) inline: Inline,
    pub(super) title: Option<String>,
    pub(super) window_drag: bool,
    pub(super) end: Option<&'static str>,
    pub(super) scroll_x: Option<f32>,
    pub(super) mark: Option<&'static str>,
    pub(super) image: Option<String>,
    pub(super) video: Option<Video>,
}

fn new(classes: Cow<'static, str>, kind: Kind) -> El {
    El {
        anchor: None,
        classes,
        kind,
        children: Vec::new(),
        key: None,
        on: Handlers::default(),
        inline: Inline::default(),
        title: None,
        window_drag: false,
        end: None,
        scroll_x: None,
        mark: None,
        image: None,
        video: None,
    }
}

/// A box, like an HTML `<div>`.
pub fn div(classes: impl Into<Cow<'static, str>>) -> El {
    new(classes.into(), Kind::Box)
}

/// Plain text without a box of its own.
pub fn txt(text: impl Into<String>) -> El {
    new("".into(), Kind::Text(text.into()))
}

/// A picture from `public/`, stretched to the size its classes give.
pub fn image(name: impl Into<String>, classes: impl Into<Cow<'static, str>>) -> El {
    new(classes.into(), Kind::Image(name.into()))
}

/// One of the symbols of `assets/img/icon`, as high as `size-[…]` in `classes` says.
pub fn icon(name: &str, classes: impl Into<Cow<'static, str>>) -> El {
    new(classes.into(), Kind::Icon(format!("icon/{name}.png")))
}

/// Text with pictures, links and mixed styles.
pub fn rich(runs: Vec<Run>, classes: impl Into<Cow<'static, str>>) -> El {
    new(classes.into(), Kind::Rich(runs))
}

pub fn input(key: impl Into<String>, classes: impl Into<Cow<'static, str>>) -> El {
    new(format!("line {}", classes.into()).into(), Kind::Input(InputSpec { key: key.into(), ..Default::default() }))
}

pub fn textarea(key: impl Into<String>, classes: impl Into<Cow<'static, str>>) -> El {
    new(format!("area {}", classes.into()).into(), Kind::Input(InputSpec { key: key.into(), multiline: true, ..Default::default() }))
}

/// A drop-down list, `.select-box select` of the App.
pub fn select(
    classes: impl Into<Cow<'static, str>>,
    options: Vec<String>,
    selected: usize,
    on_select: impl FnOnce(&mut App, usize) + 'static,
) -> El {
    let classes = format!("select-box shrink-0 cursor-pointer {}", classes.into());
    let label = options.get(selected).cloned().unwrap_or_default();
    // Like in a browser, the field is as wide as its longest option; characters over U+02FF count double.
    let width = |text: &&String| text.chars().map(|c| if c > '\u{2ff}' { 2 } else { 1 }).sum::<usize>();
    let widest = options.iter().max_by_key(width).cloned().unwrap_or_default();
    let texts = div("flex flex-1 flex-col min-w-0").child(div("truncate").text(label)).child(div("h-0 overflow-hidden whitespace-nowrap").text(widest));
    new(classes.into(), Kind::Select { options, selected, on_select: Some(Box::new(on_select)) }).child(div("select").child(texts))
}

impl El {
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    /// Like in React, an empty text leaves nothing behind, not even a line.
    pub fn text(self, text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() { self } else { self.child(txt(text)) }
    }

    /// Changes the element only when `condition` holds.
    pub fn when(self, condition: bool, change: impl FnOnce(Self) -> Self) -> Self {
        if condition { change(self) } else { self }
    }

    /// Adds classes, e.g. those of a selected tab.
    pub fn when_some<T>(self, value: Option<T>, change: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(value) => change(self, value),
            None => self,
        }
    }

    pub fn class(mut self, classes: &str) -> Self {
        if !classes.is_empty() {
            self.classes = format!("{} {classes}", self.classes).into();
        }
        self
    }

    pub fn class_if(self, condition: bool, classes: &str) -> Self {
        if condition { self.class(classes) } else { self }
    }

    /// Keeps the identity (scroll position, hover) of a list item when the list changes.
    pub fn key(mut self, key: impl Hash + std::fmt::Debug) -> Self {
        self.key = Some(Id::unique(key));
        self
    }

    pub fn click(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.click = Some(Box::new(act));
        self
    }

    pub fn double_click(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.double_click = Some(Box::new(act));
        self
    }

    /// Right click.
    pub fn menu(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.menu = Some(Box::new(act));
        self
    }

    /// Runs in every frame in which the pointer is over the element.
    pub fn hover(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.hover = Some(Box::new(act));
        self
    }

    /// Runs when the button goes down on the element and in every frame until it is released.
    /// The wheel turns while the pointer is here.
    pub fn wheel(mut self, act: impl FnOnce(&mut App, i32) + 'static) -> Self {
        self.on.wheel = Some(Box::new(act));
        self
    }

    pub fn drag(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.drag = Some(Box::new(act));
        self
    }

    /// Runs when the button is released over the element, wherever it went down.
    pub fn drop(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.drop = Some(Box::new(act));
        self
    }

    /// Runs when the button goes down anywhere else, to close menus.
    pub fn outside(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.outside = Some(Box::new(act));
        self
    }

    /// Enter in a text field.
    pub fn enter(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.enter = Some(Box::new(act));
        self
    }

    /// The up and down keys in a text field, which make its number larger or smaller by one.
    pub fn step(mut self, act: impl FnOnce(&mut App, i64) + 'static) -> Self {
        self.on.step = Some(Box::new(act));
        self
    }

    /// Runs when a text field gets the keyboard.
    pub fn focus(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.focus = Some(Box::new(act));
        self
    }

    /// Runs when a text field loses the keyboard.
    pub fn blur(mut self, act: impl FnOnce(&mut App, &Event) + 'static) -> Self {
        self.on.blur = Some(Box::new(act));
        self
    }

    pub fn change(mut self, act: impl FnOnce(&mut App, &str) + 'static) -> Self {
        self.on.change = Some(Box::new(act));
        self
    }

    /// Dragging this element moves the window, like `-webkit-app-region: drag`.
    pub fn window_drag(mut self) -> Self {
        self.window_drag = true;
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A list that shows its end until the user scrolls up. The name is for [`super::Dom::is_near_end`].
    pub fn keep_at_end(mut self, name: &'static str) -> Self {
        self.end = Some(name);
        self
    }

    /// A name for [`super::Dom::reveal`].
    pub fn mark(mut self, name: &'static str) -> Self {
        self.mark = Some(name);
        self
    }

    /// Scrolls horizontally to this offset, with an animation.
    pub fn scroll_x(mut self, offset: f32) -> Self {
        self.scroll_x = Some(offset);
        self
    }

    /// Draws with egui directly, for gradients and other things classes cannot express.
    pub fn paint(mut self, paint: impl FnOnce(&Painter, Rect) + 'static) -> Self {
        self.kind = Kind::Paint(Some(Box::new(paint)));
        self
    }

    /// The room for a video, see [`super::Dom::places`].
    pub fn video(mut self, video: Video) -> Self {
        self.video = Some(video);
        self
    }

    /// Background picture whose name the screen computes.
    pub fn bg_image(mut self, name: impl Into<String>) -> Self {
        self.image = Some(name.into());
        self
    }

    /// Places a floating element (`fixed`) by its own size.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = Some(anchor);
        self
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.placeholder = text.into();
        }
        self
    }

    pub fn hint_color(mut self, name: &'static str) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.hint_color = Some(name);
        }
        self
    }

    pub fn password(mut self) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.password = true;
        }
        self
    }

    pub fn read_only(mut self) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.read_only = true;
        }
        self
    }

    pub fn styled(mut self) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.rich = true;
        }
        self
    }

    pub fn max_len(mut self, max: usize) -> Self {
        if let Kind::Input(spec) = &mut self.kind {
            spec.max_len = Some(max);
        }
        self
    }

    pub fn w(mut self, value: f32) -> Self {
        self.inline.width = Some(value);
        self
    }

    /// A part of the width of its parent, from 0 to 1.
    pub fn w_share(mut self, value: f32) -> Self {
        self.inline.width_percent = Some(value);
        self
    }

    pub fn h(mut self, value: f32) -> Self {
        self.inline.height = Some(value);
        self
    }

    /// The most height, as a flexible part of its parent.
    pub fn max_h(mut self, value: f32) -> Self {
        self.inline.max_height = Some(value);
        self
    }

    pub fn min_w(mut self, value: f32) -> Self {
        self.inline.min_width = Some(value);
        self
    }

    pub fn left(mut self, value: f32) -> Self {
        self.inline.left = Some(value);
        self
    }

    pub fn top(mut self, value: f32) -> Self {
        self.inline.top = Some(value);
        self
    }

    pub fn bg(mut self, color: Color32) -> Self {
        self.inline.bg = Some(color);
        self
    }

    pub fn gradient(mut self, top: Color32, bottom: Color32) -> Self {
        self.inline.gradient = Some([top, bottom]);
        self
    }

    pub fn bg_pos(mut self, x: f32, y: f32) -> Self {
        self.inline.bg_pos = Some(Vec2::new(x, y));
        self
    }

}
