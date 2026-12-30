//! What the three settings windows have in common: pages on the left, titles, rows with a switch, number fields and lists.

use std::ops::RangeInclusive;

use eframe::egui::{Shape, Stroke, vec2};

use crate::{
    app::{App, TableState, Window},
    dom::{El, Event, div, input},
    i18n::t,
    theme,
    views::{
        menu::{Item, Menu},
        widgets::{checkbox, radio},
    },
};

/// The names of the pages on the left and the open page; `window.get("tab")` says which one that is. A page that does not exist yet has no number.
pub fn pages(window: &Window, titles: Vec<(Option<i64>, String)>, page: El, footer: &'static str, buttons: Vec<El>) -> El {
    let selected = window.get("tab");
    let tabs = titles.into_iter().map(|(index, title)| match index {
        Some(index) => div("setting-tab").class_if(index == selected, "selected").text(title).click(move |app, _| app.win().set("tab", index)),
        None => div("setting-tab disabled").text(title),
    });
    div("popup-wrapper")
        .child(div("popup-body").child(div("setting-tabs").children(tabs)).child(page.key(("page", selected))))
        .child(div("popup-footer setting").class(footer).children(buttons))
}

/// A title with a line to the right edge.
pub fn title(key: &str) -> El {
    div("setting-title").child(div("").text(t(key)))
}

pub fn label(key: &str) -> El {
    div("setting-label").text(t(key))
}

fn row(control: El, text: String) -> El {
    div("setting-row").child(control).child(div("setting-text").text(text))
}

/// A checkbox with its text; `act` gets the new value.
pub fn check(is_on: bool, text: String, act: impl FnOnce(&mut App, bool) + 'static) -> El {
    row(checkbox(is_on, move |app, _| act(app, !is_on)), text)
}

pub fn choice(is_on: bool, text: String, act: impl FnOnce(&mut App) + 'static) -> El {
    row(radio(is_on, move |app, _| act(app)), text)
}

/// `<input type="number">`. `act` always gets a number in the range; the text itself is corrected when the user leaves the field.
/// In the App that happens while typing, and so nobody can type a 12 where 10 is the least.
pub fn number(window: &Window, name: &str, classes: &'static str, range: RangeInclusive<i64>, act: impl Fn(&mut App, i64) + 'static) -> El {
    let key = window.key(name);
    let (least, most) = range.into_inner();
    let within = move |text: &str| text.trim().parse().unwrap_or(0).clamp(least, most);
    let act = std::rc::Rc::new(act);
    let changed = act.clone();
    let (left, stepped) = (key.clone(), key.clone());
    input(key, "field")
        .class(classes)
        .change(move |app, text| changed(app, within(text)))
        .blur(move |app, _| {
            let value = within(app.inputs.get(&left));
            app.inputs.set(left, value.to_string());
        })
        .step(move |app, by| step(app, stepped, by, (least, most), &*act))
}

/// Makes the number in a field larger or smaller.
fn step(app: &mut App, key: String, by: i64, (least, most): (i64, i64), act: &dyn Fn(&mut App, i64)) {
    let value = (app.inputs.get(&key).trim().parse().unwrap_or(0) + by).clamp(least, most);
    app.inputs.set(key, value.to_string());
    act(app, value);
}

/// A [`number`] with the two small buttons that a browser shows at its end while the pointer is on it.
pub fn number_with_buttons(window: &Window, name: &str, classes: &'static str, range: RangeInclusive<i64>, act: impl Fn(&mut App, i64) + Clone + 'static) -> El {
    let limits = (*range.start(), *range.end());
    let button = |by: i64, corners: [(f32, f32); 3]| {
        let (key, act) = (window.key(name), act.clone());
        div("flex-1 min-h-0 bg-[#f0f0f0] hover:bg-[#dadada]")
            .paint(move |painter, rect| {
                let corners = corners.map(|(x, y)| rect.center() + vec2(x, y)).to_vec();
                painter.add(Shape::convex_polygon(corners, eframe::egui::Color32::from_gray(0x50), Stroke::NONE));
            })
            .click(move |app, _| step(app, key, by, limits, &act))
    };
    let buttons = div("invisible group-hover:visible absolute right-[4px] inset-y-[3px] flex flex-col w-[15px]")
        .child(button(1, [(-3.0, 1.5), (0.0, -1.5), (3.0, 1.5)]))
        .child(button(-1, [(-3.0, -1.5), (3.0, -1.5), (0.0, 1.5)]));
    div("group relative flex shrink-0 w-fit").child(number(window, name, classes, range, act.clone())).child(buttons)
}

