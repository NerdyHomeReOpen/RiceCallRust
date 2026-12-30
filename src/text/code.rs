//! Colours for code blocks that name their language: those of `highlight.js/styles/github.css`, which the App uses.
//!
//! This looks only at single words, not at their meaning, so rare spellings can have another colour than in the App.

/// What a part of a program is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    Keyword,
    /// The name of a function or type, where it is written down or called.
    Name,
    /// Numbers, constants, attributes and variables.
    Value,
    Text,
    BuiltIn,
    Comment,
    Tag,
    Added,
    Removed,
}

impl Kind {
    /// The class that gives a part its colour.
    pub fn class(self) -> &'static str {
        match self {
            Self::Plain => "text-[#24292e]",
            Self::Keyword => "text-[#d73a49]",
            Self::Name => "text-[#6f42c1]",
            Self::Value => "text-[#005cc5]",
            Self::Text => "text-[#032f62]",
            Self::BuiltIn => "text-[#e36209]",
            Self::Comment => "text-[#6a737d]",
            Self::Tag => "text-[#22863a]",
            Self::Added => "text-[#22863a] bg-[#f0fff4]",
            Self::Removed => "text-[#b31d28] bg-[#ffeef0]",
        }
    }
}

struct Language {
    names: &'static str,
    /// What begins a comment up to the end of the line, and what stands around longer ones.
    line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    keywords: &'static str,
    values: &'static str,
    built_in: &'static str,
    /// The next word after one of these is a name.
    before_names: &'static str,
    has_calls: bool,
}

const C_LIKE: Language =
    Language { names: "", line: &["//"], block: Some(("/*", "*/")), quotes: "\"'", keywords: "", values: "true false null", built_in: "", before_names: "class struct enum interface", has_calls: false };
const WITH_HASH: Language = Language { line: &["#"], block: None, before_names: "def class function", ..C_LIKE };

