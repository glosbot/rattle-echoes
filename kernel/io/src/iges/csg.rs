// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids that are described by how they are made: blocks, cylinders, turned and pushed outlines, and what is joined and cut
//! from them.

use super::Reader;
use super::curves::{DEEP, Piece};
use super::file::Record;
use super::surfaces::Skin;
use crate::brep::shared::base::Base;
use crate::brep::shared::stitch::{Group, Patch, stitch};
use crate::brep::shared::wave::Wave;
use crate::exact::Body;
use crate::{Error, Part};
use body::{Shapes, faces};
use geom::patches::as_spline;
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Borders of a body that is made here are the same when they are no farther apart, in millimetres.
const SAME: f64 = 1e-5;

impl Reader<'_> {
    /// The bodies of a primitive (150 to 168), a tree of operations (180), an assembly (184) or a solid at another place
    /// (430).
    pub fn built(&mut self, number: i64, outer: &Matrix, depth: usize) -> Result<Vec<Body>, Error> {
        if depth > DEEP {
            return Err(self.file.error(number, "solids that are made of each other without an end"));
        }
        let record = self.record(number)?;
        let place = self.place(number)?.then(outer);
        let mut bodies = match record.kind {
            186 => return Ok(vec![self.solid(number, outer)?]),
            180 => self.operations(&record, &place, depth)?,
            184 => {
                let wrong = |what: String| self.file.error(number, what);
                let count = record.count(0).map_err(wrong)?;
                let list = (1..=2 * count).map(|i| record.whole(i)).collect::<Result<Vec<_>, _>>().map_err(wrong)?;
                let mut bodies = Vec::new();
                for i in 0..count {
                    let own = match list[count + i] {
                        0 => Matrix::IDENTITY,
                        matrix => self.matrix(matrix)?.then(&self.place(matrix)?),
                    };
                    bodies.extend(self.built(list[i], &own.then(&place), depth + 1)?);
                }
                return Ok(bodies);
            }
            430 => {
                let inner = record.whole(0).map_err(|what| self.file.error(number, what))?;
                self.built(inner, &place, depth + 1)?
            }
            150..=168 => {
                let patches = self.primitive(&record, &place)?;
                let (bodies, notes) = stitch(vec![Group { patches, ..Group::default() }], SAME, true);
                if bodies.len() != 1 || !bodies[0].solid {
                    let why = notes.first().map(|note| format!(": {note}")).unwrap_or_default();
                    return Err(self.file.error(number, format!("its faces do not close to one body{why}")));
                }
                bodies
            }
            kind => return Err(self.file.error(number, format!("a solid cannot be made of type {kind}"))),
        };
        let (name, color) = (self.name(number), self.color(number)?);
        for body in &mut bodies {
            if !name.is_empty() {
                body.name.clone_from(&name);
            }
            if color.is_some() {
                body.color.clone_from(&color);
            }
        }
        Ok(bodies)
    }

    /// Shapes and operations in the order of a calculator: two shapes, then what happens to them.
    fn operations(&mut self, record: &Record, place: &Matrix, depth: usize) -> Result<Vec<Body>, Error> {
        let number = record.number;
        let mut shapes = Shapes::default();
        let mut stack: Vec<body::Body> = Vec::new();
        let count = record.count(0).map_err(|what| self.file.error(number, what))?;
        for i in 1..=count {
            let word = record.whole(i).map_err(|what| self.file.error(number, what))?;
            if word < 0 {
                let mut all = Vec::new();
                for body in self.built(-word, place, depth + 1)? {
                    all.push(
                        faces::body(&mut shapes, &body).map_err(|error| self.file.error(-word, error.to_string()))?,
                    );
                }
                let list: Vec<&body::Body> = all.iter().collect();
                let one = if all.len() == 1 { Ok(all[0].clone()) } else { body::join(&shapes, &list) };
                stack.push(one.map_err(|error| self.file.error(-word, error.to_string()))?);
                continue;
            }
            let (Some(two), Some(one)) = (stack.pop(), stack.pop()) else {
                return Err(self.file.error(number, "an operation without its two shapes"));
            };
            let result = match word {
                1 => body::join(&shapes, &[&one, &two]),
                2 => body::intersect(&shapes, &one, &two),
                3 => body::cut(&shapes, &one, &[&two]),
                _ => return Err(self.file.error(number, format!("an operation {word} that is not known"))),
            };
            stack.push(result.map_err(|error| self.file.error(number, error.to_string()))?);
        }
        let [body] = &stack[..] else {
            return Err(self.file.error(number, "its operations do not end with one shape"));
        };
        if body.mesh.triangles.is_empty() {
            return Err(self.file.error(number, "its operations leave nothing"));
        }
        let part = Part { name: "", body, look: None, faces: Vec::new() };
        let (bodies, note) = crate::step::bodies(&shapes, &part, &[])?;
        self.repairs.extend(note.map(|note| self.file.error(number, note)));
        Ok(bodies)
    }

    /// The faces of a body that a few numbers describe.
    fn primitive(&mut self, record: &Record, place: &Matrix) -> Result<Vec<Patch>, Error> {
        let number = record.number;
        let wrong = |what: String| self.file.error(number, what);
        let size = |i: usize| match record.number(i) {
            Ok(size) if size > 0.0 => Ok(size),
            Ok(_) => Err(wrong(format!("its size {} is not above 0", i + 1))),
            Err(what) => Err(wrong(what)),
        };
        // Zeros in place of a direction stand for the usual one
        let way = |i: usize, usual: Vec3| record.point(i).ok().and_then(Vec3::unit).unwrap_or(usual);
        let point = |i: usize| record.point(i).map_err(wrong);
        let square = |at: usize| {
            let (z, x) = (way(at + 6, Vec3::Z), way(at + 3, Vec3::X));
            let frame = Frame::new(record.point(at)?, z, x);
            frame.ok_or_else(|| "its two directions are the same".to_string())
        };
        let axis = |at: usize| {
            Frame::around(point(at)?, way(at + 3, Vec3::Z)).ok_or_else(|| wrong("an axis without a length".into()))
        };
        match record.kind {
            150 | 152 => {
                let (x, y, z) = (size(0)?, size(1)?, size(2)?);
                let is_wedge = record.kind == 152;
                let frame = square(if is_wedge { 4 } else { 3 }).map_err(wrong)?;
                let short = if is_wedge { record.number(3).map_err(wrong)? } else { x };
                if !(0.0..=x).contains(&short) {
                    return Err(wrong("a wedge that is longer at its top".into()));
                }
                let mut corners = vec![[0.0, 0.0], [x, 0.0], [short, y], [0.0, y]];
                corners.dedup();
                let corners: Vec<Vec3> =
                    corners.iter().map(|[x, y]| frame.origin + frame.x * *x + frame.y * *y).collect();
                let outline = (0..corners.len()).map(|i| straight(corners[i], corners[(i + 1) % corners.len()]));
                pushed(&outline.collect::<Vec<_>>(), frame.z * z, place).map_err(wrong)
            }
            154 => {
                let frame = axis(2)?;
                let circle = Piece { wave: Wave::Own(Curve::Circle { frame, radius: size(1)? }), from: 0.0, to: TAU };
                pushed(&[circle], frame.z * size(0)?, place).map_err(wrong)
            }
            156 => {
                let (high, wide, frame) = (size(0)?, size(1)?, axis(3)?);
                let narrow = record.number(2).map_err(wrong)?;
                if narrow < 0.0 {
                    return Err(wrong("a radius below 0".into()));
                }
                let at = |r: f64, z: f64| frame.origin + frame.x * r + frame.z * z;
                let profile = [straight(at(wide, 0.0), at(narrow, high))];
                turned(&profile, &frame, TAU, true, place).map_err(wrong)
            }
            158 => {
                let surface = Surface::Sphere { frame: Frame { origin: point(1)?, ..Frame::WORLD }, radius: size(0)? };
                Ok(vec![closed(surface, place).map_err(wrong)?])
            }
            160 => {
                let (major, minor) = (size(0)?, size(1)?);
                if minor >= major {
                    return Err(wrong("a tube that reaches the axis of its ring".into()));
                }
                let surface = Surface::Torus { frame: axis(2)?, major, minor };
                Ok(vec![closed(surface, place).map_err(wrong)?])
            }
            162 | 164 => {
                let curve = record.whole(0).map_err(wrong)?;
                let part = size(1)?;
                if record.kind == 164 {
                    let by = way(2, Vec3::Z) * part;
                    let outline = self.curve(curve, &Matrix::IDENTITY)?;
                    return pushed(&outline, by, place).map_err(|what| self.file.error(number, what));
                }
                if part > 1.0 {
                    return Err(wrong("more than one turn".into()));
                }
                let frame = axis(2)?;
                let outline = self.curve(curve, &Matrix::IDENTITY)?;
                turned(&outline, &frame, part * TAU, record.form == 0, place)
                    .map_err(|what| self.file.error(number, what))
            }
            168 => {
                let half = [size(0)?, size(1)?, size(2)?];
                let frame = square(3).map_err(wrong)?;
                ellipsoid(half, &frame, place).map_err(wrong)
            }
            kind => Err(wrong(format!("a solid of type {kind} is not known"))),
        }
    }
}

