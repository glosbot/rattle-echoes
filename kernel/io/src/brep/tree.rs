// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the shapes of a file to bodies and products.

use super::Brep;
use super::geometry::{self, Path};
use super::places::Places;
use super::shared::base::Base;
use super::shared::gather::{self, Use};
use super::shared::{FAR, Spot, Wire};
use super::text::Words;
use crate::Error;
use crate::exact::{Body, Edge, Face, Instance, Loop, Model, Product, Shell, Side};
use geom::Segment;
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// A shape inside another one.
#[derive(Clone, Copy)]
struct Child {
    /// Its number in `Reader::shapes`.
    shape: usize,
    /// Forwards, reversed, or neither: something inside of a face or a solid that is no border of it.
    way: Way,
    /// The number of its place in the file.
    place: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Forward,
    Reversed,
    Inside,
}

/// What a shape is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Vertex,
    Edge,
    Wire,
    Face,
    Shell,
    Solid,
    Compound,
}

enum Data {
    Vertex(Vec3),
    Edge(Line),
    /// The number of its surface, 0 for none, and that of its place.
    Face(usize, usize),
    Nothing,
}

/// The curves of an edge.
#[derive(Default)]
struct Line {
    /// The number of the curve and of its place, and the piece of it.
    curve: Option<(usize, usize, [f64; 2])>,
    on: Vec<Track>,
    /// It is only a point in space.
    is_point: bool,
}

/// A curve on a surface.
struct Track {
    /// The second one is for a border that walks the edge back.
    curves: [usize; 2],
    surface: usize,
    place: usize,
    ends: [f64; 2],
}

struct Shape {
    kind: Kind,
    data: Data,
    children: Vec<Child>,
}

/// Everything in the file.
pub struct Reader {
    places: Places,
    flat: Vec<Path>,
    curves: Vec<Path>,
    surfaces: Vec<Base>,
    shapes: Vec<Shape>,
    root: Child,
    left_out: BTreeMap<String, usize>,
    repairs: Vec<Error>,
    /// So many pieces may still be read, each as often as it is used.
    left: usize,
}

/// A body that grows face by face.
#[derive(Default)]
struct Growing {
    body: Body,
    corners: BTreeMap<(usize, u32), u32>,
    /// `None` for an edge that is only a point.
    edges: BTreeMap<(usize, u32), Option<u32>>,
}

/// Reads all tables. `version` is the one of the format.
pub fn tables(words: &mut Words, version: usize, size: usize) -> Result<Reader, Error> {
    let places = Places::read(words)?;
    let mut flat = Vec::new();
    for _ in 0..words.section("Curve2ds")? {
        flat.push(geometry::curve(words, true, 0)?);
    }
    let mut curves = Vec::new();
    for _ in 0..words.section("Curves")? {
        curves.push(geometry::curve(words, false, 0)?);
    }
    let mut surfaces = Vec::new();
    for _ in 0..words.section("Surfaces")? {
        surfaces.push(geometry::surface(words, 0)?);
    }
    let count = words.section("TShapes")?;
    let mut shapes: Vec<Shape> = Vec::new();
    for number in 0..count {
        shapes.push(shape(words, version, number, count)?);
    }
    let root = child(words, count, count)?.ok_or_else(|| words.error("the file does not say which shape it means"))?;
    let left = 100_000 + 100 * size;
    let (left_out, repairs) = (BTreeMap::new(), Vec::new());
    Ok(Reader { places, flat, curves, surfaces, shapes, root, left_out, repairs, left })
}

