//! The text of an editor: characters with a look, one line after the other.
//!
//! What an editor sends has the structure that Markdown gives the same text (`utils/editor-html.ts` of the App):
//! `<br>` between lines and a new `<p>` after a blank line. Lists, headings, quotes and code are written with their
//! Markdown marks and become tags when the text is sent.

use std::sync::Mutex;

use eframe::egui::Color32;

use super::{
    Emoji,
    html::{self, Node, escape},
};
use crate::{theme, video::Video};

/// Fonts an editor offers, with the names a browser gets.
pub const FONTS: [(&str, &str); 18] = [
    ("System Default", "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, \"Noto Sans TC\", \"Microsoft JhengHei\", \"Heiti TC\", \"LiHei Pro\", sans-serif"),
    ("Arial", "Arial, \"Helvetica Neue\", Helvetica, sans-serif"),
    ("Verdana", "Verdana, Geneva, Tahoma, sans-serif"),
    ("Tahoma", "Tahoma, Verdana, Geneva, sans-serif"),
    ("Trebuchet MS", "\"Trebuchet MS\", \"Lucida Grande\", \"Lucida Sans Unicode\", \"Lucida Sans\", sans-serif"),
    ("Impact", "Impact, Haettenschweiler, \"Arial Narrow Bold\", sans-serif"),
    ("Segoe UI", "\"Segoe UI\", Frutiger, \"Frutiger Linotype\", \"Dejavu Sans\", \"Helvetica Neue\", Arial, sans-serif"),
    ("Roboto", "Roboto, \"Helvetica Neue\", Arial, sans-serif"),
    ("Times New Roman", "\"Times New Roman\", Times, serif"),
    ("Georgia", "Georgia, \"Times New Roman\", Times, serif"),
    ("Garamond", "\"EB Garamond\", Garamond, \"Palatino Linotype\", \"Book Antiqua\", Palatino, serif"),
    ("Palatino", "\"Palatino Linotype\", \"Book Antiqua\", Palatino, serif"),
    ("Consolas", "Consolas, \"Andale Mono\", \"Lucida Console\", \"Liberation Mono\", Monaco, monospace"),
    ("Courier New", "\"Courier New\", Courier, \"Lucida Sans Typewriter\", \"Lucida Typewriter\", monospace"),
    ("Monaco", "Monaco, Menlo, \"Ubuntu Mono\", Consolas, source-code-pro, monospace"),
    ("微軟正黑體 (Microsoft JhengHei)", "\"Microsoft JhengHei\", \"Heiti TC\", sans-serif"),
    ("新細明體 (PMingLiU)", "\"PMingLiU\", \"LiSong Pro\", \"Songti TC\", serif"),
    ("標楷體 (KaiTi)", "\"KaiTi\", \"BiauKai\", \"DFKai-SB\", serif"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    #[default]
    Left,
    Center,
    Right,
}

/// How a character looks. `None` is what the place around the text has.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Look {
    pub size: Option<f32>,
    pub color: Option<Color32>,
    /// Place in [`FONTS`].
    pub font: Option<u8>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    /// Holds for the whole paragraph; its first character counts.
    pub side: Option<Side>,
}

pub type Char = (char, Look);

/// An emoji of the App is one character of a private range while it is in an editor.
const EMOJI: u32 = 0xF_0000;

pub fn emoji(code: u32) -> char {
    char::from_u32(EMOJI + code).unwrap_or(' ')
}

pub fn emoji_code(c: char) -> Option<u32> {
    (c as u32).checked_sub(EMOJI).filter(|code| (1..1000).contains(code))
}

/// A picture in an editor is one character too, of the next private range; it counts up through this list.
const PICTURE: u32 = 0x10_0000;
static PICTURES: Mutex<Vec<Picture>> = Mutex::new(Vec::new());

#[derive(Clone, PartialEq)]
pub struct Picture {
    pub address: String,
    pub alt: String,
    /// The picture stands for this video, which plays only where the text is shown.
    video: Option<Video>,
}

