// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges, faces and whole bodies on the plane of a sketch: every edge, and the curves on which a round face turns away.

use super::{ALONG, FLAT, Light, Model, Part, Piece, Taken, cover};
use crate::plane::TOUCH;
use body::{Look, silhouette};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// Two faces that meet with less than this angle, in radians, pass smoothly into each other: half a degree. The edges of a
/// file can be as rough as that, and `drawing` takes the same limit.
const SMOOTH: f64 = PI / 360.0;
/// A face whose normal is this square to the look runs along it, as in `drawing`.
const RUNS: f64 = 1e-7;
/// Places of an edge at which it is asked how its faces meet.
const LOOKS: usize = 7;

/// Which lines of a body are projected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lines {
    /// All edges, and the curves on which round faces turn away.
    #[default]
    All,
    /// The same without the edges over which two faces pass smoothly into each other, as beside a fillet: what one sees
    /// of a real part.
    Sharp,
}

impl Model<'_> {
    pub(super) fn edge(&self, number: u32) -> Result<&Segment> {
        let edge = self.topology.edges.get(number as usize);
        Ok(&edge.ok_or_else(|| Error::refused(format!("the body has no edge {number}")))?.curve)
    }

    /// The edges around some faces, each once, in rising order.
    pub(super) fn edges_of(&self, faces: &[u32]) -> Result<Vec<u32>> {
        let mut edges = Vec::new();
        for &number in faces {
            let loops = &self.face(number)?.loops;
            edges.extend(loops.iter().flat_map(|round| &round.edges).map(|&(edge, _)| edge));
        }
        edges.sort_unstable();
        edges.dedup();
        Ok(edges)
    }

    pub(super) fn face(&self, number: u32) -> Result<&body::Face> {
        let face = self.topology.faces.get(number as usize);
        face.ok_or_else(|| Error::refused(format!("the body has no face {number}")))
    }

    pub(super) fn surface(&self, face: &body::Face) -> Result<&Surface> {
        let surface = self.shapes.surfaces.get(face.surface as usize);
        surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))
    }

    pub(super) fn all_faces(&self) -> Vec<u32> {
        (0..self.topology.faces.len() as u32).collect()
    }

    /// The curves on which some faces turn away from the look, each with those of the faces that have it.
    pub(super) fn turns(&self, faces: &[u32], look: Look) -> Result<Vec<(Segment, Vec<Part>)>> {
        // Only round and free faces turn away
        let mut is_round = false;
        for &face in faces {
            is_round |= !matches!(self.surface(self.face(face)?)?, Surface::Plane { .. });
        }
        if !is_round {
            return Ok(Vec::new());
        }
        let wires = silhouette(self.shapes, self.body, self.topology, look)?;
        let own = |piece: body::Piece| {
            let of: Vec<Part> =
                piece.faces.iter().filter(|face| faces.contains(face)).map(|&face| Part::Face(face)).collect();
            (!of.is_empty()).then_some((piece.curve, of))
        };
        Ok(wires.into_iter().flat_map(|wire| wire.pieces).filter_map(own).collect())
    }

    /// Whether two faces pass smoothly into each other over an edge, and are not both seen from their side there.
    fn is_smooth(&self, number: u32, look: Look) -> Result<bool> {
        let edge = &self.topology.edges[number as usize];
        let &[one, two] = edge.faces.as_slice() else { return Ok(false) };
        let mut normals = Vec::with_capacity(2);
        for face in [one, two] {
            let face = self.face(face)?;
            let surface = self.surface(face)?;
            let normal = |p: Vec3| {
                let foot = surface.nearest(p);
                surface.normal(foot.u, foot.v).map(|normal| if face.reversed { -normal } else { normal })
            };
            normals.push(normal);
        }
        let mut turns = true;
        for i in 0..LOOKS {
            let share = (i as f64 + 0.5) / LOOKS as f64;
            let p = edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
            let (Some(a), Some(b)) = (normals[0](p), normals[1](p)) else { return Ok(false) };
            if a.cross(b).length().atan2(a.dot(b)) > SMOOTH {
                return Ok(false);
            }
            let way = match look {
                Look::Along(way) => way,
                Look::From(eye) => p - eye,
            };
            turns &= a.dot(way).abs() < RUNS * way.length();
        }
        // A smooth edge along which one looks is an outline
        Ok(!turns)
    }
}

