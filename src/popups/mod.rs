//! The popups. Each one is a window of its own, like in the App.

mod about;
mod change_theme;
mod channel_event;
mod channel_order;
mod channel_setting;
mod chat_history;
mod create_server;
mod diagnosis;
mod direct_message;
mod editor;
mod forms;
pub mod image_cropper;
mod parts;
mod requests;
mod server_setting;
mod system_setting;
mod user_info;

use std::rc::Rc;

use eframe::egui::{Context, Vec2, vec2};

use crate::{
    app::{App, Window, close},
    data::{Id, Member},
    dom::{El, Event, div},
    i18n::{t, tf},
    views::{self, markdown},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DialogKind {
    Alert,
    Error,
    Warning,
    Info,
    Success,
}

#[derive(Clone)]
pub struct Dialog {
    kind: DialogKind,
    text: String,
    on_submit: Option<Rc<dyn Fn(&mut App)>>,
}

impl PartialEq for Dialog {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.text == other.text
    }
}

/// What a popup shows. The number is the user, voice group, channel or friend group it is about.
#[derive(Clone, PartialEq)]
pub enum Popup {
    AboutUs,
    AppUpdate,
    ApplyFriend(Id),
    ApplyMember(Id),
    ApproveFriend(Id),
    BlockMember(Id),
    ChangeTheme,
    ChannelEvent,
    ChannelPassword(Id),
    ChannelSetting(Id),
    ChatHistory(Id),
    CreateChannel(Option<Id>),
    CreateFriendGroup,
    CreateServer,
    Dialog(Dialog),
    DirectMessage(Id),
    EditChannelName(Id),
    EditChannelOrder,
    EditFriendGroupName(Id),
    EditFriendNote(Id),
    EditNickname(Id),
    FriendVerification,
    ImageCropper(image_cropper::Source),
    InviteFriend(Id),
    InviteMember(Id),
    KickFromChannel(Id),
    KickFromServer(Id),
    MemberApplicationSetting(Id),
    MemberInvitation,
    NetworkDiagnosis,
    RtcDisconnect,
    SearchUser,
    ServerAnnouncement,
    ServerApp,
    ServerBroadcast(Id),
    ServerSetting(Id),
    SystemSetting,
    UserInfo(Id),
}

impl Popup {
    pub fn dialog(kind: DialogKind, text: impl Into<String>) -> Self {
        Self::Dialog(Dialog { kind, text: text.into(), on_submit: None })
    }

    /// Asks before something is done.
    pub fn confirm(text: impl Into<String>, on_submit: impl Fn(&mut App) + 'static) -> Self {
        Self::Dialog(Dialog { kind: DialogKind::Alert, text: text.into(), on_submit: Some(Rc::new(on_submit)) })
    }

    pub fn terminate_self(server: Id) -> Self {
        Self::confirm(tf("confirm-terminate-membership", &[&t("self")]), move |app| {
            if let Some(server) = app.store.servers.iter_mut().find(|item| item.id == server) {
                server.permission = crate::data::permission::GUEST;
            }
        })
    }

    pub fn terminate_member(app: &App, id: Id) -> Self {
        let name = app.store.member(id).map(|member| member.display_name().to_owned()).unwrap_or_default();
        Self::confirm(tf("confirm-terminate-membership", &[&name]), move |app| {
            if let Some(member) = app.store.member_mut(id) {
                member.permission = crate::data::permission::GUEST;
                member.nickname = None;
            }
        })
    }

