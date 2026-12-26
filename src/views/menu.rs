//! Floating parts of a window: context menus, the small pickers and the hover cards.

use std::rc::Rc;

use eframe::egui::{Rect, Vec2};

use super::{emoji, widgets};
use crate::{
    app::{App, Window},
    data::{Id, Member, Status, permission},
    dom::{Anchor, El, Event, div, image, txt},
    i18n::{t, tf},
};

type Action = Rc<dyn Fn(&mut App, &Event)>;

/// One line of a context menu. Labels are already translated.
#[derive(Clone, Default)]
pub struct Item {
    label: String,
    icon: &'static str,
    is_separator: bool,
    is_disabled: bool,
    submenu: Vec<Item>,
    action: Option<Action>,
}

pub fn item(key: &str, action: impl Fn(&mut App, &Event) + 'static) -> Item {
    Item { label: t(key), action: Some(Rc::new(action)), ..Default::default() }
}

/// An item whose label is a name that a user chose.
pub fn named(label: impl Into<String>, action: impl Fn(&mut App, &Event) + 'static) -> Item {
    Item { label: label.into(), action: Some(Rc::new(action)), ..Default::default() }
}

pub fn submenu(key: &str, items: Vec<Item>) -> Item {
    Item { label: t(key), icon: "ctrl/icon_submenu.svg", submenu: items, ..Default::default() }
}

pub fn separator() -> Item {
    Item { is_separator: true, ..Default::default() }
}

impl Item {
    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = name;
        self
    }

    pub fn checked(self, is_checked: bool) -> Self {
        if is_checked { self.icon("ctrl/icon_menu_checked.svg") } else { self }
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }
}

/// Builds a list of items; hidden ones are left out.
#[derive(Default)]
pub struct Items(Vec<Item>);

impl Items {
    pub fn add(self, item: Item) -> Self {
        self.add_if(true, item)
    }

    pub fn add_if(mut self, is_shown: bool, item: Item) -> Self {
        if is_shown {
            self.0.push(item);
        }
        self
    }

    /// The items without separators at the ends or next to each other.
    pub fn build(self) -> Vec<Item> {
        let mut result: Vec<Item> = Vec::new();
        for item in self.0 {
            if !item.is_separator || result.last().is_some_and(|last| !last.is_separator) {
                result.push(item);
            }
        }
        if result.last().is_some_and(|last| last.is_separator) {
            result.pop();
        }
        result
    }
}

/// What is open over a window. Pressing anywhere else closes it.
pub struct Menu {
    kind: Kind,
    anchor: Anchor,
}

enum Kind {
    Items(Vec<Item>),
    /// The menu of the microphone button.
    Mic(Vec<Item>),
    Status,
    Notifications,
    Emoji(emoji::Picker),
}

fn below(rect: Rect) -> Anchor {
    Anchor::At { pos: rect.left_bottom(), is_right: true, is_down: true }
}

fn above(rect: Rect) -> Anchor {
    Anchor::At { pos: rect.left_top(), is_right: true, is_down: false }
}

impl Menu {
    /// A context menu at the pointer.
    pub fn at_pointer(event: &Event, items: Vec<Item>) -> Self {
        Self { kind: Kind::Items(items), anchor: Anchor::At { pos: event.pos, is_right: true, is_down: true } }
    }

    /// A context menu over the pointer.
    pub fn over_pointer(event: &Event, items: Vec<Item>) -> Self {
        Self { kind: Kind::Items(items), anchor: Anchor::At { pos: event.pos, is_right: true, is_down: false } }
    }

    pub fn below(event: &Event, items: Vec<Item>) -> Self {
        Self { kind: Kind::Items(items), anchor: below(event.rect) }
    }

    /// Under the button, extending to the left.
    pub fn below_left(event: &Event, items: Vec<Item>) -> Self {
        let pos = event.rect.right_bottom() + Vec2::new(50.0, 0.0);
        Self { kind: Kind::Items(items), anchor: Anchor::At { pos, is_right: false, is_down: true } }
    }

    pub fn mic(event: &Event, items: Vec<Item>) -> Self {
        Self { kind: Kind::Mic(items), anchor: above(event.rect) }
    }

