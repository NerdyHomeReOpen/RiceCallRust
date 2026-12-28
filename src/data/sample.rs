//! The people and voice groups in the pictures of the desktop App, so that `--shots app` draws the same content.
//! They are made up, too; the names come from its test data.

use super::{permission::*, time::now, *};

/// 2026-12-28 22:52:40 in Taipei, where the pictures were taken.
const AT: i64 = 1798469560;
const HOUR: i64 = 60 * 60;
/// Most of the pictures were taken a little earlier.
pub const NOW: i64 = AT - 22 * 60 - 10;

pub fn badge(name: &str) -> Badge {
    Badge { name: name.into(), description: "這是徽章的說明".into(), icon: "default/userAvatar.webp".into(), nickname: String::new(), shown_until: Some(AT + 105 * 24 * HOUR) }
}

fn user(id: Id, name: &str, level: u32) -> User {
    User {
        id,
        display_id: (90_000_000 + id).to_string(),
        name: name.into(),
        avatar: "default/userAvatar.webp".into(),
        country: "taiwan".into(),
        level,
        xp: 40,
        required_xp: 100,
        birthday: (2016, 1, 1),
        ..Default::default()
    }
}

fn server(id: Id, name: &str, slogan: &str) -> Server {
    Server {
        id,
        name: name.into(),
        avatar: "default/serverAvatar.webp".into(),
        display_id: (80_000_000 + id).to_string(),
        slogan: slogan.into(),
        visibility: "public",
        permission: GUEST,
        ..Default::default()
    }
}

fn servers() -> Vec<Server> {
    const TOGETHER: &str = "歡迎大家一起來聊天";
    let recent = |server: Server| Server { is_recent: true, ..server };
    let mut servers = vec![
        recent(Server { is_owned: true, permission: SERVER_OWNER, contribution: 1200, ..server(3, "公告測試群", "一起聊天") }),
        recent(server(10, "QA測試群10", TOGETHER)),
        recent(server(21, "QA測試群21", "")),
        recent(Server { is_favorite: true, ..server(1, "QA主測試群", "測試標語") }),
        recent(server(9, "QA測試群9", TOGETHER)),
        recent(Server { is_favorite: true, ..server(4, "QA測試群4", "") }),
        recent(server(22, "QA測試群22", "")),
        Server { is_owned: true, permission: SERVER_OWNER, ..server(31, "沒有圖像的群", "") },
        Server { is_owned: true, permission: SERVER_OWNER, ..server(23, "QA測試群23", "") },
        Server { is_favorite: true, display_id: "777".into(), ..server(2, "QA測試群2", "") },
    ];
    let long = "這是一段比較長的標語，用來看卡片上的文字會不會被切掉 long slogan";
    let recommended = [
        (9, "QA測試群9", TOGETHER),
        (5, "A very long group name 很長的語音群名稱測試", long),
        (13, "QA測試群13", TOGETHER),
        (6, "QA測試群6", "一起聊天"),
        (11, "QA測試群11", TOGETHER),
        (10, "QA測試群10", TOGETHER),
        (12, "QA測試群12", TOGETHER),
        (14, "QA測試群14", TOGETHER),
        (15, "QA測試群15", TOGETHER),
    ];
    // Another number, because some of them are in the lists of the user, too.
    servers.extend(recommended.map(|(id, name, slogan)| Server { id: 1000 + id, is_recommended: true, is_official: id >= 14, ..server(id, name, slogan) }));
    servers
}

fn channels() -> Vec<Channel> {
    let channel = |id: Id, name: &str, category: Option<Id>| Channel { id, name: name.into(), category, bitrate: 64_000, queue_seconds: 180, guest_text_max: 100, ..Default::default() };
    vec![
        Channel { is_lobby: true, is_reception: true, ..channel(1, "大廳", None) },
        channel(4, "Test channel with a long name 頻道一", None),
        Channel { voice_mode: VoiceMode::Queue, announcement: "頻道公告：歡迎來到這裡。".into(), ..channel(2, "頻道二", None) },
        channel(3, "頻道三", None),
        Channel { is_category: true, ..channel(5, "活動分類", None) },
        channel(6, "子頻道一", Some(5)),
        Channel { visibility: Visibility::Member, ..channel(7, "子頻道二 with a rather long channel name 很長的名稱", Some(5)) },
        Channel { visibility: Visibility::Private, password: "1234".into(), ..channel(8, "私人頻道", None) },
    ]
}

fn member(user: User, permission: u8) -> Member {
    Member {
        user,
        nickname: None,
        permission,
        contribution: 2500,
        joined_at: AT,
        channel: Some(2),
        entered_at: 0,
        is_text_muted: false,
        is_voice_muted: false,
        is_speaking: false,
        blocked_until: None,
        channel_block: None,
    }
}

fn message(member: &Member, content: &str) -> Message {
    let Member { user, permission, .. } = member;
    Message {
        kind: MessageKind::General,
        sender: Some(Sender { id: user.id, name: user.name.clone(), gender: user.gender, permission: *permission, vip: user.vip }),
        content: content.into(),
        at: AT,
    }
}

