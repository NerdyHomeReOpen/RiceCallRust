//! The people and voice groups in the pictures of the desktop App, so that `--shots app` draws the same content.
//! They are made up, too; the names come from its test data.

use super::{permission::*, time::now, *};

/// 2026-12-28 22:52:40 in Taipei, where the pictures were taken.
pub const AT: i64 = 1798469560;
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
        recent(Server { is_owned: true, permission: SERVER_OWNER, contribution: 1200, kind: ServerKind::Game, level: 1, wealth: 2, founded_at: 1_798_118_714, ..server(3, "公告測試群", "一起聊天") }),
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
    servers.extend(recommended.map(|(id, name, slogan)| Server { id: 1000 + id, is_official: id >= 14, ..server(id, name, slogan) }));
    servers
}

fn channels() -> Vec<Channel> {
    // The numbers of the first level begin after the lobby.
    let order = |id: Id| [0, 0, 2, 3, 1, 4, 0, 1, 5][id as usize];
    let channel = |id: Id, name: &str, category: Option<Id>| Channel { id, name: name.into(), category, order: order(id), bitrate: 64_000, queue_seconds: 300, guest_text_max: 2000, ..Default::default() };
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
        highest: 0,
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
        about: None,
    }
}

/// The members in the pictures of the settings: the shown name, whether that is a nickname, whether they are male, the permission, the contribution, and
/// the day they joined.
const CROWD: [(&str, bool, bool, u8, u32, i64); 31] = [
    ("群主", false, false, SERVER_OWNER, 2, 20814),
    ("成員12", true, true, CHANNEL_MOD, 120, 20814),
    ("Very long display name 長名字的使用者", false, false, CHANNEL_MOD, 191, 20376),
    ("成員13", true, false, CHANNEL_MOD, 18, 19784),
    ("成員14", true, true, MEMBER, 140, 20814),
    ("成員23", true, false, MEMBER, 1166, 20450),
    ("QA使用者59", false, false, MEMBER, 334, 20413),
    ("QA使用者57", false, false, MEMBER, 154, 20339),
    ("成員27", true, false, MEMBER, 142, 20302),
    ("QA使用者55", false, false, MEMBER, 68, 20265),
    ("A very long nickname that never ends 很長很長的群名片一二三四", true, false, MEMBER, 2739, 20228),
    ("QA使用者60", false, true, MEMBER, 1162, 20191),
    ("成員25", true, false, MEMBER, 15, 20154),
    ("成員20", true, false, MEMBER, 9, 20117),
    ("成員29", true, false, MEMBER, 10, 20080),
    ("成員18", true, false, MEMBER, 11, 20043),
    ("QA使用者06", false, false, MEMBER, 11, 20043),
    ("成員22", true, false, MEMBER, 12, 20006),
    ("QA使用者09", false, false, MEMBER, 12, 20006),
    ("A very long nickname that never ends 很長很長的群名片一二三四", true, false, MEMBER, 13, 19969),
    ("成員16", true, false, MEMBER, 13, 19969),
    ("成員19", true, false, MEMBER, 14, 19932),
    ("QA一般", false, false, MEMBER, 14, 19932),
    ("成員26", true, false, MEMBER, 15, 19895),
    ("成員21", true, false, MEMBER, 15, 19895),
    ("成員28", true, false, MEMBER, 16, 19858),
    ("QA使用者40", false, false, MEMBER, 16, 19858),
    ("QA使用者30", false, false, MEMBER, 17, 19821),
    ("QA使用者36", false, false, MEMBER, 18, 19784),
    ("成員15", true, false, MEMBER, 19, 19747),
    ("成員24", true, false, MEMBER, 19, 19747),
];

/// The members of the voice group, or those of a channel, where others have a permission.
pub fn crowd(is_channel: bool) -> Vec<Member> {
    let members = CROWD.iter().zip(100..).map(|((shown, has_nickname, is_male, level, contribution, day), id)| {
        let permission = match (is_channel, *shown, *contribution) {
            (false, ..) | (_, "群主", _) => *level,
            (_, "QA使用者60", _) => CHANNEL_ADMIN,
            (_, "成員25", _) | (.., 2739) => CHANNEL_MOD,
            _ => MEMBER,
        };
        let until = match *shown {
            "QA使用者57" => Some(-1),
            "QA使用者55" => Some(4_105_900_800),
            "成員27" => Some(4_102_444_800),
            _ => None,
        };
        // Lists are in the order of the names, not of the nicknames.
        let name = shown.replace("成員", "QA使用者");
        let user = User { gender: if *is_male { Gender::Male } else { Gender::Female }, ..user(id, &name, 1) };
        Member {
            nickname: has_nickname.then(|| (*shown).to_owned()),
            contribution: *contribution,
            joined_at: day * 24 * HOUR + 4 * HOUR,
            channel: None,
            blocked_until: until,
            channel_block: until.map(|until| (2, until)),
            ..member(user, permission)
        }
    });
    members.collect()
}

/// The user in the pictures of the profiles.
pub fn person(id: Id) -> User {
    User {
        display_id: "account2831250".into(),
        signature: "這是一行簽名，看看它的位置 https://example.com/a".into(),
        about: "第一行關於我的文字\n\n《目前本群已經可以開啟視訊了》".into(),
        vip: 5,
        ..user(id, "測試的名字六", 12)
    }
}

/// The first `count` voice groups in the pictures of the profiles.
pub fn shared(count: u32) -> SharedServers {
    const NAMES: [&str; 4] = ["測試語音群", "名字很長很長很長很長很長很長的語音群", "Test voice group", "問題反應與解答"];
    let list = |numbers: std::ops::Range<u32>| {
        let server = |i: u32| Server { display_id: (2631 + i * 1234).to_string(), contribution: 1200 + i, permission: 2 + (i % 3) as u8, ..server(2000 + i, NAMES[i as usize % 4], "") };
        Some(numbers.map(server).collect())
    };
    SharedServers { recent: list(0..count.min(4)), joined: list(0..count), favorite: list(1..count + 1) }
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
    let announcement = |title: &str, days: i64| Announcement { id: days, title: title.into(), image: String::new(), content: String::new(), category: "update".into(), at: AT - days * 24 * HOUR };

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
        recommended: [9, 5, 13, 6, 11, 10, 12, 14, 15].map(|id| 1000 + id).to_vec(),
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
