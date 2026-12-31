// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The elements of a file with what hangs below them, because one can name another that comes later.

use crate::Error;
use crate::text::error_at;
use crate::xml::{Event, Xml};
use std::collections::BTreeMap;

/// The most elements of a file, so that a hostile one does not fill the memory with empty ones.
const MOST: usize = 5_000_000;

/// The number of the element that holds the whole file.
pub(super) const ROOT: usize = 0;

#[derive(Debug, Default)]
pub(super) struct Element {
    /// The name without the short name of its namespace. Elements of other formats have an empty one.
    pub name: String,
    pub values: Vec<(String, String)>,
    pub children: Vec<usize>,
    /// The text right inside of it.
    pub text: String,
    /// Where it begins in the file.
    pub at: usize,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|value| value.0 == name).map(|value| value.1.as_str())
    }
}

pub(super) struct Tree<'a> {
    text: &'a str,
    pub all: Vec<Element>,
    /// The numbers of the elements with an `id`.
    pub ids: BTreeMap<String, usize>,
}

impl<'a> Tree<'a> {
    pub fn read(text: &'a str) -> Result<Tree<'a>, Error> {
        let mut xml = Xml::new(text);
        let mut tree = Tree { text, all: Vec::new(), ids: BTreeMap::new() };
        let mut open: Vec<usize> = Vec::new();
        loop {
            match xml.next()? {
                Event::Start(tag) => {
                    let number = tree.all.len();
                    // Old and small files do not say the namespace
                    let own = tag.space.is_empty() || tag.space == "http://www.w3.org/2000/svg";
                    if open.is_empty() && !(own && tag.name == "svg") {
                        return Err(xml.error(tag.at, format!("<{}> stands where <svg> should be", tag.name)));
                    }
                    if number >= MOST {
                        return Err(xml.error(tag.at, "too many elements"));
                    }
                    let mut values = Vec::new();
                    for pair in xml.pairs(&tag) {
                        let (name, value) = pair?;
                        // "xlink:href" and "inkscape:label" are known without their namespaces
                        let short = name.rsplit_once(':').map_or(name, |(_, short)| short);
                        let short = if name.starts_with("xmlns") { name } else { short };
                        values.push((short.to_string(), xml.value(value, tag.at)?.into_owned()));
                    }
                    let name = if own { tag.name.to_string() } else { String::new() };
                    let element = Element { name, values, at: tag.at, ..Element::default() };
                    if let Some(id) = element.get("id") {
                        tree.ids.entry(id.to_string()).or_insert(number);
                    }
                    tree.all.push(element);
                    if let Some(&above) = open.last() {
                        tree.all[above].children.push(number);
                    }
                    open.push(number);
                }
                Event::Text(text) => {
                    if let Some(&number) = open.last() {
                        tree.all[number].text.push_str(&text);
                    }
                }
                Event::End => {
                    open.pop();
                }
                Event::Done => break,
            }
        }
        if tree.all.is_empty() { Err(Error::new("the SVG file", "it is empty")) } else { Ok(tree) }
    }

    /// The error at an element.
    pub fn error(&self, element: usize, what: impl Into<String>) -> Error {
        error_at(self.text.as_bytes(), self.all[element].at, what)
    }
}
