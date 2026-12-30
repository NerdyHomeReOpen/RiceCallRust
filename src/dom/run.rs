//! Lays out, draws and drives one window's element tree.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ops::Range,
    rc::Rc,
};

use eframe::egui::{
    self, Color32, Context, CornerRadius, Id, Key, KeyboardShortcut, Mesh, Modifiers, Painter, Pos2, Rect, Sense, SurrenderFocusOn,
    Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, ViewportCommand, epaint::RectShape, pos2, scroll_area::ScrollBarVisibility,
    text::{CCursor, CCursorRange}, vec2,
};
use taffy::{AvailableSpace, Display, NodeId, Overflow, Position, TaffyTree, compute_leaf_layout};

use super::{
    el::{Act, Anchor, Change, El, Event, Handlers, InputSpec, Kind, div},
    frame::Frame,
    place,
    select::{self, Selection, Spot},
    style::{BgSize, Computed, Len, Scopes, Shadow, Sheet, Target, TextStyle, When, sheet},
    text::{self, Limits},
};
use crate::{
    assets, clipboard,
    text::rich::{self, Look, Side},
    theme,
    video::{Place, Video},
};

const SCROLLBAR: f32 = 12.0;
/// How wide the edges in the pictures of the controls are.
const FRAME_EDGE: f32 = 5.0;
/// This close to the end of a list, what comes is shown at once (`MESSAGE_VIEWER_DEVIATION` of the App).
const NEAR_END: f32 = 100.0;
/// Elements above this level (menus, dialogs inside a window) are drawn after everything else.
const TOP_LEVEL: i32 = 1000;

/// The texts of all input fields, by key.
#[derive(Default)]
pub struct Inputs {
    texts: HashMap<String, String>,
    /// The selected characters of each field.
    selections: HashMap<String, Range<usize>>,
    /// A field that gets the focus and this selection in the next frame.
    caret: Option<(String, Range<usize>)>,
    /// The looks of the characters in fields that have them.
    looks: HashMap<String, Looks>,
    /// A picture that was pasted into a field with looks, and the key of the field.
    pub pasted: Option<(String, std::sync::Arc<egui::ColorImage>)>,
    /// The menu of a text field that was clicked with the right button.
    pub menu: Option<(TextMenu, Event)>,
    /// What a field does in the next frame.
    command: Option<(String, TextCommand)>,
}

/// What the menu of a text field can do.
#[derive(Clone, PartialEq, Debug)]
pub struct TextMenu {
    pub key: String,
    pub has_selection: bool,
    /// Nothing can be copied from a password.
    pub can_copy: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum TextCommand {
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}

#[derive(Default)]
struct Looks {
    chars: Vec<Look>,
    /// What the next typed character gets.
    typing: Look,
    /// Moving the caret does not change `typing`.
    is_fixed: bool,
}

impl Looks {
    /// Follows a change of the text; `caret` stands behind what was written.
    fn follow(&mut self, old: &str, new: &str, caret: usize) {
        let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let same = |a: &mut dyn Iterator<Item = (&char, &char)>| a.take_while(|(a, b)| a == b).count();
        let behind = same(&mut old.iter().rev().zip(new.iter().rev())).min(new.len().saturating_sub(caret));
        let before = same(&mut old.iter().zip(&new)).min(old.len() - behind).min(new.len() - behind);
        self.chars.resize(old.len(), self.typing);
        self.chars.splice(before..old.len() - behind, std::iter::repeat_n(self.typing, new.len() - behind - before));
    }
}

impl Inputs {
    /// Puts the caret behind the text of this field.
    pub fn focus(&mut self, key: &str) {
        let end = self.get(key).chars().count();
        self.caret = Some((key.to_owned(), end..end));
    }

    #[cfg(test)]
    pub fn wanted_focus(&self) -> Option<&str> {
        self.caret.as_ref().map(|(key, _)| key.as_str())
    }

    /// Does something with the selection of a field, as its menu says.
    pub fn edit(&mut self, key: &str, command: TextCommand) {
        let selection = if command == TextCommand::SelectAll { 0..self.get(key).chars().count() } else { self.selection(key) };
        self.caret = Some((key.to_owned(), selection));
        self.command = Some((key.to_owned(), command));
    }

    pub fn get(&self, key: &str) -> &str {
        self.texts.get(key).map_or("", String::as_str)
    }

    pub fn set(&mut self, key: impl Into<String>, text: impl Into<String>) {
        let (key, text) = (key.into(), text.into());
        if let Some(looks) = self.looks.get_mut(&key) {
            looks.chars = vec![looks.typing; text.chars().count()];
        }
        self.texts.insert(key, text);
    }

    /// Fills a field whose characters have looks. With `typing`, everything written there gets that look.
    pub fn set_rich(&mut self, key: impl Into<String>, chars: &[rich::Char], typing: Option<Look>) {
        let key = key.into();
        self.looks.insert(key.clone(), Looks { chars: chars.iter().map(|(_, look)| *look).collect(), typing: typing.unwrap_or_default(), is_fixed: typing.is_some() });
        self.texts.insert(key.clone(), chars.iter().map(|(c, _)| *c).collect());
        self.selections.remove(&key);
    }

    /// Whether the characters of this field have looks.
    pub fn is_rich(&self, key: &str) -> bool {
        self.looks.contains_key(key)
    }

    pub fn rich(&self, key: &str) -> Vec<rich::Char> {
        let looks = self.looks.get(key).map_or(&[][..], |looks| &looks.chars);
        self.get(key).chars().zip(looks.iter().copied().chain(std::iter::repeat(Look::default()))).collect()
    }

    /// Look of what is selected or will be written.
    pub fn look(&self, key: &str) -> Look {
        let selection = self.selection(key);
        let looks = self.looks.get(key);
        let selected = looks.filter(|_| !selection.is_empty()).and_then(|looks| looks.chars.get(selection.start).copied());
        selected.or(looks.map(|looks| looks.typing)).unwrap_or_default()
    }

    /// Changes the look of the selection and of what is written next.
    pub fn change_look(&mut self, key: &str, change: impl Fn(&mut Look)) {
        let selection = self.selection(key);
        if let Some(looks) = self.looks.get_mut(key) {
            change(&mut looks.typing);
            looks.chars.get_mut(selection.clone()).into_iter().flatten().for_each(change);
        }
        self.caret = Some((key.to_owned(), selection));
    }

    /// Moves the paragraphs of the selection to a side.
    pub fn set_side(&mut self, key: &str, side: Side) {
        let selection = self.selection(key);
        let chars: Vec<char> = self.get(key).chars().collect();
        let is_gap = |at: &usize| chars[*at] == '\n' && chars.get(at + 1).is_none_or(|c| *c == '\n');
        let start = (0..selection.start).rev().find(|at| is_gap(at) || *at > 0 && is_gap(&(at - 1))).map_or(0, |at| at + 1);
        let end = (selection.end..chars.len()).find(is_gap).unwrap_or(chars.len());
        if let Some(looks) = self.looks.get_mut(key) {
            looks.typing.side = Some(side);
            looks.chars.get_mut(start..end).into_iter().flatten().for_each(|look| look.side = Some(side));
        }
        self.caret = Some((key.to_owned(), selection));
    }

    /// Writes `text` where the caret is, over the selection.
    pub fn insert(&mut self, key: &str, text: &str) {
        let selection = self.selection(key);
        self.replace(key, selection.clone(), text);
        let end = selection.start + text.chars().count();
        self.caret = Some((key.to_owned(), end..end));
    }

    /// Puts a picture on a line of its own where the caret is.
    pub fn insert_picture(&mut self, key: &str, address: &str, alt: &str) {
        let is_at_start = self.get(key).chars().take(self.selection(key).start).last().is_none_or(|c| c == '\n');
        let picture = rich::picture(address, alt);
        self.insert(key, &if is_at_start { format!("{picture}\n") } else { format!("\n{picture}\n") });
    }

    fn selection(&self, key: &str) -> Range<usize> {
        let length = self.get(key).chars().count();
        let selection = self.selections.get(key).cloned().unwrap_or(length..length);
        selection.start.min(length)..selection.end.min(length)
    }

    fn replace(&mut self, key: &str, selection: Range<usize>, text: &str) {
        let old = self.get(key);
        let new = old.chars().take(selection.start).chain(text.chars()).chain(old.chars().skip(selection.end)).collect::<String>();
        let old_length = old.chars().count();
        if let Some(looks) = self.looks.get_mut(key) {
            looks.chars.resize(old_length, looks.typing);
            looks.chars.splice(selection, std::iter::repeat_n(looks.typing, text.chars().count()));
        }
        self.texts.insert(key.to_owned(), new);
        self.selections.remove(key);
    }
}

/// What a window remembers between frames.
#[derive(Default)]
pub struct Dom {
    hover: HashSet<Id>,
    active: HashSet<Id>,
    focus: HashSet<Id>,
    /// The elements under the pointer when the button went down, innermost first.
    pressed: Vec<Id>,
    dragging: Option<Id>,
    scroll: HashMap<Id, Vec2>,
    selection: Option<Selection>,
    /// The button is down since the selection began.
    is_selecting: bool,
    /// The selected text, and the name of the list in which the selection began.
    selected: Option<(String, Option<&'static str>)>,
    /// Which characters of which elements are selected in this frame.
    marks: HashMap<usize, Range<usize>>,
    /// Elements that slide, or did, see `transition-transform`.
    slides: HashMap<Id, Slide>,
    /// The element that has to come into the middle of its list, and lists that are on their way to an offset.
    wanted: Option<&'static str>,
    ways: HashMap<Id, f32>,
    bars: HashMap<Id, [bool; 2]>,
    /// The lists that stay at their end.
    ends: HashMap<&'static str, End>,
    /// The text fields with several lines, as of the last frame.
    areas: HashMap<Id, Area>,
    bar_drag: Option<(Id, usize, f32)>,
    open_select: Option<Id>,
    tip: Tip,
    /// Where the last frame had room for videos.
    pub places: Vec<Place>,
}

/// The way of an element to another place.
#[derive(Clone, Copy)]
struct Slide {
    from: Vec2,
    to: Vec2,
    since: f64,
    seconds: f64,
}

impl Slide {
    /// How much of the way is behind it, from 0 to 1.
    fn progress(&self, now: f64, is_linear: bool) -> f32 {
        let part = ((now - self.since) / self.seconds.max(0.001)).clamp(0.0, 1.0) as f32;
        if is_linear { part } else { part * part * (3.0 - 2.0 * part) }
    }
}

/// How far a text field is scrolled, and how far it can be.
#[derive(Clone, Copy, Default)]
struct Area {
    scroll: f32,
    scroll_max: f32,
    /// How high its text is.
    height: f32,
}

/// The time the pointer rests on an element before its tooltip appears.
const TIP_DELAY: f64 = 0.5;

/// Which element has a tooltip, and when it is shown.
#[derive(Default)]
struct Tip {
    anchor: Option<Id>,
    pointer: Pos2,
    due: Option<f64>,
    /// Where the pointer was when the tooltip appeared.
    shown: Option<Pos2>,
}

impl Tip {
    /// `anchor` is the element with a tooltip under the pointer; `is_dismissed` when something was pressed.
    fn follow(&mut self, now: f64, anchor: Option<Id>, pointer: Pos2, is_dismissed: bool) -> Option<Pos2> {
        let (has_moved, is_same) = (pointer != self.pointer, anchor == self.anchor);
        self.pointer = pointer;
        if !is_same || has_moved && self.shown.is_none() {
            (self.anchor, self.shown) = (anchor, None);
            self.due = anchor.map(|_| now + TIP_DELAY);
        }
        if is_dismissed {
            (self.shown, self.due) = (None, None);
        }
        if self.due.is_some_and(|due| now >= due) {
            (self.shown, self.due) = (Some(pointer), None);
        }
        self.shown
    }
}

struct Node {
    id: Id,
    parent: Option<usize>,
    /// The element that absolute positions refer to.
    container: Option<usize>,
    style: Computed,
    kind: Kind,
    on: Handlers,
    children: Vec<usize>,
    taffy: NodeId,
    rect: Rect,
    clip: Rect,
    /// The box without its border, where the scrollbars are.
    padding_box: Rect,
    /// Which directions can scroll, whether there is something to scroll or not.
    scrolls: [bool; 2],
    /// Clip rectangle of the children.
    inner_clip: Rect,
    scroll: Vec2,
    scroll_max: Vec2,
    opacity: f32,
    gray: bool,
    ignore_pointer: bool,
    pass_through: bool,
    title: Option<String>,
    window_drag: bool,
    end: Option<&'static str>,
    scroll_x: Option<f32>,
    mark: Option<&'static str>,
    /// For a text field with several lines, the height of its text in the last frame.
    text_height: f32,
    ellipsis: bool,
    max_lines: Option<usize>,
    anchor: Option<Anchor>,
    video: Option<Video>,
}

struct Tree {
    nodes: Vec<Node>,
    taffy: TaffyTree<usize>,
    roots: Vec<usize>,
}

#[derive(Clone, Copy, Default)]
struct State {
    hover: bool,
    active: bool,
    focus: bool,
}

/// A list that shows its end as long as the user does not scroll up.
#[derive(Default)]
struct End {
    /// How far the list could be scrolled in the last frame.
    scroll_max: f32,
    is_near: bool,
    is_wanted: bool,
}

impl End {
    /// Whether the list, which stands at `scroll`, has to go to its end.
    fn follow(&mut self, scroll: f32, scroll_max: f32) -> bool {
        let distance = self.scroll_max - scroll;
        let has_grown = scroll_max > self.scroll_max;
        self.scroll_max = scroll_max;
        std::mem::take(&mut self.is_wanted) || distance <= 1.0 || (has_grown && distance <= NEAR_END)
    }
}

impl Node {
    fn is_selectable(&self) -> bool {
        self.style.text.selectable && !self.style.invisible && self.rect.is_positive() && matches!(self.kind, Kind::Text(_) | Kind::Rich(_))
    }