fn straight(a: Vec3, b: Vec3) -> Piece {
    let own = Curve::Line { origin: a, direction: (b - a).unit().unwrap_or(Vec3::X) };
    Piece { wave: Wave::Own(own), from: 0.0, to: (b - a).length() }
}

fn patch(surface: Surface, flipped: bool, borders: Vec<Vec<Segment>>) -> Patch {
    Patch { name: String::new(), color: None, surface, flipped, borders }
}

fn closed(surface: Surface, place: &Matrix) -> Result<Patch, String> {
    surface.check()?;
    let surface = surface.moved(place).ok_or("it is stretched by its place")?;
    Ok(patch(surface, false, Vec::new()))
}

/// A face on one of the surfaces of a file.
fn side(base: Base, range: [(f64, f64); 2], place: &Matrix) -> Result<Patch, String> {
    let base = base.moved(place).ok_or("it is stretched by its place")?;
    let skin = Skin { base, range: Some(range), is_exact: true };
    let borders = skin.sides()?;
    let near: Vec<Vec3> = borders.iter().flatten().flat_map(|curve| [curve.start_point(), curve.end_point()]).collect();
    let (surface, against) = skin.base.known(&near, &[])?;
    Ok(patch(surface, against, borders))
}

/// A flat face inside a closed row of curves, looking to the side from which the row runs counter-clockwise.
fn flat(curves: Vec<Segment>) -> Result<Patch, String> {
    let points: Vec<Vec3> = curves
        .iter()
        .flat_map(|curve| {
            (0..16).map(|i| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 16.0))
        })
        .collect();
    let cross = |i: usize| (points[i] - points[0]).cross(points[(i + 1) % points.len()] - points[0]);
    let normal = (0..points.len()).fold(Vec3::ZERO, |sum, i| sum + cross(i));
    let frame = Frame::around(points[0], normal).ok_or("an outline without an area")?;
    if points.iter().any(|p| frame.local(*p).z.abs() > SAME) {
        return Err("an outline that is not flat".into());
    }
    Ok(patch(Surface::Plane { frame }, false, vec![curves]))
}