const LANGUAGES: &[Language] = &[
    Language {
        names: "javascript js jsx mjs cjs typescript ts tsx mts cts",
        quotes: "\"'`",
        keywords: "abstract as asserts async await break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface is keyof let namespace new of override private protected public readonly return satisfies set static super switch this throw try type typeof var void while with yield",
        values: "true false null undefined NaN Infinity",
        built_in: "any bigint boolean never number object string symbol unknown setInterval setTimeout clearInterval clearTimeout require parseInt parseFloat isNaN",
        before_names: "function class interface type enum namespace extends",
        has_calls: true,
        ..C_LIKE
    },
    Language {
        names: "python py gyp python-repl pycon",
        keywords: "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield",
        values: "True False None Ellipsis NotImplemented",
        built_in: "abs all any bool bytes chr dict dir enumerate eval exec filter float format getattr hasattr hash hex id input int isinstance iter len list map max min next object open ord pow print range repr reversed round set setattr slice sorted str sum super tuple type vars zip",
        ..WITH_HASH
    },
    Language {
        names: "rust rs",
        quotes: "\"",
        keywords: "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait type unsafe use where while i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 str char bool",
        values: "true false Some None Ok Err",
        built_in: "Box Option Result String Vec drop",
        before_names: "fn struct enum trait type mod",
        ..C_LIKE
    },
    Language {
        names: "c h cpp cc c++ h++ hpp hh hxx cxx arduino ino objectivec mm objc obj-c",
        line: &["//"],
        keywords: "alignas asm auto bool break case catch char class const constexpr const_cast continue decltype default delete do double dynamic_cast else enum explicit export extern final float for friend goto if inline int long mutable namespace new noexcept operator override private protected public register reinterpret_cast return short signed sizeof static static_cast struct switch template this throw try typedef typeid typename union unsigned using virtual void volatile while #include #define #ifdef #ifndef #if #endif #else #pragma #import @interface @implementation @end @property id self",
        values: "true false nullptr NULL YES NO nil",
        built_in: "std string cout cin cerr endl vector map set printf scanf malloc free size_t uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t Serial",
        has_calls: true,
        ..C_LIKE
    },
    Language {
        names: "csharp cs c#",
        keywords: "abstract as async await base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern finally fixed float for foreach get if implicit in init int interface internal is lock long namespace new object operator out override params private protected public readonly record ref return sbyte sealed set short sizeof stackalloc static string struct switch this throw try typeof uint ulong unchecked unsafe ushort using var virtual void volatile when where while yield",
        before_names: "class struct enum interface record namespace new",
        ..C_LIKE
    },
    Language {
        names: "java jsp kotlin kt kts",
        keywords: "abstract as assert boolean break byte by case catch char class companion const constructor continue data default do double else enum extends final finally float for fun goto if implements import in init inline inner instanceof int interface internal is lateinit long native new object open operator out override package permits private protected public record return sealed short static strictfp super suspend switch synchronized this throw throws transient try typealias val var void volatile when where while yield",
        before_names: "class interface enum record object fun new extends implements",
        ..C_LIKE
    },
    Language {
        names: "go golang",
        quotes: "\"'`",
        keywords: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr",
        values: "true false nil iota",
        built_in: "append cap close complex copy delete imag len make new panic print println real recover",
        before_names: "func type",
        ..C_LIKE
    },
    Language {
        names: "swift",
        quotes: "\"",
        keywords: "actor any as associatedtype async await break case catch class continue convenience default defer deinit do else enum extension fallthrough fileprivate final for func get guard if import in indirect init inout internal is lazy let mutating nonisolated open operator optional override private protocol public repeat required rethrows return self Self set some static struct subscript super switch throw throws try typealias unowned var weak where while",
        values: "true false nil",
        before_names: "func class struct enum protocol extension actor",
        ..C_LIKE
    },
    Language {
        names: "php php3 php4 php5 php6 php7 php8 php-template",
        line: &["//", "#"],
        keywords: "abstract and array as break callable case catch class clone const continue declare default do echo else elseif empty enum extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset list match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield bool float int string void mixed",
        before_names: "function class interface trait enum new",
        ..C_LIKE
    },
    Language {
        names: "ruby rb gemspec podspec thor irb",
        keywords: "alias and begin break case class def defined? do else elsif end ensure for if in module next not or redo rescue retry return self super then undef unless until when while yield include extend require attr_accessor attr_reader attr_writer raise",
        values: "true false nil",
        before_names: "def class module",
        ..WITH_HASH
    },
    Language {
        names: "bash sh zsh shell console shellsession",
        keywords: "if then else elif fi for while until in do done case esac function select",
        built_in: "alias bg bind break builtin cd chdir command continue declare dirs disown echo enable eval exec exit export fg getopts hash help history jobs kill let local logout mapfile popd printf pushd pwd read readonly return set shift shopt source sudo suspend test times trap type typeset ulimit umask unalias unset wait",
        values: "true false",
        ..WITH_HASH
    },
    Language {
        names: "perl pl pm r lua makefile mk mak make",
        line: &["#", "--"],
        keywords: "and break do else elseif elsif end for foreach function goto if ifeq ifneq include endif in last local my next not or our package print repeat require return sub then unless until use while",
        values: "true false nil TRUE FALSE NULL NA Inf NaN",
        before_names: "function sub package",
        ..WITH_HASH
    },
    Language {
        names: "vbnet vb",
        line: &["'"],
        quotes: "\"",
        keywords: "AddHandler And As Boolean ByRef Byte ByVal Case Catch Class Const Decimal Dim Do Double Each Else ElseIf End Enum Exit Finally For Friend Function Get Handles If Imports In Inherits Integer Interface Is Loop Long Me Module MyBase Namespace New Next Not Object Of Optional Or Overrides Private Property Protected Public Return Select Set Shared Single String Structure Sub Then Throw To Try Until Using While With",
        values: "True False Nothing",
        before_names: "Class Function Sub Module",
        ..C_LIKE
    },
    Language { names: "graphql gql", line: &["#"], block: None, keywords: "query mutation subscription type input schema directive interface union scalar fragment enum on", before_names: "query mutation subscription type input interface union scalar fragment enum", ..C_LIKE },
    Language {
        names: "sql",
        line: &["--", "#"],
        keywords: "add all alter and as asc begin between by cascade case check column commit constraint create cross database default delete desc distinct drop else end exists foreign from full grant group having if in index inner insert into is join key left like limit not offset on or order outer primary references replace returning right rollback select set table then to transaction trigger truncate union unique update using values view when where with bigint boolean char date datetime decimal double float int integer json numeric real smallint text time timestamp tinyint varchar",
        built_in: "avg cast coalesce concat count lower max min now round sum upper",
        before_names: "",
        ..C_LIKE
    },
    Language { names: "wasm", line: &[";;"], block: Some(("(;", ";)")), keywords: "module func param result local global export import memory data table elem type block loop if else end call return", ..C_LIKE },
];

