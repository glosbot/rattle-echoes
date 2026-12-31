// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A small independent reader for USD text files (.usda), for tests only. It is written from the
//! published format, not from the writer. It panics on anything malformed or not understood.

use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// Named values: metadata of the layer, of a prim or of an attribute, and dictionaries.
pub type Map = BTreeMap<String, Value>;

/// A value as written in the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// One number.
    Number(f64),
    /// `true` or `false`.
    Bool(bool),
    /// A string, token or asset path.
    Text(String),
    /// A scene path `<...>`, as written.
    Path(String),
    /// A tuple `(...)`.
    Tuple(Vec<Value>),
    /// A list `[...]` that is not stored flat.
    List(Vec<Value>),
    /// A list of numbers (`width` 1) or of equally long tuples of numbers, stored flat.
    Numbers { width: usize, data: Vec<f64> },
    /// A dictionary `{...}`.
    Dictionary(Map),
    /// `None`: the value is blocked.
    None,
}

/// How a prim is declared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Specifier {
    /// `def`: a real prim.
    Def,
    /// `class`: abstract, not drawn by itself.
    Class,
    /// `over`: only adds opinions.
    Over,
}

/// An attribute, or a relationship (type name `rel`, its targets as the value).
#[derive(Debug, Clone, Default)]
pub struct Attribute {
    /// The type as written, with `[]` for arrays.
    pub type_name: String,
    /// The default value, if written.
    pub value: Option<Value>,
    /// The metadata in ( ) after the value.
    pub metadata: Map,
    /// The source path of `.connect`.
    pub connect: Option<String>,
}

/// A prim as written.
#[derive(Debug, Clone)]
pub struct Prim {
    /// `def`, `class` or `over`.
    pub specifier: Specifier,
    /// The type name, empty if none is written.
    pub kind: String,
    /// The prim name.
    pub name: String,
    /// The metadata in ( ); list operations are stored under the plain key.
    pub metadata: Map,
    /// Attributes and relationships by name.
    pub attributes: BTreeMap<String, Attribute>,
    /// Child prims in file order.
    pub children: Vec<Prim>,
}

/// One USD layer.
#[allow(dead_code)] // a test need not read every field
#[derive(Debug, Clone)]
pub struct Layer {
    /// The layer metadata; a bare string is stored as `comment`.
    pub metadata: Map,
    /// The root prims.
    pub prims: Vec<Prim>,
}

/// A material as a preview surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// `displayName`, else the prim name of the material.
    pub name: String,
    /// `diffuseColor` as in the file.
    pub color: [f64; 3],
    /// `metallic`.
    pub metallic: f64,
    /// `roughness`.
    pub roughness: f64,
    /// `opacity`.
    pub opacity: f64,
}

/// A mesh where the stage puts it.
#[allow(dead_code)] // a test need not read every field
#[derive(Debug, Clone)]
pub struct Placed {
    /// The path on the composed stage.
    pub path: String,
    /// Display names (else prim names) from the root down to the mesh.
    pub names: Vec<String>,
    /// Local to world.
    pub place: Matrix,
    /// The points in local coordinates.
    pub points: Vec<Vec3>,
    /// Corner indices, turned to right handed.
    pub triangles: Vec<[u32; 3]>,
    /// One normal for each triangle corner, or none at all.
    pub normals: Vec<Vec3>,
    /// `doubleSided`.
    pub double_sided: bool,
    /// `subdivisionScheme`.
    pub subdivision: String,
    /// The written extent.
    pub extent: [Vec3; 2],
    /// The material bound to the mesh.
    pub look: Option<Look>,
    /// The material of each triangle.
    pub triangle_looks: Vec<Option<Look>>,
    /// The constant `primvars:displayColor`.
    pub display_color: Option<[f64; 3]>,
}

/// The deepest nesting of prims, values and references.
const DEPTH: usize = 64;