    /// The text of this element alone.
    fn string(&self) -> String {
        match &self.kind {
            Kind::Text(text) => text.clone(),
            Kind::Rich(runs) => text::string(runs),
            _ => String::new(),
        }
    }
}

struct Inherited {
    text: TextStyle,
    opacity: f32,
    gray: bool,
    ignore_pointer: bool,
    invisible: bool,
    group: State,
    scopes: Scopes,
}

impl Dom {
    /// Whether the user sees the end of a list that has this name.
    pub fn is_near_end(&self, name: &str) -> bool {
        self.ends.get(name).is_none_or(|end| end.is_near)
    }

    /// The text that the user selected, if the selection began in the list with this name.
    pub fn selected_in(&self, name: &str) -> Option<&str> {
        self.selected.as_ref().filter(|(_, list)| *list == Some(name)).map(|(text, _)| text.as_str())
    }

    /// Follows the button and the keys that select text, and finds out what is selected now.
    fn select(&mut self, ctx: &Context, tree: &Tree, hit: &[usize]) {
        let (pos, pressed, down, clicks, has_copy, has_all) = ctx.input(|i| {
            let p = &i.pointer;
            let clicks = if p.button_triple_clicked(egui::PointerButton::Primary) { 3 } else if p.button_double_clicked(egui::PointerButton::Primary) { 2 } else { 0 };
            let has_all = i.modifiers.command && i.key_pressed(Key::A);
            (p.latest_pos().unwrap_or_default(), p.primary_pressed(), p.primary_down(), clicks, i.events.contains(&egui::Event::Copy), has_all)
        });
        let top = hit.first().map(|index| &tree.nodes[*index]);
        if pressed && self.bar_drag.is_none() {
            // Elsewhere a press leaves the selection as it is. A text field has its own.
            if top.is_some_and(|node| matches!(node.kind, Kind::Input(_))) {
                self.selection = None;
            } else if top.is_some_and(|node| node.style.text.selectable) {
                self.selection = spot(ctx, tree, pos).map(|spot| Selection { anchor: spot, focus: spot });
                self.is_selecting = self.selection.is_some();
            }
        }
        if self.is_selecting
            && let Some(selection) = &mut self.selection
        {
            if down {
                selection.focus = spot(ctx, tree, pos).unwrap_or(selection.focus);
            } else if clicks > 0
                && let Some(node) = tree.nodes.iter().find(|node| node.id == selection.anchor.element)
            {
                let text = node.string();
                let range = if clicks == 2 { select::word(&text, selection.anchor.at) } else { 0..text.chars().count() };
                (selection.anchor.at, selection.focus) = (range.start, Spot { at: range.end, ..selection.anchor });
            }
        }
        self.is_selecting &= down;
        let is_writing = ctx.memory(|memory| memory.focused().is_some());
        if has_all && !is_writing {
            let mut all = tree.nodes.iter().filter(|node| node.is_selectable());
            if let Some(first) = all.next() {
                let last = all.next_back().unwrap_or(first);
                self.selection = Some(Selection { anchor: Spot { element: first.id, at: 0 }, focus: Spot { element: last.id, at: last.string().chars().count() } });
            }
        }

        self.marks.clear();
        self.selected = None;
        let Some(Selection { anchor, focus }) = self.selection else { return };
        let find = |spot: Spot| tree.nodes.iter().position(|node| node.id == spot.element).map(|index| (index, spot.at));
        let (Some(from), Some(to)) = (find(anchor), find(focus)) else {
            self.selection = None;
            return;
        };
        let (first, last) = (from.min(to), from.max(to));
        let mut texts = Vec::new();
        for (index, node) in tree.nodes.iter().enumerate().take(last.0 + 1).skip(first.0).filter(|(_, node)| node.is_selectable()) {
            let text = node.string();
            let start = if index == first.0 { first.1 } else { 0 };
            let end = if index == last.0 { last.1 } else { text.chars().count() };
            texts.push(text.chars().take(end).skip(start).collect::<String>());
            self.marks.insert(index, start..end);
        }
        let text = texts.join("\n");
        if text.is_empty() {
            return;
        }
        if has_copy && !is_writing {
            ctx.copy_text(text.clone());
        }
        let list = std::iter::successors(Some(from.0), |index| tree.nodes[*index].parent).find_map(|index| tree.nodes[index].end);
        self.selected = Some((text, list));
    }

    /// Where an element is on its way to `to`. It is there at once when it is new.
    fn slide(&mut self, ctx: &Context, id: Id, to: Vec2, seconds: f64, is_linear: bool) -> Vec2 {
        let now = ctx.input(|i| i.time);
        let slide = self.slides.entry(id).or_insert(Slide { from: to, to, since: now, seconds });
        let progress = slide.progress(now, is_linear);
        let place = slide.from + (slide.to - slide.from) * progress;
        if slide.to != to {
            // Halfway back takes half the time.
            let part = if slide.from == to { f64::from(progress) } else { 1.0 };
            *slide = Slide { from: place, to, since: now, seconds: seconds * part };
        }
        if place != to {
            ctx.request_repaint();
        }
        place
    }

    /// Scrolls the element with this mark into the middle of its list, with an animation.
    pub fn reveal(&mut self, mark: &'static str) {
        self.wanted = Some(mark);
    }

    fn find_way(&mut self, tree: &Tree) {
        let Some(node) = self.wanted.and_then(|mark| tree.nodes.iter().find(|node| node.mark == Some(mark))) else { return };
        self.wanted = None;
        let list = std::iter::successors(node.parent, |parent| tree.nodes[*parent].parent).map(|index| &tree.nodes[index]).find(|node| node.scrolls[1]);
        if let Some(list) = list {
            let target = list.scroll.y + node.rect.center().y - list.padding_box.center().y;
            self.ways.insert(list.id, target.clamp(0.0, list.scroll_max.y.max(0.0)));
        }
    }

    pub fn go_to_end(&mut self, name: &'static str) {
        self.ends.entry(name).or_default().is_wanted = true;
    }

    /// Draws `roots` (later ones on top) and returns the handlers of what happened, in order.
    pub fn show(&mut self, ui: &mut Ui, roots: Vec<El>, inputs: &mut Inputs) -> Vec<(Act, Event)> {
        let ctx = ui.ctx().clone();
        text::set_scale(ctx.pixels_per_point());
        // egui would take a field its focus before it gets what was typed in the same frame, see below.
        ctx.options_mut(|options| options.input_options.surrender_focus_on = SurrenderFocusOn::Never);
        let screen = ui.max_rect();
        let mut tree = Tree { nodes: Vec::new(), taffy: TaffyTree::new(), roots: Vec::new() };
        tree.taffy.disable_rounding();

        for (index, root) in roots.into_iter().enumerate() {
            self.add_root(&mut tree, root, index);
        }
        self.layout(&ctx, &mut tree, 0, screen);

        let mut list = None;
        if let Some(options) = self.select_list(&mut tree, screen) {
            let first = tree.roots.len();
            self.add_root(&mut tree, options, first);
            self.layout(&ctx, &mut tree, first, screen);
            list = Some(tree.roots[first]);
        }

        if let Some(tip) = self.tip_view(&tree) {
            let first = tree.roots.len();
            self.add_root(&mut tree, tip, first);
            self.layout(&ctx, &mut tree, first, screen);
        }

        if self.wanted.is_some() {
            self.find_way(&tree);
            ctx.request_repaint();
        }
        let order = paint_order(&tree);
        let mut clicks = Vec::new();
        let hit = self.events(&ctx, &mut tree, &order, screen, list, inputs, &mut clicks);
        self.select(&ctx, &tree, &hit);
        // What was typed before a click comes first, even when both are in the same frame.
        let mut acts = Vec::new();

        let mut focus = HashSet::new();
        for &step in &order {
            match step {
                Step::Element(index) => self.paint(ui, &mut tree, index, inputs, &hit, &mut focus, &mut acts),
                Step::Scrollbars(index) => self.paint_scrollbars(ui.painter(), &tree.nodes[index], hit.contains(&index)),
            }
        }
        if focus != self.focus {
            self.focus = focus;
            ctx.request_repaint();
        }
        let pressed_field = hit.first().map(|&i| edit_id(tree.nodes[i].id));
        if ctx.input(|i| i.pointer.any_pressed())
            && let Some(field) = ctx.memory(|memory| memory.focused()).filter(|field| Some(*field) != pressed_field)
        {
            ctx.memory_mut(|memory| memory.surrender_focus(field));
            ctx.request_repaint();
        }
        self.follow_tip(&ctx, &tree, &hit);
        self.places = places(&tree, &order);

        if let Some(cursor) = hit.iter().find_map(|&i| tree.nodes[i].style.cursor)
            && !hit.first().is_some_and(|&i| matches!(tree.nodes[i].kind, Kind::Input(_)))
        {
            ctx.set_cursor_icon(cursor);
        } else if hit.first().is_some_and(|&i| tree.nodes[i].is_selectable()) && ctx.output(|output| output.cursor_icon == egui::CursorIcon::Default) {
            ctx.set_cursor_icon(egui::CursorIcon::Text);
        }
        acts.extend(clicks);
        acts
    }

    fn add_root(&mut self, tree: &mut Tree, el: El, index: usize) {
        let inherited =
            Inherited { text: TextStyle::default(), opacity: 1.0, gray: false, ignore_pointer: false, invisible: false, group: State::default(), scopes: Scopes::default() };
        // Everything but the first root floats over the window and lets clicks beside it through.
        let el = if index == 0 { el } else { div("relative w-full h-full").child(el) };
        let root = self.add(tree, el, None, Id::unique("root").with(index), &inherited);
        tree.nodes[root].pass_through = index > 0;
        tree.nodes[root].style.layout.position = Position::Relative;
        let style = taffy::Style {
            size: taffy::Size { width: taffy::Dimension::percent(1.0), height: taffy::Dimension::percent(1.0) },
            ..tree.nodes[root].style.layout.clone()
        };
        tree.taffy.set_style(tree.nodes[root].taffy, style).unwrap();
        tree.roots.push(root);
    }

