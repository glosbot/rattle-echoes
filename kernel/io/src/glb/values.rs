// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The numbers of a glTF file: buffers, the views into them, and the accessors that say what the bytes mean.

use crate::Error;
use crate::json::Json;
use crate::model::Files;
use std::collections::BTreeMap;

/// So many values may a list have that says nothing about where they are, which makes them zero.
const MOST_ZEROS: usize = 1 << 24;

/// Reads lists of numbers.
pub(super) struct Values<'a> {
    json: &'a Json,
    inside: Option<&'a [u8]>,
    files: &'a Files<'a>,
    /// Buffers that lie outside of the GLB part, each read once.
    outside: BTreeMap<usize, Vec<u8>>,
}

/// What an address in the file leads to: bytes in the address itself (`data:`), or a file beside this one.
pub(super) fn fetch(uri: &str, files: &Files) -> Option<Vec<u8>> {
    let Some(rest) = uri.strip_prefix("data:") else {
        return files(&crate::threemf::plain(uri)).or_else(|| files(uri));
    };
    let (kind, text) = rest.split_once(',')?;
    if kind.ends_with(";base64") { base64(text) } else { Some(text.as_bytes().to_vec()) }
}

/// Bytes as letters (RFC 4648), with or without the marks at the end.
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes().filter(|byte| !byte.is_ascii_whitespace() && *byte != b'=') {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(six);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

/// How a list lies in the bytes.
struct Layout {
    count: usize,
    /// The number of its kind: 5120 to 5126.
    kind: u32,
    parts: usize,
    normalized: bool,
}

impl Layout {
    /// The bytes of one number.
    fn size(&self) -> usize {
        match self.kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        }
    }

    /// The number that begins at a place, as big as it is meant.
    fn number(&self, bytes: &[u8]) -> f64 {
        let short = || [bytes[0], bytes[1]];
        let long = || [bytes[0], bytes[1], bytes[2], bytes[3]];
        let (value, most) = match self.kind {
            5120 => (f64::from(bytes[0] as i8), 127.0),
            5121 => (f64::from(bytes[0]), 255.0),
            5122 => (f64::from(i16::from_le_bytes(short())), 32767.0),
            5123 => (f64::from(u16::from_le_bytes(short())), 65535.0),
            5125 => (f64::from(u32::from_le_bytes(long())), 4_294_967_295.0),
            _ => return f64::from(f32::from_le_bytes(long())),
        };
        if self.normalized { (value / most).max(-1.0) } else { value }
    }
}

