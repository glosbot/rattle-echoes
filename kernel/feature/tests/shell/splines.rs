// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline faces: extruded ones, whose skins have areas by formula, and lofted ones, whose walls are measured.

use super::parts::{Part, circle, close, line, outline, rounded, v};
use super::{Near, face, hollow, refused};
use body::Shapes;
use body::measure::{Place, Tree};
use feature::{Loft, Radius, Rounding, Section, fillet, loft};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// A closed smooth outline with a wavy radius, as large as 20 mm, that turns left and right.
fn blob() -> Spline {
    let points: Vec<Vec3> = (0..24)
        .map(|i| {
            let angle = TAU * i as f64 / 24.0;
            let radius = 18.0 + 2.0 * (3.0 * angle).cos();
            v(radius * angle.cos(), radius * angle.sin(), 0.0)
        })
        .collect();
    Spline::through_closed(&points).unwrap()
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(spline.into()), start, end }
}

/// The area in a closed smooth curve and its length, summed over many small steps.
fn inside_of(spline: &Spline) -> (f64, f64) {
    let (start, end) = spline.domain();
    let (count, mut area, mut length) = (20_000, 0.0, 0.0);
    for i in 0..count {
        let t = start + (end - start) * (i as f64 + 0.5) / count as f64;
        let [point, way, _] = spline.derivatives(t);
        area += point.cross(way).z / 2.0;
        length += way.length();
    }
    let step = (end - start) / count as f64;
    (area * step, length * step)
}

#[test]
fn a_can_with_a_wavy_wall() {
    let spline = blob();
    let (area, length) = inside_of(&spline);
    let part = Part::prism(&[outline(vec![whole(spline)])], 0.0, 30.0);
    close(part.volume(), area * 30.0);
    let top = face(&part, 0.0, 0.0, 30.0);
    // The area in the curve t beside a closed smooth one is A - t L + t² π
    let beside = |t: f64| area - t * length + t * t * PI;
    let cup = hollow(&part, &[top], 2.0, 0.0);
    close(cup.volume(), area * 30.0 - beside(2.0) * 28.0);
    let cup = hollow(&part, &[top], 0.0, 2.0);
    close(cup.volume(), beside(-2.0) * 32.0 - area * 30.0);
    let cup = hollow(&part, &[top], 1.0, 0.5);
    close(cup.volume(), beside(-0.5) * 30.5 - beside(1.0) * 29.0);
}

/// A block 30 wide, 20 high and about 25 deep, whose back is a wave.
fn wave() -> (Spline, Part) {
    let points: Vec<Vec3> =
        (0..=10).map(|i| v(30.0 - 3.0 * i as f64, 25.0 + (i as f64 * 0.8).sin() * 1.5, 0.0)).collect();
    let spline = Spline::through(&points, None, None).unwrap();
    let (first, last) = (points[0], points[10]);
    let border = outline(vec![
        line(v(0.0, 0.0, 0.0), v(30.0, 0.0, 0.0)),
        line(v(30.0, 0.0, 0.0), first),
        whole(spline.clone()),
        line(last, v(0.0, 0.0, 0.0)),
    ]);
    (spline, Part::prism(&[border], 0.0, 20.0))
}

/// The area under the wave from x = `low` to `high` and above y = `floor`.
fn under(spline: &Spline, floor: f64, low: f64, high: f64) -> f64 {
    let (start, end) = spline.domain();
    let at = |x: f64| {
        let (mut a, mut b) = (start, end);
        for _ in 0..60 {
            let middle = 0.5 * (a + b);
            if spline.point(middle).x > x { a = middle } else { b = middle }
        }
        spline.point(a).y - floor
    };
    let count = 4000;
    (0..count).map(|i| at(low + (high - low) * (i as f64 + 0.5) / count as f64)).sum::<f64>() * (high - low)
        / count as f64
}