/// Our curves of an outline at a place, and whether it is closed.
fn outline(pieces: &[Piece], place: &Matrix) -> Result<(Vec<Segment>, bool), String> {
    let mut curves = Vec::with_capacity(pieces.len());
    for piece in pieces {
        curves.push(piece.segment()?.moved(place).ok_or("it is stretched by its place")?);
    }
    let (Some(first), Some(last)) = (curves.first(), curves.last()) else {
        return Err("an outline without a curve".into());
    };
    if curves.windows(2).any(|two| (two[0].end_point() - two[1].start_point()).length() > SAME) {
        return Err("the curves of its outline do not follow each other".into());
    }
    let is_closed = (last.end_point() - first.start_point()).length() <= SAME;
    Ok((curves, is_closed))
}

/// A flat outline that is pushed along a way.
fn pushed(pieces: &[Piece], way: Vec3, place: &Matrix) -> Result<Vec<Patch>, String> {
    let (curves, is_closed) = outline(pieces, place)?;
    if !is_closed {
        return Err("its outline is not closed".into());
    }
    let up = place.vector(way);
    let lift = Matrix { origin: up, ..Matrix::IDENTITY };
    let mut top = flat(curves.clone())?;
    if let Surface::Plane { frame } = &top.surface
        && frame.z.dot(up).abs() < 1e-9 * up.length()
    {
        return Err("an outline that is pushed along itself".into());
    }
    let mut patches = Vec::new();
    for piece in pieces {
        let base = Base::Pushed { curve: piece.wave.clone(), way };
        patches.push(side(base, [(piece.from, piece.to), (0.0, 1.0)], place)?);
    }
    patches.push(top.clone());
    top.surface = top.surface.moved(&lift).ok_or("an outline that cannot be moved")?;
    let raised = curves.iter().map(|curve| curve.moved(&lift)).collect::<Option<Vec<_>>>();
    top.borders = vec![raised.ok_or("an outline that cannot be moved")?];
    patches.push(top);
    Ok(patches)
}

