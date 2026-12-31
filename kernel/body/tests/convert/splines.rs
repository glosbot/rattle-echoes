// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces as splines, as Bezier patches, and back.

use crate::bodies::{all, one, same};
use body::convert::{self, Division, beziers, divided, recognised, splines};
use body::faces;
use body::{Shapes, measure, topology};
use geom::{Curve, SplineSurface, Surface};
use num::{Fault, Vec3};
use std::sync::Arc;

fn spline(surface: &Surface) -> &SplineSurface {
    let Surface::Spline(spline) = surface else { panic!("no spline surface") };
    spline
}

fn kind(surface: &Surface) -> &'static str {
    match surface {
        Surface::Plane { .. } => "plane",
        Surface::Cylinder { .. } => "cylinder",
        Surface::Cone { .. } => "cone",
        Surface::Sphere { .. } => "sphere",
        Surface::Torus { .. } => "torus",
        Surface::Spline(_) => "spline",
    }
}

#[test]
fn every_body_as_splines_and_back() {
    for (name, shapes, body) in all() {
        let old = convert::exact(&shapes, &body).unwrap();
        let from: Vec<u32> = (0..old.faces.len() as u32).collect();
        let new = splines(&old).unwrap();
        assert!(new.faces.iter().all(|face| kind(&face.surface) == "spline"), "{name}");
        assert!(new.edges.iter().all(|edge| matches!(edge.curve.curve, Curve::Spline(_))), "{name}");
        same(&format!("{name} as splines"), (&shapes, &body), &new, &from);
        let back = recognised(&new, 1e-6).unwrap();
        assert_eq!(back.faces.len(), old.faces.len(), "{name}");
        assert!(back.faces.iter().chain(&back.edges).all(|(_, gap)| *gap < 1e-8), "{name}: {:?}", back.faces);
        for (one, two) in old.faces.iter().zip(&back.body.faces) {
            assert_eq!(kind(&one.surface), kind(&two.surface), "{name}");
        }
        same(&format!("{name} and back"), (&shapes, &body), &back.body, &from);
    }
}

#[test]
fn every_body_as_bezier_patches() {
    for (name, shapes, body) in all() {
        let new = beziers(&convert::exact(&shapes, &body).unwrap()).unwrap();
        for face in &new.body.faces {
            let own = spline(&face.surface);
            assert_eq!(own.points.len(), (own.degree_u + 1) * (own.degree_v + 1), "{name}: not one patch");
        }
        same(&format!("{name} as patches"), (&shapes, &body), &new.body, &new.from);
    }
}

#[test]
fn as_many_patches_as_quarters() {
    // An exact arc of degree 2 with positive weights reaches less than half a turn; here each covers a quarter
    for (name, count) in [("rod", 2 + 4), ("ball", 4 * 2), ("ring", 4 * 4), ("block", 6)] {
        let (shapes, body) = one(name);
        let new = beziers(&convert::exact(&shapes, &body).unwrap()).unwrap();
        assert_eq!(new.body.faces.len(), count, "{name}");
    }
}

#[test]
fn patches_around_one_axis_meet_in_their_corners() {
    let (shapes, body) = one("bobbin");
    let new = beziers(&convert::exact(&shapes, &body).unwrap()).unwrap().body;
    // Two discs, and four patches for each quarter of a turn and each of the round faces
    assert_eq!(new.faces.len(), 2 + 4 * 6, "{}", new.faces.len());
    let least = new.edges.iter().map(|edge| edge.curve.length()).fold(f64::INFINITY, f64::min);
    assert!(least > 1.0, "an edge of {least} mm");
}

#[test]
fn recognised_parts_grow_together_again() {
    // A body in Bezier patches from another program: with its shapes known, neighbours on one surface are one face
    for name in ["rod", "stump", "post on a block", "ring with a flat side"] {
        let (shapes, body) = one(name);
        let old = convert::exact(&shapes, &body).unwrap();
        let known = recognised(&beziers(&old).unwrap().body, 1e-6).unwrap();
        let mut table = Shapes::default();
        let whole = faces::body(&mut table, &known.body).unwrap();
        let found = topology(&table, &whole).unwrap();
        assert_eq!(found.faces.len(), old.faces.len(), "{name}");
        let (a, b) = (measure(&shapes, &body).unwrap(), measure(&table, &whole).unwrap());
        assert!((a.volume - b.volume).abs() < 1e-6 * a.volume, "{name}");
    }
}

