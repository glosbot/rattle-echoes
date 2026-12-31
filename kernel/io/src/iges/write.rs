// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies and products as an IGES file.

use super::lines::{Entry, Role, file, real, text, three};
use super::{Form, Iges};
use crate::Error;
use crate::brep::shared::lay::{self, Laid, On, Path, Walk};
use crate::brep::shared::{Loose, change};
use crate::exact::{Body, Color, Face, Loop, Model, Side};
use crate::step::chart::is_across;
use crate::step::{has_circle, write::check_body};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// What counts as the least distance where the header does not say it, in millimetres.
const LEAST: f64 = 1e-6;
/// The directory counts its lines with seven digits.
const MOST: usize = 4_999_999;

#[derive(Default)]
struct Writer {
    entries: Vec<Entry>,
    form: Form,
    /// The numbers of colors under their bits and names.
    colors: BTreeMap<([u64; 3], String), i64>,
    /// How far the edges are from their faces, in the unit of the file.
    beside: f64,
}

/// Writes a file. The same input gives the same bytes; the time is that of the header.
///
/// Names and colors go with parts, bodies, faces and loose curves. How much a color lets through is lost, because the
/// format has no place for it. With `Form::Faces` the color of a body is that of its faces.
///
/// Parts that are only moved and turned keep their product. One that is mirrored or enlarged gets shapes of its own, because
/// other programs lose such parts or turn them inside out.
///
/// Refused: a body whose edges do not fit together, and a part that is stretched or skewed by its place.
pub fn write(iges: &Iges) -> Result<Vec<u8>, Error> {
    let Iges { header, unit, form, model, loose, .. } = iges;
    check(model)?;
    let model = &change::baked(model)?;
    let size = unit.millimetres();
    let axis = |v: Vec3| v / size;
    let shrink = Matrix { x: axis(Vec3::X), y: axis(Vec3::Y), z: axis(Vec3::Z), origin: Vec3::ZERO };
    let mut writer = Writer { form: *form, ..Writer::default() };
    // A single root is the file itself; every other product is a definition that stands somewhere
    let alone = if let [root] = model.roots[..] { Some(root) } else { None };
    let mut numbers: BTreeMap<usize, i64> = BTreeMap::new();
    let mut depths: BTreeMap<usize, usize> = BTreeMap::new();
    for (number, product) in model.products.iter().enumerate() {
        let mut members = Vec::new();
        let role = if alone == Some(number) { Role::Alone } else { Role::Part };
        for body in &product.bodies {
            let name = format!("{}/{}", product.name, body.name);
            let small = change::moved(body, &shrink).ok_or_else(|| Error::new(&name, "it cannot be made smaller"))?;
            members.push(writer.body(&small, role).map_err(|what| Error::new(&name, what))?);
        }
        for part in &product.parts {
            let place = Matrix { origin: part.place.origin / size, ..part.place };
            members.push(writer.instance(numbers[&part.product], &place, role));
            writer.call(members[members.len() - 1], &part.name);
        }
        if alone != Some(number) {
            // How many parts are inside of each other from here on
            let depth = product.parts.iter().map(|part| depths[&part.product] + 1).max().unwrap_or(0);
            depths.insert(number, depth);
            let mut words = vec![depth.to_string(), text(&product.name), members.len().to_string()];
            words.extend(members.iter().map(i64::to_string));
            let entry = writer.add(308, 0, words, Role::Definition);
            numbers.insert(number, entry);
        }
    }
    if alone.is_none() {
        for root in &model.roots {
            writer.instance(numbers[root], &Matrix::IDENTITY, Role::Alone);
        }
    }
    writer.loose(loose, &shrink)?;
    if writer.entries.is_empty() {
        return Err(Error::new("the model", "there is nothing to write"));
    }
    if writer.entries.len() > MOST {
        return Err(Error::new("the model", "it has more pieces than a file can count"));
    }
    let product = match alone {
        Some(root) if header.product.is_empty() => &model.products[root].name,
        _ => &header.product,
    };
    let accuracy = if header.accuracy > 0.0 { header.accuracy } else { LEAST.max(writer.beside * size) };
    let far = reach(model, loose);
    Ok(file(header, *unit, product, far / size, accuracy / size, &writer.entries))
}

