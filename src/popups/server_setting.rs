//! What a voice group says about itself, its announcement, members, applications and blocked people.

use super::{
    Popup, button, button_if, editor, image_cropper,
    parts::{Row, Table, Value, cell, choice, label, locked, pages, title},
};
use crate::{
    app::{App, Draft, Window, close},
    data::{Id, Member, Server, ServerKind, permission, time},
    dom::{El, div, image, input, select, textarea},
    i18n::t,
    views::{
        self,
        menu::{Item, Items, item, separator},
        server::member_management,
        widgets::permission_icon,
    },
};

/// Columns of members; the settings of a channel show the same.
pub const MEMBERS: [(&str, f32); 4] = [("nickname", 151.0), ("permission", 98.0), ("contribution", 56.0), ("join-date", 108.0)];
pub const BLOCKED: [(&str, f32); 2] = [("nickname", 180.0), ("unblock-date", 233.0)];
/// The page of a list.
pub const LIST_PAGE: &str = "setting-page pt-[10px] pr-[16px] pb-[7px] pl-[17px]";
/// The row with the buttons.
pub const FOOTER: &str = "h-[41px] pb-px px-[30px]";

const MEMBER_TABLE: Table = Table { name: "members", columns: &MEMBERS, first_sort: 1, has_checks: false };
const APPLICATION_TABLE: Table = Table {
    name: "applications",
    columns: &[("nickname", 135.0), ("member-application-description", 188.0), ("create-at", 90.0)],
    first_sort: 0,
    has_checks: false,
};
const BLOCKED_TABLE: Table = Table { name: "blocked", columns: &BLOCKED, first_sort: 0, has_checks: true };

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
    ];
    for (name, text) in texts {
        app.inputs.set(window.key(name), text);
    }
    editor::prepare(app, window, &server.announcement, false);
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
    let Draft::Server(server) = std::mem::take(&mut window.draft) else { return };
    let [name, slogan, description] = keys.map(|key| app.inputs.get(&key).to_owned());
    let announcement = editor::result(app, app.window(), &server.announcement, false);
    app.close();
    app.store.edit_server(Server { name, slogan, description, announcement, ..*server });
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Server(server) = &window.draft else { return div("popup-wrapper") };
    let level = app.store.level_of(server);
    let is_read_only = level < permission::SERVER_ADMIN;
    let everybody = app.store.members_of(server.id);
    let members: Vec<&Member> = everybody.iter().filter(|member| (permission::MEMBER..=permission::SERVER_OWNER).contains(&member.permission)).collect();
    let blocked: Vec<&Member> = everybody.iter().filter(|member| member.is_blocked()).collect();
    let applications = app.store.applications_of(server.id).len();

    let mut titles = vec![t("server-info"), t("announcement")];
    if level >= permission::MEMBER {
        titles.push(t("member-management"));
    }
    if !is_read_only {
        titles.push(t("access-permission"));
        titles.push(format!("{} ({applications})", t("member-application-management")));
        titles.push(format!("{} ({})", t("blacklist-management"), blocked.len()));
    }
    let page = match window.get("tab") {
        0 => info(app, window, server, is_read_only),
        1 => announcement(app, window, &server.announcement, is_read_only, false),
        2 => div(LIST_PAGE).child(member_table(app, window, &MEMBER_TABLE, "member", members, None)),
        3 => access(server),
        4 => div(LIST_PAGE).child(application_list(app, window, server.id)),
        _ => blacklist(app, window, blocked),
    };
    let can_save = !app.inputs.get(&window.key("name")).trim().is_empty();
    let buttons = if is_read_only { vec![button("close", close)] } else { vec![button_if(can_save, "save", |app, _| save(app)), button("cancel", close)] };
    pages(window, numbered(titles), page, FOOTER, buttons)
}

pub fn numbered(titles: Vec<String>) -> Vec<(Option<i64>, String)> {
    (0..).map(Some).zip(titles).collect()
}