#[test]
fn a_dent_is_no_plane() {
    let (shapes, body) = one("block");
    let mut new = splines(&convert::exact(&shapes, &body).unwrap()).unwrap();
    // The top gets a dent of about 0.03 mm in its middle, with its borders where they were
    let own = spline(&new.faces[0].surface).raised(2, 2);
    let (rows, columns) = (own.count_u(), own.count_v());
    let mut points = own.points.clone();
    let normal = own.normal(own.domain_u().0, own.domain_v().0).unwrap();
    points[(rows / 2) * columns + columns / 2] = points[(rows / 2) * columns + columns / 2] - normal * 0.12;
    new.faces[0].surface = Surface::Spline(Arc::new(SplineSurface { points, ..own }));
    let strict = recognised(&new, 0.01).unwrap();
    assert_eq!(strict.faces.len(), 5);
    assert_eq!(kind(&strict.body.faces[0].surface), "spline");
    // Allowed 0.05 mm it is flat, and the report tells how far off
    let loose = recognised(&new, 0.05).unwrap();
    assert_eq!(loose.faces.len(), 6);
    assert!((loose.faces[0].1 - 0.03).abs() < 0.0151, "{:?}", loose.faces);
}

#[test]
fn splines_can_be_divided() {
    for name in ["rod", "cone", "ball with bore", "half a ring"] {
        let (shapes, body) = one(name);
        let new = splines(&convert::exact(&shapes, &body).unwrap()).unwrap();
        for kind in [Division::Angle(1.0), Division::Area(40.0), Division::Parts([2, 3]), Division::Closed(2)] {
            let parts = divided(&new, kind).unwrap();
            same(&format!("{name} as splines, {kind:?}"), (&shapes, &body), &parts.body, &parts.from);
        }
    }
}

#[test]
fn a_fold_is_a_kink() {
    // A wall over a line with one bend of 90 degrees and one of 0.05 degrees
    let small = 0.05f64.to_radians();
    let line = geom::Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 2.0, 3.0, 3.0],
        points: vec![
            Vec3::ZERO,
            Vec3::X * 10.0,
            Vec3::new(10.0, 10.0, 0.0),
            Vec3::new(10.0 - 10.0 * small.sin(), 10.0 + 10.0 * small.cos(), 0.0),
        ],
        weights: Vec::new(),
    };
    let wall = SplineSurface::extruded(&line, Vec3::Z * 4.0);
    let mut sheet = whole(wall);
    for (angle, count) in [(1e-4, 3), (0.01, 2), (2.0, 1)] {
        let parts = divided(&sheet, Division::Kink(angle)).unwrap();
        assert_eq!(parts.body.faces.len(), count, "{angle}");
    }
    assert_eq!(divided(&sheet, Division::Knots).unwrap().body.faces.len(), 3);
    // An angle is held at the kinks, too
    assert_eq!(divided(&sheet, Division::Angle(0.5)).unwrap().body.faces.len(), 2);
    sheet.faces[0].flipped = true;
    for border in &mut sheet.faces[0].loops {
        let body::exact::Loop::Edges(sides) = border else { continue };
        sides.reverse();
        sides.iter_mut().for_each(|side| side.forward = !side.forward);
    }
    assert_eq!(divided(&sheet, Division::Kink(0.01)).unwrap().body.faces.len(), 2);
}

#[test]
fn divided_faces_are_united_again() {
    for (name, shapes, body) in all() {
        let old = convert::exact(&shapes, &body).unwrap();
        let parts = divided(&old, Division::Parts([3, 2])).unwrap().body;
        assert!(parts.faces.len() > old.faces.len());
        let back = convert::united(&parts).unwrap();
        assert_eq!((back.faces.len(), back.edges.len()), (old.faces.len(), old.edges.len()), "{name}");
        same(&format!("{name} united"), (&shapes, &body), &back, &(0..old.faces.len() as u32).collect::<Vec<_>>());
    }
}

/// A whole spline surface as a surface body.
fn whole(surface: SplineSurface) -> body::exact::Body {
    use body::exact::{Body, Edge, Face, Loop, Shell, Side};
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let own = Surface::Spline(Arc::new(surface));
    let corners = vec![own.point(u.0, v.0), own.point(u.1, v.0), own.point(u.1, v.1), own.point(u.0, v.1)];
    let edge = |curve, start, end| Edge { curve, start, end };
    let edges = vec![
        edge(own.line_at_v(v.0, u).unwrap(), 0, 1),
        edge(own.line_at_u(u.1, v), 1, 2),
        edge(own.line_at_v(v.1, u).unwrap(), 3, 2),
        edge(own.line_at_u(u.0, v), 0, 3),
    ];
    let side = |edge, forward| Side { edge, forward };
    let loops = vec![Loop::Edges(vec![side(0, true), side(1, true), side(2, false), side(3, false)])];
    let face = Face { name: String::new(), color: None, surface: own, flipped: false, loops };
    let shells = vec![Shell { closed: false, faces: vec![0] }];
    Body { shells, faces: vec![face], edges, corners, ..Body::default() }
}

#[test]
fn wrong_input() {
    let (shapes, body) = one("rod");
    let old = convert::exact(&shapes, &body).unwrap();
    for within in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(recognised(&old, within).unwrap_err().fault, Fault::Refused);
    }
    // Nothing to be recognised, nothing changed
    let known = recognised(&old, 1e-6).unwrap();
    assert!(known.faces.is_empty() && known.edges.is_empty());
    assert_eq!(known.body, old);
}
