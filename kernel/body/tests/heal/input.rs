// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What cannot be repaired is refused, and the error says what and where.

use crate::good::*;
use crate::harm::{apart, ring};
use body::Shapes;
use body::exact::Body;
use body::heal::{Limits, heal, look};
use geom::{Curve, Surface};
use num::Fault;

fn refused(body: &Body, words: &str) {
    let mut shapes = Shapes::default();
    let error = heal(&mut shapes, body, &limits(0.01)).unwrap_err();
    assert!(error.text.contains(words), "{error}");
    assert!(!matches!(error.fault, Fault::Broken | Fault::Missing), "{error}");
}

#[test]
fn limits_that_are_none() {
    let good = block();
    let car = limits(0.01);
    for wrong in [
        Limits { gap: -1.0, ..car },
        Limits { edge: f64::NAN, ..car },
        Limits { width: f64::INFINITY, ..car },
        Limits { reach: 0.0, ..car },
        Limits { reach: f64::NAN, ..car },
        Limits { kink: -0.1, ..car },
        Limits { near: -0.1, ..car },
    ] {
        let mut shapes = Shapes::default();
        assert_eq!(heal(&mut shapes, &good, &wrong).unwrap_err().fault, Fault::Argument);
        assert_eq!(look(&good, &wrong).unwrap_err().fault, Fault::Argument);
    }
}

#[test]
fn numbers_that_are_none() {
    refused(&Body::default(), "no faces");
    let good = block();
    let mut broken = good.clone();
    broken.corners[3].y = f64::NAN;
    refused(&broken, "corner 3");
    let mut broken = good.clone();
    broken.edges[2].curve.end = f64::INFINITY;
    refused(&broken, "edge 2");
    let mut broken = good.clone();
    broken.edges[4].start = 99;
    refused(&broken, "edge 4 names a corner");
    let mut broken = good.clone();
    ring(&mut broken, 1, 0)[0].edge = 99;
    refused(&broken, "face 1: it names an edge");
    // Half of a millimetre behind the end of a spline there is no curve
    let mut broken = wave();
    let spline = broken.edges.iter().position(|edge| matches!(edge.curve.curve, Curve::Spline(_))).unwrap();
    broken.edges[spline].curve.end += 0.5;
    refused(&broken, &format!("edge {spline}: it goes on beyond the end"));
    let mut broken = good;
    if let Surface::Plane { frame } = &mut broken.faces[5].surface {
        frame.x.x = f64::NAN;
    }
    refused(&broken, "face 5");
}

/// Two sides are missing beside each other on every face, so nobody has them.
#[test]
fn an_outline_that_nobody_closes() {
    let mut broken = prism(&[v(0.0, 0.0, 0.0), v(9.0, 0.0, 0.0), v(0.0, 9.0, 0.0)], 5.0);
    broken.faces.truncate(1);
    broken.shells[0].faces.truncate(1);
    ring(&mut broken, 0, 0).pop();
    refused(&broken, "is open by");
}

/// A cylinder with a circle at one end only.
#[test]
fn a_round_face_with_one_border() {
    let good = pin();
    let face = good.faces.iter().position(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap();
    let mut broken = apart(&good);
    let sides = ring(&mut broken, face, 0).clone();
    let round = |edge: u32, body: &Body| matches!(body.edges[edge as usize].curve.curve, Curve::Circle { .. });
    let ends: Vec<_> = sides.into_iter().filter(|side| round(side.edge, &broken)).collect();
    let first = broken.edges[ends[0].edge as usize].curve.start_point().z;
    let kept =
        ends.into_iter().filter(|side| broken.edges[side.edge as usize].curve.start_point().z == first).collect();
    *ring(&mut broken, face, 0) = kept;
    refused(&broken, "border on one side only");
}

/// Small enough for all of it to vanish.
#[test]
fn a_body_that_is_too_small() {
    let points = [v(0.0, 0.0, 0.0), v(0.004, 0.0, 0.0), v(0.0, 0.004, 0.0)];
    refused(&prism(&points, 0.004), "nothing is left");
}

/// Faces that have nothing to do with each other are single sheets, not an error.
#[test]
fn loose_faces() {
    let mut broken = prism(&[v(0.0, 0.0, 0.0), v(9.0, 0.0, 0.0), v(0.0, 9.0, 0.0)], 5.0);
    broken.faces.truncate(2);
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken, &limits(0.01)).unwrap();
    assert_eq!(healed.parts.len(), 2);
    assert!(healed.parts.iter().all(|part| !part.faces.solid));
}
