//! Turns the Tailwind class strings of the App into styles.
//!
//! Only the utilities that the App uses are supported. An unknown class is reported once on stderr,
//! so a typo or a missing utility shows up when the screen is opened.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use eframe::egui::{Color32, CursorIcon, Vec2, vec2};
use taffy::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridTemplateComponent, LengthPercentage, LengthPercentageAuto,
    Overflow, Position, RepetitionCount, TrackSizingFunction,
    style_helpers::{TaffyGridSpan as _, fr, length, minmax, repeat},
};

use crate::theme;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineHeight {
    /// `line-height: normal`, which depends on the font.
    Normal,
    Px(f32),
    Factor(f32),
}

/// Text properties, which children inherit.
#[derive(Clone, PartialEq, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub color: Color32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    /// Place in [`crate::text::rich::FONTS`].
    pub font: Option<u8>,
    pub underline: bool,
    pub strike: bool,
    pub line_height: LineHeight,
    pub align: Align,
    pub nowrap: bool,
    pub break_all: bool,
    /// `text-shadow: 0 0 4px <colour>`.
    pub glow: Option<Color32>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: super::text::base_size(),
            color: Color32::BLACK,
            bold: false,
            italic: false,
            mono: false,
            font: None,
            underline: false,
            strike: false,
            line_height: LineHeight::Normal,
            align: Align::Left,
            nowrap: false,
            break_all: false,
            glow: None,
        }
    }
}

