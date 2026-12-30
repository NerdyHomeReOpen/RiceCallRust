//! Floating parts of a window: context menus, the small pickers and the hover cards.

use std::rc::Rc;

use eframe::egui::{Context, Rect, Vec2};

use super::{emoji, widgets};
use crate::{
    app::App,
    clipboard,
    data::{Id, Member, Status, permission},
    dom::{Anchor, El, Event, TextCommand, TextMenu, div, image, txt},
    i18n::{t, tf},
    popups::Popup,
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

/// Copies the text that is selected in a list of messages; nothing without one.
pub fn copy_selected(app: &App, list: &str) -> Option<Item> {
    let text = app.window().dom.selected_in(list)?.to_owned();
    Some(item("copy", move |_, event| event.ctx.copy_text(text.clone())))
}

/// An item for something that does not exist yet: gray, and nothing happens.
pub fn planned(key: &str) -> Item {
    Item { label: t(key), is_disabled: true, ..Default::default() }
}

/// An item whose label is a name that a user chose.
pub fn named(label: impl Into<String>, action: impl Fn(&mut App, &Event) + 'static) -> Item {
    Item { label: label.into(), action: Some(Rc::new(action)), ..Default::default() }
}

pub fn submenu(key: &str, items: Vec<Item>) -> Item {
    Item { label: t(key), submenu: items, ..Default::default() }
}

pub fn separator() -> Item {
    Item { is_separator: true, ..Default::default() }
}

impl Item {
    /// What the item says, with a `*` when it is gray, or `-` for a line between items.
    #[cfg(test)]
    pub fn shown(&self) -> String {
        if self.is_separator { "-".into() } else { format!("{}{}", self.label, if self.is_disabled { "*" } else { "" }) }
    }

    #[cfg(test)]
    pub fn run(&self, app: &mut App, event: &Event) {
        self.action.clone().expect("something to do")(app, event);
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = name;
        self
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

    pub fn add_some(self, item: Option<Item>) -> Self {
        match item {
            Some(item) => self.add(item),
            None => self,
        }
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
    submenu: Submenu,
    /// The pointer is on an entry in this frame.
    is_pointed: bool,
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
    fn new(kind: Kind, anchor: Anchor) -> Self {
        Self { kind, anchor, submenu: Submenu::default(), is_pointed: false }
    }

    /// Runs after the handlers of a frame: a submenu closes a moment after the pointer left its menu.
    pub fn settle(&mut self, ctx: &Context, now: f64) {
        if !std::mem::take(&mut self.is_pointed) {
            self.submenu.point(None, now);
        }
        if let Some((_, at)) = self.submenu.next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(0.01)));
        }
    }

    /// A context menu at the pointer.
    pub fn at_pointer(event: &Event, items: Vec<Item>) -> Self {
        Self::new(Kind::Items(items), Anchor::At { pos: event.pos, is_right: true, is_down: true })
    }

    /// The menu of a text field.
    pub fn text_field(event: &Event, field: TextMenu) -> Self {
        let edit = |key: &str, command: TextCommand, is_possible: bool| {
            let field = field.key.clone();
            item(key, move |app, _| app.inputs.edit(&field, command)).disabled(!is_possible)
        };
        let items = Items::default()
            .add(edit("cut", TextCommand::Cut, field.can_copy))
            .add(edit("copy", TextCommand::Copy, field.can_copy))
            .add(edit("paste", TextCommand::Paste, clipboard::has_text()))
            .add(edit("delete", TextCommand::Delete, field.has_selection))
            .add(edit("select-all", TextCommand::SelectAll, true));
        Self::at_pointer(event, items.build())
    }

    pub fn below(event: &Event, items: Vec<Item>) -> Self {
        Self::new(Kind::Items(items), below(event.rect))
    }

    /// Under the button, extending to the left.
    pub fn below_left(event: &Event, items: Vec<Item>) -> Self {
        let pos = event.rect.right_bottom() + Vec2::new(50.0, 0.0);
        Self::new(Kind::Items(items), Anchor::At { pos, is_right: false, is_down: true })
    }

    pub fn mic(event: &Event, items: Vec<Item>) -> Self {
        const SHADOW: f32 = 8.0;
        Self::new(Kind::Mic(items), above(event.rect.translate(Vec2::new(-SHADOW, 0.0))))
    }

    pub fn status(event: &Event) -> Self {
        Self::new(Kind::Status, below(event.rect))
    }

    pub fn notifications(event: &Event) -> Self {
        Self::new(Kind::Notifications, below(event.rect))
    }

    pub fn emoji(event: &Event, is_above: bool, picker: emoji::Picker) -> Self {
        const GAP: f32 = 6.0;
        let button = event.rect.expand2(Vec2::new(0.0, GAP));
        Self::new(Kind::Emoji(picker), if is_above { above(button) } else { below(button) })
    }

    pub fn emoji_mut(&mut self) -> Option<&mut emoji::Picker> {
        match &mut self.kind {
            Kind::Emoji(picker) => Some(picker),
            _ => None,
        }
    }

    pub fn view(&self, app: &App) -> El {
        match &self.kind {
            Kind::Items(items) => list(items, Some(&self.submenu)),
            Kind::Mic(items) => mic_list(items),
            Kind::Status => status_list(),
            Kind::Notifications => notification_list(app),
            Kind::Emoji(picker) => picker.view(app),
        }
        .anchor(self.anchor)
        .outside(|app, _| app.win().menu = None)
    }
}

