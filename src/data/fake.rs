//! Made-up people and voice groups for trying the screens. Nothing here comes from a server.

use super::{permission::*, time::now, *};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A badge that the App can translate.
fn badge(name: &str, icon: &str) -> Badge {
    Badge { name: name.into(), description: format!("{name}-description"), icon: icon.into(), ..Badge::default() }
}

fn user(id: Id, name: &str, gender: Gender, level: u32, vip: u32, status: Status, signature: &str) -> User {
    User {
        id,
        display_id: (20_140_000 + id * 731).to_string(),
        name: name.into(),
        avatar: "default/userAvatar.webp".into(),
        signature: signature.into(),
        about: "這個人很懶，什麼都沒有留下。\n喜歡唱歌、打遊戲和聊天。".into(),
        country: "taiwan".into(),
        level,
        vip,
        xp: level * 37 % 90,
        required_xp: 100 + level * 12,
        birthday: (1995 + (id % 10) as i32, 1 + id % 12, 1 + id * 7 % 28),
        status,
        gender,
        is_verified: false,
        badges: Vec::new(),
    }
}

fn people() -> Vec<User> {
    use Gender::{Female, Male};
    use Status::{Dnd, Gn, Idle, Offline, Online};
    let mut people = vec![
        user(1, "米飯君", Male, 28, 3, Online, "今天也要好好吃飯"),
        user(2, "晴空小鹿", Female, 41, 5, Online, "晚上八點唱歌房見～"),
        user(3, "阿哲", Male, 12, 0, Dnd, "工作中，有事請留言"),
        user(4, "Momo醬", Female, 19, 2, Online, "一起來玩呀～"),
        user(5, "NightOwl", Male, 33, 0, Idle, "Sleep is for the weak."),
        user(6, "檸檬不酸", Female, 7, 1, Gn, "晚安，好夢"),
        user(7, "老王", Male, 56, 4, Online, "隔壁的"),
        user(8, "小籠包", Female, 3, 0, Offline, ""),
        user(9, "Kevin", Male, 15, 0, Offline, "出國中，九月回來"),
        user(10, "雨天限定", Female, 22, 0, Online, "下雨了記得帶傘"),
        user(11, "爆米花", Male, 9, 0, Offline, "電影看不完"),
        user(12, "星野", Female, 30, 1, Online, "追番中"),
        user(13, "鐵觀音", Male, 45, 0, Online, "泡茶聊天"),
        user(14, "Luna", Female, 17, 0, Idle, "♪"),
        user(15, "路過的訪客", Male, 1, 0, Online, ""),
        user(16, "豆花", Female, 5, 0, Online, "加粉圓"),
    ];
    let anchor = || badge("certified-anchor", "ricecall_logo.png");
    let voice = || badge("certified-good-voice", "golden_pea.png");
    let collection = || badge("holy-night-collection", "silver_pea.png");
    people[0].badges = vec![anchor(), collection()];
    people[1].badges = vec![anchor(), voice(), collection()];
    people[6].badges = vec![voice()];
    people[9].is_verified = true;
    people
}

fn server(id: Id, name: &str, display_id: &str, slogan: &str, online: u32) -> Server {
    Server {
        id,
        name: name.into(),
        avatar: "default/serverAvatar.webp".into(),
        announcement: String::new(),
        apply_notice: "請說明你是從哪裡認識我們的，謝謝！".into(),
        description: "大家一起聊天、唱歌、打遊戲的地方。\n請保持友善，不要洗版。".into(),
        display_id: display_id.into(),
        slogan: slogan.into(),
        level: 6,
        wealth: 1280,
        receive_apply: true,
        kind: ServerKind::Entertainment,
        visibility: "public",
        founded_at: now() - 420 * DAY,
        online,
        permission: GUEST,
        ..Default::default()
    }
}