pub fn store() -> Store {
    let me = User { gender: Gender::Female, signature: "我的簽名 my signature".into(), xp: 0, ..user(10, "群主", 56) };
    let signed = |user: User| User { signature: "這是一行簽名".into(), ..user };
    let mut members = vec![
        member(me.clone(), SERVER_OWNER),
        member(signed(user(201, "測試成員甲", 12)), MEMBER),
        member(signed(user(202, "測試訪客乙", 12)), GUEST),
        member(User { gender: Gender::Female, badges: vec![badge("測試徽章"); 2], ..signed(user(203, "測試成員丙", 20)) }, CHANNEL_MOD),
        member(User { vip: 3, badges: vec![badge("測試徽章")], ..signed(user(204, "測試管理丁", 12)) }, SERVER_ADMIN),
    ];
    let messages = vec![
        message(&members[1], "一般的一行文字 one line of text"),
        message(&members[2], "第二則訊息，比較長一點，看它在這個寬度怎麼換行，還有第二行和上一行的距離是不是一樣，再長一點點就會換行。"),
        message(&members[4], "管理員說話"),
    ];

    // They are not here now; the forms are about them.
    let away = |member: Member| Member { channel: None, ..member };
    members.extend([
        away(member(user(12, "成員12", 12), MEMBER)),
        away(member(user(11, "Very long display name 長名字的使用者", 11), MEMBER)),
        away(Member { contribution: 17, ..member(user(33, "QA使用者33", 33), GUEST) }),
    ]);

    let long_name = "Very long display name 長名字的使用者";
    let person = |id: Id, level: u32, vip: u32| User { vip, ..user(id, &format!("QA使用者{id}"), level) };
    let friend = |user: User, relation: Relation, group: Option<Id>| Friend { user, note: String::new(), relation, is_blocked: false, group, server: None };
    let friends = vec![
        friend(person(59, 29, 2), Relation::Pending, None),
        friend(person(60, 30, 0), Relation::Pending, None),
        friend(User { signature: "簽名 signature 5".into(), ..person(16, 16, 0) }, Relation::Friend, None),
        friend(User { signature: "簽名 signature 7".into(), status: Status::Dnd, ..person(12, 12, 2) }, Relation::Friend, None),
        friend(User { status: Status::Idle, ..person(14, 14, 0) }, Relation::Friend, None),
        friend(User { status: Status::Gn, ..person(15, 15, 2) }, Relation::Friend, Some(1)),
        friend(person(13, 13, 0), Relation::Friend, Some(1)),
        friend(User { signature: "簽名 signature 3".into(), status: Status::Offline, vip: 3, ..user(11, long_name, 11) }, Relation::Friend, Some(1)),
        friend(User { status: Status::Offline, ..person(33, 33, 0) }, Relation::Stranger, None),
    ];

    let activity = |user: User, content: &str, hours: i64| Activity { user, content: content.into(), at: now() - hours * HOUR };
    let activities = vec![
        activity(person(33, 33, 0), "單行動態 one line", 0),
        activity(person(59, 29, 2), &format!("內容太長時要換行：{}", "我叫玻璃娃娃 請勿隨意碰觸 會碎掉 / 傷痕累累的友情 / 多多好喝 / ".repeat(5)), 1),
        activity(person(60, 30, 0), "第三則", 2),
        activity(User { vip: 3, ..user(11, long_name, 11) }, &format!("nospaces{}", "x".repeat(220)), 3),
        activity(person(15, 15, 2), "", 4),
    ];

    let applicant = |id: Id, name: &str| User { display_id: format!("account{}", id - 301), signature: "這是一行簽名，看看它的位置 https://example.com/a".into(), vip: 5, ..user(id, name, 12) };
    let (first, second) = (applicant(301, "申請人甲"), applicant(302, "名字非常長的一位申請人名字非常長的一位申請人"));
    let announcement = |title: &str, days: i64| Announcement { title: title.into(), image: String::new(), content: String::new(), category: "update".into(), at: AT - days * 24 * HOUR };

    Store {
        user: me,
        friend_groups: vec![FriendGroup { id: 1, name: "同學".into() }],
        activities,
        friend_applications: vec![
            Application { sender: first, description: "你好".into(), at: AT },
            Application { sender: second, description: "很長的附言，看看它會不會換行，".repeat(8), at: AT - 6000 },
        ],
        member_applications: (21..=27)
            .rev()
            .map(|id| {
                let long = "我想加入這個群，因為我每天都在這裡和朋友聊天 ".repeat(8);
                let text = if id == 23 { long } else { "想加入會員 I would like to become a member".into() };
                Application { sender: user(id, &format!("QA使用者{id}"), 12), description: text, at: AT - 36 * HOUR }
            })
            .collect(),
        invitations: vec![Invitation { server: 1, description: "歡迎".into(), at: AT }, Invitation { server: 2, description: "歡迎".into(), at: AT - 6000 }],
        announcements: vec![announcement("更新公告", 1), announcement("活動公告", 2)],
        servers: servers(),
        server: Some(3),
        channel: 2,
        channels: channels(),
        messages,
        channel_joined_at: AT,
        latency: 20,
        friends,
        others: vec![person(31, 31, 0)],
        members,
        ..super::fake::store_of_devices()
    }
}

/// The answer to a search.
pub fn found() -> Vec<Server> {
    ["精準符合的群", "相關的群一", "名字很長很長很長很長很長很長的語音群"]
        .iter()
        .zip(91..)
        .map(|(name, id)| Server { display_id: (2540 + id).to_string(), ..server(id, name, "") })
        .collect()
}
