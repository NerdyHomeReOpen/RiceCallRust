//! Two steps to a new voice group: its type, then its picture, name and slogan.

use super::{button, button_if, image_cropper, forms::FIELD, parts::LOCKED};
use crate::{
    app::{App, Window, close},
    data::ServerKind,
    dom::{El, div, image, input},
    i18n::{t, tf},
};

const KINDS: [ServerKind; 3] = [ServerKind::Game, ServerKind::Entertainment, ServerKind::Other];

/// The App gives one more voice group every five levels.
fn max_owned(level: u32) -> usize {
    (3 + level as usize / 5).min(10)
}

pub fn view(app: &App, window: &Window) -> El {
    let owned = app.store.servers.iter().filter(|server| server.is_owned).count();
    let remaining = max_owned(app.store.user.level).saturating_sub(owned);
    let step = window.get("step");
    let tab = |index: i64, key: &str| div("popup-tab").class_if(step == index, "popup-tab-active").text(t(key));
    let tabs = div("popup-tabs").child(tab(0, "select-server-type")).child(tab(1, "fill-info"));
    let (body, buttons) = if step == 0 {
        (choose_kind(remaining), vec![button("cancel", close)])
    } else {
        let can_submit = remaining > 0 && !app.inputs.get(&window.key("name")).trim().is_empty();
        let previous = button("previous", |app, _| app.win().set("step", 0));
        (fill_in(app, window), vec![previous, button_if(can_submit, "confirm", |app, _| submit(app)), button("cancel", close)])
    };
    div("popup-wrapper").child(tabs).child(div("popup-body").child(body)).child(div("popup-footer").children(buttons))
}

fn choose_kind(remaining: usize) -> El {
    let choice = "w-1/2 p-[10px] text-center cursor-pointer bg-button-background border border-border rounded-[4px] hover:bg-hover active:bg-selected";
    div("flex flex-col justify-center w-full h-full p-[15px]")
        .child(
            div("p-[8px] mb-[15px] text-[12px] text-text-color-quaternary bg-notification-toaster-background border border-notification-toaster-border")
                .text(tf("remaining-server", &[&remaining.to_string()])),
        )
        .child(div("font-bold text-text-color-quaternary").text(t("please-select-server-type")))
        .child(div("flex flex-col gap-[10px] items-center p-[30px]").children(KINDS.into_iter().enumerate().map(|(index, kind)| {
            div(choice).text(t(kind.key())).click(move |app, _| {
                app.win().set("kind", index as i64);
                app.win().set("step", 1);
            })
        })))
}

fn avatar(app: &App, window: &Window) -> String {
    match app.inputs.get(&window.key("avatar")) {
        "" => "default/serverAvatar.webp".into(),
        name => name.into(),
    }
}

fn fill_in(app: &App, window: &Window) -> El {
    let row = |key: &str, field: El| div("input-box row").child(div("label w-[100px]").text(t(key))).child(field);
    let field = |name: &str, hint: &str, max: usize| input(window.key(name), FIELD).placeholder(t(hint)).max_len(max);
    let key = window.key("avatar");
    div("flex flex-col justify-evenly w-full h-full p-[15px]")
        .child(
            div("flex flex-col items-center justify-center w-full h-auto")
                .child(image(avatar(app, window), "w-[100px] h-[100px]"))
                .child(button("upload-avatar", move |app, _| image_cropper::choose(app, move |app, name| app.inputs.set(key.clone(), name))).class("mt-[10px]")),
        )
        .child(
            div("col")
                .child(row("server-type", div(LOCKED).class("flex items-center text-text-color-quinary").text(t(KINDS[window.get("kind") as usize].key()))))
                .child(row("server-name", field("name", "server-name-placeholder", 32)))
                .child(row("server-slogan", field("slogan", "server-slogan-placeholder", 100))),
        )
}

fn submit(app: &mut App) {
    let kind = KINDS[app.win().get("kind") as usize];
    let [name, slogan] = ["name", "slogan"].map(|name| {
        let key = app.win().key(name);
        app.inputs.get(&key).trim().to_owned()
    });
    let window = app.win().key("avatar");
    let avatar = Some(app.inputs.get(&window)).filter(|name| !name.is_empty()).unwrap_or("default/serverAvatar.webp").to_owned();
    app.store.create_server(name, slogan, kind, avatar);
    app.close();
}

#[cfg(test)]
mod tests {
    #[test]
    fn higher_levels_may_own_more_groups() {
        assert_eq!([0, 4, 5, 34, 35, 90].map(super::max_owned), [3, 3, 4, 9, 10, 10]);
    }
}