/// An outline that is turned around the z axis of a frame. `to_axis` closes an open one with lines to the axis.
fn turned(pieces: &[Piece], axis: &Frame, turn: f64, to_axis: bool, place: &Matrix) -> Result<Vec<Patch>, String> {
    let (_, is_closed) = outline(pieces, &Matrix::IDENTITY)?;
    let mut pieces = pieces.to_vec();
    if !is_closed {
        if !to_axis {
            return Err("its outline is not closed".into());
        }
        let ends = [pieces[pieces.len() - 1].ends()[1], pieces[0].ends()[0]];
        let feet = ends.map(|p| axis.origin + axis.z * (p - axis.origin).dot(axis.z));
        for (a, b) in [(ends[0], feet[0]), (feet[0], feet[1]), (feet[1], ends[1])] {
            if (a - b).length() > SAME {
                pieces.push(straight(a, b));
            }
        }
    }
    let mut patches = Vec::new();
    for piece in &pieces {
        let far = |s: f64| {
            let local = axis.local(piece.wave.at(piece.from + (piece.to - piece.from) * s).0);
            local.x.hypot(local.y)
        };
        // What lies on the axis makes no face
        if [0.0, 0.3, 0.6, 1.0].iter().all(|s| far(*s) < 1e-9) {
            continue;
        }
        let base = Base::Turned { curve: piece.clone().part(), axis: *axis, turn: (0.0, turn) };
        patches.push(side(base, [(0.0, turn), (piece.from, piece.to)], place)?);
    }
    if turn < TAU - 1e-9 {
        let (curves, _) = outline(&pieces, &Matrix::IDENTITY)?;
        for angle in [0.0, turn] {
            let (sin, cos) = angle.sin_cos();
            let around = |v: Vec3| {
                let up = axis.z * v.dot(axis.z);
                up + (v - up) * cos + axis.z.cross(v) * sin
            };
            let turned = Matrix {
                x: around(Vec3::X),
                y: around(Vec3::Y),
                z: around(Vec3::Z),
                origin: axis.origin - around(axis.origin),
            };
            let there = turned.then(place);
            let own = curves.iter().map(|curve| curve.moved(&there)).collect::<Option<Vec<_>>>();
            patches.push(flat(own.ok_or("an outline that cannot be turned")?)?);
        }
    }
    Ok(patches)
}

/// A whole ball that is stretched along three directions.
fn ellipsoid(half: [f64; 3], frame: &Frame, place: &Matrix) -> Result<Vec<Patch>, String> {
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 1.0 };
    let mut patches = Vec::new();
    // Eight pieces, each with at most one pole in a corner
    for from in [0.0, 1.0, 2.0, 3.0].map(|quarter| quarter * FRAC_PI_2) {
        for low in [-FRAC_PI_2, 0.0] {
            let text = |error: num::Error| error.to_string();
            let mut piece = as_spline(&ball, (from, from + FRAC_PI_2), (low, low + FRAC_PI_2)).map_err(text)?;
            for p in &mut piece.points {
                let out = frame.x * (p.x * half[0]) + frame.y * (p.y * half[1]) + frame.z * (p.z * half[2]);
                *p = place.point(frame.origin + out);
            }
            let range = [piece.domain_u(), piece.domain_v()];
            patches.push(side(Base::Own(Surface::Spline(Arc::new(piece))), range, &Matrix::IDENTITY)?);
        }
    }
    Ok(patches)
}
