//! Shows messages and announcements the way `.markdown-content` of the App does: Markdown with a few HTML tags.

use eframe::egui::{Color32, vec2};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use super::open_url;
use crate::{
    data::time,
    dom::{El, Run, div, rich},
    i18n::t,
    text::{
        Emoji, code, find_emoji, find_url,
        html::{self, Builder, Element, Node},
        invites,
        rich::{Look, Side, language_of, look_of},
    },
    video::{self, Video},
};

/// What stands around a text.
#[derive(Default, Clone)]
struct Style {
    look: Look,
    link: Option<String>,
    /// Line breaks of the text stay.
    is_pre: bool,
    /// Bare addresses become links, and `:1:` stays as it is.
    is_official: bool,
    /// The user cannot select its text.
    is_fixed: bool,
    /// The text is a line of the messages in a channel.
    is_log: bool,
    /// Videos are left out.
    has_no_videos: bool,
    /// Pictures are not wider.
    widest: f32,
}

/// Widest pictures in messages and in the announcements of voice groups.
const SMALL: f32 = 256.0;
const BIG: f32 = 1024.0;

impl Style {
    fn run(&self, text: String) -> Run {
        let look = self.look;
        let mut classes = String::new();
        if look.code {
            classes += "font-[monospace] text-[11px] font-bold bg-background-secondary ";
        } else if look.bold {
            classes += "font-bold ";
        }
        if look.italic {
            classes += "italic ";
        }
        if look.strike {
            classes += "line-through ";
        }
        if look.underline {
            classes += "underline ";
        }
        if let Some(font) = look.font {
            classes += &format!("font-choice-{font} ");
        }
        if let Some(size) = look.size {
            classes += &format!("text-[{size}px] ");
        }
        if let (Some(color), None) = (look.color, &self.link) {
            classes += &color_class(color);
        }
        match self.link.clone() {
            Some(url) => {
                classes += "text-text-link hover:text-text-link-hover hover:underline cursor-pointer";
                Run::link(text, classes, move |_, event| open_url(&event.ctx, &url))
            }
            None => Run::text(text, classes),
        }
    }

    fn inside(&self, element: &Element) -> Self {
        let mut style = self.clone();
        style.look = look_of(element, self.look);
        match element.name.as_str() {
            "a" => style.link = element.attribute("href").filter(|url| is_web_url(url)).map(str::to_owned),
            "p" | "pre" => style.is_pre = true,
            _ => {}
        }
        style
    }
}

fn color_class(color: Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("text-[#{r:02x}{g:02x}{b:02x}] ")
}

fn is_web_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Splits emoji and, in official announcements, bare addresses out of a text.
fn push_text(runs: &mut Vec<Run>, style: &Style, text: &str) {
    let spaced;
    let mut rest = text;
    if !style.is_pre {
        spaced = text.replace('\n', " ");
        rest = if runs.is_empty() { spaced.trim_start() } else { &spaced };
    }
    if style.is_official {
        while style.link.is_none()
            && let Some(range) = find_url(rest)
        {
            push_run(runs, style, &rest[..range.start]);
            let address = &rest[range.clone()];
            runs.push(Style { link: Some(address.to_owned()), ..style.clone() }.run(address.to_owned()));
            rest = &rest[range.end..];
        }
    } else {
        while let Some((range, emoji)) = find_emoji(rest) {
            push_run(runs, style, &rest[..range.start]);
            match emoji {
                Emoji::Own(code) => runs.push(Run::image(format!("smiles/{code}.gif"), vec2(19.0, 19.0))),
                Emoji::Face(face) => runs.push(style.run(face.to_string())),
            }
            rest = &rest[range.end..];
        }
    }
    push_run(runs, style, rest);
}

fn push_run(runs: &mut Vec<Run>, style: &Style, text: &str) {
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            runs.push(Run::Break);
        }
        if !line.is_empty() {
            runs.push(style.run(line.to_owned()));
        }
    }
}

/// Turns the tree into blocks; text and tags within a line gather in `runs`.
#[derive(Default)]
struct Painter {
    blocks: Vec<El>,
    runs: Vec<Run>,
}

fn blocks(nodes: &[Node], style: &Style) -> Vec<El> {
    let mut painter = Painter::default();
    painter.nodes(nodes, style, 0);
    painter.flush("");
    painter.blocks
}