/// The page with the announcement, which was `old` before it was edited; members only see it.
pub fn announcement(app: &App, window: &Window, old: &str, is_read_only: bool, has_video_field: bool) -> El {
    let is_preview = window.is("preview");
    let switch = || {
        let text = t(if is_preview { "edit" } else { "preview" });
        div("button self-end min-w-[74px] h-[26px] mb-[7px]").text(text).click(|app, _| app.win().toggle("preview"))
    };
    div("setting-page pt-[7px] pr-[13px] pl-[15px]")
        .class(if has_video_field { "pb-[25px]" } else { "pb-[31px]" })
        .when(!is_read_only, |el| el.child(switch()))
        .child(div("flex flex-1 min-h-0 mr-[4px]").child(editor::view(app, window, old, is_preview || is_read_only, has_video_field)))
}

fn info(app: &App, window: &Window, server: &Server, is_read_only: bool) -> El {
    /// How many letters at the end of the address stay when it is too long: the ID of the group is there.
    const LINK_END: usize = 12;
    let text = |name: &str, classes: &'static str, max: usize| if is_read_only { locked(window, name, classes) } else { input(window.key(name), "field").class(classes).max_len(max) };
    let kinds = [ServerKind::Other, ServerKind::Game, ServerKind::Entertainment];
    let kind = kinds.iter().position(|kind| *kind == server.kind).unwrap_or(0);
    let kind = select("tall shrink-0 w-[110px]! mb-[2px]", ["other", "game", "entertainment"].map(t).to_vec(), kind, move |app, index| change(app, |server| server.kind = kinds[index]));
    let column = |classes: &'static str, key: &str, field: El| div("flex shrink-0 flex-col").class(classes).child(label(key)).child(field);
    let names = div("flex gap-[10px] items-end")
        .child(div("flex flex-1 flex-col min-w-0").child(label("name")).child(text("name", "h-[23px]", 32)))
        .child(column("w-[90px] pr-[10px]", "id", locked(window, "display-id", "h-[23px]")));
    let avatar = div("shrink-0 w-[104px] h-[104px] p-px border border-setting-avatar-border").child(image(server.avatar.clone(), "w-[100px] h-[100px]"));
    let choose = || {
        div("button min-w-[90px] h-[24px] mb-px").text(t("change-avatar")).click(|app, _| {
            let id = app.win().id;
            image_cropper::choose(app, move |app, avatar| {
                if let Some(Draft::Server(server)) = app.window_mut(id).map(|window| &mut window.draft) {
                    server.avatar = avatar;
                }
            });
        })
    };
    let wealth = div("flex shrink-0 flex-col w-[100px]")
        .child(label("wealth").child(div("shrink-0 w-[16px] h-[16px] ml-[6px] bg-[url('/golden_pea.png')] bg-cover")))
        .child(locked(window, "wealth", "h-[23px]"));
    let link = format!("{}/join?serverDisplayId={}", views::WEBSITE, server.display_id);
    let (start, end) = link.split_at(link.len().saturating_sub(LINK_END));
    let copied = link.clone();
    let is_copied = app.now * 1000.0 < window.get("link-copied") as f64;
    let link = div("flex shrink-0 items-center mt-[7px]")
        .child(label("server-link"))
        .child(div("flex min-w-0 px-[3px] leading-[15px] whitespace-nowrap").title(link.clone()).child(div("min-w-0 truncate").text(start)).child(div("shrink-0").text(end)))
        .child(div("link-text shrink-0 px-[3px] ml-[10px] leading-[15px] text-text-popup-link").text(t(if is_copied { "copied" } else { "copy" })).click(move |app, event| {
            event.ctx.copy_text(copied);
            // It says so for two seconds.
            let until = app.now + 2.0;
            app.win().set("link-copied", (until * 1000.0) as i64);
            event.ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }));
    let description = textarea(window.key("description"), "field shrink-0 w-[378px] h-[40px] px-[4px] py-[2px]").class_if(is_read_only, "read-only");
    let founded = app.inputs.get(&window.key("founded-at")).to_owned();
    div("setting-page pt-[10px] pr-[17px] pl-[17px]")
        .child(
            div("flex shrink-0 gap-[10px] min-h-[109px]")
                .child(div("flex shrink-0 flex-col w-[285px]").child(names).child(label("slogan").class("mt-[5px]")).child(text("slogan", "w-[275px] h-[25px]", 100)))
                .child(avatar),
        )
        .child(div("flex shrink-0 items-end justify-between w-[392px] min-h-[25px]").child(label("type")).when(!is_read_only, |el| el.child(choose())))
        .child(kind.class_if(is_read_only, "pointer-events-none"))
        .child(
            div("flex shrink-0 gap-[30px] items-end")
                .child(column("w-[80px]", "level", locked(window, "level", "h-[23px]")))
                // The field is as wide as its text.
                .child(column("min-w-[136px]", "create-at", div("field flex shrink-0 items-center w-max min-w-full h-[23px] px-[3px] whitespace-nowrap").text(founded)))
                .child(wealth),
        )
        .child(link)
        .child(label("description"))
        .child(if is_read_only { description.read_only() } else { description })
        .child(label("share-server").class("disabled mt-[8px]"))
}

