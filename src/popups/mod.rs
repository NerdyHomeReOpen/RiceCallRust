//! The popups. Each one is a window of its own, like in the App.

mod about;
mod change_theme;
mod channel_event;
mod channel_order;
mod channel_setting;
pub mod chat_history;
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

use eframe::egui::{Context, Key, Modifiers, Vec2, vec2};

pub use forms::Update;

use crate::{
    app::{App, Window, close},
    data::Id,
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
    AppUpdate(Update),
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
    /// Why a guest cannot enter this voice group.
    MembersOnlyServer(Id),
    NetworkDiagnosis,
    /// How often the connection for voice broke.
    RtcDisconnect(u32),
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

    #[cfg(test)]
    pub fn dialog_text(&self) -> Option<&str> {
        if let Self::Dialog(dialog) = self { Some(&dialog.text) } else { None }
    }

    /// Asks before something is done.
    pub fn confirm(text: impl Into<String>, on_submit: impl Fn(&mut App) + 'static) -> Self {
        Self::Dialog(Dialog { kind: DialogKind::Alert, text: text.into(), on_submit: Some(Rc::new(on_submit)) })
    }

    pub fn terminate_self(server: Id) -> Self {
        Self::confirm(tf("confirm-terminate-membership", &[&t("self")]), move |app| app.store.terminate(app.store.user.id, server))
    }

    pub fn terminate_member(app: &App, id: Id) -> Self {
        let server = app.here();
        let name = app.store.member_of(server, id).map(|member| member.user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-terminate-membership", &[&name]), move |app| app.store.terminate(id, server))
    }

    pub fn delete_friend_group(app: &App, id: Id) -> Self {
        let name = app.store.friend_groups.iter().find(|group| group.id == id).map(|group| group.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-delete-friend-group", &[&name]), move |app| app.store.delete_friend_group(id))
    }

    pub fn delete_friend(app: &App, id: Id) -> Self {
        let name = app.store.user_by_id(id).map(|user| user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-delete-friend", &[&name]), move |app| app.store.delete_friend(id))
    }

    pub fn delete_friend_application(id: Id) -> Self {
        Self::confirm(t("confirm-delete-friend-application"), move |app| app.store.delete_friend_application(id))
    }

    /// Blocks a user, or ends the block.
    pub fn block_user(app: &App, id: Id) -> Self {
        let name = app.store.user_by_id(id).map(|user| user.name.clone()).unwrap_or_default();
        let is_blocked = app.store.friend(id).is_some_and(|friend| friend.is_blocked);
        Self::confirm(tf(if is_blocked { "confirm-unblock-user" } else { "confirm-block-user" }, &[&name]), move |app| app.store.block_user(id, !is_blocked))
    }

    /// Sends these friends the way into a voice group; `then` runs after that.
    pub fn invite_friends(app: &App, server: Id, friends: Vec<Id>, then: impl Fn(&mut App) + 'static) -> Self {
        let server = app.store.server_by_id(server).cloned().unwrap_or_default();
        Self::confirm(tf("invite-friend-to-server-confirm", &[&friends.len().to_string(), &server.name]), move |app| {
            for &friend in &friends {
                // The App shows such a link as a button that leads into the voice group.
                let link = format!("{}/join?serverDisplayId={}", views::WEBSITE, server.display_id);
                app.store.send_direct_message(friend, &format!("<a href='{link}' type='invitation' customLink='true' >{link}</a>"));
            }
            then(app);
        })
    }

    /// Lets a member back into the voice group, or into the channel.
    pub fn unblock_member(app: &App, id: Id, channel: Option<Id>) -> Self {
        let server = app.here();
        let name = app.store.member_of(server, id).map(|member| member.user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-remove-from-blacklist", &[&name]), move |app| app.store.unblock(server, id, channel))
    }

    /// The form to become a member, or that the voice group wants none.
    pub fn apply_member(app: &App, server: Id) -> Self {
        let is_open = app.store.server_by_id(server).is_some_and(|server| server.receive_apply);
        if is_open { Self::ApplyMember(server) } else { Self::confirm(t("cannot-apply-member"), |_| {}) }
    }

    pub fn move_members(users: Vec<Id>, to: Id) -> Self {
        Self::confirm(tf("confirm-move-members-to-channel", &[&users.len().to_string()]), move |app| app.store.move_members(&users, to))
    }

    pub fn kick_members(users: Vec<Id>) -> Self {
        Self::confirm(tf("confirm-kick-users-from-server", &[&users.len().to_string()]), move |app| app.store.kick_members(&users))
    }

    pub fn remove_from_queue(app: &App, id: Id) -> Self {
        let name = app.store.member(id).map(|member| member.user.name.clone()).unwrap_or_default();
        Self::confirm(tf("confirm-remove-from-queue", &[&name]), move |app| app.store.remove_from_queue(id))
    }

    pub fn clear_queue() -> Self {
        Self::confirm(t("confirm-clear-queue"), |app| app.store.clear_queue())
    }

    pub fn delete_channel(app: &App, id: Id) -> Self {
        let name = app.store.channel_by_id(id).map(views::channel_name).unwrap_or_default();
        Self::confirm(tf("confirm-delete-channel", &[&name]), move |app| app.store.delete_channel(id))
    }

    /// Name in the App, window size and key of the title.
    fn config(&self) -> (&'static str, Vec2, &'static str) {
        match self {
            Self::AboutUs => ("aboutUs", vec2(480.0, 442.0), "about-ricecall"),
            Self::AppUpdate(_) => ("appUpdate", vec2(370.0, 200.0), "app-update-title"),
            Self::ApplyFriend(_) => ("applyFriend", vec2(468.0, 360.0), "apply-friend"),
            Self::ApplyMember(_) => ("applyMember", vec2(465.0, 295.0), "apply-member"),
            Self::ApproveFriend(_) => ("approveFriend", vec2(345.0, 199.0), "approve-friend"),
            Self::BlockMember(_) => ("blockMember", vec2(410.0, 250.0), "block"),
            Self::ChangeTheme => ("changeTheme", vec2(499.0, 356.0), "change-theme"),
            Self::ChannelEvent => ("channelEvent", vec2(452.0, 354.0), "channel-event"),
            Self::ChannelPassword(_) => ("channelPassword", vec2(375.0, 226.0), "please-enter-the-channel-password"),
            Self::ChannelSetting(_) => ("channelSetting", vec2(610.0, 460.0), "edit-channel"),
            Self::ChatHistory(_) => ("chatHistory", vec2(714.0, 547.0), "message-history"),
            Self::CreateChannel(_) => ("createChannel", vec2(370.0, 200.0), "create-channel"),
            Self::CreateFriendGroup => ("createFriendGroup", vec2(370.0, 200.0), "create-friend-group"),
            Self::CreateServer => ("createServer", vec2(478.0, 436.0), "create-server"),
            Self::Dialog(dialog) => (
                "dialog",
                vec2(370.0, 200.0),
                match dialog.kind {
                    DialogKind::Alert => "alert",
                    DialogKind::Error => "error",
                    DialogKind::Warning => "warning",
                    DialogKind::Info => "info",
                    DialogKind::Success => "success",
                },
            ),
            Self::DirectMessage(_) => ("directMessage", vec2(532.0, 492.0), "direct-message"),
            Self::EditChannelName(_) => ("editChannelName", vec2(370.0, 200.0), "edit-channel-name"),
            Self::EditChannelOrder => ("editChannelOrder", vec2(514.0, 554.0), "edit-channel-order"),
            Self::EditFriendGroupName(_) => ("editFriendGroupName", vec2(370.0, 200.0), "edit-friend-group-name"),
            Self::EditFriendNote(_) => ("editFriendNote", vec2(370.0, 200.0), "edit-friend-note"),
            Self::EditNickname(_) => ("editNickname", vec2(380.0, 232.0), "member-card"),
            Self::FriendVerification => ("friendVerification", vec2(480.0, 442.0), "friend-verification"),
            Self::ImageCropper(_) => ("imageCropper", vec2(577.0, 442.0), "image-cropper"),
            Self::InviteFriend(_) => ("inviteFriend", vec2(450.0, 340.0), "invite-friend-to-server"),
            Self::InviteMember(_) => ("inviteMember", vec2(465.0, 295.0), "invite-member"),
            Self::KickFromChannel(_) => ("kickMemberFromChannel", vec2(410.0, 270.0), "kick-channel"),
            Self::KickFromServer(_) => ("kickMemberFromServer", vec2(410.0, 270.0), "kick-server"),
            Self::MemberApplicationSetting(_) => ("memberApplicationSetting", vec2(432.0, 250.0), "member-application-setting"),
            Self::MemberInvitation => ("memberInvitation", vec2(480.0, 442.0), "member-invitation"),
            Self::MembersOnlyServer(_) => ("membersOnlyServer", vec2(370.0, 200.0), "members-only-server"),
            Self::NetworkDiagnosis => ("networkDiagnosis", vec2(400.0, 500.0), "network-diagnosis"),
            Self::RtcDisconnect(_) => ("rtcDisconnect", vec2(370.0, 200.0), "rtc-disconnect"),
            Self::SearchUser => ("searchUser", vec2(370.0, 200.0), "apply-friend"),
            Self::ServerAnnouncement => ("serverAnnouncement", vec2(423.0, 283.0), "server-announcement"),
            Self::ServerApp => ("serverApp", vec2(320.0, 150.0), "server-application"),
            Self::ServerBroadcast(_) => ("serverBroadcast", vec2(468.0, 295.0), "server-broadcast"),
            Self::ServerSetting(_) => ("serverSetting", vec2(610.0, 460.0), "server-setting"),
            Self::SystemSetting => ("systemSetting", vec2(610.0, 500.0), "system-setting"),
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
            Self::AppUpdate(Update::Downloading(42)),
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
            Self::MembersOnlyServer(1),
            Self::NetworkDiagnosis,
            Self::RtcDisconnect(3),
            Self::SearchUser,
            Self::ServerAnnouncement,
            Self::ServerApp,
            Self::ServerBroadcast(channel),
            Self::ServerSetting(1),
            Self::SystemSetting,
            Self::UserInfo(friend),
        ]
    }

    /// The same popup about someone or something else.
    pub fn about(self, id: Id) -> Self {
        match self {
            Self::ApplyFriend(_) => Self::ApplyFriend(id),
            Self::ApplyMember(_) => Self::ApplyMember(id),
            Self::ApproveFriend(_) => Self::ApproveFriend(id),
            Self::BlockMember(_) => Self::BlockMember(id),
            Self::ChannelPassword(_) => Self::ChannelPassword(id),
            Self::ChannelSetting(_) => Self::ChannelSetting(id),
            Self::ChatHistory(_) => Self::ChatHistory(id),
            Self::DirectMessage(_) => Self::DirectMessage(id),
            Self::EditChannelName(_) => Self::EditChannelName(id),
            Self::EditFriendGroupName(_) => Self::EditFriendGroupName(id),
            Self::EditFriendNote(_) => Self::EditFriendNote(id),
            Self::EditNickname(_) => Self::EditNickname(id),
            Self::InviteFriend(_) => Self::InviteFriend(id),
            Self::InviteMember(_) => Self::InviteMember(id),
            Self::KickFromChannel(_) => Self::KickFromChannel(id),
            Self::KickFromServer(_) => Self::KickFromServer(id),
            Self::MemberApplicationSetting(_) => Self::MemberApplicationSetting(id),
            Self::MembersOnlyServer(_) => Self::MembersOnlyServer(id),
            Self::ServerBroadcast(_) => Self::ServerBroadcast(id),
            Self::ServerSetting(_) => Self::ServerSetting(id),
            Self::UserInfo(_) => Self::UserInfo(id),
            Self::AppUpdate(_) => {
                Self::AppUpdate([Update::Checking, Update::Downloading(42), Update::Installing, Update::Failed { is_major: true }, Update::Failed { is_major: false }][id as usize % 5])
            }
            other => other,
        }
    }

    pub fn by_name(name: &str, app: &App) -> Option<Self> {
        Self::samples(app).into_iter().find(|popup| popup.config().0 == name)
    }

    pub fn names(app: &App) -> Vec<&'static str> {
        Self::samples(app).iter().map(|popup| popup.config().0).collect()
    }

    /// There is one window of each kind, but one for each conversation and each profile.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::DirectMessage(a), Self::DirectMessage(b)) | (Self::UserInfo(a), Self::UserInfo(b)) => a == b,
            (Self::Dialog(a), Self::Dialog(b)) => a.kind == b.kind,
            _ => self.config().0 == other.config().0,
        }
    }

    pub fn size(&self) -> Vec2 {
        self.config().1
    }

    pub fn is_resizable(&self) -> bool {
        matches!(self, Self::ChatHistory(_) | Self::DirectMessage(_))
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
        let has_own_header = matches!(self, Self::ChangeTheme | Self::DirectMessage(_) | Self::ServerAnnouncement | Self::UserInfo(_));
        let has_frame = !matches!(self, Self::ServerAnnouncement) && !window.is_maximized;
        div("relative flex flex-col w-full h-full overflow-hidden")
            .class_if(has_frame, "popup-frame")
            .class_if(has_frame && matches!(self, Self::DirectMessage(_)), "message-window")
            .when(!has_own_header, |el| el.child(self.header(app, window)))
            .child(self.content(app, window))
    }

    fn header(&self, app: &App, window: &Window) -> El {
        let has_all_buttons = self.is_resizable();
        views::title_bar("justify-between h-[30px] px-[5px] text-title-color")
            .child(
                div("flex min-w-0 items-center")
                    .child(div("shrink-0 bg-[url('/rc_logo_small.png')] bg-no-repeat bg-center bg-auto").class(if has_all_buttons { "w-[22px] h-[22px]" } else { "w-[20px] h-[20px]" }))
                    .child(div("px-[3px] truncate text-[12px]").text(self.title(app))),
            )
            .child(window_buttons(window, has_all_buttons, !matches!(self, Self::AppUpdate(_))))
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
            _ => forms::view(self, app, window).unwrap_or_else(|| wrapper("", div("dialog-content").text(self.config().0), vec![button("close", close)])),
        }
    }
}