/// The character for a picture.
pub fn picture(address: &str, alt: &str) -> char {
    character(Picture { address: address.to_owned(), alt: alt.to_owned(), video: None })
}

fn character(wanted: Picture) -> char {
    let mut pictures = PICTURES.lock().unwrap();
    let index = pictures.iter().position(|picture| *picture == wanted).unwrap_or_else(|| {
        pictures.push(wanted);
        pictures.len() - 1
    });
    char::from_u32(PICTURE + index as u32).unwrap_or(' ')
}

pub fn picture_of(c: char) -> Option<Picture> {
    let index = (c as u32).checked_sub(PICTURE)?;
    PICTURES.lock().unwrap().get(index as usize).cloned()
}

pub fn is_in_editor(address: &str) -> bool {
    PICTURES.lock().unwrap().iter().any(|picture| picture.address == address)
}

/// Text with emoji written as `:1:` and pictures as their address, for the clipboard and for fields without looks.
pub fn plain(text: &str) -> String {
    written(text, |picture| picture.video.map_or(picture.address, |video| video.address()))
}

fn written(text: &str, picture: impl Fn(Picture) -> String) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut result, c| {
        match (emoji_code(c), picture_of(c)) {
            (Some(code), _) => result.push_str(&format!(":{code}:")),
            (_, Some(found)) => result.push_str(&picture(found)),
            _ => result.push(c),
        }
        result
    })
}

fn picture_tag(picture: Picture) -> String {
    if let Some(video) = picture.video {
        return video.tag();
    }
    let (address, alt) = (escape(&picture.address), escape(&picture.alt));
    format!("<img src=\"{address}\" data-image=\"{address}\" alt=\"{alt}\">")
}

/// The other way round.
pub fn with_emoji(text: &str) -> String {
    let (mut result, mut rest) = (String::with_capacity(text.len()), text);
    while let Some((range, code)) = super::find_emoji(rest) {
        result.push_str(&rest[..range.start]);
        result.push(match code {
            Emoji::Own(code) => emoji(code),
            Emoji::Face(face) => face,
        });
        rest = &rest[range.end..];
    }
    result + rest
}

/// How many characters Main Service counts: line breaks, emoji and pictures add nothing.
pub fn length(text: &str) -> usize {
    text.chars().filter(|c| *c != '\n' && emoji_code(*c).is_none() && picture_of(*c).is_none()).count()
}

/// The colour of a CSS value, as far as editors write them.
pub fn css_color(value: &str) -> Option<Color32> {
    let value = value.trim().to_ascii_lowercase();
    if let Some(digits) = value.strip_prefix('#') {
        let long: String = if digits.len() == 3 { digits.chars().flat_map(|c| [c, c]).collect() } else { digits.to_owned() };
        return theme::hex(&format!("#{long}"));
    }
    if let Some(inner) = value.strip_prefix("rgba(").or_else(|| value.strip_prefix("rgb(")).and_then(|rest| rest.strip_suffix(')')) {
        let parts: Vec<f32> = inner.split([',', ' ', '/']).filter(|part| !part.is_empty()).filter_map(|part| part.parse().ok()).collect();
        let [r, g, b, ..] = parts[..] else { return None };
        return Some(Color32::from_rgb(r as u8, g as u8, b as u8));
    }
    let names = [
        ("black", 0x00_0000), ("white", 0xff_ffff), ("red", 0xff_0000), ("green", 0x00_8000), ("blue", 0x00_00ff), ("yellow", 0xff_ff00), ("orange", 0xff_a500),
        ("purple", 0x80_0080), ("pink", 0xff_c0cb), ("gray", 0x80_8080), ("grey", 0x80_8080), ("cyan", 0x00_ffff), ("magenta", 0xff_00ff), ("brown", 0xa5_2a2a),
    ];
    names.into_iter().find(|(name, _)| *name == value).map(|(_, rgb)| theme::rgb(rgb))
}