fn shape(words: &mut Words, version: usize, number: usize, count: usize) -> Result<Shape, Error> {
    let word = words.word()?;
    let (kind, data) = match word {
        b"Ve" => {
            words.number()?;
            let p = words.triple(false)?;
            if p.length() > FAR {
                return Err(words.error("this point is too far away"));
            }
            // Places of the corner on curves and surfaces: a parameter, the kind, and what belongs to it
            loop {
                words.number()?;
                match words.count()? {
                    0 => break,
                    1 => (words.count()?, words.count()?),
                    2 => (words.count()?, words.count()? + words.count()?),
                    3 => {
                        words.number()?;
                        (words.count()?, words.count()?)
                    }
                    kind => return Err(words.error(format!("a kind of place of a corner that is not known: {kind}"))),
                };
            }
            (Kind::Vertex, Data::Vertex(p))
        }
        b"Ed" => (Kind::Edge, Data::Edge(line(words, version)?)),
        b"Fa" => {
            words.flag()?;
            words.number()?;
            (Kind::Face, Data::Face(words.count()?, words.count()?))
        }
        b"Wi" => (Kind::Wire, Data::Nothing),
        b"Sh" => (Kind::Shell, Data::Nothing),
        b"So" => (Kind::Solid, Data::Nothing),
        b"CS" | b"Co" => (Kind::Compound, Data::Nothing),
        _ => return Err(words.unlike("the kind of a shape", word)),
    };
    // Seven flags in one word. A face can have the number of its triangles before them
    let mut flags = words.word()?;
    if kind == Kind::Face && flags == b"2" {
        words.count()?;
        flags = words.word()?;
    }
    if flags.len() != 7 || flags.iter().any(|flag| !matches!(flag, b'0' | b'1')) {
        return Err(words.unlike("seven flags", flags));
    }
    let mut children = Vec::new();
    while let Some(child) = child(words, number, count)? {
        children.push(child);
    }
    Ok(Shape { kind, data, children })
}

/// A shape that is used, or `None` at the end of a list. The file counts them from its end; only those that are there
/// already can be used.
fn child(words: &mut Words, ready: usize, count: usize) -> Result<Option<Child>, Error> {
    let word = words.word()?;
    let way = match word[0] {
        b'*' if word.len() == 1 => return Ok(None),
        b'+' => Way::Forward,
        b'-' => Way::Reversed,
        b'i' | b'e' => Way::Inside,
        _ => return Err(words.unlike("a shape", word)),
    };
    let number = std::str::from_utf8(&word[1..]).ok().and_then(|text| text.parse::<usize>().ok());
    let Some(shape) = number.and_then(|number| count.checked_sub(number)).filter(|shape| *shape < ready) else {
        return Err(words.unlike("a shape that was there before", word));
    };
    Ok(Some(Child { shape, way, place: words.count()? }))
}

fn line(words: &mut Words, version: usize) -> Result<Line, Error> {
    words.number()?;
    words.flag()?;
    words.flag()?;
    let mut line = Line { is_point: words.flag()?, ..Line::default() };
    loop {
        match words.count()? {
            0 => return Ok(line),
            1 => {
                let curve = (words.count()?, words.count()?, [words.number()?, words.number()?]);
                // A curve number 0 says that there is none
                line.curve = line.curve.or((curve.0 > 0).then_some(curve));
            }
            kind @ (2 | 3) => {
                let first = words.count()?;
                let second = if kind == 2 {
                    first
                } else {
                    // The number of the second curve and how smooth the seam is, in one word: 12CN
                    let word = words.word()?;
                    let digits = word.iter().take_while(|byte| byte.is_ascii_digit()).count();
                    if digits == word.len() {
                        words.word()?;
                    }
                    let number = std::str::from_utf8(&word[..digits]).ok().and_then(|text| text.parse().ok());
                    number.ok_or_else(|| words.unlike("the number of a curve", word))?
                };
                let (surface, place) = (words.count()?, words.count()?);
                let ends = [words.number()?, words.number()?];
                if version == 2 {
                    for _ in 0..4 {
                        words.word()?;
                    }
                }
                line.on.push(Track { curves: [first, second], surface, place, ends });
            }
            4 => {
                words.word()?;
                for _ in 0..4 {
                    words.count()?;
                }
            }
            // Edges of triangles
            kind @ 5..=7 => {
                for _ in 0..kind - 3 {
                    words.count()?;
                }
            }
            kind => return Err(words.error(format!("a kind of curve of an edge that is not known: {kind}"))),
        }
    }
}

