// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges and faces that are too small, kinks, borders beyond their surface, and edges that lie beside their faces.

use crate::good::*;
use crate::harm::{apart, edge, ring};
use body::exact::{Body, Shell, Side};
use body::heal::{Kind, heal, look};
use body::{Shapes, measure};
use geom::{Curve, Segment, Spline, SplineSurface, Surface};
use num::Vec3;
use std::sync::Arc;

const PLATE: [Vec3; 4] = [
    Vec3 { x: 0.0, y: 0.0, z: 0.0 },
    Vec3 { x: 40.0, y: 0.0, z: 0.0 },
    Vec3 { x: 40.0, y: 30.0, z: 0.0 },
    Vec3 { x: 0.0, y: 30.0, z: 0.0 },
];

/// A corner of a plate is cut off by 0.004 mm: a face 10 mm high and 0.004 * sqrt 2 wide, with two short edges.
#[test]
fn a_sliver_at_a_corner() {
    let mut points = PLATE.to_vec();
    points.splice(1..2, [v(39.996, 0.0, 0.0), v(40.0, 0.004, 0.0)]);
    let broken = prism(&points, 10.0);
    let found = look(&broken, &limits(0.01)).unwrap();
    let wide = 0.004 * 2f64.sqrt();
    let narrow = found.iter().find(|fault| fault.kind == Kind::NarrowFace).unwrap();
    assert!((narrow.size - wide).abs() < 1e-5, "{narrow}");
    // Two in the sliver, one above and one below, as nothing is shared
    let short: Vec<f64> = found.iter().filter(|f| f.kind == Kind::ShortEdge).map(|f| f.size).collect();
    assert!(short.len() == 4 && short.iter().all(|size| (size - wide).abs() < 1e-9), "{short:?}");
    let healed = back("plate", &broken, &prism_together(&PLATE), 0.01);
    assert!(count(&healed, Kind::ShortEdge) == 4 && count(&healed, Kind::NarrowFace) == 1, "{:?}", healed.changes);
}

/// The same with a corner that is only bent by a hair: a long thin triangle on a side.
#[test]
fn a_long_thin_face() {
    let mut points = PLATE.to_vec();
    // From 40,0 the wall runs to 40.006,15 and back to 40,30
    points.insert(2, v(40.006, 15.0, 0.0));
    let mut broken = prism(&points, 10.0);
    // A cover in the middle of the two walls: the triangle between them and the plane x = 40, once above and once below
    let triangle = [points[1], points[2], points[3]];
    for (z, flipped) in [(0.0, true), (10.0, false)] {
        let up = |p: &Vec3| v(p.x, p.y, z);
        let mut corners: Vec<Vec3> = triangle.iter().map(up).collect();
        let mut rest: Vec<Vec3> = PLATE.iter().map(up).collect();
        if flipped {
            corners.reverse();
            rest.reverse();
        }
        let number = facing(&broken, if flipped { -Vec3::Z } else { Vec3::Z });
        let surface = broken.faces.remove(number).surface;
        add_face(&mut broken, surface.clone(), flipped, &[polygon(&rest)]);
        add_face(&mut broken, surface, flipped, &[polygon(&corners)]);
    }
    let narrow = look(&broken, &limits(0.01)).unwrap().iter().filter(|f| f.kind == Kind::NarrowFace).count();
    assert_eq!(narrow, 2);
    // The walls stay, so one of the edges beside a lost triangle has to bend: 0.006 mm is more than nothing
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken, &limits(0.02)).unwrap();
    assert_eq!(count(&healed, Kind::NarrowFace), 2);
    assert!(healed.left.is_empty(), "{:?}", healed.left);
    let volume = measure(&shapes, &healed.parts[0].body).unwrap().volume;
    assert!((volume - 12_000.0 - 0.5 * 0.006 * 30.0 * 10.0).abs() < 1.0, "{volume}");
}

/// A hole of 0.003 mm in a cover, with a disc in it and without one.
#[test]
fn a_spot() {
    for disc in [true, false] {
        let mut broken = prism_together(&PLATE);
        let top = facing(&broken, Vec3::Z);
        let at = v(12.0, 9.0, 10.0);
        let hole = circle(at, 0.003, true);
        broken.corners.push(hole[0].start_point());
        let corner = broken.corners.len() as u32 - 1;
        let new = edge(&mut broken, hole[0].clone(), corner, corner);
        broken.faces[top].loops.push(body::exact::Loop::Edges(vec![Side { edge: new, forward: true }]));
        if disc {
            let mut face = broken.faces[top].clone();
            face.loops = vec![body::exact::Loop::Edges(vec![Side { edge: new, forward: false }])];
            broken.faces.push(face);
            broken.shells[0].faces.push(6);
        }
        let healed = back("plate", &broken, &prism_together(&PLATE), 0.01);
        assert_eq!(count(&healed, Kind::ShortEdge), 1);
        assert_eq!(count(&healed, Kind::NarrowFace), usize::from(disc));
    }
}

/// A prism whose faces share their edges.
fn prism_together(points: &[Vec3]) -> Body {
    let mut shapes = Shapes::default();
    heal(&mut shapes, &prism(points, 10.0), &limits(0.01)).unwrap().parts.remove(0).faces
}