/// The font of a CSS list, when it is one of [`FONTS`].
pub fn css_font(value: &str) -> Option<u8> {
    let first = value.split(',').next()?.trim().trim_matches(['"', '\'']);
    FONTS.iter().position(|(name, list)| name.eq_ignore_ascii_case(first) || list.split(',').next().is_some_and(|name| name.trim_matches('"').eq_ignore_ascii_case(first))).map(|index| index as u8)
}

/// The sizes a text can have, in pixels. Others become the nearest one.
pub const SIZES: std::ops::RangeInclusive<f32> = 8.0..=24.0;

/// Pasted text brings the units and names of the program it comes from.
pub fn css_size(value: &str) -> Option<f32> {
    let value = value.to_ascii_lowercase();
    let pixels = match value.as_str() {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" | "xx-large" | "xxx-large" => 24.0,
        _ => {
            let (size, unit) = value.split_at(value.find(|c: char| c.is_ascii_alphabetic())?);
            let is_number = size.starts_with(|c: char| c.is_ascii_digit() || c == '.');
            size.parse::<f32>().ok().filter(|_| is_number)? * match unit {
                "px" => 1.0,
                "pt" => 4.0 / 3.0,
                "rem" => 12.0,
                _ => return None,
            }
        }
    };
    Some(pixels.clamp(*SIZES.start(), *SIZES.end()))
}

/// Adds what a tag says to the look around it.
pub fn look_of(element: &html::Element, around: Look) -> Look {
    let mut look = around;
    match element.name.as_str() {
        "strong" | "b" => look.bold = true,
        "em" | "i" => look.italic = true,
        "u" => look.underline = true,
        "s" | "del" => look.strike = true,
        "code" => look.code = true,
        _ => {}
    }
    look.size = element.style("font-size").and_then(css_size).or(look.size);
    look.color = element.style("color").and_then(css_color).or(look.color);
    look.font = element.style("font-family").and_then(css_font).or(look.font);
    look.side = match element.style("text-align") {
        Some("left") => Some(Side::Left),
        Some("center") => Some(Side::Center),
        Some("right") => Some(Side::Right),
        _ => look.side,
    };
    look
}

// ---------------------------------------------------------------------------------------------------------------------
// From HTML
// ---------------------------------------------------------------------------------------------------------------------

/// The text of an editor for something that was saved before.
pub fn from_html(text: &str) -> Vec<Char> {
    let mut reader = Reader::default();
    reader.nodes(&html::parse(text), Look::default(), "");
    let last = reader.chars.iter().rposition(|(c, _)| *c != '\n').map_or(0, |last| last + 1);
    reader.chars.truncate(last);
    reader.chars
}

#[derive(Default)]
struct Reader {
    chars: Vec<Char>,
}

impl Reader {
    fn push(&mut self, text: &str, look: Look) {
        self.chars.extend(with_emoji(text).chars().map(|c| (c, look)));
    }

    /// Ends the line, and with `is_apart` adds a blank one.
    fn separate(&mut self, is_apart: bool) {
        let count = self.chars.iter().rev().take_while(|(c, _)| *c == '\n').count();
        if !self.chars.is_empty() {
            self.chars.extend(std::iter::repeat_n(('\n', Look::default()), (1 + usize::from(is_apart)).saturating_sub(count)));
        }
    }

    /// `prefix` stands before every line, as in a quote.
    fn nodes(&mut self, nodes: &[Node], look: Look, prefix: &str) {
        for node in nodes {
            match node {
                Node::Text(text) => self.push(text, look),
                Node::Element(element) => self.element(element, look, prefix),
            }
        }
    }