struct Parser<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn fail(&self, what: &str) -> ! {
        let line = 1 + self.text.as_bytes()[..self.at].iter().filter(|&&b| b == b'\n').count();
        panic!("usda line {line}: {what}")
    }

    fn byte(&self, ahead: usize) -> u8 {
        *self.text.as_bytes().get(self.at + ahead).unwrap_or(&0)
    }

    /// Skips blanks and comments, and line ends too if `lines`.
    fn blank(&mut self, lines: bool) {
        loop {
            match (self.byte(0), self.byte(1)) {
                (b' ' | b'\t' | b'\r', _) => self.at += 1,
                (b'\n', _) if lines => self.at += 1,
                (b'#', _) | (b'/', b'/') => {
                    while !matches!(self.byte(0), b'\n' | 0) {
                        self.at += 1;
                    }
                }
                (b'/', b'*') => match self.text[self.at + 2..].find("*/") {
                    Some(end) => self.at += end + 4,
                    None => self.fail("open comment"),
                },
                _ => return,
            }
        }
    }

    /// Takes the byte if it comes next, after blanks and line ends.
    fn take(&mut self, c: u8) -> bool {
        self.blank(true);
        let found = self.byte(0) == c;
        self.at += found as usize;
        found
    }

    fn expect(&mut self, c: u8) {
        if !self.take(c) {
            self.fail(&format!("expected '{}'", c as char));
        }
    }

    /// An identifier, with `:` allowed inside if `colons`; empty if none comes next.
    fn word(&mut self, colons: bool) -> &'a str {
        let start = self.at;
        loop {
            let c = self.byte(0);
            let first = self.at == start || self.byte_before() == b':';
            if c.is_ascii_alphabetic() || c == b'_' || (!first && (c.is_ascii_digit() || (colons && c == b':'))) {
                self.at += 1;
            } else {
                break;
            }
        }
        if self.at > start && self.byte_before() == b':' {
            self.fail("name ends in ':'");
        }
        &self.text[start..self.at]
    }

    fn byte_before(&self) -> u8 {
        if self.at == 0 { 0 } else { self.text.as_bytes()[self.at - 1] }
    }

    fn string(&mut self) -> String {
        self.blank(true);
        let q = self.byte(0);
        if q != b'"' && q != b'\'' {
            self.fail("expected a string");
        }
        let triple = self.byte(1) == q && self.byte(2) == q;
        self.at += if triple { 3 } else { 1 };
        let mut out = Vec::new();
        loop {
            let c = self.byte(0);
            if self.at >= self.text.len() || (c == b'\n' && !triple) {
                self.fail("open string");
            }
            self.at += 1;
            if c == q && (!triple || (self.byte(0) == q && self.byte(1) == q)) {
                self.at += if triple { 2 } else { 0 };
                break;
            }
            if c != b'\\' {
                out.push(c);
                continue;
            }
            let e = self.byte(0);
            self.at += 1;
            out.push(match e {
                b'n' => b'\n',
                b't' => b'\t',
                b'r' => b'\r',
                b'a' => 7,
                b'b' => 8,
                b'f' => 12,
                b'v' => 11,
                b'x' => self.code(16, 2),
                b'0'..=b'7' => {
                    self.at -= 1;
                    self.code(8, 3)
                }
                other => other,
            });
        }
        String::from_utf8(out).unwrap_or_else(|_| self.fail("string is not UTF-8"))
    }

    fn code(&mut self, radix: u32, most: usize) -> u8 {
        let mut n = 0;
        let mut count = 0;
        while count < most {
            let Some(d) = (self.byte(0) as char).to_digit(radix) else { break };
            n = n * radix + d;
            count += 1;
            self.at += 1;
        }
        if count == 0 || n > 255 {
            self.fail("bad escape");
        }
        n as u8
    }

    /// The text between the current byte and `close`.
    fn until(&mut self, close: char) -> String {
        let rest = &self.text[self.at + 1..];
        let end = rest.find([close, '\n']).filter(|&e| rest.as_bytes()[e] == close as u8);
        let Some(end) = end else { self.fail("open path") };
        self.at += end + 2;
        rest[..end].to_string()
    }

    fn starts_number(&self) -> bool {
        let rest = &self.text.as_bytes()[self.at..];
        matches!(self.byte(0), b'0'..=b'9' | b'-' | b'.') || rest.starts_with(b"inf") || rest.starts_with(b"nan")
    }

    fn number(&mut self) -> f64 {
        self.blank(true);
        let start = self.at;
        if !self.starts_number() {
            self.fail("expected a number");
        }
        self.at += 1;
        while self.byte(0).is_ascii_alphanumeric()
            || self.byte(0) == b'.'
            || (matches!(self.byte(0), b'+' | b'-') && matches!(self.byte_before(), b'e' | b'E'))
        {
            self.at += 1;
        }
        let t = &self.text[start..self.at];
        let named = t.contains(['n', 'N']) && !matches!(t, "inf" | "-inf" | "nan");
        match t.parse() {
            Ok(n) if !named => n,
            _ => self.fail(&format!("bad number '{t}'")),
        }
    }

    /// Items up to `close`, separated by commas; a comma may follow the last.
    fn items(&mut self, close: u8, mut item: impl FnMut(&mut Self)) {
        while !self.take(close) {
            item(self);
            if !self.take(b',') {
                self.expect(close);
                return;
            }
        }
    }

    /// The inside of a list, `[` already taken.
    fn list(&mut self) -> Value {
        self.blank(true);
        let start = self.at;
        let mut data = Vec::new();
        if self.starts_number() {
            self.items(b']', |p| data.push(p.number()));
            return Value::Numbers { width: 1, data };
        }
        if self.take(b'(') {
            self.blank(true);
            if self.starts_number() {
                self.at = start;
                let mut width = 0;
                self.items(b']', |p| {
                    p.expect(b'(');
                    let before = data.len();
                    p.items(b')', |p| data.push(p.number()));
                    let n = data.len() - before;
                    if width != 0 && n != width {
                        p.fail("tuples of different lengths");
                    }
                    width = n;
                });
                return Value::Numbers { width, data };
            }
            self.at = start;
        }
        let mut list = Vec::new();
        self.items(b']', |p| list.push(p.value()));
        Value::List(list)
    }

    fn value(&mut self) -> Value {
        self.blank(true);
        self.depth += 1;
        if self.depth > DEPTH {
            self.fail("nested too deeply");
        }
        let value = match self.byte(0) {
            b'"' | b'\'' => Value::Text(self.string()),
            b'<' => Value::Path(self.until('>')),
            b'@' if self.byte(1) != b'@' => Value::Text(self.until('@')),
            b'(' => {
                self.at += 1;
                let mut items = Vec::new();
                self.items(b')', |p| items.push(p.value()));
                Value::Tuple(items)
            }
            b'[' => {
                self.at += 1;
                self.list()
            }
            b'{' => Value::Dictionary(self.dictionary()),
            _ if self.starts_number() => Value::Number(self.number()),
            _ => match self.word(false) {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                "None" => Value::None,
                other => self.fail(&format!("not a value: '{other}'")),
            },
        };
        self.depth -= 1;
        value
    }

    /// A statement ends at a line end or `;`, or before `close`.
    fn end(&mut self, close: u8) {
        self.blank(false);
        if matches!(self.byte(0), b'\n' | b';') {
            self.at += 1;
        } else if self.byte(0) != close || close == 0 {
            self.fail("expected the end of the line");
        }
    }

    fn put<T>(&self, map: &mut BTreeMap<String, T>, key: String, v: T) {
        if map.contains_key(&key) {
            self.fail(&format!("'{key}' twice"));
        }
        map.insert(key, v);
    }

    fn dictionary(&mut self) -> Map {
        self.expect(b'{');
        let mut map = Map::new();
        while !self.take(b'}') {
            if self.word(false).is_empty() {
                self.fail("expected a type in a dictionary");
            }
            if self.take(b'[') {
                self.expect(b']');
            }
            self.blank(false);
            let key = match self.byte(0) {
                b'"' | b'\'' => self.string(),
                _ => self.word(true).to_string(),
            };
            self.expect(b'=');
            let v = self.value();
            self.put(&mut map, key, v);
            self.end(b'}');
        }
        map
    }

    /// Metadata in ( ), `(` already taken.
    fn metadata(&mut self) -> Map {
        let mut map = Map::new();
        while !self.take(b')') {
            if matches!(self.byte(0), b'"' | b'\'') {
                let text = Value::Text(self.string());
                self.put(&mut map, "comment".into(), text);
            } else {
                let mut key = self.word(true);
                if matches!(key, "prepend" | "append" | "add") {
                    self.blank(false);
                    key = self.word(true);
                }
                if matches!(key, "" | "delete" | "reorder") {
                    self.fail("metadata not understood");
                }
                self.expect(b'=');
                let v = self.value();
                self.put(&mut map, key.to_string(), v);
            }
            self.end(b')');
        }
        map
    }

    /// One attribute or relationship; `word` is its first word.
    fn property(&mut self, mut word: &'a str, prim: &mut Prim) {
        while matches!(word, "custom" | "uniform" | "varying" | "prepend" | "append" | "add") {
            self.blank(false);
            word = self.word(false);
        }
        let mut type_name = word.to_string();
        if type_name.is_empty() || matches!(word, "delete" | "reorder" | "variantSet") {
            self.fail(&format!("statement '{word}' not understood"));
        }
        if self.byte(0) == b'[' && self.byte(1) == b']' {
            self.at += 2;
            type_name += "[]";
        }
        self.blank(false);
        let name = self.word(true).to_string();
        if name.is_empty() {
            self.fail("expected a property name");
        }
        let old = prim
            .attributes
            .entry(name)
            .or_insert_with(|| Attribute { type_name: type_name.clone(), ..Attribute::default() });
        if old.type_name != type_name {
            self.fail("one property with two types");
        }
        let connect = self.byte(0) == b'.';
        if connect {
            self.at += 1;
            if self.word(false) != "connect" {
                self.fail("only .connect is understood");
            }
        }
        self.blank(false);
        if self.byte(0) == b'=' {
            self.at += 1;
            let v = self.value();
            if connect {
                let Value::Path(p) = v else { self.fail("connect needs one path") };
                if old.connect.replace(p).is_some() {
                    self.fail("connected twice");
                }
            } else if old.value.replace(v).is_some() {
                self.fail("property set twice");
            }
        } else if connect {
            self.fail("connect without a path");
        }
        self.blank(false);
        if self.byte(0) == b'(' {
            self.at += 1;
            for (key, v) in self.metadata() {
                self.put(&mut old.metadata, key, v);
            }
        }
        self.end(0);
    }

    /// A prim after its specifier.
    fn prim(&mut self, specifier: Specifier) -> Prim {
        self.blank(true);
        let kind = self.word(false).to_string();
        let name = self.string();
        let ok = name
            .bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()));
        if !ok || name.is_empty() {
            self.fail(&format!("bad prim name '{name}'"));
        }
        let mut prim =
            Prim { specifier, kind, name, metadata: Map::new(), attributes: BTreeMap::new(), children: Vec::new() };
        if self.take(b'(') {
            prim.metadata = self.metadata();
        }
        self.expect(b'{');
        self.depth += 1;
        if self.depth > DEPTH {
            self.fail("nested too deeply");
        }
        let mut names = std::collections::BTreeSet::new();
        while !self.take(b'}') {
            let word = self.word(false);
            match specifier_of(word) {
                Some(s) => {
                    let child = self.prim(s);
                    if !names.insert(child.name.clone()) {
                        self.fail(&format!("two prims named '{}'", child.name));
                    }
                    prim.children.push(child);
                }
                None => self.property(word, &mut prim),
            }
        }
        self.depth -= 1;
        self.blank(false);
        if self.byte(0) != b'\n' && self.byte(0) != 0 {
            self.fail("expected a line end after '}'");
        }
        prim
    }
}