fn access(server: &Server) -> El {
    let option = |value: &'static str, key: &str| choice(server.visibility == value, t(key), move |app| change(app, |server| server.visibility = value));
    let hint = |key: &str| label(key).class("ml-[20px] text-text-popup-hint");
    div("setting-page pt-[10px] pr-[13px] pl-[15px]").child(title("access-permission")).child(
        div("setting-group pt-[33px]")
            .child(option("public", "public-server"))
            .child(option("private", "semi-public-server").class("mt-[32px]"))
            .child(hint("semi-public-server-description"))
            .child(option("invisible", "private-server").class("mt-[10px]"))
            .child(hint("private-server-description")),
    )
}

/// The members in `members`, or the moderators of `channel`; `key` names them in the title.
pub fn member_table(app: &App, window: &Window, table: &Table, key: &str, mut members: Vec<&Member>, channel: Option<Id>) -> El {
    let title = format!("{} ({})", t(key), members.len());
    members.retain(|member| table.is_wanted(app, window, &[&member.user.name, member.display_name()]));
    let members = table.sorted(window, members, |member, column| match column {
        1 => Value::Number(member.permission.into()),
        2 => Value::Number(member.contribution.into()),
        3 => Value::Number(member.joined_at),
        _ => Value::Text(member.user.name.clone()),
    });
    let rows = members.into_iter().map(|member| {
        let (id, level) = (member.user.id, member.permission.max(member.highest));
        let name = div("member")
            .class_if(member.nickname.is_some(), "highlight")
            .child(permission_icon(member.user.gender, member.permission))
            .child(div("min-w-0 truncate").text(member.display_name()));
        Row {
            key: format!("member-{id}"),
            cells: vec![
                (name, Some(member.display_name().to_owned())),
                cell(t(permission::key(member.permission)), true),
                cell(member.contribution.to_string(), false),
                cell(time::local_date(member.joined_at), false),
            ],
            menu: Box::new(move |app| member_menu(app, id, level, channel)),
        }
    });
    table.view(app, window, Some(title), None, None, rows.collect())
}

/// `level` is what the member may do there.
fn member_menu(app: &App, id: Id, level: u8, channel: Option<Id>) -> Vec<Item> {
    let own = channel.map_or_else(|| app.store.server_by_id(app.here()).map_or(0, |server| app.store.level_of(server)), |channel| app.store.level_in(channel));
    let is_self = id == app.store.user.id;
    let is_lower = level < own;
    let is_admin = own >= permission::SERVER_ADMIN;
    let is_member = level >= permission::MEMBER;
    let can_manage = !is_self && is_lower && is_member && own >= permission::CHANNEL_MOD;
    Items::default()
        .add_if(!is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if((is_self || is_admin && is_lower) && is_member, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(id))).icon("channel/icon_editGroupcard.png"))
        .add_if(!is_self && is_lower && is_admin, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add(separator())
        .add_some(member_management(app, id, level, channel).filter(|_| can_manage))
        .build()
}

