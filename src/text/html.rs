//! Reads the HTML that messages and announcements may contain. Tags that are not allowed disappear, their text stays.

/// What a message or an announcement may contain (`utils/markdown-allowlist.ts` of the App).
const ALLOWED: [&str; 30] = [
    "span", "img", "p", "br", "h1", "h2", "h3", "ul", "ol", "li", "blockquote", "a", "u", "s", "table", "thead", "tbody", "tr", "th", "td", "hr", "strong", "em", "code", "pre",
    "yt", "tw", "kick", "tag", "time",
];
/// These disappear with everything in them.
const DROPPED: [&str; 8] = ["script", "style", "iframe", "noscript", "template", "textarea", "title", "svg"];
const VOID: [&str; 3] = ["br", "hr", "img"];
/// These cannot stand in a paragraph, so they end it.
const BLOCKS: [&str; 13] = ["p", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "blockquote", "pre", "table", "hr"];
/// Deeper nesting than anyone writes; more could overflow the stack.
const MAX_DEPTH: usize = 40;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Text(String),
    Element(Element),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// A property of the attribute `style`.
    pub fn style(&self, name: &str) -> Option<&str> {
        let declarations = self.attribute("style")?.split(';').filter_map(|part| part.split_once(':'));
        declarations.rev().find(|(key, _)| key.trim().eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
    }
}

enum Token<'a> {
    Text(&'a str),
    Open(String, Vec<(String, String)>),
    Close(String),
}

/// Splits HTML into tags and what is between them. A `<` that starts no tag is text.
fn tokens(html: &str) -> Vec<Token<'_>> {
    let (mut tokens, mut rest) = (Vec::new(), html);
    let mut text_start = 0;
    let mut at = 0;
    while let Some(start) = rest.find('<') {
        let tag = &rest[start..];
        let length = if tag.starts_with("<!--") { Some(tag.find("-->").map_or(tag.len(), |end| end + 3)) } else { tag_length(tag) };
        let Some(length) = length else {
            at += start + 1;
            rest = &html[at..];
            continue;
        };
        tokens.push(Token::Text(&html[text_start..at + start]));
        if let Some(token) = read_tag(&tag[..length]) {
            tokens.push(token);
        }
        at += start + length;
        text_start = at;
        rest = &html[at..];
    }
    tokens.push(Token::Text(&html[text_start..]));
    tokens
}

/// Length of the tag at the start of `text`, up to the `>` outside of quotes.
fn tag_length(text: &str) -> Option<usize> {
    let first = text[1..].chars().next()?;
    if !(first.is_ascii_alphabetic() || matches!(first, '/' | '!' | '?')) {
        return None;
    }
    let mut quote = None;
    for (index, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(index + 1),
            (None, '"' | '\'') if text[..index].trim_end().ends_with('=') => quote = Some(c),
            (Some(open), _) if open == c => quote = None,
            _ => {}
        }
    }
    None
}

fn read_tag(tag: &str) -> Option<Token<'static>> {
    let inner = tag.strip_prefix('<')?.strip_suffix('>')?;
    if let Some(name) = inner.strip_prefix('/') {
        return Some(Token::Close(name.trim().to_ascii_lowercase()));
    }
    let inner = inner.trim_end_matches('/');
    let end = inner.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(inner.len());
    let name = inner[..end].to_ascii_lowercase();
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let (mut attributes, mut rest) = (Vec::new(), inner[end..].trim_start());
    while !rest.is_empty() {
        let end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let key = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quoted = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            (value, rest) = match quoted {
                Some(quote) => after[1..].split_once(quote).unwrap_or((&after[1..], "")),
                None => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
        } else if key.is_empty() {
            // A lone character such as `/`.
            rest = rest.get(rest.chars().next().map_or(0, char::len_utf8)..).unwrap_or("");
        }
        rest = rest.trim_start();
        if !key.is_empty() {
            attributes.push((key, decode(value)));
        }
    }
    Some(Token::Open(name, attributes))
}

/// Replaces the entities people and editors write.
pub fn decode(text: &str) -> String {
    let (mut result, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(start) = rest.find('&') {
        result.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(index, _)| index);
        let decoded = end.and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                "copy" => '©',
                "hellip" => '…',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code).filter(|c| *c != '\0')?
                }
            };
            Some((c, end + 1))
        });
        let (c, length) = decoded.unwrap_or(('&', 1));
        result.push(c);
        rest = &rest[length..];
    }
    result.push_str(rest);
    result
}

pub fn escape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            _ => result.push(c),
        }
    }
    result
}

/// Takes away tags that are not allowed. Like the sanitizer of the App, it writes a `>` between tags as `&gt;`,
/// so a text with any tag has no Markdown quotes.
pub fn sanitize(text: &str) -> String {
    if !text.contains('<') {
        return text.to_owned();
    }
    let mut result = String::with_capacity(text.len());
    let mut dropped: Option<String> = None;
    for token in tokens(text) {
        match (token, &dropped) {
            (Token::Close(name), Some(open)) if name == *open => dropped = None,
            (_, Some(_)) => {}
            (Token::Text(text), None) => result.push_str(&text.replace('<', "&lt;").replace('>', "&gt;")),
            (Token::Open(name, _), None) if DROPPED.contains(&name.as_str()) => dropped = Some(name),
            (Token::Open(name, attributes), None) if ALLOWED.contains(&name.as_str()) => {
                result.push('<');
                result.push_str(&name);
                for (key, value) in attributes {
                    let is_plain = key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
                    if is_plain && !key.starts_with("on") {
                        result.push_str(&format!(" {key}=\"{}\"", escape(&value)));
                    }
                }
                result.push('>');
            }
            (Token::Close(name), None) if ALLOWED.contains(&name.as_str()) && !VOID.contains(&name.as_str()) => result.push_str(&format!("</{name}>")),
            _ => {}
        }
    }
    result
}