fn specifier_of(word: &str) -> Option<Specifier> {
    match word {
        "def" => Some(Specifier::Def),
        "class" => Some(Specifier::Class),
        "over" => Some(Specifier::Over),
        _ => None,
    }
}

/// Reads the text of a layer.
pub fn parse(text: &str) -> Layer {
    let mut p = Parser { text, at: 0, depth: 0 };
    if text.lines().next().map(str::trim_end) != Some("#usda 1.0") {
        p.fail("the first line is not '#usda 1.0'");
    }
    let metadata = if p.take(b'(') { p.metadata() } else { Map::new() };
    let mut prims: Vec<Prim> = Vec::new();
    loop {
        p.blank(true);
        if p.at >= text.len() {
            break;
        }
        let word = p.word(false);
        let Some(s) = specifier_of(word) else { p.fail(&format!("expected a prim, found '{word}'")) };
        let prim = p.prim(s);
        if prims.iter().any(|q| q.name == prim.name) {
            p.fail(&format!("two root prims named '{}'", prim.name));
        }
        prims.push(prim);
    }
    if let Some(v) = metadata.get("defaultPrim") {
        assert!(prims.iter().any(|q| *v == Value::Text(q.name.clone())), "defaultPrim {v:?} does not exist");
    }
    Layer { metadata, prims }
}