impl Reader {
    /// The bodies and products of the file.
    pub fn finish(mut self) -> Result<Brep, Error> {
        let mut brep = Brep::default();
        self.products(&mut brep.model)?;
        self.loose(&mut brep)?;
        Ok(Brep { left_out: self.left_out, repairs: self.repairs, ..brep })
    }

    /// An error at a shape. Files count them from the end.
    fn error(&self, shape: usize, what: impl Into<String>) -> Error {
        Error::new(format!("shape {}", self.shapes.len() - shape), what)
    }

    fn spend(&mut self, shape: usize) -> Result<(), Error> {
        if self.left == 0 {
            return Err(self.error(shape, "the file uses its own pieces so often that the shapes would never end"));
        }
        self.left -= 1;
        Ok(())
    }

    fn leave_out(&mut self, what: &str) {
        *self.left_out.entry(what.into()).or_default() += 1;
    }

    fn inside(&mut self, shape: usize, outer: u32, place: usize) -> Result<u32, Error> {
        self.places.inside(outer, place).map_err(|what| self.error(shape, what))
    }

    /// The shapes in another one, all of one kind. What lies inside without being a border is left out.
    fn children(&mut self, shape: usize, wanted: Kind) -> Result<Vec<Child>, Error> {
        let mut result = Vec::new();
        for i in 0..self.shapes[shape].children.len() {
            let child = self.shapes[shape].children[i];
            let kind = self.shapes[child.shape].kind;
            if child.way == Way::Inside {
                self.leave_out(&format!("{kind:?} inside a {:?}", self.shapes[shape].kind));
            } else if kind == wanted {
                result.push(child);
            } else {
                let own = self.shapes[shape].kind;
                return Err(self.error(shape, format!("a {kind:?} where only a {wanted:?} can be, in a {own:?}")));
            }
        }
        Ok(result)
    }

    /// Every compound becomes a product, and so does a body that is somewhere else.
    fn products(&mut self, model: &mut Model) -> Result<(), Error> {
        // What each product is made from, and whether it is turned over
        type Key = (usize, bool);
        let is_body = |kind: Kind| matches!(kind, Kind::Solid | Kind::Shell | Kind::Face);
        let kind = |reader: &Reader, child: &Child| reader.shapes[child.shape].kind;
        let mut root = self.root;
        let has_part =
            |reader: &Reader, root: &Child| is_body(kind(reader, root)) || kind(reader, root) == Kind::Compound;
        if !has_part(self, &root) {
            return Ok(());
        }
        let mut needed: BTreeSet<Key> = BTreeSet::new();
        let place = self.inside(root.shape, 0, root.place)?;
        root.place = 0;
        let first = (root.shape, root.way == Way::Reversed);
        let mut waiting = vec![first];
        while let Some(key) = waiting.pop() {
            if !needed.insert(key) || kind(self, &Child { shape: key.0, ..root }) != Kind::Compound {
                continue;
            }
            for child in &self.shapes[key.0].children {
                let reversed = key.1 != (child.way == Way::Reversed);
                let is_moved = !self.places.is_still(child.place);
                if kind(self, child) == Kind::Compound || (is_body(kind(self, child)) && is_moved) {
                    waiting.push((child.shape, reversed));
                }
            }
        }
        // The outer ones first, as in other files: what a shape uses comes before it
        let keys: Vec<Key> = needed.into_iter().rev().collect();
        let numbers: BTreeMap<Key, usize> = keys.iter().enumerate().map(|(i, key)| (*key, i)).collect();
        for &(shape, reversed) in &keys {
            let mut product = Product::default();
            if self.shapes[shape].kind != Kind::Compound {
                product.bodies.extend(self.body(shape, reversed)?);
                model.products.push(product);
                continue;
            }
            for i in 0..self.shapes[shape].children.len() {
                let child = self.shapes[shape].children[i];
                self.spend(shape)?;
                let turned = reversed != (child.way == Way::Reversed);
                let kind = kind(self, &child);
                if child.way == Way::Inside && kind != Kind::Vertex {
                    self.leave_out(&format!("{kind:?} inside a Compound"));
                    continue;
                }
                if is_body(kind) && self.places.is_still(child.place) {
                    product.bodies.extend(self.body(child.shape, turned)?);
                } else if let Some(&number) = numbers.get(&(child.shape, turned)) {
                    let place = self.inside(shape, 0, child.place)?;
                    let place = *self.places.matrix(place);
                    product.parts.push(Instance { name: String::new(), product: number, place });
                }
            }
            model.products.push(product);
        }
        model.roots = vec![numbers[&first]];
        let place = *self.places.matrix(place);
        if place != Matrix::IDENTITY {
            let instance = Instance { name: String::new(), product: numbers[&first] + 1, place };
            model.products.iter_mut().flat_map(|product| &mut product.parts).for_each(|part| part.product += 1);
            model.products.insert(0, Product { parts: vec![instance], ..Product::default() });
            model.roots = vec![0];
        }
        Ok(())
    }