#[test]
fn an_opening_with_a_wave() {
    let (spline, part) = wave();
    let whole = under(&spline, 0.0, 0.0, 30.0);
    close(part.volume(), whole * 20.0);
    // The middle of its parameters lies 0.02 mm beside x = 15
    let middle = spline.point(0.5 * (spline.domain().0 + spline.domain().1));
    let back = face(&part, middle.x, middle.y, 10.0);
    let tray = hollow(&part, &[back], 2.0, 0.0);
    close(tray.volume(), whole * 20.0 - under(&spline, 2.0, 2.0, 28.0) * 16.0);
}

/// A circle at the height 0 and one 6 mm beside it at the height 20.
fn slanted() -> Part {
    let rings = [circle(0.0, 0.0, 10.0), circle(0.0, 0.0, 10.0)];
    lofted(&[(0.0, 0.0, &rings[0]), (6.0, 20.0, &rings[1])])
}

/// A loft through outlines, each with its x and its height.
fn lofted(sections: &[(f64, f64, &Border)]) -> Part {
    let mut shapes = Shapes::default();
    let sections: Vec<Section> = sections
        .iter()
        .map(|(x, height, border)| Section {
            place: Frame { origin: v(*x, 0.0, *height), ..Frame::WORLD },
            borders: std::slice::from_ref(*border),
        })
        .collect();
    let body =
        loft(&mut shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
            .unwrap();
    Part::new(shapes, body)
}

#[test]
fn a_slanted_pipe_goes_on_beyond_its_ends() {
    // Across its direction (6, 0, 20) it is an ellipse, 10 and 10 cos(slant) wide; a level cut through its skins is
    // 1 / cos(slant) times as large as one across. On one side of each end the inner skin needs more than there was
    let cos = 20.0 / 436f64.sqrt();
    let (count, mut length) = (10_000, 0.0);
    for i in 0..count {
        let angle = TAU * (i as f64 + 0.5) / count as f64;
        length += (10.0 * cos * angle.cos()).hypot(10.0 * angle.sin()) * TAU / count as f64;
    }
    let level = |t: f64| (PI * 100.0 * cos - t * length + t * t * PI) / cos;
    let part = slanted();
    close(part.volume(), level(0.0) * 20.0);
    let ends = [face(&part, 0.0, 0.0, 0.0), face(&part, 6.0, 0.0, 20.0)];
    close(hollow(&part, &ends, 1.5, 0.0).volume(), (level(0.0) - level(1.5)) * 20.0);
    close(hollow(&part, &ends, 0.0, 1.5).volume(), (level(-1.5) - level(0.0)) * 20.0);
    close(hollow(&part, &ends[1..], 1.5, 0.0).volume(), level(0.0) * 20.0 - level(1.5) * 18.5);
}

/// Goes from places all over the outside straight into the wall: a hundredth before its thickness there is still
/// material, a hundredth behind it is not. `counts` leaves out places at which the way leads to another wall.
fn is_thick(before: &Part, after: &Part, thickness: f64, counts: impl Fn(Vec3) -> bool) {
    let tree = Tree::new(&after.body.mesh).unwrap();
    let mesh = &before.body.mesh;
    let (mut looked, mut near) = (0, Near::default());
    for (corners, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = corners.map(|corner| mesh.points[corner as usize]);
        let middle = (a + b + c) / 3.0;
        if !counts(middle) {
            continue;
        }
        let number = *surface;
        let surface = &before.shapes.surfaces[number as usize];
        let foot = near.foot(number, surface, middle, 0.01);
        let out = (b - a).cross(c - a).unit().unwrap();
        let normal = surface.normal(foot.u, foot.v).unwrap();
        let normal = if normal.dot(out) < 0.0 { -normal } else { normal };
        let place = surface.point(foot.u, foot.v);
        assert_eq!(tree.place(place - normal * (thickness - 0.01), 0.0), Some(Place::Inside), "near {place:?}");
        assert_eq!(tree.place(place - normal * (thickness + 0.01), 0.0), Some(Place::Outside), "near {place:?}");
        looked += 1;
    }
    assert!(looked > 500, "{looked}");
}

/// Four soft sides that lean inwards more and more towards the top, which is rounded with 4 mm.
fn loaf() -> Part {
    let rings = [rounded(60.0, 40.0, 12.0), rounded(56.0, 36.0, 11.0), rounded(44.0, 26.0, 8.0)];
    let mut part = lofted(&[(0.0, 0.0, &rings[0]), (0.0, 14.0, &rings[1]), (0.0, 24.0, &rings[2])]);
    let top = part.edges(|p| (p.z - 24.0).abs() < 1e-6);
    // Not with `Part::round`, which searches a whole spline surface for each of some 100 000 places
    let rounding = Rounding { edges: top, radius: Radius::Constant(4.0), smooth: false };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true).unwrap();
    Part::new(part.shapes, body)
}

