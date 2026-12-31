// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A drawing is open to its user: whatever stands in it, a curve that is no curve is refused.

use crate::{BAD, add, refused, v};
use geom::{Curve, Segment, Spline};
use sketch::{CurveKind, Drawing, area_of_face, areas, areas_together, chain, paths};
use std::sync::Arc;

/// A drawing with one curve through the points, which is whatever `kind` makes of their numbers.
fn one(places: &[[f64; 3]], kind: impl Fn(Vec<u32>) -> CurveKind) -> Drawing {
    let mut drawing = Drawing::default();
    let points = places.iter().map(|&[x, y, z]| drawing.point(v(x, y, z))).collect();
    add(&mut drawing, kind(points));
    drawing
}

const FOUR: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [5.0, 5.0, 0.0], [10.0, 0.0, 0.0], [15.0, 3.0, 0.0]];

fn control(places: &[[f64; 3]], degree: usize) -> Drawing {
    one(places, |points| CurveKind::Control { points, degree, closed: false })
}

fn exact(spline: Spline, start: f64, end: f64) -> Drawing {
    let curve = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    one(&FOUR[..2], |points| CurveKind::Exact { curve: curve.clone(), start: points[0], end: points[1] })
}

fn spline(knots: &[f64], weights: &[f64]) -> Spline {
    let points = vec![v(0.0, 0.0, 0.0), v(5.0, 0.0, 0.0)];
    Spline { degree: 1, knots: knots.to_vec(), points, weights: weights.to_vec() }
}

fn ellipse(major: f64, minor: f64) -> Drawing {
    one(&FOUR[..1], |points| CurveKind::Ellipse { centre: points[0], major: v(major, 0.0, 0.0), minor, ends: None })
}

#[test]
fn table() {
    let many: Vec<[f64; 3]> = (0..80).map(|i| [i as f64, (i % 3) as f64, 0.0]).collect();
    let line = |end: f64| {
        let curve =
            Segment { curve: Curve::Line { origin: v(0.0, 0.0, 0.0), direction: v(1.0, 0.0, 0.0) }, start: 0.0, end };
        one(&FOUR[..2], |p| CurveKind::Exact { curve: curve.clone(), start: p[0], end: p[1] })
    };
    let weighted = |weights: &[f64]| exact(spline(&[0.0, 0.0, 1.0, 1.0], weights), 0.0, 1.0);
    let knotted = |knots: &[f64]| exact(spline(knots, &[]), 0.0, 1.0);
    let mut table = vec![
        ("degree 0", control(&FOUR, 0), "degree"),
        ("degree above the points", control(&FOUR, 4), "degree"),
        ("degree 64", control(&many, 64), "degree"),
        ("degree without end", control(&FOUR, usize::MAX), "degree"),
        (
            "exact without points",
            exact(Spline { degree: 2, knots: vec![], points: vec![], weights: vec![] }, 0.0, 1.0),
            "points",
        ),
        ("exact with too few knots", knotted(&[0.0, 1.0]), "knots"),
        ("exact with a knot that is none", knotted(&[0.0, 0.0, f64::NAN, f64::NAN]), "knots"),
        ("exact with a weight of 0", weighted(&[0.0, 1.0]), "weight"),
        ("exact with a weight below 0", weighted(&[1.0, -1.0]), "weight"),
        ("exact with one weight", weighted(&[1.0]), "weights"),
        ("exact from nowhere", exact(spline(&[0.0, 0.0, 1.0, 1.0], &[]), f64::NAN, 1.0), "number"),
        ("exact line without end", line(f64::INFINITY), "number"),
        ("ellipse that is a line", ellipse(100.0, 1e-6), "million"),
        ("ellipse thinner than anything", ellipse(5.0, 1e-300), "million"),
        ("ellipse beyond everything", ellipse(5.0, 1e300), "beyond"),
        ("line to a point that is not there", one(&FOUR[..1], |p| CurveKind::Line { start: p[0], end: 99 }), "99"),
    ];
    for bad in BAD {
        let mut places = FOUR;
        places[3][0] = bad;
        table.push(("control point", control(&places, 3), ""));
        table.push((
            "fitted point",
            one(&places, |points| CurveKind::Fitted { points, closed: false, directions: [None, None] }),
            "",
        ));
        table.push(("end of a line", one(&[places[0], places[3]], |p| CurveKind::Line { start: p[0], end: p[1] }), ""));
        table.push(("radius", one(&FOUR[..1], |p| CurveKind::Circle { centre: p[0], radius: bad }), ""));
    }
    for (name, drawing, word) in table {
        refused(name, drawing.segment(0), word);
        refused(name, areas(&drawing), word);
        refused(name, areas_together(&drawing, &[0]), word);
        refused(name, chain(&drawing, 0, true), word);
        refused(name, paths(&drawing, &[0]), word);
    }
}