    fn add(&mut self, tree: &mut Tree, el: El, parent: Option<usize>, id: Id, inherited: &Inherited) -> usize {
        let rules = sheet(&el.classes, inherited.scopes);
        let own = State { hover: self.hover.contains(&id), active: self.active.contains(&id), focus: self.focus.contains(&id) };
        let group = if rules.is_group { own } else { inherited.group };
        let apply = |style: &mut Computed, target: Target, rules: &Sheet| {
            for rule in rules.rules.iter().filter(|rule| rule.target == target) {
                let applies = match rule.when {
                    When::Always => true,
                    When::Hover => own.hover,
                    When::Active => own.active,
                    When::GroupHover => group.hover,
                    When::GroupActive => group.active,
                    When::GroupFocus => group.focus,
                    When::FocusWithin => own.focus,
                };
                if applies {
                    (rule.apply)(style);
                }
            }
        };

        let mut style = Computed { text: inherited.text.clone(), invisible: inherited.invisible, ..Default::default() };
        apply(&mut style, Target::Own, &rules);
        apply_inline(&mut style, &el);
        if matches!(el.kind, Kind::Image(_)) {
            // Otherwise a list around a picture that is shown smaller scrolls as far as the full picture reaches.
            style.layout.overflow = taffy::Point { x: Overflow::Clip, y: Overflow::Clip };
        }

        let scrolls = [style.layout.overflow.x, style.layout.overflow.y].map(|overflow| overflow == Overflow::Scroll);
        apply_scrollbars(&mut style, scrolls, self.bars.get(&id).copied().unwrap_or_default());

        let index = tree.nodes.len();
        let is_leaf = !matches!(el.kind, Kind::Box | Kind::Select { .. });
        let taffy = if is_leaf {
            tree.taffy.new_leaf_with_context(style.layout.clone(), index).unwrap()
        } else {
            tree.taffy.new_leaf(style.layout.clone()).unwrap()
        };

        let mut container = parent;
        if style.layout.position == Position::Fixed {
            while let Some(up) = container.and_then(|i| tree.nodes[i].parent) {
                container = Some(up);
            }
        } else {
            while let Some(i) = container
                && tree.nodes[i].style.layout.position == Position::Static
                && tree.nodes[i].parent.is_some()
            {
                container = tree.nodes[i].parent;
            }
        }

        let inherited = Inherited {
            text: style.text.clone(),
            opacity: inherited.opacity * style.opacity,
            gray: inherited.gray || style.gray,
            ignore_pointer: inherited.ignore_pointer || style.ignore_pointer,
            invisible: style.invisible,
            group,
            scopes: inherited.scopes | rules.scopes,
        };
        let is_hidden = style.layout.display == Display::None;
        let (ellipsis, max_lines) = (style.ellipsis, style.max_lines);
        let (mut before, mut after) = (None, None);
        for (exists, target, slot) in [(rules.has_before, Target::Before, &mut before), (rules.has_after, Target::After, &mut after)] {
            if exists && !is_hidden {
                let mut pseudo = Computed { text: inherited.text.clone(), invisible: inherited.invisible, ..Default::default() };
                apply(&mut pseudo, target, &rules);
                *slot = Some(pseudo);
            }
        }

        tree.nodes.push(Node {
            id,
            parent,
            container,
            style,
            kind: el.kind,
            on: el.on,
            children: Vec::new(),
            taffy,
            rect: Rect::NOTHING,
            clip: Rect::NOTHING,
            padding_box: Rect::NOTHING,
            scrolls,
            inner_clip: Rect::NOTHING,
            scroll: Vec2::ZERO,
            scroll_max: Vec2::ZERO,
            opacity: inherited.opacity,
            gray: inherited.gray,
            ignore_pointer: inherited.ignore_pointer,
            pass_through: false,
            title: el.title,
            window_drag: el.window_drag,
            end: el.end,
            scroll_x: el.scroll_x,
            mark: el.mark,
            text_height: self.areas.get(&id).map_or(0.0, |area| area.height),
            ellipsis: false,
            max_lines: None,
            anchor: el.anchor,
            video: el.video,
        });
        if is_hidden {
            return index;
        }

        let mut children = Vec::new();
        if let Some(style) = before {
            children.push(add_pseudo(tree, index, id.with("before"), style, &inherited));
        }
        for (number, child) in el.children.into_iter().enumerate() {
            let child_id = id.with(child.key.unwrap_or_else(|| Id::unique(number)));
            let is_text = matches!(child.kind, Kind::Text(_));
            let child = self.add(tree, child, Some(index), child_id, &inherited);
            if is_text {
                tree.nodes[child].ellipsis = ellipsis;
                tree.nodes[child].max_lines = max_lines;
            }
            children.push(child);
        }
        if let Some(style) = after {
            children.push(add_pseudo(tree, index, id.with("after"), style, &inherited));
        }
        let ids: Vec<_> = children.iter().map(|&i| tree.nodes[i].taffy).collect();
        tree.taffy.set_children(taffy, &ids).unwrap();
        tree.nodes[index].children = children;
        index
    }

    /// Computes the rectangles of all roots from `first` on.
    fn layout(&mut self, ctx: &Context, tree: &mut Tree, first: usize, screen: Rect) {
        let start = tree.roots[first];
        for attempt in 0..3 {
            for &root in &tree.roots[first..] {
                let space = taffy::Size { width: AvailableSpace::Definite(screen.width()), height: AvailableSpace::Definite(screen.height()) };
                let nodes = &tree.nodes;
                tree.taffy
                    .compute_layout_with_measure(nodes[root].taffy, space, |inputs, _, node, style| {
                        compute_leaf_layout(inputs, style, |_, _| 0.0, |known, available| match node {
                            Some(index) => measure(ctx, &nodes[*index], known, available),
                            None => taffy::Size::ZERO,
                        })
                    })
                    .unwrap();
            }
            // Scrollbars take space only where the content overflows, which is known after the first try.
            let mut changed = false;
            for node in &mut tree.nodes[start..] {
                if node.scrolls == [false; 2] {
                    continue;
                }
                let layout = tree.taffy.layout(node.taffy).unwrap();
                let bars = [node.scrolls[0] && layout.scroll_width() > 0.5, node.scrolls[1] && layout.scroll_height() > 0.5];
                if self.bars.get(&node.id).copied().unwrap_or_default() != bars {
                    self.bars.insert(node.id, bars);
                    apply_scrollbars(&mut node.style, node.scrolls, bars);
                    tree.taffy.set_style(node.taffy, node.style.layout.clone()).unwrap();
                    changed = true;
                }
            }
            if !changed || attempt == 2 {
                break;
            }
        }

        for index in start..tree.nodes.len() {
            let layout = *tree.taffy.layout(tree.nodes[index].taffy).unwrap();
            let position = tree.nodes[index].style.layout.position;
            let is_absolute = matches!(position, Position::Absolute | Position::Fixed);
            let base = if is_absolute { tree.nodes[index].container } else { tree.nodes[index].parent };
            let (origin, clip) = match base {
                Some(base) => {
                    let base = &tree.nodes[base];
                    (base.rect.min - base.scroll, base.inner_clip)
                }
                None => (screen.min, screen),
            };
            let size = vec2(layout.size.width, layout.size.height);
            let [x, y] = tree.nodes[index].style.translate;
            let mut shift = vec2(x.px + x.percent * size.x, y.px + y.percent * size.y);
            if let Some((seconds, is_linear)) = tree.nodes[index].style.slides {
                shift = self.slide(ctx, tree.nodes[index].id, shift, f64::from(seconds), is_linear);
            }
            let mut min = origin + vec2(layout.location.x, layout.location.y) + shift;
            if let Some(anchor) = tree.nodes[index].anchor {
                min = match anchor {
                    Anchor::At { pos, is_right, is_down } => place::menu(pos, is_right, is_down, size, screen),
                    Anchor::Submenu => {
                        let entry = tree.nodes[index].parent.map(|entry| &tree.nodes[entry]);
                        let menu = entry.and_then(|entry| entry.parent).map_or(screen, |menu| tree.nodes[menu].rect);
                        place::submenu(menu, entry.map_or(0.0, |entry| entry.rect.top()), size, screen)
                    }
                    Anchor::Pointer(pointer) => place::tooltip(pointer, size, screen),
                };
            }
            if tree.nodes[index].style.sticky {
                let mut up = tree.nodes[index].parent;
                while let Some(i) = up {
                    if tree.nodes[i].style.layout.overflow.y != Overflow::Visible {
                        min.y = min.y.max(tree.nodes[i].padding_box.top());
                        break;
                    }
                    up = tree.nodes[i].parent;
                }
            }

            let node = &mut tree.nodes[index];
            node.rect = Rect::from_min_size(min, size);
            node.clip = clip;
            node.inner_clip = clip;
            let overflow = node.style.layout.overflow;
            let is_area = matches!(node.kind, Kind::Input(InputSpec { multiline: true, .. }));
            if overflow.x == Overflow::Visible && overflow.y == Overflow::Visible && !is_area {
                continue;
            }
            let border = layout.border;
            let bars = layout.scrollbar_size;
            node.padding_box = Rect::from_min_max(min + vec2(border.left, border.top), min + size - vec2(border.right, border.bottom));
            node.inner_clip = clip.intersect(Rect::from_min_max(node.padding_box.min, node.padding_box.max - vec2(bars.width, bars.height)));
            if is_area {
                let area = self.areas.get(&node.id).copied().unwrap_or_default();
                (node.scroll.y, node.scroll_max.y) = (area.scroll, area.scroll_max);
                continue;
            }
            if node.scrolls == [false; 2] {
                continue;
            }
            node.scroll_max = vec2(
                if overflow.x == Overflow::Scroll { layout.scroll_width() } else { 0.0 },
                if overflow.y == Overflow::Scroll { layout.scroll_height() } else { 0.0 },
            );
            let offset = self.scroll.entry(node.id).or_default();
            if let Some(name) = node.end
                && self.ends.entry(name).or_default().follow(offset.y, node.scroll_max.y)
            {
                offset.y = node.scroll_max.y;
            }
            let approach = |offset: &mut f32, target: f32| {
                let distance = target - *offset;
                if distance.abs() > 0.5 {
                    let step = 1.0 - (-14.0 * ctx.input(|i| i.stable_dt.min(0.05))).exp();
                    *offset += distance * step;
                    ctx.request_repaint();
                    true
                } else {
                    *offset = target;
                    false
                }
            };
            if let Some(target) = node.scroll_x {
                approach(&mut offset.x, target);
            }
            if let Some(target) = self.ways.get(&node.id)
                && !approach(&mut offset.y, *target)
            {
                self.ways.remove(&node.id);
            }
            *offset = offset.max(Vec2::ZERO).min(node.scroll_max.max(Vec2::ZERO));
            node.scroll = *offset;
            if let Some(end) = node.end.and_then(|name| self.ends.get_mut(name)) {
                end.is_near = offset.y >= node.scroll_max.y - NEAR_END;
            }
        }
    }

    /// The option list of the open drop-down field, as a root of its own.
    fn select_list(&mut self, tree: &mut Tree, screen: Rect) -> Option<El> {
        let open = self.open_select?;
        let Some(node) = tree.nodes.iter_mut().find(|node| node.id == open) else {
            self.open_select = None;
            return None;
        };
        let rect = node.rect;
        let Kind::Select { options, selected, on_select } = &mut node.kind else { return None };
        let callback = Rc::new(RefCell::new(on_select.take()));
        let height = (options.len() as f32 * 20.0 + 2.0).min(302.0);
        let below = rect.bottom() - 1.0;
        let top = if below + height > screen.bottom() { (rect.top() - height + 1.0).max(screen.top()) } else { below };
        let list = div("absolute z-10000 flex flex-col overflow-y-auto text-text-color-secondary bg-background border border-list-border")
            .left(rect.left() - screen.left())
            .top(top - screen.top())
            .min_w(rect.width())
            .h(height)
            .children(options.drain(..).enumerate().map(|(index, option)| {
                let callback = callback.clone();
                div("flex shrink-0 items-center h-[20px] pl-[4px] pr-[14px] whitespace-nowrap hover:bg-list-hover")
                    .class_if(index == *selected, "bg-list-selected hover:bg-list-selected")
                    .text(option)
                    .click(move |app, _| {
                        if let Some(callback) = callback.borrow_mut().take() {
                            callback(app, index);
                        }
                    })
            }));
        Some(list)
    }