fn check(model: &Model) -> Result<(), Error> {
    let count = model.products.len();
    if model.roots.iter().any(|&root| root >= count) {
        return Err(Error::new("the model", "a root is not in the list of products"));
    }
    for product in &model.products {
        if let Some(part) = product.parts.iter().find(|part| part.product >= count) {
            return Err(Error::new(&part.name, "this part is not in the list of products"));
        }
        for body in &product.bodies {
            check_body(body).map_err(|what| Error::new(format!("{}/{}", product.name, body.name), what))?;
        }
    }
    if has_circle(model) { Err(Error::new("the parts", "a product is inside itself")) } else { Ok(()) }
}

/// The largest coordinate, in millimetres.
fn reach(model: &Model, loose: &Loose) -> f64 {
    let far = |p: Vec3| p.x.abs().max(p.y.abs()).max(p.z.abs());
    let of = |curve: &Segment| {
        let (low, high) = curve.bounds();
        far(low).max(far(high))
    };
    let bodies = model.products.iter().flat_map(|product| &product.bodies);
    let edges = bodies.flat_map(|body| &body.edges).map(|edge| of(&edge.curve));
    let wires = loose.wires.iter().flat_map(|wire| &wire.curves).map(of);
    edges.chain(wires).chain(loose.spots.iter().map(|spot| far(spot.at))).fold(0.0, f64::max)
}

fn words(numbers: impl IntoIterator<Item = i64>) -> Vec<String> {
    numbers.into_iter().map(|number| number.to_string()).collect()
}

fn reals(numbers: impl IntoIterator<Item = f64>) -> Vec<String> {
    numbers.into_iter().map(real).collect()
}

/// A piece of a curve that runs along its parameter, from the start to the end of the given one.
fn along(curve: &Segment) -> Segment {
    if curve.start <= curve.end {
        return curve.clone();
    }
    let turned = |frame: &Frame| Frame { y: -frame.y, z: -frame.z, ..*frame };
    let curve_back = match &curve.curve {
        Curve::Line { origin, direction } => Curve::Line { origin: *origin, direction: -*direction },
        Curve::Circle { frame, radius } => Curve::Circle { frame: turned(frame), radius: *radius },
        Curve::Ellipse { frame, major, minor } => Curve::Ellipse { frame: turned(frame), major: *major, minor: *minor },
        Curve::Spline(spline) => {
            let (first, last) = spline.domain();
            let at = |t: f64| (first + last - t).clamp(first, last);
            return Segment {
                curve: Curve::Spline(spline.reversed().into()),
                start: at(curve.start),
                end: at(curve.end),
            };
        }
    };
    Segment { curve: curve_back, start: -curve.start, end: -curve.end }
}

/// How the u and v of our surface become those of the one in the file.
#[derive(Clone, Copy)]
struct Shift {
    swap: bool,
    u: [f64; 2],
    v: [f64; 2],
}

impl Shift {
    fn put(&self, p: Vec3) -> Vec3 {
        let (u, v) = (p.x * self.u[0] + self.u[1], p.y * self.v[0] + self.v[1]);
        if self.swap { Vec3::new(v, u, 0.0) } else { Vec3::new(u, v, 0.0) }
    }
}

impl Writer {
    fn add(&mut self, kind: i64, form: i64, words: Vec<String>, role: Role) -> i64 {
        self.entries.push(Entry { kind, form, words, role, ..Entry::default() });
        2 * self.entries.len() as i64 - 1
    }

    fn entry(&mut self, number: i64) -> &mut Entry {
        &mut self.entries[(number as usize - 1) / 2]
    }