fn run(action: Option<Action>) -> impl FnOnce(&mut App, &Event) {
    move |app, event| {
        app.win().menu = None;
        if let Some(action) = action {
            action(app, event);
        }
    }
}

/// Handler of an entry: it opens its submenu, or closes another one.
fn point(entry: Option<usize>) -> impl FnOnce(&mut App, &Event) {
    move |app, event| {
        if let Some(menu) = &mut app.win().menu {
            let old = menu.submenu.open;
            menu.submenu.point(entry, event.ctx.input(|i| i.time));
            menu.is_pointed = true;
            if menu.submenu.open != old {
                event.ctx.request_repaint();
            }
        }
    }
}

/// A context menu. `submenu` tells which of its entries shows a submenu; the submenus have none of their own.
fn list(items: &[Item], submenu: Option<&Submenu>) -> El {
    div("floating menu-box fixed z-10000 flex flex-col justify-around overflow-hidden rounded-[3px] min-w-max").children(items.iter().enumerate().map(|(index, item)| {
        if item.is_separator {
            return div("menu-separator");
        }
        let has_submenu = !item.submenu.is_empty();
        let dim = if item.is_disabled { "opacity-50" } else { "" };
        div("menu-item relative flex items-center justify-start w-full h-[26px] pr-[30px] pl-[31px] whitespace-nowrap")
            .class_if(item.is_disabled, "disabled")
            .when(!item.icon.is_empty(), |el| el.child(div("absolute left-[6px] w-[20px] h-[16px] bg-no-repeat bg-center bg-auto").class(dim).bg_image(item.icon)))
            .child(txt(item.label.clone()))
            .when(has_submenu, |el| el.child(div("absolute right-[11px] w-[6px] h-[10px] bg-[url('/ctrl/icon_submenu.png')]").class(dim)))
            .when(submenu.is_some_and(|submenu| submenu.open == Some(index)), |el| el.child(list(&item.submenu, None).anchor(Anchor::Submenu)))
            .when(submenu.is_some(), |el| el.hover(point(has_submenu.then_some(index))))
            .when(!item.is_disabled, |el| if has_submenu { el.click(|_, _| {}) } else { el.click(run(item.action.clone())) })
    }))
}

fn mic_list(items: &[Item]) -> El {
    div("mic-menu-box fixed z-10000 flex flex-col").children(items.iter().map(|item| {
        if item.is_separator {
            return div("mic-menu-separator");
        }
        div("relative flex items-center justify-center w-full min-h-[35px] px-[10px] text-[14px] font-bold text-center text-text-color-quinary hover:text-text-color-secondary")
            .class_if(item.is_disabled, "disabled")
            .text(item.label.clone())
            .when(!item.is_disabled, |el| el.click(run(item.action.clone())))
    }))
}

fn status_list() -> El {
    // Narrower than the two sides of the frame, so the column of the icons is left out.
    let classes = "floating menu-box fixed z-10000 flex flex-col items-center justify-between w-fit h-fit overflow-hidden rounded-[3px] before:frame-[ctrl/menu_bg.png,5_fill]!";
    div(classes).children(Status::CHOICES.into_iter().map(|status| {
        div("menu-item box-content flex flex-col items-center justify-center w-[13px] h-[13px] px-[5px] py-[3px]")
            .child(div("min-w-[13px] min-h-[13px] bg-[url('/user_state.png')] bg-no-repeat").bg_pos(-13.0 * status.column(), 0.0))
            .click(move |app, _| {
                app.choose_status(status);
                app.win().menu = None;
            })
    }))
}

