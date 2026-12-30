//! Turns the Tailwind class strings of the App into styles.
//!
//! Only the utilities that the App uses are supported. An unknown class is reported once on stderr,
//! so a typo or a missing utility shows up when the screen is opened.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::LazyLock,
};

use eframe::egui::{Color32, CursorIcon, Vec2, vec2};
use taffy::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridTemplateComponent, LengthPercentage, LengthPercentageAuto,
    Overflow, Position, RepetitionCount, TrackSizingFunction,
    MaxTrackSizingFunction, MinTrackSizingFunction,
    style_helpers::{TaffyGridLine as _, TaffyGridSpan as _, auto, fit_content, fr, length, max_content, min_content, minmax, repeat},
};

use super::{components::COMPONENTS, frame::Frame};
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
    /// The size of the text and so many pixels.
    More(f32),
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
    /// The user can select it and copy it.
    pub selectable: bool,
    /// `text-shadow: 0 0 4px <colour>`.
    pub glow: Option<Color32>,
    /// `text-shadow: 0 1px 0 <colour>`.
    pub shadow: Option<Color32>,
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
            selectable: false,
            break_all: false,
            glow: None,
            shadow: None,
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
    /// Length of the parts and of the gaps of a broken border.
    pub dashes: Option<[f32; 2]>,
    /// top-left, top-right, bottom-right, bottom-left
    pub radius: [f32; 4],
    pub shadow: Option<Shadow>,
    /// `border-image`
    pub frame: Option<Frame>,
    /// A line of one pixel on the inner edge of the box, over everything else.
    pub outline: Option<Color32>,
    pub opacity: f32,
    pub z: i32,
    pub sticky: bool,
    pub translate: [Len; 2],
    /// How many seconds a new `translate` takes, and whether that goes evenly.
    pub slides: Option<(f32, bool)>,
    pub rotate: f32,
    /// One turn a second.
    pub spin: bool,
    pub gray: bool,
    pub cursor: Option<CursorIcon>,
    pub invisible: bool,
    pub ignore_pointer: bool,
    pub hide_scrollbar: bool,
    /// Also while nothing scrolls.
    pub has_scrollbar_room: bool,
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
            dashes: None,
            radius: [0.0; 4],
            shadow: None,
            frame: None,
            outline: None,
            opacity: 1.0,
            z: 0,
            sticky: false,
            translate: [Len::default(); 2],
            slides: None,
            rotate: 0.0,
            spin: false,
            gray: false,
            cursor: None,
            invisible: false,
            ignore_pointer: false,
            hide_scrollbar: false,
            has_scrollbar_room: false,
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
    GroupFocus,
}

type Apply = Box<dyn Fn(&mut Computed)>;

/// Which of two rules for the same thing wins, like in CSS: important ones, utilities before the shared classes, the more exact selector,
/// the later one in the table, and at last single sides before axes and shorthands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Rank {
    is_important: bool,
    is_utility: bool,
    exactness: usize,
    place: usize,
    side: u8,
}

pub struct Rule {
    pub target: Target,
    pub when: When,
    rank: Rank,
    pub apply: Apply,
}

/// Which classes of the ancestors have rules for what is inside them, one bit for each.
pub type Scopes = u64;

#[derive(Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    /// What this element adds to the scopes of its children.
    pub scopes: Scopes,
    pub is_group: bool,
    pub has_before: bool,
    pub has_after: bool,
}

thread_local! {
    static SHEETS: RefCell<HashMap<Scopes, HashMap<String, Rc<Sheet>>>> = RefCell::default();
    static UNKNOWN: RefCell<HashSet<String>> = RefCell::default();
}

/// Forgets parsed classes, which contain resolved theme colours.
pub fn clear_cache() {
    SHEETS.with_borrow_mut(HashMap::clear);
}

