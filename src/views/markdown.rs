//! Shows Markdown the way `.markdown-content` of the App does: messages, announcements, notices.

use std::ops::Range;

use eframe::egui::vec2;
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use super::{emoji, open_url};
use crate::{
    dom::{El, Run, div, rich},
    i18n::t,
};

/// How wide pictures may become.
#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Small,
    Big,
}

/// Inline state while walking through a paragraph.
#[derive(Default, Clone)]
struct Style {
    bold: u32,
    italic: u32,
    strike: u32,
    link: Option<String>,
}

impl Style {
    fn run(&self, text: String, is_code: bool) -> Run {
        let mut classes = String::new();
        if self.bold > 0 {
            classes += "font-bold ";
        }
        if self.italic > 0 {
            classes += "italic ";
        }
        if self.strike > 0 {
            classes += "line-through ";
        }
        if is_code {
            classes += "font-mono text-[12px] bg-hover ";
        }
        match self.link.clone() {
            Some(url) => {
                classes += "text-text-link hover:text-text-link-hover hover:underline cursor-pointer";
                Run::link(text, classes, move |_, event| open_url(&event.ctx, &url))
            }
            None => Run::text(text, classes),
        }
    }
}

/// Splits `:1:` emoji and bare web addresses out of a text.
fn push_text(runs: &mut Vec<Run>, style: &Style, text: &str) {
    let mut rest = text;
    while !rest.is_empty() {
        let emoji = find_emoji(rest);
        let url = if style.link.is_none() { find_url(rest) } else { None };
        let first = match (&emoji, &url) {
            (Some((range, _)), Some(link)) if link.start < range.start => None,
            (Some(found), _) => Some(found.clone()),
            _ => None,
        };
        if let Some((range, code)) = first {
            if range.start > 0 {
                runs.push(style.run(rest[..range.start].to_owned(), false));
            }
            runs.push(Run::image(format!("smiles/{code}.gif"), vec2(19.0, 19.0)));
            rest = &rest[range.end..];
        } else if let Some(range) = url {
            if range.start > 0 {
                runs.push(style.run(rest[..range.start].to_owned(), false));
            }
            let address = rest[range.clone()].to_owned();
            runs.push(Style { link: Some(address.clone()), ..style.clone() }.run(address, false));
            rest = &rest[range.end..];
        } else {
            runs.push(style.run(rest.to_owned(), false));
            break;
        }
    }
}

/// `:code:` of a known emoji that no letter or digit touches.
fn find_emoji(text: &str) -> Option<(Range<usize>, String)> {
    let mut from = 0;
    while let Some(start) = text[from..].find(':').map(|at| at + from) {
        let after = &text[start + 1..];
        if let Some(length) = after.find(':') {
            let code = &after[..length];
            let end = start + 1 + length + 1;
            let is_free = |c: Option<char>| !c.is_some_and(|c| c.is_ascii_alphanumeric());
            if emoji::is_emoji(code) && is_free(text[..start].chars().next_back()) && is_free(text[end..].chars().next()) {
                return Some((start..end, code.to_owned()));
            }
        }
        from = start + 1;
    }
    None
}

fn find_url(text: &str) -> Option<Range<usize>> {
    let start = ["https://", "http://"].iter().filter_map(|scheme| text.find(scheme)).min()?;
    let end = text[start..].find(|c: char| c.is_whitespace() || !c.is_ascii()).map_or(text.len(), |length| start + length);
    let end = start + text[start..end].trim_end_matches(['.', ',', ')', '!', '?']).len();
    Some(start..end)
}

/// Collects blocks; every open quote, list or item is a level of the stack.
struct Builder {
    blocks: Vec<Vec<El>>,
    runs: Vec<Run>,
    style: Style,
    lists: Vec<Option<u64>>,
    code: Option<String>,
    alignments: Vec<Alignment>,
    cells: Vec<El>,
    rows: Vec<El>,
    is_header: bool,
}

const PARAGRAPH: &str = "my-[10px]";

impl Builder {
    fn block(&mut self, block: El) {
        self.blocks.last_mut().unwrap().push(block);
    }