    /// Finds what is under the pointer and collects handlers. Returns the hit elements, innermost first.
    #[allow(clippy::too_many_arguments)]
    fn events(&mut self, ctx: &Context, tree: &mut Tree, order: &[Step], screen: Rect, list: Option<usize>, inputs: &mut Inputs, acts: &mut Vec<(Act, Event)>) -> Vec<usize> {
        let (pos, pressed, released, down, double, secondary, wheel) = ctx.input(|i| {
            let p = &i.pointer;
            (
                p.latest_pos(),
                p.primary_pressed(),
                p.primary_released(),
                p.primary_down(),
                p.button_double_clicked(egui::PointerButton::Primary),
                p.secondary_pressed(),
                i.smooth_scroll_delta(),
            )
        });
        let hovering = ctx.input(|i| i.pointer.has_pointer()) || down;
        let nodes = &mut tree.nodes;
        let mut hit = Vec::new();
        if let Some(pos) = pos.filter(|pos| hovering && screen.contains(*pos)) {
            let elements = order.iter().rev().filter_map(|step| match step {
                Step::Element(index) => Some(*index),
                Step::Scrollbars(_) => None,
            });
            let top = elements.into_iter().find(|&i| {
                let node = &nodes[i];
                !node.pass_through && !node.ignore_pointer && !node.style.invisible && node.rect.contains(pos) && node.clip.contains(pos)
            });
            let mut next = top;
            while let Some(index) = next {
                hit.push(index);
                next = nodes[index].parent;
            }
        }
        let pos = pos.unwrap_or_default();
        let event = |node: &Node| Event { ctx: ctx.clone(), pos, rect: node.rect, before: Rect::NOTHING, is_hover: false };
        let ids: Vec<Id> = hit.iter().map(|&i| nodes[i].id).collect();

        let turns = |event: &egui::Event| if let egui::Event::MouseWheel { delta, .. } = event { if delta.y > 0.0 { 1 } else if delta.y < 0.0 { -1 } else { 0 } } else { 0 };
        let steps: i32 = ctx.input(|i| i.events.iter().map(turns).sum());
        if steps != 0
            && let Some(&index) = hit.iter().find(|&&i| nodes[i].on.wheel.is_some())
            && let Some(act) = nodes[index].on.wheel.take()
        {
            acts.push((Box::new(move |app, _| act(app, steps)), event(&nodes[index])));
        }

        // Scrolling
        if wheel != Vec2::ZERO {
            for &index in &hit {
                let node = &nodes[index];
                if matches!(node.kind, Kind::Input(InputSpec { multiline: true, .. })) {
                    break;
                }
                let target = (node.scroll - wheel).max(Vec2::ZERO).min(node.scroll_max.max(Vec2::ZERO));
                if target != node.scroll {
                    self.ways.remove(&node.id);
                    self.scroll.insert(node.id, target);
                    ctx.request_repaint();
                    break;
                }
            }
        }
        if let Some((id, axis, grab)) = self.bar_drag {
            if let Some((node, (track, thumb))) = nodes.iter().find(|node| node.id == id).filter(|_| down).and_then(|node| Some((node, scrollbar(node, axis)?))) {
                let free = track.size()[axis] - thumb.size()[axis];
                let offset = ((pos[axis] - grab - track.min[axis]) / free.max(1.0)).clamp(0.0, 1.0) * node.scroll_max[axis];
                self.scroll.entry(id).or_default()[axis] = offset;
                ctx.request_repaint();
            } else {
                self.bar_drag = None;
            }
        }

        if pressed {
            let bar = hit.iter().find_map(|&i| {
                (0..2).find_map(|axis| {
                    let (_, thumb) = scrollbar(&nodes[i], axis)?;
                    thumb.contains(pos).then(|| (nodes[i].id, axis, pos[axis] - thumb.min[axis]))
                })
            });
            self.pressed = if bar.is_some() { Vec::new() } else { ids.clone() };
            self.bar_drag = bar;
            if bar.is_none() {
                self.dragging = hit.iter().find(|&&i| nodes[i].on.drag.is_some() || nodes[i].on.click.is_some()).and_then(|&i| {
                    let node = &nodes[i];
                    node.on.drag.is_some().then_some(node.id)
                });
                let handler = hit.iter().find(|&&i| {
                    let node = &nodes[i];
                    node.window_drag || node.on.click.is_some() || node.on.drag.is_some() || matches!(node.kind, Kind::Input(_))
                });
                // Text in a title bar can be selected instead.
                let is_text = hit.first().is_some_and(|&i| nodes[i].is_selectable());
                if handler.is_some_and(|&i| nodes[i].window_drag) && !is_text {
                    if double {
                        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }
                if let Some(&index) = hit.first()
                    && let Kind::Input(_) = nodes[index].kind
                {
                    let id = edit_id(nodes[index].id);
                    ctx.memory_mut(|memory| memory.request_focus(id));
                }
            }
        }
        // Escape closes what a press beside it closes.
        let is_open = self.open_select.is_some() || nodes.iter().any(|node| node.on.outside.is_some());
        let is_escape = is_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if is_escape {
            self.open_select = None;
            ctx.request_repaint();
        }
        if pressed || secondary || is_escape {
            for (index, node) in nodes.iter_mut().enumerate() {
                if node.on.outside.is_some() && (is_escape || !hit.contains(&index)) {
                    let event = event(node);
                    acts.push((node.on.outside.take().unwrap(), event));
                }
            }
            let in_list = list.is_some() && hit.last().copied() == list;
            if let Some(open) = self.open_select
                && !ids.contains(&open)
                && !in_list
            {
                self.open_select = None;
            }
        }
        if let Some(dragging) = self.dragging {
            if let Some(index) = nodes.iter().position(|node| node.id == dragging)
                && let Some(act) = nodes[index].on.drag.take()
            {
                let siblings = nodes[index].parent.map_or(&[][..], |parent| &nodes[parent].children);
                let before = siblings.iter().take_while(|sibling| **sibling != index).last().map_or(Rect::NOTHING, |before| nodes[*before].rect);
                acts.push((act, Event { before, ..event(&nodes[index]) }));
            }
            if !down {
                self.dragging = None;
            }
        }
        if released {
            if let Some(&index) = hit.iter().find(|&&i| nodes[i].on.drop.is_some()) {
                let event = event(&nodes[index]);
                acts.push((nodes[index].on.drop.take().unwrap(), event));
            }
            let clicked = hit.iter().copied().find(|&i| {
                let node = &nodes[i];
                self.pressed.contains(&node.id) && (node.on.click.is_some() || node.on.double_click.is_some() || matches!(node.kind, Kind::Select { .. }))
            });
            // Like in a browser, the second click is a click, too, and then a double click for whatever has a use for it.
            let double_clicked = hit.iter().copied().find(|&i| double && self.pressed.contains(&nodes[i].id) && nodes[i].on.double_click.is_some());
            if let Some(index) = clicked {
                let node = &mut nodes[index];
                let event = event(node);
                let is_select = matches!(node.kind, Kind::Select { .. });
                if let Some(act) = node.on.click.take() {
                    acts.push((act, event));
                }
                let was_open = self.open_select.take();
                if is_select && was_open != Some(nodes[index].id) {
                    self.open_select = Some(nodes[index].id);
                }
                ctx.request_repaint();
            }
            if let Some(index) = double_clicked {
                let event = event(&nodes[index]);
                acts.extend(nodes[index].on.double_click.take().map(|act| (act, event)));
            }
        }
        let has_menu = |node: &Node| node.on.menu.is_some() || matches!(&node.kind, Kind::Input(spec) if !spec.read_only);
        if secondary && let Some(&index) = hit.iter().find(|&&i| has_menu(&nodes[i])) {
            let event = event(&nodes[index]);
            if let Some(menu) = nodes[index].on.menu.take() {
                acts.push((menu, event));
            } else if let Kind::Input(spec) = &nodes[index].kind {
                let has_selection = self.focus.contains(&nodes[index].id) && !inputs.selection(&spec.key).is_empty();
                inputs.menu = Some((TextMenu { key: spec.key.clone(), has_selection, can_copy: has_selection && !spec.password }, event));
            }
        }
        for &index in &hit {
            if let Some(act) = nodes[index].on.hover.take() {
                let event = Event { is_hover: true, ..event(&nodes[index]) };
                acts.push((act, event));
            }
        }

        // Hover styles use the elements of this frame, so they show one frame later.
        let hover: HashSet<Id> = ids.iter().copied().collect();
        let active: HashSet<Id> =
            if down { self.pressed.iter().copied().filter(|id| hover.contains(id)).collect() } else { HashSet::new() };
        if !down {
            self.pressed.clear();
        }
        if hover != self.hover || active != self.active {
            self.hover = hover;
            self.active = active;
            ctx.request_repaint();
        }
        hit
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        ui: &mut Ui,
        tree: &mut Tree,
        index: usize,
        inputs: &mut Inputs,
        hit: &[usize],
        focus: &mut HashSet<Id>,
        acts: &mut Vec<(Act, Event)>,
    ) {
        let layout = *tree.taffy.layout(tree.nodes[index].taffy).unwrap();
        let node = &mut tree.nodes[index];
        if node.style.invisible || node.style.layout.display == Display::None {
            return;
        }
        let ctx = ui.ctx().clone();
        let margin = 8.0;
        if !node.clip.is_positive() || !node.clip.expand(margin).intersects(node.rect.expand(margin)) {
            return;
        }
        let scale = ctx.pixels_per_point();
        let rect = snap(node.rect, scale);
        let painter = ui.painter().with_clip_rect(node.clip);
        paint_box(&painter, node, rect, layout.border);

        let border = layout.border;
        let padding = layout.padding;
        let content = Rect::from_min_max(
            node.rect.min + vec2(border.left + padding.left, border.top + padding.top),
            node.rect.max - vec2(border.right + padding.right, border.bottom + padding.bottom),
        );

        // egui must not give clicks to a text field that a menu covers.
        if node.style.z >= TOP_LEVEL && !node.ignore_pointer {
            ui.interact(rect.intersect(node.clip), node.id.with("cover"), Sense::click_and_drag());
        }

        match &mut node.kind {
            Kind::Box | Kind::Select { .. } => {}
            Kind::Text(text) => {
                let limits = Limits { width: content.width(), ellipsis: node.ellipsis, max_lines: node.max_lines };
                let shaped = text::shape(&ctx, text, &node.style.text, &limits);
                let marks = self.marks.get(&index).map(|range| (shaped.lines(content, 0), range));
                marks.iter().for_each(|(lines, range)| lines.iter().for_each(|line| line.mark(&painter, range)));
                shaped.paint(&painter, content, &node.style.text, node.opacity);
                marks.iter().for_each(|(lines, range)| lines.iter().for_each(|line| line.repaint(&painter, range)));
            }
            Kind::Rich(runs) => {
                let flow = text::flow(&ctx, runs, &node.style.text, content.width());
                let pointer = hit.contains(&index).then(|| ctx.input(|i| (i.pointer.latest_pos().unwrap_or_default(), i.pointer.primary_clicked())));
                if let Some(act) = flow.paint(&painter, content, runs, &node.style.text, node.opacity, pointer, self.marks.get(&index)) {
                    let event = Event { ctx: ctx.clone(), pos: ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default(), rect: node.rect, before: Rect::NOTHING, is_hover: false };
                    acts.push((act, event));
                }
            }
            Kind::Image(name) => {
                if let Some(texture) = assets::photo(&ctx, name, node.gray) {
                    let shape = RectShape::filled(snap(content, scale), radius(node.style.radius, content), Color32::WHITE.gamma_multiply(node.opacity))
                        .with_texture(texture.id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
                    painter.add(shape);
                }
            }
            Kind::Icon(name) => {
                let place = snap(content, scale);
                if let Some(texture) = assets::icon(&ctx, name, (place.width() * scale).round() as u32) {
                    let mut mesh = Mesh::with_texture(texture.id());
                    mesh.add_rect_with_uv(place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), node.style.text.color.gamma_multiply(node.opacity));
                    if node.style.spin {
                        mesh.rotate(egui::emath::Rot2::from_angle((ctx.input(|i| i.time) % 1.0) as f32 * std::f32::consts::TAU), place.center());
                        ctx.request_repaint();
                    }
                    painter.add(mesh);
                }
            }
            Kind::Paint(paint) => {
                if let Some(paint) = paint.take() {
                    paint(&painter, rect);
                }
            }
            Kind::Input(spec) => {
                let spec = spec.clone();
                let result = edit(ui, node, &spec, content, self.scroll.remove(&node.id).map(|scroll| scroll.y), inputs);
                if spec.multiline {
                    let old = self.areas.insert(node.id, result.area);
                    if old.is_none_or(|old| old.height != result.area.height) {
                        // The field may take another height.
                        ctx.request_repaint();
                    }
                }
                if result.has_focus {
                    let mut up = Some(index);
                    while let Some(i) = up {
                        focus.insert(tree.nodes[i].id);
                        up = tree.nodes[i].parent;
                    }
                }
                let node = &mut tree.nodes[index];
                let event = Event { ctx: ctx.clone(), pos: node.rect.left_bottom(), rect: node.rect, before: Rect::NOTHING, is_hover: false };
                if result.has_focus && !self.focus.contains(&node.id) && let Some(act) = node.on.focus.take() {
                    acts.push((act, event.clone()));
                }
                if !result.has_focus && self.focus.contains(&node.id) && let Some(blur) = node.on.blur.take() {
                    acts.push((blur, event.clone()));
                }
                if result.changed && let Some(change) = node.on.change.take() {
                    let text = inputs.get(&spec.key).to_owned();
                    let act: Change = change;
                    acts.push((Box::new(move |app, _| act(app, &text)), event.clone()));
                }
                if result.step != 0 && let Some(step) = node.on.step.take() {
                    acts.push((Box::new(move |app, _| step(app, result.step)), event.clone()));
                }
                if result.entered && let Some(enter) = node.on.enter.take() {
                    acts.push((enter, event));
                }
            }
        }
    }

    fn paint_scrollbars(&self, painter: &Painter, node: &Node, is_hit: bool) {
        let painter = painter.with_clip_rect(node.clip);
        let pointer = painter.ctx().input(|i| i.pointer.hover_pos()).filter(|_| is_hit);
        for (axis, way) in ["horizontal", "vertical"].into_iter().enumerate() {
            let Some((track, thumb)) = scrollbar(node, axis) else { continue };
            let is_dragged = self.bar_drag.is_some_and(|(id, other, _)| id == node.id && other == axis);
            let is_over = |rect: Rect| pointer.is_some_and(|pointer| rect.contains(pointer));
            let paint = |part: &str, state: &str, rect: Rect| {
                // images: ctrl/cells/scrollbar-*.png
                let frame = Frame { picture: format!("ctrl/cells/scrollbar-{part}-{way}-{state}.png").into(), slice: [FRAME_EDGE; 4], width: [FRAME_EDGE; 4], outset: [0.0; 4], is_filled: true };
                paint_frame(&painter, &frame, rect, node.gray, node.opacity);
            };
            if is_dragged || is_over(track) {
                paint("track", "hover", track);
            }
            paint("thumb", if is_dragged { "active" } else if is_over(thumb) { "hover" } else { "normal" }, thumb);
        }
    }

    /// Finds out which tooltip is shown, for the next frame.
    fn follow_tip(&mut self, ctx: &Context, tree: &Tree, hit: &[usize]) {
        let (now, pointer, is_dismissed) = ctx.input(|i| {
            let is_used = |event: &egui::Event| matches!(event, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. } | egui::Event::MouseWheel { .. });
            (i.time, i.pointer.latest_pos().unwrap_or_default(), !i.focused || i.pointer.any_down() || i.events.iter().any(is_used))
        });
        let has_title = |node: &Node| node.title.as_ref().is_some_and(|title| !title.is_empty());
        // A disabled element does not take the pointer, so what is hit is what lies around it.
        let disabled = hit.first().and_then(|&top| {
            let is_under = |&index: &usize| {
                let node = &tree.nodes[index];
                node.ignore_pointer && has_title(node) && node.rect.contains(pointer) && node.clip.contains(pointer) && is_inside(tree, node, top)
            };
            (top + 1..tree.nodes.len()).rfind(is_under)
        });
        let anchor = disabled.or_else(|| hit.iter().copied().find(|&index| has_title(&tree.nodes[index])));
        let was_shown = self.tip.shown;
        let shown = self.tip.follow(now, anchor.map(|index| tree.nodes[index].id), pointer, is_dismissed);
        if shown != was_shown {
            ctx.request_repaint();
        }
        if let Some(due) = self.tip.due {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((due - now).max(0.0)));
        }
    }