/// `px + percent`, for background positions, insets and translations.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Len {
    pub px: f32,
    pub percent: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BgSize {
    Auto,
    Cover,
    Contain,
    Stretch,
    Px(Vec2),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shadow {
    /// Offset, blur, spread, colour.
    Outer(Vec2, f32, f32, Color32),
    /// `--box-shadow-inset`.
    Inset,
}

#[derive(Clone)]
pub struct Computed {
    pub layout: taffy::Style,
    pub text: TextStyle,
    /// `text-overflow: ellipsis`; not inherited.
    pub ellipsis: bool,
    pub max_lines: Option<usize>,
    pub bg: Color32,
    pub gradient: Option<Vec<Color32>>,
    pub image: Option<Rc<str>>,
    pub bg_pos: [Len; 2],
    pub bg_size: BgSize,
    pub bg_repeat: [bool; 2],
    /// top, right, bottom, left
    pub border_color: [Color32; 4],
    pub dashed: bool,
    /// top-left, top-right, bottom-right, bottom-left
    pub radius: [f32; 4],
    pub shadow: Option<Shadow>,
    pub opacity: f32,
    pub z: i32,
    pub sticky: bool,
    pub translate: [Len; 2],
    pub rotate: f32,
    /// One turn a second.
    pub spin: bool,
    pub gray: bool,
    pub cursor: Option<CursorIcon>,
    pub invisible: bool,
    pub ignore_pointer: bool,
    pub hide_scrollbar: bool,
    pub always_scrollbar: bool,
}

impl Default for Computed {
    fn default() -> Self {
        Self {
            layout: taffy::Style { display: Display::Block, ..Default::default() },
            text: TextStyle::default(),
            ellipsis: false,
            max_lines: None,
            bg: Color32::TRANSPARENT,
            gradient: None,
            image: None,
            bg_pos: [Len::default(); 2],
            bg_size: BgSize::Auto,
            bg_repeat: [true, true],
            border_color: [Color32::TRANSPARENT; 4],
            dashed: false,
            radius: [0.0; 4],
            shadow: None,
            opacity: 1.0,
            z: 0,
            sticky: false,
            translate: [Len::default(); 2],
            rotate: 0.0,
            spin: false,
            gray: false,
            cursor: None,
            invisible: false,
            ignore_pointer: false,
            hide_scrollbar: false,
            always_scrollbar: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Own,
    Before,
    After,
}

/// When a rule applies. States are those of the element itself or of its closest `group`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Always,
    FocusWithin,
    Hover,
    Active,
    GroupHover,
    GroupActive,
}

type Apply = Box<dyn Fn(&mut Computed)>;

pub struct Rule {
    pub target: Target,
    pub when: When,
    /// Later layers win: component classes, then shorthands, axes, single sides, then state variants.
    rank: u8,
    pub apply: Apply,
}

#[derive(Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub is_group: bool,
    pub has_before: bool,
    pub has_after: bool,
}

thread_local! {
    static SHEETS: RefCell<HashMap<String, Rc<Sheet>>> = RefCell::default();
    static UNKNOWN: RefCell<std::collections::HashSet<String>> = RefCell::default();
}

/// Forgets parsed classes, which contain resolved theme colours.
pub fn clear_cache() {
    SHEETS.with_borrow_mut(HashMap::clear);
}

pub fn sheet(classes: &str) -> Rc<Sheet> {
    if let Some(sheet) = SHEETS.with_borrow(|sheets| sheets.get(classes).cloned()) {
        return sheet;
    }
    let mut sheet = Sheet::default();
    add_classes(&mut sheet, classes, Target::Own, When::Always, false);
    sheet.rules.sort_by_key(|rule| rule.rank);
    let sheet = Rc::new(sheet);
    SHEETS.with_borrow_mut(|sheets| sheets.insert(classes.to_owned(), sheet.clone()));
    sheet
}

/// The shared classes of `globals.css` (`@layer components`), written with the same utilities.
fn component(name: &str) -> Option<&'static str> {
    Some(match name {
        "col" => "flex flex-col gap-[5px] justify-start",
        "row" => "flex flex-row gap-[5px] items-center",
        "button" => {
            "flex items-center justify-center w-max min-w-[80px] h-[27px] px-[10px] shrink-0 whitespace-nowrap text-text-color-secondary text-center \
             cursor-pointer border border-border rounded-[5px] gradient-button hover:gradient-button-hover"
        }
        "button-primary" => {
            "text-text-inverse border border-button-primary-border gradient-none bg-button-primary hover:gradient-none hover:bg-button-primary-hover \
             active:bg-button-primary-active"
        }
        "button-success" => {
            "text-text-inverse border border-button-success-border gradient-none bg-button-success hover:gradient-none hover:bg-button-success-hover \
             active:bg-button-success-active"
        }
        "input-box" => "flex w-full",
        "popup-wrapper" => "flex flex-1 flex-col overflow-hidden bg-popup-background",
        "popup-tabs" => "flex h-[40px] bg-sidebar",
        "popup-tab" => "flex items-center justify-center w-max min-w-[100px] h-full px-[10px] text-[12px] text-center",
        "popup-tab-active" => "bg-popup-tab-active",
        "popup-body" => "flex flex-1 min-h-0",
        "popup-sidebar" => "flex h-full min-h-0 bg-no-repeat bg-cover border-r border-r-popup-sidebar-border bg-[url('/setting_left_bg.svg')]",
        "popup-sidebar-tabs" => "flex flex-col w-[145px] h-full",
        "popup-sidebar-tab" => {
            "flex items-center justify-center w-[146px] min-w-full min-h-[28px] px-[10px] py-[5px] text-center cursor-pointer border-y border-r \
             border-y-transparent border-r-transparent"
        }
        "popup-sidebar-tab-active" => "bg-popup-background border-y-popup-sidebar-border",
        "popup-content" => "flex flex-col w-full h-full px-[30px] py-[15px] overflow-x-hidden overflow-y-auto",
        "popup-footer" => "flex shrink-0 gap-[10px] items-center justify-end px-[8px] py-[6px] bg-footer-background border-t border-t-border",
        "dialog-content" => "flex w-full h-fit px-[30px] py-[20px]",
        "dialog-message" => "flex items-center justify-center",
        "dialog-icon" => "w-[36px] min-w-[36px] h-[36px] mr-[10px] bg-no-repeat bg-contain",
        "label" => "py-[5px] pr-[5px] leading-[13px] shrink-0",
        "label-header" => "flex items-center after:self-center after:w-full after:h-px after:ml-[5px] after:bg-main-color",
        "sub-text" => "text-text-color-quaternary",
        "hint-text" => "text-[12px] text-text-color-quaternary",
        "link-text" => "font-medium text-text-link cursor-pointer hover:text-text-link-hover hover:underline",
        "error-text" => "text-text-warning",
        "note-text" => "mt-[3px] text-right",
        "search-box" => "flex items-center w-max bg-background border border-border",
        "search-icon" => {
            "min-w-[17px] min-h-[17px] m-[5px] bg-cover bg-[url('/channel/channel_search.svg')] bg-position-[0_0] group-hover:bg-position-[-17px_0]"
        }
        "resize-handle" => "min-w-[3px] h-full cursor-ew-resize bg-border hover:bg-border-secondary active:bg-border-secondary",
        "resize-handle-vertical" => "w-full min-h-[3px] cursor-ns-resize bg-border hover:bg-border-secondary active:bg-border-secondary",
        "disabled" => "text-text-color-senary! pointer-events-none! grayscale!",
        "vip-icon" => "min-w-[14px] min-h-[14px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/vip_icons.svg')]",
        "vip-icon-big" => "min-w-[55px] min-h-[14px] mr-[2px] bg-no-repeat",
        "permission-male" => "w-[14px] min-w-[14px] h-[16px] min-h-[16px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/UserIconsMale.svg')]",
        "permission-female" => "w-[14px] min-w-[14px] h-[16px] min-h-[16px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/UserIconsFemale.svg')]",
        _ => return None,
    })
}

/// Classes that need no translation: animations, resets, and names the App only uses as markers.
fn is_ignored(name: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "transition", "duration-", "ease-", "animate-", "content-[", "appearance-", "outline-", "will-change", "backdrop-", "snap-", "touch-", "aria-",
        "select-", "align-", "no-underline", "scroll-smooth", "box-border", "resize-none", "aspect-square", "whitespace-pre-wrap", "wrap-", "group",
        "pointer-events-auto",
    ];
    PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// Splits `hover:before:bg-[url(a:b)]` at the colons outside brackets.
