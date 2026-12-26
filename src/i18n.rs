//! Traditional Chinese texts of the App (`RiceCallStaticJson/docs/locales/zh-TW`).
//!
//! Keys work like in the App: `t("home")` reads `app.json`, `t("message:join-server")` another file.

use std::{collections::HashMap, sync::LazyLock};

use serde_json::Value;

type Table = HashMap<String, String>;

static TEXTS: LazyLock<Table> = LazyLock::new(|| {
    let files = [
        ("", include_str!("../assets/locales/app.json")),
        ("message:", include_str!("../assets/locales/message.json")),
        ("system:", include_str!("../assets/locales/system.json")),
        ("badge:", include_str!("../assets/locales/badge.json")),
        ("country:", include_str!("../assets/locales/country.json")),
        ("position:", include_str!("../assets/locales/position.json")),
    ];
    let mut texts = Table::new();
    for (prefix, json) in files {
        let table: Value = serde_json::from_str(json).expect("locale file");
        flatten(&mut texts, prefix, &table);
    }
    texts
});

/// Nested texts get a key with dots, like in i18next.
fn flatten(texts: &mut Table, prefix: &str, value: &Value) {
    for (key, value) in value.as_object().into_iter().flatten() {
        match value {
            Value::String(text) => drop(texts.insert(format!("{prefix}{key}"), text.clone())),
            _ => flatten(texts, &format!("{prefix}{key}."), value),
        }
    }
}

/// The text of `key`, or the key itself when there is none (i18next does the same).
pub fn t(key: &str) -> String {
    TEXTS.get(key).cloned().unwrap_or_else(|| key.split_once(':').map_or(key, |(_, k)| k).to_owned())
}

/// Like [`t`], with `{{0}}`, `{{1}}`, … replaced by `args`.
pub fn tf(key: &str, args: &[&str]) -> String {
    let mut text = t(key);
    for (index, arg) in args.iter().enumerate() {
        text = text.replace(&format!("{{{{{index}}}}}"), arg).replace(&format!("{{{{ {index} }}}}"), arg);
    }
    text
}

/// Keys of one file in alphabetical order, without its prefix.
pub fn keys(prefix: &str) -> Vec<String> {
    let mut keys: Vec<String> = TEXTS.keys().filter_map(|key| key.strip_prefix(prefix)).map(str::to_owned).collect();
    keys.sort_unstable();
    keys
}