/// A field that only shows its text.
pub fn locked(window: &Window, name: &str, classes: &'static str) -> El {
    input(window.key(name), "field read-only").class(classes).read_only()
}

/// Something rows are ordered by.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Number(i64),
    Text(String),
}

/// Width of a list in the settings of a voice group or channel, and of the column with check boxes.
const LIST_WIDTH: f32 = 413.0;
const CHECK_WIDTH: f32 = 29.0;

/// A list of members or applications.
pub struct Table {
    /// Also the name of the field with the text the user looks for.
    pub name: &'static str,
    /// Translation key and smallest width.
    pub columns: &'static [(&'static str, f32)],
    pub first_sort: usize,
    pub has_checks: bool,
}

pub struct Row {
    pub key: String,
    /// What each column shows and, where it may be cut, the whole text.
    pub cells: Vec<(El, Option<String>)>,
    pub menu: Box<dyn FnOnce(&App) -> Vec<Item>>,
}

pub fn cell(text: impl Into<String>, may_be_cut: bool) -> (El, Option<String>) {
    let text = text.into();
    (div("min-w-0 truncate").text(text.clone()), may_be_cut.then_some(text))
}

/// Many fonts do not have the characters of the App, "⏶" and "⏷".
fn sort_arrow(is_ascending: bool) -> El {
    div("shrink-0 w-[6px] h-[14px] ml-[3.3px]").paint(move |painter, rect| {
        let (base, tip) = if is_ascending { (10.7, 4.7) } else { (4.7, 10.7) };
        let corners = [(0.0, base), (6.0, base), (3.0, tip)].map(|(x, y)| rect.min + vec2(x, y));
        painter.add(Shape::convex_polygon(corners.to_vec(), theme::color("text-color"), Stroke::NONE));
    })
}

impl Table {
    fn state(&self, window: &Window) -> TableState {
        window.tables.get(self.name).cloned().unwrap_or(TableState { sort: self.first_sort, is_ascending: false, widths: Vec::new() })
    }

    /// Whether the text the user looks for is in one of `texts`.
    pub fn is_wanted(&self, app: &App, window: &Window, texts: &[&str]) -> bool {
        let query = app.inputs.get(&window.key(self.name)).to_lowercase();
        texts.iter().any(|text| text.to_lowercase().contains(&query))
    }

    /// Orders `items` by the column the user chose; `value` gives what an item has in a column.
    pub fn sorted<T>(&self, window: &Window, mut items: Vec<T>, value: impl Fn(&T, usize) -> Value) -> Vec<T> {
        let state = self.state(window);
        items.sort_by(|a, b| {
            let order = value(a, state.sort).cmp(&value(b, state.sort));
            if state.is_ascending { order } else { order.reverse() }
        });
        items
    }

    /// Until the user changes the width of a column, the last one takes the room that the others leave.
    fn widths(&self) -> Vec<f32> {
        let mut widths: Vec<f32> = self.columns.iter().map(|(_, width)| *width).collect();
        if let Some((last, others)) = widths.split_last_mut() {
            *last = LIST_WIDTH - others.iter().sum::<f32>() - if self.has_checks { CHECK_WIDTH } else { 0.0 };
        }
        widths
    }