fn servers() -> Vec<Server> {
    let mine = Server {
        is_verified: true,
        is_owned: true,
        is_recent: true,
        is_favorite: true,
        permission: SERVER_OWNER,
        contribution: 520,
        announcement: "# 歡迎來到米飯小棧\n\n- 每週五晚上八點是**唱歌之夜**\n- 進頻道請先開啟麥克風測試\n- 有問題請找管理員".into(),
        ..server(1, "米飯小棧", "10025", "一起吃飯一起聊天", 13)
    };
    let mut servers = vec![
        mine,
        Server { is_recent: true, permission: MEMBER, contribution: 88, ..server(2, "深夜電台", "20931", "陪你到天亮", 46) },
        Server { is_recent: true, is_favorite: true, permission: SERVER_ADMIN, ..server(3, "開黑俱樂部", "77520", "五缺一，速來", 128) },
        Server { is_recent: true, ..server(4, "老歌點唱機", "31415", "經典永流傳", 23) },
        Server { is_favorite: true, permission: MEMBER, ..server(5, "讀書會", "60606", "每天進步一點點", 9) },
    ];
    let recommended = [
        ("星光歌友會", "88123", "用歌聲點亮夜晚", 214),
        ("狼人殺天黑請閉眼", "66001", "天黑請閉眼", 97),
        ("動漫同好會", "52099", "這季新番看了嗎", 156),
        ("吃貨交流站", "10880", "美食地圖更新中", 61),
        ("程式人互助團", "40404", "今天你的程式能跑嗎", 35),
        ("晨跑打卡群", "05300", "早起的鳥兒有蟲吃", 18),
        ("音樂製作人", "90210", "編曲、混音、錄音", 42),
    ];
    for (index, (name, display_id, slogan, online)) in recommended.into_iter().enumerate() {
        servers.push(server(20 + index as Id, name, display_id, slogan, online));
    }
    for (index, (name, display_id, slogan, online)) in
        [("RiceCall 官方群", "10000", "官方公告與意見回饋", 532), ("RiceCall 客服中心", "10001", "使用問題請到這裡", 75)].into_iter().enumerate()
    {
        servers.push(Server { is_official: true, is_verified: true, ..server(40 + index as Id, name, display_id, slogan, online) });
    }
    servers
}

fn channels() -> Vec<Channel> {
    let channel = |id: Id, name: &str, category: Option<Id>| Channel {
        id,
        name: name.into(),
        category,
        bitrate: 64_000,
        queue_seconds: 180,
        guest_text_gap: 5,
        guest_text_wait: 10,
        guest_text_max: 100,
        ..Default::default()
    };
    vec![
        Channel {
            is_lobby: true,
            is_reception: true,
            announcement: "## 米飯小棧公告\n\n歡迎來到**米飯小棧**！第一次來的朋友請先看這裡 :1:\n\n\
                1. 請尊重每一位成員，不要洗版\n2. 唱歌請到「唱歌房」排麥\n3. 開黑請到「遊戲區」找隊友\n\n\
                > 每週五晚上八點是唱歌之夜，歡迎報名！\n\n更多消息請看 [官方網站](https://ricecall.com)\n\n---\n\n祝大家玩得開心 :27: :32:"
                .into(),
            ..channel(1, "lobby", None)
        },
        Channel { is_category: true, ..channel(2, "唱歌區", None) },
        Channel {
            voice_mode: VoiceMode::Queue,
            user_limit: 20,
            announcement: "### 唱歌房規則\n\n- 一人一首，唱完請下麥\n- 請戴耳機，避免回音".into(),
            ..channel(3, "唱歌房", Some(2))
        },
        Channel { visibility: Visibility::Private, ..channel(4, "練唱包廂", Some(2)) },
        Channel { is_category: true, ..channel(5, "遊戲區", None) },
        Channel { user_limit: 5, ..channel(6, "開黑一隊", Some(5)) },
        Channel { user_limit: 5, visibility: Visibility::Member, ..channel(7, "開黑二隊", Some(5)) },
        Channel { visibility: Visibility::Readonly, ..channel(8, "－－－－－－－－－－", None) },
        Channel {
            announcement: "### 影片測試\n\n<yt data-yt='M7lc1UVf-VE'></yt>\n\n<tw data-tw='bobross'></tw>\n\n<kick data-kick='xqc'></kick>\n\n最後一行".into(),
            ..channel(9, "掛機睡覺", None)
        },
        Channel { voice_mode: VoiceMode::Admin, visibility: Visibility::Member, ..channel(10, "管理員會議室", None) },
    ]
}

