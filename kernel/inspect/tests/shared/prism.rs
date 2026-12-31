// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A prism as exact faces, for tests that plant faults in it.

use body::exact::{Body as Exact, Edge, Face, Loop, Shell, Side};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    let length = way.length();
    Segment { curve: Curve::Line { origin: a, direction: way / length }, start: 0.0, end: length }
}

/// A prism over a polygon in the xy plane (counter-clockwise), as exact faces: bottom, top, then one side per point.
pub fn prism(corners: &[[f64; 2]], height: f64) -> Exact {
    let n = corners.len() as u32;
    let at = |i: u32, z: f64| Vec3::new(corners[i as usize][0], corners[i as usize][1], z);
    let mut body = Exact { solid: true, ..Exact::default() };
    body.corners = (0..n).map(|i| at(i, 0.0)).chain((0..n).map(|i| at(i, height))).collect();
    let edge = |a: u32, b: u32, corners: &[Vec3]| Edge {
        curve: line(corners[a as usize], corners[b as usize]),
        start: a,
        end: b,
    };
    // Edges: bottom ring 0..n, top ring n..2n, uprights 2n..3n.
    for i in 0..n {
        body.edges.push(edge(i, (i + 1) % n, &body.corners));
    }
    for i in 0..n {
        body.edges.push(edge(n + i, n + (i + 1) % n, &body.corners));
    }
    for i in 0..n {
        body.edges.push(edge(i, n + i, &body.corners));
    }
    let plane = |through: Vec3, normal: Vec3| Surface::Plane { frame: Frame::around(through, normal).unwrap() };
    let face = |surface, walk: Vec<(u32, bool)>| Face {
        name: String::new(),
        color: None,
        surface,
        flipped: false,
        loops: vec![Loop::Edges(walk.into_iter().map(|(edge, forward)| Side { edge, forward }).collect())],
    };
    body.faces.push(face(plane(at(0, 0.0), -Vec3::Z), (0..n).rev().map(|i| (i, false)).collect()));
    body.faces.push(face(plane(at(0, height), Vec3::Z), (0..n).map(|i| (n + i, true)).collect()));
    for i in 0..n {
        let j = (i + 1) % n;
        let along = at(j, 0.0) - at(i, 0.0);
        let normal = Vec3::new(along.y, -along.x, 0.0);
        let walk = vec![(i, true), (2 * n + j, true), (n + i, false), (2 * n + i, false)];
        body.faces.push(face(plane(at(i, 0.0), normal), walk));
    }
    body.shells = vec![Shell { closed: true, faces: (0..body.faces.len() as u32).collect() }];
    body
}