fn split_variants(class: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (index, c) in class.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            ':' if depth == 0 => {
                parts.push(&class[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&class[start..]);
    parts
}

fn add_classes(sheet: &mut Sheet, classes: &str, target: Target, when: When, is_component: bool) {
    for class in classes.split_whitespace() {
        let mut parts = split_variants(class);
        let name = parts.pop().unwrap_or_default();
        // `!` at the end is `!important`.
        let (name, is_important) = name.strip_suffix('!').map_or((name, false), |name| (name, true));
        let (mut target, mut when, mut is_scrollbar, mut skip) = (target, when, false, false);
        for variant in parts {
            match variant {
                "before" => target = Target::Before,
                "after" => target = Target::After,
                "hover" => when = When::Hover,
                "active" => when = When::Active,
                "focus" | "focus-within" => when = When::FocusWithin,
                "[&::-webkit-scrollbar]" => is_scrollbar = true,
                v if v.starts_with("group-hover") => when = When::GroupHover,
                v if v.starts_with("group-active") => when = When::GroupActive,
                _ => skip = true,
            }
        }
        if skip {
            report(class);
            continue;
        }
        if name == "group" || name.starts_with("group/") {
            sheet.is_group = true;
        }
        if is_scrollbar {
            sheet.rules.push(Rule { target, when, rank: 5, apply: Box::new(|c| c.hide_scrollbar = true) });
            continue;
        }
        match target {
            Target::Before => sheet.has_before = true,
            Target::After => sheet.has_after = true,
            Target::Own => {}
        }
        // `.input-box.row` and `.input-box.col` have no gap.
        let is_input_box = matches!(name, "row" | "col") && classes.split_whitespace().any(|class| class == "input-box");
        if is_input_box {
            add_classes(sheet, "gap-0", target, when, true);
        }
        if let Some(classes) = component(name) {
            let classes = if is_input_box { classes.replace("gap-[5px] ", "") } else { classes.to_owned() };
            let classes = classes.as_str();
            add_classes(sheet, classes, target, when, true);
        } else if let Some((rank, apply)) = utility(name) {
            let rank = match when {
                When::Always => rank + if is_component { 0 } else { 4 },
                When::FocusWithin => 10,
                When::Hover | When::GroupHover => 11,
                When::Active | When::GroupActive => 12,
            };
            // Component variants (`.button:hover`) lose against utilities of the same state only.
            sheet.rules.push(Rule { target, when, rank: rank * 2 + u8::from(!is_component) + if is_important { 40 } else { 0 }, apply });
        } else if !is_ignored(name) {
            report(class);
        }
    }
}

fn report(class: &str) {
    if UNKNOWN.with_borrow_mut(|seen| seen.insert(class.to_owned())) {
        eprintln!("unknown class: {class}");
    }
}

/// The value in `name-[value]`, with `_` for spaces.
fn bracket<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)?.strip_prefix('[')?.strip_suffix(']')
}

fn len(value: &str) -> Option<Len> {
    if let Some(number) = value.strip_suffix("px") {
        return Some(Len { px: number.parse().ok()?, percent: 0.0 });
    }
    if let Some(number) = value.strip_suffix('%') {
        return Some(Len { px: 0.0, percent: number.parse::<f32>().ok()? / 100.0 });
    }
    match value {
        "center" => Some(Len { px: 0.0, percent: 0.5 }),
        "0" | "left" | "top" => Some(Len::default()),
        "right" | "bottom" => Some(Len { px: 0.0, percent: 1.0 }),
        _ => None,
    }
}

enum Size {
    Px(f32),
    Percent(f32),
    Auto,
    Fit,
    Max,
}

fn size(value: &str) -> Option<Size> {
    if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        let len = len(inner)?;
        return Some(if len.percent != 0.0 { Size::Percent(len.percent) } else { Size::Px(len.px) });
    }
    if let Some((a, b)) = value.split_once('/') {
        return Some(Size::Percent(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?));
    }
    Some(match value {
        "full" | "screen" => Size::Percent(1.0),
        "auto" | "none" => Size::Auto,
        "fit" => Size::Fit,
        "max" => Size::Max,
        "px" => Size::Px(1.0),
        _ => Size::Px(value.parse::<f32>().ok()? * 4.0),
    })
}

fn dimension(value: &str) -> Option<Dimension> {
    Some(match size(value)? {
        Size::Px(px) => Dimension::length(px),
        Size::Percent(p) => Dimension::percent(p),
        Size::Auto => Dimension::auto(),
        Size::Fit => Dimension::fit_content(),
        Size::Max => Dimension::max_content(),
    })
}

fn auto_len(value: &str) -> Option<LengthPercentageAuto> {
    Some(match size(value)? {
        Size::Px(px) => LengthPercentageAuto::length(px),
        Size::Percent(p) => LengthPercentageAuto::percent(p),
        _ => LengthPercentageAuto::auto(),
    })
}