pub fn sheet(classes: &str, scopes: Scopes) -> Rc<Sheet> {
    if let Some(sheet) = SHEETS.with_borrow(|sheets| sheets.get(&scopes)?.get(classes).cloned()) {
        return sheet;
    }
    let mut sheet = Sheet::default();
    let names: Vec<&str> = classes.split_whitespace().collect();
    let has_all = |wanted: &[&str]| wanted.iter().all(|name| names.contains(name));
    for (bit, scope) in RULES.scopes.iter().enumerate() {
        if has_all(scope) {
            sheet.scopes |= 1 << bit;
        }
    }
    // A control that is disabled itself looks like one inside something disabled.
    let around = scopes | sheet.scopes & RULES.disabled;
    for (place, component) in RULES.components.iter().enumerate() {
        if has_all(&component.names) && component.scope.is_none_or(|bit| around & 1 << bit != 0) {
            let exactness = component.names.len() + component.scope.map_or(0, |bit| RULES.scopes[bit].len());
            add_classes(&mut sheet, component.classes, Rank { exactness, place, ..Rank::default() });
        }
    }
    for name in names {
        if !RULES.names.contains(name) {
            add_classes(&mut sheet, name, Rank { is_utility: true, ..Rank::default() });
        }
    }
    sheet.rules.sort_by_key(|rule| rule.rank);
    let sheet = Rc::new(sheet);
    SHEETS.with_borrow_mut(|sheets| sheets.entry(scopes).or_default().insert(classes.to_owned(), sheet.clone()));
    sheet
}

/// [`COMPONENTS`] with its selectors taken apart.
struct Rules {
    components: Vec<Component>,
    /// The ancestors that selectors name. The place of each is its bit in [`Scopes`].
    scopes: Vec<Vec<&'static str>>,
    disabled: Scopes,
    /// All names in selectors. They are not utilities.
    names: HashSet<&'static str>,
}

struct Component {
    scope: Option<usize>,
    names: Vec<&'static str>,
    classes: &'static str,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let mut rules = Rules { components: Vec::new(), scopes: Vec::new(), disabled: 0, names: HashSet::new() };
    for (selector, classes) in COMPONENTS {
        let (ancestor, own) = selector.split_once(' ').map_or((None, *selector), |(ancestor, own)| (Some(ancestor), own));
        let split = |names: &'static str| names.split('.').collect::<Vec<_>>();
        let scope = ancestor.map(split).map(|names| {
            rules.names.extend(&names);
            rules.scopes.iter().position(|other| *other == names).unwrap_or_else(|| {
                rules.scopes.push(names);
                rules.scopes.len() - 1
            })
        });
        rules.names.extend(split(own));
        rules.components.push(Component { scope, names: split(own), classes });
    }
    assert!(rules.scopes.len() <= Scopes::BITS as usize);
    rules.disabled = rules.scopes.iter().position(|names| names == &["disabled"]).map_or(0, |bit| 1 << bit);
    rules
});

