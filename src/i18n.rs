//! The texts of the App (`RiceCallStaticJson/docs/locales`) in the language the user chose.
//!
//! Keys work like in the App: `t("home")` reads `app.json`, `t("message:join-server")` another file.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// Code and name of each language, in the order of the menu.
pub const LOCALES: [(&str, &str); 9] = [
    ("zh-TW", "繁體中文"),
    ("zh-CN", "简体中文"),
    ("en-US", "English"),
    ("ja-JP", "日本語"),
    ("ru-RU", "Русский"),
    ("pt-BR", "Português"),
    ("es-ES", "Español"),
    ("fa-IR", "فارسی"),
    ("tr-TR", "Türkçe"),
];
/// The language for texts that another one does not have.
const DEFAULT: &str = "zh-TW";

type Table = HashMap<String, String>;

struct Texts {
    locale: &'static str,
    chosen: Rc<Table>,
    default: Rc<Table>,
}

thread_local! {
    static TEXTS: RefCell<Texts> = RefCell::new({
        let default = Rc::new(load(DEFAULT));
        Texts { locale: DEFAULT, chosen: default.clone(), default }
    });
}

fn load(locale: &str) -> Table {
    let mut texts = Table::new();
    let packed = PACKED.iter().find(|(code, _)| *code == locale).expect("a known language").1;
    let json = miniz_oxide::inflate::decompress_to_vec(packed).expect("packed by build.rs");
    let files: Value = serde_json::from_slice(&json).expect("checked by the build");
    for (file, table) in files.as_object().into_iter().flatten() {
        let prefix = if file == "app" { String::new() } else { format!("{file}:") };
        flatten(&mut texts, &prefix, table);
    }
    texts
}

/// Nested texts get a key with dots, like in i18next.
fn flatten(texts: &mut Table, prefix: &str, value: &Value) {
    for (key, value) in value.as_object().into_iter().flatten() {
        match value {
            Value::String(text) => drop(texts.insert(format!("{prefix}{key}"), text.clone())),
            _ => flatten(texts, &format!("{prefix}{key}."), value),
        }
    }
}

pub fn locale() -> &'static str {
    TEXTS.with_borrow(|texts| texts.locale)
}

/// Switches to a language; codes that do not exist change nothing.
pub fn set_locale(code: &str) {
    let Some((code, _)) = LOCALES.iter().find(|(known, _)| *known == code) else { return };
    TEXTS.with_borrow_mut(|texts| {
        if texts.locale != *code {
            texts.locale = code;
            texts.chosen = if *code == DEFAULT { texts.default.clone() } else { Rc::new(load(code)) };
        }
    });
}

/// The language that fits a tag of the operating system such as `en-GB`, `zh-Hant-HK` or `pt`.
pub fn match_locale(tag: &str) -> Option<&'static str> {
    let tag = tag.to_lowercase().replace('_', "-");
    let mut parts = tag.split(['-', '.']);
    let language = parts.next()?;
    if language == "zh" {
        return Some(if parts.any(|part| ["hans", "cn", "sg"].contains(&part)) { "zh-CN" } else { "zh-TW" });
    }
    LOCALES.iter().map(|(code, _)| *code).find(|code| code.split('-').next() == Some(language))
}

pub fn system_locale() -> &'static str {
    sys_locale::get_locales().find_map(|tag| match_locale(&tag)).unwrap_or(DEFAULT)
}

/// The text of `key`, or the key itself when there is none (i18next does the same).
pub fn t(key: &str) -> String {
    let text = TEXTS.with_borrow(|texts| texts.chosen.get(key).or_else(|| texts.default.get(key)).cloned());
    text.unwrap_or_else(|| key.split_once(':').map_or(key, |(_, k)| k).to_owned())
}

/// Like [`t`], with `{{0}}`, `{{1}}`, … replaced by `args`.
pub fn tf(key: &str, args: &[&str]) -> String {
    let mut text = t(key);
    for (index, arg) in args.iter().enumerate() {
        text = text.replace(&format!("{{{{{index}}}}}"), arg).replace(&format!("{{{{ {index} }}}}"), arg);
    }
    text
}

/// Like [`t`], with `{{name}}` replaced by the word for `name`.
pub fn named(key: &str, words: &[(String, String)]) -> String {
    let text = t(key);
    let (mut result, mut rest) = (String::new(), text.as_str());
    while let Some((before, name, after)) = rest.split_once("{{").and_then(|(before, rest)| rest.split_once("}}").map(|(name, after)| (before, name, after))) {
        result.push_str(before);
        // i18next allows a sign that turns its own escaping off, and a format after a comma.
        let name = name.trim().trim_start_matches('-').split(',').next().unwrap_or_default().trim();
        result.push_str(words.iter().find(|(known, _)| known == name).map_or("", |(_, word)| word));
        rest = after;
    }
    result + rest
}

/// Keys of one file in alphabetical order, without its prefix.
pub fn keys(prefix: &str) -> Vec<String> {
    let mut keys: Vec<String> = TEXTS.with_borrow(|texts| texts.default.keys().filter_map(|key| key.strip_prefix(prefix)).map(str::to_owned).collect());
    keys.sort_unstable();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_texts() {
        for (code, _) in LOCALES {
            set_locale(code);
            assert_eq!(locale(), code);
            assert_ne!(t("home"), "home", "{code}");
            assert_ne!(t("system:exit"), "exit", "{code}");
        }
        set_locale("xx-XX");
        assert_eq!(locale(), "tr-TR");
    }

    #[test]
    fn tags_of_the_system_pick_a_language() {
        let tags = ["en-GB", "zh-Hant-HK", "zh_CN.UTF-8", "zh-Hans-TW", "pt", "de-DE"];
        assert_eq!(tags.map(match_locale), [Some("en-US"), Some("zh-TW"), Some("zh-CN"), Some("zh-CN"), Some("pt-BR"), None]);
    }
}