    fn tip_view(&self, tree: &Tree) -> Option<El> {
        let pointer = self.tip.shown?;
        let title = tree.nodes.iter().find(|node| Some(node.id) == self.tip.anchor)?.title.clone()?;
        Some(div("fixed z-20000 pointer-events-none tooltip").text(title).anchor(Anchor::Pointer(pointer)))
    }
}

/// The place in a text that is next to the pointer.
fn spot(ctx: &Context, tree: &Tree, pointer: Pos2) -> Option<Spot> {
    let far = |node: &&Node| select::distance(node.rect, pointer);
    let node = tree.nodes.iter().filter(|node| node.is_selectable()).min_by(|a, b| far(a).partial_cmp(&far(b)).unwrap_or(std::cmp::Ordering::Equal))?;
    // The elements with a text of their own are leaves of the layout.
    let layout = tree.taffy.layout(node.taffy).ok()?;
    let content = Rect::from_min_max(
        node.rect.min + vec2(layout.border.left + layout.padding.left, layout.border.top + layout.padding.top),
        node.rect.max - vec2(layout.border.right + layout.padding.right, layout.border.bottom + layout.padding.bottom),
    );
    let lines = match &node.kind {
        Kind::Text(text) => {
            let limits = Limits { width: content.width(), ellipsis: node.ellipsis, max_lines: node.max_lines };
            text::shape(ctx, text, &node.style.text, &limits).lines(content, 0)
        }
        Kind::Rich(runs) => text::flow(ctx, runs, &node.style.text, content.width()).lines(ctx, content),
        _ => return None,
    };
    Some(Spot { element: node.id, at: select::place(&lines, pointer) })
}

fn edit_id(id: Id) -> Id {
    id.with("edit")
}

struct EditResult {
    area: Area,
    has_focus: bool,
    changed: bool,
    entered: bool,
    /// How much larger the number in the field shall be.
    step: i64,
}

/// The keys that change how the text looks, and emoji in what is pasted.
fn look_keys(ui: &Ui, key: &str, inputs: &mut Inputs) {
    let shift = Modifiers::COMMAND | Modifiers::SHIFT;
    let keys: [(Modifiers, Key, fn(&mut Look) -> &mut bool); 5] = [
        (Modifiers::COMMAND, Key::B, |look| &mut look.bold),
        (Modifiers::COMMAND, Key::I, |look| &mut look.italic),
        (Modifiers::COMMAND, Key::U, |look| &mut look.underline),
        (shift, Key::S, |look| &mut look.strike),
        (Modifiers::COMMAND, Key::E, |look| &mut look.code),
    ];
    for (modifiers, letter, part) in keys {
        if ui.input_mut(|i| i.consume_key(modifiers, letter)) {
            let is_on = !*part(&mut inputs.look(key));
            inputs.change_look(key, |look| *part(look) = is_on);
        }
    }
    ui.input_mut(|i| {
        for event in &mut i.events {
            if let egui::Event::Paste(text) = event {
                *text = rich::with_emoji(&text.replace("\r\n", "\n"));
            }
            if let egui::Event::PasteImage(picture) = event {
                inputs.pasted = Some((key.to_owned(), picture.clone()));
            }
        }
    });
}

/// `scroll` is where the scrollbar was moved to.
fn edit(ui: &mut Ui, node: &Node, spec: &InputSpec, content: Rect, scroll: Option<f32>, inputs: &mut Inputs) -> EditResult {
    let style = &node.style.text;
    let id = edit_id(node.id);
    if let Some((_, selection)) = inputs.caret.take_if(|(key, _)| *key == spec.key) {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(selection.start), CCursor::new(selection.end))));
        state.store(ui.ctx(), id);
        ui.ctx().memory_mut(|memory| memory.request_focus(id));
    }
    if let Some((_, command)) = inputs.command.take_if(|(key, _)| *key == spec.key) {
        let event = match command {
            TextCommand::Cut => Some(egui::Event::Cut),
            TextCommand::Copy => Some(egui::Event::Copy),
            TextCommand::Delete => Some(egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }),
            TextCommand::Paste => clipboard::read().or_else(|| {
                // egui knows some more places to look at, but eframe answers this only in the main window.
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                None
            }),
            TextCommand::SelectAll => None,
        };
        ui.input_mut(|i| i.events.extend(event));
        ui.ctx().request_repaint();
    }
    let has_focus = ui.ctx().memory(|memory| memory.has_focus(id));
    // A right click does not change what is selected, so that its menu can do something with it.
    let kept = inputs.selections.get(&spec.key).filter(|range| has_focus && !range.is_empty() && ui.input(|i| i.pointer.secondary_pressed())).cloned();
    if spec.rich && has_focus {
        look_keys(ui, &spec.key, inputs);
    }
    let old_text = if spec.rich { inputs.get(&spec.key).to_owned() } else { String::new() };
    let looks = if spec.rich { inputs.rich(&spec.key) } else { Vec::new() };
    let text = inputs.texts.entry(spec.key.clone()).or_default();
    let shown = text.clone();
    let mut shown = shown.as_str();
    let buffer: &mut dyn egui::TextBuffer = if spec.read_only { &mut shown } else { text };
    let has_enter = node.on.enter.is_some();
    let step = if has_focus && node.on.step.is_some() {
        let presses = |key: Key| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key)) as i64;
        presses(Key::ArrowUp) - presses(Key::ArrowDown)
    } else {
        0
    };

    // The caret and the text stand where the same words would stand outside a field.
    let sample = if buffer.as_str().is_empty() { "a" } else { buffer.as_str() };
    let line = text::shape(ui.ctx(), sample.lines().next().unwrap_or("a"), style, &Limits::NONE);
    let top = if spec.multiline { content.top() } else { content.center().y - line.size.y / 2.0 };
    let place = Rect::from_min_max(pos2(content.left(), top), pos2(content.right(), if spec.multiline { content.bottom() } else { top + line.size.y }));
    let is_empty = buffer.as_str().is_empty();
    let is_password = spec.password;
    let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, width: f32| {
        let masked: String;
        let text = if is_password {
            masked = "•".repeat(buffer.as_str().chars().count());
            &masked
        } else {
            buffer.as_str()
        };
        if spec.rich {
            // While the field handles a key, its text can be one step ahead of the looks.
            let mut chars = looks.iter().map(|(_, look)| *look);
            let last = looks.last().map(|(_, look)| *look).unwrap_or_default();
            let chars: Vec<rich::Char> = text.chars().map(|c| (c, chars.next().unwrap_or(last))).collect();
            return text::shape_rich(ui.ctx(), &chars, style, width);
        }
        text::shape_for_edit(ui.ctx(), text, style, width)
    };

    // The scrollbar of a long text takes room from the lines.
    let mut room = content.size();
    let mut height = if spec.multiline { layouter(ui, &*buffer, room.x).size().y + line.offset().max(0.0) } else { 0.0 };
    if height > room.y + 0.5 {
        room.x -= SCROLLBAR;
        height = layouter(ui, &*buffer, room.x).size().y + line.offset().max(0.0);
    }
    let builder = UiBuilder::new().max_rect(place).id_salt(node.id);
    let mut result = EditResult { area: Area::default(), has_focus: false, changed: false, entered: false, step };
    ui.scope_builder(builder, |ui| {
        ui.shrink_clip_rect(node.clip);
        ui.shrink_clip_rect(place.union(content).expand(1.0));
        let limit = spec.max_len.unwrap_or(usize::MAX);
        let edit = if spec.multiline { TextEdit::multiline(buffer) } else { TextEdit::singleline(buffer) };
        let edit = edit
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(0.0)
            .font(text::font_id(style))
            .text_color(style.color)
            .layouter(&mut layouter)
            .password(spec.password)
            .char_limit(limit)
            .desired_rows(1)
            .desired_width(room.x);
        let response = if spec.multiline {
            // With an Enter handler, a plain Enter submits and Shift+Enter breaks the line.
            let edit = if has_enter { edit.return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)) } else { edit };
            let mut area = egui::ScrollArea::vertical().id_salt(node.id).auto_shrink(false).min_scrolled_height(0.0).max_width(room.x).scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
            if let Some(scroll) = scroll {
                area = area.vertical_scroll_offset(scroll);
            }
            let output = area.show(ui, |ui| {
                ui.add_space(line.offset().max(0.0));
                ui.add(edit.min_size(room - vec2(0.0, line.offset().max(0.0))))
            });
            let scroll_max = (output.content_size.y - output.inner_rect.height()).max(0.0);
            result.area = Area { scroll: output.state.clamped_offset().y.min(scroll_max), scroll_max, height };
            output.inner
        } else {
            ui.put(place.translate(vec2(0.0, line.offset())), edit)
        };
        let is_composing = ui.ctx().memory(|memory| memory.has_focus(id)) && ui.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Ime(_))));
        if is_empty && !response.changed() && !is_composing {
            let style = TextStyle { color: spec.hint_color.map_or(theme::rgb(0x757575), theme::color), ..*style };
            let hint = text::shape(ui.ctx(), &spec.placeholder, &style, &Limits { width: if spec.multiline { content.width() } else { f32::INFINITY }, ..Limits::NONE });
            let top = if spec.multiline { content.top() } else { content.center().y - hint.size.y / 2.0 };
            hint.paint(ui.painter(), Rect::from_min_size(pos2(content.left(), top), hint.size), &style, node.opacity);
        }
        // The key event itself says whether Shift was held: it may be released in the same frame.
        // The Enter that ends a composition belongs to the input method.
        let is_enter = |event: &egui::Event| matches!(event, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift);
        let enter = !is_composing && ui.input(|i| i.events.iter().any(is_enter));
        result.has_focus = response.has_focus();
        result.changed = response.changed();
        result.entered = enter && if spec.multiline { response.has_focus() } else { response.lost_focus() };
    });
    if let Some(selection) = kept
        && let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id)
    {
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(selection.start), CCursor::new(selection.end))));
        state.store(ui.ctx(), id);
    }
    if result.has_focus
        && let Some(range) = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|state| state.cursor.char_range())
    {
        let range = range.as_sorted_char_range();
        let range = range.start.0..range.end.0;
        if spec.rich {
            let text = inputs.texts.get(&spec.key).map_or("", String::as_str);
            let looks = inputs.looks.entry(spec.key.clone()).or_default();
            if text != old_text {
                looks.follow(&old_text, text, range.end);
                ui.ctx().request_repaint();
            } else if !looks.is_fixed && inputs.selections.get(&spec.key).is_some_and(|old| *old != range) {
                looks.typing = looks.chars.get(range.end.saturating_sub(1)).copied().unwrap_or(looks.typing);
            }
            ui.ctx().output_mut(|output| {
                for command in &mut output.commands {
                    if let egui::OutputCommand::CopyText(text) = command {
                        *text = rich::plain(text);
                    }
                }
            });
        }
        inputs.selections.insert(spec.key.clone(), range);
    }
    result
}

fn add_pseudo(tree: &mut Tree, parent: usize, id: Id, style: Computed, inherited: &Inherited) -> usize {
    let index = tree.nodes.len();
    let taffy = tree.taffy.new_leaf(style.layout.clone()).unwrap();
    let mut container = Some(parent);
    while let Some(i) = container
        && tree.nodes[i].style.layout.position == Position::Static
        && tree.nodes[i].parent.is_some()
    {
        container = tree.nodes[i].parent;
    }
    tree.nodes.push(Node {
        id,
        parent: Some(parent),
        container,
        opacity: inherited.opacity * style.opacity,
        gray: inherited.gray || style.gray,
        ignore_pointer: inherited.ignore_pointer || style.ignore_pointer,
        style,
        kind: Kind::Box,
        on: Handlers::default(),
        children: Vec::new(),
        taffy,
        rect: Rect::NOTHING,
        clip: Rect::NOTHING,
        padding_box: Rect::NOTHING,
        scrolls: [false; 2],
        inner_clip: Rect::NOTHING,
        scroll: Vec2::ZERO,
        scroll_max: Vec2::ZERO,
        pass_through: false,
        title: None,
        window_drag: false,
        end: None,
        scroll_x: None,
        mark: None,
        text_height: 0.0,
        ellipsis: false,
        max_lines: None,
        anchor: None,
        video: None,
    });
    index
}