fn notification_list(app: &App) -> El {
    const MOST_PICTURES: usize = 3;
    let applicants: Vec<&str> = app.store.friend_applications.iter().map(|a| a.sender.avatar.as_str()).collect();
    let servers: Vec<&str> = app.store.invitations.iter().filter_map(|i| app.store.server_by_id(i.server)).map(|s| s.avatar.as_str()).collect();
    let menu = div("floating notice-menu");
    if applicants.is_empty() && servers.is_empty() {
        // Without a kind it only says that there is nothing.
        return menu.child(div("flex items-center h-[46px] px-[9px]").text(t("no-unread-notify")));
    }
    let group = |key: &str, pictures: Vec<&str>, open: Popup| {
        div("group cursor-pointer")
            .child(
                div("notice-title friend")
                    .child(div("flex-1 min-w-0 truncate").text(format!("{} ({})", t(key), pictures.len())))
                    .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/icon_notice_nore.png')]")),
            )
            .child(
                div("flex gap-[5px] items-center h-[48px] pb-[10px] pl-[34px]")
                    .children(pictures.iter().take(MOST_PICTURES).map(|name| image(*name, "w-[32px] h-[32px] border border-request-avatar-border")))
                    .when(pictures.len() > MOST_PICTURES, |el| el.child(txt(format!("...({})", pictures.len() - MOST_PICTURES)))),
            )
            .click(move |app, _| {
                app.win().menu = None;
                app.open(open);
            })
    };
    menu.when(!applicants.is_empty(), |el| el.child(group("friend-verification", applicants, Popup::FriendVerification)))
        .when(!servers.is_empty(), |el| el.child(group("member-invitation", servers, Popup::MemberInvitation)))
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
                (badge_card(&badge), self.anchor.left_bottom())
            }
        };
        Some(card.anchor(Anchor::At { pos, is_right: true, is_down: true }).hover(show_card(kind)))
    }
}

fn member_card(member: &Member) -> El {
    let user = &member.user;
    let role = format!("[{}]", t(permission::key(member.permission)));
    if user.vip > 0 {
        return vip_card(member, &role);
    }
    div("fixed z-10000 flex flex-col w-[275px] h-[190px] pt-[11px] overflow-hidden bg-user-card-background border border-tinted-user-card-border rounded-[3px]")
        .child(
            div("flex shrink-0 gap-[5px] items-start h-[85px] px-[10px]")
                .child(image(user.avatar.clone(), "shrink-0 box-border w-[72px] h-[72px] p-px user-card-avatar"))
                .child(
                    div("shrink-0 w-[157px] pl-[5px] leading-[16px]")
                        .child(div("h-[20px] truncate text-user-card-name").text(user.name.clone()))
                        .child(div("line-clamp-3 text-user-card-note").text(user.signature.clone())),
                )
                .child(widgets::level_icon(user, true)),
        )
        .child(div("shrink-0 h-px mx-[5px] bg-popup-line"))
        .child(
            div("shrink-0 h-[65px] px-[10px] pt-[5px]")
                .when(member.nickname.is_some(), |el| {
                    el.child(
                        div("flex gap-[5px] items-start h-[20px] leading-[16px]")
                            .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/groupcard.png')] bg-no-repeat bg-center"))
                            .child(div("truncate text-user-card-name").text(member.display_name())),
                    )
                })
                .child(
                    div("flex gap-[5px] items-center h-[20px]")
                        .child(widgets::permission_icon(user.gender, member.permission).class("shrink-0 mr-[2px]"))
                        .child(div("truncate text-user-card-role").text(role)),
                )
                .child(
                    div("flex items-center h-[20px]")
                        .child(div("").text(format!("{}:", t("card-contribution"))))
                        .child(div("text-user-card-note").text(member.contribution.to_string())),
                ),
        )
        .child(div("shrink-0 h-[26px] p-[5px] bg-tinted-user-card-badges").child(widgets::badge_list(user, 12).class("gap-[5px]")))
}

