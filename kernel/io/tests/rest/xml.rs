// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A small strict XML 1.0 reader with namespaces, for the tests only. No DTD, no CDATA, no comments (the files that we
//! write have none): whatever is not expected is an error.

use std::collections::BTreeMap;

/// An element with its namespace, attributes and children.
#[derive(Debug)]
pub struct Element {
    pub space: String,
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<Element>,
    pub text: String,
}

/// The one root element of a document.
pub fn read(data: &[u8]) -> Result<Element, String> {
    let text = std::str::from_utf8(data).map_err(|_| "xml: not UTF-8")?;
    if let Some(c) = text.chars().find(|&c| !legal(c)) {
        return Err(format!("xml: the character U+{:04X} is not allowed", u32::from(c)));
    }
    let mut p = Parser { rest: text };
    if p.rest.starts_with("<?xml ") {
        let end = p.rest.find("?>").ok_or("xml: the declaration does not end")?;
        let declaration = &p.rest[..end];
        if !declaration.contains("version=\"1.0\"") || !declaration.contains("encoding=\"UTF-8\"") {
            return Err("xml: the declaration is not for version 1.0 in UTF-8".into());
        }
        p.rest = &p.rest[end + 2..];
    }
    p.space();
    let spaces = BTreeMap::from([("xml".to_string(), "http://www.w3.org/XML/1998/namespace".to_string())]);
    let root = p.element(&spaces, 0)?;
    p.space();
    if p.rest.is_empty() { Ok(root) } else { Err("xml: something after the root element".into()) }
}

fn legal(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn pass(&mut self, word: &str) -> bool {
        let found = self.rest.starts_with(word);
        if found {
            self.rest = &self.rest[word.len()..];
        }
        found
    }

    fn name(&mut self) -> Result<&'a str, String> {
        let end = self.rest.find(|c: char| !(c.is_alphanumeric() || "_-.:".contains(c))).unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(end);
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit() || "-.".contains(c)) {
            return Err(format!("xml: a name should be here: {}", self.rest.chars().take(20).collect::<String>()));
        }
        self.rest = rest;
        Ok(name)
    }

    /// Text up to `stop`, with references put in. In an attribute, white space that stands as it is becomes a blank.
    fn text(&mut self, stop: char, attribute: bool) -> Result<String, String> {
        let mut out = String::new();
        loop {
            let c = self.rest.chars().next().ok_or("xml: ends early")?;
            if c == stop {
                return Ok(out);
            }
            if c == '<' {
                return Err("xml: < inside a value".into());
            }
            self.rest = &self.rest[c.len_utf8()..];
            if c == '&' {
                let end = self.rest.find(';').ok_or("xml: a reference without ;")?;
                let word = &self.rest[..end];
                self.rest = &self.rest[end + 1..];
                out.push(match word {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => {
                        let number = match word.strip_prefix("#x") {
                            Some(hex) => u32::from_str_radix(hex, 16).ok(),
                            None => word.strip_prefix('#').and_then(|d| d.parse().ok()),
                        };
                        let c = number.and_then(char::from_u32).filter(|&c| legal(c));
                        c.ok_or_else(|| format!("xml: the reference &{word}; is not known"))?
                    }
                });
            } else if attribute && "\t\n\r".contains(c) {
                out.push(' ');
            } else {
                out.push(c);
            }
        }
    }

    fn element(&mut self, around: &BTreeMap<String, String>, depth: usize) -> Result<Element, String> {
        if depth > 20 || !self.pass("<") {
            return Err("xml: an element should be here".into());
        }
        let tag = self.name()?;
        let mut attributes = BTreeMap::new();
        let mut spaces = around.clone();
        let ended = loop {
            let before = self.rest.len();
            self.space();
            if self.pass("/>") {
                break true;
            }
            if self.pass(">") {
                break false;
            }
            if before == self.rest.len() {
                return Err("xml: no blank before an attribute".into());
            }
            let key = self.name()?;
            self.space();
            if !self.pass("=") {
                return Err("xml: an attribute without =".into());
            }
            self.space();
            let quote = self.rest.chars().next().filter(|&c| c == '"' || c == '\'').ok_or("xml: no quote")?;
            self.rest = &self.rest[1..];
            let value = self.text(quote, true)?;
            self.rest = &self.rest[1..];
            if key == "xmlns" {
                spaces.insert(String::new(), value);
            } else if let Some(prefix) = key.strip_prefix("xmlns:") {
                spaces.insert(prefix.to_string(), value);
            } else if attributes.insert(key.to_string(), value).is_some() {
                return Err(format!("xml: the attribute {key} is there twice"));
            }
        };
        let (prefix, name) = tag.split_once(':').unwrap_or(("", tag));
        let space = spaces.get(prefix).cloned().unwrap_or_default();
        if space.is_empty() {
            return Err(format!("xml: {tag} has no namespace"));
        }
        let mut element = Element { space, name: name.into(), attributes, children: Vec::new(), text: String::new() };
        while !ended {
            element.text += &self.text('<', false)?;
            if self.pass("</") {
                if self.name()? != tag {
                    return Err(format!("xml: {tag} is closed by another name"));
                }
                self.space();
                if !self.pass(">") {
                    return Err("xml: a closing tag does not end".into());
                }
                break;
            }
            element.children.push(self.element(&spaces, depth + 1)?);
        }
        Ok(element)
    }
}