    /// A solid, a shell or a face as a body. `None` for one whose faces are only triangles.
    fn body(&mut self, shape: usize, reversed: bool) -> Result<Option<Body>, Error> {
        let mut growing = Growing::default();
        let kind = self.shapes[shape].kind;
        // The shells with their directions and places
        let mut shells = Vec::new();
        match kind {
            Kind::Solid => {
                if reversed {
                    self.repairs.push(self.error(shape, "a solid that is turned inside out, and was turned back"));
                }
                for child in self.children(shape, Kind::Shell)? {
                    let place = self.inside(shape, 0, child.place)?;
                    shells.push((child.shape, child.way == Way::Reversed, place));
                }
                if shells.is_empty() {
                    return Err(self.error(shape, "a solid without a shell"));
                }
            }
            _ => shells.push((shape, reversed, 0)),
        }
        growing.body.solid = kind == Kind::Solid;
        for (shell, reversed, place) in shells {
            let first = growing.body.faces.len() as u32;
            let faces = match kind {
                Kind::Face => vec![Child { shape, way: Way::Forward, place: 0 }],
                _ => self.children(shell, Kind::Face)?,
            };
            for child in faces {
                let place = self.inside(shell, place, child.place)?;
                let reversed = reversed != (child.way == Way::Reversed);
                if !self.face(&mut growing, child.shape, reversed, place)? {
                    self.leave_out(&format!("{kind:?} that has only triangles"));
                    return Ok(None);
                }
            }
            let faces: Vec<u32> = (first..growing.body.faces.len() as u32).collect();
            if faces.is_empty() {
                return Err(self.error(shell, "a shell without faces"));
            }
            let closed = gather::balance(&growing.body, &faces).values().all(|walks| *walks == 0);
            if growing.body.solid && !closed {
                return Err(self.error(shell, "the shell of a solid is not closed"));
            }
            growing.body.shells.push(Shell { closed, faces });
        }
        let mut body = growing.body;
        outside_first(&mut body);
        body.gap = gather::gap(&body);
        Ok(Some(body))
    }