#[test]
fn numbers_that_do_not_exist() {
    let drawing = control(&FOUR, 3);
    refused("segment", drawing.segment(1), "no curve 1");
    refused("chain", chain(&drawing, 7, false), "no curve 7");
    refused("paths", paths(&drawing, &[0, 9]), "no curve 9");
    refused("paths twice", paths(&drawing, &[0, 0]), "twice");
    refused("together", areas_together(&drawing, &[5]), "no area 5");
    assert!(paths(&drawing, &[]).unwrap().is_empty());
    assert!(areas(&Drawing::default()).unwrap().is_empty());
}

/// A face that a body does not have, and tables of shapes that do not belong to it.
#[test]
fn faces_that_are_not_there() {
    let square = crate::square();
    let area = areas(&square).unwrap().remove(0);
    let mut shapes = body::Shapes::default();
    let place = geom::Frame::WORLD;
    let step = feature::Extrude { place, borders: &area.borders, start: 0.0, end: 3.0, taper: [0.0; 2], solid: true };
    let solid = feature::extrude(&mut shapes, &step).unwrap();
    let parts = body::topology(&shapes, &solid).unwrap();
    refused("face 99", area_of_face(&shapes, &parts, 99), "no face 99");
    refused("face without end", area_of_face(&shapes, &parts, u32::MAX), "no face");
    refused("other shapes", area_of_face(&body::Shapes::default(), &parts, 0), "flat");
    // Curves that are written into a drawing by hand are checked when they are used, not before.
    let mut traced = Drawing::default();
    traced.trace(&[]);
    assert!(traced.curves.is_empty());
}

/// An edge that is no edge, a plane that is no plane, and light that has no direction.
#[test]
fn projecting() {
    let place = geom::Frame::WORLD;
    let straight = Curve::Line { origin: v(0.0, 0.0, 0.0), direction: v(0.0, 0.0, 1.0) };
    let edge = |start: f64, end: f64| Segment { curve: straight.clone(), start, end };
    assert!(sketch::project(&place, &edge(0.0, 1.0)).is_ok());
    for bad in BAD {
        refused("end", sketch::project(&place, &edge(0.0, bad)), "");
        refused("start", sketch::project(&place, &edge(bad, 1.0)), "");
        refused("edge in space", sketch::include(&place, &edge(0.0, bad)), "");
        let far = geom::Frame { origin: v(bad, 0.0, 0.0), ..place };
        refused("plane", sketch::project(&far, &edge(0.0, 1.0)), "");
        refused("point", sketch::project_point(&place, v(0.0, bad, 0.0), body::Look::Along(-place.z)), "");
        refused("lamp", sketch::project_along(&place, &edge(0.0, 1.0), body::Look::From(v(0.0, 0.0, bad))), "");
        let steep = geom::Frame { x: place.y, y: place.z, z: place.x, ..place };
        refused("line of a plane", sketch::cut_plane(&place, &steep, bad), "");
    }
    let none = body::Look::Along(v(0.0, 0.0, 0.0));
    refused("no light", sketch::project_along(&place, &edge(0.0, 1.0), none), "no length");
}