/// Classes that need no translation: animations, resets, and names the App only uses as markers.
fn is_ignored(name: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "transition", "animate-", "content-[", "appearance-", "outline-", "will-change", "backdrop-", "snap-", "touch-", "aria-",
        "select-", "align-", "no-underline", "scroll-smooth", "box-border", "resize-none", "whitespace-pre-wrap", "wrap-", "group",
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

fn add_classes(sheet: &mut Sheet, classes: &str, rank: Rank) {
    for class in classes.split_whitespace() {
        let mut parts = split_variants(class);
        let name = parts.pop().unwrap_or_default();
        // `!` at the end is `!important`.
        let (name, is_important) = name.strip_suffix('!').map_or((name, false), |name| (name, true));
        let (mut target, mut when, mut is_scrollbar, mut skip) = (Target::Own, When::Always, false, false);
        for variant in parts {
            match variant {
                "before" => target = Target::Before,
                "after" => target = Target::After,
                "hover" => when = When::Hover,
                "active" => when = When::Active,
                "focus" | "focus-within" => when = When::FocusWithin,
                "[&::-webkit-scrollbar]" => is_scrollbar = true,
                v if v.starts_with("group-focus-within") => when = When::GroupFocus,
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
            sheet.rules.push(Rule { target, when, rank, apply: Box::new(|c| c.hide_scrollbar = true) });
            continue;
        }
        match target {
            Target::Before => sheet.has_before = true,
            Target::After => sheet.has_after = true,
            Target::Own => {}
        }
        // Tailwind sorts utilities by their state. In the shared classes every state makes a selector more exact.
        let state = match when {
            When::Always => 0,
            When::GroupHover => 1,
            When::GroupFocus => 2,
            When::GroupActive => 3,
            When::FocusWithin => 4,
            When::Hover => 5,
            When::Active => 6,
        };
        let exactness = rank.exactness + if rank.is_utility { state } else { state.min(1) };
        if let Some((side, apply)) = utility(name) {
            sheet.rules.push(Rule { target, when, rank: Rank { is_important, exactness, side, ..rank }, apply });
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
    // The smallest size of a flex item is that of its content anyway.
    if name == "min-w-min" {
        return boxed(0, |c| c.layout.min_size.width = LengthPercentageAuto::auto());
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
    if let Some(value) = name.strip_prefix("gap-x-") {
        let value = padding(value)?;
        return boxed(1, move |c| c.layout.gap.width = value);
    }
    if let Some(value) = name.strip_prefix("gap-y-") {
        let value = padding(value)?;
        return boxed(1, move |c| c.layout.gap.height = value);
    }
    if let Some(value) = name.strip_prefix("gap-") {
        let value = padding(value)?;
        return boxed(0, move |c| c.layout.gap = taffy::Size { width: value, height: value });
    }
    for (prefix, sides, rank) in
        [("inset-x-", &[1usize, 3][..], 1), ("inset-y-", &[0, 2][..], 1), ("inset-", &[0, 1, 2, 3][..], 0), ("top-", &[0][..], 2), ("right-", &[1][..], 2), ("bottom-", &[2][..], 2), ("left-", &[3][..], 2)]
    {
        if let Some(value) = name.strip_prefix(prefix) {
            let value = signed(value)?;
            return boxed(rank, move |c| set_side(&mut c.layout.inset, sides, value));
        }
    }

    // Flex and grid
    if let Some(value) = bracket(name, "flex-").filter(|value| value.contains('_')) {
        let mut parts = value.split('_');
        let (grow, shrink) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let basis = dimension(&format!("[{}]", parts.next()?))?;
        return boxed(0, move |c| {
            c.layout.flex_grow = grow;
            c.layout.flex_shrink = shrink;
            c.layout.flex_basis = basis;
        });
    }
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
        return boxed(0, move |c| c.layout.grid_template_columns = columns.clone());
    }
    if let Some(count) = name.strip_prefix("grid-cols-").and_then(|value| value.parse::<usize>().ok()) {
        let columns = vec![GridTemplateComponent::Single(track("minmax(0,1fr)")?); count];
        return boxed(0, move |c| c.layout.grid_template_columns = columns.clone());
    }
    if let Some(value) = bracket(name, "auto-rows-") {
        let px = len(value)?.px;
        return boxed(0, move |c| c.layout.grid_auto_rows = vec![length(px)]);
    }
    if name == "col-span-full" {
        return boxed(0, |c| c.layout.grid_column = taffy::Line { start: taffy::GridPlacement::from_line_index(1), end: taffy::GridPlacement::from_line_index(-1) });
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
            v if v.starts_with("l-") => (&[0, 3], &v[2..]),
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
    if let Some(seconds) = name.strip_prefix("duration-").and_then(|value| value.parse::<f32>().ok()).map(|value| value / 1000.0) {
        return boxed(0, move |c| c.slides = Some((seconds, c.slides.is_some_and(|(_, is_linear)| is_linear))));
    }

    // Text
    if let Some(value) = name.strip_prefix("[text-shadow:").and_then(|value| value.strip_suffix(']')) {
        let glow = color(&format!("[{}]", value.rsplit('_').next()?))?;
        return boxed(0, move |c| c.text.glow = Some(glow));
    }
    if let Some(value) = bracket(name, "text-shadow-").and_then(|value| value.strip_prefix("0_1px_0_")) {
        let shadow = color(&format!("[{value}]"))?;
        return boxed(0, move |c| c.text.shadow = Some(shadow));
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
            None => match value.strip_prefix("calc(").and_then(|value| value.strip_suffix(')')) {
                Some(sum) if sum.starts_with("1em+") => LineHeight::More(len(&sum[4..])?.px),
                Some(share) => {
                    let (a, b) = share.split_once('/')?;
                    // Chrome cuts off the digits that do not fit.
                    LineHeight::Factor(a.parse::<f32>().ok()? / b.parse::<f32>().ok()? * (1.0 - 1e-6))
                }
                None => LineHeight::Factor(value.parse().ok()?),
            },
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
    for (axis, prefix) in ["bg-x-", "bg-y-"].into_iter().enumerate() {
        if let Some(value) = bracket(name, prefix) {
            let place = len(value)?;
            return boxed(1, move |c| c.bg_pos[axis] = place);
        }
    }
    if let Some(value) = bracket(name, "frame-") {
        let frame = Frame::parse(value)?;
        return boxed(0, move |c| c.frame = Some(frame.clone()));
    }
    if let Some(value) = bracket(name, "frame-source-") {
        let picture: Rc<str> = value.into();
        return boxed(1, move |c| {
            if let Some(frame) = &mut c.frame {
                frame.picture = picture.clone();
            }
        });
    }
    if let Some(color) = name.strip_prefix("outline-").and_then(color) {
        return boxed(0, move |c| c.outline = Some(color));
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
    if let Some(share) = name.strip_prefix("shrink-").and_then(|value| value.parse::<f32>().ok()) {
        return boxed(0, move |c| c.layout.flex_shrink = share);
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
        "dashed" => return boxed(0, |c| c.dashes = Some([3.0, 2.0])),
        "dotted" => return boxed(0, |c| c.dashes = Some([1.0, 1.0])),
        v => v.parse::<f32>().ok().or_else(|| bracket(v, "").and_then(len).map(|l| l.px)),
    };
    if let Some(width) = width {
        return boxed(rank, move |c| set_side(&mut c.layout.border, sides, LengthPercentage::length(width)));
    }
    let color = color(value)?;
    boxed(rank, move |c| sides.iter().for_each(|i| c.border_color[*i] = color))
}

/// The parts of a list with spaces, which are `_` here; those inside of brackets belong together.
fn split_tracks(value: &str) -> Vec<&str> {
    let mut depth = 0;
    let is_gap = |c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == '_' && depth == 0
    };
    value.split(is_gap).collect()
}

fn track(value: &str) -> Option<TrackSizingFunction> {
    let min = |value: &str| -> Option<MinTrackSizingFunction> {
        Some(match value {
            "auto" => auto(),
            "max-content" => max_content(),
            "min-content" => min_content(),
            _ => length(len(value)?.px),
        })
    };
    let max = |value: &str| -> Option<MaxTrackSizingFunction> {
        Some(match value {
            "auto" => auto(),
            "max-content" => max_content(),
            "min-content" => min_content(),
            _ => match value.strip_suffix("fr") {
                Some(share) => fr(share.parse::<f32>().ok()?),
                None => length(len(value)?.px),
            },
        })
    };
    if let Some((low, high)) = value.strip_prefix("minmax(").and_then(|args| args.strip_suffix(')')).and_then(|args| args.split_once(',')) {
        return Some(minmax(min(low)?, max(high)?));
    }
    if let Some(widest) = value.strip_prefix("fit-content(").and_then(|rest| rest.strip_suffix(')')) {
        return Some(fit_content(LengthPercentage::length(len(widest)?.px)));
    }
    // A share of the room may become smaller than its content here, unlike in CSS: the App has `minmax(0, 1fr)` nearly everywhere.
    Some(minmax(if value.ends_with("fr") { length(0.0) } else { min(value)? }, max(value)?))
}

fn grid_columns(value: &str) -> Option<Vec<GridTemplateComponent<String>>> {
    split_tracks(value)
        .into_iter()
        .map(|part| {
            let Some((count, tracks)) = part.strip_prefix("repeat(").and_then(|args| args.strip_suffix(')')).and_then(|args| args.split_once(',')) else {
                return Some(GridTemplateComponent::Single(track(part)?));
            };
            let count = match count {
                "auto-fill" => RepetitionCount::AutoFill,
                "auto-fit" => RepetitionCount::AutoFit,
                number => RepetitionCount::Count(number.parse().ok()?),
            };
            Some(repeat(count, split_tracks(tracks).into_iter().map(track).collect::<Option<_>>()?))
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
        "visible" => |c| c.invisible = false,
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
        "justify-center-safe" => |c| c.layout.justify_content = AlignContent::SAFE_CENTER,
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
            c.has_scrollbar_room = true;
        },
        "truncate" => |c| {
            scroll(c, Some(Overflow::Hidden), Some(Overflow::Hidden));
            c.text.nowrap = true;
            c.ellipsis = true;
        },
        "[scrollbar-gutter:stable]" => |c| c.has_scrollbar_room = true,
        "text-ellipsis" => |c| c.ellipsis = true,
        "select-text" => |c| c.text.selectable = true,
        "select-none" => |c| c.text.selectable = false,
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
        "aspect-video" => |c| c.layout.aspect_ratio = Some(16.0 / 9.0),
        "aspect-square" => |c| c.layout.aspect_ratio = Some(1.0),
        "content-center" => |c| c.layout.align_content = AlignContent::CENTER,
        "content-center-safe" => |c| c.layout.align_content = AlignContent::SAFE_CENTER,
        "content-start" => |c| c.layout.align_content = AlignContent::START,
        "frame-none" => |c| c.frame = None,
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
        "transition-transform" => |c| c.slides = Some(c.slides.unwrap_or((0.15, false))),
        "ease-linear" => |c| c.slides = Some((c.slides.map_or(0.15, |(seconds, _)| seconds), true)),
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
        inside(&[], classes, active)
    }

    /// The style of an element with ancestors of these classes, the outermost first.
    fn inside(ancestors: &[&str], classes: &str, active: &[When]) -> Computed {
        let scopes = ancestors.iter().fold(Scopes::default(), |scopes, classes| scopes | sheet(classes, scopes).scopes);
        let mut result = Computed::default();
        for rule in &sheet(classes, scopes).rules {
            if rule.target == Target::Own && (rule.when == When::Always || active.contains(&rule.when)) {
                (rule.apply)(&mut result);
            }
        }
        result
    }

    #[test]
    fn a_text_shadow_without_blur_is_not_a_glow() {
        let light = color("text-shadow-light");
        assert!(light.is_some());
        let style = computed("text-shadow-[0_1px_0_var(--text-shadow-light)]", &[]).text;
        assert_eq!((style.shadow, style.glow), (light, None));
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
    fn a_field_with_focus_changes_its_group() {
        let classes = "hidden group-focus-within/signature:flex";
        assert_eq!(computed(classes, &[]).layout.display, Display::None);
        assert_eq!(computed(classes, &[When::GroupFocus]).layout.display, Display::Flex);
    }

    #[test]
    fn dotted_and_dashed_lines_differ() {
        assert_eq!(computed("border border-dotted", &[]).dashes, Some([1.0, 1.0]));
        assert_eq!(computed("border border-dashed", &[]).dashes, Some([3.0, 2.0]));
        assert_eq!(computed("border", &[]).dashes, None);
    }

    #[test]
    fn room_for_a_scrollbar_can_be_kept_without_one() {
        let style = computed("overflow-y-auto [scrollbar-gutter:stable]", &[]);
        assert!(style.has_scrollbar_room);
        assert!(!computed("overflow-y-auto", &[]).has_scrollbar_room);
    }

    #[test]
    fn border_width_and_colour_per_side() {
        let style = computed("border border-border border-t-transparent border-b-2", &[]);
        assert_eq!(style.layout.border.bottom, LengthPercentage::length(2.0));
        assert_eq!(style.layout.border.top, LengthPercentage::length(1.0));
        assert_eq!(style.border_color[0], Color32::TRANSPARENT);
        assert_eq!(style.border_color[1], theme::color("border"));
    }

    fn picture(style: &Computed) -> &str {
        style.frame.as_ref().map_or("", |frame| &*frame.picture)
    }

    #[test]
    fn a_selected_tab_has_another_picture() {
        assert_eq!(picture(&computed("popup-tab", &[])), "ctrl/cells/tab-normal.png");
        assert_eq!(picture(&computed("popup-tab selected", &[])), "ctrl/cells/tab-selected.png");
        // The later rule wins among equals, like in the App.
        assert_eq!(picture(&computed("popup-tab", &[When::Hover])), "ctrl/cells/tab-hover.png");
        assert_eq!(picture(&computed("button button-primary", &[When::Hover])), "ctrl/cells/button-blue-hover.png");
        assert_eq!(picture(&computed("button button-primary", &[When::Hover, When::Active])), "ctrl/cells/button-blue-active.png");
    }

    #[test]
    fn what_is_around_an_element_changes_it() {
        let height = |ancestors: &[&str], classes: &str| inside(ancestors, classes, &[]).layout.size.height;
        assert_eq!(height(&[], "button"), Dimension::length(25.0));
        assert_eq!(height(&["popup-footer small", "flex"], "button"), Dimension::length(24.0));
        assert_eq!(height(&["popup-footer"], "button"), Dimension::length(25.0));
        assert_eq!(height(&["popup-footer small"], "button h-[30px]"), Dimension::length(30.0));
    }

    #[test]
    fn disabled_controls_have_their_own_look() {
        for style in [computed("button disabled", &[]), inside(&["disabled"], "button button-primary", &[When::Hover])] {
            assert_eq!(style.text.color, theme::color("text-button-disabled"));
            assert_eq!(picture(&style), "ctrl/cells/button-disabled.png");
        }
        let check = computed("check checked disabled", &[]);
        assert_eq!((check.bg_pos[0].px, check.bg_pos[1].px), (-54.0, -18.0));
    }

    #[test]
    fn a_picture_with_states_moves_along_one_axis() {
        let style = computed("check checked", &[When::Hover]);
        assert_eq!((style.bg_pos[0].px, style.bg_pos[1].px), (-18.0, -18.0));
    }

    #[test]
    fn a_state_of_the_element_changes_its_picture_in_front() {
        let mut style = Computed::default();
        for rule in &sheet("select-box", Scopes::default()).rules {
            if rule.target == Target::After && matches!(rule.when, When::Always | When::Hover) {
                (rule.apply)(&mut style);
            }
        }
        assert_eq!((style.bg_pos[0].px, style.layout.inset.top), (-26.0, LengthPercentageAuto::length(5.0)));
    }

    #[test]
    fn a_large_number_lets_one_part_shrink_before_the_others() {
        assert_eq!(computed("shrink-9999", &[]).layout.flex_shrink, 9999.0);
        assert_eq!(computed("justify-center-safe", &[]).layout.justify_content, AlignContent::SAFE_CENTER);
        let columns = computed("grid grid-cols-[fit-content(124px)_1fr]", &[]).layout.grid_template_columns;
        assert_eq!(columns.len(), 2);
        let [halves, written] = ["grid grid-cols-2", "grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)]"].map(|classes| computed(classes, &[]).layout.grid_template_columns);
        assert_eq!((halves.len(), &halves), (2, &written));
    }

    #[test]
    fn line_heights_follow_the_size_of_the_text() {
        assert_eq!(computed("leading-[calc(1em+3px)]", &[]).text.line_height, LineHeight::More(3.0));
        assert_eq!(computed("leading-[calc(4/3)]", &[]).text.line_height, LineHeight::Factor(4.0 / 3.0 * (1.0 - 1e-6)));
        assert_eq!(computed("leading-[1.5]", &[]).text.line_height, LineHeight::Factor(1.5));
    }

    /// Reads one class per line from the file in `CLASSES` and prints those that no screen could use yet.
    #[test]
    #[ignore = "a tool for comparing with a new version of the App"]
    fn list_unknown_classes() {
        for class in std::fs::read_to_string(std::env::var("CLASSES").unwrap()).unwrap().lines() {
            sheet(class, Scopes::default());
        }
    }

    #[test]
    fn url_with_slashes() {
        assert_eq!(computed("bg-[url('/channel/ID.png')]", &[]).image.as_deref(), Some("channel/ID.png"));
    }
}