fn has(list: &str, word: &str) -> bool {
    !word.is_empty() && list.split(' ').any(|known| known == word)
}

/// Splits a program into parts; `None` for a language that has no colours. Its name is written like after "```".
pub fn parts<'a>(language: &str, code: &'a str) -> Option<Vec<(Kind, &'a str)>> {
    let language = language.to_lowercase();
    let mut parts = Parts { code, from: 0, list: Vec::new() };
    match language.as_str() {
        "xml" | "html" | "xhtml" | "rss" | "atom" | "xjb" | "xsd" | "xsl" | "plist" | "wsf" | "svg" => parts.markup(),
        "css" | "scss" | "less" => parts.styles(),
        "json" | "jsonc" | "json5" => parts.words(&Language { values: "true false null", ..C_LIKE }, true, false),
        "yaml" | "yml" | "ini" | "toml" => parts.settings(),
        "diff" | "patch" => parts.lines(|line| match line.as_bytes().first() {
            _ if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff ") || line.starts_with("index ") => Kind::Comment,
            Some(b'+') => Kind::Added,
            Some(b'-') => Kind::Removed,
            Some(b'@') => Kind::Value,
            _ => Kind::Plain,
        }),
        "markdown" | "md" | "mkdown" | "mkd" => parts.lines(|line| match line.trim_start().as_bytes().first() {
            Some(b'#') => Kind::Value,
            Some(b'>') => Kind::Tag,
            _ => Kind::Plain,
        }),
        "plaintext" | "text" | "txt" => parts.add(code.len(), Kind::Plain),
        name => {
            let found = LANGUAGES.iter().find(|language| has(language.names, name))?;
            parts.words(found, false, name == "sql");
        }
    }
    Some(parts.list)
}

struct Parts<'a> {
    code: &'a str,
    from: usize,
    list: Vec<(Kind, &'a str)>,
}