fn padding(value: &str) -> Option<LengthPercentage> {
    Some(match size(value)? {
        Size::Px(px) => LengthPercentage::length(px),
        Size::Percent(p) => LengthPercentage::percent(p),
        _ => return None,
    })
}

/// A colour token (`text-color`) or an arbitrary value (`[#fff]`, `[var(--border)]`).
fn color(value: &str) -> Option<Color32> {
    if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        if let Some(name) = inner.strip_prefix("var(--").and_then(|v| v.strip_suffix(')')) {
            return theme::var(name);
        }
        return theme::hex(inner);
    }
    theme::var(value)
}

fn sides(name: &str) -> Option<(&'static [usize], u8, &str)> {
    let (axis, rest) = name.split_at_checked(1)?;
    let (sides, rank): (&'static [usize], u8) = match axis {
        "x" => (&[1, 3], 1),
        "y" => (&[0, 2], 1),
        "t" => (&[0], 2),
        "r" => (&[1], 2),
        "b" => (&[2], 2),
        "l" => (&[3], 2),
        "-" => return Some((&[0, 1, 2, 3], 0, rest)),
        _ => return None,
    };
    Some((sides, rank, rest.strip_prefix('-').or(rest.is_empty().then_some(""))?))
}

fn set_side<T: Copy>(rect: &mut taffy::Rect<T>, sides: &[usize], value: T) {
    for side in sides {
        match side {
            0 => rect.top = value,
            1 => rect.right = value,
            2 => rect.bottom = value,
            _ => rect.left = value,
        }
    }
}

fn boxed(rank: u8, apply: impl Fn(&mut Computed) + 'static) -> Option<(u8, Apply)> {
    Some((rank, Box::new(apply)))
}