    pub fn status(event: &Event) -> Self {
        Self { kind: Kind::Status, anchor: below(event.rect) }
    }

    pub fn notifications(event: &Event) -> Self {
        Self { kind: Kind::Notifications, anchor: below(event.rect) }
    }

    pub fn emoji(event: &Event, is_above: bool, picker: emoji::Picker) -> Self {
        Self { kind: Kind::Emoji(picker), anchor: if is_above { above(event.rect) } else { below(event.rect) } }
    }

    pub fn emoji_mut(&mut self) -> Option<&mut emoji::Picker> {
        match &mut self.kind {
            Kind::Emoji(picker) => Some(picker),
            _ => None,
        }
    }

    pub fn view(&self, app: &App, window: &Window) -> El {
        match &self.kind {
            Kind::Items(items) => list(items, self.anchor, false),
            Kind::Mic(items) => mic_list(items),
            Kind::Status => status_list(),
            Kind::Notifications => notification_list(app),
            Kind::Emoji(picker) => picker.view(window),
        }
        .anchor(self.anchor)
        .outside(|app, _| app.win().menu = None)
    }
}

const SEPARATOR: &str = "block min-w-full min-h-px my-[2px] bg-[url('/ctrl/menu_spliter.svg')] bg-no-repeat bg-size-[100%_100%]";

fn run(action: Option<Action>) -> impl FnOnce(&mut App, &Event) {
    move |app, event| {
        app.win().menu = None;
        if let Some(action) = action {
            action(app, event);
        }
    }
}

fn list(items: &[Item], anchor: Anchor, is_submenu: bool) -> El {
    let is_right = !matches!(anchor, Anchor::At { is_right: false, .. } | Anchor::Beside { is_right: false });
    let classes = "fixed z-10000 flex-col justify-around overflow-hidden bg-background rounded-[3px] shadow-box-shadow min-w-max";
    div(classes).class(if is_submenu { "hidden group-hover:flex" } else { "flex" }).children(items.iter().map(|item| {
        if item.is_separator {
            return div(SEPARATOR);
        }
        let is_arrow = !item.submenu.is_empty();
        let row = div("group relative flex items-center justify-start w-full px-[30px] py-[5px] my-[2px] text-text-color-secondary whitespace-nowrap hover:bg-hover")
            .class_if(item.is_disabled, "disabled")
            .when(!item.icon.is_empty(), |el| {
                // The arrow of a submenu is at the side on which it opens.
                let place = match (is_arrow, is_right) {
                    (true, true) => "absolute right-[6px] w-[16px] h-[16px] bg-no-repeat bg-center",
                    (true, false) => "absolute left-[6px] w-[16px] h-[16px] bg-no-repeat bg-center transform-[rotate(180deg)]",
                    _ => "absolute left-[6px] w-[16px] h-[16px] bg-no-repeat bg-center",
                };
                el.child(div(place).bg_image(item.icon))
            })
            .child(txt(item.label.clone()));
        if is_arrow {
            let anchor = Anchor::Beside { is_right };
            row.child(list(&item.submenu, anchor, true).anchor(anchor)).click(|_, _| {})
        } else if item.is_disabled {
            row
        } else {
            row.click(run(item.action.clone()))
        }
    }))
}

fn mic_list(items: &[Item]) -> El {
    div("fixed z-10000 flex flex-col justify-around overflow-hidden bg-background rounded-[3px] shadow-box-shadow w-[154px]").children(items.iter().map(|item| {
        if item.is_separator {
            return div(SEPARATOR);
        }
        div("relative flex items-center justify-center w-full px-[30px] py-[8px] text-text-color-quaternary hover:text-text-color-secondary")
            .text(item.label.clone())
            .click(run(item.action.clone()))
    }))
}

fn status_list() -> El {
    div("fixed z-10000 flex flex-col items-center justify-between bg-background rounded-[3px] shadow-box-shadow").children(Status::CHOICES.into_iter().map(|status| {
        div("box-content flex flex-col items-center justify-center w-[13px] h-[13px] px-[5px] py-[3px] hover:bg-hover")
            .child(div("min-w-[13px] min-h-[13px] bg-[url('/user_state.svg')] bg-no-repeat").bg_pos(-13.0 * status.column(), 0.0))
            .click(move |app, _| {
                app.store.user.status = status;
                app.win().menu = None;
            })
    }))
}

