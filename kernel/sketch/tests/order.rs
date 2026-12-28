// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The numbers of the areas in a sketch. Where a test speaks of Fusion's files, its expectation was read from them.

use num::Vec3;
use sketch::{Area, Curve, CurveKind, Drawing, areas, in_known_order};
use std::collections::BTreeSet;
use std::f64::consts::PI;

fn draw(drawing: &mut Drawing, kind: CurveKind) {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
}

fn circle(drawing: &mut Drawing, x: f64, y: f64, radius: f64) {
    let centre = drawing.point(Vec3::new(x, y, 0.0));
    draw(drawing, CurveKind::Circle { centre, radius });
}

/// Four lines with corners of their own, counter-clockwise from the corner at the lower left.
fn rectangle(drawing: &mut Drawing, [left, below, right, above]: [f64; 4]) {
    let corners = [[left, below], [right, below], [right, above], [left, above]];
    let points = corners.map(|[x, y]| drawing.point(Vec3::new(x, y, 0.0)));
    for i in 0..4 {
        draw(drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % 4] });
    }
}

fn rectangles(all: &[[f64; 4]]) -> Vec<Area> {
    let mut drawing = Drawing::default();
    all.iter().for_each(|&one| rectangle(&mut drawing, one));
    areas(&drawing).unwrap()
}

/// The centres in tenths of a millimetre, in the order of the list.
fn centres(areas: &[Area]) -> Vec<[i64; 2]> {
    areas.iter().map(|area| [area.centre.x, area.centre.y].map(|x| (x * 10.0).round() as i64)).collect()
}

/// How many borders each area has, and its size.
fn sizes(areas: &[Area]) -> Vec<(usize, f64)> {
    areas.iter().map(|area| (area.borders.len(), (area.size * 1e6).round() / 1e6)).collect()
}

fn round(size: f64) -> f64 {
    (size * 1e6).round() / 1e6
}

/// Whether Fusion's files show the place of every area in the list.
fn is_known(areas: &[Area]) -> bool {
    let all: BTreeSet<usize> = (0..areas.len()).collect();
    (0..areas.len()).all(|area| in_known_order(areas, area) == all)
}

/// Nine squares, one column after the other from below, numbered as Fusion numbers them.
#[test]
fn squares_that_touch_are_numbered_from_the_inside() {
    let square = |i: u8| {
        let (x, y) = (f64::from(i / 3) - 1.5, f64::from(i % 3) - 1.5);
        [x, y, x + 1.0, y + 1.0]
    };
    let found = rectangles(&(0..9).map(square).collect::<Vec<_>>());
    let seen = [[0, 0], [0, 10], [-10, 10], [-10, 0], [-10, -10], [0, -10], [10, -10], [10, 0], [10, 10]];
    assert_eq!(centres(&found), seen);
    assert!(is_known(&found));
}

/// Three circles around one point. For Fusion, too, the first area with two borders is the outer ring. It is larger than
/// the inner one, and in which order the circles were drawn makes no difference.
#[test]
fn the_outer_ring_comes_before_the_inner_one() {
    for radii in [[20.0, 16.0, 17.0], [17.0, 16.0, 20.0]] {
        let mut drawing = Drawing::default();
        radii.iter().for_each(|&radius| circle(&mut drawing, 0.0, 0.0, radius));
        let found = areas(&drawing).unwrap();
        let ring = |outer: f64, inner: f64| round(PI * (outer * outer - inner * inner));
        assert_eq!(sizes(&found), [(2, ring(20.0, 17.0)), (2, ring(17.0, 16.0)), (1, ring(16.0, 0.0))]);
        assert!(is_known(&found));
    }
}

/// For Fusion, too, the hole of a plate is area 0.
#[test]
fn a_hole_comes_before_its_plate() {
    let mut drawing = Drawing::default();
    rectangle(&mut drawing, [-50.0, -25.0, 50.0, 25.0]);
    circle(&mut drawing, 25.0, 0.0, 5.0);
    let found = areas(&drawing).unwrap();
    assert_eq!(sizes(&found), [(1, round(25.0 * PI)), (2, round(5000.0 - 25.0 * PI))]);
    assert!(is_known(&found));
}

/// No file shows how areas that do not touch are listed.
#[test]
fn areas_apart_go_from_small_to_large() {
    let apart = [[0.0, 0.0, 3.0, 1.0], [4.0, 0.0, 5.0, 1.0], [6.0, 0.0, 8.0, 1.0], [9.0, 0.0, 10.0, 1.0]];
    let found = rectangles(&apart);
    assert_eq!(centres(&found), [[45, 5], [95, 5], [70, 5], [15, 5]]);
    assert_eq!(in_known_order(&found, 2), BTreeSet::from([2]));
}

/// The walk begins in the plate and has to choose a hole, which no file shows. That the plate comes last is known.
#[test]
fn the_plate_comes_after_all_its_holes() {
    let mut drawing = Drawing::default();
    for (x, radius) in [(10.0, 2.0), (30.0, 4.0), (20.0, 3.0)] {
        circle(&mut drawing, x, 10.0, radius);
    }
    rectangle(&mut drawing, [0.0, 0.0, 40.0, 20.0]);
    let found = areas(&drawing).unwrap();
    assert_eq!(found[3].borders.len(), 4);
    assert_eq!(in_known_order(&found, 1), BTreeSet::from([1, 3]));
    assert_eq!(in_known_order(&found, 3), BTreeSet::from([0, 1, 2, 3]));
}

/// One edge of the large area has two neighbours. Clockwise from outside comes the upper one, and the lower one is
/// reached from there.
#[test]
fn an_edge_can_have_several_neighbours() {
    let found = rectangles(&[[0.0, 0.0, 4.0, 2.0], [4.0, 0.0, 5.0, 1.0], [4.0, 1.0, 5.0, 2.0]]);
    assert_eq!(centres(&found), [[45, 5], [45, 15], [20, 10]]);
}

#[test]
fn a_number_without_an_area_has_no_order() {
    assert_eq!(in_known_order(&rectangles(&[[0.0, 0.0, 1.0, 1.0]]), 1), BTreeSet::new());
}