    /// Adds a face to a body. False when it has no surface.
    fn face(&mut self, growing: &mut Growing, shape: usize, reversed: bool, place: u32) -> Result<bool, Error> {
        self.spend(shape)?;
        let Data::Face(surface, own) = self.shapes[shape].data else {
            return Err(self.error(shape, "this should be a face"));
        };
        if surface == 0 {
            return Ok(false);
        }
        let on = self.inside(shape, place, own)?;
        let Some(base) = self.surfaces.get(surface - 1).cloned() else {
            return Err(self.error(shape, format!("the surface {surface} does not exist")));
        };
        let base = match base.moved(self.places.matrix(on)) {
            Some(base) => base,
            None => return Err(self.error(shape, "a surface that cannot be moved")),
        };
        let (mut loops, mut near, mut places) = (Vec::new(), Vec::new(), Vec::new());
        for wire in self.children(shape, Kind::Wire)? {
            let around = self.inside(shape, place, wire.place)?;
            let (mut uses, mut point) = (Vec::new(), None);
            for child in self.children(wire.shape, Kind::Edge)? {
                self.spend(wire.shape)?;
                let forward = (wire.way == Way::Reversed) == (child.way == Way::Reversed);
                let there = self.inside(wire.shape, around, child.place)?;
                let Some(edge) = self.edge(growing, child.shape, there, Some(&base))? else {
                    point = self.corners(growing, child.shape, there)?[0].or(point);
                    continue;
                };
                let at = self.track(child.shape, there, surface, on, forward)?;
                uses.push(Use { side: Side { edge, forward }, at });
                places.extend(at.into_iter().flatten());
                let curve = &growing.body.edges[edge as usize].curve;
                near.extend([0.0, 0.5, 1.0].map(|s| curve.curve.point(curve.start + (curve.end - curve.start) * s)));
            }
            if uses.is_empty() {
                loops.extend(point.map(Loop::Corner));
                near.extend(point.map(|corner| growing.body.corners[corner as usize]));
                continue;
            }
            let chains = gather::chains(&growing.body, &uses).map_err(|edge| {
                let p = growing.body.edges[edge as usize].curve.start_point();
                let what = format!("its border is not closed near {:.4}, {:.4}, {:.4}", p.x, p.y, p.z);
                self.error(shape, what)
            })?;
            loops.extend(chains.into_iter().map(Loop::Edges));
        }
        let (surface, against) = base.known(&near, &places).map_err(|what| self.error(shape, what))?;
        if loops.is_empty() && !is_whole(&surface) {
            return Err(self.error(shape, "a face without a border on a surface with an end, or without one"));
        }
        if reversed {
            loops.iter_mut().for_each(gather::turn);
        }
        let face = Face { name: String::new(), color: None, surface, flipped: against != reversed, loops };
        growing.body.faces.push(face);
        Ok(true)
    }

    /// Where a walk along an edge begins and ends in the u and v of a surface, when the file says it.
    fn track(
        &mut self,
        edge: usize,
        there: u32,
        surface: usize,
        on: u32,
        forward: bool,
    ) -> Result<Option<[[f64; 2]; 2]>, Error> {
        let Data::Edge(line) = &self.shapes[edge].data else { return Ok(None) };
        let tracks: Vec<(usize, usize, [f64; 2])> = line
            .on
            .iter()
            .filter(|track| track.surface == surface)
            .map(|track| (track.curves[usize::from(!forward)], track.place, track.ends))
            .collect();
        for (curve, place, ends) in tracks {
            if self.inside(edge, there, place)? != on {
                continue;
            }
            let wave = self.piece(edge, true, curve, ends)?;
            let ends = if forward { ends } else { [ends[1], ends[0]] };
            return Ok(Some(ends.map(|t| {
                let p = wave.at(t).0;
                [p.x, p.y]
            })));
        }
        Ok(None)
    }

    /// One of the curves of the file, long enough for a piece of it.
    fn piece(&self, edge: usize, flat: bool, curve: usize, ends: [f64; 2]) -> Result<super::shared::wave::Wave, Error> {
        let table = if flat { &self.flat } else { &self.curves };
        let Some(path) = curve.checked_sub(1).and_then(|curve| table.get(curve)) else {
            return Err(self.error(edge, format!("the curve {curve} does not exist")));
        };
        path.over(ends[0], ends[1]).map_err(|what| self.error(edge, what))
    }