fn vip_card(member: &Member, role: &str) -> El {
    let user = &member.user;
    let boost = (1.0 + user.vip as f32 * 0.2).min(2.0);
    div("fixed z-10000 flex flex-col w-[275px] h-[190px] bg-background bg-no-repeat bg-center bg-cover")
        // images: channel/ucard_vip*_bg.png
        .bg_image(format!("channel/ucard_vip{}_bg.png", user.vip.min(5)))
        .child(
            div("flex flex-1 flex-col justify-between h-[164px] px-[12px] pt-[11px] pb-[5px]")
                .child(
                    div("flex items-center justify-start w-full h-[98px]").child(image(user.avatar.clone(), "w-[98px] h-[98px]")).child(
                        div("flex flex-1 flex-col justify-between h-full pl-[10px] overflow-hidden")
                            .child(
                                div("flex flex-col gap-[5px]")
                                    .child(
                                        div("flex items-center justify-between")
                                            .child(div("truncate text-text-vip-name").text(user.name.clone()))
                                            .child(widgets::level_icon(user, false)),
                                    )
                                    // images: channel/icon_vip*.gif
                                    .child(div("vip-icon-big").bg_image(format!("channel/icon_vip{}.gif", user.vip.min(5))))
                                    .child(div("text-text-warning").text(tf("vip-upgrade-boost-message", &[&boost.to_string()]))),
                            )
                            .child(
                                div("flex flex-col")
                                    .child(div("text-text-color-quaternary").text(format!("{} {} ({}/{})", t("level"), user.level, user.xp, user.required_xp)))
                                    .child(
                                        div("h-[5px] bg-xp-bar-track border border-xp-bar-border rounded-[2.5px]")
                                            .child(div("h-full bg-xp-bar-fill rounded-[2px]").w_share(user.xp as f32 / user.required_xp as f32)),
                                    ),
                            ),
                    ),
                )
                .child(
                    div("flex flex-col")
                        .child(div("flex items-center mb-[5px]").when(member.nickname.is_some(), |el| {
                            el.child(div("min-w-[16px] min-h-[16px] mr-[5px] bg-[url('/channel/groupcard.png')] bg-no-repeat bg-contain"))
                                .child(div("truncate text-text-username").text(member.display_name()))
                        }))
                        .child(
                            div("flex items-center")
                                .child(
                                    div("flex items-center")
                                        .child(widgets::permission_icon(user.gender, member.permission))
                                        .child(div("text-text-permission").text(role)),
                                )
                                .child(div("min-w-[2px] min-h-[12px] mx-[5px] bg-[url('/icon_v_split.png')] bg-no-repeat"))
                                .child(
                                    div("flex items-center")
                                        .child(div("").text(format!("{}:", t("card-contribution"))))
                                        .child(div("text-text-color-quaternary").text(member.contribution.to_string())),
                                ),
                        ),
                ),
        )
        .child(div("flex items-center justify-start w-full h-[26px] px-[5px]").child(widgets::badge_list(user, 13)))
}

fn badge_card(badge: &crate::data::Badge) -> El {
    let description = t(&format!("badge:{}", badge.description)).replace("{{nickname}}", &badge.nickname);
    let until = badge.shown_until.map_or_else(|| t("permanent"), crate::data::time::local_date);
    div("fixed z-10000 flex flex-col gap-[3px] w-[275px] min-h-[135px] px-[10px] pt-[5px] leading-[16px] bg-user-card-background border border-tinted-user-card-border rounded-[3px]")
        .child(
            div("flex shrink-0 gap-[10px] min-h-[100px]")
                .child(
                    div("flex shrink-0 flex-col gap-[4px] items-center w-[64px] pt-[5px]")
                        .child(image(badge.icon.clone(), "w-[64px] h-[64px]"))
                        .child(div("leading-[20px] whitespace-nowrap text-text-vip-name").text(format!("[{}]", t("rare")))),
                )
                .child(
                    div("flex-1 min-w-0 pt-[3px]")
                        .child(div("mb-[2px] truncate text-[14px] font-bold leading-[20px] text-badge-card-title").text(t(&format!("badge:{}", badge.name))))
                        .child(div("text-user-card-note").text(description)),
                ),
        )
        .child(div("h-[20px] leading-[20px] truncate text-user-card-note").text(tf("show-to", &[&until])))
}

/// Which entry of a menu shows its submenu.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Submenu {
    open: Option<usize>,
    /// The entry the pointer went to, and when that counts.
    next: Option<(Option<usize>, f64)>,
}

impl Submenu {
    /// The pointer is on this entry with a submenu, or on none. An open submenu waits before it changes, so the pointer can cross other entries on its way to it.
    fn point(&mut self, entry: Option<usize>, now: f64) {
        const DELAY: f64 = 0.3;
        if entry == self.open {
            self.next = None;
        } else if self.open.is_none() {
            *self = Self { open: entry, next: None };
        } else {
            match self.next {
                Some((next, at)) if next == entry && now >= at => *self = Self { open: entry, next: None },
                Some((next, _)) if next == entry => {}
                _ => self.next = Some((entry, now + DELAY)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_submenu_opens_at_once_and_waits_before_it_changes() {
        let mut submenu = Submenu::default();
        submenu.point(Some(3), 1.0);
        assert_eq!(submenu.open, Some(3));
        // On its way to the submenu the pointer crosses other entries.
        submenu.point(Some(4), 1.1);
        submenu.point(None, 1.2);
        submenu.point(Some(3), 1.3);
        assert_eq!((submenu.open, submenu.next), (Some(3), None));

        submenu.point(Some(4), 2.0);
        submenu.point(Some(4), 2.29);
        assert_eq!(submenu.open, Some(3));
        submenu.point(Some(4), 2.31);
        assert_eq!(submenu.open, Some(4));
        submenu.point(None, 3.0);
        submenu.point(None, 3.31);
        assert_eq!(submenu.open, None);
    }
}
