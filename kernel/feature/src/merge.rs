// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Several faces become one free surface.

mod border;
mod joined;
mod lay;
mod net;
mod old;
mod side;

use crate::checks::known;
use crate::moved::store;
use body::exact::{self, Loop, Side};
use body::faces::{Kept, body_with};
use body::{Body, Border, Shapes, Topology, lines, topology, uncrossed};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::sync::Arc;

/// So near, in millimetres, one of the surfaces has to lie to all the faces so that it can take the place of them all.
const SAME: f64 = 1e-6;

/// One spline surface in place of faces that hang together, nowhere further from them than `tolerance`, in millimetres.
/// Gives the body and the largest distance between the old faces and the new one, measured in both directions.
///
/// The edges around the group stay the same curves, also where they have corners, and the other faces keep their triangles.
/// Within the tolerance the surface is as smooth as it can be, so a larger one gives a rounder surface: ten narrow flats
/// become a round one, and the edge between two faces that meet at an angle is rounded off. When one of the old surfaces
/// already runs through all the faces, that one is taken, and the distance is 0 up to rounding.
///
/// A group with one border is laid out on a rectangle; its corners become those with nearly right angles. One with two
/// borders of similar length becomes a ring, and one with a round border, like the top of a knob, a cap whose lines all
/// run to a point in its middle. Other borders are holes: the surface goes on over them, and they lie on it
/// within 0.0005 mm.
///
/// Refused: faces that do not hang together over edges, and a tolerance that does not suffice; the error says which
/// distance it takes. `missing`: a skin without a border, one with a handle, a border that touches itself, and faces that
/// would have to fold on a rectangle or a ring. An argument error: numbers of faces that do not exist or come twice,
/// fewer than two faces, a tolerance that is not above 0.
pub fn merge_faces(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    tolerance: f64,
) -> Result<(Body, f64)> {
    known(shapes, Some(body), Some(topology))?;
    check(topology, faces, tolerance)?;
    let border = border::Border::new(topology, faces)?;
    let old = old::Faces::new(shapes, body, topology, faces)?;
    let (surface, flipped, distance, pole) = match same(shapes, topology, faces, &old) {
        Some((surface, distance)) if distance <= tolerance => (surface.0, surface.1, distance, None),
        _ => {
            let found = lay::lay(topology, &border, &old, tolerance)?;
            (Surface::Spline(Arc::new(found.surface)), false, found.distance, found.pole)
        }
    };
    drop(old);
    let mut table = shapes.clone();
    let result = replaced(&mut table, body, topology, faces, &border, (surface, flipped, pole))?;
    uncrossed(&table, &result)?;
    *shapes = table;
    Ok((result, distance))
}

fn check(topology: &Topology, faces: &[u32], tolerance: f64) -> Result<()> {
    if !(tolerance > 0.0 && tolerance.is_finite()) {
        return Err(Error::argument(format!("a tolerance of {tolerance} mm; it must be above 0")));
    }
    if let Some(face) = faces.iter().find(|face| topology.faces.len() <= **face as usize) {
        return Err(Error::argument(format!("face {face} does not exist; the body has {}", topology.faces.len())));
    }
    if faces.iter().collect::<BTreeSet<_>>().len() < faces.len() {
        return Err(Error::argument("a face is named twice"));
    }
    if faces.len() < 2 {
        return Err(Error::argument("it takes two faces or more to make one out of them"));
    }
    Ok(())
}

/// The surface of one of the faces, when the others lie on it as well, with "the front lies against its normal", and how far
/// they lie from it.
fn same(shapes: &Shapes, topology: &Topology, faces: &[u32], old: &old::Faces) -> Option<((Surface, bool), f64)> {
    let places = old.places((old.area().sqrt() / 30.0).max(1e-3));
    let own: Vec<&Surface> =
        faces.iter().map(|face| &shapes.surfaces[topology.faces[*face as usize].surface as usize]).collect();
    let joined = joined::joined(&own).map(|spline| Surface::Spline(Arc::new(spline)));
    joined.iter().chain(own).find_map(|surface| {
        let ground = crate::ground::Ground::new(surface);
        let mut most = 0.0f64;
        for p in &places {
            most = most.max(ground.nearest(*p, None).distance.abs());
            if most > SAME {
                return None;
            }
        }
        // All of them have to look to the same side
        let against = |t: usize| {
            let p = old.mesh.triangles[t].iter().fold(Vec3::ZERO, |sum, i| sum + old.mesh.points[*i as usize]) / 3.0;
            let foot = ground.nearest(p, None);
            let normal = surface.normal(foot.u, foot.v);
            normal.map(|n| n.dot(old.front(t)) < 0.0)
        };
        let sides: Vec<bool> = (0..old.mesh.triangles.len()).filter_map(against).collect();
        let flipped = *sides.first()?;
        sides.iter().all(|side| *side == flipped).then(|| ((surface.clone(), flipped), most))
    })
}