    /// The corners in which an edge begins and ends.
    fn corners(&mut self, growing: &mut Growing, edge: usize, place: u32) -> Result<[Option<u32>; 2], Error> {
        let mut ends = [None; 2];
        for child in self.children(edge, Kind::Vertex)? {
            let there = self.inside(edge, place, child.place)?;
            let end = &mut ends[usize::from(child.way == Way::Reversed)];
            if end.is_some() {
                return Err(self.error(edge, "an edge with too many corners"));
            }
            let corner = match growing.corners.get(&(child.shape, there)) {
                Some(&corner) => corner,
                None => {
                    let Data::Vertex(p) = self.shapes[child.shape].data else {
                        return Err(self.error(edge, "this should be a corner"));
                    };
                    growing.body.corners.push(self.places.matrix(there).point(p));
                    let corner = growing.body.corners.len() as u32 - 1;
                    growing.corners.insert((child.shape, there), corner);
                    corner
                }
            };
            *end = Some(corner);
        }
        Ok(ends)
    }

    /// The number of an edge in a body. `None` for one that is only a point.
    fn edge(
        &mut self,
        growing: &mut Growing,
        shape: usize,
        place: u32,
        base: Option<&Base>,
    ) -> Result<Option<u32>, Error> {
        if let Some(&known) = growing.edges.get(&(shape, place)) {
            return Ok(known);
        }
        let Data::Edge(line) = &self.shapes[shape].data else {
            return Err(self.error(shape, "this should be an edge"));
        };
        let (is_point, curve) = (line.is_point, line.curve);
        let track = line.on.first().map(|track| (track.curves[0], track.ends));
        let curve = if is_point {
            None
        } else if let Some((curve, own, ends)) = curve {
            let wave = self.piece(shape, false, curve, ends)?;
            let there = self.inside(shape, place, own)?;
            let Some(moved) = wave.moved(self.places.matrix(there)) else {
                return Err(self.error(shape, "a curve that cannot be moved"));
            };
            Some(moved.piece(ends[0], ends[1]).map_err(|what| self.error(shape, what))?)
        } else if let (Some((curve, ends)), Some(base)) = (track, base) {
            // Only on its surface
            let wave = self.piece(shape, true, curve, ends)?;
            Some(base.curve(&wave, ends[0], ends[1]).map_err(|what| self.error(shape, what))?)
        } else {
            return Err(self.error(shape, "an edge without a curve"));
        };
        let number = match curve {
            None => None,
            Some(curve) => {
                self.check(shape, &curve)?;
                let [start, end] = self.corners(growing, shape, place)?;
                let is_ring = (curve.start_point() - curve.end_point()).length() < 1e-6;
                let mut other = |corner: Option<u32>, p: Vec3| match corner {
                    Some(corner) => Some(corner),
                    None if is_ring => {
                        growing.body.corners.push(p);
                        Some(growing.body.corners.len() as u32 - 1)
                    }
                    None => None,
                };
                let start = other(start.or(end.filter(|_| is_ring)), curve.start_point());
                let end = if is_ring { end.or(start) } else { end };
                let (Some(start), Some(end)) = (start, end) else {
                    return Err(self.error(shape, "an edge without a corner at its end"));
                };
                growing.body.edges.push(Edge { curve, start, end });
                Some(growing.body.edges.len() as u32 - 1)
            }
        };
        growing.edges.insert((shape, place), number);
        Ok(number)
    }

    fn check(&self, shape: usize, curve: &Segment) -> Result<(), Error> {
        curve.check().map_err(|what| self.error(shape, what))?;
        let ends = [curve.start_point(), curve.end_point()];
        if ends.iter().all(|p| p.length() < FAR) { Ok(()) } else { Err(self.error(shape, "an edge without an end")) }
    }

