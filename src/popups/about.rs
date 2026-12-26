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
    div("popup-wrapper")
        .child(
            div("popup-body").child(
                div("popup-content gap-[10px] justify-start")
                    .child(div("self-center min-w-[226px] min-h-[54px] bg-[url('/login_logo.svg')] bg-no-repeat bg-center bg-cover"))
                    .child(
                        div("flex flex-col items-start justify-center w-full shrink-0")
                            .child(div("w-full pb-[5px] font-bold text-center").text(format!("RiceCall v{}", env!("CARGO_PKG_VERSION"))))
                            .child(div("w-full pb-[5px] text-center").text(format!("COPYRIGHT @ {} ricecall.com ,ALL RIGHTS RESERVED.", time::today().0)))
                            .child(
                                div("row self-center")
                                    .child(link("get-help", "https://discord.com/invite/adCWzv6wwS"))
                                    .child(link("project-repo", "https://github.com/NerdyHomeReOpen/RiceCall"))
                                    .child(link("official-website", "https://ricecall.com")),
                            )
                            .child(div("mt-[16px] w-full").child(markdown::view(&t("readme")))),
                    )
                    .child(
                        div("flex flex-col w-full min-h-fit shrink-0 p-[10px] border border-border")
                            .child(div("").text(format!("{}:", t("team-members"))))
                            .children(app.store.staff.iter().map(staff_card)),
                    ),
            ),
        )
        .child(
            div("popup-footer")
                .child(
                    div("input-box row w-fit")
                        .child(checkbox(is_hidden, |app, _| app.win().toggle("hide-next-time")))
                        .child(div("label").text(t("dont-show-next-time"))),
                )
                .child(button("close", |app, event| {
                    app.is_disclaimer_hidden |= app.win().is("hide-next-time");
                    close(app, event);
                })),
        )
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