/// The text of one block, whose tags are all within lines.
fn text(element: &Element, style: &Style, classes: &str) -> El {
    let mut painter = Painter::default();
    painter.nodes(&element.children, &style.inside(element), 0);
    let side = match style.inside(element).look.side {
        Some(Side::Center) => " text-center",
        Some(Side::Right) => " text-right",
        _ => "",
    };
    if painter.blocks.is_empty() {
        return rich(painter.runs, format!("{classes}{side}"));
    }
    // A picture stands on lines of its own.
    painter.flush("");
    div("flex flex-col items-start").class(classes).children(painter.blocks)
}

impl Painter {
    /// Ends the current lines and makes them a block.
    fn flush(&mut self, classes: &'static str) {
        let has_text = self.runs.iter().any(|run| !matches!(run, Run::Text { text, .. } if text.trim().is_empty()));
        let runs = std::mem::take(&mut self.runs);
        if has_text {
            self.blocks.push(rich(runs, classes));
        }
    }

    fn block(&mut self, block: El) {
        self.flush("");
        self.blocks.push(block);
    }

    /// `depth` counts the lists around.
    fn nodes(&mut self, nodes: &[Node], style: &Style, depth: usize) {
        for node in nodes {
            match node {
                Node::Text(text) => push_text(&mut self.runs, style, text),
                Node::Element(element) => self.element(element, style, depth),
            }
        }
    }

    fn element(&mut self, element: &Element, style: &Style, depth: usize) {
        match element.name.as_str() {
            "br" => self.runs.push(Run::Break),
            "hr" => self.block(div("my-[5px] h-[1px] border-t border-dashed border-t-border")),
            "p" => {
                if !element.children.is_empty() {
                    self.block(text(element, style, "my-[10px]"));
                }
            }
            "h1" => self.block(text(element, style, "mt-[16px] mb-[8px] text-[20px] font-bold")),
            "h2" => self.block(text(element, style, "mt-[16px] mb-[8px] text-[16px] font-bold")),
            "h3" => self.block(text(element, style, "mt-[16px] mb-[8px] text-[14px] font-bold")),
            "h4" | "h5" | "h6" => self.block(text(element, style, "font-bold")),
            "blockquote" => {
                let inside = trimmed(blocks(&element.children, &style.inside(element)));
                self.block(div("my-[10px] pr-[8px] pl-[12px] text-text-color-quaternary border-l-4 border-l-border rounded-r-[4px]").children(inside));
            }
            "ul" | "ol" => self.list(element, style, depth),
            "pre" => {
                let code = text_of(&element.children);
                let code = code.trim_end();
                // Long lines do not wrap; the block can be scrolled instead.
                let look = "shrink-0 font-[monospace] text-[11px] font-bold leading-[20px] whitespace-nowrap";
                let lines = match code::parts(&language_of(element), code) {
                    Some(parts) => rich(parts.into_iter().map(|(kind, text)| Run::text(text, kind.class())).collect(), look),
                    None => div(look).text(code.to_owned()),
                };
                self.block(div("flex flex-col my-[10px] p-[8px] max-w-full overflow-x-auto bg-background-secondary border border-border rounded-[4px]").child(lines));
            }
            "table" => self.table(element, style),
            "img" => {
                // Only pictures of the service on this computer are read; of others this version shows the address.
                if let Some(address) = element.attribute("src").filter(|url| crate::assets::is_readable(url)) {
                    let shown = address.to_owned();
                    let picture = super::web_picture(address, vec2(style.widest, f32::INFINITY));
                    self.block(picture.class("cursor-pointer").click(move |app, _| app.win().picture = Some(shown)));
                } else if let Some(address) = element.attribute("src").filter(|url| is_web_url(url)) {
                    let label = element.attribute("alt").filter(|alt| !alt.is_empty()).unwrap_or(address);
                    self.runs.push(Style { link: Some(address.to_owned()), ..style.clone() }.run(label.to_owned()));
                }
            }
            "yt" | "tw" | "kick" if style.has_no_videos => {}
            "yt" | "tw" | "kick" => {
                if let Some(video) = Video::from_tag(element) {
                    self.block(video::card(video));
                }
            }
            "tag" => {
                if let Some(tag) = element.attribute("data-tag") {
                    self.user(tag, style);
                }
            }
            "time" => {
                if let Some(seconds) = element.attribute("data-timestamp").and_then(|seconds| seconds.parse().ok()) {
                    self.runs.push(style.run(time::local(seconds)));
                }
            }
            "a" if element.attribute("href").is_some_and(invites::is_invite) => {
                let url = element.attribute("href").unwrap_or_default();
                match invites::number(url) {
                    Some(number) => self.block(invitation(number)),
                    None => self.runs.push(style.run(url.to_owned())),
                }
            }
            // `span`, `strong` and the like, and what is out of place.
            _ => self.nodes(&element.children, &style.inside(element), depth),
        }
    }