/// The buttons at the right end of the title bar of a popup.
fn window_buttons(window: &Window, has_size_buttons: bool, has_close: bool) -> El {
    let size = if window.is_maximized { views::RESTORE } else { views::MAXIMIZE };
    div("flex gap-[5px] items-center justify-end min-w-fit")
        .when(has_size_buttons, |el| el.child(div(views::MINIMIZE).click(views::minimize)).child(div(size).click(views::toggle_maximized)))
        .when(has_close, |el| el.child(div(views::CLOSE).click(close)))
}

/// Lets the window that waits for a hot key see the keyboard.
pub fn listen(app: &mut App, ctx: &Context) {
    system_setting::listen(app, ctx);
    if matches!(app.shown(), Some(Popup::MembersOnlyServer(_))) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        app.close();
    }
}

/// `.popup-wrapper` with its body and the buttons at the bottom; `footer` says how that part looks.
fn wrapper(footer: &'static str, body: El, buttons: Vec<El>) -> El {
    div("popup-wrapper").child(div("popup-body").child(body)).child(div("popup-footer").class(footer).children(buttons))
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
        DialogKind::Alert => "pic_alert.png",
        DialogKind::Success => "pic_ok.png",
        DialogKind::Error => "pic_error.png",
        DialogKind::Warning => "pic_warning.png",
        DialogKind::Info => "pic_information.png",
    })
}

fn dialog_view(dialog: &Dialog) -> El {
    let text = if dialog.text.starts_with("message:") { t(&dialog.text) } else { dialog.text.clone() };
    let submit = dialog.on_submit.clone();
    wrapper(
        "",
        div("dialog-content max-h-full overflow-y-auto")
            .child(dialog_icon(dialog.kind))
            .child(div("dialog-message min-w-0").child(markdown::without_videos(&text))),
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

// images: pic_*.png

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs `reference/`, a copy of the App's sources.
    #[test]
    #[ignore]
    fn popups_have_the_sizes_and_titles_of_the_app() {
        let file = std::fs::read_to_string("reference/src/configs/popup.ts").unwrap();
        let app = App::new(&Context::default());
        let mut wrong = Vec::new();
        for popup in Popup::samples(&app) {
            let (name, size, title) = popup.config();
            let size = format!("  {name}: {{ width: {}, height: {} }},", size.x, size.y);
            let title = format!("  {name}: '{title}',");
            wrong.extend([size, title].into_iter().filter(|line| !file.lines().any(|known| known == line)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