    /// Gives an entry its name.
    fn call(&mut self, number: i64, name: &str) {
        if !name.is_empty() {
            let property = self.add(406, 15, vec!["1".into(), text(name)], Role::Part);
            self.entry(number).name = property;
        }
    }

    fn paint(&mut self, number: i64, color: Option<&Color>) {
        let Some(Color { name, rgb, .. }) = color else { return };
        let key = (rgb.map(f64::to_bits), name.clone());
        let color = match self.colors.get(&key) {
            Some(&color) => color,
            None => {
                let mut words = reals(rgb.map(|part| part * 100.0));
                words.push(text(name));
                let color = self.add(314, 0, words, Role::Definition);
                self.colors.insert(key, color);
                color
            }
        };
        self.entry(number).color = -color;
    }

    /// A place (124), or 0 for one that changes nothing.
    fn matrix(&mut self, matrix: &Matrix) -> i64 {
        if *matrix == Matrix::IDENTITY {
            return 0;
        }
        let Matrix { x, y, z, origin } = *matrix;
        let row = |axis: fn(&Vec3) -> f64| [x, y, z, origin].map(|v| axis(&v));
        let numbers = [row(|v| v.x), row(|v| v.y), row(|v| v.z)].into_iter().flatten();
        let form = i64::from(matrix.determinant() < 0.0);
        self.add(124, form, reals(numbers), Role::Part)
    }

    /// A definition at a place.
    fn instance(&mut self, definition: i64, place: &Matrix, role: Role) -> i64 {
        // Only moved: that has a place in the entry itself
        let is_turned = Matrix { origin: Vec3::ZERO, ..*place } != Matrix::IDENTITY;
        let (own, matrix) = if is_turned { (Vec3::ZERO, self.matrix(place)) } else { (place.origin, 0) };
        let mut words = vec![definition.to_string()];
        words.extend(three(own));
        words.push(real(1.0));
        let number = self.add(408, 0, words, role);
        self.entry(number).matrix = matrix;
        number
    }

    /// A piece of a curve in space.
    fn curve(&mut self, curve: &Segment, role: Role) -> i64 {
        let Segment { curve, start, end } = along(curve);
        // An arc lies in a plane of its own, with x where its angle begins
        let flat = |frame: &Frame| Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
        match &curve {
            Curve::Line { .. } => {
                let ends = [curve.point(start), curve.point(end)];
                self.add(110, 0, ends.into_iter().flat_map(three).collect(), role)
            }
            Curve::Circle { frame, radius } => {
                let matrix = self.matrix(&flat(frame));
                let at = |t: f64| [radius * t.cos(), radius * t.sin()];
                let from = at(start);
                let to = if end - start >= TAU - 1e-12 { from } else { at(end) };
                let numbers = [[0.0, 0.0], from, to].into_iter().flatten();
                let number = self.add(100, 0, reals([0.0].into_iter().chain(numbers)), role);
                self.entry(number).matrix = matrix;
                number
            }
            // A whole one that begins beside its axis is taken by some readers as if it began on it
            Curve::Ellipse { .. } if end - start >= TAU - 1e-12 && start.rem_euclid(TAU) > 1e-9 => {
                let spline = Segment { curve, start, end }.to_spline();
                let ends = spline.domain();
                self.spline(&spline, [ends.0, ends.1], role)
            }
            Curve::Ellipse { frame, major, minor } => {
                let matrix = self.matrix(&flat(frame));
                let at = |t: f64| [major * t.cos(), minor * t.sin()];
                let from = at(start);
                let to = if end - start >= TAU - 1e-12 { from } else { at(end) };
                let (a, b) = (major * major, minor * minor);
                let numbers = [b, 0.0, a, 0.0, 0.0, -a * b, 0.0].into_iter().chain(from).chain(to);
                let number = self.add(104, 1, reals(numbers), role);
                self.entry(number).matrix = matrix;
                number
            }
            Curve::Spline(spline) => self.spline(spline, [start, end], role),
        }
    }