    /// `name-level-gender`; the last two may be missing.
    fn user(&mut self, tag: &str, style: &Style) {
        let mut parts = tag.rsplitn(3, '-');
        let (last, middle, first) = (parts.next(), parts.next(), parts.next());
        let (name, level, gender) = match (first, middle.and_then(|level| level.parse::<u8>().ok()), last) {
            (Some(name), Some(level), Some(gender)) => (name, level, gender),
            _ => (tag, 2, "male"),
        };
        let picture = if gender == "female" { "channel/UserIconsFemale.png" } else { "channel/UserIconsMale.png" };
        let shift = if style.is_log { vec2(2.0, -4.0) } else { vec2(0.0, 0.0) };
        self.runs.push(Run::cell(picture, 14.0 * f32::from(level.clamp(1, 8) - 1), vec2(14.0, 16.0), shift));
        let look = Look { color: None, ..style.look };
        let Run::Text { text, classes, .. } = (Style { look, ..style.clone() }).run(name.to_owned()) else { return };
        self.runs.push(Run::text(text, format!("{classes} {}", if style.is_log { "text-text-message-name" } else { "text-text-username" })));
    }

    fn list(&mut self, list: &Element, style: &Style, depth: usize) {
        let mut number: i64 = list.attribute("start").and_then(|start| start.parse().ok()).unwrap_or(1);
        let mut items = Vec::new();
        for child in &list.children {
            let Node::Element(item) = child else { continue };
            let marker = match (list.name.as_str(), depth) {
                ("ol", _) => format!("{number}."),
                (_, 0) => "•".into(),
                (_, 1) => "◦".into(),
                _ => "▪".into(),
            };
            number += 1;
            let mut inside = Self::default();
            inside.nodes(&item.children, &style.inside(item), depth + 1);
            inside.flush("");
            // Items with paragraphs stand as far apart as paragraphs.
            let has_paragraphs = item.children.iter().any(|node| matches!(node, Node::Element(element) if element.name == "p"));
            items.push(
                div(if has_paragraphs { "relative mb-[10px]" } else { "relative mb-[4px]" })
                    .child(div("absolute top-0 left-[-24px] w-[19px] text-right").text(marker))
                    .children(trimmed(inside.blocks)),
            );
        }
        self.block(div(if depth == 0 { "my-[10px] pl-[24px]" } else { "mt-[4px] pl-[24px]" }).children(items));
    }

    fn table(&mut self, table: &Element, style: &Style) {
        let mut rows = Vec::new();
        let sections = table.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        });
        for section in sections {
            let direct = std::slice::from_ref(section);
            let inside: Vec<&Element> = section.children.iter().filter_map(|node| if let Node::Element(row) = node { Some(row) } else { None }).collect();
            let section_rows: Vec<&Element> = if section.name == "tr" { direct.iter().collect() } else { inside };
            for row in section_rows {
                let cells = row.children.iter().filter_map(|node| match node {
                    Node::Element(cell) if cell.name == "th" || cell.name == "td" => Some(cell),
                    _ => None,
                });
                rows.push(div("flex flex-row min-w-fit hover:bg-hover").children(cells.map(|cell| {
                    let classes = if cell.name == "th" { "bg-background-secondary" } else { "" };
                    let style = style.inside(cell);
                    let side = match style.look.side {
                        Some(Side::Center) => "flex-1 text-center",
                        Some(Side::Right) => "flex-1 text-right",
                        _ => "flex-1",
                    };
                    let cell = Element { attributes: Vec::new(), ..cell.clone() };
                    div("flex flex-1 min-w-[96px] p-[5px] border-r border-b border-r-border border-b-border").class(classes).child(text(&cell, &style, side))
                })));
            }
        }
        self.block(div("flex flex-col my-[10px] max-w-full overflow-x-auto bg-background border border-border").children(rows));
    }
}

