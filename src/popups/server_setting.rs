//! What a voice group says about itself, its announcement, members, applications and blocked people.

use super::{
    Popup, button, button_if, editor,
    forms::{AREA, FIELD},
    image_cropper,
    parts::{LOCKED, Row, Table, Value, choice, field, heading, label, pages, search},
};
use crate::{
    app::{App, Draft, Window, close},
    data::{Id, Member, Server, ServerKind, permission, time},
    dom::{El, div, image, input, select, textarea},
    i18n::t,
    text::rich,
    views::{
        menu::{Item, Items, item, separator},
        server::{Rights, member_management},
        widgets::permission_icon,
    },
};

/// Columns of members; the settings of a channel show the same.
pub const MEMBERS: [(&str, f32); 4] = [("name", 150.0), ("permission", 120.0), ("contribution", 70.0), ("join-date", 100.0)];
pub const BLOCKED: [(&str, f32); 2] = [("name", 220.0), ("unblock-date", 220.0)];

const MEMBER_TABLE: Table = Table { name: "members", columns: &MEMBERS, first_sort: 1 };
const APPLICATION_TABLE: Table = Table { name: "applications", columns: &[("name", 150.0), ("description", 200.0), ("create-at", 90.0)], first_sort: 0 };
const BLOCKED_TABLE: Table = Table { name: "blocked", columns: &BLOCKED, first_sort: 0 };

pub fn prepare(app: &mut App, window: &mut Window, id: Id) {
    let Some(server) = app.store.server_by_id(id).cloned() else { return };
    let texts = [
        ("name", server.name.clone()),
        ("display-id", server.display_id.clone()),
        ("slogan", server.slogan.clone()),
        ("description", server.description.clone()),
        ("level", server.level.to_string()),
        ("founded-at", time::local(server.founded_at)),
        ("wealth", server.wealth.to_string()),
        ("link", format!("https://ricecall.com/join?serverDisplayId={}", server.display_id)),
    ];
    for (name, text) in texts {
        app.inputs.set(window.key(name), text);
    }
    app.inputs.set_rich(window.key("announcement"), &rich::from_html(&server.announcement), None);
    window.draft = Draft::Server(Box::new(server));
}

fn change(app: &mut App, change: impl FnOnce(&mut Server)) {
    if let Draft::Server(server) = &mut app.win().draft {
        change(server);
    }
}

fn save(app: &mut App) {
    let window = app.win();
    let keys = ["name", "slogan", "description"].map(|name| window.key(name));
    let announcement = window.key("announcement");
    let Draft::Server(server) = std::mem::take(&mut window.draft) else { return };
    let [name, slogan, description] = keys.map(|key| app.inputs.get(&key).to_owned());
    let announcement = rich::to_html(&app.inputs.rich(&announcement));
    app.close();
    app.store.edit_server(Server { name, slogan, description, announcement, ..*server });
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Server(server) = &window.draft else { return div("popup-wrapper") };
    let is_read_only = server.permission < permission::SERVER_ADMIN;
    let members: Vec<&Member> = app.store.members.iter().filter(|member| (permission::MEMBER..=permission::SERVER_OWNER).contains(&member.permission)).collect();
    let blocked: Vec<&Member> = app.store.members.iter().filter(|member| member.is_blocked()).collect();
    let applications = app.store.member_applications.len();

    let mut titles = vec![t("server-info"), t("server-announcement")];
    if server.permission >= permission::MEMBER {
        titles.push(t("member-management"));
    }
    if !is_read_only {
        titles.push(t("access-permission"));
        titles.push(format!("{} ({applications})", t("member-application-management")));
        titles.push(format!("{} ({})", t("blacklist-management"), blocked.len()));
    }
    let page = match window.get("tab") {
        0 => info(window, server, is_read_only),
        1 => announcement(app, window, is_read_only),
        2 => div("col").child(title_row(format!("{} ({})", t("member"), members.len()), search(window, "members"))).child(member_table(app, window, &MEMBER_TABLE, members)),
        3 => access(server),
        4 => application_page(app, window, server.id),
        _ => div("col")
            .child(title_row(format!("{} ({})", t("blacklist"), blocked.len()), search(window, "blocked")))
            .child(blocked_table(app, window, &BLOCKED_TABLE, blocked, |member| member.blocked_until, unblock)),
    };
    let can_save = !app.inputs.get(&window.key("name")).trim().is_empty();
    let buttons = if is_read_only { vec![button("close", close)] } else { vec![button_if(can_save, "save", |app, _| save(app)), button("cancel", close)] };
    pages(window, titles, page, buttons)
}