/// Edges of a body on the plane of a sketch, by their numbers, each place once. Exact, as
/// [`project_along`](super::project_along) says; what other refusals there are stands there too. Refused for a number that
/// the body does not have.
pub fn project_edges(model: &Model, edges: &[u32], place: &Frame, look: Look) -> Result<Taken> {
    let light = Light::new(place, look)?;
    let curves = edges.iter().map(|&edge| Ok((model.edge(edge)?, vec![Part::Edge(edge)])));
    light.all(curves.collect::<Result<Vec<_>>>()?)
}

/// Faces of a body on the plane of a sketch: their edges, and for round and free faces the curves on which they turn away
/// from the light, so that they enclose all of the plane that the face covers. An edge between two of the faces comes once.
/// A flat face that stands across the plane is one line.
///
/// The curves on which a face turns away are those of [`body::silhouette`]: exact on cylinders, cones and balls, at most
/// 0.000001 mm beside the true ones elsewhere. Refused for a face that the body does not have, and as
/// [`project_along`](super::project_along) says.
pub fn project_faces(model: &Model, faces: &[u32], place: &Frame, look: Look) -> Result<Taken> {
    let light = Light::new(place, look)?;
    let (mut flat, mut others) = (Taken::default(), Vec::new());
    for &number in faces {
        if light.is_across(model.surface(model.face(number)?)?) {
            let line = light.all(edges(model, &model.edges_of(&[number])?)?)?;
            flat = flat.with(Taken { curves: one_line(line.curves)?, points: Vec::new() });
        } else {
            others.push(number);
        }
    }
    let turns = model.turns(&others, light.look)?;
    let mut curves = edges(model, &model.edges_of(&others)?)?;
    curves.extend(turns.iter().map(|(curve, of)| (curve, of.clone())));
    Ok(light.all(curves)?.with(flat))
}

/// A whole body on the plane of a sketch, seen and hidden lines alike: its edges, and the curves on which its round and
/// free faces turn away. [`project_outline`](super::project_outline) gives only the border around all of it.
///
/// Exact as [`project_faces`] says. Refused as [`project_along`](super::project_along) says. No curves for an empty body.
pub fn project_body(model: &Model, lines: Lines, place: &Frame, look: Look) -> Result<Taken> {
    let light = Light::new(place, look)?;
    let turns = model.turns(&model.all_faces(), light.look)?;
    let mut numbers = Vec::with_capacity(model.topology.edges.len());
    for number in 0..model.topology.edges.len() as u32 {
        if lines == Lines::All || !model.is_smooth(number, light.look)? {
            numbers.push(number);
        }
    }
    let mut curves = edges(model, &numbers)?;
    curves.extend(turns.iter().map(|(curve, of)| (curve, of.clone())));
    light.all(curves)
}

fn edges<'a>(model: &'a Model, numbers: &[u32]) -> Result<Vec<(&'a Segment, Vec<Part>)>> {
    numbers.iter().map(|&edge| Ok((model.edge(edge)?, vec![Part::Edge(edge)]))).collect()
}

impl Light {
    /// Whether a surface is a plane along which the light runs.
    fn is_across(&self, surface: &Surface) -> bool {
        let Surface::Plane { frame } = surface else { return false };
        match self.look {
            Look::Along(way) => way.dot(frame.z).abs() <= ALONG,
            Look::From(eye) => frame.local(eye).z.abs() <= FLAT,
        }
    }
}

/// The curves of a face that is seen from its side, as one line.
fn one_line(curves: Vec<Piece<Segment>>) -> Result<Vec<Piece<Segment>>> {
    if curves.is_empty() {
        return Ok(curves);
    }
    let mut of: Vec<Part> = curves.iter().flat_map(|piece| piece.of.iter().copied()).collect();
    of.sort_unstable();
    of.dedup();
    let lines: Vec<Segment> = curves.into_iter().map(|piece| piece.shape).collect();
    let shape = cover(&lines)?;
    let is_line = |line: &Segment| {
        let far = |p: Vec3| (shape.curve.point(shape.nearest(p)) - p).length();
        matches!(line.curve, Curve::Line { .. }) && far(line.start_point()).max(far(line.end_point())) <= TOUCH
    };
    if !lines.iter().all(is_line) {
        return Err(Error::broken("a flat face that is seen from its side does not lie on a line"));
    }
    Ok(vec![Piece { shape, of }])
}