/// One authored prim that contributes to a composed prim.
#[derive(Clone)]
struct Opinion<'a> {
    prim: &'a Prim,
    /// Where it is written.
    at: String,
    /// The path renamings of the references it came through, innermost first.
    maps: Vec<(String, String)>,
}

impl Opinion<'_> {
    /// A written target, made absolute and moved into the composed namespace.
    fn target(&self, written: &str) -> String {
        let mut path = written.to_string();
        if !path.starts_with('/') {
            let mut base = self.at.as_str();
            let mut rest = written;
            while let Some(r) = rest.strip_prefix("../") {
                base = &base[..base.rfind('/').unwrap_or(0)];
                rest = r;
            }
            let joint = if rest.starts_with('.') { "" } else { "/" };
            path = format!("{base}{joint}{rest}");
        }
        for (from, to) in &self.maps {
            if let Some(rest) = path.strip_prefix(from.as_str())
                && (rest.is_empty() || rest.starts_with(['/', '.']))
            {
                path = format!("{to}{rest}");
            }
        }
        path
    }
}

/// A composed prim: its opinions, the strongest first.
struct Node<'a> {
    path: String,
    ops: Vec<Opinion<'a>>,
}

/// A material binding in force: the material and whether it beats bindings further down.
type Binding = Option<(String, bool)>;

impl<'a> Node<'a> {
    fn add(&mut self, layer: &'a Layer, op: Opinion<'a>, depth: usize) {
        assert!(depth < DEPTH, "{}: references go in a circle", self.path);
        self.ops.push(op.clone());
        let targets = match op.prim.metadata.get("references") {
            None | Some(Value::None) => Vec::new(),
            Some(Value::List(list)) => list.clone(),
            Some(one) => vec![one.clone()],
        };
        for t in targets {
            let Value::Path(t) = t else { panic!("{}: only internal references are understood: {t:?}", self.path) };
            let mut list = &layer.prims;
            let mut found: Option<&'a Prim> = None;
            for part in t.strip_prefix('/').expect("reference path must be absolute").split('/') {
                if let Some(above) = found {
                    assert!(!above.metadata.contains_key("references"), "{t}: target below a reference");
                }
                found = list.iter().find(|p| p.name == part);
                list = &found.unwrap_or_else(|| panic!("{}: no prim at <{t}>", self.path)).children;
            }
            let mut maps = vec![(t.clone(), op.at.clone())];
            maps.extend(op.maps.iter().cloned());
            self.add(layer, Opinion { prim: found.expect("target"), at: t, maps }, depth + 1);
        }
    }