    fn element(&mut self, element: &html::Element, around: Look, prefix: &str) {
        let look = look_of(element, around);
        match element.name.as_str() {
            "br" => {
                self.push("\n", look);
                self.push(prefix, Look::default());
            }
            "hr" => {
                self.separate(true);
                self.push("---", Look::default());
                self.separate(true);
            }
            "img" => {
                if let Some(address) = element.attribute("src") {
                    self.chars.push((picture(address, element.attribute("alt").unwrap_or_default()), look));
                }
            }
            "yt" | "tw" | "kick" => {
                if let Some(video) = Video::from_tag(element) {
                    self.separate(true);
                    self.chars.push((character(Picture { address: "play_swf.png".to_owned(), alt: String::new(), video: Some(video) }), Look::default()));
                    self.separate(true);
                }
            }
            // A link whose text is not its address is written the Markdown way, so that the address is not lost.
            "a" => {
                let start = self.chars.len();
                self.nodes(&element.children, look, prefix);
                let shown: String = self.chars[start..].iter().map(|(c, _)| *c).collect();
                let address = element.attribute("href").filter(|address| super::find_url(address) == Some(0..address.len()));
                if let Some(address) = address.filter(|address| !shown.is_empty() && *address != shown) {
                    self.chars.insert(start, ('[', look));
                    self.push(&format!("]({address})"), look);
                }
            }
            "p" | "h1" | "h2" | "h3" | "blockquote" => {
                let mark = match element.name.as_str() {
                    "h1" => "# ",
                    "h2" => "## ",
                    "h3" => "### ",
                    "blockquote" => "> ",
                    _ => "",
                };
                let is_first = self.chars.is_empty() || !prefix.is_empty() && self.ends_with(prefix);
                if !is_first && prefix.is_empty() {
                    self.separate(true);
                } else if !is_first {
                    self.separate(false);
                    self.push(&format!("{prefix}\n{prefix}"), Look::default());
                }
                self.push(mark, look);
                self.nodes(&element.children, look, &if mark == "> " { format!("{prefix}> ") } else { prefix.to_owned() });
                self.separate(prefix.is_empty());
            }
            "ul" | "ol" => {
                self.separate(prefix.is_empty());
                let mut number: u32 = element.attribute("start").and_then(|start| start.parse().ok()).unwrap_or(1);
                for child in &element.children {
                    let Node::Element(item) = child else { continue };
                    self.separate(false);
                    let mark = if element.name == "ol" { format!("{number}. ") } else { "- ".to_owned() };
                    self.push(&format!("{prefix}{mark}"), Look::default());
                    let indent = format!("{prefix}{}", " ".repeat(mark.len()));
                    let is_single = matches!(&item.children[..], [Node::Element(only)] if only.name == "p");
                    match &item.children[..] {
                        [Node::Element(only)] if is_single => self.nodes(&only.children, look_of(only, look), &indent),
                        children => self.nodes(children, look, &indent),
                    }
                    number += 1;
                }
                self.separate(prefix.is_empty());
            }
            "pre" => {
                self.separate(true);
                self.push(&format!("```{}\n", language_of(element)), Look::default());
                self.nodes(&element.children, around, "");
                self.separate(false);
                self.push("```", Look::default());
                self.separate(true);
            }
            _ => self.nodes(&element.children, look, prefix),
        }
    }