/// The wall of an angle as one surface of degree 1 with a kink of 90 degrees, and its edges as broken lines.
#[test]
fn a_surface_with_a_kink() {
    let mut broken = prism(&PLATE, 10.0);
    let [_, b, c, d] = PLATE;
    // Instead of the walls at x = 40 and y = 30
    for normal in [Vec3::X, Vec3::Y] {
        let number = facing(&broken, normal);
        broken.faces.remove(number);
    }
    let up = v(0.0, 0.0, 10.0);
    let knots = vec![0.0, 0.0, 1.0, 2.0, 2.0];
    let bent = |by: Vec3| Spline {
        degree: 1,
        knots: knots.clone(),
        points: [b, c, d].map(|p| p + by).to_vec(),
        weights: Vec::new(),
    };
    let surface = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: knots.clone(),
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: [b, c, d].iter().flat_map(|p| [*p, *p + up]).collect(),
        weights: Vec::new(),
    };
    let curve = |by: Vec3, start: f64, end: f64| Segment { curve: Curve::Spline(Arc::new(bent(by))), start, end };
    let outline = vec![curve(Vec3::ZERO, 0.0, 2.0), line(d, d + up), curve(up, 2.0, 0.0), line(b + up, b)];
    add_face(&mut broken, Surface::Spline(Arc::new(surface)), false, &[outline]);
    broken.shells = vec![Shell { closed: true, faces: (0..broken.faces.len() as u32).collect() }];
    let found = look(&broken, &limits(0.01)).unwrap();
    let kinks: Vec<f64> = found.iter().filter(|f| f.kind == Kind::KinkedSurface).map(|f| f.size).collect();
    assert!(kinks.len() == 1 && (kinks[0] - 90.0).abs() < 1e-6, "{found:?}");
    assert_eq!(found.iter().filter(|f| f.kind == Kind::KinkedCurve).count(), 2);
    let healed = back("plate", &broken, &prism_together(&PLATE), 0.01);
    assert!(count(&healed, Kind::KinkedSurface) == 1 && count(&healed, Kind::KinkedCurve) == 2);
}

/// The wavy surface ends 0.05 mm before its face does, on each side in turn and on all of them.
#[test]
fn a_border_beyond_its_surface() {
    let good = wave();
    let number = good.faces.iter().position(|face| matches!(face.surface, Surface::Spline(_))).unwrap();
    let Surface::Spline(whole) = good.faces[number].surface.clone() else { unreachable!() };
    for sides in [1, 2, 4, 8, 15] {
        let mut spline = (*whole).clone();
        let by = |length: f64, (a, b): (f64, f64)| 0.05 / length * (b - a);
        let ends = [spline.domain_u(), spline.domain_v()];
        let long = |axis: usize| {
            let (u, v) = (ends[0].0, ends[1].0);
            let there = spline.derivatives(u, v);
            let way = if axis == 0 { there.u } else { there.v };
            way.length() * (ends[axis].1 - ends[axis].0)
        };
        let steps = [by(long(0), ends[0]), by(long(1), ends[1])];
        if sides & 1 != 0 {
            spline = spline.split_u(ends[0].0 + steps[0]).1;
        }
        if sides & 2 != 0 {
            spline = spline.split_u(ends[0].1 - steps[0]).0;
        }
        if sides & 4 != 0 {
            spline = spline.split_v(ends[1].0 + steps[1]).1;
        }
        if sides & 8 != 0 {
            spline = spline.split_v(ends[1].1 - steps[1]).0;
        }
        let mut broken = good.clone();
        broken.faces[number].surface = Surface::Spline(Arc::new(spline));
        let found = look(&broken, &limits(0.01)).unwrap();
        let out: Vec<f64> = found.iter().filter(|f| f.kind == Kind::Outside).map(|f| f.size).collect();
        assert!(out.len() == 1 && (0.02..0.1).contains(&out[0]), "{sides}: {found:?}");
        let healed = back_near(&format!("wave, sides {sides}"), &broken, &good, 0.1, 1e-7);
        assert_eq!(count(&healed, Kind::Outside), 1, "{:?}", healed.changes);
    }
}

/// The edge between two faces is there once in one of them, and in three pieces in the other one.
#[test]
fn an_edge_in_pieces() {
    let good = block();
    let mut broken = apart(&good);
    let top = facing(&good, Vec3::Z);
    let side = ring(&mut broken, top, 0)[0];
    let old = broken.edges[side.edge as usize].clone();
    let long = old.curve.length();
    let sign = if old.curve.end > old.curve.start { 1.0 } else { -1.0 };
    let at = [0.25, 0.6].map(|share| old.curve.start + sign * long * share);
    let first = broken.corners.len() as u32;
    broken.corners.extend(at.map(|t| old.curve.curve.point(t)));
    let piece = |start: f64, end: f64| Segment { curve: old.curve.curve.clone(), start, end };
    let new = [
        edge(&mut broken, piece(old.curve.start, at[0]), old.start, first),
        edge(&mut broken, piece(at[0], at[1]), first, first + 1),
        edge(&mut broken, piece(at[1], old.curve.end), first + 1, old.end),
    ];
    let mut sides = new.map(|edge| Side { edge, forward: side.forward }).to_vec();
    if !side.forward {
        sides.reverse();
    }
    ring(&mut broken, top, 0).splice(0..1, sides);
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken, &limits(0.01)).unwrap();
    assert!(healed.left.is_empty() && healed.parts[0].faces.solid, "{:?}", healed.left);
    assert_eq!(healed.parts[0].faces.edges.len(), 14);
    assert!((measure(&shapes, &healed.parts[0].body).unwrap().volume - 24_000.0).abs() < 1e-6);
}