fn notification_list(app: &App) -> El {
    let menu = div("fixed z-10000 flex flex-col justify-around min-w-[200px] overflow-hidden bg-background rounded-[3px] shadow-box-shadow");
    let applicants: Vec<&str> = app.store.friend_applications.iter().map(|a| a.sender.avatar.as_str()).collect();
    let servers: Vec<&str> = app.store.invitations.iter().filter_map(|i| app.store.server_by_id(i.server)).map(|s| s.avatar.as_str()).collect();
    if applicants.is_empty() && servers.is_empty() {
        return menu.child(div("relative flex w-full px-[30px] py-[6px] text-text-color rounded-[3px]").text(t("no-unread-notify")));
    }
    let group = |menu: El, key: &str, pictures: Vec<&str>, open: fn(&mut App)| {
        if pictures.is_empty() {
            return menu;
        }
        let rest = pictures.len().saturating_sub(3);
        menu.child(
            div("relative flex flex-col gap-[6px] items-start justify-center w-full px-[30px] py-[6px] text-text-color rounded-[3px] hover:cursor-pointer hover:bg-hover")
                .child(div("absolute left-[6px] w-[16px] h-[16px] bg-[url('/icon_notice_friend.svg')] bg-no-repeat bg-center"))
                .text(format!("{} ({})", t(key), pictures.len()))
                .click(move |app, _| {
                    app.win().menu = None;
                    open(app);
                }),
        )
        .child(
            div("flex flex-row gap-[5px] items-center justify-start w-full px-[30px] py-[3px]")
                .children(pictures.iter().take(3).map(|name| image(*name, "w-[32px] h-[32px]")))
                .when(rest > 0, |el| el.child(div("my-[5px]").text(format!("...({rest})")))),
        )
    };
    let menu = group(menu, "friend-verification", applicants, |app| app.open(crate::popups::Popup::FriendVerification));
    group(menu, "member-invitation", servers, |app| app.open(crate::popups::Popup::MemberInvitation))
}

/// What appears while the pointer rests on a member or a badge.
pub struct Card {
    kind: CardKind,
    anchor: Rect,
    since: f64,
    pub is_hovered: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum CardKind {
    Member(Id),
    Badge(Id, usize),
}

/// Seconds the pointer rests on something before its card opens.
const CARD_DELAY: f64 = 0.2;

/// Handler for `El::hover` that shows `kind` beside the element after a moment.
pub fn show_card(kind: CardKind) -> impl FnOnce(&mut App, &Event) {
    move |app, event| {
        let now = event.ctx.input(|i| i.time);
        let window = app.win();
        match &mut window.card {
            Some(card) if card.kind == kind => card.is_hovered = true,
            // A badge lies on the row of its member; the badge comes first.
            Some(card) if card.is_hovered => {}
            card => {
                *card = Some(Card { kind, anchor: event.rect, since: now, is_hovered: true });
                event.ctx.request_repaint_after(std::time::Duration::from_secs_f64(CARD_DELAY));
            }
        }
    }
}

impl Card {
    pub fn is_due(&self, now: f64) -> bool {
        now - self.since >= CARD_DELAY
    }