    pub fn delete_friend_group(app: &App, id: Id) -> Self {
        let name = app.store.friend_groups.iter().find(|group| group.id == id).map(|group| group.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-delete-friend-group", &[&name]), move |app| {
            app.store.friend_groups.retain(|group| group.id != id);
            for friend in app.store.friends.iter_mut().filter(|friend| friend.group == Some(id)) {
                friend.group = None;
            }
        })
    }

    pub fn delete_friend(app: &App, id: Id) -> Self {
        let name = app.store.user_by_id(id).map(|user| user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-delete-friend", &[&name]), move |app| app.store.friends.retain(|friend| friend.user.id != id))
    }

    /// Blocks a user, or ends the block.
    pub fn block_user(app: &App, id: Id) -> Self {
        let name = app.store.user_by_id(id).map(|user| user.name.clone()).unwrap_or_default();
        let is_blocked = app.store.friend(id).is_some_and(|friend| friend.is_blocked);
        Self::confirm(tf(if is_blocked { "confirm-unblock-user" } else { "confirm-block-user" }, &[&name]), move |app| {
            if let Some(friend) = app.store.friend_mut(id) {
                friend.is_blocked = !is_blocked;
            }
        })
    }

    /// Lets a member back into the voice group or the channel.
    pub fn unblock_member(app: &App, id: Id, unblock: fn(&mut Member)) -> Self {
        let name = app.store.member(id).map(|member| member.user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-unblock-user", &[&name]), move |app| {
            if let Some(member) = app.store.member_mut(id) {
                unblock(member);
            }
        })
    }

    pub fn delete_channel(app: &App, id: Id) -> Self {
        let name = app.store.channel_by_id(id).map(views::channel_name).unwrap_or_default();
        Self::confirm(tf("confirm-delete-channel", &[&name]), move |app| app.store.delete_channel(id))
    }

    /// Name in the App, window size and key of the title.
    fn config(&self) -> (&'static str, Vec2, &'static str) {
        match self {
            Self::AboutUs => ("aboutUs", vec2(500.0, 750.0), "about-ricecall"),
            Self::AppUpdate => ("appUpdate", vec2(380.0, 200.0), "app-update-title"),
            Self::ApplyFriend(_) => ("applyFriend", vec2(490.0, 375.0), "apply-friend"),
            Self::ApplyMember(_) => ("applyMember", vec2(490.0, 300.0), "apply-member"),
            Self::ApproveFriend(_) => ("approveFriend", vec2(400.0, 250.0), "approve-friend"),
            Self::BlockMember(_) => ("blockMember", vec2(400.0, 250.0), "block"),
            Self::ChangeTheme => ("changeTheme", vec2(480.0, 335.0), "change-theme"),
            Self::ChannelEvent => ("channelEvent", vec2(500.0, 400.0), "channel-event"),
            Self::ChannelPassword(_) => ("channelPassword", vec2(380.0, 200.0), "please-enter-the-channel-password"),
            Self::ChannelSetting(_) => ("channelSetting", vec2(600.0, 520.0), "edit-channel"),
            Self::ChatHistory(_) => ("chatHistory", vec2(714.0, 547.0), "message-history"),
            Self::CreateChannel(_) => ("createChannel", vec2(380.0, 200.0), "create-channel"),
            Self::CreateFriendGroup => ("createFriendGroup", vec2(380.0, 200.0), "create-friend-group"),
            Self::CreateServer => ("createServer", vec2(478.0, 436.0), "create-server"),
            Self::Dialog(dialog) => (
                "dialog",
                vec2(380.0, 200.0),
                match dialog.kind {
                    DialogKind::Alert => "alert",
                    DialogKind::Error => "error",
                    DialogKind::Warning => "warning",
                    DialogKind::Info => "info",
                    DialogKind::Success => "success",
                },
            ),
            Self::DirectMessage(_) => ("directMessage", vec2(650.0, 550.0), "direct-message"),
            Self::EditChannelName(_) => ("editChannelName", vec2(380.0, 200.0), "edit-channel-name"),
            Self::EditChannelOrder => ("editChannelOrder", vec2(500.0, 550.0), "edit-channel-order"),
            Self::EditFriendGroupName(_) => ("editFriendGroupName", vec2(380.0, 200.0), "edit-friend-group-name"),
            Self::EditFriendNote(_) => ("editFriendNote", vec2(380.0, 200.0), "edit-friend-note"),
            Self::EditNickname(_) => ("editNickname", vec2(380.0, 200.0), "edit-nickname"),
            Self::FriendVerification => ("friendVerification", vec2(500.0, 550.0), "friend-verification"),
            Self::ImageCropper(_) => ("imageCropper", vec2(610.0, 520.0), "image-cropper"),
            Self::InviteFriend(_) => ("inviteFriend", vec2(490.0, 375.0), "invite-friend"),
            Self::InviteMember(_) => ("inviteMember", vec2(490.0, 300.0), "invite-member"),
            Self::KickFromChannel(_) => ("kickMemberFromChannel", vec2(400.0, 250.0), "kick-channel"),
            Self::KickFromServer(_) => ("kickMemberFromServer", vec2(400.0, 250.0), "kick-server"),
            Self::MemberApplicationSetting(_) => ("memberApplicationSetting", vec2(380.0, 220.0), "member-application-setting"),
            Self::MemberInvitation => ("memberInvitation", vec2(500.0, 550.0), "member-invitation"),
            Self::NetworkDiagnosis => ("networkDiagnosis", vec2(400.0, 500.0), "network-diagnosis"),
            Self::RtcDisconnect => ("rtcDisconnect", vec2(380.0, 200.0), "rtc-disconnect"),
            Self::SearchUser => ("searchUser", vec2(380.0, 200.0), "search-user"),
            Self::ServerAnnouncement => ("serverAnnouncement", vec2(500.0, 400.0), "server-announcement"),
            Self::ServerApp => ("serverApp", vec2(320.0, 150.0), "server-application"),
            Self::ServerBroadcast(_) => ("serverBroadcast", vec2(450.0, 300.0), "server-broadcast"),
            Self::ServerSetting(_) => ("serverSetting", vec2(600.0, 520.0), "server-setting"),
            Self::SystemSetting => ("systemSetting", vec2(600.0, 520.0), "system-setting"),
            Self::UserInfo(_) => ("userInfo", vec2(440.0, 630.0), "user-info"),
        }
    }

    /// Every popup with something to show, for the screenshot mode.
    fn samples(app: &App) -> Vec<Self> {
        let friend = app.store.friends[0].user.id;
        let member = app.store.members.iter().map(|member| member.user.id).find(|id| *id != app.store.user.id).unwrap_or(friend);
        let channel = app.store.channel;
        let group = app.store.friend_groups[0].id;
        let applicant = app.store.friend_applications.first().map_or(friend, |application| application.sender.id);
        vec![
            Self::AboutUs,
            Self::AppUpdate,
            Self::ApplyFriend(applicant),
            Self::ApplyMember(1),
            Self::ApproveFriend(applicant),
            Self::BlockMember(member),
            Self::ChangeTheme,
            Self::ChannelEvent,
            Self::ChannelPassword(channel),
            Self::ChannelSetting(channel),
            Self::ChatHistory(friend),
            Self::CreateChannel(None),
            Self::CreateFriendGroup,
            Self::CreateServer,
            Self::DirectMessage(friend),
            Self::EditChannelName(channel),
            Self::EditChannelOrder,
            Self::EditFriendGroupName(group),
            Self::EditFriendNote(friend),
            Self::EditNickname(member),
            Self::FriendVerification,
            Self::ImageCropper(image_cropper::sample()),
            Self::InviteFriend(1),
            Self::InviteMember(member),
            Self::KickFromChannel(member),
            Self::KickFromServer(member),
            Self::MemberApplicationSetting(1),
            Self::MemberInvitation,
            Self::NetworkDiagnosis,
            Self::RtcDisconnect,
            Self::SearchUser,
            Self::ServerAnnouncement,
            Self::ServerApp,
            Self::ServerBroadcast(channel),
            Self::ServerSetting(1),
            Self::SystemSetting,
            Self::UserInfo(friend),
        ]
    }

    pub fn by_name(name: &str, app: &App) -> Option<Self> {
        Self::samples(app).into_iter().find(|popup| popup.config().0 == name)
    }

    pub fn names(app: &App) -> Vec<&'static str> {
        Self::samples(app).iter().map(|popup| popup.config().0).collect()
    }

    pub fn is_same(&self, other: &Self) -> bool {
        self == other
    }

    pub fn size(&self) -> Vec2 {
        self.config().1
    }

    pub fn is_resizable(&self) -> bool {
        matches!(self, Self::DirectMessage(_))
    }

    pub fn title(&self, app: &App) -> String {
        let key = self.config().2;
        match self {
            Self::DirectMessage(id) | Self::UserInfo(id) => app.store.user_by_id(*id).map(|user| user.name.clone()),
            Self::ServerSetting(id) => app.store.server_by_id(*id).map(|server| server.name.clone()),
            Self::ChannelSetting(id) => app.store.channel_by_id(*id).map(views::channel_name),
            _ => None,
        }
        .unwrap_or_else(|| t(key))
    }

    /// Fills the text fields before the popup is seen for the first time.
    pub fn prepare(&self, app: &mut App, window: &mut Window) {
        match self {
            Self::ChatHistory(id) => chat_history::prepare(window, *id),
            Self::EditChannelOrder => channel_order::prepare(app, window),
            Self::ImageCropper(source) => image_cropper::prepare(window, source),
            Self::ChannelSetting(id) => channel_setting::prepare(app, window, *id),
            Self::ServerSetting(id) => server_setting::prepare(app, window, *id),
            Self::SystemSetting => system_setting::prepare(app, window),
            _ => forms::prepare(self, app, window),
        }
    }

    pub fn view(&self, app: &App, window: &Window) -> El {
        let frame = div("relative flex flex-col w-full h-full bg-background overflow-hidden");
        let is_frameless = matches!(self, Self::ServerAnnouncement | Self::UserInfo(_));
        frame.when(!is_frameless, |el| el.child(self.header(app))).child(self.content(app, window))
    }

    fn header(&self, app: &App) -> El {
        let button = |classes: &'static str, act: fn(&mut App, &Event)| div(classes).click(act);
        let is_message = matches!(self, Self::DirectMessage(_));
        views::title_bar("min-h-[30px]")
            .child(
                div("flex flex-row flex-1 min-w-0 gap-[5px] items-center px-[10px]")
                    .child(div("min-w-[18px] min-h-[18px] bg-[url('/rc_logo_small.svg')] bg-no-repeat bg-center"))
                    .child(div("truncate text-[13px]").text(self.title(app))),
            )
            .child(
                div("flex gap-[5px] items-center justify-end min-w-fit mr-[10px]")
                    .when(is_message, |el| el.child(button(views::MINIMIZE, views::minimize)).child(button(views::MAXIMIZE, views::toggle_maximized)))
                    .when(!matches!(self, Self::AppUpdate), |el| el.child(button(views::CLOSE, close))),
            )
    }

    fn content(&self, app: &App, window: &Window) -> El {
        match self {
            Self::AboutUs => about::view(app, window),
            Self::ChangeTheme => change_theme::view(app, window),
            Self::ChannelEvent => channel_event::view(app, window),
            Self::ChatHistory(_) => chat_history::view(app, window),
            Self::CreateServer => create_server::view(app, window),
            Self::Dialog(dialog) => dialog_view(dialog),
            Self::EditChannelOrder => channel_order::view(app, window),
            Self::FriendVerification => requests::friends(app),
            Self::ImageCropper(source) => image_cropper::view(window, source),
            Self::MemberInvitation => requests::invitations(app),
            Self::NetworkDiagnosis => diagnosis::view(app, window),
            Self::ChannelSetting(_) => channel_setting::view(app, window),
            Self::ServerSetting(_) => server_setting::view(app, window),
            Self::SystemSetting => system_setting::view(app, window),
            Self::DirectMessage(id) => direct_message::view(app, window, *id),
            Self::UserInfo(id) => user_info::view(app, window, *id),
            _ => forms::view(self, app, window).unwrap_or_else(|| wrapper(div("dialog-content").text(self.config().0), vec![button("close", close)])),
        }
    }
}

