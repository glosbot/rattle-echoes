// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines with ellipses and splines. The expected areas come from formulas.

use crate::outlines::*;
use crate::sound::fits;
use body::{Body, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, Surface};
use num::{Fault, Vec2, Vec3};
use sketch::Border;
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A Bézier curve.
fn bow(points: &[Vec3]) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let spline = Spline { degree, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

fn oval(centre: Vec3, major: f64, minor: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Ellipse { frame: Frame { origin: centre, ..Frame::WORLD }, major, minor }, start, end }
}

/// A closed loop of parabolas like the outline of a letter: they meet halfway between the points that pull them.
fn blob(pulls: &[Vec3]) -> Border {
    let half = |i: usize| (pulls[i % pulls.len()] + pulls[(i + 1) % pulls.len()]) / 2.0;
    border((0..pulls.len()).map(|i| bow(&[half(i), pulls[(i + 1) % pulls.len()], half(i + 1)])).collect())
}

/// The area inside `blob`: that of the polygon through the ends, and two thirds of the triangle at each parabola.
fn blob_area(pulls: &[Vec3]) -> f64 {
    let cross = |a: Vec3, b: Vec3| (a.x * b.y - a.y * b.x) / 2.0;
    let count = pulls.len();
    let half = |i: usize| (pulls[i % count] + pulls[(i + 1) % count]) / 2.0;
    let part = |i: usize| {
        let (a, pull, b) = (half(i), pulls[(i + 1) % count], half(i + 1));
        cross(a, b) + 2.0 / 3.0 * cross(pull - a, b - a)
    };
    (0..count).map(part).sum()
}

fn around(centre: Vec3, count: usize, radii: [f64; 2]) -> Vec<Vec3> {
    let point = |i: usize| {
        let angle = TAU * i as f64 / count as f64;
        centre + v(angle.cos(), angle.sin()) * radii[i % 2]
    };
    (0..count).map(point).collect()
}

fn length(borders: &[Border]) -> f64 {
    borders.iter().flatten().map(|(_, piece)| piece.length()).sum()
}

fn smooth_faces(shapes: &Shapes, body: &Body) -> usize {
    let used: BTreeSet<u32> = body.mesh.surfaces.iter().copied().collect();
    used.iter().filter(|i| matches!(shapes.surfaces[**i as usize], Surface::Spline(_))).count()
}

/// Checks a prism of a known area, and that its walls are spline surfaces.
fn prism(place: Frame, borders: &[Border], area: f64, curves: usize) -> Body {
    let mut shapes = Shapes::default();
    let body = push(&mut shapes, place, borders, -1.0, 2.5).unwrap();
    fits(&shapes, &body);
    assert_eq!(smooth_faces(&shapes, &body), curves);
    let found = size(&body.mesh);
    near(found.volume, 3.5 * area, 3.5 * length(borders) * DISTANCE);
    // The walls and both ends. Facets are shorter than their curve by far less than this.
    near(found.area, 3.5 * length(borders) + 2.0 * area, 2.0 * length(borders) * DISTANCE + 0.01);
    body
}

#[test]
fn ellipses() {
    let mut random = Random(71);
    let whole = |start: f64, end: f64| border(vec![oval(v(3.0, -2.0), 8.0, 3.0, start, end)]);
    for place in [Frame::WORLD, random.frame(), random.frame()] {
        prism(place, &[whole(0.0, TAU)], 24.0 * PI, 1);
        // The start of a closed curve says nothing about it.
        prism(place, &[whole(1.0, 1.0 + TAU)], 24.0 * PI, 1);
        let half = border(vec![oval(v(0.0, 0.0), 8.0, 3.0, 0.0, PI), line(v(-8.0, 0.0), v(8.0, 0.0))]);
        prism(place, &[half], 12.0 * PI, 1);
        let hole = reversed(&whole(0.0, TAU));
        prism(place, &[rectangle(v(-20.0, -20.0), v(20.0, 20.0)), hole], 1600.0 - 24.0 * PI, 1);
    }
}

#[test]
fn splines() {
    let mut random = Random(72);
    for place in [Frame::WORLD, random.frame(), random.frame()] {
        // Two thirds of the triangle that the parabola touches, and a cubic: 9/20 and more of its square.
        let arch = border(vec![bow(&[v(10.0, 0.0), v(5.0, 10.0), v(0.0, 0.0)]), line(v(0.0, 0.0), v(10.0, 0.0))]);
        prism(place, &[arch], 100.0 / 3.0, 1);
        let points = [v(4.0, 0.0), v(4.0, 4.0), v(0.0, 4.0), v(0.0, 0.0)];
        prism(place, &[border(vec![bow(&points), line(v(0.0, 0.0), v(4.0, 0.0))])], 9.6, 1);
        // A letter with a hole.
        let (outer, inner) = (around(v(0.0, 0.0), 10, [9.0, 6.0]), around(v(1.0, 0.0), 6, [2.0, 3.0]));
        let area = blob_area(&outer) - blob_area(&inner);
        prism(place, &[blob(&outer), reversed(&blob(&inner))], area, 16);
    }
}

/// One closed spline with a corner where it starts.
#[test]
fn a_closed_spline() {
    // The area inside a closed cubic Bézier curve that starts and ends at 0 is 3/20 of the cross product of its other
    // two points.
    let drop = border(vec![bow(&[v(0.0, 0.0), v(12.0, -3.0), v(6.0, 12.0), v(0.0, 0.0)])]);
    prism(Frame::WORLD, std::slice::from_ref(&drop), 0.15 * (144.0 + 18.0), 1);
    let plate = rectangle(v(-5.0, -5.0), v(15.0, 15.0));
    prism(Frame::WORLD, &[plate, reversed(&drop)], 400.0 - 24.3, 1);
}