fn blacklist(app: &App, window: &Window, blocked: Vec<&Member>) -> El {
    let account = div("disabled flex shrink-0 gap-[10px] items-center")
        .child(div("field flex-1 min-w-0 h-[24px]"))
        .child(div("button w-[44px] min-w-[44px] h-[24px] px-0").child(div("w-[16px] h-[16px] bg-[url('/block_icon.png')]")));
    let delete = div("button disabled min-w-[70px] h-[22px] px-[5px]").text(t("batch-delete"));
    div("setting-page p-0!")
        .child(
            div("popup-tabs shrink-0 h-[29px]")
                .child(div("popup-tab selected min-w-[120px]").text(t("block-permanent")))
                .child(div("popup-tab disabled min-w-[120px]").text(t("block-ip"))),
        )
        .child(
            div("flex flex-1 flex-col min-h-0 pt-[10px] pr-[16px] pb-[7px] pl-[17px]")
                .child(account)
                .child(div("shrink-0 h-px mt-[6px] mb-[7px] bg-setting-table-line"))
                .child(blocked_table(app, window, &BLOCKED_TABLE, blocked, |member| member.blocked_until, None, None, Some(delete))),
        )
}

/// People who may not come into the voice group or `channel`; `until` says how long.
#[allow(clippy::too_many_arguments)]
pub fn blocked_table(
    app: &App,
    window: &Window,
    table: &Table,
    mut members: Vec<&Member>,
    until: fn(&Member) -> Option<i64>,
    channel: Option<Id>,
    title: Option<String>,
    footer: Option<El>,
) -> El {
    members.retain(|member| table.is_wanted(app, window, &[&member.user.name, member.display_name()]));
    let members = table.sorted(window, members, |member, column| match column {
        0 => Value::Text(member.user.name.clone()),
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
            cells: vec![cell(member.display_name(), true), cell(end, true)],
            menu: Box::new(move |_| {
                Items::default()
                    .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                    .add(item("remove-from-blacklist", move |app, _| {
                        let popup = Popup::unblock_member(app, id, channel);
                        app.open(popup);
                    }))
                    .build()
            }),
        }
    });
    table.view(app, window, title, None, footer, rows.collect())
}

fn application_list(app: &App, window: &Window, server: Id) -> El {
    let table = &APPLICATION_TABLE;
    let all = app.store.applications_of(server);
    let shown = all.iter().filter(|application| table.is_wanted(app, window, &[&application.sender.name, &application.description])).collect();
    let shown = table.sorted(window, shown, |application, column| match column {
        0 => Value::Text(application.sender.name.clone()),
        1 => Value::Text(application.description.clone()),
        _ => Value::Number(application.at),
    });
    let rows = shown.into_iter().map(|application| {
        let id = application.sender.id;
        Row {
            key: format!("application-{id}"),
            cells: vec![cell(application.sender.name.clone(), true), cell(application.description.clone(), true), cell(time::local_date(application.at), false)],
            menu: Box::new(move |_| {
                Items::default()
                    .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                    .add(item("accept-application", move |app, _| app.store.answer_member(server, id, true)))
                    .add(item("deny-application", move |app, _| app.store.answer_member(server, id, false)))
                    .build()
            }),
        }
    });
    let setting = div("link-text leading-[15px] text-text-setting-link").text(t("apply-setting")).click(move |app, _| app.open(Popup::MemberApplicationSetting(server)));
    table.view(app, window, Some(format!("{} ({})", t("applicants"), all.len())), Some(setting), None, rows.collect())
}