    fn ends_with(&self, text: &str) -> bool {
        text.chars().rev().eq(self.chars.iter().rev().take(text.chars().count()).map(|(c, _)| *c))
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// To HTML
// ---------------------------------------------------------------------------------------------------------------------

/// The HTML of a text that was `old` before it was edited; a text that stayed the same keeps its old form.
pub fn edited(old: &str, chars: &[Char]) -> String {
    let new = to_html(chars);
    if new == to_html(&from_html(old)) { old.to_owned() } else { new }
}

/// What the App sends or saves for the text of an editor.
pub fn to_html(chars: &[Char]) -> String {
    let lines: Vec<&[Char]> = chars.split(|(c, _)| *c == '\n').collect();
    blocks(&lines)
}

enum Mark {
    Heading(usize),
    Item { is_ordered: bool, start: u32 },
    Quote,
    Fence,
    Rule,
}

/// The Markdown mark at the start of a line, and how many characters it takes.
/// The language that a code block names, or nothing.
pub fn language_of(block: &super::html::Element) -> String {
    let code = block.children.iter().find_map(|node| if let Node::Element(code) = node { Some(code) } else { None });
    let class = code.or(Some(block)).and_then(|code| code.attribute("class")).unwrap_or_default();
    class.split_whitespace().find_map(|name| name.strip_prefix("language-")).unwrap_or_default().to_owned()
}

fn mark(line: &[Char]) -> Option<(Mark, usize)> {
    let text: String = line.iter().take(12).map(|(c, _)| *c).collect();
    let space = text.len() - text.trim_start_matches(' ').len();
    let text = &text[space..];
    if space > 3 {
        return None;
    }
    let has_more = line.len() > text.chars().count() + space;
    if text.starts_with("```") || text.starts_with("~~~") {
        return Some((Mark::Fence, line.len()));
    }
    if !has_more && text.trim_end().len() >= 3 && ['-', '*', '_'].iter().any(|c| text.trim_end().chars().all(|other| other == *c)) {
        return Some((Mark::Rule, line.len()));
    }
    let level = text.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&level) && text[level..].starts_with(' ') {
        return Some((Mark::Heading(level), space + level + 1));
    }
    if text.starts_with("- ") || text.starts_with("* ") || text.starts_with("+ ") {
        return Some((Mark::Item { is_ordered: false, start: 1 }, space + 2));
    }
    if let Some(quoted) = text.strip_prefix('>') {
        return Some((Mark::Quote, space + 1 + usize::from(quoted.starts_with(' '))));
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) && text[digits..].starts_with(". ") {
        return Some((Mark::Item { is_ordered: true, start: text[..digits].parse().ok()? }, space + digits + 2));
    }
    None
}

fn is_blank(line: &[Char]) -> bool {
    line.iter().all(|(c, _)| matches!(c, ' ' | '\t'))
}

fn blocks(lines: &[&[Char]]) -> String {
    let (mut result, mut at) = (String::new(), 0);
    while let Some(line) = lines.get(at) {
        if is_blank(line) {
            at += 1;
            continue;
        }
        // A picture on a line of its own is a block of its own, as in the App.
        let alone = |line: &[Char]| if let [(c, _)] = line { picture_of(*c) } else { None };
        if let Some(picture) = alone(line) {
            result.push_str(&picture_tag(picture));
            at += 1;
            continue;
        }
        let Some((found, length)) = mark(line) else {
            let count = lines[at..].iter().take_while(|line| !is_blank(line) && mark(line).is_none() && alone(line).is_none()).count();
            let paragraph = &lines[at..at + count];
            let texts: Vec<String> = paragraph.iter().map(|line| inline(line)).collect();
            result.push_str(&format!("<p{}>{}</p>", side_style(line), texts.join("<br>")));
            at += count;
            continue;
        };
        match found {
            Mark::Heading(level) => {
                result.push_str(&format!("<h{level}{}>{}</h{level}>", side_style(line), inline(&line[length..])));
                at += 1;
            }
            Mark::Rule => {
                result.push_str("<hr>");
                at += 1;
            }
            Mark::Fence => {
                let inside = &lines[at + 1..];
                let count = inside.iter().take_while(|line| !matches!(mark(line), Some((Mark::Fence, _)))).count();
                let code: Vec<String> = inside[..count].iter().map(|line| escape(&line.iter().map(|(c, _)| *c).collect::<String>())).collect();
                let fence: String = lines[at].iter().map(|(c, _)| *c).collect();
                let language = fence.trim_matches([' ', '`', '~']).split_whitespace().next().unwrap_or_default();
                let class = if language.is_empty() { String::new() } else { format!(" class=\"language-{}\"", escape(language)) };
                result.push_str(&format!("<pre><code{class}>{}</code></pre>", plain(&code.join("\n"))));
                at += count + 2;
            }
            Mark::Quote => {
                let count = lines[at..].iter().take_while(|line| matches!(mark(line), Some((Mark::Quote, _)))).count();
                let inside: Vec<&[Char]> = lines[at..at + count].iter().map(|line| &line[mark(line).map_or(0, |(_, length)| length)..]).collect();
                result.push_str(&format!("<blockquote>{}</blockquote>", blocks(&inside)));
                at += count;
            }
            Mark::Item { is_ordered, start } => {
                let name = if is_ordered { "ol" } else { "ul" };
                result.push_str(&if start == 1 { format!("<{name}>") } else { format!("<{name} start=\"{start}\">") });
                while let Some((Mark::Item { is_ordered: same, .. }, length)) = lines.get(at).and_then(|line| mark(line))
                    && same == is_ordered
                {
                    // Lines below that are indented belong to the item.
                    let count = lines[at + 1..].iter().take_while(|line| line.iter().take(length).all(|(c, _)| *c == ' ') && line.len() > length).count();
                    let rest: Vec<&[Char]> = lines[at + 1..=at + count].iter().map(|line| &line[length..]).collect();
                    result.push_str(&format!("<li>{}{}</li>", inline(&lines[at][length..]), blocks(&rest)));
                    at += count + 1;
                }
                result.push_str(&format!("</{name}>"));
            }
        }
    }
    result
}

fn side_style(line: &[Char]) -> &'static str {
    match line.first().and_then(|(_, look)| look.side) {
        Some(Side::Left) => " style=\"text-align: left\"",
        Some(Side::Center) => " style=\"text-align: center\"",
        Some(Side::Right) => " style=\"text-align: right\"",
        None => "",
    }
}