    /// Wires, edges and points that belong to no body.
    fn loose(&mut self, brep: &mut Brep) -> Result<(), Error> {
        let mut has = vec![false; self.shapes.len()];
        for (number, shape) in self.shapes.iter().enumerate() {
            has[number] = match shape.kind {
                Kind::Compound => shape.children.iter().any(|child| has[child.shape]),
                kind => kind <= Kind::Wire,
            };
        }
        let place = self.inside(self.root.shape, 0, self.root.place)?;
        let mut waiting = vec![(self.root.shape, self.root.way == Way::Reversed, place)];
        while let Some((shape, reversed, place)) = waiting.pop() {
            if !has[shape] {
                continue;
            }
            self.spend(shape)?;
            let mut growing = Growing::default();
            let mut uses = vec![(shape, reversed, place)];
            match (self.shapes[shape].kind, &self.shapes[shape].data) {
                (_, Data::Vertex(p)) => {
                    let at = self.places.matrix(place).point(*p);
                    brep.loose.spots.push(Spot { name: String::new(), color: None, at });
                    continue;
                }
                (Kind::Compound, _) => {
                    for i in (0..self.shapes[shape].children.len()).rev() {
                        let child = self.shapes[shape].children[i];
                        let there = self.inside(shape, place, child.place)?;
                        waiting.push((child.shape, reversed != (child.way == Way::Reversed), there));
                    }
                    continue;
                }
                (Kind::Wire, _) => {
                    uses.clear();
                    for child in self.children(shape, Kind::Edge)? {
                        let there = self.inside(shape, place, child.place)?;
                        uses.push((child.shape, reversed != (child.way == Way::Reversed), there));
                    }
                }
                _ => {}
            }
            let mut sides = Vec::new();
            for (shape, reversed, place) in uses {
                self.spend(shape)?;
                if let Data::Edge(Line { curve: None, .. }) = &self.shapes[shape].data {
                    self.leave_out("Edge without a curve in space");
                    continue;
                }
                sides
                    .extend(self.edge(&mut growing, shape, place, None)?.map(|edge| Side { edge, forward: !reversed }));
            }
            // In a row where they follow each other
            for sides in rows(&growing.body, sides) {
                let curve = |side: &Side| {
                    let curve = &growing.body.edges[side.edge as usize].curve;
                    if side.forward { curve.clone() } else { curve.reversed() }
                };
                brep.loose.wires.push(Wire { curves: sides.iter().map(curve).collect(), ..Wire::default() });
            }
        }
        Ok(())
    }
}

/// Sides cut into rows where one does not begin at the end of the one before.
fn rows(body: &Body, sides: Vec<Side>) -> Vec<Vec<Side>> {
    let follows = |a: &Side, b: &Side| gather::ends(body, *a)[1] == gather::ends(body, *b)[0];
    sides.chunk_by(follows).map(<[Side]>::to_vec).collect()
}

/// Whether a surface ends nowhere, so that a face needs no border.
fn is_whole(surface: &geom::Surface) -> bool {
    match surface {
        geom::Surface::Sphere { .. } | geom::Surface::Torus { .. } => true,
        geom::Surface::Spline(spline) => spline.is_closed_u() && spline.is_closed_v(),
        _ => false,
    }
}

/// Puts the shell around the others at the first place.
fn outside_first(body: &mut Body) {
    if body.shells.len() < 2 {
        return;
    }
    let size = |shell: &Shell| {
        let mut points = Vec::new();
        for &face in &shell.faces {
            for border in &body.faces[face as usize].loops {
                let Loop::Edges(sides) = border else { continue };
                let curves = sides.iter().map(|side| &body.edges[side.edge as usize].curve);
                points.extend(curves.flat_map(|curve| {
                    let (low, high) = curve.bounds();
                    [low, high]
                }));
            }
        }
        let far = |axis: fn(&Vec3) -> f64| {
            let all = || points.iter().map(axis);
            all().fold(f64::NEG_INFINITY, f64::max) - all().fold(f64::INFINITY, f64::min)
        };
        far(|p| p.x).hypot(far(|p| p.y)).hypot(far(|p| p.z))
    };
    let sizes: Vec<f64> = body.shells.iter().map(size).collect();
    if let Some(first) = (0..sizes.len()).max_by(|&a, &b| sizes[a].total_cmp(&sizes[b]).then(b.cmp(&a))) {
        body.shells[..=first].rotate_right(1);
    }
}