fn utility(name: &str) -> Option<(u8, Apply)> {
    if let Some(result) = keyword(name) {
        return Some((0, Box::new(result)));
    }
    let (negative, name) = name.strip_prefix('-').map_or((false, name), |rest| (true, rest));
    let sign = if negative { -1.0 } else { 1.0 };
    let signed = move |value: &str| -> Option<LengthPercentageAuto> {
        Some(match size(value)? {
            Size::Px(px) => LengthPercentageAuto::length(px * sign),
            Size::Percent(p) => LengthPercentageAuto::percent(p * sign),
            _ => LengthPercentageAuto::auto(),
        })
    };

    // Sizes
    if let Some(value) = name.strip_prefix("w-") {
        let value = dimension(value)?;
        return boxed(0, move |c| c.layout.size.width = value);
    }
    if let Some(value) = name.strip_prefix("h-") {
        let value = dimension(value)?;
        return boxed(0, move |c| c.layout.size.height = value);
    }
    if name == "min-w-max" || name == "min-w-fit" {
        return boxed(0, |c| c.layout.flex_shrink = 0.0);
    }
    if name == "min-h-fit" || name == "min-h-max" {
        return boxed(0, |c| c.layout.flex_shrink = 0.0);
    }
    if let Some(value) = name.strip_prefix("min-w-") {
        let value = auto_len(value)?;
        return boxed(0, move |c| c.layout.min_size.width = value);
    }
    if let Some(value) = name.strip_prefix("min-h-") {
        let value = auto_len(value)?;
        return boxed(0, move |c| c.layout.min_size.height = value);
    }
    if let Some(value) = name.strip_prefix("max-w-") {
        let value = auto_len(value)?;
        return boxed(0, move |c| c.layout.max_size.width = value);
    }
    if let Some(value) = name.strip_prefix("max-h-") {
        let value = auto_len(value)?;
        return boxed(0, move |c| c.layout.max_size.height = value);
    }

    // Spacing
    if let Some((sides, rank, value)) = name.strip_prefix('p').and_then(sides) {
        let value = padding(value)?;
        return boxed(rank, move |c| set_side(&mut c.layout.padding, sides, value));
    }
    if let Some((sides, rank, value)) = name.strip_prefix('m').and_then(sides) {
        let value = signed(value)?;
        return boxed(rank, move |c| set_side(&mut c.layout.margin, sides, value));
    }
    if let Some(value) = name.strip_prefix("gap-") {
        let value = padding(value)?;
        return boxed(0, move |c| c.layout.gap = taffy::Size { width: value, height: value });
    }
    for (prefix, sides, rank) in
        [("inset-", &[0usize, 1, 2, 3][..], 0), ("top-", &[0][..], 1), ("right-", &[1][..], 1), ("bottom-", &[2][..], 1), ("left-", &[3][..], 1)]
    {
        if let Some(value) = name.strip_prefix(prefix) {
            let value = signed(value)?;
            return boxed(rank, move |c| set_side(&mut c.layout.inset, sides, value));
        }
    }

    // Flex and grid
    if let Some(value) = name.strip_prefix("flex-") {
        let grow: f32 = value.trim_matches(['[', ']']).parse().ok()?;
        return boxed(0, move |c| {
            c.layout.flex_grow = grow;
            c.layout.flex_shrink = 1.0;
            c.layout.flex_basis = Dimension::percent(0.0);
        });
    }
    if let Some(value) = bracket(name, "grid-cols-") {
        let columns = grid_columns(value)?;
        return boxed(0, move |c| c.layout.grid_template_columns = columns.clone().into());
    }
    if let Some(value) = bracket(name, "auto-rows-") {
        let px = len(value)?.px;
        return boxed(0, move |c| c.layout.grid_auto_rows = vec![length(px)].into());
    }
    if let Some(value) = name.strip_prefix("col-span-") {
        let span: u16 = value.parse().ok()?;
        return boxed(0, move |c| c.layout.grid_column.end = taffy::GridPlacement::from_span(span));
    }
    if let Some(value) = bracket(name, "aspect-") {
        let (a, b) = value.split_once('/')?;
        let ratio = a.parse::<f32>().ok()? / b.parse::<f32>().ok()?;
        return boxed(0, move |c| c.layout.aspect_ratio = Some(ratio));
    }

    // Borders
    if let Some(value) = name.strip_prefix("rounded") {
        let (corners, value): (&'static [usize], &str) = match value.strip_prefix('-')? {
            v if v.starts_with("t-") => (&[0, 1], &v[2..]),
            v if v.starts_with("b-") => (&[2, 3], &v[2..]),
            v if v.starts_with("bl-") => (&[3], &v[3..]),
            v if v.starts_with("br-") => (&[2], &v[3..]),
            v if v.starts_with("tl-") => (&[0], &v[3..]),
            v if v.starts_with("tr-") => (&[1], &v[3..]),
            v if v.starts_with("r-") => (&[1, 2], &v[2..]),
            v => (&[0, 1, 2, 3], v),
        };
        let radius = match value {
            "full" => 9999.0,
            _ => len(value.strip_prefix('[')?.strip_suffix(']')?).map(|l| if l.percent > 0.0 { 9999.0 } else { l.px })?,
        };
        return boxed(u8::from(corners.len() < 4), move |c| corners.iter().for_each(|i| c.radius[*i] = radius));
    }
    if let Some(value) = name.strip_prefix("border") {
        return border(value);
    }

    // Text
    if let Some(value) = name.strip_prefix("[text-shadow:").and_then(|value| value.strip_suffix(']')) {
        let glow = color(&format!("[{}]", value.rsplit('_').next()?))?;
        return boxed(0, move |c| c.text.glow = Some(glow));
    }
    if let Some(value) = name.strip_prefix("text-") {
        if let Some(size) = bracket(value, "").and_then(len) {
            return boxed(0, move |c| c.text.size = size.px);
        }
        let color = color(value)?;
        return boxed(0, move |c| c.text.color = color);
    }
    if let Some(value) = name.strip_prefix("font-choice-") {
        let font: u8 = value.parse().ok()?;
        return boxed(0, move |c| c.text.font = Some(font));
    }
    if let Some(value) = bracket(name, "leading-") {
        let height = match len(value) {
            Some(len) => LineHeight::Px(len.px),
            None if value == "normal" => LineHeight::Normal,
            None => LineHeight::Factor(value.parse().ok()?),
        };
        return boxed(0, move |c| c.text.line_height = height);
    }
    if let Some(value) = name.strip_prefix("line-clamp-") {
        let lines: usize = value.parse().ok()?;
        return boxed(0, move |c| c.max_lines = Some(lines));
    }

    // Backgrounds
    if let Some(value) = bracket(name, "bg-") {
        if let Some(url) = value.strip_prefix("url(") {
            let url: Rc<str> = url.trim_end_matches(')').trim_matches(['\'', '"']).trim_start_matches('/').into();
            return boxed(0, move |c| c.image = Some(url.clone()));
        }
        if let Some(position) = value.strip_prefix("position:") {
            return position_of(position);
        }
    }
    if let Some(value) = bracket(name, "bg-position-") {
        return position_of(value);
    }
    if let Some(value) = bracket(name, "bg-size-") {
        if value == "100%_100%" {
            return boxed(0, |c| c.bg_size = BgSize::Stretch);
        }
        let (w, h) = value.split_once('_')?;
        let size = vec2(len(w)?.px, len(h)?.px);
        return boxed(0, move |c| c.bg_size = BgSize::Px(size));
    }
    if let Some(color) = name.strip_prefix("bg-").and_then(color) {
        return boxed(0, move |c| c.bg = color);
    }

    // Effects
    if let Some(value) = name.strip_prefix("opacity-") {
        let opacity = value.parse::<f32>().ok()? / 100.0;
        return boxed(0, move |c| c.opacity = opacity);
    }
    if let Some(value) = name.strip_prefix("z-") {
        let z: i32 = value.parse().ok()?;
        return boxed(0, move |c| c.z = if negative { -z } else { z });
    }
    if let Some(value) = name.strip_prefix("translate-") {
        let (axis, value) = (usize::from(value.starts_with('y')), &value[2..]);
        let len = match size(value)? {
            Size::Px(px) => Len { px: px * sign, percent: 0.0 },
            Size::Percent(percent) => Len { px: 0.0, percent: percent * sign },
            _ => return None,
        };
        return boxed(0, move |c| c.translate[axis] = len);
    }
    if let Some(value) = bracket(name, "transform-") {
        return transform(value);
    }
    if let Some(value) = name.strip_prefix("rotate-") {
        let angle = (value.parse::<f32>().ok()? * sign).to_radians();
        return boxed(0, move |c| c.rotate = angle);
    }
    if let Some(value) = name.strip_prefix("shadow-") {
        let outer = |x: f32, y: f32, blur, spread, color: u32| {
            let [r, g, b, a] = color.to_be_bytes();
            Shadow::Outer(vec2(x, y), blur, spread, Color32::from_rgba_unmultiplied(r, g, b, a))
        };
        let shadow = match value {
            "box-shadow" => outer(0.0, 0.0, 4.0, 0.5, 0x00000080),
            "soft" => outer(0.0, 0.0, 5.0, 0.0, 0x0000003f),
            "drop" => outer(0.0, 1.0, 1.0, 0.0, 0x00000080),
            "card" => outer(0.0, 0.0, 5.0, 1.0, 0x0000001a),
            "focus" => outer(0.0, 0.0, 0.0, 2.0, 0x6496fa4d),
            "white" => outer(0.0, 0.0, 3.0, 6.0, 0xffffffff),
            "marker" => outer(0.0, 0.0, 0.0, 1.0, 0x00000099),
            "input-inset" => Shadow::Inset,
            _ => return None,
        };
        return boxed(0, move |c| c.shadow = Some(shadow));
    }
    None
}