/// Characters of one line with the Markdown marks for bold, italic, strike and code turned into looks.
fn without_marks(line: &[Char]) -> Vec<Char> {
    let mut chars = line.to_vec();
    let marks: [(&str, fn(&mut Look)); 6] = [
        ("`", |look| look.code = true),
        ("**", |look| look.bold = true),
        ("__", |look| look.bold = true),
        ("~~", |look| look.strike = true),
        ("*", |look| look.italic = true),
        ("_", |look| look.italic = true),
    ];
    for (mark, apply) in marks {
        let sign: Vec<char> = mark.chars().collect();
        let mut from = 0;
        while let Some((start, end)) = find_pair(&chars, &sign, from) {
            for (_, look) in &mut chars[start + sign.len()..end] {
                apply(look);
            }
            chars.drain(end..end + sign.len());
            chars.drain(start..start + sign.len());
            from = end - sign.len();
        }
    }
    chars
}

/// Where a pair of `sign` starts and ends: text touches it inside, and none touches it outside.
fn find_pair(chars: &[Char], sign: &[char], from: usize) -> Option<(usize, usize)> {
    let is_sign = |at: usize| {
        chars.len() >= at + sign.len()
            && sign.iter().zip(&chars[at..]).all(|(sign, (c, look))| sign == c && !look.code)
            && chars.get(at + sign.len()).is_none_or(|(c, _)| *c != sign[0])
            && (at == 0 || chars[at - 1].0 != sign[0])
    };
    let is_space = |at: usize| chars.get(at).is_none_or(|(c, _)| c.is_whitespace());
    let is_word = |at: usize| chars.get(at).is_some_and(|(c, _)| c.is_ascii_alphanumeric());
    let starts = (from..chars.len()).filter(|at| is_sign(*at) && !is_space(at + sign.len()) && (*at == 0 || !is_word(at - 1)));
    for start in starts {
        let end = (start + sign.len() + 1..chars.len()).find(|at| is_sign(*at) && !is_space(at - 1) && !is_word(at + sign.len()));
        if let Some(end) = end {
            return Some((start, end));
        }
    }
    None
}

fn inline(line: &[Char]) -> String {
    let chars = without_marks(line);
    let text: String = chars.iter().map(|(c, _)| *c).collect();
    let (mut result, mut at) = (String::new(), 0);
    // Addresses become links, and so does the Markdown form `[text](address)`.
    let mut rest = text.as_str();
    while let Some(range) = super::find_url(rest) {
        let (before, address) = (&rest[..range.start], &rest[range.clone()]);
        let label = before.strip_suffix("](").filter(|_| rest[range.end..].starts_with(')')).and_then(|label| label.rfind('[').map(|start| start..label.len()));
        let place = |byte: usize| at + rest[..byte].chars().count();
        // What stands before the link, the shown text, and where the text goes on.
        let (start, shown, next) = match label {
            Some(label) if label.len() > 1 => (label.start, label.start + 1..label.end, range.end + 1),
            _ => (range.start, range.clone(), range.end),
        };
        result.push_str(&spans(&chars[at..place(start)]));
        let address = escape(address);
        result.push_str(&format!("<a target=\"_blank\" rel=\"noopener noreferrer nofollow\" href=\"{address}\">{}</a>", spans(&chars[place(shown.start)..place(shown.end)])));
        at = place(next);
        rest = &rest[next..];
    }
    result.push_str(&spans(&chars[at..]));
    result
}