impl<'a> Parts<'a> {
    fn rest(&self) -> &'a str {
        &self.code[self.from..]
    }

    /// Takes the next `length` bytes. Neighbours of the same kind become one part.
    fn add(&mut self, length: usize, kind: Kind) {
        if length == 0 {
            return;
        }
        let end = self.from + length;
        match self.list.last_mut() {
            Some((last, text)) if *last == kind => *text = &self.code[self.from - text.len()..end],
            _ => self.list.push((kind, &self.code[self.from..end])),
        }
        self.from = end;
    }

    fn until(&self, end: &str, from: usize) -> usize {
        self.rest().get(from..).and_then(|rest| rest.find(end)).map_or(self.rest().len(), |at| from + at + end.len())
    }

    /// A text in quotes, up to the same quote or the end of the line.
    fn quoted(&self, quote: char) -> usize {
        let rest = self.rest();
        let triple = &rest[..rest.len().min(3)];
        if triple.chars().count() == 3 && triple.chars().all(|c| c == quote) {
            return self.until(triple, 3);
        }
        let mut is_escaped = false;
        for (at, c) in rest.char_indices().skip(1) {
            match c {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                '\n' if quote != '`' => return at,
                c if c == quote => return at + c.len_utf8(),
                _ => {}
            }
        }
        rest.len()
    }

    fn word(&self) -> &'a str {
        let rest = self.rest();
        let is_first = |c: char| c.is_alphabetic() || matches!(c, '_' | '$' | '#' | '@');
        if !rest.starts_with(is_first) {
            return "";
        }
        let end = rest.char_indices().skip(1).find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '$'))).map_or(rest.len(), |(at, _)| at);
        &rest[..end]
    }

    fn number(&self) -> usize {
        let rest = self.rest();
        let is_number = rest.starts_with(|c: char| c.is_ascii_digit());
        if is_number { rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_'))).unwrap_or(rest.len()) } else { 0 }
    }

    /// With `has_keys`, a text before a colon is a key.
    fn words(&mut self, language: &Language, has_keys: bool, ignores_case: bool) {
        let mut is_name = false;
        while let Some(c) = self.rest().chars().next() {
            let rest = self.rest();
            let word = self.word();
            let same = if ignores_case { word.to_lowercase() } else { word.to_owned() };
            let next = rest[word.len()..].trim_start();
            if has(language.keywords, &same) {
                self.add(word.len(), Kind::Keyword);
                is_name = has(language.before_names, &same);
            } else if let Some((start, end)) = language.block.filter(|(start, _)| rest.starts_with(start)) {
                self.add(self.until(end, start.len()), Kind::Comment);
            } else if language.line.iter().any(|start| rest.starts_with(start)) {
                self.add(rest.find('\n').unwrap_or(rest.len()), Kind::Comment);
            } else if language.quotes.contains(c) {
                let length = self.quoted(c);
                let is_key = has_keys && rest[length..].trim_start().starts_with(':');
                self.add(length, if is_key { Kind::Value } else { Kind::Text });
            } else if !word.is_empty() {
                let kind = match () {
                    () if has(language.values, &same) || word.starts_with('$') => Kind::Value,
                    () if is_name => Kind::Name,
                    () if has(language.built_in, &same) => Kind::BuiltIn,
                    () if language.has_calls && next.starts_with('(') => Kind::Name,
                    () => Kind::Plain,
                };
                self.add(word.len(), kind);
                is_name = false;
            } else if self.number() > 0 {
                self.add(self.number(), Kind::Value);
            } else {
                is_name &= c.is_whitespace();
                self.add(c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn markup(&mut self) {
        while !self.rest().is_empty() {
            let rest = self.rest();
            if rest.starts_with("<!--") {
                self.add(self.until("-->", 4), Kind::Comment);
            } else if rest.starts_with('<') {
                let end = self.from + self.until(">", 0);
                let mark = rest.find(|c: char| !matches!(c, '<' | '/' | '!' | '?')).unwrap_or(rest.len());
                self.add(mark, Kind::Plain);
                let name = self.rest().find(|c: char| c.is_whitespace() || matches!(c, '>' | '/')).unwrap_or(self.rest().len());
                self.add(name, Kind::Tag);
                while self.from < end {
                    let c = self.rest().chars().next().unwrap_or('>');
                    if matches!(c, '"' | '\'') {
                        self.add(self.quoted(c).min(end - self.from), Kind::Text);
                    } else if c.is_whitespace() || matches!(c, '=' | '/' | '>' | '?') {
                        self.add(c.len_utf8(), Kind::Plain);
                    } else {
                        let length = self.rest().find(|c: char| c.is_whitespace() || matches!(c, '=' | '/' | '>')).unwrap_or(1);
                        self.add(length.max(c.len_utf8()), Kind::Value);
                    }
                }
            } else {
                self.add(rest.find('<').unwrap_or(rest.len()), Kind::Plain);
            }
        }
    }

    fn styles(&mut self) {
        let mut depth = 0;
        while let Some(c) = self.rest().chars().next() {
            let rest = self.rest();
            let is_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
            let name = rest.trim_start_matches(['.', '#', '@', ':', '$']).find(|c| !is_name(c)).map_or(rest.len(), |at| at + rest.len() - rest.trim_start_matches(['.', '#', '@', ':', '$']).len());
            if rest.starts_with("/*") {
                self.add(self.until("*/", 2), Kind::Comment);
            } else if rest.starts_with("//") {
                self.add(rest.find('\n').unwrap_or(rest.len()), Kind::Comment);
            } else if matches!(c, '"' | '\'') {
                self.add(self.quoted(c), Kind::Text);
            } else if c.is_ascii_digit() || c == '#' && depth > 0 {
                let length = rest.char_indices().skip(1).find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '.' | '%'))).map_or(rest.len(), |(at, _)| at);
                self.add(length, Kind::Value);
            } else if c == '@' {
                self.add(name, Kind::Keyword);
            } else if matches!(c, '.' | '#' | '$') && name > 1 {
                self.add(name, Kind::Value);
            } else if c == ':' && depth == 0 && name > 1 {
                self.add(name, Kind::Tag);
            } else if is_name(c) {
                let is_property = rest[name..].trim_start().starts_with(':');
                self.add(name, if depth == 0 { Kind::Tag } else if is_property { Kind::Value } else { Kind::Plain });
            } else {
                depth += i32::from(c == '{') - i32::from(c == '}');
                self.add(c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn settings(&mut self) {
        while !self.rest().is_empty() {
            let line = self.rest().split_inclusive('\n').next().unwrap_or_default();
            let text = line.trim_start();
            let indent = line.len() - text.len();
            self.add(indent, Kind::Plain);
            if text.starts_with(['#', ';']) {
                self.add(text.len(), Kind::Comment);
                continue;
            }
            if text.starts_with('[') {
                self.add(text.len(), Kind::Value);
                continue;
            }
            let dash = if text.starts_with("- ") { 2 } else { 0 };
            self.add(dash, Kind::Plain);
            let text = &text[dash..];
            let key = text.find([':', '=']).map_or(0, |at| at + 1);
            self.add(key, Kind::Value);
            let value = &text[key..];
            let bare = value.split(" #").next().unwrap_or_default();
            let is_value = matches!(bare.trim(), "true" | "false" | "null" | "yes" | "no" | "on" | "off") || bare.trim().parse::<f64>().is_ok();
            self.add(bare.len(), if is_value { Kind::Value } else { Kind::Text });
            self.add(value.len() - bare.len(), Kind::Comment);
        }
    }

    fn lines(&mut self, kind: impl Fn(&str) -> Kind) {
        while !self.rest().is_empty() {
            let line = self.rest().split_inclusive('\n').next().unwrap_or_default();
            self.add(line.len(), kind(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(language: &str, code: &str) -> Vec<(Kind, String)> {
        let parts = parts(language, code).expect("a known language");
        assert_eq!(parts.iter().map(|(_, text)| *text).collect::<String>(), code, "nothing is lost");
        parts.into_iter().filter(|(kind, _)| *kind != Kind::Plain).map(|(kind, text)| (kind, text.to_owned())).collect()
    }

    fn is(list: &[(Kind, String)], expected: &[(Kind, &str)]) {
        assert_eq!(list.iter().map(|(kind, text)| (*kind, text.as_str())).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn the_words_of_a_program_get_their_colours() {
        use Kind::*;
        is(&found("js", "const 名 = add(1, 'a\\'b'); // 註解"), &[(Keyword, "const"), (Name, "add"), (Value, "1"), (Text, "'a\\'b'"), (Comment, "// 註解")]);
        is(&found("Python", "def f(x):\n    return None  # end"), &[(Keyword, "def"), (Name, "f"), (Keyword, "return"), (Value, "None"), (Comment, "# end")]);
        is(&found("rust", "/* a\nb */ let x: u8 = 0x1F;"), &[(Comment, "/* a\nb */"), (Keyword, "let"), (Keyword, "u8"), (Value, "0x1F")]);
        is(&found("sql", "SELECT count(*) FROM users"), &[(Keyword, "SELECT"), (BuiltIn, "count"), (Keyword, "FROM")]);
        is(&found("sh", "echo $HOME"), &[(BuiltIn, "echo"), (Value, "$HOME")]);
    }

    #[test]
    fn other_texts_get_their_colours() {
        use Kind::*;
        is(&found("json", "{\"a\": \"b\", \"c\": true}"), &[(Value, "\"a\""), (Text, "\"b\""), (Value, "\"c\""), (Value, "true")]);
        is(&found("html", "<a href=\"x\">字</a><!-- c -->"), &[(Tag, "a"), (Value, "href"), (Text, "\"x\""), (Tag, "a"), (Comment, "<!-- c -->")]);
        is(&found("css", ".a { color: #fff; }"), &[(Value, ".a"), (Value, "color"), (Value, "#fff")]);
        is(&found("yaml", "a: b # c\n- d: 1"), &[(Value, "a:"), (Text, " b"), (Comment, " # c\n"), (Value, "d: 1")]);
        is(&found("diff", "+a\n-b\n c"), &[(Added, "+a\n"), (Removed, "-b\n")]);
        assert!(parts("no-such-language", "a").is_none());
    }

    #[test]
    fn broken_programs_do_not_end_the_search() {
        for language in ["js", "html", "css", "yaml", "json", "diff", "md", "py"] {
            for code in ["", "'", "\"\"\"", "/*", "<", "<a", "<a b='", "@", "$", "#", "{{", "\\", "é\"ü", "a:", "-", "`${"] {
                found(language, code);
            }
        }
    }
}