fn position_of(value: &str) -> Option<(u8, Apply)> {
    let (x, y) = value.split_once('_').unwrap_or((value, "center"));
    let position = [len(x)?, len(y)?];
    boxed(0, move |c| c.bg_pos = position)
}

fn transform(value: &str) -> Option<(u8, Apply)> {
    let (function, args) = value.strip_suffix(')')?.split_once('(')?;
    match function {
        "translate" => {
            let (x, y) = args.split_once(',').unwrap_or((args, "0"));
            let offset = [len(x.trim_matches('_'))?, len(y.trim_matches('_'))?];
            boxed(0, move |c| c.translate = offset)
        }
        "translateX" => {
            let x = len(args)?;
            boxed(0, move |c| c.translate[0] = x)
        }
        "translateY" => {
            let y = len(args)?;
            boxed(0, move |c| c.translate[1] = y)
        }
        "rotate" => {
            let angle = args.strip_suffix("deg")?.parse::<f32>().ok()?.to_radians();
            boxed(0, move |c| c.rotate = angle)
        }
        // Hover zooms are not reproduced.
        "scale" => boxed(0, |_| {}),
        _ => None,
    }
}

fn border(value: &str) -> Option<(u8, Apply)> {
    let all: &'static [usize] = &[0, 1, 2, 3];
    let (sides, rank, value) = match value.as_bytes() {
        [] => (all, 0, ""),
        [b'-', b'x' | b'y' | b't' | b'r' | b'b' | b'l'] | [b'-', b'x' | b'y' | b't' | b'r' | b'b' | b'l', b'-', ..] => sides(&value[1..])?,
        _ => (all, 0, &value[1..]),
    };
    let width = match value {
        "" => Some(1.0),
        "none" => Some(0.0),
        "dashed" => return boxed(0, |c| c.dashed = true),
        v => v.parse::<f32>().ok().or_else(|| bracket(v, "").and_then(len).map(|l| l.px)),
    };
    if let Some(width) = width {
        return boxed(rank, move |c| set_side(&mut c.layout.border, sides, LengthPercentage::length(width)));
    }
    let color = color(value)?;
    boxed(rank, move |c| sides.iter().for_each(|i| c.border_color[*i] = color))
}

fn grid_columns(value: &str) -> Option<Vec<GridTemplateComponent<String>>> {
    if let Some(args) = value.strip_prefix("repeat(").and_then(|v| v.strip_suffix(')')) {
        let (count, track) = args.split_once(',')?;
        let track: TrackSizingFunction = match track {
            "1fr" | "minmax(0,1fr)" => minmax(length(0.0), fr(1.0)),
            _ => {
                let (min, _) = track.strip_prefix("minmax(")?.split_once(',')?;
                minmax(length(len(min)?.px), fr(1.0))
            }
        };
        let count = match count {
            "auto-fill" => RepetitionCount::AutoFill,
            "auto-fit" => RepetitionCount::AutoFit,
            n => RepetitionCount::Count(n.parse().ok()?),
        };
        return Some(vec![repeat(count, vec![track])]);
    }
    value
        .split('_')
        .map(|track| match track.strip_suffix("fr") {
            Some(n) => Some(GridTemplateComponent::Single(minmax(length(0.0), fr(n.parse::<f32>().ok()?)))),
            None => Some(GridTemplateComponent::Single(length(len(track)?.px))),
        })
        .collect()
}