fn apply_inline(style: &mut Computed, el: &El) {
    use taffy::{Dimension, LengthPercentageAuto};
    let inline = &el.inline;
    if let Some(width) = inline.width {
        style.layout.size.width = Dimension::length(width);
    }
    if let Some(width) = inline.width_percent {
        style.layout.size.width = Dimension::percent(width);
    }
    if let Some(height) = inline.height {
        style.layout.size.height = Dimension::length(height);
    }
    if let Some(width) = inline.min_width {
        style.layout.min_size.width = LengthPercentageAuto::length(width);
    }
    if let Some(height) = inline.max_height {
        style.layout.max_size.height = LengthPercentageAuto::length(height);
    }
    let inset = &mut style.layout.inset;
    for (side, value) in [(&mut inset.left, inline.left), (&mut inset.top, inline.top), (&mut inset.right, inline.right), (&mut inset.bottom, inline.bottom)] {
        if let Some(value) = value {
            *side = LengthPercentageAuto::length(value);
        }
    }
    if let Some(bg) = inline.bg {
        style.bg = bg;
    }
    if let Some(color) = inline.color {
        style.text.color = color;
    }
    if let Some(pos) = inline.bg_pos {
        style.bg_pos = [Len { px: pos.x, percent: 0.0 }, Len { px: pos.y, percent: 0.0 }];
    }
    if let Some(colors) = inline.gradient {
        style.gradient = Some(colors.to_vec());
    }
    if let Some(opacity) = inline.opacity {
        style.opacity = opacity;
    }
    if let Some(image) = &el.image {
        style.image = Some(image.trim_start_matches('/').into());
    }
}

/// Reserves room for the scrollbars that are visible.
fn apply_scrollbars(style: &mut Computed, scrolls: [bool; 2], bars: [bool; 2]) {
    let overflow = |is_visible: bool| if is_visible { Overflow::Scroll } else { Overflow::Hidden };
    if scrolls[0] {
        style.layout.overflow.x = overflow(bars[0]);
    }
    if scrolls[1] {
        style.layout.overflow.y = overflow(bars[1] || style.has_scrollbar_room);
    }
    style.layout.scrollbar_width = if style.hide_scrollbar { 0.0 } else { SCROLLBAR };
}

fn measure(ctx: &Context, node: &Node, known: taffy::Size<Option<f32>>, available: taffy::Size<AvailableSpace>) -> taffy::Size<f32> {
    let width = known.width.or(match available.width {
        AvailableSpace::Definite(width) => Some(width),
        _ => None,
    });
    let is_min = known.width.is_none() && available.width == AvailableSpace::MinContent;
    let size = match &node.kind {
        Kind::Text(text) => {
            let width = if is_min { Some(text::min_content(ctx, text, &node.style.text)) } else { width };
            let limits = Limits { width: width.unwrap_or(f32::INFINITY), ellipsis: node.ellipsis, max_lines: node.max_lines };
            text::shape(ctx, text, &node.style.text, &limits).size
        }
        Kind::Rich(runs) => text::flow(ctx, runs, &node.style.text, if is_min { node.style.text.size } else { width.unwrap_or(f32::INFINITY) }).size,
        Kind::Image(name) => {
            let natural = assets::photo(ctx, name, false).map_or(Vec2::ZERO, |texture| texture.size);
            match (known.width, known.height) {
                (Some(w), None) => vec2(w, w * natural.y / natural.x.max(1.0)),
                (None, Some(h)) => vec2(h * natural.x / natural.y.max(1.0), h),
                _ => natural,
            }
        }
        Kind::Input(spec) => vec2(if is_min { 0.0 } else { 150.0 }, if spec.multiline { node.text_height } else { 15.0 }),
        _ => Vec2::ZERO,
    };
    taffy::Size { width: known.width.unwrap_or(size.x), height: known.height.unwrap_or(size.y) }
}

#[derive(Clone, Copy)]
enum Step {
    Element(usize),
    /// Scrollbars lie over the children of their element.
    Scrollbars(usize),
}

fn paint_order(tree: &Tree) -> Vec<Step> {
    fn visit(tree: &Tree, index: usize, order: &mut Vec<Step>, top: &mut Vec<usize>) {
        order.push(Step::Element(index));
        let level = |i: &usize| {
            let node = &tree.nodes[*i];
            match node.style.z {
                0 => i32::from(node.style.layout.position != Position::Static),
                z if z > 0 => z + 1,
                z => z,
            }
        };
        let mut children = tree.nodes[index].children.clone();
        children.sort_by_key(level);
        for child in children {
            if tree.nodes[child].style.z >= TOP_LEVEL {
                top.push(child);
            } else {
                visit(tree, child, order, top);
            }
        }
        if tree.nodes[index].scroll_max != Vec2::ZERO {
            order.push(Step::Scrollbars(index));
        }
    }
    let mut order = Vec::with_capacity(tree.nodes.len());
    for &root in &tree.roots {
        let mut top = Vec::new();
        visit(tree, root, &mut order, &mut top);
        while !top.is_empty() {
            top.sort_by_key(|&i| tree.nodes[i].style.z);
            for index in std::mem::take(&mut top) {
                visit(tree, index, &mut order, &mut top);
            }
        }
    }
    order
}

/// Where there is room for videos, and what covers it: a video is drawn by another program and lies over everything here.
fn places(tree: &Tree, order: &[Step]) -> Vec<Place> {
    let mut places = Vec::new();
    for (at, step) in order.iter().enumerate() {
        let Step::Element(index) = *step else { continue };
        let Node { id, rect, clip, video: Some(video), .. } = &tree.nodes[index] else { continue };
        let visible = rect.intersect(*clip);
        let mut covers: Vec<(Rect, f32)> = Vec::new();
        let later = order[at + 1..].iter().filter_map(|step| match *step {
            Step::Element(index) => Some(&tree.nodes[index]),
            Step::Scrollbars(_) => None,
        });
        let drawn = later.filter(|node| is_seen(node) && !is_inside(tree, node, index)).map(|node| (node.rect.intersect(node.clip), radius(node.style.radius, node.rect).nw.into()));
        for (cover, radius) in drawn {
            // The parts of a menu lie on the menu itself.
            if cover.intersect(visible).is_positive() && !covers.iter().any(|(other, _)| other.contains_rect(cover)) {
                covers.push((cover, radius));
            }
        }
        places.push(Place { id: *id, video: video.clone(), rect: *rect, visible, covers });
    }
    places
}

/// Whether something behind the box cannot be seen. A frame without its middle is only a line around the box.
fn is_seen(node: &Node) -> bool {
    let style = &node.style;
    let has_frame = style.frame.as_ref().is_some_and(|frame| frame.is_filled);
    !style.invisible && style.layout.display != Display::None && node.opacity > 0.0 && (!matches!(node.kind, Kind::Box) || style.bg.a() > 0 || style.gradient.is_some() || style.image.is_some() || has_frame)
}

fn is_inside(tree: &Tree, node: &Node, index: usize) -> bool {
    std::iter::successors(node.parent, |&parent| tree.nodes[parent].parent).any(|parent| parent == index)
}

/// Track and thumb of a scrollbar, if there is one; `axis` 0 is horizontal.
fn scrollbar(node: &Node, axis: usize) -> Option<(Rect, Rect)> {
    let has_bar = |axis: usize| node.scroll_max[axis] > 0.5 && !node.style.hide_scrollbar;
    if !has_bar(axis) {
        return None;
    }
    let mut track = node.padding_box;
    let other = 1 - axis;
    track.min[other] = track.max[other] - SCROLLBAR;
    if has_bar(other) {
        track.max[axis] -= SCROLLBAR;
    }
    let length = track.size()[axis];
    let size = (length * length / (length + node.scroll_max[axis]).max(1.0)).max(2.0 * FRAME_EDGE).min(length);
    let mut thumb = track;
    thumb.min[axis] = track.min[axis] + (length - size) * node.scroll[axis] / node.scroll_max[axis];
    thumb.max[axis] = thumb.min[axis] + size;
    Some((track, thumb))
}

fn snap(rect: Rect, scale: f32) -> Rect {
    let round = |pos: Pos2| pos2((pos.x * scale).round() / scale, (pos.y * scale).round() / scale);
    Rect::from_min_max(round(rect.min), round(rect.max))
}

fn radius(radius: [f32; 4], rect: Rect) -> CornerRadius {
    let max = rect.width().min(rect.height()) / 2.0;
    let [nw, ne, se, sw] = radius.map(|r| r.min(max).round().clamp(0.0, 255.0) as u8);
    CornerRadius { nw, ne, sw, se }
}

fn paint_box(painter: &Painter, node: &Node, rect: Rect, border: taffy::Rect<f32>) {
    let style = &node.style;
    let opacity = node.opacity;
    let corners = radius(style.radius, rect);
    let fade = |color: Color32| if opacity < 1.0 { color.gamma_multiply(opacity) } else { color };

    if let Some(Shadow::Outer(offset, blur, spread, color)) = style.shadow {
        let area = rect.translate(offset).expand(spread);
        painter.add(RectShape::filled(area, corners, fade(color)).with_blur_width(blur));
    }
    if style.bg.a() > 0 {
        painter.rect_filled(rect, corners, fade(style.bg));
    }
    if let Some(colors) = &style.gradient {
        paint_gradient(painter, rect, corners, &colors.iter().map(|c| fade(*c)).collect::<Vec<_>>());
    }
    if let Some(name) = &style.image
        && let Some(texture) = assets::texture(painter.ctx(), name, node.gray)
    {
        paint_image(painter, rect, style, texture, fade(Color32::WHITE));
    }
    if let Some(frame) = &style.frame {
        paint_frame(painter, frame, rect, node.gray, opacity);
    }
    if let Some(color) = style.outline {
        painter.rect_stroke(rect, corners, Stroke::new(1.0, fade(color)), StrokeKind::Inside);
    }

    let widths = [border.top, border.right, border.bottom, border.left];
    let colors = style.border_color;
    if widths.iter().all(|w| *w > 0.0 && *w == widths[0]) && colors.iter().all(|c| *c == colors[0]) && style.dashes.is_none() {
        if colors[0].a() > 0 {
            painter.rect_stroke(rect, corners, Stroke::new(widths[0], fade(colors[0])), StrokeKind::Inside);
        }
    } else {
        let sides = [
            Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + widths[0])),
            Rect::from_min_max(pos2(rect.right() - widths[1], rect.top()), rect.max),
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - widths[2]), rect.max),
            Rect::from_min_max(rect.min, pos2(rect.left() + widths[3], rect.bottom())),
        ];
        for (side, area) in sides.into_iter().enumerate() {
            if widths[side] <= 0.0 || colors[side].a() == 0 {
                continue;
            }
            if let Some([part, gap]) = style.dashes {
                let (from, to) = if side % 2 == 0 { (area.left_center(), area.right_center()) } else { (area.center_top(), area.center_bottom()) };
                painter.extend(Shape::dashed_line(&[from, to], Stroke::new(widths[side], fade(colors[side])), part, gap));
            } else {
                painter.rect_filled(area, 0.0, fade(colors[side]));
            }
        }
    }

    if style.shadow == Some(Shadow::Inset) {
        // 1px 1px 3px #0000001f inset
        let inner = rect.shrink(widths[0]);
        for (step, alpha) in [24u8, 14, 7, 3].into_iter().enumerate() {
            let color = fade(Color32::from_black_alpha(alpha));
            let at = step as f32;
            painter.rect_filled(Rect::from_min_size(inner.min + vec2(0.0, at), vec2(inner.width(), 1.0)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(inner.min + vec2(at, 0.0), vec2(1.0, inner.height())), 0.0, color);
        }
    }
}

fn paint_frame(painter: &Painter, frame: &Frame, rect: Rect, gray: bool, opacity: f32) {
    let Some(texture) = assets::texture(painter.ctx(), &frame.picture, gray) else { return };
    let mut mesh = Mesh::with_texture(texture.id);
    for (place, from) in frame.parts(rect, texture.size, painter.pixels_per_point()) {
        mesh.add_rect_with_uv(place, from, Color32::WHITE.gamma_multiply(opacity));
    }
    painter.add(mesh);
}

