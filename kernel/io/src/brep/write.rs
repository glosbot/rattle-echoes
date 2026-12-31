// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies and products as the text of OpenCascade, version 1 of the format, which every edition of it reads.

use super::Brep;
use super::shared::lay::{self, On, Path, Walk};
use super::shared::{Loose, change};
use crate::Error;
use crate::exact::{Body, Edge, Model, Product, Side};
use crate::json::number_text;
use crate::step::chart::is_across;
use crate::step::{has_circle, write::check_body};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The least that corners and edges may be away from where they belong, as other programs write it, in millimetres.
const LEAST: f64 = 1e-7;

/// A shape that has been written, and the number of its place.
#[derive(Clone, Copy)]
struct Child {
    shape: usize,
    forward: bool,
    place: usize,
}

fn there(shape: usize) -> Child {
    Child { shape, forward: true, place: 0 }
}

/// Where an edge is on a face: the number of the surface, how it is stretched, and the walks along the edge.
type Lies<'a> = (usize, f64, [Option<&'a Walk>; 2]);

#[derive(Default)]
struct Writer {
    places: Vec<String>,
    /// The number of a place under the bits of its matrix.
    known_places: BTreeMap<Vec<u64>, usize>,
    flat: Vec<String>,
    curves: Vec<String>,
    surfaces: Vec<String>,
    /// Without what is known only at the end: the numbers of the children.
    shapes: Vec<(String, Vec<Child>)>,
    /// The shapes of the products.
    products: Vec<usize>,
}