    pub fn view(&self, app: &App) -> Option<El> {
        if !self.is_due(app.now) {
            return None;
        }
        let kind = self.kind;
        let (card, pos) = match kind {
            CardKind::Member(id) => (member_card(app.store.member(id)?), self.anchor.right_top()),
            CardKind::Badge(id, index) => {
                let badge = app.store.user_by_id(id)?.badges.get(index)?.clone();
                (badge_card(badge.icon, badge.name, badge.description), self.anchor.left_bottom())
            }
        };
        Some(card.anchor(Anchor::At { pos, is_right: true, is_down: true }).hover(show_card(kind)))
    }
}

fn member_card(member: &Member) -> El {
    let user = &member.user;
    let has_vip = user.vip > 0;
    let boost = (1.0 + user.vip as f32 * 0.2).min(2.0);
    let percent = user.xp as f32 / user.required_xp as f32;
    div("fixed z-10000 flex flex-col w-[275px] h-[190px] bg-background bg-no-repeat bg-center bg-cover")
        // images: channel/ucard_vip*_bg.svg
        .bg_image(format!("channel/ucard_vip{}_bg.svg", user.vip.min(5)))
        .child(
            div("flex flex-1 flex-col justify-between h-[164px] px-[12px] pt-[11px] pb-[5px]")
                .child(
                    div("flex items-center justify-start w-full h-[98px]").child(image(user.avatar.clone(), "w-[98px] h-[98px]")).child(
                        div("flex flex-1 flex-col justify-between h-full pl-[10px] overflow-hidden")
                            .child(
                                div("flex flex-col gap-[5px]")
                                    .child(
                                        div("flex items-center justify-between")
                                            .child(div("truncate").class(if has_vip { "text-text-vip-name" } else { "text-text-username" }).text(user.name.clone()))
                                            .child(widgets::level_icon(user, false)),
                                    )
                                    .child(// images: channel/icon_vip*.gif
                                    div("vip-icon-big").bg_image(format!("channel/icon_vip{}.gif", user.vip.min(5))))
                                    .when(has_vip, |el| el.child(div("text-text-warning").text(tf("vip-upgrade-boost-message", &[&boost.to_string()])))),
                            )
                            .child(
                                div("flex flex-col")
                                    .child(div("text-text-color-quaternary").text(format!("{} {} ({}/{})", t("level"), user.level, user.xp, user.required_xp)))
                                    .child(
                                        div("h-[5px] bg-xp-bar-track border border-xp-bar-border rounded-[2.5px]")
                                            .child(div("h-full bg-xp-bar-fill rounded-[2px]").w_percent(percent)),
                                    ),
                            ),
                    ),
                )
                .child(
                    div("flex flex-col")
                        .child(div("flex items-center mb-[5px]").when(member.nickname.is_some(), |el| {
                            el.child(div("min-w-[16px] min-h-[16px] mr-[5px] bg-[url('/channel/groupcard.svg')] bg-no-repeat bg-contain"))
                                .child(div("truncate text-text-username").text(member.display_name()))
                        }))
                        .child(
                            div("flex items-center")
                                .child(
                                    div("flex items-center")
                                        .child(widgets::permission_icon(user.gender, member.permission))
                                        .child(div("text-text-permission").text(format!("[{}]", t(permission::key(member.permission))))),
                                )
                                .child(div("min-w-[2px] min-h-[12px] mx-[5px] bg-[url('/icon_v_split.svg')] bg-no-repeat"))
                                .child(
                                    div("flex items-center")
                                        .text(format!("{}:", t("contribution")))
                                        .child(div("text-text-color-quaternary").text(member.contribution.to_string())),
                                ),
                        ),
                ),
        )
        .child(div("flex items-center justify-start w-full h-[26px] px-[5px]").child(widgets::badge_list(user, 13)))
}

fn badge_card(icon: &str, name: &str, description: &str) -> El {
    div("fixed z-10000 flex flex-col gap-[10px] items-center w-[300px] min-h-[145px] p-[10px] bg-background-secondary border border-border")
        .child(
            div("flex flex-1 flex-row gap-[10px] items-start w-full")
                .child(
                    div("flex flex-col items-center max-w-[75px]")
                        .child(image(icon, "w-[64px] h-[64px]"))
                        .child(div("mt-[8px] text-text-vip-name").text(format!("[{}]", t("rare")))),
                )
                .child(
                    div("flex flex-col gap-[10px] items-start justify-start w-full h-full ml-[10px]")
                        .child(div("text-[14px] font-bold text-text-color-quaternary").text(t(&format!("badge:{name}"))))
                        .child(div("text-text-color-quaternary").text(t(&format!("badge:{description}")))),
                ),
        )
        .child(div("w-full text-text-color-quaternary").text(tf("show-to", &[&t("permanent")])))
}