/// A vertical gradient; the corners are cut by drawing it as a rounded rectangle per stripe.
fn paint_gradient(painter: &Painter, rect: Rect, corners: CornerRadius, colors: &[Color32]) {
    if corners == CornerRadius::ZERO {
        let mut mesh = Mesh::default();
        let steps = colors.len() - 1;
        for (index, pair) in colors.windows(2).enumerate() {
            let y0 = rect.top() + rect.height() * index as f32 / steps as f32;
            let y1 = rect.top() + rect.height() * (index + 1) as f32 / steps as f32;
            let base = mesh.vertices.len() as u32;
            for (pos, color) in [(pos2(rect.left(), y0), pair[0]), (pos2(rect.right(), y0), pair[0]), (pos2(rect.left(), y1), pair[1]), (pos2(rect.right(), y1), pair[1])] {
                mesh.colored_vertex(pos, color);
            }
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 2, base + 3);
        }
        painter.add(mesh);
        return;
    }
    let steps = 8;
    for step in 0..steps {
        let at = step as f32 / (steps - 1) as f32;
        let stripe = Rect::from_min_max(
            pos2(rect.left(), rect.top() + rect.height() * step as f32 / steps as f32),
            pos2(rect.right(), rect.top() + rect.height() * (step + 1) as f32 / steps as f32),
        );
        let color = colors[0].lerp_to_gamma(*colors.last().unwrap(), at);
        painter.with_clip_rect(painter.clip_rect().intersect(stripe)).rect_filled(rect, corners, color);
    }
}