fn members(people: &[User]) -> Vec<Member> {
    // user, nickname, permission, channel
    let places = [
        (1, None, SERVER_OWNER, Some(1)),
        (2, Some("小鹿（駐唱）"), SERVER_ADMIN, Some(1)),
        (3, None, CHANNEL_ADMIN, Some(1)),
        (4, None, MEMBER, Some(1)),
        (15, None, GUEST, Some(1)),
        (12, Some("星野☆"), CHANNEL_MOD, Some(3)),
        (10, None, MEMBER, Some(3)),
        (13, None, MEMBER, Some(3)),
        (7, Some("隔壁老王"), CHANNEL_ADMIN, Some(6)),
        (16, None, MEMBER, Some(6)),
        (5, None, MEMBER, Some(9)),
        (14, None, MEMBER, Some(9)),
        (6, None, MEMBER, Some(9)),
        (8, None, MEMBER, None),
        (9, Some("凱文"), MEMBER, None),
        (11, None, MEMBER, None),
    ];
    places
        .into_iter()
        .map(|(id, nickname, permission, channel): (Id, Option<&str>, u8, Option<Id>)| Member {
            user: people[id as usize - 1].clone(),
            nickname: nickname.map(Into::into),
            permission,
            highest: 0,
            contribution: 600 - id * 31,
            joined_at: now() - i64::from(id) * 23 * DAY,
            channel,
            entered_at: 0,
            is_text_muted: id == 15,
            is_voice_muted: id == 15,
            is_speaking: matches!(id, 2 | 12 | 7),
            blocked_until: (id == 11).then_some(-1),
            channel_block: (id == 14).then(|| (1, now() + 5 * HOUR)),
        })
        .collect()
}

fn message(member: &Member, content: &str, at: i64) -> Message {
    Message {
        kind: MessageKind::General,
        sender: Some(Sender {
            id: member.user.id,
            name: member.display_name().into(),
            gender: member.user.gender,
            permission: member.permission,
            vip: member.user.vip,
        }),
        content: content.into(),
        at,
        about: None,
    }
}

fn notice(kind: MessageKind, content: &str, at: i64) -> Message {
    Message { kind, sender: None, content: content.into(), at, about: None }
}

fn device(name: &str) -> Device {
    Device { id: name.to_owned(), name: name.to_owned() }
}

