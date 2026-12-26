//! What the three settings windows have in common: pages on the left, rows with a switch, number fields and tables.

use std::ops::RangeInclusive;

use super::forms::FIELD;
use crate::{
    app::{App, TableState, Window},
    dom::{El, Event, div, input},
    i18n::t,
    views::{
        menu::{Item, Menu},
        widgets::{checkbox, radio},
    },
};

/// A field that only shows its text.
pub const LOCKED: &str = "relative w-full h-[26px] p-[2px] bg-background border border-border";

/// The page names on the left and the open page; `window.get("tab")` says which one that is.
pub fn pages(window: &Window, titles: Vec<String>, page: El, buttons: Vec<El>) -> El {
    let selected = window.get("tab");
    div("popup-wrapper")
        .child(
            div("popup-body")
                .child(div("popup-sidebar shrink-0").child(div("popup-sidebar-tabs").children(titles.into_iter().enumerate().map(|(index, title)| {
                    let index = index as i64;
                    div("popup-sidebar-tab")
                        .class_if(index == 0, "mt-[15px]")
                        .class_if(index == selected, "popup-sidebar-tab-active")
                        .text(title)
                        .click(move |app, _| app.win().set("tab", index))
                }))))
                .child(div("popup-content min-w-0").key(("page", selected)).child(page)),
        )
        .child(div("popup-footer").children(buttons))
}

pub fn heading(key: &str) -> El {
    div("label-header").child(div("label").text(t(key)))
}

pub fn label(key: &str) -> El {
    div("label").text(t(key))
}

/// A checkbox with its text; `act` gets the new value.
pub fn check(is_on: bool, text: String, act: impl FnOnce(&mut App, bool) + 'static) -> El {
    div("input-box row").child(checkbox(is_on, move |app, _| act(app, !is_on))).child(div("label").text(text))
}

pub fn choice(is_on: bool, text: String, act: impl FnOnce(&mut App) + 'static) -> El {
    div("input-box row").child(radio(is_on, move |app, _| act(app))).child(div("label").text(text))
}

/// A label with something under it.
pub fn field(key: &str, content: El) -> El {
    div("input-box col").child(label(key)).child(content)
}

/// `<input type="number">`: what is not a number in the range is corrected while typing, as in the App.
pub fn number(window: &Window, name: &str, classes: &str, range: RangeInclusive<i64>, act: impl FnOnce(&mut App, i64) + 'static) -> El {
    let key = window.key(name);
    input(key.clone(), FIELD).class(classes).change(move |app, text| {
        let value = text.trim().parse().unwrap_or(0).clamp(*range.start(), *range.end());
        app.inputs.set(key, value.to_string());
        act(app, value);
    })
}

pub fn search(window: &Window, name: &str) -> El {
    div("search-box group").child(div("search-icon")).child(input(window.key(name), FIELD).class("w-[144px]").placeholder(t("search-placeholder")))
}

/// Something rows are ordered by.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Number(i64),
    Text(String),
}

/// A table of members or applications.
pub struct Table {
    pub name: &'static str,
    /// Translation key and smallest width.
    pub columns: &'static [(&'static str, f32)],
    pub first_sort: usize,
}

pub struct Row {
    pub key: String,
    pub cells: Vec<El>,
    pub menu: Box<dyn FnOnce(&App) -> Vec<Item>>,
}

impl Table {
    fn state(&self, window: &Window) -> TableState {
        window.tables.get(self.name).cloned().unwrap_or_else(|| TableState {
            sort: self.first_sort,
            is_ascending: false,
            widths: self.columns.iter().map(|(_, width)| *width).collect(),
        })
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

    pub fn view(&self, app: &App, window: &Window, rows: Vec<Row>) -> El {
        let state = self.state(window);
        let (name, columns) = (self.name, self.columns);
        let head = div("flex shrink-0 bg-background-secondary border-b border-b-border").children(columns.iter().enumerate().map(|(index, (key, min))| {
            let arrow = match (state.sort == index, state.is_ascending) {
                (false, _) => "",
                (true, true) => "▴",
                (true, false) => "▾",
            };
            let (sort, resize, min) = (state.clone(), state.clone(), *min);
            div("relative flex shrink-0 items-center p-[5px] text-left whitespace-nowrap overflow-hidden bg-background-secondary border-r border-r-border cursor-pointer hover:bg-hover")
                .w(state.widths[index])
                .text(format!("{} {arrow}", t(key)))
                .click(move |app, _| {
                    let is_ascending = sort.sort == index && !sort.is_ascending;
                    app.win().tables.insert(name, TableState { sort: index, is_ascending, ..sort });
                })
                .child(div("absolute top-0 right-0 w-[5px] h-full cursor-col-resize hover:bg-hover").click(|_, _| {}).drag(move |app, event| {
                    let mut state = resize;
                    state.widths[index] = (state.widths[index] + event.pos.x - event.rect.center().x).clamp(min, min * 2.5);
                    app.win().tables.insert(name, state);
                }))
        }));
        let selected = &app.selected;
        let body = div("flex flex-1 flex-col min-h-0 overflow-y-auto").children(rows.into_iter().map(|row| {
            let is_selected = *selected == row.key;
            let (key, menu) = (row.key.clone(), row.menu);
            div("group flex shrink-0 border-b border-b-border")
                .key(row.key)
                .children(row.cells.into_iter().zip(&state.widths).map(|(cell, width)| {
                    div("flex shrink-0 items-center justify-start p-[5px] overflow-hidden break-all border-r border-r-border")
                        .class(if is_selected { "bg-selected" } else { "group-hover:bg-hover" })
                        .w(*width)
                        .child(cell)
                }))
                .click(move |app, _| app.select(&key))
                .menu(move |app: &mut App, event: &Event| {
                    let items = menu(app);
                    app.win().menu = Some(Menu::at_pointer(event, items));
                })
        }));
        div("input-box col")
            .child(div("flex flex-col w-full h-[330px] overflow-x-auto bg-background border border-border").child(div("flex flex-col w-full min-w-max h-full").child(head).child(body)))
            .child(div("note-text").text(t("right-click-to-process")))
    }
}