/// A line with a text on the left and something on the right, over a table or an editor.
pub fn title_row(text: String, right: El) -> El {
    div("input-box row justify-between").child(div("label").text(text)).child(right)
}

/// The page with the announcement; members only see it.
pub fn announcement(app: &App, window: &Window, is_read_only: bool) -> El {
    let is_preview = window.is("preview");
    let switch = if is_read_only { div("") } else { button(if is_preview { "edit" } else { "preview" }, |app, _| app.win().toggle("preview")) };
    div("col").child(title_row(t("input-announcement"), switch)).child(editor::view(app, window, is_preview || is_read_only))
}

fn info(window: &Window, server: &Server, is_read_only: bool) -> El {
    let locked = |name: &str| input(window.key(name), LOCKED).read_only();
    let text = |name: &str, max: usize| if is_read_only { locked(name) } else { input(window.key(name), FIELD).max_len(max) };
    let kinds = [ServerKind::Other, ServerKind::Game, ServerKind::Entertainment];
    let kind = kinds.iter().position(|kind| *kind == server.kind).unwrap_or(0);
    div("col")
        .child(
            div("row")
                .child(
                    div("col flex-1 min-w-0")
                        .child(div("row").child(field("name", text("name", 32))).child(field("id", locked("display-id"))))
                        .child(field("slogan", text("slogan", 100)))
                        .child(field(
                            "type",
                            select("", ["other", "game", "entertainment"].map(t).to_vec(), kind, move |app, index| change(app, |server| server.kind = kinds[index]))
                                .class_if(is_read_only, "pointer-events-none"),
                        )),
                )
                .child(
                    div("flex flex-col items-center justify-center w-[30%] h-auto")
                        .child(image(server.avatar.clone(), "w-[100px] h-[100px] border border-border"))
                        .child(if is_read_only {
                            div("mt-[10px] h-[26px]")
                        } else {
                            button("change-avatar", |app, _| {
                                let id = app.win().id;
                                image_cropper::choose(app, move |app, avatar| {
                                    if let Some(Draft::Server(server)) = app.window_mut(id).map(|window| &mut window.draft) {
                                        server.avatar = avatar;
                                    }
                                });
                            }).class("mt-[10px] h-[26px]")
                        }),
                ),
        )
        .child(
            div("row")
                .child(field("level", locked("level")))
                .child(field("create-at", locked("founded-at")))
                .child(
                    div("input-box col")
                        .child(div("flex items-center").child(label("wealth")).child(div("w-[16px] h-[16px] bg-[url('/golden_pea.svg')] bg-cover")))
                        .child(locked("wealth")),
                ),
        )
        .child(field("server-link", locked("link")))
        .child(field("description", {
            let area = textarea(window.key("description"), AREA);
            if is_read_only { area.read_only() } else { area }
        }))
}

fn access(server: &Server) -> El {
    let option = |value: &'static str, key: &str| choice(server.visibility == value, t(key), move |app| change(app, |server| server.visibility = value));
    let hint = |key: &str| div("hint-text").text(t(key));
    div("col").child(heading("access-permission")).child(
        div("col")
            .child(option("public", "public-server"))
            .child(div("flex flex-col").child(option("private", "semi-public-server")).child(hint("semi-public-server-description")))
            .child(div("flex flex-col").child(option("invisible", "private-server")).child(hint("private-server-description"))),
    )
}

/// Whether the text the user looks for is in one of `texts`.
fn matches(app: &App, window: &Window, name: &str, texts: &[&str]) -> bool {
    let query = app.inputs.get(&window.key(name)).trim().to_lowercase();
    texts.iter().any(|text| text.to_lowercase().contains(&query))
}