/// Leads into a voice group.
fn invitation(number: String) -> El {
    let server = invites::get(&number);
    let id = server.as_ref().map(|(id, _)| *id);
    let content = vec![
        Run::text(t("server-invitation-content.prefix"), ""),
        Run::text(server.map(|(_, name)| name).unwrap_or_default(), "text-text-link"),
        Run::text(t("server-invitation-content.suffix"), ""),
        Run::link(t("join-server"), "font-bold text-text-link hover:text-text-link-hover", move |app, _| {
            if let Some(id) = id {
                app.join_server(id);
            }
        }),
    ];
    div("relative flex flex-col p-[5px] bg-background border border-border rounded-[10px] shadow-card")
        .child(
            div("flex flex-row items-center justify-start")
                .child(div("w-[15px] h-[15px] bg-[url('/im/invitenotify.png')] bg-no-repeat bg-center bg-contain"))
                .child(div("ml-[5px] text-[14px] text-text-color-quinary").text(t("join-server-invitation"))),
        )
        .child(rich(content, "px-[25px] py-[10px]"))
}

fn text_of(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.clone(),
            Node::Element(element) if element.name == "br" => "\n".into(),
            Node::Element(element) => text_of(&element.children),
        })
        .collect()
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

// ---------------------------------------------------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------------------------------------------------

/// Reads Markdown into the same tree as HTML. With `is_official`, tags are shown as text.
fn parse(text: &str, options: Options, is_official: bool) -> Vec<Node> {
    let mut builder = Builder::default();
    let mut alignments = Vec::new();
    let (mut is_header, mut column) = (false, 0);
    let plain = |name: &'static str| (name, Vec::new());
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) if crate::assets::is_readable(&dest_url) => {
                builder.open("img", vec![("src".into(), dest_url.into_string())]);
                builder.close("img");
                // What stands in brackets is only for those who do not see the picture.
                builder.open("span", Vec::new());
            }
            Event::Start(Tag::Image { dest_url, .. }) => builder.open("a", vec![("href".into(), dest_url.into_string())]),
            Event::Start(tag) => {
                let (name, attributes) = match tag {
                    Tag::Paragraph => plain("p"),
                    Tag::Heading { level, .. } => plain(["h1", "h2", "h3", "h4", "h5", "h6"][level as usize - 1]),
                    Tag::BlockQuote(_) => plain("blockquote"),
                    Tag::List(None) => plain("ul"),
                    Tag::List(Some(start)) => ("ol", vec![("start".into(), start.to_string())]),
                    Tag::Item => plain("li"),
                    Tag::CodeBlock(CodeBlockKind::Fenced(language)) if !language.is_empty() => ("pre", vec![("class".into(), format!("language-{language}"))]),
                    Tag::CodeBlock(_) => plain("pre"),
                    Tag::Strong => plain("strong"),
                    Tag::Emphasis => plain("em"),
                    Tag::Strikethrough => plain("s"),
                    Tag::Link { dest_url, .. } => ("a", vec![("href".into(), dest_url.into_string())]),
                    Tag::Table(sides) => {
                        alignments = sides;
                        plain("table")
                    }
                    Tag::TableHead => {
                        (is_header, column) = (true, 0);
                        plain("tr")
                    }
                    Tag::TableRow => {
                        column = 0;
                        plain("tr")
                    }
                    Tag::TableCell => {
                        let side = match alignments.get(column) {
                            Some(Alignment::Center) => "text-align: center",
                            Some(Alignment::Right) => "text-align: right",
                            _ => "text-align: left",
                        };
                        column += 1;
                        (if is_header { "th" } else { "td" }, vec![("style".into(), side.into())])
                    }
                    _ => continue,
                };
                builder.open(name, attributes);
            }
            Event::End(end) => builder.close(match end {
                TagEnd::Paragraph => "p",
                TagEnd::Heading(level) => ["h1", "h2", "h3", "h4", "h5", "h6"][level as usize - 1],
                TagEnd::BlockQuote(_) => "blockquote",
                TagEnd::List(true) => "ol",
                TagEnd::List(false) => "ul",
                TagEnd::Item => "li",
                TagEnd::CodeBlock => "pre",
                TagEnd::Strong => "strong",
                TagEnd::Emphasis => "em",
                TagEnd::Strikethrough => "s",
                TagEnd::Link | TagEnd::Image => "a",
                TagEnd::Table => "table",
                TagEnd::TableHead => {
                    is_header = false;
                    "tr"
                }
                TagEnd::TableRow => "tr",
                TagEnd::TableCell => if is_header { "th" } else { "td" },
                _ => continue,
            }),
            Event::Text(text) => builder.text(&text),
            Event::Code(text) => {
                builder.open("code", Vec::new());
                builder.text(&text);
                builder.close("code");
            }
            Event::SoftBreak => builder.text("\n"),
            Event::HardBreak => builder.open("br", Vec::new()),
            Event::Rule => builder.open("hr", Vec::new()),
            Event::Html(html) | Event::InlineHtml(html) if is_official => builder.text(&html),
            Event::Html(html) | Event::InlineHtml(html) => builder.html(&html),
            _ => {}
        }
    }
    builder.finish()
}

