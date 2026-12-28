//! Two steps to a new voice group: its type, then its picture, name and slogan.

use super::{button, button_if, image_cropper};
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
    let is_first = window.get("step") == 0;
    let steps = div("popup-steps")
        .child(div("popup-step min-w-[132px]").text(t("select-server-type")))
        .when(!is_first, |el| el.child(div("popup-step min-w-[98px]").text(t("fill-info"))));
    let (body, buttons) = if is_first {
        (choose_kind(remaining), vec![button("cancel", close)])
    } else {
        let can_submit = remaining > 0 && !app.inputs.get(&window.key("name")).trim().is_empty();
        let previous = button("previous", |app, _| app.win().set("step", 0));
        (fill_in(app, window), vec![previous, button_if(can_submit, "confirm", |app, _| submit(app)), button("cancel", close)])
    };
    let buttons = buttons.into_iter().map(|button| button.class("min-w-[70px]"));
    div("popup-wrapper").child(steps).child(body).child(div("popup-footer h-[37px] px-[15px]").children(buttons))
}

fn choose_kind(remaining: usize) -> El {
    let kinds = KINDS.into_iter().enumerate().map(|(index, kind)| {
        button(kind.key(), move |app, _| {
            app.win().set("kind", index as i64);
            app.win().set("step", 1);
        })
        .class("w-full h-[33px]")
    });
    div("popup-body flex-col")
        .child(
            div("shrink-0 px-[8px] py-[6px] m-[20px] leading-[16px] text-text-color-quaternary bg-popup-tip border border-popup-tip-border")
                .text(tf("remaining-server", &[&remaining.to_string()])),
        )
        .child(div("flex shrink-0 items-center h-[50px] px-[30px] text-[14px] font-bold text-text-popup-question").text(t("please-select-server-type")))
        .child(div("flex flex-col gap-[15px] w-[216px] mt-[10px] ml-[130px]").children(kinds))
}

fn avatar(app: &App, window: &Window) -> String {
    match app.inputs.get(&window.key("avatar")) {
        "" => "default/serverAvatar.webp".into(),
        name => name.into(),
    }
}

fn fill_in(app: &App, window: &Window) -> El {
    let label = |key: &str, classes: &'static str| div("flex shrink-0 items-center h-[25px] text-text-color-secondary").class(classes).text(t(key));
    let field = |name: &str, max: usize| input(window.key(name), "field shrink-0 w-[390px] h-[24px] px-[4px]").max_len(max);
    let hint = |key: &str| div("shrink-0 py-[2px] leading-[16px] text-text-color-quaternary").text(t(key));
    let kind = KINDS[window.get("kind") as usize].key();
    let key = window.key("avatar");
    div("popup-body flex-col px-[20px] pt-[20px]")
        .child(
            div("flex shrink-0 gap-[15px] items-center")
                .child(image(avatar(app, window), "w-[64px] h-[64px]"))
                .child(button("upload-avatar", move |app, _| image_cropper::choose(app, move |app, name| app.inputs.set(key.clone(), name)))),
        )
        .child(
            div("flex shrink-0 gap-[10px] items-center h-[25px] mt-[10px]")
                .child(div("text-text-color-secondary").text(t("server-type")))
                .child(div("text-text-color-quaternary").text(t(kind))),
        )
        .child(label("server-name", "mt-[17px]"))
        .child(field("name", 32))
        .child(hint("server-name-placeholder"))
        .child(label("server-slogan", "mt-[20px]"))
        .child(field("slogan", 100))
        .child(hint("server-slogan-placeholder"))
}

fn submit(app: &mut App) {
    let kind = KINDS[app.win().get("kind") as usize];
    let [name, slogan] = ["name", "slogan"].map(|name| {
        let key = app.win().key(name);
        app.inputs.get(&key).trim().to_owned()
    });
    let avatar = avatar(app, app.window());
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