/// A letter and the hole that it leaves have the same points and the same surfaces.
#[test]
fn an_inlay_fits() {
    let mut shapes = Shapes::default();
    let place = Random(73).frame();
    let letter = blob(&around(v(0.0, 0.0), 8, [9.0, 5.0]));
    let sheet = rectangle(v(-20.0, -20.0), v(20.0, 20.0));
    let inlay = push(&mut shapes, place, std::slice::from_ref(&letter), 0.0, 3.0).unwrap();
    let count = shapes.surfaces.len();
    let hole = push(&mut shapes, place, &[sheet, reversed(&letter)], 0.0, 3.0).unwrap();
    assert_eq!(shapes.surfaces.len(), count + 4);
    let places = |body: &Body| -> BTreeSet<[u64; 3]> {
        body.mesh.points.iter().map(|p| [p.x, p.y, p.z].map(f64::to_bits)).collect()
    };
    let (own, around) = (places(&inlay), places(&hole));
    assert!(own.is_subset(&around));
    assert_eq!(around.len(), own.len() + 8);
}

/// A wall far thinner than the distance that facets may usually have.
#[test]
fn thin_walls_between_splines() {
    for gap in [0.05, 0.004, 0.0002] {
        let pull = [v(0.0, 0.0), v(4.0, 6.0), v(9.0, -5.0), v(12.0, 2.0)];
        let above: Vec<Vec3> = pull.iter().rev().map(|p| *p + v(0.0, gap)).collect();
        let (a, b) = (bow(&pull), bow(&above));
        let ends = [line(a.end_point(), b.start_point()), line(b.end_point(), a.start_point())];
        let [first, second] = ends;
        let wall = border(vec![a, first, b, second]);
        let mut shapes = Shapes::default();
        let body = push(&mut shapes, Frame::WORLD, &[wall], 0.0, 1.0).unwrap();
        fits(&shapes, &body);
        // Both sides have the same shape, so their facets take away as much on one side as they add on the other.
        near(volume(&body), 12.0 * gap, 1e-3 * gap);
    }
}

/// Curves that leave a corner in the same direction. Facets of 0.001 mm would cross there.
#[test]
fn a_corner_without_an_angle() {
    // y = a x² from 0 to 10, as a Bézier curve.
    let curve = |a: f64| bow(&[v(0.0, 0.0), v(5.0, 0.0), v(10.0, 100.0 * a)]);
    for (low, high) in [(0.1, 0.11), (0.1, 0.1003), (0.0, 0.1)] {
        let below = if low == 0.0 { line(v(0.0, 0.0), v(10.0, 0.0)) } else { curve(low) };
        let above = curve(high).reversed();
        let side = line(below.end_point(), above.start_point());
        let mut shapes = Shapes::default();
        let body = push(&mut shapes, Frame::WORLD, &[border(vec![below, side, above])], 0.0, 2.0).unwrap();
        fits(&shapes, &body);
        near(volume(&body), 2.0 * (high - low) * 1000.0 / 3.0, 0.05);
    }
}

/// Where a spline goes on into a line without a corner, the edge between them is stored.
#[test]
fn smooth_joins_are_stored() {
    let slope = bow(&[v(4.0, 0.0), v(8.0, 0.0), v(8.0, 4.0)]);
    let outline = border(vec![
        line(v(0.0, 0.0), v(4.0, 0.0)),
        slope,
        line(v(8.0, 4.0), v(8.0, 9.0)),
        line(v(8.0, 9.0), v(0.0, 9.0)),
        line(v(0.0, 9.0), v(0.0, 0.0)),
    ]);
    let mut shapes = Shapes::default();
    let body = push(&mut shapes, Frame::WORLD, &[outline], 0.0, 2.0).unwrap();
    fits(&shapes, &body);
    assert_eq!(shapes.borders.len(), 2);
    for border in &shapes.borders {
        near(border.curve.length(), 2.0, 1e-12);
    }
    // The parabola cuts a third off the triangle of 8 mm² in its corner.
    near(volume(&body), 2.0 * (72.0 - 8.0 / 3.0), 0.05);
}

#[test]
fn curves_that_cross_are_refused() {
    let pulls = [v(0.0, 0.0), v(8.0, 8.0), v(8.0, 0.0), v(0.0, 8.0)];
    let plate = rectangle(v(0.0, 0.0), v(10.0, 10.0));
    let outside = reversed(&border(vec![oval(v(9.0, 5.0), 2.0, 1.0, 0.0, TAU)]));
    for borders in [vec![blob(&pulls)], vec![plate, outside]] {
        let mut shapes = Shapes::default();
        assert_eq!(push(&mut shapes, Frame::WORLD, &borders, 0.0, 1.0).unwrap_err().fault, Fault::Refused);
        assert!(shapes.surfaces.is_empty());
    }
}

/// The points stand in the same places whichever way a curve is walked.
#[test]
fn the_direction_changes_nothing() {
    let hole = |start: f64, end: f64| border(vec![oval(v(0.0, 0.0), 8.0, 3.0, start, end)]);
    let sheet = rectangle(v(-20.0, -20.0), v(20.0, 20.0));
    let points = |borders: &[Border]| -> BTreeSet<[u64; 2]> {
        let body = push(&mut Shapes::default(), Frame::WORLD, borders, 0.0, 1.0).unwrap();
        level(&body, 0.0).iter().map(|p: &Vec2| [p.x.to_bits(), p.y.to_bits()]).collect()
    };
    let own = points(&[hole(0.0, TAU)]);
    assert!(own.is_subset(&points(&[sheet, hole(TAU, 0.0)])));
}