/// `<@name-level-gender>` and `<t:1735300000:f>` as the tags that show them.
fn with_tags(text: &str) -> String {
    let (mut result, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(start) = rest.find("<@").into_iter().chain(rest.find("<t:")).min() {
        result.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('>').unwrap_or(rest.len());
        let inner = &rest[2..end];
        let tag = if rest.starts_with("<@") {
            (inner.matches('-').count() >= 2).then(|| format!("<tag data-tag=\"{}\"></tag>", html::escape(inner)))
        } else {
            let (seconds, _) = inner.trim_start_matches(':').split_once(':').unwrap_or(("", ""));
            seconds.parse::<i64>().is_ok().then(|| format!("<time data-timestamp=\"{seconds}\"></time>"))
        };
        match tag {
            Some(tag) if end < rest.len() => {
                result.push_str(&tag);
                rest = &rest[end + 1..];
            }
            _ => {
                result.push('<');
                rest = &rest[1..];
            }
        }
    }
    result + rest
}

fn show(nodes: &[Node], style: Style, mark: Option<Run>) -> El {
    let mut painter = Painter::default();
    painter.runs.extend(mark);
    let has_mark = !painter.runs.is_empty();
    // A mark stands in front of the words of the first paragraph.
    let (first, rest) = match nodes.split_first() {
        Some((Node::Element(first), rest)) if has_mark && first.name == "p" => (first.children.as_slice(), rest),
        _ => (nodes, &[][..]),
    };
    painter.nodes(first, &Style { is_pre: has_mark, ..style.clone() }, 0);
    painter.flush("");
    painter.nodes(rest, &style, 0);
    painter.flush("");
    div(if style.is_log { "min-w-0 max-w-full" } else { "min-w-0 max-w-full leading-[1.5]" }).class_if(!style.is_fixed, "select-text").children(trimmed(painter.blocks))
}

fn tree_of(text: &str) -> Vec<Node> {
    // `message:key` is a text that every App translates itself.
    let text = if text.starts_with("message:") { t(text) } else { text.to_owned() };
    parse(&html::sanitize(&with_tags(&text)), Options::empty(), false)
}

/// A message.
pub fn view(text: &str) -> El {
    show(&tree_of(text), Style { widest: SMALL, ..Default::default() }, None)
}

/// The text of a question or an error, which may name what a user wrote.
pub fn without_videos(text: &str) -> El {
    show(&tree_of(text), Style { widest: SMALL, has_no_videos: true, ..Default::default() }, None)
}

/// A notice of the system, whose text cannot be selected.
pub fn fixed(text: &str) -> El {
    show(&tree_of(text), Style { widest: SMALL, is_fixed: true, ..Default::default() }, None)
}

/// A message among those of a channel, whose lines are closer.
pub fn log(text: &str) -> El {
    show(&tree_of(text), Style { widest: SMALL, is_log: true, ..Default::default() }, None)
}

/// What the service says, behind an icon.
pub fn prompt(text: &str, icon: &str, is_log: bool) -> El {
    let mark = if is_log { Run::mark(icon, 12.0, 4.0, -1.0) } else { Run::mark(icon, 12.0, 3.0, 4.0) };
    show(&tree_of(text), Style { widest: SMALL, is_log, ..Default::default() }, Some(mark))
}

/// The announcement of a voice group or channel.
pub fn announcement(text: &str) -> El {
    show(&tree_of(text), Style { widest: BIG, ..Default::default() }, None)
}

/// An official announcement, which has tables and no HTML (`shared/announcement-markdown.ts`).
pub fn official(text: &str) -> El {
    let text = text.strip_prefix("![banner](").and_then(|rest| rest.split_once(')')).map_or(text, |(_, rest)| rest.trim_start());
    let tree = parse(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH, true);
    show(&tree, Style { is_official: true, widest: 860.0, ..Default::default() }, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(text: &str) -> String {
        fn write(nodes: &[Node]) -> String {
            nodes
                .iter()
                .map(|node| match node {
                    Node::Text(text) => text.clone(),
                    Node::Element(element) => format!("[{} {}]", element.name, write(&element.children)),
                })
                .collect()
        }
        write(&parse(&html::sanitize(&with_tags(text)), Options::empty(), false))
    }

    #[test]
    fn a_code_block_knows_its_language() {
        let of = |text: &str| match &tree_of(text)[..] {
            [Node::Element(block)] => (language_of(block), text_of(&block.children)),
            other => panic!("{} blocks", other.len()),
        };
        let code = || "let a = 1;".to_owned();
        assert_eq!(of("<pre><code class=\"language-js\">let a = 1;</code></pre>"), ("js".into(), code()));
        assert_eq!(of("<pre><code>let a = 1;</code></pre>"), (String::new(), code()));
        let (language, text) = of("```rust\nlet a = 1;\n```");
        assert_eq!((language.as_str(), text.trim_end()), ("rust", "let a = 1;"));
    }

    #[test]
    fn a_smaller_picture_does_not_make_a_list_longer() {
        use std::{cell::Cell, rc::Rc};
        let address = crate::assets::add(image::RgbaImage::new(512, 400));
        for html in [format!("<img src=\"{address}\">"), format!("<p><img src=\"{address}\"></p>")] {
            let end = Rc::new(Cell::new(0.0));
            let ctx = eframe::egui::Context::default();
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let end = end.clone();
                let mark = div("shrink-0 w-full h-[10px]").paint(move |_, rect| end.set(rect.bottom()));
                let list = div("flex flex-col w-[600px] h-[100px] overflow-y-scroll").keep_at_end("messages").child(view(&html)).child(mark);
                crate::dom::Dom::default().show(ui, vec![div("flex flex-col w-full h-full").child(list.class("shrink-0"))], &mut crate::dom::Inputs::default());
            });
            output.textures_delta.clear();
            assert_eq!(end.get(), 100.0, "{html}");
        }
    }

    #[test]
    fn markdown_and_html_share_a_tree() {
        assert_eq!(tree("**a** <u>b</u>"), "[p [strong a] [u b]]");
        assert_eq!(tree("<p>a<br><strong>b</strong></p><p>c</p>"), "[p a[br ][strong b]][p c]");
        assert_eq!(tree("# a\n\n- b\n- c"), "[h1 a][ul [li b][li c]]");
        assert_eq!(tree("> a"), "[blockquote [p a]]");
    }

    #[test]
    fn short_forms_become_tags() {
        assert_eq!(with_tags("hi <@阿哲-5-male>!"), "hi <tag data-tag=\"阿哲-5-male\"></tag>!");
        assert_eq!(with_tags("<t:1735300000:f>"), "<time data-timestamp=\"1735300000\"></time>");
        assert_eq!(with_tags("a <t:x> <@b> <"), "a <t:x> <@b> <");
    }

    #[test]
    fn links_only_go_to_the_web() {
        let style = |url: &str| Style::default().inside(&Element { name: "a".into(), attributes: vec![("href".into(), url.into())], children: Vec::new() }).link;
        assert_eq!(style("https://a.tw"), Some("https://a.tw".into()));
        assert_eq!(style("javascript:alert(1)"), None);
        assert_eq!(style("file:///etc/passwd"), None);
    }
}
