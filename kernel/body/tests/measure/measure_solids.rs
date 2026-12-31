// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that were cut and joined by `body::cut` and `body::join`. Their points lie on facets, so up to 0.002 mm
//! beside the true edges. Curves, areas and volumes must be exact all the same.

use crate::models::*;
use crate::shapes::*;
use body::{Body, Measure, Shapes, Topology};
use geom::Curve;
use num::{Matrix, Vec3};
use std::f64::consts::PI;

/// Puts two bodies into one design and measures what `work` makes of them.
fn examine(one: Model, two: Model, work: fn(&Shapes, &Body, &Body) -> num::Result<Body>) -> (Measure, Topology) {
    let mut surfaces = one.shapes.surfaces;
    let mut second = two.body;
    second.mesh.surfaces.iter_mut().for_each(|surface| *surface += surfaces.len() as u32);
    surfaces.extend(two.shapes.surfaces);
    let shapes = Shapes { surfaces, borders: Vec::new() };
    let body = work(&shapes, &one.body, &second).unwrap();
    let model = Model { shapes, body };
    (model.measure(), model.topology())
}

fn cut(shapes: &Shapes, one: &Body, two: &Body) -> num::Result<Body> {
    body::cut(shapes, one, &[two])
}

fn join(shapes: &Shapes, one: &Body, two: &Body) -> num::Result<Body> {
    body::join(shapes, &[one, two])
}

fn near_part(have: f64, want: f64, part: f64) {
    assert!((have / want - 1.0).abs() < part, "{have} instead of {want}");
}

/// Turned and moved, so that no edge lies along an axis.
fn skew() -> Matrix {
    Matrix { origin: v(30.0, -20.0, 10.0), ..turn(v(1.0, 2.0, -0.7), 0.9) }
}

#[test]
fn a_drilled_block() {
    let block = box_model(v(-5.0, -5.0, 0.0), v(5.0, 5.0, 4.0)).at(&skew());
    // Not in the middle, and turned a little, so that the facets of the drill meet nothing evenly.
    let drill = round_bar(2.0, -1.0, 5.0).at(&turn(Vec3::Z, 0.1).then(&shift(1.0, 0.5, 0.0)).then(&skew()));
    let (m, t) = examine(block, drill, cut);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [7, 14, 8]);
    near_part(m.volume, 400.0 - 16.0 * PI, 1e-6);
    near_part(m.area, 360.0 - 8.0 * PI + 16.0 * PI, 1e-6);
    let rims: Vec<f64> = t.edges.iter().filter(|edge| edge.corners.is_none()).map(|edge| edge.length).collect();
    assert!(rims.len() == 2 && rims.iter().all(|length| (length - 4.0 * PI).abs() < 1e-8), "{rims:?}");
}

#[test]
fn bars_that_go_through_each_other() {
    // A bar along x with radius 2 through one along z with radius 3: two closed curves, each on both cylinders.
    let (small, large) = (2.0f64, 3.0f64);
    let across = round_bar(small, -8.0, 8.0).at(&turn(Vec3::Y, PI / 2.0).then(&skew()));
    let upright = round_bar(large, -6.0, 6.0).at(&turn(Vec3::Z, 0.05).then(&skew()));
    let (m, t) = examine(upright, across, join);
    // Three pieces of the thin bar less its middle one, three faces of the large bar, two ends of the thin one.
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [7, 6, 0]);
    // What they have in common, in slices across y.
    let half = |a: f64| (large * large - (small * a.sin()).powi(2)).sqrt();
    let common = around(|a| 2.0 * (small * a.cos()).powi(2) * 2.0 * half(a)) / 2.0;
    near_part(m.volume, PI * (large * large * 12.0 + small * small * 16.0) - common, 1e-6);
    let length = around(|a| small.hypot(small * small * a.sin() * a.cos() / half(a)));
    let curves: Vec<f64> =
        t.edges.iter().filter(|edge| matches!(edge.curve.curve, Curve::Spline(_))).map(|edge| edge.length).collect();
    assert!(curves.len() == 2 && curves.iter().all(|have| (have - length).abs() < 1e-5), "{curves:?} not {length}");
}

#[test]
fn a_bar_cut_at_a_slope() {
    let bar = round_bar(2.0, 0.0, 9.0).at(&skew());
    // The knife's lower side goes through (0, 0, 5) and rises with 0.75 along x.
    let slope = 0.75f64;
    let knife = box_model(v(-20.0, -20.0, 0.0), v(20.0, 20.0, 20.0));
    let knife = knife.at(&turn(Vec3::Y, -slope.atan()).then(&shift(0.0, 0.0, 5.0)).then(&skew()));
    let (m, t) = examine(bar, knife, cut);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [3, 2, 0]);
    near_part(m.volume, 20.0 * PI, 1e-6);
    let ellipse = t.edges.iter().find_map(|edge| match &edge.curve.curve {
        Curve::Ellipse { major, minor, .. } => Some([*major, *minor]),
        _ => None,
    });
    let [major, minor] = ellipse.unwrap();
    assert!((major - 2.5).abs() < 1e-8 && (minor - 2.0).abs() < 1e-8, "{major} {minor}");
}

