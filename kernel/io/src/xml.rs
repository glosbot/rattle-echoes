// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! XML as 3MF, AMF and SVG files use it (W3C, Extensible Markup Language 1.0, fifth edition, and Namespaces in XML 1.0):
//! one element after the other, without a tree, so that a file of a gigabyte needs no more memory than itself.

use crate::Error;
use crate::text::error_at;
use std::borrow::Cow;
use std::fmt::Write;

/// How deep elements may lie in each other.
const DEEPEST: usize = 1000;
/// The longest text that a name of its own (`<!ENTITY`) may stand for. Such a text holds no other name, so a file cannot
/// grow beyond a multiple of its size.
const LONGEST: usize = 1000;

/// What comes next in a file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event<'a> {
    /// An element begins. One without contents ends right after it, with an `End` of its own.
    Start(Tag<'a>),
    /// The element that began last, and has not ended yet, ends.
    End,
    /// Text between elements, never empty.
    Text(Cow<'a, str>),
    /// The file is at its end, and every element has ended.
    Done,
}

/// The beginning of an element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tag<'a> {
    /// The name without the short name of its namespace.
    pub name: &'a str,
    /// The address of its namespace; empty where it has none.
    pub space: &'a str,
    /// Where it begins in the text.
    pub at: usize,
    raw: &'a str,
}

/// Goes through a text element by element.
#[derive(Debug)]
pub(crate) struct Xml<'a> {
    pub text: &'a str,
    pub at: usize,
    /// The full names of the elements that have not ended.
    open: Vec<&'a str>,
    /// Short names of namespaces with their addresses, and how many elements were open around the one that says it.
    spaces: Vec<(usize, &'a str, &'a str)>,
    entities: Vec<(&'a str, &'a str)>,
    ends_now: bool,
}

/// The bytes of a file as text: UTF-8, UTF-16 with its mark, or Latin 1 where the file says so.
pub(crate) fn decoded(data: &[u8]) -> Result<Cow<'_, str>, Error> {
    let halves = |pair: fn([u8; 2]) -> u16| -> Result<Cow<'_, str>, Error> {
        let units: Vec<u16> = data[2..].chunks_exact(2).map(|b| pair([b[0], b[1]])).collect();
        String::from_utf16(&units).map(Cow::Owned).map_err(|_| Error::new("the file", "this is not UTF-16 text"))
    };
    match data {
        [0xff, 0xfe, ..] => return halves(u16::from_le_bytes),
        [0xfe, 0xff, ..] => return halves(u16::from_be_bytes),
        _ => {}
    }
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    std::str::from_utf8(data).map(Cow::Borrowed).or_else(|error| {
        let head = data[..data.len().min(200)].to_ascii_lowercase();
        let head = head.split(|&b| b == b'>').next().unwrap_or_default();
        if [&b"iso-8859-1"[..], b"windows-1252"].iter().any(|name| head.windows(name.len()).any(|part| part == *name)) {
            return Ok(Cow::Owned(data.iter().map(|&b| char::from(b)).collect()));
        }
        Err(error_at(data, error.valid_up_to(), "this is not UTF-8 text"))
    })
}

impl<'a> Xml<'a> {
    pub fn new(text: &'a str) -> Xml<'a> {
        Xml { text, at: 0, open: Vec::new(), spaces: Vec::new(), entities: Vec::new(), ends_now: false }
    }

    /// The error at a place of the text.
    pub fn error(&self, at: usize, message: impl Into<String>) -> Error {
        error_at(self.text.as_bytes(), at, message)
    }

    /// How many elements have begun and not ended.
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    pub fn next(&mut self) -> Result<Event<'a>, Error> {
        if self.ends_now {
            self.ends_now = false;
            return Ok(self.end());
        }
        loop {
            let rest = &self.text[self.at..];
            if rest.is_empty() {
                return match self.open.last() {
                    Some(name) => Err(self.error(self.at, format!("the file ends within <{name}>"))),
                    None => Ok(Event::Done),
                };
            }
            if !rest.starts_with('<') {
                let length = rest.find('<').unwrap_or(rest.len());
                let (at, raw) = (self.at, &rest[..length]);
                self.at += length;
                if self.open.is_empty() {
                    if raw.trim_matches(is_space).is_empty() {
                        continue;
                    }
                    return Err(self.error(at, "text stands outside of all elements"));
                }
                return Ok(Event::Text(self.value(raw, at)?));
            }
            if let Some(rest) = rest.strip_prefix("</") {
                let length = rest.find('>').ok_or_else(|| self.error(self.at, "an end without \">\""))?;
                let name = rest[..length].trim_end_matches(is_space);
                if self.open.last() != Some(&name) {
                    let text = match self.open.last() {
                        Some(open) => format!("</{name}> stands where </{open}> should be"),
                        None => format!("</{name}> ends what did not begin"),
                    };
                    return Err(self.error(self.at, text));
                }
                self.at += 2 + length + 1;
                return Ok(self.end());
            }
            if let Some(rest) = rest.strip_prefix("<![CDATA[") {
                let length = rest.find("]]>").ok_or_else(|| self.error(self.at, "a text without its end"))?;
                self.at += 9 + length + 3;
                if length == 0 || self.open.is_empty() {
                    continue;
                }
                return Ok(Event::Text(Cow::Borrowed(&rest[..length])));
            }
            if rest.starts_with("<!--") {
                self.pass("-->")?;
            } else if rest.starts_with("<?") {
                self.pass("?>")?;
            } else if rest.starts_with("<!DOCTYPE") {
                self.doctype()?;
            } else {
                return self.start();
            }
        }
    }