    fn spline(&mut self, spline: &Spline, ends: [f64; 2], role: Role) -> i64 {
        let (first, last) = spline.domain();
        let is_ring = ends == [first, last] && (spline.point(first) - spline.point(last)).length() < 1e-9;
        let is_flat = role == Role::Flat;
        let mut list = words([
            spline.points.len() as i64 - 1,
            spline.degree as i64,
            i64::from(is_flat),
            i64::from(is_ring),
            i64::from(spline.weights.is_empty()),
            0,
        ]);
        list.extend(reals(spline.knots.iter().copied()));
        list.extend(reals((0..spline.points.len()).map(|i| spline.weights.get(i).copied().unwrap_or(1.0))));
        list.extend(spline.points.iter().flat_map(|p| three(*p)));
        list.extend(reals(ends));
        list.extend(three(if is_flat { Vec3::Z } else { Vec3::ZERO }));
        self.add(126, 0, list, role)
    }

    fn spline_surface(&mut self, surface: &SplineSurface) -> i64 {
        let (rows, row) = (surface.count_u(), surface.count_v());
        let (u, v) = (surface.domain_u(), surface.domain_v());
        let mut list = words([
            rows as i64 - 1,
            row as i64 - 1,
            surface.degree_u as i64,
            surface.degree_v as i64,
            i64::from(surface.is_closed_u()),
            i64::from(surface.is_closed_v()),
            i64::from(surface.weights.is_empty()),
            0,
            0,
        ]);
        list.extend(reals(surface.knots_u.iter().chain(&surface.knots_v).copied()));
        // u runs first in a file
        let order = || (0..row).flat_map(|j| (0..rows).map(move |i| i * row + j));
        list.extend(reals(order().map(|i| surface.weights.get(i).copied().unwrap_or(1.0))));
        list.extend(order().flat_map(|i| three(surface.points[i])));
        list.extend(reals([u.0, u.1, v.0, v.1]));
        self.add(128, 0, list, Role::Part)
    }

    fn point(&mut self, p: Vec3) -> i64 {
        let mut words = three(p).to_vec();
        words.push("0".into());
        self.add(116, 0, words, Role::Part)
    }

    fn direction(&mut self, v: Vec3) -> i64 {
        self.add(123, 0, three(v).to_vec(), Role::Part)
    }

    fn body(&mut self, body: &Body, role: Role) -> Result<i64, String> {
        let laid = lay::lay(body)?;
        for (face, walks) in laid.body.faces.iter().zip(&laid.faces) {
            for walk in walks.iter().flatten().filter(|walk| matches!(walk.on, On::Edge(_))) {
                self.beside = self.beside.max(1.1 * lay::beside(&laid.body, &face.surface, walk));
            }
        }
        self.beside = self.beside.max(1.1 * laid.body.gap);
        let number = match self.form {
            Form::Solids => self.solid(&laid, role)?,
            Form::Faces => self.group(&laid, body, role)?,
        };
        self.call(number, &body.name);
        if self.form == Form::Solids {
            self.paint(number, body.color.as_ref());
        }
        Ok(number)
    }