/// The body with one face in place of the group.
fn replaced(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    group: &[u32],
    border: &border::Border,
    (surface, flipped, pole): (Surface, bool, Option<Vec3>),
) -> Result<Body> {
    let mut whole = exact::Body { solid: body.solid, corners: topology.corners.clone(), ..exact::Body::default() };
    for edge in &topology.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            // A closed curve has a corner where it begins
            whole.corners.push(edge.curve.start_point());
            [whole.corners.len() as u32 - 1; 2]
        });
        whole.edges.push(exact::Edge { curve: edge.curve.clone(), start, end });
    }
    let mut kept: Vec<Option<&[u32]>> = Vec::new();
    for (number, face) in topology.faces.iter().enumerate() {
        if group.contains(&(number as u32)) {
            continue;
        }
        let side = |&(edge, back): &(u32, bool)| Side { edge, forward: !back };
        let loops = face.loops.iter().map(|own| Loop::Edges(own.edges.iter().map(side).collect()));
        let mut loops: Vec<Loop> = loops.collect();
        let surface = shapes.surfaces[face.surface as usize].clone();
        if let Some(tip) = tip_inside(&surface, body, topology, number) {
            whole.corners.push(tip);
            loops.push(Loop::Corner(whole.corners.len() as u32 - 1));
        }
        whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: face.reversed, loops });
        kept.push(Some(&face.triangles));
    }
    let side = |&(edge, forward): &border::Walk| Side { edge, forward };
    let mut loops: Vec<Loop> = border.loops.iter().map(|own| Loop::Edges(own.iter().map(side).collect())).collect();
    if let Some(pole) = pole {
        whole.corners.push(pole);
        loops.push(Loop::Corner(whole.corners.len() as u32 - 1));
    }
    whole.faces.push(exact::Face { name: String::new(), color: None, surface: surface.clone(), flipped, loops });
    kept.push(None);
    let lines = lines(shapes, body, topology)?;
    if lines.is_none() {
        kept.clear();
    }
    // The edges are the old ones, whatever the surfaces would make of them
    let number = shapes.number(surface);
    for (edge, _) in border.loops.iter().flatten() {
        let edge = &topology.edges[*edge as usize];
        let other = edge.faces.iter().find(|face| !group.contains(face));
        let other = other.map_or(number, |face| topology.faces[*face as usize].surface);
        let surfaces = [number.min(other), number.max(other)];
        store(shapes, Border { surfaces, curve: edge.curve.clone() });
    }
    let result =
        body_with(shapes, &whole, &Kept { mesh: &body.mesh, lines: &lines.unwrap_or_default(), faces: &kept })?;
    check_edges(shapes, &result, topology, border)?;
    Ok(result)
}

/// The tip of a cone inside of a face, which no edge says.
fn tip_inside(surface: &Surface, body: &Body, topology: &Topology, face: usize) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else { return None };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    let near = |p: Vec3| (p - tip).length() < 1e-5;
    let face = &topology.faces[face];
    let mut corners = face.triangles.iter().flat_map(|&t| body.mesh.triangles[t as usize]);
    let inside = corners.any(|corner| near(body.mesh.points[corner as usize]));
    let mut edges = face.loops.iter().flat_map(|own| &own.edges);
    let on_border = edges.any(|(edge, _)| {
        let curve = &topology.edges[*edge as usize].curve;
        near(curve.start_point()) || near(curve.end_point())
    });
    (inside && !on_border).then_some(tip)
}

/// Makes sure that the edges around the group are found again as they were.
fn check_edges(shapes: &Shapes, body: &Body, before: &Topology, border: &border::Border) -> Result<()> {
    let after = topology(shapes, body)?;
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) * 0.5);
    for (edge, _) in border.loops.iter().flatten() {
        let old = &before.edges[*edge as usize].curve;
        for p in [old.start_point(), middle(old), old.end_point()] {
            let is_there = |curve: &Segment| (curve.curve.point(curve.nearest(p)) - p).length() <= 1e-4;
            if !after.edges.iter().any(|edge| is_there(&edge.curve)) {
                return Err(Error::broken(format!("the edge at {} was lost beside the new face", border::place(p))));
            }
        }
    }
    Ok(())
}