fn spans(chars: &[Char]) -> String {
    let same = |a: &Char, b: &Char| Look { side: None, ..a.1 } == Look { side: None, ..b.1 };
    chars.chunk_by(same).map(|run| span(&run.iter().map(|(c, _)| *c).collect::<String>(), run[0].1)).collect()
}

fn span(text: &str, look: Look) -> String {
    let mut styles = Vec::new();
    if let Some(color) = look.color {
        let [r, g, b, _] = color.to_array();
        styles.push(format!("color: #{r:02x}{g:02x}{b:02x}"));
    }
    if let Some(font) = look.font {
        styles.push(format!("font-family: {}", FONTS[usize::from(font)].1));
    }
    if let Some(size) = look.size {
        styles.push(format!("font-size: {size}px"));
    }
    let mut result = written(&escape(text), picture_tag);
    for (is_on, name) in [(look.underline, "u"), (look.strike, "s"), (look.italic, "em"), (look.code, "code"), (look.bold, "strong")] {
        if is_on {
            result = format!("<{name}>{result}</{name}>");
        }
    }
    if styles.is_empty() { result } else { format!("<span style=\"{}\">{result}</span>", escape(&styles.join("; "))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html_of(text: &str) -> String {
        to_html(&text.chars().map(|c| (c, Look::default())).collect::<Vec<_>>())
    }

    #[test]
    fn a_blank_line_starts_a_paragraph() {
        assert_eq!(html_of("a\nb\n\n\nc\n"), "<p>a<br>b</p><p>c</p>");
        assert_eq!(html_of("  \n"), "");
    }

    #[test]
    fn pictures_keep_their_address() {
        let html = "<p>a</p><img src=\"http://localhost:4500/a.webp\" data-image=\"http://localhost:4500/a.webp\" alt=\"cat &amp; dog\"><p>b</p>";
        let chars = from_html(html);
        assert_eq!(chars.iter().filter(|(c, _)| picture_of(*c).is_some()).count(), 1);
        assert_eq!(to_html(&chars), html);
        assert_eq!(plain(&chars.iter().map(|(c, _)| *c).collect::<String>()).trim(), "a\n\nhttp://localhost:4500/a.webp\n\nb");
    }

    #[test]
    fn marks_become_tags() {
        assert_eq!(html_of("# a\nb"), "<h1>a</h1><p>b</p>");
        assert_eq!(html_of("- a\n- b\n\n3. c\n4. d"), "<ul><li>a</li><li>b</li></ul><ol start=\"3\"><li>c</li><li>d</li></ol>");
        assert_eq!(html_of("> a\n> b\nc"), "<blockquote><p>a<br>b</p></blockquote><p>c</p>");
        assert_eq!(html_of("```\na < b\n\nc\n```\nd"), "<pre><code>a &lt; b\n\nc</code></pre><p>d</p>");
        assert_eq!(html_of("a\n---\nb"), "<p>a</p><hr><p>b</p>");
        assert_eq!(html_of("-a\n#b\n1.c"), "<p>-a<br>#b<br>1.c</p>");
    }

    #[test]
    fn marks_in_a_line_become_tags() {
        assert_eq!(html_of("a **b** *c* ~~d~~ `*e*`"), "<p>a <strong>b</strong> <em>c</em> <s>d</s> <code>*e*</code></p>");
        assert_eq!(html_of("2 * 3 * 4, a_b_c, **"), "<p>2 * 3 * 4, a_b_c, **</p>");
        assert_eq!(html_of("***a***"), "<p>***a***</p>");
    }

    #[test]
    fn looks_become_styles() {
        let look = Look { color: Some(Color32::BLACK), size: Some(13.0), ..Default::default() };
        let mut chars: Vec<Char> = "hi ".chars().map(|c| (c, look)).collect();
        chars.push((emoji(1), look));
        chars.push(('!', Look { bold: true, ..look }));
        assert_eq!(to_html(&chars), "<p><span style=\"color: #000000; font-size: 13px\">hi :1:</span><span style=\"color: #000000; font-size: 13px\"><strong>!</strong></span></p>");
    }

    #[test]
    fn addresses_become_links() {
        assert_eq!(
            html_of("看 https://a.tw/?b=1&c=2。"),
            "<p>看 <a target=\"_blank\" rel=\"noopener noreferrer nofollow\" href=\"https://a.tw/?b=1&amp;c=2\">https://a.tw/?b=1&amp;c=2</a>。</p>"
        );
    }

    #[test]
    fn markdown_links_become_links() {
        let link = "<a target=\"_blank\" rel=\"noopener noreferrer nofollow\" href=\"https://a.tw\">";
        assert_eq!(html_of("看 [這 裡](https://a.tw)，好"), format!("<p>看 {link}這 裡</a>，好</p>"));
        assert_eq!(html_of("[](https://a.tw) [b"), format!("<p>[]({link}https://a.tw</a>) [b</p>"));
        assert_eq!(to_html(&from_html(&format!("<p>{link}site</a></p>"))), format!("<p>{link}site</a></p>"));
    }

    #[test]
    fn a_video_between_the_text_stays_when_the_text_is_edited() {
        let saved = "<p>a</p><yt data-yt='abc-1' width='400' height='300'></yt><p>b</p>";
        let mut chars = from_html(saved);
        chars.push(('!', Look::default()));
        let edited = edited(saved, &chars);
        assert!(edited.contains("<yt data-yt='abc-1' width='400' height='300'></yt>"), "{edited}");
        assert!(edited.contains("b!"), "{edited}");
    }

    #[test]
    fn saved_text_can_be_edited_again() {
        for html in [
            "<p>a<br>b</p><p>c</p>",
            "<h2>a</h2><ul><li>b</li><li><strong>c</strong></li></ul><p>d</p>",
            "<blockquote><p>a<br>b</p><p>c</p></blockquote><p>d</p>",
            "<p style=\"text-align: center\"><span style=\"color: #ff0000; font-size: 20px\">a :1: b</span></p>",
            "<p><span style=\"font-family: Georgia, &quot;Times New Roman&quot;, Times, serif\">a</span></p>",
            "<ol><li>a<ul><li>b</li></ul></li><li>c</li></ol>",
            "<pre><code>a\n\nb</code></pre>",
            "<pre><code class=\"language-js\">a\nb</code></pre>",
        ] {
            assert_eq!(to_html(&from_html(html)), html);
        }
        let text: String = from_html("# a\n\n- b").iter().map(|(c, _)| *c).collect();
        assert_eq!(text, "# a\n\n- b");
    }

    #[test]
    fn line_breaks_and_emoji_do_not_count() {
        assert_eq!(length(&format!("a\nb{}", emoji(5))), 2);
        assert_eq!(plain(&format!("a{}", emoji(5))), "a:5:");
    }

    #[test]
    fn css_values_can_be_read() {
        assert_eq!(css_color("rgb(1, 2, 3)"), Some(Color32::from_rgb(1, 2, 3)));
        assert_eq!(css_color("#f00"), Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(css_color("url(x)"), None);
        assert_eq!((css_font("Georgia, serif"), css_font("\"KaiTi\""), css_font("Nothing")), (Some(9), Some(17), None));
        assert_eq!(["20px", "9999px", "1px", "2em"].map(css_size), [Some(20.0), Some(24.0), Some(8.0), None]);
        assert_eq!(["9PT", "1.5rem", ".5px", "-3px", "large", "xxx-large"].map(css_size), [Some(12.0), Some(18.0), Some(8.0), None, Some(18.0), Some(24.0)]);
    }
}