    /// Shells of faces that share their edges.
    fn solid(&mut self, laid: &Laid, role: Role) -> Result<i64, String> {
        let body = &laid.body;
        let mut list = vec![body.corners.len().to_string()];
        list.extend(body.corners.iter().flat_map(|p| three(*p)));
        let corners = self.add(502, 1, list, Role::Part);
        let mut list = vec![body.edges.len().to_string()];
        for edge in &body.edges {
            let curve = self.curve(&edge.curve, Role::Part);
            list.extend(words([curve, corners, i64::from(edge.start) + 1, corners, i64::from(edge.end) + 1]));
        }
        let edges = self.add(504, 1, list, Role::Part);
        let mut faces = Vec::new();
        for (face, borders) in body.faces.iter().zip(&laid.faces) {
            // Which side is outside: a file goes by u × v, and lets the borders run so that the face is on their left there
            let is_turned = face.flipped != is_across(face, &body.edges);
            let surface = self.whole_surface(&face.surface);
            let shift = in_degrees(&face.surface);
            let mut loops = Vec::new();
            for border in borders {
                let mut uses: Vec<Vec<i64>> = Vec::new();
                for walk in border {
                    let (mut list, curve, forward) = match walk.on {
                        On::Edge(Side { edge, forward }) => {
                            (vec![0, edges, i64::from(edge) + 1], body.edges[edge as usize].curve.clone(), forward)
                        }
                        On::Corner(corner) => {
                            let line = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X };
                            (
                                vec![1, corners, i64::from(corner) + 1],
                                Segment { curve: line, start: 0.0, end: 1.0 },
                                true,
                            )
                        }
                    };
                    let forward = forward != is_turned;
                    list.push(i64::from(forward));
                    // Without this curve some readers lose the way where an edge runs around a surface
                    if let Some(shift) = &shift {
                        let curve = if forward { curve } else { curve.reversed() };
                        let flat = self.flat(walk, &curve, shift);
                        list.extend([1, 0, flat]);
                    } else {
                        list.push(0);
                    }
                    uses.push(list);
                }
                if is_turned {
                    uses.reverse();
                }
                let mut list = vec![uses.len().to_string()];
                list.extend(words(uses.into_iter().flatten()));
                loops.push(self.add(508, 1, list, Role::Part));
            }
            let mut list = words([surface, loops.len() as i64, 1]);
            list.extend(words(loops));
            let number = self.add(510, 1, list, Role::Part);
            self.call(number, &face.name);
            self.paint(number, face.color.as_ref());
            faces.push((number, !is_turned));
        }
        let mut shells = Vec::new();
        for shell in &body.shells {
            let mut list = vec![shell.faces.len().to_string()];
            list.extend(shell.faces.iter().flat_map(|&face| {
                let (number, agrees) = faces[face as usize];
                words([number, i64::from(agrees)])
            }));
            let role = if body.solid { Role::Part } else { role };
            shells.push(self.add(514, if shell.closed { 1 } else { 2 }, list, role));
        }
        match shells[..] {
            [shell] if !body.solid => Ok(shell),
            [first, ref hollows @ ..] if body.solid => {
                let mut list = words([first, 1, hollows.len() as i64]);
                list.extend(hollows.iter().flat_map(|&hollow| words([hollow, 1])));
                Ok(self.add(186, 0, list, role))
            }
            _ => Err("a surface body with several shells cannot be one entry".into()),
        }
    }

    /// A surface with a name of its own (190 to 198), or a spline.
    fn whole_surface(&mut self, surface: &Surface) -> i64 {
        let (kind, frame, sizes) = match surface {
            Surface::Plane { frame } => (190, frame, vec![]),
            Surface::Cylinder { frame, radius } => (192, frame, vec![*radius]),
            Surface::Cone { frame, radius, half_angle } => (194, frame, vec![*radius, half_angle * 180.0 / PI]),
            Surface::Sphere { frame, radius } => (196, frame, vec![*radius]),
            Surface::Torus { frame, major, minor } => (198, frame, vec![*major, *minor]),
            Surface::Spline(spline) => return self.spline_surface(spline),
        };
        let origin = self.point(frame.origin);
        let (z, x) = (self.direction(frame.z), self.direction(frame.x));
        let mut list = vec![origin.to_string()];
        // A sphere has its size before its directions
        let (axis, sizes) = (z.to_string(), reals(sizes));
        if kind == 196 {
            list.extend(sizes);
            list.push(axis);
        } else {
            list.push(axis);
            list.extend(sizes);
        }
        list.push(x.to_string());
        self.add(kind, 1, list, Role::Part)
    }

    /// Trimmed surfaces in a group.
    fn group(&mut self, laid: &Laid, whole: &Body, role: Role) -> Result<i64, String> {
        let body = &laid.body;
        let mut members = Vec::new();
        for (i, (face, borders)) in body.faces.iter().zip(&laid.faces).enumerate() {
            let is_whole = is_whole(face, &whole.faces[i]);
            let number = self.trimmed(body, face, borders, is_whole)?;
            self.call(number, &face.name);
            self.paint(number, face.color.as_ref().or(whole.color.as_ref()));
            members.push(number);
        }
        let mut list = vec![members.len().to_string()];
        list.extend(words(members));
        Ok(self.add(402, 7, list, role))
    }

    /// A face whose surface looks outwards and has its borders on it (144). One that is a whole surface has none.
    fn trimmed(&mut self, body: &Body, face: &Face, borders: &[Vec<Walk>], is_whole: bool) -> Result<i64, String> {
        let is_turned = face.flipped != is_across(face, &body.edges);
        let (surface, shift) = self.half_surface(body, &face.surface, borders, is_turned)?;
        if is_whole {
            return Ok(self.add(144, 0, words([surface, 0, 0, 0]), Role::Part));
        }
        let mut rings = Vec::new();
        for border in borders {
            let (mut flat, mut space) = (Vec::new(), Vec::new());
            for walk in border {
                let On::Edge(Side { edge, forward }) = walk.on else { continue };
                let curve = &body.edges[edge as usize].curve;
                let curve = if forward { curve.clone() } else { curve.reversed() };
                space.push(self.curve(&curve, Role::Part));
                if let Some(shift) = &shift {
                    flat.push(self.flat(walk, &curve, shift));
                }
            }
            let mut joined = |list: Vec<i64>, role: Role| match list[..] {
                [] => 0,
                [one] => one,
                _ => {
                    let mut text = vec![list.len().to_string()];
                    text.extend(words(list));
                    self.add(102, 0, text, role)
                }
            };
            let (flat, space) = (joined(flat, Role::Flat), joined(space, Role::Part));
            if space == 0 {
                return Err("a face without an edge has no place among trimmed surfaces".into());
            }
            // Both count the same where both are there
            let better = if flat == 0 { 2 } else { 3 };
            rings.push(self.add(142, 0, words([0, surface, flat, space, better]), Role::Part));
        }
        // The outline first: the ring around the largest area
        let size = |border: &Vec<Walk>| {
            let ends: Vec<[f64; 2]> = border.iter().flat_map(|walk| places(walk, body)).collect();
            let twice = |i: usize| {
                let (a, b) = (ends[i], ends[(i + 1) % ends.len()]);
                (a[0] - ends[0][0]) * (b[1] - ends[0][1]) - (b[0] - ends[0][0]) * (a[1] - ends[0][1])
            };
            (0..ends.len()).map(twice).sum::<f64>().abs()
        };
        if let Some(first) =
            (0..borders.len()).max_by(|&a, &b| size(&borders[a]).total_cmp(&size(&borders[b])).then(b.cmp(&a)))
        {
            rings[..=first].rotate_right(1);
        }
        let mut list = words([surface, 1, rings.len() as i64 - 1]);
        list.extend(words(rings));
        Ok(self.add(144, 0, list, Role::Part))
    }

    /// The curve of a walk in the u and v of the file.
    fn flat(&mut self, walk: &Walk, curve: &Segment, shift: &Shift) -> i64 {
        let spline = match &walk.path {
            Path::Straight(ends) => {
                let [a, b] = ends.map(|p| shift.put(Vec3::new(p[0], p[1], 0.0)));
                let ends = if curve.start <= curve.end { [a, b] } else { [b, a] };
                return self.add(110, 0, ends.into_iter().flat_map(three).collect(), Role::Flat);
            }
            Path::Bent(spline) => (**spline).clone(),
            Path::Flat(own) => Segment { curve: own.clone(), ..curve.clone() }.to_spline(),
        };
        // Weights stay as they are when all points move in the same way
        let spline = Spline { points: spline.points.iter().map(|p| shift.put(*p)).collect(), ..spline };
        let (first, last) = spline.domain();
        let clamp = |t: f64| t.clamp(first, last);
        let piece = Segment { start: clamp(curve.start), end: clamp(curve.end), curve: Curve::Spline(spline.into()) };
        let Segment { curve, start, end } = along(&piece);
        match &curve {
            Curve::Spline(spline) => self.spline(spline, [start, end], Role::Flat),
            _ => 0,
        }
    }

    /// The piece of a surface under a face, with its normal to the outside: a plane (108), a line or an arc that is
    /// turned (120), or a spline. A plane has no u and v.
    fn half_surface(
        &mut self,
        body: &Body,
        surface: &Surface,
        borders: &[Vec<Walk>],
        is_turned: bool,
    ) -> Result<(i64, Option<Shift>), String> {
        let mut reach = [(f64::INFINITY, f64::NEG_INFINITY); 2];
        for walk in borders.iter().flatten() {
            for (reach, own) in reach.iter_mut().zip(walk.reach(body)) {
                *reach = (reach.0.min(own.0), reach.1.max(own.1));
            }
        }
        let [(low_u, high_u), (low_v, high_v)] = reach;
        if !(low_u <= high_u && low_v <= high_v) {
            return Err("a face without a border has no place among trimmed surfaces".into());
        }
        let frame = match surface {
            Surface::Plane { frame } => {
                let normal = if is_turned { -frame.z } else { frame.z };
                let mut list = three(normal).to_vec();
                list.push(real(normal.dot(frame.origin)));
                list.push("0".into());
                list.extend(reals([frame.origin.x, frame.origin.y, frame.origin.z, 0.0]));
                return Ok((self.add(108, 0, list, Role::Part), None));
            }
            Surface::Spline(spline) if is_turned => {
                let (first, last) = spline.domain_u();
                let shift = Shift { swap: false, u: [-1.0, first + last], v: [1.0, 0.0] };
                return Ok((self.spline_surface(&spline.reversed_u()), Some(shift)));
            }
            Surface::Spline(spline) => {
                let shift = Shift { swap: false, u: [1.0, 0.0], v: [1.0, 0.0] };
                return Ok((self.spline_surface(spline), Some(shift)));
            }
            Surface::Cylinder { frame, .. }
            | Surface::Cone { frame, .. }
            | Surface::Sphere { frame, .. }
            | Surface::Torus { frame, .. } => frame,
        };
        // The curve that is turned comes first in a file, so that its normal looks inwards; around the other direction of
        // the axis it looks outwards
        let sign = if is_turned { 1.0 } else { -1.0 };
        let (low, high) = if is_turned { (low_u, high_u) } else { (-high_u, -low_u) };
        let begin = low.rem_euclid(TAU);
        let turn = (high - low).min(TAU);
        let u = [sign, begin - low];
        let (curve, v) = match surface {
            Surface::Cylinder { .. } | Surface::Cone { .. } => {
                let [a, b] = [low_v, high_v].map(|v| surface.point(0.0, v));
                let direction = (b - a).unit().ok_or("a face without a height")?;
                let line = Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() };
                let size = high_v - low_v;
                (line, [1.0 / size, -low_v / size])
            }
            _ => {
                let (middle, radius) = match surface {
                    Surface::Torus { major, minor, .. } => (frame.origin + frame.x * *major, *minor),
                    Surface::Sphere { radius, .. } => (frame.origin, *radius),
                    _ => return Err("a surface that is not known here".into()),
                };
                let ring = Frame { origin: middle, x: frame.x, y: frame.z, z: -frame.y };
                let circle = Curve::Circle { frame: ring, radius };
                // The parameter of an arc is its angle, and it begins within the first turn
                let begin = low_v.rem_euclid(TAU);
                let high = if high_v - low_v > TAU - 1e-9 { low_v + TAU } else { high_v };
                (Segment { curve: circle, start: low_v, end: high }, [1.0, begin - low_v])
            }
        };
        let axis =
            Segment { curve: Curve::Line { origin: frame.origin, direction: frame.z * sign }, start: 0.0, end: 1.0 };
        let (axis, curve) = (self.curve(&axis, Role::Part), self.curve(&curve, Role::Part));
        let mut list = words([axis, curve]);
        list.extend(reals([begin, begin + turn]));
        Ok((self.add(120, 0, list, Role::Part), Some(Shift { swap: true, u, v })))
    }

    fn loose(&mut self, loose: &Loose, shrink: &Matrix) -> Result<(), Error> {
        for wire in &loose.wires {
            let name = || format!("the wire \"{}\"", wire.name);
            let mut list = Vec::new();
            let role = if wire.curves.len() == 1 { Role::Alone } else { Role::Part };
            for curve in &wire.curves {
                curve.check().map_err(|what| Error::new(name(), what))?;
                let small = curve.moved(shrink).ok_or_else(|| Error::new(name(), "it cannot be made smaller"))?;
                list.push(self.curve(&small, role));
            }
            let number = match list[..] {
                [] => continue,
                [one] => one,
                _ => {
                    let mut text = vec![list.len().to_string()];
                    text.extend(words(list));
                    self.add(102, 0, text, Role::Alone)
                }
            };
            self.call(number, &wire.name);
            self.paint(number, wire.color.as_ref());
        }
        for spot in &loose.spots {
            let number = self.point(shrink.point(spot.at));
            self.entry(number).role = Role::Alone;
            self.call(number, &spot.name);
            self.paint(number, spot.color.as_ref());
        }
        Ok(())
    }
}