    fn children(&self, layer: &'a Layer) -> Vec<Node<'a>> {
        let mut names: Vec<&str> = Vec::new();
        for op in self.ops.iter().rev() {
            for c in &op.prim.children {
                if !names.contains(&c.name.as_str()) {
                    names.push(&c.name);
                }
            }
        }
        names.iter().map(|n| self.child(layer, n).expect("child")).collect()
    }

    fn child(&self, layer: &'a Layer, name: &str) -> Option<Node<'a>> {
        let mut node = Node { path: format!("{}/{name}", self.path), ops: Vec::new() };
        for op in &self.ops {
            if let Some(prim) = op.prim.children.iter().find(|c| c.name == name) {
                let at = format!("{}/{name}", op.at);
                node.add(layer, Opinion { prim, at, maps: op.maps.clone() }, 0);
            }
        }
        (!node.ops.is_empty()).then_some(node)
    }

    fn kind(&self) -> &'a str {
        self.ops.iter().map(|o| o.prim.kind.as_str()).find(|k| !k.is_empty()).unwrap_or("")
    }

    fn specifier(&self) -> Specifier {
        self.ops.iter().map(|o| o.prim.specifier).find(|&s| s != Specifier::Over).unwrap_or(Specifier::Over)
    }

    fn meta(&self, key: &str) -> Option<&'a Value> {
        self.ops.iter().find_map(|o| o.prim.metadata.get(key))
    }

    /// The strongest opinion that sets the attribute.
    fn attr(&self, name: &str) -> Option<(&'a Attribute, &Opinion<'a>)> {
        let all = || self.ops.iter().filter_map(|o| Some((o.prim.attributes.get(name)?, o)));
        all().find(|(a, _)| a.value.is_some() || a.connect.is_some()).or_else(|| all().next())
    }

    fn value(&self, name: &str) -> Option<&'a Value> {
        self.attr(name).and_then(|(a, _)| a.value.as_ref()).filter(|v| **v != Value::None)
    }

    fn token(&self, name: &str) -> Option<&'a str> {
        self.value(name).map(|v| match v {
            Value::Text(t) => t.as_str(),
            _ => panic!("{}: {name} is not a token", self.path),
        })
    }

    /// The numbers of an array attribute with tuples of `width`; its type must be one of `types`.
    fn array(&self, name: &str, width: usize, types: &[&str]) -> Option<&'a [f64]> {
        let v = self.value(name)?;
        let t = &self.attr(name)?.0.type_name;
        assert!(types.contains(&t.as_str()), "{}: {name} has type {t}", self.path);
        match v {
            Value::Numbers { width: w, data } if *w == width => Some(data),
            Value::List(l) if l.is_empty() => Some(&[]),
            _ => panic!("{}: {name} is not a list of width {width}", self.path),
        }
    }

    fn ints(&self, name: &str) -> Option<Vec<usize>> {
        let data = self.array(name, 1, &["int[]"])?;
        let int = |&n: &f64| {
            assert!(n >= 0.0 && n.fract() == 0.0 && n < 4e9, "{}: {name} holds {n}", self.path);
            n as usize
        };
        Some(data.iter().map(int).collect())
    }

    fn vectors(&self, name: &str, types: &[&str]) -> Option<Vec<Vec3>> {
        Some(self.array(name, 3, types)?.chunks(3).map(|c| Vec3::new(c[0], c[1], c[2])).collect())
    }

    /// The binding that holds here, given the one inherited from above.
    fn binding(&self, above: &Binding) -> Binding {
        for op in &self.ops {
            let other = op.prim.attributes.keys().find(|k| k.starts_with("material:binding:"));
            assert!(other.is_none(), "{}: {other:?} is not understood", self.path);
        }
        let Some((a, op)) = self.attr("material:binding") else { return above.clone() };
        let target = match &a.value {
            Some(Value::Path(p)) => p,
            Some(Value::List(l)) => match l.as_slice() {
                [Value::Path(p)] => p,
                _ => panic!("{}: a binding needs one target", self.path),
            },
            _ => panic!("{}: a binding needs one target", self.path),
        };
        let applied = self.ops.iter().any(|o| match o.prim.metadata.get("apiSchemas") {
            Some(Value::List(l)) => l.contains(&Value::Text("MaterialBindingAPI".into())),
            _ => false,
        });
        assert!(applied, "{}: material:binding without MaterialBindingAPI in apiSchemas", self.path);
        if matches!(above, Some((_, true))) {
            return above.clone();
        }
        let stronger = a.metadata.get("bindMaterialAs") == Some(&Value::Text("strongerThanDescendants".into()));
        Some((op.target(target), stronger))
    }

    /// `displayName` if written, else the prim name.
    fn display_name(&self) -> String {
        match self.meta("displayName") {
            Some(Value::Text(t)) => t.clone(),
            None => self.path[self.path.rfind('/').map_or(0, |i| i + 1)..].to_string(),
            Some(other) => panic!("{}: displayName {other:?}", self.path),
        }
    }
}

