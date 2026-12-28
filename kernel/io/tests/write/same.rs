// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether two models are the same shapes, whatever the numbers of their edges and corners are.

use geom::{Curve, Frame, Segment, Surface};
use io::exact::{Body, Face, Loop, Model, Side};
use num::Vec3;

/// Millimetres that writing and reading may move a point. The digits of a file are exact; what is left is the rounding
/// of unit vectors and of the places where edges end.
const CLOSE: f64 = 1e-9;

/// The first difference.
pub fn same(a: &Model, b: &Model) -> Result<(), String> {
    if a.roots != b.roots || a.products.len() != b.products.len() {
        return Err(format!("{:?} of {} products, {:?} of {}", a.roots, a.products.len(), b.roots, b.products.len()));
    }
    for (a, b) in a.products.iter().zip(&b.products) {
        if a.name != b.name || a.bodies.len() != b.bodies.len() || a.parts.len() != b.parts.len() {
            return Err(format!("{} is not {}", a.name, b.name));
        }
        for (one, other) in a.parts.iter().zip(&b.parts) {
            let (p, q) = (one.place, other.place);
            let far = [p.x - q.x, p.y - q.y, p.z - q.z, p.origin - q.origin];
            if (&one.name, one.product) != (&other.name, other.product) || far.iter().any(|v| v.length() > CLOSE) {
                return Err(format!("{}: {one:?} is not {other:?}", a.name));
            }
        }
        for (one, other) in a.bodies.iter().zip(&b.bodies) {
            same_body(one, other).map_err(|what| format!("{}/{}: {what}", a.name, one.name))?;
        }
    }
    Ok(())
}

fn same_body(a: &Body, b: &Body) -> Result<(), String> {
    if (&a.name, &a.color, a.solid, &a.shells) != (&b.name, &b.color, b.solid, &b.shells) {
        return Err("name, color or shells differ".into());
    }
    // A face without a border gets a corner in the file
    let whole = a.faces.iter().filter(|face| face.loops.is_empty()).count();
    if (a.edges.len(), a.corners.len() + whole) != (b.edges.len(), b.corners.len()) {
        let count = |body: &Body| format!("{} edges and {} corners", body.edges.len(), body.corners.len());
        return Err(format!("{}, {}", count(a), count(b)));
    }
    if (a.gap - b.gap).abs() > CLOSE {
        return Err(format!("the gap was {}, and is {}", a.gap, b.gap));
    }
    for (i, (one, other)) in a.faces.iter().zip(&b.faces).enumerate() {
        same_face([a, b], one, other).map_err(|what| format!("face {i}: {what}"))?;
    }
    Ok(())
}

fn same_face([a, b]: [&Body; 2], one: &Face, other: &Face) -> Result<(), String> {
    if (&one.name, &one.color, one.flipped) != (&other.name, &other.color, other.flipped) {
        return Err("name, color or direction differ".into());
    }
    if !same_surface(&one.surface, &other.surface) {
        return Err(format!("{:?} is not {:?}", one.surface, other.surface));
    }
    // A face without a border is written with a corner
    if one.loops.is_empty() && matches!(other.loops[..], [Loop::Corner(_)]) {
        return Ok(());
    }
    if one.loops.len() != other.loops.len() {
        return Err(format!("{} borders, {}", one.loops.len(), other.loops.len()));
    }
    for borders in one.loops.iter().zip(&other.loops) {
        let equal = match borders {
            (Loop::Corner(p), Loop::Corner(q)) => (a.corners[*p as usize] - b.corners[*q as usize]).length() <= CLOSE,
            (Loop::Edges(p), Loop::Edges(q)) => {
                p.len() == q.len() && p.iter().zip(q).all(|(p, q)| same_side([a, b], p, q))
            }
            _ => false,
        };
        if !equal {
            return Err(format!("{borders:?} are not the same"));
        }
    }
    Ok(())
}

fn same_side([a, b]: [&Body; 2], one: &Side, other: &Side) -> bool {
    let seen = |body: &Body, side: &Side| {
        let edge = &body.edges[side.edge as usize];
        let Segment { curve, start, end } = &edge.curve;
        let corners = [edge.start, edge.end].map(|corner| body.corners[corner as usize]);
        // At the ends, and between them
        let on = [0.0, 0.3, 0.6, 1.0].map(|part| curve.point(start + (end - start) * part));
        ([corners[0], on[0], on[1], on[2], on[3], corners[1]], (kind(curve), side.forward, start < end))
    };
    let ((p, kind), (q, other)) = (seen(a, one), seen(b, other));
    kind == other && p.iter().zip(&q).all(|(p, q)| (*p - *q).length() <= CLOSE)
}

fn kind(curve: &Curve) -> u8 {
    match curve {
        Curve::Line { .. } => 0,
        Curve::Circle { .. } => 1,
        Curve::Ellipse { .. } => 2,
        Curve::Spline(_) => 3,
    }
}

fn same_surface(a: &Surface, b: &Surface) -> bool {
    let frames = |a: &Frame, b: &Frame| {
        [a.origin - b.origin, a.x - b.x, a.y - b.y, a.z - b.z].iter().all(|v| v.length() <= CLOSE)
    };
    match (a, b) {
        (Surface::Plane { frame: a }, Surface::Plane { frame: b }) => frames(a, b),
        (Surface::Cylinder { frame: a, radius: p }, Surface::Cylinder { frame: b, radius: q }) => {
            frames(a, b) && p == q
        }
        (Surface::Sphere { frame: a, radius: p }, Surface::Sphere { frame: b, radius: q }) => frames(a, b) && p == q,
        (Surface::Torus { frame: a, major, minor }, Surface::Torus { frame: b, major: p, minor: q }) => {
            frames(a, b) && major == p && minor == q
        }
        // A cone can be written in several ways: the places on it count
        (Surface::Cone { .. }, Surface::Cone { .. }) => (0..12).all(|i| {
            let p = a.point(f64::from(i) * 0.5, f64::from(i % 5));
            b.nearest(p).distance <= CLOSE
        }),
        (Surface::Spline(a), Surface::Spline(b)) => a == b,
        _ => false,
    }
}

/// The volume of a body whose faces are all flat, from its corners.
pub fn flat_volume(body: &Body) -> f64 {
    let mut six = 0.0;
    for face in &body.faces {
        let Surface::Plane { frame } = &face.surface else { panic!("a face that is not flat") };
        let out = if face.flipped { -frame.z } else { frame.z };
        let mut area = Vec3::ZERO;
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let edge = &body.edges[side.edge as usize];
                let ends = [edge.start, edge.end].map(|corner| body.corners[corner as usize] - frame.origin);
                let [a, b] = if side.forward { ends } else { [ends[1], ends[0]] };
                area = area + a.cross(b);
            }
        }
        six += area.dot(out) * frame.origin.dot(out);
    }
    six / 6.0
}
