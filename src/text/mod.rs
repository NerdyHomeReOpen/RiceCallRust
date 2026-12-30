//! What people write: HTML with a few allowed tags, Markdown, and the text of the editors.

pub mod code;
pub mod html;
pub mod invites;
pub mod rich;

use std::ops::Range;

/// The App's own emoji have the codes 1 to 61. There is no 28.
pub const EMOJI: std::ops::RangeInclusive<u32> = 1..=61;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emoji {
    /// One of the App's own pictures.
    Own(u32),
    /// A character that the system draws. The App writes its code in hexadecimal and shows a picture from the web.
    Face(char),
}

impl Emoji {
    fn from_code(code: &str) -> Option<Self> {
        if let Some(own) = code.parse().ok().filter(|code| EMOJI.contains(code) && *code != 28) {
            return Some(Self::Own(own));
        }
        let is_hex = (4..=5).contains(&code.len()) && code.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
        let face = is_hex.then(|| u32::from_str_radix(code, 16).ok()).flatten().filter(|code| matches!(code, 0x203c..=0x3299 | 0x1f004..=0x1faff));
        face.and_then(char::from_u32).map(Self::Face)
    }
}

/// `:code:` of a known emoji that no letter or digit touches.
pub fn find_emoji(text: &str) -> Option<(Range<usize>, Emoji)> {
    let mut from = 0;
    while let Some(start) = text[from..].find(':').map(|at| at + from) {
        let after = &text[start + 1..];
        if let Some(length) = after.find(':') {
            let code = &after[..length];
            let end = start + 1 + length + 1;
            let is_free = |c: Option<char>| !c.is_some_and(|c| c.is_ascii_alphanumeric());
            if let Some(emoji) = Emoji::from_code(code)
                && is_free(text[..start].chars().next_back())
                && is_free(text[end..].chars().next())
            {
                return Some((start..end, emoji));
            }
        }
        from = start + 1;
    }
    None
}

pub fn find_url(text: &str) -> Option<Range<usize>> {
    let start = ["https://", "http://"].iter().filter_map(|scheme| text.find(scheme)).min()?;
    let end = text[start..].find(|c: char| c.is_whitespace() || !c.is_ascii()).map_or(text.len(), |length| start + length);
    let end = start + text[start..end].trim_end_matches(['.', ',', ')', '!', '?']).len();
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_need_a_known_code_without_letters_around() {
        assert_eq!(find_emoji("hi :1: there"), Some((3..6, Emoji::Own(1))));
        assert_eq!(find_emoji("12:30:45"), None);
        assert_eq!(find_emoji("a :1f600:"), Some((2..9, Emoji::Face('😀'))));
        assert_eq!(find_emoji(":28: :99: :27:"), Some((10..14, Emoji::Own(27))));
    }

    #[test]
    fn addresses_end_before_punctuation_and_chinese() {
        assert_eq!(find_url("see https://a.tw/b."), Some(4..18));
        assert_eq!(find_url("在https://a.tw這裡"), Some(3..15));
        assert_eq!(find_url("nothing"), None);
    }
}