    /// Ends the current run of text and puts it into a block with `classes`.
    fn flush(&mut self, classes: &'static str) {
        if !self.runs.is_empty() {
            let runs = std::mem::take(&mut self.runs);
            self.block(rich(runs, classes));
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::BlockQuote(_) | Tag::Item => {
                self.flush("");
                self.blocks.push(Vec::new());
            }
            Tag::List(first) => {
                self.flush("");
                self.lists.push(first);
                self.blocks.push(Vec::new());
            }
            Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented) => self.code = Some(String::new()),
            Tag::Strong => self.style.bold += 1,
            Tag::Emphasis => self.style.italic += 1,
            Tag::Strikethrough => self.style.strike += 1,
            Tag::Link { dest_url, .. } => self.style.link = Some(dest_url.into_string()),
            // Pictures come from the web; this version shows their address.
            Tag::Image { dest_url, .. } => self.style.link = Some(dest_url.into_string()),
            Tag::Table(alignments) => self.alignments = alignments,
            Tag::TableHead => self.is_header = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush(PARAGRAPH),
            TagEnd::Heading(level) => self.flush(match level as u8 {
                1 => "mt-[16px] mb-[8px] text-[20px]",
                2 => "mt-[16px] mb-[8px] text-[16px]",
                _ => "mt-[16px] mb-[8px] text-[14px]",
            }),
            TagEnd::BlockQuote(_) => {
                self.flush("");
                let inside = self.blocks.pop().unwrap();
                self.block(div("flex flex-col my-[10px] pr-[8px] pl-[12px] text-text-color-quaternary border-l-4 border-l-border rounded-r-[4px]").children(trimmed(inside)));
            }
            TagEnd::Item => {
                self.flush("");
                let inside = self.blocks.pop().unwrap();
                let depth = self.lists.len();
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1)
                    }
                    _ if depth > 1 => "◦".into(),
                    _ => "•".into(),
                };
                self.block(
                    div("relative flex flex-col mb-[4px]")
                        .child(div("absolute top-0 left-[-24px] w-[19px] text-right").text(marker))
                        .children(trimmed(inside)),
                );
            }
            TagEnd::List(_) => {
                self.lists.pop();
                let items = self.blocks.pop().unwrap();
                let place = if self.lists.is_empty() { "flex flex-col my-[10px] pl-[24px]" } else { "flex flex-col mt-[4px] pl-[24px]" };
                self.block(div(place).children(items));
            }
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                self.block(div("my-[10px] p-[8px] bg-background-secondary border border-border rounded-[5px]").child(div("font-mono text-[12px] whitespace-pre-wrap").text(code.trim_end())));
            }
            TagEnd::Strong => self.style.bold -= 1,
            TagEnd::Emphasis => self.style.italic -= 1,
            TagEnd::Strikethrough => self.style.strike -= 1,
            TagEnd::Link | TagEnd::Image => self.style.link = None,
            TagEnd::TableCell => {
                let runs = std::mem::take(&mut self.runs);
                let cell = div("flex flex-1 min-w-[96px] p-[5px] border-r border-b border-r-border border-b-border").class_if(self.is_header, "bg-background-secondary");
                let align = match self.alignments.get(self.cells.len()) {
                    Some(Alignment::Center) => "flex-1 text-center",
                    Some(Alignment::Right) => "flex-1 text-right",
                    _ => "flex-1",
                };
                self.cells.push(cell.child(rich(runs, align)));
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                self.is_header = false;
                let cells = std::mem::take(&mut self.cells);
                self.rows.push(div("flex flex-row min-w-fit").children(cells));
            }
            TagEnd::Table => {
                let rows = std::mem::take(&mut self.rows);
                self.block(div("flex flex-col my-[10px] max-w-full overflow-x-auto bg-background border border-border").children(rows));
            }
            _ => {}
        }
    }
}

/// The first block has no space above and the last none below.
fn trimmed(mut blocks: Vec<El>) -> Vec<El> {
    if let Some(first) = blocks.first_mut() {
        *first = std::mem::replace(first, div("")).class("mt-0");
    }
    if let Some(last) = blocks.last_mut() {
        *last = std::mem::replace(last, div("")).class("mb-0");
    }
    blocks
}

pub fn view(text: &str, _size: Size) -> El {
    let mut builder = Builder {
        blocks: vec![Vec::new()],
        runs: Vec::new(),
        style: Style::default(),
        lists: Vec::new(),
        code: None,
        alignments: Vec::new(),
        cells: Vec::new(),
        rows: Vec::new(),
        is_header: false,
    };
    // `message:key` is a text that every App translates itself.
    let text = if text.starts_with("message:") { t(text) } else { text.to_owned() };
    for event in Parser::new_ext(&text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(tag) => builder.start(tag),
            Event::End(tag) => builder.end(tag),
            Event::Text(text) => match &mut builder.code {
                Some(code) => code.push_str(&text),
                None => {
                    let style = builder.style.clone();
                    push_text(&mut builder.runs, &style, &text);
                }
            },
            Event::Code(text) => {
                let run = builder.style.run(text.into_string(), true);
                builder.runs.push(run);
            }
            Event::SoftBreak | Event::HardBreak => builder.runs.push(Run::Break),
            Event::Rule => builder.block(div("my-[5px] h-[1px] border-t border-dashed border-t-border")),
            Event::Html(html) | Event::InlineHtml(html) => builder.runs.push(Run::text(html.into_string(), "")),
            _ => {}
        }
    }
    builder.flush(PARAGRAPH);
    div("flex flex-col min-w-0 max-w-full leading-[1.5]").children(trimmed(builder.blocks.pop().unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_need_a_known_code_without_letters_around() {
        assert_eq!(find_emoji("hi :1: there"), Some((3..6, "1".into())));
        assert_eq!(find_emoji("12:30:45"), None);
        assert_eq!(find_emoji(":28: :99: :27:"), Some((10..14, "27".into())));
    }

    #[test]
    fn addresses_end_before_punctuation_and_chinese() {
        assert_eq!(find_url("see https://a.tw/b."), Some(4..18));
        assert_eq!(find_url("在https://a.tw這裡"), Some(3..15));
        assert_eq!(find_url("nothing"), None);
    }
}