/// Draws the tiles of a background image that fall into `rect`.
fn paint_image(painter: &Painter, rect: Rect, style: &Computed, texture: assets::Texture, tint: Color32) {
    let natural = texture.size;
    let tile = match style.bg_size {
        BgSize::Auto => natural,
        BgSize::Px(size) => size,
        BgSize::Stretch => rect.size(),
        BgSize::Cover => natural * (rect.width() / natural.x).max(rect.height() / natural.y),
        BgSize::Contain => natural * (rect.width() / natural.x).min(rect.height() / natural.y),
    };
    if tile.x <= 0.0 || tile.y <= 0.0 || !rect.is_positive() {
        return;
    }
    let place = |len: Len, axis: usize| len.px + (rect.size()[axis] - tile[axis]) * len.percent;
    let first = vec2(place(style.bg_pos[0], 0), place(style.bg_pos[1], 1));
    let range = |axis: usize| -> (i32, i32) {
        if !style.bg_repeat[axis] {
            return (0, 1);
        }
        let from = (-first[axis] / tile[axis]).floor() as i32;
        let to = ((rect.size()[axis] - first[axis]) / tile[axis]).ceil() as i32;
        (from, to.max(from + 1))
    };
    let (columns, rows) = (range(0), range(1));
    let scale = painter.pixels_per_point();
    let mut mesh = Mesh::with_texture(texture.id);
    for row in rows.0..rows.1 {
        for column in columns.0..columns.1 {
            let min = rect.min + first + vec2(column as f32 * tile.x, row as f32 * tile.y);
            let full = snap(Rect::from_min_size(min, tile), scale);
            let part = full.intersect(rect);
            if !part.is_positive() {
                continue;
            }
            let uv = |pos: Pos2| pos2((pos.x - full.left()) / full.width(), (pos.y - full.top()) / full.height());
            mesh.add_rect_with_uv(part, Rect::from_min_max(uv(part.min), uv(part.max)), tint);
        }
    }
    if style.rotate != 0.0 {
        mesh.rotate(egui::emath::Rot2::from_angle(style.rotate), rect.center());
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::el::{Run, rich};

    const RED: Look = Look { bold: true, ..PLAIN };
    const PLAIN: Look = Look { size: None, color: None, font: None, bold: false, italic: false, underline: false, strike: false, code: false, side: None };

    fn shown(inputs: &Inputs) -> String {
        inputs.rich("a").into_iter().map(|(c, look)| if look.bold { c.to_ascii_uppercase() } else { c }).collect()
    }

    #[test]
    fn looks_follow_what_is_typed() {
        let mut looks = Looks { chars: vec![PLAIN; 3], typing: RED, is_fixed: false };
        looks.follow("aaa", "aaaa", 2);
        assert_eq!(looks.chars, [PLAIN, RED, PLAIN, PLAIN]);
        looks.follow("aaaa", "ab", 2);
        assert_eq!(looks.chars, [PLAIN, RED]);
        looks.follow("ab", "", 0);
        assert!(looks.chars.is_empty());
    }

    #[test]
    fn a_change_of_looks_covers_the_selection_and_what_comes_next() {
        let mut inputs = Inputs::default();
        inputs.set_rich("a", &"abcd".chars().map(|c| (c, PLAIN)).collect::<Vec<_>>(), None);
        inputs.selections.insert("a".into(), 1..3);
        inputs.change_look("a", |look| look.bold = true);
        assert_eq!(shown(&inputs), "aBCd");
        assert!(inputs.look("a").bold);
        inputs.insert("a", "x");
        assert_eq!(shown(&inputs), "aXd");
        inputs.set("a", "");
        assert_eq!(shown(&inputs), "");
    }

    #[test]
    fn a_side_holds_for_the_paragraph() {
        let mut inputs = Inputs::default();
        inputs.set_rich("a", &"ab\nc\n\nd".chars().map(|c| (c, PLAIN)).collect::<Vec<_>>(), None);
        inputs.selections.insert("a".into(), 3..3);
        inputs.set_side("a", Side::Right);
        assert_eq!(rich::to_html(&inputs.rich("a")), "<p style=\"text-align: right\">ab<br>c</p><p>d</p>");
    }

    /// Draws the same elements once for every moment, with the pointer at these places.
    fn play(root: impl Fn() -> El, moments: &[(f64, Pos2)]) -> Dom {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        for (time, pointer) in moments {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0));
            let input = egui::RawInput { time: Some(*time), screen_rect: Some(screen), events: vec![egui::Event::PointerMoved(*pointer)], ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                dom.show(ui, vec![root()], &mut Inputs::default());
            });
            output.textures_delta.clear();
        }
        dom
    }

    #[test]
    fn a_tooltip_comes_when_the_pointer_rests_and_stays_on_its_element() {
        let (here, there) = (Id::unique("here"), Id::unique("there"));
        let at = |x: f32| pos2(x, 5.0);
        let mut tip = Tip::default();
        assert_eq!(tip.follow(0.0, Some(here), at(1.0), false), None);
        // Moving starts the wait again.
        assert_eq!(tip.follow(0.4, Some(here), at(2.0), false), None);
        assert_eq!(tip.follow(0.8, Some(here), at(2.0), false), None);
        assert_eq!(tip.follow(0.9, Some(here), at(2.0), false), Some(at(2.0)));
        // It stays where it came while the pointer is on the same element.
        assert_eq!(tip.follow(1.0, Some(here), at(9.0), false), Some(at(2.0)));
        assert_eq!(tip.follow(1.1, Some(there), at(10.0), false), None);
        assert_eq!(tip.follow(1.7, Some(there), at(10.0), false), Some(at(10.0)));
        // A press or a key takes it away until the pointer moves again.
        assert_eq!(tip.follow(1.8, Some(there), at(10.0), true), None);
        assert_eq!(tip.follow(3.0, Some(there), at(10.0), false), None);
        assert_eq!(tip.follow(3.1, Some(there), at(11.0), false), None);
        assert_eq!(tip.follow(3.6, Some(there), at(11.0), false), Some(at(11.0)));
    }

    #[test]
    fn a_disabled_button_has_a_tooltip_too() {
        for classes in ["w-[80px] h-[20px]", "disabled w-[80px] h-[20px]"] {
            let root = move || div("w-[300px] h-[200px]").child(div("flex w-[200px]").child(div(classes).title("why not")));
            let inside = [(0.0, pos2(10.0, 10.0)), (0.1, pos2(10.0, 10.0)), (0.7, pos2(10.0, 10.0))];
            assert_eq!(play(root, &inside).tip.shown, Some(pos2(10.0, 10.0)), "{classes}");
            let beside = inside.map(|(time, pos)| (time, pos + vec2(100.0, 0.0)));
            assert_eq!(play(root, &beside).tip.shown, None, "{classes}");
        }
    }

    /// Track and thumb of the vertical and the horizontal scrollbar of a list with this content, the list being 100 by 80 at (0, 0).
    fn bars(content: &'static str, classes: &'static str) -> [Option<(Rect, Rect)>; 2] {
        let ctx = Context::default();
        let (mut dom, mut found) = (Dom::default(), [None; 2]);
        for _ in 0..2 {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let mut tree = Tree { nodes: Vec::new(), taffy: TaffyTree::new(), roots: Vec::new() };
                tree.taffy.disable_rounding();
                let list = div("w-[100px] h-[80px]").class(classes).child(div(content));
                dom.add_root(&mut tree, div("").child(list), 0);
                dom.layout(ui.ctx(), &mut tree, 0, Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0)));
                found = [1, 0].map(|axis| scrollbar(&tree.nodes[1], axis));
            });
            output.textures_delta.clear();
        }
        found
    }

    #[test]
    fn scrollbars_lie_inside_the_border_and_leave_the_corner_to_each_other() {
        let area = |x: f32, y: f32, width: f32, height: f32| Rect::from_min_size(pos2(x, y), vec2(width, height));
        assert_eq!(bars("w-[50px] h-[50px]", "overflow-auto"), [None, None]);
        let [vertical, horizontal] = bars("w-[50px] h-[160px]", "overflow-auto");
        assert_eq!((vertical, horizontal), (Some((area(88.0, 0.0, 12.0, 80.0), area(88.0, 0.0, 12.0, 40.0))), None));
        let [vertical, horizontal] = bars("w-[200px] h-[160px]", "overflow-auto border border-border");
        assert_eq!(vertical.unwrap().0, area(87.0, 1.0, 12.0, 66.0));
        assert_eq!(horizontal.unwrap().0, area(1.0, 67.0, 86.0, 12.0));
    }

    #[test]
    fn a_right_click_in_a_text_field_opens_its_menu_and_keeps_the_selection() {
        let (ctx, mut dom, mut inputs) = (Context::default(), Dom::default(), Inputs::default());
        inputs.set("a", "hello world");
        inputs.caret = Some(("a".to_owned(), 0..5));
        let mut copied = String::new();
        let mut frame = |inputs: &mut Inputs, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), events, ..Default::default() }, |ui| {
                dom.show(ui, vec![div("w-[300px]").child(crate::dom::input("a", "w-[200px] h-[20px]"))], inputs);
            });
            for command in &output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    copied = text.clone();
                }
            }
            output.textures_delta.clear();
        };
        let press = |pressed: bool| egui::Event::PointerButton { pos: pos2(100.0, 10.0), button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        frame(&mut inputs, vec![]);
        frame(&mut inputs, vec![egui::Event::PointerMoved(pos2(100.0, 10.0))]);
        frame(&mut inputs, vec![press(true)]);
        let (menu, _) = inputs.menu.take().expect("a menu");
        assert_eq!(menu, TextMenu { key: "a".to_owned(), has_selection: true, can_copy: true });
        frame(&mut inputs, vec![press(false)]);
        assert_eq!(inputs.selection("a"), 0..5);

        inputs.edit("a", TextCommand::Cut);
        frame(&mut inputs, vec![]);
        assert_eq!(inputs.get("a"), " world");
        inputs.edit("a", TextCommand::SelectAll);
        frame(&mut inputs, vec![]);
        inputs.edit("a", TextCommand::Delete);
        frame(&mut inputs, vec![]);
        assert_eq!(inputs.get("a"), "");
        frame(&mut inputs, vec![press(true)]);
        assert!(!inputs.menu.take().expect("a menu").0.has_selection);
        assert_eq!(copied, "hello");
    }

    #[test]
    fn escape_closes_an_open_list() {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), events, ..Default::default() };
            let list = || crate::dom::select("w-[100px] h-[20px]", vec!["one".to_owned(), "two".to_owned()], 0, |_, _| {});
            let output = &mut ctx.run_ui(input, |ui| drop(dom.show(ui, vec![div("w-[300px]").child(list())], &mut Inputs::default())));
            output.textures_delta.clear();
            dom.open_select.is_some()
        };
        let press = |pressed| egui::Event::PointerButton { pos: pos2(50.0, 10.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        assert!(frame(vec![egui::Event::PointerMoved(pos2(50.0, 10.0)), press(true), press(false)]));
        assert!(!frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]));
    }

    /// Not on other systems, where a person may have copied something.
    #[test]
    #[cfg(windows)]
    fn the_menu_of_a_text_field_pastes_what_was_copied() {
        let (ctx, mut dom, mut inputs) = (Context::default(), Dom::default(), Inputs::default());
        arboard::Clipboard::new().unwrap().set_text("two\r\nlines").unwrap();
        inputs.set("a", "> ");
        inputs.focus("a");
        let mut frame = |inputs: &mut Inputs| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), ..Default::default() }, |ui| {
                dom.show(ui, vec![div("w-[300px]").child(crate::dom::textarea("a", "w-[200px] h-[60px]"))], inputs);
            });
            output.textures_delta.clear();
        };
        frame(&mut inputs);
        inputs.edit("a", TextCommand::Paste);
        frame(&mut inputs);
        assert_eq!(inputs.get("a"), "> two\nlines");
    }

    #[test]
    fn what_is_in_a_hidden_box_is_hidden_unless_it_says_otherwise() {
        let ctx = Context::default();
        let mut hidden = Vec::new();
        let mut output = ctx.run_ui(Default::default(), |_| {
            let mut tree = Tree { nodes: Vec::new(), taffy: TaffyTree::new(), roots: Vec::new() };
            let el = div("invisible").child(div("")).child(div("visible").child(div("")));
            Dom::default().add_root(&mut tree, el, 0);
            hidden = tree.nodes.iter().map(|node| node.style.invisible).collect();
        });
        output.textures_delta.clear();
        assert_eq!(hidden, [true, true, false, false]);
    }

    #[test]
    fn a_list_follows_what_comes_unless_the_user_reads_something_older() {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        // Scrolls to `to` first, if given, and says where a list of so many lines stands afterwards.
        let show = |dom: &mut Dom, lines: usize, to: Option<f32>| {
            dom.scroll.values_mut().for_each(|scroll| scroll.y = to.unwrap_or(scroll.y));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), ..Default::default() }, |ui| {
                let list = div("flex flex-col w-[100px] h-[100px] overflow-y-scroll").keep_at_end("list").children((0..lines).map(|_| div("shrink-0 h-[20px]")));
                dom.show(ui, vec![div("").child(list)], &mut Inputs::default());
            });
            output.textures_delta.clear();
            dom.scroll.values().map(|scroll| scroll.y).fold(0.0, f32::max)
        };
        assert_eq!(show(&mut dom, 10, None), 100.0);
        assert_eq!(show(&mut dom, 11, None), 120.0);
        // A little above the end counts as the end, but only when something comes.
        assert_eq!((show(&mut dom, 11, Some(50.0)), dom.is_near_end("list")), (50.0, true));
        assert_eq!(show(&mut dom, 12, None), 140.0);
        assert_eq!((show(&mut dom, 20, Some(10.0)), dom.is_near_end("list")), (10.0, false));
        assert_eq!(show(&mut dom, 21, None), 10.0);
        dom.go_to_end("list");
        assert_eq!((show(&mut dom, 21, None), dom.is_near_end("list")), (320.0, true));
    }

    #[test]
    fn an_element_comes_into_the_middle_of_its_list() {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        let show = |dom: &mut Dom, marked: usize| {
            for _ in 0..60 {
                let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), ..Default::default() }, |ui| {
                    let row = |index: usize| if index == marked { div("shrink-0 h-[20px]").mark("me") } else { div("shrink-0 h-[20px]") };
                    let list = div("flex flex-col w-[100px] h-[100px] overflow-y-auto").child(div("flex shrink-0 flex-col").children((0..50).map(row)));
                    dom.show(ui, vec![div("").child(list)], &mut Inputs::default());
                });
                output.textures_delta.clear();
            }
            dom.scroll.values().map(|scroll| scroll.y).fold(0.0, f32::max)
        };
        assert_eq!(show(&mut dom, 20), 0.0);
        dom.reveal("me");
        // Its middle is at 410, and that of the list at 50.
        assert_eq!(show(&mut dom, 20), 360.0);
        dom.reveal("me");
        assert_eq!(show(&mut dom, 49), 900.0, "not beyond the end");
    }

    #[test]
    fn text_is_selected_with_the_mouse_and_copied() {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        let mut now = 0.0;
        let mut copied = None;
        // Lines of 20 pixels: a name, two lines of a message with a link in it, something that cannot be selected, and another message.
        let mut act = |events: Vec<egui::Event>, dom: &mut Dom| {
            for event in events {
                now += 0.05;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), time: Some(now), events: vec![event], ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    let runs = vec![Run::text("first ", ""), Run::link("link", "", |_, _| {}), Run::Break, Run::text("second", "")];
                    let list = div("flex flex-col select-text leading-[20px]").keep_at_end("list");
                    let list = list.child(div("").text("Name")).child(rich(runs, "")).child(div("select-none").text("no")).child(div("").text("last"));
                    dom.show(ui, vec![div("").child(list)], &mut Inputs::default());
                });
                output.textures_delta.clear();
                copied = output.platform_output.commands.iter().find_map(|command| if let egui::OutputCommand::CopyText(text) = command { Some(text.clone()) } else { None }).or(copied.take());
            }
            dom.selected_in("list").map(str::to_owned)
        };
        let to = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
        let button = |x: f32, y: f32, pressed: bool| egui::Event::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        assert_eq!(act(vec![to(0.0, 30.0), button(0.0, 30.0, true), to(250.0, 30.0)], &mut dom).as_deref(), Some("first link"));
        assert_eq!(act(vec![to(250.0, 50.0), button(250.0, 50.0, false), to(10.0, 150.0)], &mut dom).as_deref(), Some("first link\nsecond"), "over two lines, and no further than the button");
        act(vec![egui::Event::Copy], &mut dom);
        // Upwards, over several elements and past the one that cannot be selected.
        assert_eq!(act(vec![to(250.0, 90.0), button(250.0, 90.0, true), to(0.0, 10.0), button(0.0, 10.0, false)], &mut dom).as_deref(), Some("Name\nfirst link\nsecond\nlast"));
        // A press on what cannot be selected changes nothing, and one on a text ends the selection.
        assert!(act(vec![to(5.0, 70.0), button(5.0, 70.0, true), button(5.0, 70.0, false)], &mut dom).is_some());
        assert_eq!(act(vec![to(5.0, 10.0), button(5.0, 10.0, true), button(5.0, 10.0, false)], &mut dom), None);
        // Again and again at the same place: a word, and then everything.
        act(vec![to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0), to(5.0, 50.0)], &mut dom);
        let twice = vec![button(5.0, 50.0, true), button(5.0, 50.0, false), button(5.0, 50.0, true), button(5.0, 50.0, false)];
        assert_eq!(act(twice, &mut dom).as_deref(), Some("second"));
        assert_eq!(act(vec![button(5.0, 50.0, true), button(5.0, 50.0, false)], &mut dom).as_deref(), Some("first link\nsecond"));
        assert_eq!(copied.as_deref(), Some("first link\nsecond"));
    }

    #[test]
    fn a_bar_slides_to_its_new_place() {
        let (ctx, mut dom) = (Context::default(), Dom::default());
        let mut top = |now: f64, is_open: bool| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), time: Some(now), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let bar = div("h-[20px] bg-[#ff0000] transition-transform duration-500 ease-linear").class(if is_open { "translate-y-[0%]" } else { "translate-y-[-100%]" });
                dom.show(ui, vec![div("pt-[50px]").child(bar)], &mut Inputs::default());
            });
            output.textures_delta.clear();
            let mut tops = output.shapes.iter().filter_map(|shape| if let egui::Shape::Rect(rect) = &shape.shape { Some(rect.rect.top()) } else { None });
            tops.next_back().unwrap()
        };
        assert_eq!(top(0.0, false), 30.0, "at first it is where it belongs");
        assert_eq!([top(1.0, true), top(1.25, true), top(1.5, true), top(3.0, true)], [30.0, 40.0, 50.0, 50.0]);
        assert_eq!([top(4.0, false), top(4.25, false)], [50.0, 40.0]);
        assert_eq!([top(4.25, true), top(4.375, true), top(4.5, true)], [40.0, 45.0, 50.0], "it turns around where it is, and the way back is as long");
    }

    #[test]
    fn a_double_click_is_two_clicks_first() {
        let count = |has_button: bool| {
            let (ctx, mut dom) = (Context::default(), Dom::default());
            let mut acts = Vec::new();
            let press = |pressed| egui::Event::PointerButton { pos: pos2(10.0, 10.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            for event in [egui::Event::PointerMoved(pos2(10.0, 10.0)), press(true), press(false), press(true), press(false)] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), events: vec![event], ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    let row = div("w-[100px] h-[20px]").click(|_, _| {}).double_click(|_, _| {});
                    let row = if has_button { row.child(div("w-[50px] h-[20px]").click(|_, _| {})) } else { row };
                    acts.push(dom.show(ui, vec![div("").child(row)], &mut Inputs::default()).len());
                });
                output.textures_delta.clear();
            }
            acts
        };
        assert_eq!(count(false), [0, 0, 1, 0, 2]);
        assert_eq!(count(true), [0, 0, 1, 0, 2], "a button in the row does not keep the row from its double click");
    }

    #[test]
    fn a_line_between_two_columns_can_be_grabbed_a_little_beside_it() {
        let is_grabbed = |x: f32| {
            let (ctx, mut dom) = (Context::default(), Dom::default());
            let press = egui::Event::PointerButton { pos: pos2(x, 50.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
            for events in [vec![egui::Event::PointerMoved(pos2(x, 50.0))], vec![press]] {
                let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), events, ..Default::default() }, |ui| {
                    let row = div("flex w-[300px] h-[200px]").child(div("w-[100px] h-full")).child(div("resize-handle min-w-px").drag(|_, _| {})).child(div("flex-1 h-full"));
                    dom.show(ui, vec![row], &mut Inputs::default());
                });
                output.textures_delta.clear();
            }
            dom.dragging.is_some()
        };
        assert_eq!([98.0, 100.0, 104.0, 107.0].map(is_grabbed), [false, true, true, false]);
    }

    #[test]
    fn a_long_text_field_scrolls_by_its_own_bar() {
        let (ctx, mut dom, mut inputs) = (Context::default(), Dom::default(), Inputs::default());
        inputs.set("a", vec!["line"; 30].join("\n"));
        let mut frame = |events: Vec<egui::Event>| {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                dom.show(ui, vec![div("").child(crate::dom::textarea("a", "w-[100px] h-[40px] leading-[20px]"))], &mut inputs);
            });
            output.textures_delta.clear();
            dom.areas.values().next().map(|area| (area.scroll, area.scroll_max))
        };
        let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(Vec::new());
        let (scroll, most) = frame(Vec::new()).unwrap();
        assert_eq!(scroll, 0.0);
        // The 30 lines without the 40 pixels that are shown, and at most 2 pixels above the first line.
        assert!((560.0..=562.0).contains(&most), "{most}");
        frame(vec![egui::Event::PointerMoved(pos2(94.0, 3.0)), press(pos2(94.0, 3.0), true)]);
        frame(vec![egui::Event::PointerMoved(pos2(94.0, 39.0))]);
        frame(vec![press(pos2(94.0, 39.0), false)]);
        assert_eq!(frame(Vec::new()), Some((most, most)));
    }

    #[test]
    fn a_sticky_header_stays_below_the_border_of_its_list() {
        let ctx = Context::default();
        let mut dom = Dom::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut tree = Tree { nodes: Vec::new(), taffy: TaffyTree::new(), roots: Vec::new() };
            let column = div("flex shrink-0 flex-col").child(div("sticky top-0 shrink-0 h-[20px]")).child(div("shrink-0 h-[300px]"));
            let list = div("flex flex-col w-[100px] h-[80px] overflow-auto border border-border").child(column);
            dom.add_root(&mut tree, div("").child(list), 0);
            let list = tree.nodes[1].id;
            dom.scroll.insert(list, vec2(0.0, 50.0));
            dom.layout(ui.ctx(), &mut tree, 0, Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0)));
            let header = tree.nodes.iter().find(|node| node.style.sticky).unwrap();
            assert_eq!(header.rect.min, pos2(1.0, 1.0));
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_video_knows_what_cuts_it_off_and_what_covers_it() {
        let video = crate::video::Video::new(crate::video::Site::Kick, "someone").unwrap();
        let show = |has_menu: bool| {
            let list = div("w-[200px] h-[100px] overflow-y-auto")
                .child(div("w-[100px] h-[150px] shrink-0").video(video.clone()).child(div("w-[20px] h-[20px] bg-[#ffffff]")))
                .child(div("w-[200px] h-[50px] shrink-0 bg-[#ffffff]"));
            let mut roots = vec![div("w-[400px] h-[300px]").child(list)];
            // The entry lies on the menu, and the second box beside the video.
            let menu = div("absolute left-[80px] top-[40px] w-[100px] h-[30px] rounded-[5px] bg-[#ffffff]").child(div("w-[50px] h-[20px] bg-[#000000]"));
            roots.extend(has_menu.then(|| div("absolute").child(menu).child(div("absolute left-[100px] top-0 w-[10px] h-[10px] bg-[#000000]"))));
            // Only the line of this frame is drawn, not what it surrounds.
            roots.push(div("absolute inset-0 frame-[win_border.png,5_15]"));
            let (mut dom, mut roots) = (Dom::default(), Some(roots));
            let mut output = Context::default().run_ui(Default::default(), |ui| {
                if let Some(roots) = roots.take() {
                    dom.show(ui, roots, &mut Inputs::default());
                }
            });
            output.textures_delta.clear();
            let [place] = dom.places.try_into().unwrap();
            place
        };
        let place = show(false);
        assert_eq!((place.rect.size(), place.visible.size()), (vec2(100.0, 150.0), vec2(100.0, 100.0)));
        assert_eq!(place.covers, []);
        let covers = show(true).covers;
        assert_eq!(covers, [(Rect::from_min_size(place.rect.min + vec2(80.0, 40.0), vec2(100.0, 30.0)), 5.0)]);
    }
}