/// The composed prim at an absolute path.
fn node_at<'a>(layer: &'a Layer, path: &str) -> Node<'a> {
    let mut node: Option<Node<'a>> = None;
    for part in path.strip_prefix('/').unwrap_or_else(|| panic!("path <{path}> is not absolute")).split('/') {
        node = match node {
            None => root(layer, part),
            Some(n) => n.child(layer, part),
        };
        assert!(node.is_some(), "no prim at <{path}>");
    }
    node.expect("path")
}

fn root<'a>(layer: &'a Layer, name: &str) -> Option<Node<'a>> {
    let prim = layer.prims.iter().find(|p| p.name == name)?;
    let at = format!("/{name}");
    let mut node = Node { path: at.clone(), ops: Vec::new() };
    node.add(layer, Opinion { prim, at, maps: Vec::new() }, 0);
    Some(node)
}

/// The preview surface of the material at `path`.
fn look(layer: &Layer, path: &str) -> Look {
    let material = node_at(layer, path);
    assert!(material.kind() == "Material", "{path} is bound but is no Material");
    let connected = |n: &Node, name: &str| {
        let (a, op) = n.attr(name)?;
        let target = op.target(a.connect.as_ref()?);
        let (prim, property) = target.rsplit_once('.').unwrap_or_else(|| panic!("<{target}> names no property"));
        Some((prim.to_string(), property.to_string()))
    };
    let (at, output) = connected(&material, "outputs:surface").unwrap_or_else(|| panic!("{path}: no surface"));
    let shader = node_at(layer, &at);
    assert!(output == "outputs:surface" && shader.attr(&output).is_some(), "{path}: bad surface {at}.{output}");
    let id = shader.token("info:id");
    assert!(shader.kind() == "Shader" && id == Some("UsdPreviewSurface"), "{at} is no UsdPreviewSurface");
    // An input is a value, or is connected to an input of a node above, or takes the default.
    let input = |name: &str| -> Option<Value> {
        let mut node = node_at(layer, &at);
        let mut name = format!("inputs:{name}");
        for _ in 0..DEPTH {
            let Some((prim, property)) = connected(&node, &name) else { return node.value(&name).cloned() };
            assert!(property.starts_with("inputs:"), "{at}: connected {property} (a texture?) is not understood");
            node = node_at(layer, &prim);
            assert!(node.attr(&property).is_some(), "no property {prim}.{property}");
            name = property;
        }
        panic!("{at}: connections go in a circle")
    };
    let number = |name: &str, default: f64| match input(name) {
        None => default,
        Some(Value::Number(n)) => n,
        Some(other) => panic!("{at}: {name} = {other:?}"),
    };
    let color = match input("diffuseColor") {
        None => [0.18; 3],
        Some(Value::Tuple(t)) => match t.as_slice() {
            [Value::Number(r), Value::Number(g), Value::Number(b)] => [*r, *g, *b],
            _ => panic!("{at}: diffuseColor is not a color"),
        },
        Some(other) => panic!("{at}: diffuseColor = {other:?}"),
    };
    Look {
        name: material.display_name(),
        color,
        metallic: number("metallic", 0.0),
        roughness: number("roughness", 0.5),
        opacity: number("opacity", 1.0),
    }
}

/// The transform of a prim relative to its parent, and whether it resets the stack.
fn local(node: &Node) -> (Matrix, bool) {
    let mut m = Matrix::IDENTITY;
    let mut reset = false;
    let order = match node.value("xformOpOrder") {
        None => return (m, reset),
        Some(Value::List(l)) => l,
        Some(other) => panic!("{}: xformOpOrder = {other:?}", node.path),
    };
    assert!(order.is_empty() || matches!(node.kind(), "Xform" | "Mesh"), "{}: ops on '{}'", node.path, node.kind());
    let three = |v: &Value| match v {
        Value::Tuple(t) => t
            .iter()
            .map(|n| match n {
                Value::Number(n) if n.is_finite() => *n,
                _ => panic!("{}: bad number in a transform", node.path),
            })
            .collect::<Vec<f64>>(),
        _ => panic!("{}: a transform needs tuples", node.path),
    };
    for (i, op) in order.iter().enumerate() {
        let Value::Text(op) = op else { panic!("{}: xformOpOrder holds {op:?}", node.path) };
        if op == "!resetXformStack!" && i == 0 {
            reset = true;
            continue;
        }
        let value = node.value(op).unwrap_or_else(|| panic!("{}: {op} has no value", node.path));
        let type_name = node.attr(op).expect("op").0.type_name.as_str();
        let mut parts = op.split(':');
        let step = match (parts.next(), parts.next(), type_name) {
            (Some("xformOp"), Some("translate"), "double3" | "float3") => {
                let t = three(value);
                assert!(t.len() == 3, "{}: {op} is not a triple", node.path);
                Matrix { origin: Vec3::new(t[0], t[1], t[2]), ..Matrix::IDENTITY }
            }
            (Some("xformOp"), Some("transform"), "matrix4d") => {
                let Value::Tuple(rows) = value else { panic!("{}: {op} is not a matrix", node.path) };
                let rows: Vec<Vec<f64>> = rows.iter().map(three).collect();
                assert!(rows.len() == 4 && rows.iter().all(|r| r.len() == 4), "{}: {op} is not 4x4", node.path);
                let last: Vec<f64> = rows.iter().map(|r| r[3]).collect();
                assert!(last == [0.0, 0.0, 0.0, 1.0], "{}: {op} is not affine", node.path);
                let v = |r: &[f64]| Vec3::new(r[0], r[1], r[2]);
                Matrix { x: v(&rows[0]), y: v(&rows[1]), z: v(&rows[2]), origin: v(&rows[3]) }
            }
            _ => panic!("{}: {op} of type {type_name} is not understood", node.path),
        };
        // The first op is the outermost: each later one acts before those already there.
        m = step.then(&m);
    }
    (m, reset)
}