    /// Goes behind the next place with this text.
    fn pass(&mut self, end: &str) -> Result<(), Error> {
        let length =
            self.text[self.at + 2..].find(end).ok_or_else(|| self.error(self.at, "a remark without its end"))?;
        self.at += 2 + length + end.len();
        Ok(())
    }

    fn end(&mut self) -> Event<'a> {
        self.open.pop();
        let depth = self.open.len();
        while self.spaces.last().is_some_and(|space| space.0 >= depth) {
            self.spaces.pop();
        }
        Event::End
    }

    fn start(&mut self) -> Result<Event<'a>, Error> {
        let at = self.at;
        let rest = &self.text[at + 1..];
        // The end is the first ">" that is in no quotes
        let mut quote = 0;
        let length = rest.bytes().position(|byte| match byte {
            b'"' | b'\'' if quote == 0 => {
                quote = byte;
                false
            }
            b'>' => quote == 0,
            b'<' => quote == 0,
            _ => {
                if byte == quote {
                    quote = 0;
                }
                false
            }
        });
        let length =
            length.filter(|&l| rest.as_bytes()[l] == b'>').ok_or_else(|| self.error(at, "a \"<\" without \">\""))?;
        self.at = at + 1 + length + 1;
        let inside = &rest[..length];
        let (inside, ends) = inside.strip_suffix('/').map_or((inside, false), |inside| (inside, true));
        let name_end = inside.find(is_space).unwrap_or(inside.len());
        let (full, raw) = inside.split_at(name_end);
        if full.is_empty() || full.starts_with(|c: char| c.is_ascii_digit() || "!?\"'=-.".contains(c)) {
            return Err(self.error(at, "an element without a name"));
        }
        if self.open.len() >= DEEPEST {
            return Err(self.error(at, "too many elements in each other"));
        }
        if raw.contains("xmlns") {
            let depth = self.open.len();
            for pair in (Tag { name: full, space: "", at, raw }).pairs() {
                let (name, value) = pair.map_err(|what| self.error(at, what))?;
                let short = if name == "xmlns" { Some("") } else { name.strip_prefix("xmlns:") };
                if let Some(short) = short {
                    // Some drawing programs hide the addresses behind names of their own
                    let entity = value.strip_prefix('&').and_then(|v| v.strip_suffix(';'));
                    let known = entity.and_then(|entity| self.entities.iter().find(|known| known.0 == entity));
                    self.spaces.push((depth, short, known.map_or(value, |known| known.1)));
                }
            }
        }
        let (short, name) = full.split_once(':').unwrap_or(("", full));
        let space = self.space(short);
        if space.is_none() && !short.is_empty() {
            return Err(self.error(at, format!("the file does not say what \"{short}:\" is")));
        }
        self.open.push(full);
        self.ends_now = ends;
        Ok(Event::Start(Tag { name, space: space.unwrap_or(""), at, raw }))
    }

    /// The address that a short name stands for here.
    pub fn space(&self, short: &str) -> Option<&'a str> {
        self.spaces.iter().rev().find(|space| space.1 == short).map(|space| space.2)
    }

    /// Takes the names out of a document type that stand for a text, and passes the rest.
    fn doctype(&mut self) -> Result<(), Error> {
        let start = self.at;
        let without_end = |xml: &Xml| xml.error(start, "a document type without its end");
        let rest = &self.text[start..];
        let end = rest.find('>').ok_or_else(|| without_end(self))?;
        let Some(open) = rest[..end].find('[') else {
            self.at += end + 1;
            return Ok(());
        };
        let inner = &rest[open + 1..];
        let close = inner.find("]>").or_else(|| inner.find(']')).ok_or_else(|| without_end(self))?;
        for piece in inner[..close].split("<!ENTITY").skip(1) {
            let mut words = piece.trim_start_matches(is_space).splitn(2, is_space);
            let (name, value) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
            let value = value.trim_start_matches(is_space);
            let quote = value.chars().next().filter(|c| "\"'".contains(*c));
            let value = quote.and_then(|quote| value[1..].split(quote).next());
            // One that names a file or other names is not known, which is an error where it is used
            if let Some(value) = value
                && value.len() <= LONGEST
                && !value.contains(['&', '<'])
            {
                self.entities.push((name, value));
            }
        }
        let behind = open + 1 + close + 1;
        let end = rest[behind..].find('>').ok_or_else(|| without_end(self))?;
        self.at += behind + end + 1;
        Ok(())
    }

    /// A text of the file with the characters that it means, and the marks of it replaced. `at` is where it stands.
    pub fn value(&self, raw: &'a str, at: usize) -> Result<Cow<'a, str>, Error> {
        if !raw.contains('&') {
            return Ok(Cow::Borrowed(raw));
        }
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(start) = rest.find('&') {
            out.push_str(&rest[..start]);
            rest = &rest[start + 1..];
            let name = rest.find(';').map(|end| &rest[..end]);
            let name = name.ok_or_else(|| self.error(at, "a \"&\" without \";\""))?;
            rest = &rest[name.len() + 1..];
            let code = name.strip_prefix('#').map(|code| {
                let hexadecimal = code.strip_prefix(['x', 'X']);
                hexadecimal.map_or_else(|| code.parse().ok(), |code| u32::from_str_radix(code, 16).ok())
            });
            match (name, code) {
                (_, Some(code)) => out.push(
                    code.and_then(char::from_u32).ok_or_else(|| self.error(at, format!("&{name}; is no character")))?,
                ),
                ("amp", _) => out.push('&'),
                ("lt", _) => out.push('<'),
                ("gt", _) => out.push('>'),
                ("quot", _) => out.push('"'),
                ("apos", _) => out.push('\''),
                _ => {
                    let known = self.entities.iter().find(|known| known.0 == name);
                    let short: String = name.chars().take(40).collect();
                    out.push_str(known.ok_or_else(|| self.error(at, format!("&{short}; is not known")))?.1);
                }
            }
        }
        out.push_str(rest);
        Ok(Cow::Owned(out))
    }

    /// The names and values of a tag, as they stand in the file.
    pub fn pairs(&self, tag: &Tag<'a>) -> impl Iterator<Item = Result<(&'a str, &'a str), Error>> + use<'a, '_> {
        let at = tag.at;
        tag.pairs().map(move |pair| pair.map_err(|what| self.error(at, what)))
    }

    /// The value under a name, which can have the short name of a namespace: "p:UUID" as the file writes it.
    pub fn get(&self, tag: &Tag<'a>, name: &str) -> Result<Option<Cow<'a, str>>, Error> {
        for pair in self.pairs(tag) {
            let (found, value) = pair?;
            if found == name {
                return self.value(value, tag.at).map(Some);
            }
        }
        Ok(None)
    }

    /// The value under a name of another namespace, whatever its short name is.
    pub fn get_in(&self, tag: &Tag<'a>, space: &str, name: &str) -> Result<Option<Cow<'a, str>>, Error> {
        for pair in self.pairs(tag) {
            let (found, value) = pair?;
            if let Some((short, found)) = found.split_once(':')
                && found == name
                && self.space(short) == Some(space)
            {
                return self.value(value, tag.at).map(Some);
            }
        }
        Ok(None)
    }

    /// Passes everything up to the end of the element that began last.
    pub fn skip(&mut self) -> Result<(), Error> {
        let depth = self.depth();
        while self.depth() >= depth {
            self.next()?;
        }
        Ok(())
    }

    /// The text of the element that began last, without that of the elements inside it. It ends there.
    pub fn text_inside(&mut self) -> Result<String, Error> {
        let depth = self.depth();
        let mut out = String::new();
        while self.depth() >= depth {
            if let Event::Text(text) = self.next()?
                && self.depth() == depth
            {
                out.push_str(&text);
            }
        }
        Ok(out)
    }
}

impl<'a> Tag<'a> {
    fn pairs(&self) -> impl Iterator<Item = Result<(&'a str, &'a str), &'static str>> + use<'a> {
        let mut rest = self.raw;
        std::iter::from_fn(move || {
            rest = rest.trim_start_matches(is_space);
            if rest.is_empty() {
                return None;
            }
            let Some(equals) = rest.find('=') else {
                rest = "";
                return Some(Err("a name without a value"));
            };
            let name = rest[..equals].trim_end_matches(is_space);
            let value = rest[equals + 1..].trim_start_matches(is_space);
            let quote = value.as_bytes().first().copied().filter(|b| b"\"'".contains(b));
            let end = quote.and_then(|quote| value.as_bytes()[1..].iter().position(|&b| b == quote));
            let Some(end) = end else {
                rest = "";
                return Some(Err("a value without quotes"));
            };
            rest = &value[end + 2..];
            Some(Ok((name, &value[1..end + 1])))
        })
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

/// Calls `each` for every element inside the one that began last, up to its end. `each` takes the element to its end.
pub(crate) fn inside<'a>(
    xml: &mut Xml<'a>,
    mut each: impl FnMut(&mut Xml<'a>, Tag<'a>) -> Result<(), Error>,
) -> Result<(), Error> {
    let depth = xml.depth();
    while xml.depth() >= depth {
        if let Event::Start(tag) = xml.next()? {
            each(xml, tag)?;
        }
    }
    Ok(())
}

/// A text as it is written between elements and in quotes.
pub(crate) fn xml(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            // A reader makes spaces of these where they stand as they are
            '\t' | '\n' | '\r' => {
                let _ = write!(out, "&#{};", u32::from(c));
            }
            // XML cannot hold these at all
            '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}' => out.push('\u{fffd}'),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All events in short.
    fn story(text: &str) -> Result<String, Error> {
        let mut xml = Xml::new(text);
        let mut out = String::new();
        loop {
            match xml.next()? {
                Event::Start(tag) => {
                    let _ = write!(out, "<{}|{}", tag.space, tag.name);
                    for pair in xml.pairs(&tag).collect::<Vec<_>>() {
                        let (name, value) = pair?;
                        let _ = write!(out, " {name}={}", xml.value(value, tag.at)?);
                    }
                }
                Event::End => out.push('>'),
                Event::Text(text) => out.push_str(&text),
                Event::Done => return Ok(out),
            }
        }
    }

    #[test]
    fn elements_come_one_after_the_other() {
        let text = "<?xml version=\"1.0\"?>\n<!-- > < --><a x='1' y = \"&lt;&#65;&#x42;>\"><b/> t&amp;u <c:d xmlns:c=\"other\"/>\
                    <![CDATA[<x>]]></a>\n";
        assert_eq!(story(text).unwrap(), "<|a x=1 y=<AB><|b> t&u <other|d xmlns:c=other><x>>");
        // A namespace counts within its element, and the nearest one counts
        let text = "<a xmlns=\"1\"><a xmlns=\"2\"><b/></a><b/></a>";
        assert_eq!(story(text).unwrap(), "<1|a xmlns=1<2|a xmlns=2<2|b>><1|b>>");
        let text =
            "<!DOCTYPE svg PUBLIC \"-//W3C\" [ <!ENTITY ns \"http://x\"> <!ENTITY e 'v'>\n]><a xmlns=\"&ns;\">&e;</a>";
        assert_eq!(story(text).unwrap(), "<http://x|a xmlns=http://xv>");
    }

    #[test]
    fn faults_have_their_line() {
        for (text, message) in [
            ("<a>\n<b>\n</a>", "line 3: </a> stands where </b> should be"),
            ("<a>\n<b/>", "line 2: the file ends within <a>"),
            ("</a>", "line 1: </a> ends what did not begin"),
            ("<a>&x;</a>", "line 1: &x; is not known"),
            ("<a>&#xd800;</a>", "line 1: &#xd800; is no character"),
            ("<a x=1/>", "line 1: a value without quotes"),
            ("<a x/>", "line 1: a name without a value"),
            ("<a x=\"1", "line 1: a \"<\" without \">\""),
            ("<a <b/>", "line 1: a \"<\" without \">\""),
            ("< a/>", "line 1: an element without a name"),
            ("<c:a/>", "line 1: the file does not say what \"c:\" is"),
            ("<a/>text", "line 1: text stands outside of all elements"),
            ("<!-- ", "line 1: a remark without its end"),
            ("<!DOCTYPE a [<!ENTITY x \"&y;&y;\"><!ENTITY y \"yy\">]><a>&x;</a>", "line 1: &x; is not known"),
        ] {
            assert_eq!(story(text).unwrap_err().to_string(), message, "{text}");
        }
        assert!(story(&"<a>".repeat(100_000)).unwrap_err().to_string().contains("too many elements"));
    }

    #[test]
    fn old_codes_are_read() {
        assert_eq!(decoded(b"\xef\xbb\xbf<a/>").unwrap(), "<a/>");
        assert_eq!(decoded(b"\xff\xfe<\0\xe4\0").unwrap(), "<\u{e4}");
        assert_eq!(decoded(b"\xfe\xff\0<\0a").unwrap(), "<a");
        assert_eq!(decoded(b"<?xml encoding=\"ISO-8859-1\"?>\xe4").unwrap(), "<?xml encoding=\"ISO-8859-1\"?>\u{e4}");
        assert!(decoded(b"<a>\xe4</a>").is_err() && decoded(b"\xff\xfe\0\xd8").is_err());
    }
}