pub fn store() -> Store {
    let people = people();
    let person = |id: Id| people[id as usize - 1].clone();
    let members = members(&people);
    let member = |id: Id| members.iter().find(|member| member.user.id == id).unwrap();
    let start = now() - 9 * MINUTE;

    let messages = vec![
        notice(MessageKind::Info, "歡迎來到米飯小棧", start - 30),
        message(member(2), "大家晚安 :1:", start),
        message(member(2), "今天唱歌房八點開始排麥喔", start + 12),
        message(member(3), "收到，我先去吃飯", start + 70),
        message(member(4), "有人要一起**開黑**嗎？還缺兩個", start + 130),
        message(member(1), "我可以！等我五分鐘", start + 160),
        message(member(4), "好耶 :24: :32:", start + 171),
        notice(MessageKind::Event, "晴空小鹿 將 路過的訪客 禁止發言", start + 240),
        message(member(2), "歌單在這裡：<a href=\"https://example.com/songs\">https://example.com/songs</a> <span style=\"font-size: 16px; color: #e0457b\">今晚<strong>必唱</strong></span>", start + 300),
        message(member(3), "這首歌的歌詞很長，我貼一段給大家看看：夜色慢慢暗下來，路燈一盞一盞亮起，我們沿著河邊走，聊著今天發生的事情。", start + 380),
        message(member(1), "好聽 :47:", start + 420),
    ];

    let friend = |id: Id, note: &str, relation: Relation, group: Option<Id>, server: Option<Id>| Friend {
        user: person(id),
        note: note.into(),
        relation,
        is_blocked: false,
        group,
        server,
    };
    let friends = vec![
        friend(2, "", Relation::Friend, None, Some(1)),
        friend(3, "阿哲（同事）", Relation::Friend, None, None),
        friend(4, "", Relation::Friend, None, Some(3)),
        friend(8, "", Relation::Friend, None, None),
        friend(16, "", Relation::Pending, None, None),
        friend(5, "", Relation::Friend, Some(1), None),
        friend(7, "", Relation::Friend, Some(1), Some(2)),
        friend(9, "", Relation::Friend, Some(1), None),
        friend(12, "", Relation::Friend, Some(2), None),
        friend(6, "", Relation::Friend, Some(2), None),
        friend(13, "", Relation::Stranger, None, None),
        Friend { is_blocked: true, ..friend(11, "", Relation::Friend, None, None) },
    ];

    let activity = |id: Id, content: &str, ago: i64| Activity { user: person(id), content: content.into(), at: now() - ago };
    let activities = vec![
        activity(2, "更新了個性簽名：晚上八點唱歌房見", 12 * MINUTE),
        activity(4, "加入了語音群「開黑俱樂部」", HOUR),
        activity(7, "升到了 56 級", 3 * HOUR),
        activity(12, "更新了頭像", 8 * HOUR),
        activity(5, "更新了個性簽名：Sleep is for the weak.", DAY),
        activity(3, "建立了語音群「午休聊天室」", 2 * DAY),
        activity(6, "升到了 7 級", 5 * DAY),
    ];

    let direct_messages = vec![
        (2, message(member(2), "在嗎？", now() - DAY - 2 * HOUR)),
        (2, message(member(1), "在，怎麼了", now() - DAY - 2 * HOUR + 40)),
        (2, message(member(2), "明天唱歌之夜的歌單你排好了嗎 :19:", now() - 8 * MINUTE)),
        (2, message(member(1), "快好了，等等傳給你", now() - 7 * MINUTE)),
        (2, message(member(2), "太好了，辛苦你了 :38:", now() - 6 * MINUTE)),
        (4, message(member(4), "晚上打遊戲嗎？", now() - 3 * HOUR)),
    ];

    let announcement = |title: &str, category: &str, days: i64, content: &str| Announcement {
        id: days + 1,
        title: title.into(),
        image: String::new(),
        content: content.into(),
        category: category.into(),
        at: now() - days * DAY,
    };
    let announcements = vec![
        announcement(
            "Rust 試作版登場",
            "update",
            1,
            "# 這是用純 Rust 寫的 RiceCall\n\n這一版只有畫面，資料都是假的。\n\n## 可以試試看\n\n- 切換首頁、好友、語音群\n- 在頻道上按右鍵\n- 打開系統設定\n\n**還不能**連線、登入或語音。",
        ),
        announcement("歡慶聖誕活動開跑", "event", 4, "活動期間每天登入都有小禮物。\n\n1. 進入任一語音群\n2. 待滿三十分鐘\n3. 領取徽章"),
        announcement("系統維護通知", "system", 9, "維護期間無法連線，造成不便敬請見諒。"),
    ];

    let event = |kind, member: Id, from, to, ago: i64| {
        let member = members.iter().find(|other| other.user.id == member).expect("a member").clone();
        ChannelEvent { kind, member, from, to, at: now() - ago }
    };
    let channel_events = vec![
        event(EventKind::Join, 15, None, Some(1), 2 * MINUTE),
        event(EventKind::Move, 12, Some(1), Some(3), 6 * MINUTE),
        event(EventKind::Move, 7, Some(1), Some(6), 11 * MINUTE),
        event(EventKind::Leave, 8, Some(1), None, 15 * MINUTE),
        event(EventKind::Join, 13, None, Some(3), 21 * MINUTE),
        event(EventKind::Leave, 9, Some(9), None, 40 * MINUTE),
    ];

    Store {
        user: person(1),
        friend_groups: vec![FriendGroup { id: 1, name: "遊戲夥伴".into() }, FriendGroup { id: 2, name: "唱歌的朋友".into() }],
        activities,
        friend_applications: vec![
            Application { sender: person(10), description: "你好，我們昨天在唱歌房見過！".into(), at: now() - 2 * HOUR },
            Application { sender: person(14), description: "可以加個好友嗎？".into(), at: now() - DAY },
        ],
        invitations: vec![
            Invitation { server: 4, description: "一起來唱老歌吧".into(), at: now() - 5 * HOUR },
            Invitation { server: 5, description: "".into(), at: now() - 3 * DAY },
        ],
        announcements,
        servers: servers(),
        recommended: (20..27).chain(40..42).collect(),
        channel: 1,
        channels: channels(),
        member_applications: vec![
            Application { sender: person(15), description: "朋友介紹來的，想加入一起玩".into(), at: now() - 30 * MINUTE },
            Application { sender: person(14), description: "喜歡唱歌".into(), at: now() - DAY },
        ],
        channel_events,
        messages,
        channel_joined_at: now(),
        direct_messages,
        queue: vec![12, 10, 13],
        latency: 38,
        friends,
        members,
        ..store_of_devices()
    }
}