/// Whether a face is a whole ball, ring or closed spline surface: without a border, or on a surface that is closed both ways
/// with a border that is only its seams.
fn is_whole(face: &Face, given: &Face) -> bool {
    let is_closed = match &face.surface {
        Surface::Torus { .. } => true,
        Surface::Spline(spline) => spline.is_closed_u() && spline.is_closed_v(),
        _ => false,
    };
    let mut walks: BTreeMap<u32, i32> = BTreeMap::new();
    for border in &face.loops {
        let Loop::Edges(sides) = border else { return false };
        sides.iter().for_each(|side| *walks.entry(side.edge).or_default() += 1);
    }
    given.loops.is_empty() || is_closed && walks.values().all(|count| *count == 2)
}

/// The u and v of the surfaces with names of their own have degrees for angles. `None` where the face needs none: on a
/// plane; or where programs differ in what they mean: on a cone.
fn in_degrees(surface: &Surface) -> Option<Shift> {
    let (turn, straight) = ([180.0 / PI, 0.0], [1.0, 0.0]);
    let (u, v) = match surface {
        Surface::Plane { .. } | Surface::Cone { .. } => return None,
        Surface::Cylinder { .. } => (turn, straight),
        Surface::Sphere { .. } | Surface::Torus { .. } => (turn, turn),
        Surface::Spline(_) => (straight, straight),
    };
    Some(Shift { swap: false, u, v })
}

/// Places along a walk in u and v.
fn places(walk: &Walk, body: &Body) -> Vec<[f64; 2]> {
    let [a, b] = walk.ends(body);
    let (On::Edge(side), Path::Bent(_) | Path::Flat(_)) = (walk.on, &walk.path) else { return vec![a, b] };
    let Segment { start, end, .. } = body.edges[side.edge as usize].curve;
    let at = |i: i32| {
        let share = f64::from(if side.forward { i } else { 16 - i }) / 16.0;
        let t = start + (end - start) * share;
        let p = match &walk.path {
            Path::Bent(spline) => spline.point(t),
            Path::Flat(curve) => curve.point(t),
            Path::Straight(_) => Vec3::ZERO,
        };
        [p.x, p.y]
    };
    (0..=16).map(at).collect()
}
