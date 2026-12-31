// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies of faces: a pocket, a hole or a boss that is known only by its faces.
//!
//! The faces are closed to a solid with pieces of the surfaces around them (`caps`). Where that solid is empty in the
//! body it was cut away, where it is full it was joined; so it can be repeated as a step.

use super::caps::closed;
use super::features::{Operation, Step, repeated};
use super::mixed::mixed;
use super::reach::reaching;
use crate::checks::known;
use body::{Body, Mesh, Shapes, Topology, cut, faces, intersect, measure, pieces};
use geom::DISTANCE;
use num::{Error, Fault, Matrix, Result, Vec3};
use std::collections::BTreeSet;

/// What some faces of a body belong to.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// The solid that was joined or cut away. It ends where the faces beside it go on.
    pub tool: Body,
    /// `Join` or `Cut`.
    pub operation: Operation,
}

/// Finds out which step has made some faces of a solid: one feature for each group of faces that hang together at
/// edges, in the order of their first faces. Where all faces around a group are flat it can be several, first what was
/// joined and then what was cut: a boss with a hole that goes on into the plate is a boss and a hole. `chosen` are
/// numbers of faces in `topology`.
///
/// All faces of the pocket or boss should be chosen, also its roundings; the floor of a pocket may be left out. The faces
/// around it go on to close it: where they lie on one surface as they are, otherwise along the edges between them or in
/// new corners of planes. Refused: faces that enclose nothing, or not only the pocket or the boss, such as a floor
/// without its walls. Missing: round faces around that do not meet along an edge that is there, more than two borders
/// that run around one round face, and a boss with a hole that goes on into something round.
pub fn feature_of(shapes: &mut Shapes, body: &Body, topology: &Topology, chosen: &[u32]) -> Result<Vec<Feature>> {
    known(shapes, Some(body), Some(topology))?;
    Ok(features(shapes, body, topology, chosen)?.into_iter().map(|(feature, _)| feature).collect())
}

/// The features, each with the numbers of the round surfaces on which it was closed.
fn features(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    chosen: &[u32],
) -> Result<Vec<(Feature, BTreeSet<u32>)>> {
    if !body.solid {
        return Err(Error::refused("only faces of a solid belong to a pocket or a boss"));
    }
    if chosen.is_empty() || chosen.iter().any(|face| *face as usize >= topology.faces.len()) {
        return Err(Error::argument("a pattern of faces needs numbers of faces that the body has"));
    }
    let chosen: BTreeSet<u32> = chosen.iter().copied().collect();
    let mut found = Vec::new();
    for group in groups(topology, &chosen) {
        match feature(shapes, body, topology, &group) {
            Ok(feature) => found.push(feature),
            Err(error) if error.fault == Fault::Broken => return Err(error),
            // Perhaps more than one step made them.
            Err(error) => {
                let several = mixed(shapes, body, topology, &group)?.ok_or(error)?;
                found.extend(several.into_iter().map(|feature| (feature, BTreeSet::new())));
            }
        }
    }
    Ok(found)
}

/// `repeated` for the features that some faces belong to: rows, circles and mirror images of faces.
pub fn repeated_faces(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    chosen: &[u32],
    places: &[Matrix],
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    // A mirror image has the size -1.
    let size = |place: &Matrix| place.even_scale().map_or(1.0, f64::abs);
    let smallest = places.iter().map(size).fold(1.0, f64::min);
    let mut features = Vec::new();
    for (Feature { tool, operation }, round) in self::features(shapes, body, topology, chosen)? {
        features.push(Feature { tool: reaching(shapes, &tool, &round, smallest)?, operation });
    }
    let steps: Vec<Step> = features.iter().map(|f| Step { tool: &f.tool, operation: f.operation }).collect();
    repeated(shapes, body, &steps, places)
}

/// The faces that hang together at edges.
fn groups(topology: &Topology, chosen: &BTreeSet<u32>) -> Vec<BTreeSet<u32>> {
    let mut groups: Vec<BTreeSet<u32>> = chosen.iter().map(|face| BTreeSet::from([*face])).collect();
    for edge in &topology.edges {
        let mut meeting = Vec::new();
        groups.retain(|group| {
            let meets = edge.faces.iter().any(|face| group.contains(face));
            if meets {
                meeting.push(group.clone());
            }
            !meets
        });
        if !meeting.is_empty() {
            groups.push(meeting.into_iter().flatten().collect());
        }
    }
    groups.sort();
    groups
}