#[test]
fn a_bar_cut_at_two_slopes() {
    // The tool's edge goes through (1, 0, 4) along y. One of its sides rises with 0.75, the other one stands on that.
    let tool = || box_model(v(0.0, -9.0, 0.0), v(20.0, 9.0, 20.0));
    let tool = || tool().at(&turn(Vec3::Y, -0.75f64.atan()).then(&shift(1.0, 0.0, 4.0)).then(&skew()));
    let bar = || round_bar(3.0, 0.0, 10.0).at(&skew());
    // What is left and what was cut away have the same ellipses, seen from the two sides.
    let (left, t) = examine(bar(), tool(), cut);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [4, 4, 2]);
    let (away, u) = examine(bar(), tool(), |shapes, one, two| body::intersect(shapes, one, two));
    assert_eq!([u.faces.len(), u.edges.len(), u.corners.len()], [4, 4, 2]);
    near_part(left.volume + away.volume, 90.0 * PI, 1e-6);
    for t in [t, u] {
        let mut sizes = Vec::new();
        for edge in &t.edges {
            if let Curve::Ellipse { major, minor, .. } = edge.curve.curve {
                assert!((minor - 3.0).abs() < 1e-8);
                sizes.push(major);
            }
        }
        sizes.sort_by(f64::total_cmp);
        assert!(sizes.len() == 2 && (sizes[0] - 3.75).abs() < 1e-8 && (sizes[1] - 5.0).abs() < 1e-8, "{sizes:?}");
    }
}

#[test]
fn a_cone_cut_at_a_slope() {
    // Radius 3 at the bottom, the tip at height 6. The knife goes through (0, 0, 2) and rises with 0.5 along x, so it
    // meets the outline at x = 1.6 and at x = -8/3.
    let slope = 0.5f64;
    let knife = box_model(v(-20.0, -20.0, 0.0), v(20.0, 20.0, 20.0));
    let knife = knife.at(&turn(Vec3::Y, -slope.atan()).then(&shift(0.0, 0.0, 2.0)).then(&skew()));
    let (m, t) = examine(cone(3.0, 0.0, 6.0).at(&skew()), knife, cut);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [3, 2, 0]);
    let wanted = [32.0 / 15.0 * 1.25f64.sqrt(), (64.0f64 / 15.0).sqrt()];
    let found = t.edges.iter().find_map(|edge| match &edge.curve.curve {
        Curve::Ellipse { major, minor, .. } => Some([*major, *minor]),
        _ => None,
    });
    let [major, minor] = found.unwrap();
    assert!((major - wanted[0]).abs() < 1e-8 && (minor - wanted[1]).abs() < 1e-8, "{major} {minor}");
    // What is cut away is a cone on this ellipse, whose tip is 4 / √1.25 above the knife.
    near_part(m.volume, 18.0 * PI - PI * wanted[0] * wanted[1] * 4.0 / 1.25f64.sqrt() / 3.0, 1e-6);
}

#[test]
fn a_notch_across_a_bar() {
    // Straight edges on the round side, and arcs whose ends are corners.
    let bar = round_bar(3.0, 0.0, 10.0).at(&skew());
    let tool = box_model(v(1.0, -9.0, 4.0), v(9.0, 9.0, 6.0)).at(&skew());
    let (m, t) = examine(bar, tool, cut);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [6, 8, 4]);
    // The part of a circle beyond 1 mm from its middle.
    let angle = 2.0 * (1.0f64 / 3.0).acos();
    let segment = 4.5 * (angle - angle.sin());
    near_part(m.volume, 90.0 * PI - 2.0 * segment, 1e-6);
    near_part(m.area, 78.0 * PI + 2.0 * segment - 2.0 * 3.0 * angle + 2.0 * 2.0 * 8f64.sqrt(), 1e-6);
    let mut arcs: Vec<f64> = t.edges.iter().filter(|edge| edge.corners.is_some()).map(|edge| edge.length).collect();
    arcs.sort_by(f64::total_cmp);
    for (have, want) in arcs.iter().zip([2.0, 2.0, 32f64.sqrt(), 32f64.sqrt(), 3.0 * angle, 3.0 * angle]) {
        assert!((have - want).abs() < 1e-8, "{arcs:?}");
    }
}

#[test]
fn equal_bars_across_each_other() {
    let along = |axis: Vec3| round_bar(2.0, -7.0, 7.0).at(&turn(axis, PI / 2.0).then(&skew()));
    let (m, t) = examine(along(Vec3::X), along(Vec3::Y), join);
    // The cross has four arms and four ends; its arms meet in four half ellipses.
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [8, 8, 2]);
    near_part(m.volume, 2.0 * 56.0 * PI - 16.0 * 8.0 / 3.0, 1e-6);
    let mut ellipses = 0;
    for edge in &t.edges {
        if let Curve::Ellipse { major, minor, .. } = edge.curve.curve {
            assert!((major - 8f64.sqrt()).abs() < 1e-8 && (minor - 2.0).abs() < 1e-8, "{major} {minor}");
            ellipses += 1;
        }
    }
    assert_eq!(ellipses, 4);
}

#[test]
fn equal_bars_whose_facets_do_not_fit() {
    // The same cross, but the bars are turned around their own axes. Where the surfaces touch in a point, the facets once
    // made a small bridge between two faces: 7 faces and 4 corners.
    for (radius, own) in
        [(2.0, [0.1, 0.0]), (2.0, [0.01, 0.13]), (0.4, [0.05, 0.2]), (0.4, [0.7, 0.3]), (15.0, [0.03, 0.0])]
    {
        let along = |axis: Vec3, own: f64| {
            let bar = round_bar(radius, -3.5 * radius, 3.5 * radius);
            bar.at(&turn(Vec3::Z, own).then(&turn(axis, PI / 2.0)).then(&skew()))
        };
        let (m, t) = examine(along(Vec3::X, own[0]), along(Vec3::Y, own[1]), join);
        near_part(m.volume, (14.0 * PI - 16.0 / 3.0) * radius.powi(3), 1e-6);
        assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [8, 8, 2], "{radius} {own:?}");
    }
}
