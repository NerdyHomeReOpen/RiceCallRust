//! About RiceCall: the version, links, the statement for users and the team.

use super::button;
use crate::{
    app::{App, Window, close},
    data::{Staff, time},
    dom::{El, div, icon},
    i18n::t,
    theme,
    views::{self, markdown, widgets::checkbox},
};

pub fn view(app: &App, window: &Window) -> El {
    let link = |key: &str, url: &'static str| div("link-text").text(t(key)).click(move |_, event| views::open_url(&event.ctx, url));
    let is_hidden = window.is("hide-next-time");
    let line = || div("flex shrink-0 items-center h-[20px]");
    let statement = div("w-full p-[9px] overflow-y-auto")
        .child(markdown::view(&t("readme")))
        .child(div("mt-[16px]").text(format!("{}:", t("team-members"))))
        .children(app.store.staff.iter().map(staff_card));
    let body = div("flex flex-1 flex-col min-h-0 px-[30px] pt-[36px] pb-[20px] bg-popup-page")
        .child(div("shrink-0 self-center w-[226px] h-[54px] bg-[url('/login_logo.png')]"))
        .child(line().class("mt-[16px] font-bold").text(format!("RiceCall v{}", env!("CARGO_PKG_VERSION"))))
        .child(line().text(format!("COPYRIGHT @ {} ricecall.com ,ALL RIGHTS RESERVED.", time::today().0)))
        .child(
            line()
                .class("gap-[10px]")
                .child(link("get-help", "https://discord.com/invite/adCWzv6wwS"))
                .child(link("project-repo", "https://github.com/NerdyHomeReOpen/RiceCall"))
                .child(link("official-website", views::WEBSITE)),
        )
        .child(div("field flex flex-1 min-h-0 mt-[15px]").child(statement));
    let choice = div("input-box row w-fit").child(checkbox(is_hidden, |app, _| app.win().toggle("hide-next-time"))).child(div("label").text(t("dont-show-next-time")));
    let closing = button("close", |app, event| {
        app.is_disclaimer_hidden |= app.win().is("hide-next-time");
        close(app, event);
    });
    div("popup-wrapper").child(body).child(div("popup-footer h-[38px] pr-[30px]").child(choice).child(closing.class("min-w-[100px] h-[26px]")))
}

fn staff_card(staff: &Staff) -> El {
    let color = match staff.title {
        "project-owner" => "badge-staff-owner",
        "official-staff" => "badge-staff-official",
        "developer" | "technical-support" => "badge-staff-developer",
        "machine-network" => "badge-staff-network",
        _ => "badge-staff-default",
    };
    let link = |name: &str, hover: &'static str, url: String| {
        icon(name, "w-[20px] h-[20px] cursor-pointer").class(hover).title(name.trim_start_matches("Fa")).click(move |_, event| views::open_url(&event.ctx, &url))
    };
    let id = staff.ricecall;
    div("flex items-center justify-between w-full p-[3px] mt-[3px] border border-border rounded-[5px] hover:bg-hover")
        .child(
            div("flex items-center leading-[1.4]")
                .child(
                    div("min-w-[80px] py-[4px] px-[8px] mr-[8px] font-bold text-text-inverse text-center rounded-[4px]")
                        .bg(theme::color(color))
                        .text(t(&format!("position:{}", staff.title))),
                )
                .child(div("").text(staff.contact))
                .when(!id.is_empty(), |el| {
                    el.child(div("mr-[8px] text-text-link text-center cursor-pointer").title("RiceCall").text(format!("(@{id})")).click(move |_, event| event.ctx.copy_text(id.to_owned())))
                }),
        )
        .child(
            div("flex gap-[10px] items-center")
                .when(!staff.github.is_empty(), |el| el.child(link("FaGithub", "hover:text-brand-github", format!("https://github.com/{}", staff.github))))
                .when(!staff.discord.is_empty(), |el| el.child(link("FaDiscord", "hover:text-brand-discord", format!("http://discordapp.com/users/{}", staff.discord)))),
        )
}
