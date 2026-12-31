// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Several stored borders between the same two faces: each stays an edge of its own, however gently one goes on into the
//! next.

use body::exact::{self, Loop, Side};
use body::faces::body;
use body::{Border, Shapes, topology};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::Vec3;
use std::sync::Arc;

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// A flat face and a free wall on it, which meet along two lines that bend by `bend` in the middle.
fn edges_between(bend: f64) -> usize {
    let v = Vec3::new;
    let (s, c) = bend.sin_cos();
    let foot = [v(-10.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(10.0 * c, 10.0 * s, 0.0)];
    let points = foot.iter().flat_map(|p| [*p, *p + v(0.0, 2.0, 8.0)]).collect();
    let wall = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points,
        weights: Vec::new(),
    };
    let up = v(0.0, 2.0, 8.0);
    let corners = vec![
        foot[0],
        foot[1],
        foot[2],
        foot[2] + up,
        foot[1] + up,
        foot[0] + up,
        v(10.0, -9.0, 0.0),
        v(-10.0, -9.0, 0.0),
    ];
    let ends = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (2, 6), (6, 7), (7, 0)];
    let edge =
        |(a, b): (usize, usize)| exact::Edge { curve: line(corners[a], corners[b]), start: a as u32, end: b as u32 };
    let edges: Vec<exact::Edge> = ends.into_iter().map(edge).collect();
    let forward = |edge: u32| Side { edge, forward: true };
    let back = |edge: u32| Side { edge, forward: false };
    let face = |surface: Surface, sides: Vec<Side>| exact::Face {
        name: String::new(),
        color: None,
        surface,
        flipped: false,
        loops: vec![Loop::Edges(sides)],
    };
    let faces = vec![
        face(Surface::Plane { frame: Frame::WORLD }, vec![back(1), back(0), back(8), back(7), back(6)]),
        face(Surface::Spline(Arc::new(wall)), (0..6).map(forward).collect()),
    ];
    let mut shapes = Shapes::default();
    let numbers: Vec<u32> = faces.iter().map(|face| shapes.number(face.surface.clone())).collect();
    for own in &edges[..2] {
        shapes.borders.push(Border { surfaces: [numbers[0], numbers[1]], curve: own.curve.clone() });
    }
    let whole = exact::Body { corners, edges, faces, ..exact::Body::default() };
    let sheet = body(&mut shapes, &whole).unwrap();
    let parts = topology(&shapes, &sheet).unwrap();
    let between: Vec<_> = parts.edges.iter().filter(|edge| edge.faces.len() == 2).collect();
    assert!(between.iter().all(|edge| matches!(edge.curve.curve, Curve::Line { .. })), "{between:?}");
    between.len()
}

#[test]
fn they_stay_apart_at_a_small_bend() {
    // Without the stored borders only a bend above half a radian divides an edge
    for bend in [0.1, 0.3, 0.6] {
        assert_eq!(edges_between(bend), 2, "a bend of {bend}");
    }
}