#[test]
fn a_loaf_open_at_the_bottom() {
    let part = loaf();
    let bottom = face(&part, 0.0, 0.0, 0.0);
    let shell = hollow(&part, &[bottom], 1.5, 0.0);
    is_thick(&part, &shell, 1.5, |place| place.z > 2.0);
    // The cavity ends 1.5 mm below the top, and it is open below
    let tree = Tree::new(&shell.body.mesh).unwrap();
    for (height, place) in [(-0.1, Place::Outside), (0.1, Place::Outside), (22.4, Place::Outside)] {
        assert_eq!(tree.place(v(0.0, 0.0, height), 0.0), Some(place));
    }
    assert_eq!(tree.place(v(0.0, 0.0, 22.6), 0.0), Some(Place::Inside));
}

#[test]
fn a_wall_thicker_than_a_bend_names_the_spline() {
    // The outline of `blob` bends most sharply at its three noses. At 20 mm, with r'' = -18:
    // the radius is (r² + r'²)^1.5 / (r² + 2 r'² - r r'') = 8000 / (400 + 360) = 10.5
    let part = Part::prism(&[outline(vec![whole(blob())])], 0.0, 40.0);
    let top = face(&part, 0.0, 0.0, 40.0);
    hollow(&part, &[top], 9.0, 0.0);
    let text = refused(&part, &[top], 11.0, 0.0);
    assert!(text.contains("a spline surface") && text.contains("vanishes") && text.contains("radius 10."), "{text}");
}

/// The same places in the same order, on a curve that runs the other way.
fn turned(edge: &Segment) -> Segment {
    let (start, end) = (-edge.start, -edge.end);
    match edge.curve.clone() {
        Curve::Line { origin, direction } => {
            Segment { curve: Curve::Line { origin, direction: -direction }, start, end }
        }
        Curve::Spline(spline) => {
            let (first, last) = spline.domain();
            let there = |t: f64| first + last - t;
            Segment { curve: Curve::Spline(spline.reversed().into()), start: there(edge.start), end: there(edge.end) }
        }
        _ => panic!("only lines and splines"),
    }
}

#[test]
fn an_open_side_whose_edges_run_against_their_curves() {
    // Between the parabola y = x² / 40 and the lines x = 0 and y = 10, 30 mm high, with walls of 1 mm
    let [a, b, c] = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(20.0, 10.0, 0.0)];
    let bow = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points: vec![a, b, c], weights: vec![] };
    let corner = v(0.0, 10.0, 0.0);
    let mut part = Part::prism(&[outline(vec![whole(bow), line(c, corner), line(corner, a)])], 0.0, 30.0);
    let below = |x: f64| x * x * x / 120.0;
    let end = 360.0f64.sqrt();
    let hole = (9.0 * (end - 1.0) - below(end) + below(1.0)) * 28.0;
    let side = face(&part, 10.0, 2.5, 15.0);
    for _ in 0..2 {
        close(hollow(&part, &[side], 1.0, 0.0).volume(), (200.0 - below(20.0)) * 30.0 - hole);
        for edge in &mut part.topology.edges {
            let other = turned(&edge.curve);
            for (one, two) in [(edge.curve.start, other.start), (edge.curve.end, other.end)] {
                assert!((edge.curve.curve.point(one) - other.curve.point(two)).length() < 1e-9);
            }
            assert!((other.end - other.start) * (edge.curve.end - edge.curve.start) < 0.0);
            edge.curve = other;
        }
    }
}