pub fn member_table(app: &App, window: &Window, table: &Table, mut members: Vec<&Member>) -> El {
    members.retain(|member| matches(app, window, table.name, &[&member.user.name, member.display_name()]));
    let members = table.sorted(window, members, |member, column| match column {
        0 => Value::Text(member.display_name().to_owned()),
        1 => Value::Number(member.permission.into()),
        2 => Value::Number(member.contribution.into()),
        _ => Value::Number(member.joined_at),
    });
    let rows = members.into_iter().map(|member| {
        let id = member.user.id;
        let color = if member.nickname.is_some() { "text-text-nickname" } else { "text-text-color-quaternary" };
        Row {
            key: format!("member-{id}"),
            cells: vec![
                div("flex items-center min-w-0")
                    .child(permission_icon(member.user.gender, member.permission))
                    .child(div("truncate").class(color).text(member.display_name()))
                    .title(member.display_name()),
                div("").text(t(permission::key(member.permission))),
                div("").text(member.contribution.to_string()),
                div("").text(time::local_date(member.joined_at)),
            ],
            menu: Box::new(move |app| member_menu(app, id)),
        }
    });
    table.view(app, window, rows.collect())
}

fn member_menu(app: &App, id: Id) -> Vec<Item> {
    let rights = Rights::over(app, id);
    Items::default()
        .add_if(!rights.is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(rights.can_edit_nickname, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(id))).icon("channel/icon_editGroupcard.svg"))
        .add_if(rights.can_kick_from_server, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add(separator())
        .add_if(rights.can_manage, member_management(app, id))
        .build()
}

fn unblock(member: &mut Member) {
    member.blocked_until = None;
}

/// People who may not come in; `until` says how long and `unblock` ends it.
pub fn blocked_table(
    app: &App,
    window: &Window,
    table: &Table,
    mut members: Vec<&Member>,
    until: fn(&Member) -> Option<i64>,
    unblock: fn(&mut Member),
) -> El {
    members.retain(|member| matches(app, window, table.name, &[&member.user.name, member.display_name()]));
    let members = table.sorted(window, members, |member, column| match column {
        0 => Value::Text(member.display_name().to_owned()),
        _ => Value::Number(until(member).unwrap_or(0)),
    });
    let rows = members.into_iter().map(|member| {
        let id = member.user.id;
        let end = match until(member) {
            Some(-1) | None => t("permanent"),
            Some(at) => format!("{} {}", t("until"), time::local(at)),
        };
        Row {
            key: format!("blocked-{id}"),
            cells: vec![div("").text(member.display_name()), div("").text(end)],
            menu: Box::new(move |_| {
                Items::default()
                    .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                    .add(item("unblock", move |app, _| {
                        let popup = Popup::unblock_member(app, id, unblock);
                        app.open(popup);
                    }))
                    .build()
            }),
        }
    });
    table.view(app, window, rows.collect())
}

fn application_page(app: &App, window: &Window, server: Id) -> El {
    let table = &APPLICATION_TABLE;
    let all = &app.store.member_applications;
    let shown = all.iter().filter(|application| matches(app, window, table.name, &[&application.sender.name, &application.description])).collect();
    let shown = table.sorted(window, shown, |application, column| match column {
        0 => Value::Text(application.sender.name.clone()),
        1 => Value::Text(application.description.clone()),
        _ => Value::Number(application.at),
    });
    let rows = shown.into_iter().map(|application| {
        let id = application.sender.id;
        Row {
            key: format!("application-{id}"),
            cells: vec![
                div("").text(application.sender.name.clone()),
                div("").text(application.description.clone()),
                div("").text(time::local_date(application.at)),
            ],
            menu: Box::new(move |_| {
                Items::default()
                    .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                    .add(item("accept-application", move |app, _| app.store.answer_member(id, true)))
                    .add(item("deny-application", move |app, _| app.store.answer_member(id, false)))
                    .build()
            }),
        }
    });
    let tools = div("row").child(button("apply-setting", move |app, _| app.open(Popup::MemberApplicationSetting(server)))).child(search(window, table.name));
    div("col").child(title_row(format!("{} ({})", t("applicants"), all.len()), tools)).child(table.view(app, window, rows.collect()))
}
