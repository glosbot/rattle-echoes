// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ways to damage the exact faces of a body, as files hold them, and to draw what is wrong.

use crate::draw::{border, together, wires};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    examine,
    file::{self, exact},
    moved,
    repair::{Healed, Kind},
    sketch::Border,
};

/// The faces of a kernel body as a file holds them.
pub(super) fn exact_of(shapes: &Shapes, body: &Body) -> Result<exact::Body> {
    let part = file::Part { name: "part", body, look: None, faces: Vec::new() };
    let (mut bodies, _) =
        file::step::bodies(shapes, &part, &[]).map_err(|error| Error::refused(format!("the faces: {error}")))?;
    if bodies.len() != 1 {
        return Err(Error::broken("the part is not one body"));
    }
    Ok(bodies.remove(0))
}

/// The sides of the loops of a face.
pub(super) fn loops(face: &mut exact::Face) -> impl Iterator<Item = &mut Vec<exact::Side>> {
    face.loops.iter_mut().filter_map(|l| match l {
        exact::Loop::Edges(sides) => Some(sides),
        exact::Loop::Corner(_) => None,
    })
}

/// Every face gets edges and corners of its own, as after a file that forgot who belongs to whom.
pub(super) fn apart(body: &exact::Body) -> exact::Body {
    let mut result = exact::Body { faces: Vec::new(), edges: Vec::new(), corners: Vec::new(), ..body.clone() };
    for face in &body.faces {
        let mut face = face.clone();
        // Old and new numbers
        let (mut edges, mut corners) = (Vec::<[u32; 2]>::new(), Vec::<[u32; 2]>::new());
        for side in loops(&mut face).flatten() {
            if let Some([_, new]) = edges.iter().find(|[old, _]| *old == side.edge) {
                side.edge = *new;
                continue;
            }
            let edge = &body.edges[side.edge as usize];
            let [start, end] = [edge.start, edge.end].map(|corner| {
                if let Some([_, new]) = corners.iter().find(|[old, _]| *old == corner) {
                    return *new;
                }
                result.corners.push(body.corners[corner as usize]);
                corners.push([corner, result.corners.len() as u32 - 1]);
                result.corners.len() as u32 - 1
            });
            result.edges.push(exact::Edge { curve: edge.curve.clone(), start, end });
            edges.push([side.edge, result.edges.len() as u32 - 1]);
            side.edge = result.edges.len() as u32 - 1;
        }
        result.faces.push(face);
    }
    result
}

/// The same place seen from behind: the face looks to the other side, and its loops run the other way.
pub(super) fn turn_face(face: &mut exact::Face) {
    face.flipped = !face.flipped;
    for sides in loops(face) {
        sides.reverse();
        sides.iter_mut().for_each(|side| side.forward = !side.forward);
    }
}

/// One face alone as a surface body, which also shows faces of a body that is refused as a whole.
pub(super) fn face_alone(shapes: &mut Shapes, body: &exact::Body, number: usize) -> Result<Body> {
    let one = exact::Body {
        solid: false,
        shells: vec![exact::Shell { closed: false, faces: vec![0] }],
        faces: vec![body.faces[number].clone()],
        ..body.clone()
    };
    file::faces::body(shapes, &one)
}

/// A point in the middle of a surface body and the side that it looks to: those of its largest triangle.
pub(super) fn looking(body: &Body) -> Result<(Vec3, Vec3)> {
    let sides = body.mesh.triangles.iter().map(|t| {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        ((a + b + c) * (1.0 / 3.0), (b - a).cross(c - a))
    });
    let (place, normal) = sides
        .max_by(|a, b| a.1.length().total_cmp(&b.1.length()))
        .ok_or_else(|| Error::argument("a face without triangles"))?;
    let normal = normal.unit().ok_or_else(|| Error::argument("a face without an area"))?;
    Ok((place, normal))
}

/// A body moved by a way.
pub(super) fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}

/// The curves of the loops of a face, each as its loop walks it.
pub(super) fn outlines(body: &exact::Body, number: usize) -> Vec<Vec<Segment>> {
    let walk = |side: &exact::Side| {
        let curve = &body.edges[side.edge as usize].curve;
        if side.forward { curve.clone() } else { curve.reversed() }
    };
    let loops = body.faces[number].loops.iter().filter_map(|l| match l {
        exact::Loop::Edges(sides) => Some(sides.iter().map(walk).collect()),
        exact::Loop::Corner(_) => None,
    });
    loops.collect()
}

/// The loops of a flat face that looks up, as borders for an extrusion: the outline first, then the holes.
pub(super) fn borders(body: &exact::Body, number: usize) -> Vec<Border> {
    let mut all = outlines(body, number);
    let wide = |ring: &Vec<Segment>| {
        let points: Vec<Vec3> = ring.iter().flat_map(|s| [s.start_point(), s.end_point(), middle(s)]).collect();
        let span = |of: fn(&Vec3) -> f64| {
            points.iter().map(of).fold(f64::MIN, f64::max) - points.iter().map(of).fold(f64::MAX, f64::min)
        };
        span(|p| p.x) * span(|p| p.y)
    };
    all.sort_by(|a, b| wide(b).total_cmp(&wide(a)));
    if body.faces[number].flipped {
        for ring in &mut all {
            ring.reverse();
            ring.iter_mut().for_each(|s| *s = s.reversed());
        }
    }
    all.into_iter().map(border).collect()
}

/// The surfaces of some faces of a body as one part.
pub(super) fn surfaces(faces: &[Body]) -> Result<Option<Body>> {
    if faces.is_empty() { Ok(None) } else { Ok(Some(together(faces)?)) }
}

/// How many faults of a kind were repaired.
pub(super) fn repaired(healed: &Healed, kind: Kind) -> f64 {
    healed.changes.iter().filter(|change| change.finding.kind == kind).count() as f64
}

/// The volume of a solid.
pub(super) fn volume(shapes: &Shapes, body: &Body) -> Result<f64> {
    Ok(examine(shapes, body)?.1?.volume)
}

/// The point halfway along a curve.
pub(super) fn middle(curve: &Segment) -> Vec3 {
    curve.curve.point((curve.start + curve.end) / 2.0)
}

/// How many millimetres a curve goes for one step of its parameter. For circles and lines.
pub(super) fn speed(curve: &Segment) -> f64 {
    match curve.curve {
        Curve::Circle { radius, .. } => radius,
        _ => 1.0,
    }
}

/// A side with its ends cut back, so that the gap shows.
pub(super) fn short(side: &Segment, by: f64) -> Segment {
    let step = (by / speed(side)).min((side.end - side.start).abs() * 0.3) * (side.end - side.start).signum();
    Segment { curve: side.curve.clone(), start: side.start + step, end: side.end - step }
}

/// A curve as a wire, moved by a way.
pub(super) fn shifted_curve(shapes: &mut Shapes, curve: &Segment, by: Vec3, thickness: f64) -> Result<Body> {
    let wire = wires(shapes, [curve], thickness)?;
    shifted(shapes, &wire, by)
}