fn mesh(layer: &Layer, node: &Node, names: Vec<String>, place: Matrix, binding: &Binding) -> Placed {
    let at = &node.path;
    let points = node.vectors("points", &["point3f[]", "point3d[]"]).unwrap_or_else(|| panic!("{at}: no points"));
    let counts = node.ints("faceVertexCounts").unwrap_or_else(|| panic!("{at}: no faceVertexCounts"));
    let indices = node.ints("faceVertexIndices").unwrap_or_else(|| panic!("{at}: no faceVertexIndices"));
    assert!(counts.iter().all(|&c| c == 3), "{at}: a face is no triangle");
    assert!(indices.len() == 3 * counts.len(), "{at}: counts and indices do not agree");
    assert!(indices.iter().all(|&i| i < points.len()), "{at}: index out of range");
    let left = match node.token("orientation") {
        None | Some("rightHanded") => false,
        Some("leftHanded") => true,
        Some(other) => panic!("{at}: orientation {other}"),
    };
    let turn: [usize; 3] = if left { [0, 2, 1] } else { [0, 1, 2] };
    let triangles: Vec<[u32; 3]> = indices.chunks(3).map(|c| turn.map(|k| c[k] as u32)).collect();

    let name = if node.value("primvars:normals").is_some() { "primvars:normals" } else { "normals" };
    let mut normals = Vec::new();
    let types = ["normal3f[]", "normal3d[]", "float3[]"];
    if let Some(values) = node.vectors(name, &types) {
        let meta = node.ops.iter().find_map(|o| o.prim.attributes.get(name)?.metadata.get("interpolation"));
        let interpolation = match meta {
            Some(Value::Text(t)) => t.as_str(),
            None if name == "normals" => "vertex",
            None => "constant",
            Some(other) => panic!("{at}: interpolation {other:?}"),
        };
        let indexed = if name == "normals" { None } else { node.ints("primvars:normals:indices") };
        let wanted = match interpolation {
            "vertex" | "varying" => points.len(),
            "faceVarying" => indices.len(),
            "uniform" => counts.len(),
            "constant" => 1,
            other => panic!("{at}: interpolation {other}"),
        };
        let given = indexed.as_ref().map_or(values.len(), Vec::len);
        assert!(given == wanted, "{at}: {given} normals for {wanted} places ({interpolation})");
        for (f, face) in indices.chunks(3).enumerate() {
            for k in turn {
                let i = match interpolation {
                    "vertex" | "varying" => face[k],
                    "faceVarying" => 3 * f + k,
                    "uniform" => f,
                    _ => 0,
                };
                let i = indexed.as_ref().map_or(i, |x| x[i]);
                normals.push(*values.get(i).unwrap_or_else(|| panic!("{at}: normal index out of range")));
            }
        }
    }

    let extent = node.vectors("extent", &["float3[]"]).unwrap_or_else(|| panic!("{at}: no extent"));
    assert!(extent.len() == 2, "{at}: extent needs two points");
    let own = binding.as_ref().map(|b| look(layer, &b.0));
    let mut triangle_looks = vec![own.clone(); triangles.len()];
    let mut used = vec![false; triangles.len()];
    let mut subsets = 0;
    for sub in node.children(layer).iter().filter(|c| c.kind() == "GeomSubset") {
        let at = &sub.path;
        assert!(sub.specifier() == Specifier::Def, "{at}: a subset must be a def");
        assert!(sub.token("elementType").unwrap_or("face") == "face", "{at}: elementType is not face");
        assert!(sub.token("familyName") == Some("materialBind"), "{at}: familyName is not materialBind");
        let bound = sub.binding(binding).map(|b| look(layer, &b.0));
        for i in sub.ints("indices").unwrap_or_else(|| panic!("{at}: no indices")) {
            assert!(i < used.len(), "{at}: face {i} out of range");
            assert!(!used[i], "{at}: face {i} twice in the family");
            used[i] = true;
            triangle_looks[i] = bound.clone();
        }
        subsets += 1;
    }
    match node.token("subsetFamily:materialBind:familyType") {
        None | Some("nonOverlapping") => {}
        Some("partition") => assert!(subsets == 0 || used.iter().all(|&u| u), "{at}: partition with a gap"),
        Some(other) => panic!("{at}: materialBind family type {other}"),
    }

    // A constant display color may come from a prim above; the walk hands it down in `node`.
    let display_color = node.array("primvars:displayColor", 3, &["color3f[]"]).map(|c| {
        assert!(c.len() == 3, "{at}: only a constant displayColor is understood");
        [c[0], c[1], c[2]]
    });
    let double_sided = match node.value("doubleSided") {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) if *n == 0.0 || *n == 1.0 => *n == 1.0,
        Some(other) => panic!("{at}: doubleSided = {other:?}"),
    };
    Placed {
        path: at.clone(),
        names,
        place,
        points,
        triangles,
        normals,
        double_sided,
        subdivision: node.token("subdivisionScheme").unwrap_or("catmullClark").to_string(),
        extent: [extent[0], extent[1]],
        look: own,
        triangle_looks,
        display_color,
    }
}