/// The same model gives the same bytes. The format has no place for names and colors: they are lost.
///
/// Parts that are only moved and turned keep their product. One that is mirrored or enlarged gets shapes of its own,
/// because OpenCascade refuses such places.
pub fn write(brep: &Brep) -> Result<Vec<u8>, Error> {
    let Brep { model, loose, .. } = brep;
    check(model)?;
    let mut writer = Writer::default();
    let model = change::baked(model)?;
    for product in &model.products {
        let shape = writer.product(product)?;
        writer.products.push(shape);
    }
    let mut root: Vec<Child> = model.roots.iter().map(|&root| there(writer.products[root])).collect();
    if root.len() == 1 {
        // The product itself is the root, and has the loose curves in it. A single body needs no product around it
        let (_, own) = writer.shapes.pop().unwrap_or_default();
        root = own;
        let is_body = matches!(root[..], [Child { place: 0, .. }]) && model.products[model.roots[0]].parts.is_empty();
        if is_body && brep.loose == Loose::default() {
            return Ok(writer.finish());
        }
        root.extend(writer.loose(loose)?);
        writer.compound(root);
        return Ok(writer.finish());
    }
    root.extend(writer.loose(loose)?);
    match root[..] {
        [] => return Err(Error::new("the model", "there is nothing to write")),
        [_] => {}
        _ => _ = writer.compound(root),
    }
    Ok(writer.finish())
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

/// Numbers with a space behind each.
fn row(numbers: impl IntoIterator<Item = f64>) -> String {
    numbers.into_iter().fold(String::new(), |mut text, number| {
        text.push_str(&number_text(number));
        text.push(' ');
        text
    })
}

fn three(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The place, the axis and the two directions beside it.
fn axes(frame: &Frame) -> String {
    row([frame.origin, frame.z, frame.x, frame.y].into_iter().flat_map(three))
}

fn flag(yes: bool) -> u8 {
    u8::from(yes)
}

/// Every knot once, with its count.
fn knots(knots: &[f64]) -> (usize, String) {
    let mut text = String::new();
    let mut count = 0;
    for same in knots.chunk_by(|a, b| a == b) {
        let _ = write!(text, "{} {} ", number_text(same[0]), same.len());
        count += 1;
    }
    (count, text)
}

fn curve(curve: &Curve) -> String {
    match curve {
        Curve::Line { origin, direction } => format!("1 {}", row([*origin, *direction].into_iter().flat_map(three))),
        Curve::Circle { frame, radius } => format!("2 {}{}", axes(frame), number_text(*radius)),
        Curve::Ellipse { frame, major, minor } => {
            format!("3 {}{} {}", axes(frame), number_text(*major), number_text(*minor))
        }
        Curve::Spline(spline) => splined(spline, false),
    }
}

fn splined(spline: &Spline, is_flat: bool) -> String {
    let (count, knots) = knots(&spline.knots);
    let mut text =
        format!("7 {} 0 {} {} {count} ", flag(!spline.weights.is_empty()), spline.degree, spline.points.len());
    for (i, p) in spline.points.iter().enumerate() {
        text += &row(three(*p).into_iter().take(if is_flat { 2 } else { 3 }).chain(spline.weights.get(i).copied()));
    }
    text + &knots
}

fn surface(surface: &Surface) -> String {
    let n = number_text;
    match surface {
        Surface::Plane { frame } => format!("1 {}", axes(frame)),
        Surface::Cylinder { frame, radius } => format!("2 {}{}", axes(frame), n(*radius)),
        Surface::Cone { frame, radius, half_angle } => format!("3 {}{} {}", axes(frame), n(*radius), n(*half_angle)),
        Surface::Sphere { frame, radius } => format!("4 {}{}", axes(frame), n(*radius)),
        Surface::Torus { frame, major, minor } => format!("5 {}{} {}", axes(frame), n(*major), n(*minor)),
        Surface::Spline(spline) => {
            let SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights } = &**spline;
            let ((count_u, knots_u), (count_v, knots_v)) = (knots(knots_u), knots(knots_v));
            let rational = flag(!weights.is_empty());
            let mut text = format!(
                "9 {rational} {rational} 0 0 {degree_u} {degree_v} {} {} {count_u} {count_v} ",
                spline.count_u(),
                spline.count_v()
            );
            for (i, p) in points.iter().enumerate() {
                text += &row(three(*p).into_iter().chain(weights.get(i).copied()));
            }
            text + "\n" + &knots_u + "\n" + &knots_v
        }
    }
}

/// A curve in u and v with the piece of it that belongs to the edge. `slant` is how much longer v is in the file.
fn track(path: &Path, edge: [f64; 2], slant: f64) -> (String, [f64; 2]) {
    let put = |p: [f64; 2]| Vec3::new(p[0], p[1] * slant, 0.0);
    match path {
        Path::Straight(ends) => {
            let [a, b] = ends.map(put);
            let ([start, end], long) = (edge, (b - a).length());
            // The parameter of a line is its length
            if let Some(way) = (b - a).unit()
                && (long - (end - start)).abs() <= 1e-10
            {
                let origin = a - way * start;
                return (format!("1 {}", row([origin.x, origin.y, way.x, way.y])), edge);
            }
            let line =
                Spline { degree: 1, knots: vec![start, start, end, end], points: vec![a, b], weights: Vec::new() };
            (splined(&line, true), edge)
        }
        Path::Flat(Curve::Spline(spline)) => (splined(spline, true), edge),
        Path::Flat(curve) => {
            let two = |v: Vec3| [v.x, v.y];
            let text = match curve {
                Curve::Circle { frame, radius } => {
                    format!(
                        "2 {}{}",
                        row([frame.origin, frame.x, frame.y].into_iter().flat_map(two)),
                        number_text(*radius)
                    )
                }
                Curve::Ellipse { frame, major, minor } => {
                    let axes = row([frame.origin, frame.x, frame.y].into_iter().flat_map(two));
                    format!("3 {axes}{} {}", number_text(*major), number_text(*minor))
                }
                Curve::Line { origin, direction } => {
                    format!("1 {}", row([*origin, *direction].into_iter().flat_map(two)))
                }
                Curve::Spline(spline) => splined(spline, true),
            };
            (text, edge)
        }
        Path::Bent(spline) => {
            let mut spline = (**spline).clone();
            spline.points.iter_mut().for_each(|p| p.y *= slant);
            (splined(&spline, true), edge)
        }
    }
}

impl Writer {
    fn add(table: &mut Vec<String>, text: String) -> usize {
        table.push(text);
        table.len()
    }

    fn shape(&mut self, text: String, children: Vec<Child>) -> usize {
        self.shapes.push((text, children));
        self.shapes.len() - 1
    }

    fn compound(&mut self, children: Vec<Child>) -> usize {
        self.shape("Co\n\n0100000\n".into(), children)
    }

    /// The number of a place that only moves and turns.
    fn place(&mut self, matrix: &Matrix) -> usize {
        if *matrix == Matrix::IDENTITY {
            return 0;
        }
        let Matrix { x, y, z, origin } = *matrix;
        let line = |axis: fn(&Vec3) -> f64| row([x, y, z, origin].iter().map(axis));
        let text = format!("1\n{}\n{}\n{}", line(|v| v.x), line(|v| v.y), line(|v| v.z));
        let places = &mut self.places;
        *self.known_places.entry(change::bits(matrix)).or_insert_with(|| Writer::add(places, text))
    }

    /// Writes a product. Those that are in it have been written.
    fn product(&mut self, product: &Product) -> Result<usize, Error> {
        let mut shapes = Vec::new();
        for body in &product.bodies {
            let name = || format!("{}/{}", product.name, body.name);
            shapes.push(there(self.body(body).map_err(|what| Error::new(name(), what))?));
        }
        for part in &product.parts {
            let shape = self.products[part.product];
            shapes.push(Child { place: self.place(&part.place), ..there(shape) });
        }
        Ok(self.compound(shapes))
    }

    fn vertex(&mut self, p: Vec3, tolerance: f64) -> usize {
        let text = format!("Ve\n{}\n{}\n0 0\n\n0101101\n", number_text(tolerance), row(three(p)));
        self.shape(text, Vec::new())
    }

    fn body(&mut self, body: &Body) -> Result<usize, String> {
        let laid = lay::lay(body)?;
        let body = &laid.body;
        // Where each edge is on its faces: the number of the surface, how it is stretched, and the walks along the edge
        // forwards and back in the way that u and v turn
        let mut on: Vec<Vec<Lies>> = vec![Vec::new(); body.edges.len()];
        let mut far = vec![LEAST; body.edges.len()];
        let (mut numbers, mut turned) = (Vec::new(), Vec::new());
        for (face, borders) in body.faces.iter().zip(&laid.faces) {
            let number = Writer::add(&mut self.surfaces, surface(&face.surface));
            let slant = if let Surface::Cone { half_angle, .. } = face.surface { 1.0 / half_angle.cos() } else { 1.0 };
            let reversed = face.flipped != is_across(face, &body.edges);
            numbers.push((number, slant));
            turned.push(reversed);
            for walk in borders.iter().flatten() {
                let On::Edge(Side { edge, forward }) = walk.on else { continue };
                let edge = edge as usize;
                far[edge] = far[edge].max(1.1 * lay::beside(body, &face.surface, walk));
                let way = usize::from(forward == reversed);
                match on[edge].last_mut().filter(|last| last.0 == number) {
                    Some(last) if last.2[way].is_none() => last.2[way] = Some(walk),
                    Some(_) => return Err("a face that walks an edge twice in the same direction".into()),
                    None => {
                        let mut walks = [None; 2];
                        walks[way] = Some(walk);
                        on[edge].push((number, slant, walks));
                    }
                }
            }
        }
        let mut size = vec![LEAST; body.corners.len()];
        for (edge, far) in body.edges.iter().zip(&far) {
            for (corner, p) in [(edge.start, edge.curve.start_point()), (edge.end, edge.curve.end_point())] {
                let size = &mut size[corner as usize];
                *size = size.max(*far).max(1.1 * (p - body.corners[corner as usize]).length());
            }
        }
        let corners: Vec<usize> = body.corners.iter().zip(&size).map(|(p, size)| self.vertex(*p, *size)).collect();
        let mut edges = Vec::with_capacity(body.edges.len());
        for ((edge, on), far) in body.edges.iter().zip(&on).zip(&far) {
            edges.push(self.edge(edge, on, *far, [edge.start, edge.end].map(|corner| corners[corner as usize])));
        }
        let mut faces = Vec::with_capacity(body.faces.len());
        for ((borders, &(number, slant)), &reversed) in laid.faces.iter().zip(&numbers).zip(&turned) {
            let mut wires = Vec::new();
            for border in borders {
                let mut sides = Vec::new();
                for walk in border {
                    sides.push(match walk.on {
                        On::Edge(side) => {
                            Child { forward: side.forward != reversed, ..there(edges[side.edge as usize]) }
                        }
                        On::Corner(corner) => Child {
                            forward: !reversed,
                            ..there(self.point(walk, number, slant, corners[corner as usize]))
                        },
                    });
                }
                if reversed {
                    sides.reverse();
                }
                wires.push(there(self.shape("Wi\n\n0101100\n".into(), sides)));
            }
            let face = self.shape(format!("Fa\n0 {} {number} 0\n\n0101000\n", number_text(LEAST)), wires);
            faces.push(Child { forward: !reversed, ..there(face) });
        }
        let mut shells = Vec::new();
        for shell in &body.shells {
            let faces = shell.faces.iter().map(|&face| faces[face as usize]).collect();
            shells.push(there(self.shape(format!("Sh\n\n0101{}00\n", flag(shell.closed)), faces)));
        }
        Ok(match shells[..] {
            [shell] if !body.solid => shell.shape,
            _ => self.shape("So\n\n0100000\n".into(), shells),
        })
    }

    fn edge(&mut self, edge: &Edge, on: &[Lies], far: f64, corners: [usize; 2]) -> usize {
        let Segment { curve: own, start, end } = &edge.curve;
        let mut text = format!("Ed\n {} 1 1 0\n", number_text(far));
        let number = Writer::add(&mut self.curves, curve(own));
        let piece = |[from, to]: [f64; 2]| format!("{} {}", number_text(from), number_text(to));
        let _ = writeln!(text, "1  {number} 0 {}", piece([*start, *end]));
        for (surface, slant, walks) in on {
            let mut add = |walk: &Walk| {
                let (curve, piece) = track(&walk.path, [*start, *end], *slant);
                (Writer::add(&mut self.flat, curve), piece)
            };
            match walks {
                [Some(one), Some(other)] => {
                    let ((one, ends), (other, _)) = (add(one), add(other));
                    let _ = writeln!(text, "3  {one} {other}CN {surface} 0 {}", piece(ends));
                }
                [Some(one), None] | [None, Some(one)] => {
                    let (one, ends) = add(one);
                    let _ = writeln!(text, "2  {one} {surface} 0 {}", piece(ends));
                }
                [None, None] => {}
            }
        }
        text += "0\n\n0101000\n";
        self.shape(text, vec![there(corners[0]), Child { forward: false, ..there(corners[1]) }])
    }

    /// An edge that is only a corner in space: the pole of a sphere.
    fn point(&mut self, walk: &Walk, surface: usize, slant: f64, corner: usize) -> usize {
        // In the direction of u and v that the wire has: it is used forwards by a face that is not turned over
        let Path::Straight(ends) = &walk.path else { return corner };
        let long = (ends[1][0] - ends[0][0]).hypot((ends[1][1] - ends[0][1]) * slant);
        let (curve, _) = track(&walk.path, [0.0, long], slant);
        let number = Writer::add(&mut self.flat, curve);
        let text = format!(
            "Ed\n {} 1 1 1\n2  {number} {surface} 0 0 {}\n0\n\n0101000\n",
            number_text(LEAST),
            number_text(long)
        );
        self.shape(text, vec![there(corner), Child { forward: false, ..there(corner) }])
    }

    /// Wires, edges and points that belong to no body.
    fn loose(&mut self, loose: &Loose) -> Result<Vec<Child>, Error> {
        let mut result = Vec::new();
        for wire in &loose.wires {
            let mut edges = Vec::new();
            let mut first: Option<(usize, Vec3)> = None;
            let mut last: Option<(usize, Vec3)> = None;
            for (i, piece) in wire.curves.iter().enumerate() {
                let name = || Error::new(format!("the wire \"{}\"", wire.name), "a curve that is damaged");
                piece.check().map_err(|_| name())?;
                let body = Body { edges: vec![Edge { curve: piece.clone(), start: 0, end: 1 }], ..Body::default() };
                let forward = piece.start < piece.end;
                let edge = change::plain(&body).edges.remove(0);
                let [from, to] = [piece.start_point(), piece.end_point()];
                let mut corner = |known: Option<(usize, Vec3)>, p: Vec3| match known {
                    Some((corner, q)) if (p - q).length() < 1e-6 => corner,
                    _ => self.vertex(p, 1e-6),
                };
                let start = corner(last, from);
                first = first.or(Some((start, from)));
                let is_ring = (from - to).length() < 1e-6;
                let known = if is_ring {
                    Some((start, from))
                } else if i + 1 == wire.curves.len() {
                    first.filter(|_| i > 0)
                } else {
                    None
                };
                let end = corner(known, to);
                last = Some((end, to));
                let corners = if forward { [start, end] } else { [end, start] };
                edges.push(Child { forward, ..there(self.edge(&edge, &[], LEAST, corners)) });
            }
            match edges[..] {
                [] => {}
                [one] if one.forward => result.push(one),
                _ => result.push(there(self.shape("Wi\n\n0101000\n".into(), edges))),
            }
        }
        for spot in &loose.spots {
            result.push(there(self.vertex(spot.at, LEAST)));
        }
        Ok(result)
    }

    fn finish(self) -> Vec<u8> {
        let mut text = String::from("DBRep_DrawableShape\n\nCASCADE Topology V1, (c) Matra-Datavision\n");
        let table = |text: &mut String, name: &str, rows: &[String]| {
            let _ = writeln!(text, "{name} {}", rows.len());
            for row in rows {
                text.push_str(row);
                text.push('\n');
            }
        };
        table(&mut text, "Locations", &self.places);
        table(&mut text, "Curve2ds", &self.flat);
        table(&mut text, "Curves", &self.curves);
        text += "Polygon3D 0\nPolygonOnTriangulations 0\n";
        table(&mut text, "Surfaces", &self.surfaces);
        let count = self.shapes.len();
        let _ = writeln!(text, "Triangulations 0\n\nTShapes {count}");
        for (shape, children) in &self.shapes {
            text.push_str(shape);
            for child in children {
                let sign = if child.forward { '+' } else { '-' };
                // They count from the last one
                let _ = write!(text, "{sign}{} {} ", count - child.shape, child.place);
            }
            text.push_str("*\n");
        }
        text += "\n+1 0 \n";
        text.into_bytes()
    }
}