    /// The list with its search box; without a title the box stands at the left. `action` stands beside the title and `footer` below the list.
    pub fn view(&self, app: &App, window: &Window, title: Option<String>, action: Option<El>, footer: Option<El>, rows: Vec<Row>) -> El {
        let state = self.state(window);
        let (name, columns) = (self.name, self.columns);
        let is_last = |index: usize| index + 1 == columns.len();
        let place = |cell: El, index: usize| match state.widths.get(index) {
            Some(width) => cell.w(*width),
            None if is_last(index) => cell.class("flex-1! min-w-0"),
            None => cell.w(columns[index].1),
        };
        let checks = |classes: &'static str| self.has_checks.then(|| div("setting-cell justify-center w-[29px]").class(classes).child(div("disabled").child(div("check"))));
        let head = div("sticky top-0 z-1 flex shrink-0").when_some(checks("bg-setting-table-header"), El::child).children(columns.iter().enumerate().map(|(index, (key, min))| {
            let arrow = (state.sort == index).then(|| sort_arrow(state.is_ascending));
            let (sort, mut resized, min) = (state.clone(), state.clone(), *min);
            if resized.widths.is_empty() {
                resized.widths = self.widths();
            }
            let title = div("setting-cell setting-head")
                .class_if(is_last(index), "last")
                .child(div("shrink-0").text(t(key)))
                .when_some(arrow, El::child)
                .click(move |app, _| {
                    let is_ascending = sort.sort == index && !sort.is_ascending;
                    app.win().tables.insert(name, TableState { sort: index, is_ascending, ..sort });
                })
                .child(div("resizer").click(|_, _| {}).drag(move |app, event| {
                    let width = resized.widths[index];
                    resized.widths[index] = (width + event.pos.x - event.rect.center().x).clamp(min.min(width), min * 2.5);
                    app.win().tables.insert(name, resized);
                }));
            place(title, index)
        }));
        let selected = &app.selected;
        let rows = rows.into_iter().enumerate().map(|(line, row)| {
            let color = if *selected == row.key { "bg-list-selected" } else { "group-hover:bg-list-hover" };
            let (key, menu) = (row.key.clone(), row.menu);
            // The first row stands 1px below the header.
            let first = if line == 0 { "h-[29px] pt-px" } else { "" };
            let cells = row.cells.into_iter().enumerate().map(|(index, (content, whole))| {
                let cell = div("setting-cell setting-data").class_if(is_last(index), "last").class(first).class(color).when_some(whole, El::title);
                place(cell.child(content), index)
            });
            div("group flex shrink-0")
                .key(row.key)
                .when_some(checks("border-b border-b-setting-table-line").map(|el| el.class(first).class(color)), El::child)
                .children(cells)
                .click(move |app, _| app.select(&key))
                .menu(move |app: &mut App, event: &Event| {
                    let items = menu(app);
                    app.win().menu = Some(Menu::at_pointer(event, items));
                })
        });
        let step = "disabled min-w-[29px] h-[30px]";
        let search = div("search-box flex-1 pl-[9px]")
            .class(if title.is_some() { "max-w-[290px] ml-auto" } else { "max-w-[300px] h-[31px]" })
            .child(div("min-w-[16px] h-[16px] mr-[7px] bg-[url('/icon_widgetsearch.png')]"))
            .child(input(window.key(name), "flex-1 min-w-0 h-[24px]").placeholder(t("search-placeholder")).title(t("search-placeholder")))
            .child(div(step).class("bg-[url('/channel/search_pre.png')]"))
            .child(div(step).class("bg-[url('/channel/search_next.png')]"));
        let top = div("flex shrink-0 gap-[2px] items-center").class(if title.is_some() { "min-h-[30px] mb-[6px]" } else { "mb-[2px]" });
        div("flex flex-1 flex-col min-h-0")
            .child(top.when_some(title, |el, title| el.child(div("setting-label shrink-1!").text(title))).when_some(action, El::child).child(search))
            .child(div("setting-list").child(div("flex shrink-0 flex-col w-max min-w-full").child(head).children(rows)))
            .child(
                div("flex shrink-0 gap-[10px] items-center justify-between min-h-[22px] mt-[4px]")
                    .when_some(footer, El::child)
                    .child(div("pr-[2px] ml-auto leading-[16px] text-right").text(t("right-click-to-process"))),
            )
    }
}