/// What a prim hands down to its children.
#[derive(Clone)]
struct Above {
    names: Vec<String>,
    place: Matrix,
    binding: Binding,
    color: Option<[f64; 3]>,
}

fn walk(layer: &Layer, node: Node, above: &Above, out: &mut Vec<Placed>) {
    let at = &node.path;
    match node.specifier() {
        Specifier::Class => return,
        Specifier::Over => panic!("{at}: an 'over' without a 'def' is not on the stage"),
        Specifier::Def => {}
    }
    assert!(matches!(node.kind(), "" | "Xform" | "Scope" | "Mesh" | "Material"), "{at}: type {}", node.kind());
    assert!(node.meta("active") != Some(&Value::Bool(false)), "{at}: inactive prims are not understood");
    assert!(matches!(node.token("visibility"), None | Some("inherited")), "{at}: invisible prim");
    assert!(matches!(node.token("purpose"), None | Some("default")), "{at}: purpose is not understood");
    if node.meta("instanceable") == Some(&Value::Bool(true)) {
        let local = node.ops.iter().any(|o| o.maps.is_empty() && !o.prim.children.is_empty());
        assert!(!local, "{at}: children written below an instance are ignored by USD");
    }
    if node.kind() == "Material" {
        return;
    }
    let mut here = above.clone();
    here.names.push(node.display_name());
    let (m, reset) = local(&node);
    here.place = if reset { m } else { m.then(&above.place) };
    here.binding = node.binding(&above.binding);
    if let Some(c) = node.array("primvars:displayColor", 3, &["color3f[]"]) {
        here.color = (c.len() == 3).then(|| [c[0], c[1], c[2]]);
    }
    if node.kind() == "Mesh" {
        let mut placed = mesh(layer, &node, here.names.clone(), here.place, &here.binding);
        placed.display_color = here.color;
        out.push(placed);
    }
    for child in node.children(layer) {
        if !(node.kind() == "Mesh" && child.kind() == "GeomSubset") {
            walk(layer, child, &here, out);
        }
    }
}

impl Layer {
    /// All meshes of the stage, placed as a viewer places them.
    pub fn meshes(&self) -> Vec<Placed> {
        let top = Above { names: Vec::new(), place: Matrix::IDENTITY, binding: None, color: None };
        let mut out = Vec::new();
        for p in &self.prims {
            walk(self, root(self, &p.name).expect("root"), &top, &mut out);
        }
        out
    }
}

impl Placed {
    /// The points in world coordinates.
    pub fn world(&self) -> Vec<Vec3> {
        self.points.iter().map(|&p| self.place.point(p)).collect()
    }

    /// The signed volume in the world; a mirrored place turns the winding, as USD says.
    pub fn volume(&self) -> f64 {
        let w = self.world();
        let Some(&o) = w.first() else { return 0.0 };
        let from = |i: u32| {
            let p = w[i as usize];
            Vec3::new(p.x - o.x, p.y - o.y, p.z - o.z)
        };
        let six: f64 = self.triangles.iter().map(|t| from(t[0]).dot(from(t[1]).cross(from(t[2])))).sum();
        if self.place.determinant() < 0.0 { -six / 6.0 } else { six / 6.0 }
    }

    /// The area in the world.
    pub fn area(&self) -> f64 {
        let w = self.world();
        let twice = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| w[i as usize]);
            let n = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z).cross(Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z));
            n.dot(n).sqrt()
        };
        self.triangles.iter().map(twice).sum::<f64>() / 2.0
    }

    /// Whether every directed edge (by point index) occurs once and its reverse once.
    pub fn is_closed(&self) -> bool {
        let key = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
        let mut there = Vec::with_capacity(3 * self.triangles.len());
        let mut back = Vec::with_capacity(3 * self.triangles.len());
        for t in &self.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a == b {
                    return false;
                }
                there.push(key(a, b));
                back.push(key(b, a));
            }
        }
        there.sort_unstable();
        back.sort_unstable();
        !there.is_empty() && there.windows(2).all(|w| w[0] != w[1]) && there == back
    }
}