/// The team and the devices, which do not belong to the people.
pub fn store_of_devices() -> Store {
    Store {
        staff: vec![
            Staff { title: "project-owner", contact: "Rice", ricecall: "10001", github: "NerdyHomeReOpen", discord: "0" },
            Staff { title: "official-staff", contact: "Momo", ricecall: "10002", github: "", discord: "0" },
            Staff { title: "developer", contact: "Taro", ricecall: "", github: "NerdyHomeReOpen", discord: "0" },
            Staff { title: "machine-network", contact: "Nori", ricecall: "10004", github: "", discord: "" },
        ],
        input_devices: ["內建麥克風", "USB 耳機麥克風"].map(device).to_vec(),
        output_devices: ["內建喇叭", "USB 耳機"].map(device).to_vec(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user in a channel with these settings and this permission.
    fn writer(permission: u8, change: impl FnOnce(&mut Channel)) -> Store {
        let mut store = store();
        let id = store.servers[0].id;
        store.join_server(id);
        store.servers[0].permission = permission;
        let channel = store.channel;
        change(store.channels.iter_mut().find(|other| other.id == channel).unwrap());
        store
    }

    #[test]
    fn guests_wait_before_they_write() {
        let mut store = writer(permission::GUEST, |channel| (channel.guest_text_wait, channel.guest_text_gap, channel.guest_text_max) = (10, 5, 100));
        let start = store.channel_joined_at;
        assert_eq!((store.may_write(start + 9), store.may_write(start + 10), store.text_max()), (false, true, 100));
        store.last_message_at = start + 20;
        assert_eq!((store.may_write(start + 24), store.may_write(start + 25)), (false, true));
        assert!(writer(permission::MEMBER, |channel| channel.guest_text_wait = 10).may_write(start));
    }

    #[test]
    fn a_channel_can_be_closed_for_texts() {
        let late = now() + 1000;
        assert!(!writer(permission::GUEST, |channel| channel.forbid_guest_text = true).may_write(late));
        assert!(writer(permission::MEMBER, |channel| channel.forbid_guest_text = true).may_write(late));
        assert!(!writer(permission::MEMBER, |channel| channel.forbid_text = true).may_write(late));
        assert!(writer(permission::CHANNEL_MOD, |channel| channel.forbid_text = true).may_write(late));
    }
}