impl<'a> Values<'a> {
    pub fn new(json: &'a Json, inside: Option<&'a [u8]>, files: &'a Files<'a>) -> Values<'a> {
        Values { json, inside, files, outside: BTreeMap::new() }
    }

    fn entry(&self, list: &str, number: usize) -> Result<&'a Json, Error> {
        let json: &'a Json = self.json;
        let entry = json.get(list).and_then(Json::as_list).and_then(|all| all.get(number));
        entry.ok_or_else(|| Error::new(format!("{list}, number {number}"), "it is not there"))
    }

    fn buffer(&mut self, number: usize) -> Result<&[u8], Error> {
        let entry = self.entry("buffers", number)?;
        let Some(uri) = entry.get("uri").and_then(Json::as_text) else {
            let inside = self.inside.filter(|_| number == 0);
            return inside.ok_or_else(|| Error::new(format!("buffer {number}"), "it has no bytes"));
        };
        if !self.outside.contains_key(&number) {
            let short: String = uri.chars().take(60).collect();
            let missing = || Error::new(format!("buffer {number}"), format!("\"{short}\" cannot be read"));
            self.outside.insert(number, fetch(uri, self.files).ok_or_else(missing)?);
        }
        Ok(self.outside.get(&number).map(Vec::as_slice).unwrap_or_default())
    }

    /// The bytes of a view, and how far its values are apart when it says that.
    pub fn view(&mut self, number: usize) -> Result<(&[u8], Option<usize>), Error> {
        let entry = self.entry("bufferViews", number)?;
        let wrong = |what: &str| Error::new(format!("bufferViews, number {number}"), what);
        if entry.get("extensions").is_some_and(|all| all.get("EXT_meshopt_compression").is_some()) {
            return Err(wrong("its numbers are packed with EXT_meshopt_compression, which is not read"));
        }
        let field = |key: &str| field(entry, key).map_err(|what| wrong(&what));
        let (start, stride) = (field("byteOffset")?.unwrap_or(0), field("byteStride")?);
        let length = field("byteLength")?.ok_or_else(|| wrong("it does not say its length"))?;
        let buffer = field("buffer")?.ok_or_else(|| wrong("it names no buffer"))?;
        let bytes = self.buffer(buffer)?.get(start..start + length);
        Ok((bytes.ok_or_else(|| wrong("it is longer than its buffer"))?, stride))
    }

    fn layout(&self, accessor: usize) -> Result<Layout, Error> {
        let entry = self.entry("accessors", accessor)?;
        let wrong = |what: String| Error::new(format!("accessors, number {accessor}"), what);
        let count = field(entry, "count").map_err(wrong)?.ok_or_else(|| wrong("it does not say its count".into()))?;
        let kind = field(entry, "componentType").map_err(wrong)?.unwrap_or(0);
        if ![5120, 5121, 5122, 5123, 5125, 5126].contains(&kind) {
            return Err(wrong(format!("the kind {kind} of numbers is not known")));
        }
        let parts = match entry.get("type").and_then(Json::as_text).unwrap_or_default() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            other => return Err(wrong(format!("the type \"{other}\" does not belong here"))),
        };
        Ok(Layout { count, kind: kind as u32, parts, normalized: entry.get("normalized") == Some(&Json::Bool(true)) })
    }

    /// How many values a list has.
    pub fn count(&self, accessor: usize) -> Result<usize, Error> {
        self.layout(accessor).map(|layout| layout.count)
    }

    /// Calls `put` with the number of each value, that of its part, and the number there.
    fn each(&mut self, accessor: usize, layout: &Layout, mut put: impl FnMut(usize, usize, f64)) -> Result<(), Error> {
        let entry = self.entry("accessors", accessor)?;
        let wrong = |what: String| Error::new(format!("accessors, number {accessor}"), what);
        if let Some(view) = field(entry, "bufferView").map_err(wrong)? {
            let start = field(entry, "byteOffset").map_err(wrong)?.unwrap_or(0);
            self.walk(view, start, layout, layout.count, &mut put).map_err(|what| at(&wrong, what))?;
        } else if layout.count > MOST_ZEROS {
            return Err(wrong(format!("{} values that are nowhere", layout.count)));
        }
        // Values that replace some of the others
        if let Some(sparse) = entry.get("sparse") {
            let get = |key: &str| sparse.get(key).unwrap_or(&Json::Null);
            let count = field(sparse, "count").map_err(wrong)?.unwrap_or(0);
            let (places, values) = (get("indices"), get("values"));
            let kind = field(places, "componentType").map_err(wrong)?.unwrap_or(0) as u32;
            if ![5121, 5123, 5125].contains(&kind) || count > layout.count {
                return Err(wrong("its replaced values do not hold together".into()));
            }
            let whole = Layout { count, kind, parts: 1, normalized: false };
            let mut numbers = Vec::new();
            for (list, layout) in [(places, &whole), (values, layout)] {
                let view = field(list, "bufferView").map_err(wrong)?;
                let view = view.ok_or_else(|| wrong("its replaced values are nowhere".into()))?;
                let start = field(list, "byteOffset").map_err(wrong)?.unwrap_or(0);
                let is_places = numbers.is_empty();
                let mut outside = None;
                let mut take = |i: usize, part: usize, value: f64| {
                    if is_places {
                        numbers.push(value as usize);
                        outside = outside.or((value as usize >= layout_count(entry)).then_some(value));
                    } else if let Some(&number) = numbers.get(i) {
                        put(number, part, value);
                    }
                };
                self.walk(view, start, layout, count, &mut take).map_err(|what| at(&wrong, what))?;
                if let Some(value) = outside {
                    return Err(wrong(format!("it replaces the value {value}, which is not there")));
                }
                if count == 0 {
                    break;
                }
            }
        }
        Ok(())
    }

    fn walk(
        &mut self,
        view: usize,
        start: usize,
        layout: &Layout,
        count: usize,
        put: &mut impl FnMut(usize, usize, f64),
    ) -> Result<(), Error> {
        let (bytes, stride) = self.view(view)?;
        let (size, own) = (layout.size(), layout.size() * layout.parts);
        let stride = stride.filter(|&stride| stride > 0).unwrap_or(own);
        let end = count.checked_sub(1).map_or(0, |last| last * stride + own);
        if stride < own || start + end > bytes.len() {
            return Err(Error::new(format!("bufferViews, number {view}"), "the values are longer than it"));
        }
        for i in 0..count {
            for part in 0..layout.parts {
                put(i, part, layout.number(&bytes[start + i * stride + part * size..]));
            }
        }
        Ok(())
    }

    /// The values of a list, `N` numbers each.
    pub fn read<const N: usize>(&mut self, accessor: usize) -> Result<Vec<[f64; N]>, Error> {
        let layout = self.layout(accessor)?;
        if layout.parts != N {
            let what = format!("its values have {} parts and should have {N}", layout.parts);
            return Err(Error::new(format!("accessors, number {accessor}"), what));
        }
        self.filled(accessor, &layout, [0.0; N])
    }

    /// Colours with three or four parts, as light.
    pub fn colours(&mut self, accessor: usize) -> Result<Vec<[f64; 4]>, Error> {
        let layout = self.layout(accessor)?;
        if layout.parts < 3 {
            return Err(Error::new(format!("accessors, number {accessor}"), "a colour has three or four parts"));
        }
        self.filled(accessor, &layout, [0.0, 0.0, 0.0, 1.0])
    }

    fn filled<const N: usize>(
        &mut self,
        accessor: usize,
        layout: &Layout,
        zero: [f64; N],
    ) -> Result<Vec<[f64; N]>, Error> {
        // The bytes are there for all values, or `each` refuses; so the list grows with them
        let mut out: Vec<[f64; N]> = Vec::new();
        self.each(accessor, layout, |i, part, value| {
            if i >= out.len() {
                out.resize(i + 1, zero);
            }
            out[i][part] = value;
        })?;
        out.resize(layout.count, zero);
        Ok(out)
    }

    /// The numbers of points.
    pub fn whole(&mut self, accessor: usize) -> Result<Vec<u32>, Error> {
        let layout = self.layout(accessor)?;
        if layout.parts != 1 || ![5121, 5123, 5125].contains(&layout.kind) {
            return Err(Error::new(format!("accessors, number {accessor}"), "it holds no whole numbers"));
        }
        let mut out = Vec::new();
        self.each(accessor, &layout, |i, _, value| {
            if i >= out.len() {
                out.resize(i + 1, 0);
            }
            out[i] = value as u32;
        })?;
        out.resize(layout.count, 0);
        Ok(out)
    }
}

/// An error of a view, with the list that needs it.
fn at(wrong: &impl Fn(String) -> Error, error: Error) -> Error {
    wrong(error.to_string())
}

fn layout_count(entry: &Json) -> usize {
    field(entry, "count").ok().flatten().unwrap_or(0)
}

/// A whole number under a key. An error for another kind of value, and for one beyond the size of any file.
fn field(entry: &Json, key: &str) -> Result<Option<usize>, String> {
    let Some(value) = entry.get(key) else { return Ok(None) };
    let number = value.as_number().filter(|n| *n >= 0.0 && n.fract() == 0.0 && *n < 1e12);
    number.map(|number| Some(number as usize)).ok_or_else(|| format!("\"{key}\" is no whole number"))
}