/// Builds the tree from open and closed tags, wherever they come from.
pub struct Builder {
    open: Vec<Element>,
}

impl Default for Builder {
    fn default() -> Self {
        Self { open: vec![Element::default()] }
    }
}

impl Builder {
    pub fn text(&mut self, text: &str) {
        let children = &mut self.open.last_mut().unwrap().children;
        match children.last_mut() {
            Some(Node::Text(last)) => last.push_str(text),
            _ if text.is_empty() => {}
            _ => children.push(Node::Text(text.to_owned())),
        }
    }

    pub fn open(&mut self, name: &str, attributes: Vec<(String, String)>) {
        if BLOCKS.contains(&name) && self.open.iter().any(|element| element.name == "p") {
            self.close("p");
        }
        let is_item = name == "li" && self.open.iter().rev().find(|element| ["ul", "ol", "li"].contains(&element.name.as_str())).is_some_and(|element| element.name == "li");
        if is_item {
            self.close("li");
        }
        let element = Element { name: name.to_owned(), attributes, children: Vec::new() };
        if VOID.contains(&name) || self.open.len() > MAX_DEPTH {
            self.open.last_mut().unwrap().children.push(Node::Element(element));
        } else {
            self.open.push(element);
        }
    }

    /// Closes the innermost `name` and what is still open in it. Without one it does nothing.
    pub fn close(&mut self, name: &str) {
        let Some(place) = self.open.iter().skip(1).rposition(|element| element.name == name) else { return };
        while self.open.len() > place + 1 {
            let element = self.open.pop().unwrap();
            self.open.last_mut().unwrap().children.push(Node::Element(element));
        }
    }

    pub fn html(&mut self, html: &str) {
        for token in tokens(html) {
            match token {
                Token::Text(text) => self.text(&decode(text)),
                Token::Open(name, attributes) if ALLOWED.contains(&name.as_str()) => self.open(&name, attributes),
                Token::Close(name) => self.close(&name),
                Token::Open(..) => {}
            }
        }
    }

    pub fn finish(mut self) -> Vec<Node> {
        while self.open.len() > 1 {
            let name = self.open.last().unwrap().name.clone();
            self.close(&name);
        }
        self.open.pop().unwrap().children
    }
}

pub fn parse(html: &str) -> Vec<Node> {
    let mut builder = Builder::default();
    builder.html(&sanitize(html));
    builder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree as HTML again, to compare it.
    fn write(nodes: &[Node]) -> String {
        nodes
            .iter()
            .map(|node| match node {
                Node::Text(text) => escape(text),
                Node::Element(element) => {
                    let attributes: String = element.attributes.iter().map(|(key, value)| format!(" {key}=\"{}\"", escape(value))).collect();
                    format!("<{0}{attributes}>{1}</{0}>", element.name, write(&element.children))
                }
            })
            .collect()
    }

    #[test]
    fn tags_make_a_tree() {
        assert_eq!(write(&parse("<p>a<br>b</p><ul><li>c<li>d</ul>")), "<p>a<br></br>b</p><ul><li>c</li><li>d</li></ul>");
        assert_eq!(write(&parse("<p><strong>a</p>b")), "<p><strong>a</strong></p>b");
        assert_eq!(write(&parse("<p>a<p>b")), "<p>a</p><p>b</p>");
    }

    #[test]
    fn text_is_not_a_tag() {
        assert_eq!(write(&parse("1 < 2 & 3 > 2")), "1 &lt; 2 &amp; 3 &gt; 2");
        assert_eq!(write(&parse("a <b")), "a &lt;b");
        assert_eq!(write(&parse("&lt;b&gt; &#x4f60; &unknown;")), "&lt;b&gt; 你 &amp;unknown;");
    }

    #[test]
    fn only_allowed_tags_stay() {
        assert_eq!(write(&parse("<div>a</div><script>alert(1)</script><b>c</b>")), "ac");
        assert_eq!(write(&parse("<s>a</s><del>b</del>")), "<s>a</s>b");
        assert_eq!(write(&parse("<p onclick='x()' style='color: red'>a</p>")), "<p style=\"color: red\">a</p>");
        assert_eq!(write(&parse("<img src=x onerror=alert(1)><a href=\"a>b\">c</a>")), "<img src=\"x\"></img><a href=\"a&gt;b\">c</a>");
        assert_eq!(write(&parse("a<!-- b -->c")), "ac");
    }

    #[test]
    fn styles_can_be_read() {
        let Some(Node::Element(element)) = parse("<span style=\"color: #ff0000; Font-Size:20px\">a</span>").pop() else { panic!("a span") };
        assert_eq!((element.style("color"), element.style("font-size"), element.style("margin")), (Some("#ff0000"), Some("20px"), None));
    }

    #[test]
    fn deep_nesting_is_cut() {
        let html = "<blockquote>".repeat(5000) + "a";
        assert!(write(&parse(&html)).contains('a'));
    }
}