/// Lets the window that waits for a hot key see the keyboard.
pub fn listen(app: &mut App, ctx: &Context) {
    system_setting::listen(app, ctx);
}

/// `.popup-wrapper` with its body and the buttons at the bottom.
fn wrapper(body: El, buttons: Vec<El>) -> El {
    div("popup-wrapper").child(div("popup-body").child(body)).child(div("popup-footer").children(buttons))
}

fn button(label: &str, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    div("button").text(t(label)).click(act)
}

/// A button that does nothing while `is_enabled` is false.
fn button_if(is_enabled: bool, label: &str, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    if is_enabled { button(label, act) } else { div("button disabled").text(t(label)) }
}

fn dialog_icon(kind: DialogKind) -> El {
    div("dialog-icon").bg_image(match kind {
        DialogKind::Alert => "pic_alert.svg",
        DialogKind::Success => "pic_ok.svg",
        DialogKind::Error => "pic_error.svg",
        DialogKind::Warning => "pic_warning.svg",
        DialogKind::Info => "pic_information.svg",
    })
}

fn dialog_view(dialog: &Dialog) -> El {
    let text = if dialog.text.starts_with("message:") { t(&dialog.text) } else { dialog.text.clone() };
    let submit = dialog.on_submit.clone();
    wrapper(
        div("dialog-content max-h-full overflow-y-auto")
            .child(dialog_icon(dialog.kind))
            .child(div("dialog-message min-w-0").child(markdown::view(&text).class("leading-[normal]"))),
        vec![
            button("confirm", move |app, _| {
                app.close();
                if let Some(submit) = submit {
                    submit(app);
                }
            }),
            button("cancel", close),
        ],
    )
}

// images: pic_*.svg