fn keyword(name: &str) -> Option<fn(&mut Computed)> {
    fn scroll(c: &mut Computed, x: Option<Overflow>, y: Option<Overflow>) {
        if let Some(x) = x {
            c.layout.overflow.x = x;
        }
        if let Some(y) = y {
            c.layout.overflow.y = y;
        }
    }
    Some(match name {
        "flex" | "inline-flex" => |c| c.layout.display = Display::Flex,
        "block" | "inline-block" => |c| c.layout.display = Display::Block,
        "grid" => |c| c.layout.display = Display::Grid,
        "hidden" => |c| c.layout.display = Display::None,
        "invisible" => |c| c.invisible = true,
        "flex-row" => |c| c.layout.flex_direction = FlexDirection::Row,
        "flex-col" => |c| c.layout.flex_direction = FlexDirection::Column,
        "flex-wrap" => |c| c.layout.flex_wrap = FlexWrap::Wrap,
        "flex-nowrap" => |c| c.layout.flex_wrap = FlexWrap::NoWrap,
        "flex-none" => |c| {
            c.layout.flex_grow = 0.0;
            c.layout.flex_shrink = 0.0;
        },
        "grow" => |c| c.layout.flex_grow = 1.0,
        "shrink-0" => |c| c.layout.flex_shrink = 0.0,
        "shrink" => |c| c.layout.flex_shrink = 1.0,
        "items-center" => |c| c.layout.align_items = AlignItems::CENTER,
        "items-start" => |c| c.layout.align_items = AlignItems::START,
        "items-end" => |c| c.layout.align_items = AlignItems::END,
        "items-stretch" => |c| c.layout.align_items = AlignItems::STRETCH,
        "justify-center" => |c| c.layout.justify_content = AlignContent::CENTER,
        "justify-start" => |c| c.layout.justify_content = AlignContent::START,
        "justify-end" => |c| c.layout.justify_content = AlignContent::END,
        "justify-between" => |c| c.layout.justify_content = AlignContent::SPACE_BETWEEN,
        "justify-around" => |c| c.layout.justify_content = AlignContent::SPACE_AROUND,
        "justify-evenly" => |c| c.layout.justify_content = AlignContent::SPACE_EVENLY,
        "justify-items-center" => |c| c.layout.justify_items = AlignItems::CENTER,
        "place-items-center" => |c| {
            c.layout.align_items = AlignItems::CENTER;
            c.layout.justify_items = AlignItems::CENTER;
        },
        "self-center" => |c| c.layout.align_self = Some(AlignItems::CENTER),
        "self-start" => |c| c.layout.align_self = Some(AlignItems::START),
        "self-end" => |c| c.layout.align_self = Some(AlignItems::END),
        "self-stretch" => |c| c.layout.align_self = Some(AlignItems::STRETCH),
        "relative" => |c| c.layout.position = Position::Relative,
        "absolute" => |c| c.layout.position = Position::Absolute,
        "fixed" => |c| c.layout.position = Position::Fixed,
        "static" => |c| c.layout.position = Position::Static,
        "sticky" => |c| {
            c.layout.position = Position::Relative;
            c.sticky = true;
        },
        "overflow-hidden" | "overflow-clip" => |c| scroll(c, Some(Overflow::Hidden), Some(Overflow::Hidden)),
        "overflow-auto" => |c| scroll(c, Some(Overflow::Scroll), Some(Overflow::Scroll)),
        "overflow-x-hidden" => |c| scroll(c, Some(Overflow::Hidden), None),
        "overflow-y-hidden" => |c| scroll(c, None, Some(Overflow::Hidden)),
        "overflow-x-auto" | "overflow-x-scroll" => |c| {
            let y = (c.layout.overflow.y == Overflow::Visible).then_some(Overflow::Hidden);
            scroll(c, Some(Overflow::Scroll), y);
        },
        "overflow-y-auto" => |c| {
            let x = (c.layout.overflow.x == Overflow::Visible).then_some(Overflow::Hidden);
            scroll(c, x, Some(Overflow::Scroll));
        },
        "overflow-y-scroll" => |c| {
            let x = (c.layout.overflow.x == Overflow::Visible).then_some(Overflow::Hidden);
            scroll(c, x, Some(Overflow::Scroll));
            c.always_scrollbar = true;
        },
        "truncate" => |c| {
            scroll(c, Some(Overflow::Hidden), Some(Overflow::Hidden));
            c.text.nowrap = true;
            c.ellipsis = true;
        },
        "text-ellipsis" => |c| c.ellipsis = true,
        "whitespace-nowrap" => |c| c.text.nowrap = true,
        "whitespace-normal" => |c| c.text.nowrap = false,
        "break-all" => |c| c.text.break_all = true,
        "text-left" => |c| c.text.align = Align::Left,
        "text-center" => |c| c.text.align = Align::Center,
        "text-right" => |c| c.text.align = Align::Right,
        "font-bold" | "font-black" | "font-semibold" => |c| c.text.bold = true,
        // Arial and PingFang have no medium weight that Chrome would pick here.
        "font-medium" | "font-normal" => |c| c.text.bold = false,
        "font-[arial]" | "font-app" => |c| c.text.mono = false,
        "font-[monospace]" => |c| c.text.mono = true,
        "italic" => |c| c.text.italic = true,
        "underline" => |c| c.text.underline = true,
        "line-through" => |c| c.text.strike = true,
        "bg-none" => |c| {
            c.image = None;
            c.gradient = None;
        },
        "bg-no-repeat" => |c| c.bg_repeat = [false, false],
        "bg-repeat" => |c| c.bg_repeat = [true, true],
        "bg-repeat-x" => |c| c.bg_repeat = [true, false],
        "bg-cover" => |c| c.bg_size = BgSize::Cover,
        "bg-contain" => |c| c.bg_size = BgSize::Contain,
        "bg-auto" => |c| c.bg_size = BgSize::Auto,
        "bg-center" => |c| c.bg_pos = [Len { px: 0.0, percent: 0.5 }; 2],
        "bg-left" => |c| c.bg_pos = [Len::default(), Len { px: 0.0, percent: 0.5 }],
        "gradient-none" => |c| c.gradient = None,
        "gradient-button" => |c| c.gradient = Some(vec![theme::color("button-background"), theme::color("button-background-end")]),
        "gradient-button-hover" => |c| c.gradient = Some(vec![theme::color("button-background-end"), theme::color("button-background")]),
        // The bar over the profile form.
        "gradient-bar" => |c| c.gradient = Some(vec![theme::color("background"), theme::color("sidebar")]),
        "gradient-select" => |c| {
            c.gradient = Some(vec![theme::color("select-gradient-start"), theme::color("select-gradient-mid"), theme::color("select-gradient-end")]);
        },
        "gradient-select-active" => |c| {
            c.gradient = Some(vec![theme::color("select-gradient-end"), theme::color("select-gradient-mid"), theme::color("select-gradient-start")]);
        },
        "animate-spin" => |c| c.spin = true,
        "grayscale" => |c| c.gray = true,
        "pointer-events-none" => |c| c.ignore_pointer = true,
        "cursor-pointer" => |c| c.cursor = Some(CursorIcon::PointingHand),
        "cursor-default" => |c| c.cursor = Some(CursorIcon::Default),
        "cursor-text" => |c| c.cursor = Some(CursorIcon::Text),
        "cursor-not-allowed" => |c| c.cursor = Some(CursorIcon::NotAllowed),
        "cursor-crosshair" => |c| c.cursor = Some(CursorIcon::Crosshair),
        "cursor-ew-resize" | "cursor-col-resize" => |c| c.cursor = Some(CursorIcon::ResizeHorizontal),
        "cursor-ns-resize" => |c| c.cursor = Some(CursorIcon::ResizeVertical),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn computed(classes: &str, active: &[When]) -> Computed {
        let mut result = Computed::default();
        for rule in &sheet(classes).rules {
            if rule.target == Target::Own && (rule.when == When::Always || active.contains(&rule.when)) {
                (rule.apply)(&mut result);
            }
        }
        result
    }

    #[test]
    fn single_sides_win_over_shorthands() {
        let style = computed("pl-[3px] p-[10px] px-[5px]", &[]).layout.padding;
        assert_eq!(style.left, LengthPercentage::length(3.0));
        assert_eq!(style.right, LengthPercentage::length(5.0));
        assert_eq!(style.top, LengthPercentage::length(10.0));
    }

    #[test]
    fn utilities_win_over_component_classes() {
        assert_eq!(computed("justify-start popup-footer", &[]).layout.justify_content, AlignContent::START);
    }

    #[test]
    fn states_apply_only_while_active() {
        let classes = "bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0]";
        assert_eq!(computed(classes, &[]).bg_pos[0].px, 0.0);
        assert_eq!(computed(classes, &[When::Hover]).bg_pos[0].px, -20.0);
        assert_eq!(computed(classes, &[When::Active, When::Hover]).bg_pos[0].px, -40.0);
    }

    #[test]
    fn border_width_and_colour_per_side() {
        let style = computed("border border-border border-t-transparent border-b-2", &[]);
        assert_eq!(style.layout.border.bottom, LengthPercentage::length(2.0));
        assert_eq!(style.layout.border.top, LengthPercentage::length(1.0));
        assert_eq!(style.border_color[0], Color32::TRANSPARENT);
        assert_eq!(style.border_color[1], theme::color("border"));
    }

    #[test]
    fn url_with_slashes() {
        assert_eq!(computed("bg-[url('/channel/ID.svg')]", &[]).image.as_deref(), Some("channel/ID.svg"));
    }
}
