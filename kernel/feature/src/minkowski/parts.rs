// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts a body into parts without inner edges, along the planes of the faces beside these edges.
//!
//! An inner edge is one around which there is more than half a turn of material. A plane through it leaves none, and when it is
//! the plane of a face the parts get no new thin places (Chazelle, "Convex partitions of polyhedra: a lower bound and
//! worst-case optimal algorithm", 1984). Without inner edges a body with flat faces is convex.

use crate::{Knife, split};
use body::{Body, Edge, Shapes, Topology, pieces, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// A turn between two faces whose sine is smaller than this is none.
pub(super) const SMOOTH: f64 = 1e-6;
/// A plane this near to a place, in millimetres, holds it.
const ON: f64 = 1e-6;
/// More parts than this are too many to add up.
const MOST: usize = 300;

/// So many planes that hold equally many inner edges are compared.
const LOOKS: usize = 6;

/// The outward normals of the two faces of an edge at a place on it, and the sine of the turn between them: above 0 where
/// the body bends away from the outside, as at the edge of a box.
pub(super) struct Bend {
    pub at: Vec3,
    pub normals: [Vec3; 2],
    pub sine: f64,
}

/// Looks at an edge at a share of its way. The first normal belongs to the face that walks the edge from its start to its
/// end.
pub(super) fn bend(shapes: &Shapes, faces: &Topology, number: u32, share: f64) -> Result<Bend> {
    let lost = || Error::broken("a Minkowski sum: an edge without two faces");
    let Edge { curve, faces: beside, .. } = &faces.edges[number as usize];
    let t = curve.start + (curve.end - curve.start) * share;
    let at = curve.curve.point(t);
    let way = (curve.curve.derivatives(t)[1] * (curve.end - curve.start).signum()).unit().ok_or_else(lost)?;
    let walks = |face: u32, back: bool| {
        faces.faces[face as usize].loops.iter().any(|border| border.edges.contains(&(number, back)))
    };
    let left = beside.iter().copied().find(|face| walks(*face, false)).ok_or_else(lost)?;
    let right = beside.iter().copied().find(|face| walks(*face, true)).ok_or_else(lost)?;
    let normals = [normal(shapes, faces, left, at)?, normal(shapes, faces, right, at)?];
    // The way into the left face, seen from the right one
    Ok(Bend { at, normals, sine: -normals[0].cross(way).dot(normals[1]) })
}

/// The outward normal of a face.
pub(super) fn normal(shapes: &Shapes, faces: &Topology, face: u32, at: Vec3) -> Result<Vec3> {
    let face = &faces.faces[face as usize];
    let surface = shapes.surfaces.get(face.surface as usize);
    let foot = surface.map(|surface| (surface, surface.nearest(at)));
    let normal = foot.and_then(|(surface, foot)| surface.normal(foot.u, foot.v));
    let normal = normal.ok_or_else(|| Error::broken("a Minkowski sum: a face without a normal"))?;
    Ok(if face.reversed { -normal } else { normal })
}

/// The parts of a body, none of which has an inner edge.
pub(super) fn parts(shapes: &mut Shapes, body: &Body) -> Result<Vec<Body>> {
    let mut found = Vec::new();
    let mut open = pieces(body)?;
    while let Some(part) = open.pop() {
        if found.len() + open.len() > MOST {
            return Err(Error::limit(
                "a Minkowski sum of a body with so many inner edges that it falls into more than 300 parts",
            ));
        }
        let faces = topology(shapes, &part)?;
        let inner = inner(shapes, &faces)?;
        let Some(first) = inner.first() else {
            found.push(part);
            continue;
        };
        let mut halves: Vec<Body> = Vec::new();
        let mut longest = f64::NEG_INFINITY;
        let mut fault = None;
        let planes = planes(shapes, &faces, &inner);
        let most = planes.first().map_or(0, |(count, _)| *count);
        for (number, (count, plane)) in planes.iter().enumerate() {
            // Of the best few the one that leaves no thin parts, and the others only when none of these cuts anything
            if longest > f64::NEG_INFINITY && (*count < most || number >= LOOKS) {
                break;
            }
            // Where it goes wrong another plane may do as well
            let made = split(shapes, &part, Knife::Plane(plane)).and_then(|made| Ok((shortest(shapes, &made)?, made)));
            match made {
                Ok((length, made)) if made.len() > 1 && length > longest => (longest, halves) = (length, made),
                Ok(_) => {}
                Err(error) => fault = Some(error),
            }
        }
        if let Some(error) = fault.filter(|_| halves.len() < 2) {
            return Err(error);
        }
        if halves.len() < 2 {
            let p = first.1;
            let what = format!(
                "a Minkowski sum of a body with an inner edge between two round faces, at {:.3} {:.3} {:.3},",
                p.x, p.y, p.z
            );
            return Err(crate::checks::missing(&what));
        }
        open.extend(halves);
    }
    // In the order in which they came
    found.reverse();
    Ok(found)
}

/// The length of the shortest edge of some bodies.
fn shortest(shapes: &Shapes, bodies: &[Body]) -> Result<f64> {
    let mut least = f64::INFINITY;
    for body in bodies {
        let faces = topology(shapes, body)?;
        least = faces.edges.iter().map(|edge| edge.curve.length()).fold(least, f64::min);
    }
    Ok(least)
}

/// The inner edges, each with a place on it.
fn inner(shapes: &Shapes, faces: &Topology) -> Result<Vec<(u32, Vec3)>> {
    let mut found = Vec::new();
    for number in 0..faces.edges.len() as u32 {
        for share in [0.03, 0.25, 0.5, 0.75, 0.97] {
            let bend = bend(shapes, faces, number, share)?;
            if bend.sine < -SMOOTH {
                found.push((number, bend.at));
                break;
            }
        }
    }
    Ok(found)
}

/// The planes along which to cut, each with the number of inner edges that it holds, those with most first.
fn planes(shapes: &Shapes, faces: &Topology, inner: &[(u32, Vec3)]) -> Vec<(usize, Frame)> {
    let mut found: Vec<Frame> = Vec::new();
    let mut add = |plane: Frame| {
        let same = |known: &Frame| known.z.cross(plane.z).length() < SMOOTH && known.local(plane.origin).z.abs() < ON;
        if !found.iter().any(same) {
            found.push(plane);
        }
    };
    for (number, at) in inner {
        let edge = &faces.edges[*number as usize];
        for face in &edge.faces {
            if let Some(Surface::Plane { frame }) = shapes.surfaces.get(faces.faces[*face as usize].surface as usize) {
                add(Frame { origin: *at, ..*frame });
            }
        }
        if let Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } = &edge.curve.curve {
            add(*frame);
        }
    }
    let holds = |plane: &Frame, edge: &Segment| {
        [0.0, 0.25, 0.5, 0.75, 1.0].iter().all(|share| {
            let p = edge.curve.point(edge.start + (edge.end - edge.start) * share);
            plane.local(p).z.abs() < ON
        })
    };
    let count =
        |plane: &Frame| inner.iter().filter(|(edge, _)| holds(plane, &faces.edges[*edge as usize].curve)).count();
    // Equal ones stay in their order
    let mut counted: Vec<(usize, Frame)> = found.iter().map(|plane| (count(plane), *plane)).collect();
    counted.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    counted
}