fn feature(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    group: &BTreeSet<u32>,
) -> Result<(Feature, BTreeSet<u32>)> {
    let (whole, round) = closed(shapes, topology, group)?;
    let Body { mesh, .. } = faces::body(shapes, &whole)?;
    let volume = enclosed(&mesh);
    // The faces look out of the body: into the pocket, but away from the boss.
    let (operation, mesh) = if volume < 0.0 { (Operation::Cut, turned(mesh)) } else { (Operation::Join, mesh) };
    let tool = Body { mesh, solid: true };
    tool.mesh.check().map_err(|why| Error::broken(format!("the solid behind some faces: {why}")))?;
    if crosses(&tool.mesh) {
        return Err(Error::refused(
            "the chosen faces go on through the faces around them: more than one step made them",
        ));
    }
    // A pocket is empty in the body, a boss is full of it.
    let (what, wrong) = match operation {
        Operation::Join => ("boss", cut(shapes, &tool, &[body])?),
        _ => ("pocket", intersect(shapes, body, &tool)?),
    };
    if let Some(volume) = more_than_film(&wrong)? {
        let size = measure(shapes, &tool)?.volume;
        return Err(Error::refused(format!(
            "the chosen faces are not all of a {what}: {volume} of the {size} mm3 behind them do not belong to it"
        )));
    }
    Ok((Feature { tool, operation }, round))
}

/// The volume of a body, unless all its pieces are films as thin as the facets of a round face are off it: where a cap
/// and the body follow the same round face with other facets, they share such films.
fn more_than_film(body: &Body) -> Result<Option<f64>> {
    let mut sum = 0.0;
    for Body { mesh, .. } in pieces(body)? {
        let twice = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            (b - a).cross(c - a).length()
        };
        let area = mesh.triangles.iter().map(twice).sum::<f64>() / 2.0;
        let volume = enclosed(&mesh);
        // A film of thickness t has the volume t times half its area.
        if volume > DISTANCE * area {
            sum += volume;
        }
    }
    Ok((sum > 0.0).then_some(sum))
}

/// Does an edge of a triangle go through the inside of another one? What only touches does not count.
fn crosses(mesh: &Mesh) -> bool {
    let mut triangles: Vec<([Vec3; 3], Vec3, Vec3)> = Vec::with_capacity(mesh.triangles.len());
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let of = |pick: fn(f64, f64) -> f64| {
            let one = |get: fn(Vec3) -> f64| pick(pick(get(a), get(b)), get(c));
            Vec3::new(one(|p| p.x), one(|p| p.y), one(|p| p.z))
        };
        triangles.push(([a, b, c], of(f64::min), of(f64::max)));
    }
    triangles.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    (0..triangles.len()).any(|i| {
        let (one, low, high) = &triangles[i];
        let near = triangles[i + 1..].iter().take_while(|other| other.1.x <= high.x);
        let mut near = near.filter(|(_, l, h)| l.y <= high.y && low.y <= h.y && l.z <= high.z && low.z <= h.z);
        near.any(|(other, ..)| (0..3).any(|k| pierces(one, k, other) || pierces(other, k, one)))
    })
}

/// In millimetres: facets lie up to `DISTANCE` beside their faces.
const APART: f64 = 2.0 * DISTANCE;

/// Does side `k` of one triangle go through the inside of the other one, farther from its plane and sides
/// than the facets of two round faces can stand through each other?
fn pierces(one: &[Vec3; 3], k: usize, other: &[Vec3; 3]) -> bool {
    let (p, q) = (one[k], one[(k + 1) % 3]);
    let [a, b, c] = *other;
    let Some(normal) = (b - a).cross(c - a).unit() else { return false };
    let [above, below] = [p, q].map(|end| (end - a).dot(normal));
    if above * below >= 0.0 || above.abs().min(below.abs()) <= APART {
        return false;
    }
    let at = p + (q - p) * (above / (above - below));
    let inside = |from: Vec3, to: Vec3| normal.cross(to - from).dot(at - from) > APART * (to - from).length();
    inside(a, b) && inside(b, c) && inside(c, a)
}

/// The volume between the facets, below 0 when they look inwards.
fn enclosed(mesh: &Mesh) -> f64 {
    let Some(base) = mesh.points.first() else { return 0.0 };
    let part = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - *base);
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(part).sum()
}

fn turned(mut mesh: Mesh) -> Mesh {
    mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    mesh
}
