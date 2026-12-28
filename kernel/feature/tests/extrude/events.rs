// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Leaning sides on every kind of curve, and what happens to them on the way: they fold, meet, part and vanish. The
//! volumes are integrals of the area at every height, which is written down for the whole shape: an outline that is
//! round everywhere has the area A + P g + π g² when it moves outwards by g (Steiner).

use crate::corners::volume_of;
use crate::outlines::*;
use crate::sound::{fits, nearly_sound};
use body::{Body, Shapes, pieces};
use feature::{Extrusion, Start, Until, extrusion};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::sync::Arc;

/// Closed in a tip or an edge where nothing is left.
pub fn closing(borders: &[Border], height: f64, angle: f64) -> (Shapes, Result<Body>) {
    let mut shapes = Shapes::default();
    let areas = [borders.to_vec()];
    let step = Extrusion {
        place: Frame::WORLD,
        areas: &areas,
        direction: None,
        start: Start::At(0.0),
        ends: [None, Some(Until::At(height))],
        taper: [0.0, angle],
        single: &[],
        thin: None,
        solid: true,
        closes: true,
    };
    let body = extrusion(&mut shapes, &step);
    (shapes, body)
}

/// The volume between heights where the area has no kink.
pub fn between(area: &dyn Fn(f64) -> f64, stops: &[f64], angle: f64) -> f64 {
    let part = |ends: &[f64]| {
        let from = ends[0];
        volume_of(&|by| area(by + from * angle.tan()), ends[1] - from, angle)
    };
    stops.windows(2).map(part).sum()
}

#[track_caller]
fn is_volume(borders: &[Border], height: f64, angle: f64, expected: f64, part: f64) -> (Shapes, Body) {
    let (shapes, body) = closing(borders, height, angle);
    let body = body.unwrap();
    let found = nearly_sound(&shapes, &body).volume;
    println!("volume {found}, expected {expected}: {:e}", found / expected - 1.0);
    near(found, expected, part * expected);
    (shapes, body)
}

fn ellipse(major: f64, minor: f64) -> Border {
    border(vec![Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major, minor }, start: 0.0, end: TAU }])
}

fn integral(function: impl Fn(f64) -> f64, low: f64, high: f64) -> f64 {
    let count = 2000;
    let at = |i: usize| function(low + (high - low) * i as f64 / count as f64);
    let inner: f64 = (1..count).map(|i| at(i) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    (at(0) + inner + at(count)) * (high - low) / count as f64 / 3.0
}

fn around(major: f64, minor: f64) -> f64 {
    integral(|t| (major * t.sin()).hypot(minor * t.cos()), 0.0, TAU)
}

/// The area inside of an ellipse that is farther than `by` from it: from the normals that end before the long axis.
fn inside(major: f64, minor: f64, by: f64) -> f64 {
    let speed = |t: f64| (major * t.sin()).hypot(minor * t.cos());
    // The normal at t meets the long axis after minor * speed / major
    let first = {
        let (mut low, mut high) = (0.0, FRAC_PI_2);
        for _ in 0..80 {
            let middle = (low + high) / 2.0;
            if minor * speed(middle) / major < by { low = middle } else { high = middle }
        }
        if by <= minor * minor / major { 0.0 } else { low }
    };
    let place = |t: f64| (t.cos() * (major - by * minor / speed(t)), t.sin() * (minor - by * major / speed(t)));
    // y dx, by parts of the way
    let count = 4000;
    let mut sum = 0.0;
    for i in 0..count {
        let at = |i: usize| place(first + (FRAC_PI_2 - first) * i as f64 / count as f64);
        let ((x, y), (u, w)) = (at(i), at(i + 1));
        sum += (x - u) * (y + w) / 2.0;
    }
    4.0 * sum
}

#[test]
fn an_ellipse_that_grows() {
    let (a, b) = (8.0, 5.0);
    let area = |by: f64| PI * a * b + around(a, b) * by + PI * by * by;
    for (height, angle) in [(4.0, 0.3), (2.0, FRAC_PI_4), (3.0, 1e-3), (2.0, -0.3)] {
        is_volume(&[ellipse(a, b)], height, angle, volume_of(&area, height, angle), 2e-6);
    }
}

/// Beyond the smallest radius of its bend, 25 / 8 mm, the ellipse gets two corners, and ends in an edge.
#[test]
fn an_ellipse_that_folds() {
    let (a, b) = (8.0, 5.0);
    let area = |by: f64| inside(a, b, -by);
    let expected = |end: f64| between(&area, &[0.0, 25.0 / 8.0, end], -FRAC_PI_4);
    is_volume(&[ellipse(a, b)], 4.0, -FRAC_PI_4, expected(4.0), 1e-6);
    // Where it ends, `SplineSurface::nearest` finds a wrong foot: the surface is folded there, and many places are
    // equally near. So the points are not compared with it.
    let (shapes, body) = closing(&[ellipse(a, b)], 6.0, -FRAC_PI_4);
    let body = body.unwrap();
    body.mesh.check().unwrap();
    near(body::measure(&shapes, &body).unwrap().volume, expected(5.0), 1e-5 * expected(5.0));
    near(body.mesh.points.iter().map(|p| p.z).fold(0.0, f64::max), 5.0, 1e-9);
}

/// A closed spline without a corner: A + P g + π g².
#[test]
fn a_round_spline() {
    let points = |k: i32| {
        let t = f64::from(k) * TAU / 8.0;
        v(9.0 * t.cos(), 6.0 * t.sin())
    };
    let spline = Spline {
        degree: 3,
        knots: (-3..=11).map(f64::from).collect(),
        points: (0..11).map(points).collect(),
        weights: Vec::new(),
    };
    let curve = Curve::Spline(Arc::new(spline));
    let piece = Segment { curve, start: 0.0, end: 8.0 };
    let speed = |t: f64| piece.curve.derivatives(t);
    let long = integral(|t| speed(t)[1].length(), 0.0, 8.0);
    let own = integral(
        |t| {
            let [p, first, _] = speed(t);
            (p.x * first.y - p.y * first.x) / 2.0
        },
        0.0,
        8.0,
    );
    let area = |by: f64| own + long * by + PI * by * by;
    for angle in [0.4, -0.4] {
        is_volume(&[border(vec![piece.clone()])], 3.0, angle, volume_of(&area, 3.0, angle), 5e-6);
    }
}

/// A plate as wide as it is long leaves a point, another one an edge.
#[test]
fn tips_and_edges() {
    let roof = |a: f64, b: f64| b * b * (3.0 * a - b) / 12.0;
    for (a, b) in [(9.0, 4.0), (6.0, 6.0), (30.0, 0.5)] {
        let plate = rectangle(v(0.0, 0.0), v(a, b));
        let (_, body) = is_volume(&[plate], 20.0, -FRAC_PI_4, roof(a, b), 1e-9);
        assert_eq!(body.mesh.points.len(), if a == b { 5 } else { 6 });
    }
    // Exactly at the height where it closes
    is_volume(&[rectangle(v(0.0, 0.0), v(9.0, 4.0))], 2.0, -FRAC_PI_4, roof(9.0, 4.0), 1e-9);
    is_volume(&[circle(v(1.0, 2.0), 3.0)], 5.0, -FRAC_PI_4, PI * 9.0, 2e-6);
}

#[test]
fn a_point_where_two_sides_touch() {
    // Half a disc ends in a point where the arc touches the line
    let half = border(vec![arc(v(0.0, 0.0), 5.0, 0.0, PI), line(v(-5.0, 0.0), v(5.0, 0.0))]);
    let area = |by: f64| {
        let wide = 5.0 + by;
        wide * wide * (FRAC_PI_2 + (by / wide).asin()) + by * (wide * wide - by * by).max(0.0).sqrt()
    };
    is_volume(&[half], 5.0, -FRAC_PI_4, between(&area, &[0.0, 2.0, 2.4, 2.49, 2.5], -FRAC_PI_4), 1e-5);
}

/// Two squares with a bridge between them fall apart when the bridge is gone.
#[test]
fn an_outline_that_falls_apart() {
    let h = polygon(&[
        v(0.0, 0.0),
        v(10.0, 0.0),
        v(10.0, 4.0),
        v(20.0, 4.0),
        v(20.0, 0.0),
        v(30.0, 0.0),
        v(30.0, 10.0),
        v(20.0, 10.0),
        v(20.0, 6.0),
        v(10.0, 6.0),
        v(10.0, 10.0),
        v(0.0, 10.0),
    ]);
    let area = |by: f64| {
        let square = 2.0 * (10.0 + 2.0 * by).powi(2);
        square + (2.0 + 2.0 * by).max(0.0) * (10.0 - 2.0 * by)
    };
    let expected = between(&area, &[0.0, 1.0, 3.0], -FRAC_PI_4);
    let (shapes, body) = is_volume(&[h], 3.0, -FRAC_PI_4, expected, 1e-9);
    assert_eq!(pieces(&body).unwrap().len(), 1);
    // 12 walls, of which two times two become one when the bridge is gone, and three flat ends
    assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 13);
}

/// The holes of a plate grow together, and later through its border.
#[test]
fn holes_that_meet() {
    let holes = [v(8.0, 10.0), v(15.0, 10.0)].map(|at| reversed(&circle(at, 2.0)));
    let plate = rectangle(v(0.0, 0.0), v(30.0, 20.0));
    let area = |by: f64| {
        let r = 2.0 - by;
        let both =
            if r > 3.5 { 2.0 * r * r * (3.5 / r).acos() - 3.5 * 2.0 * (r * r - 3.5f64 * 3.5).sqrt() } else { 0.0 };
        (30.0 + 2.0 * by) * (20.0 + 2.0 * by) - 2.0 * PI * r * r + both
    };
    let all = [vec![plate], holes.to_vec()].concat();
    let expected = between(&area, &[0.0, 1.5, 1.6, 2.5], -FRAC_PI_4);
    is_volume(&all, 2.5, -FRAC_PI_4, expected, 1e-5);
    // The hole of a disc reaches its border on one side
    let ring = [circle(v(0.0, 0.0), 10.0), reversed(&circle(v(5.0, 0.0), 2.0))];
    let area = |by: f64| {
        let (a, b, d) = (10.0 + by, 2.0 - by, 5.0);
        let lens = if a > b + d {
            PI * b * b
        } else {
            let far = (a * a - b * b + d * d) / (2.0 * d);
            let part = |r: f64, x: f64| r * r * (x / r).acos() - x * (r * r - x * x).sqrt();
            part(a, far) + part(b, d - far)
        };
        PI * a * a - lens
    };
    let expected = between(&area, &[0.0, 1.5, 1.6, 1.8, 2.4], -FRAC_PI_4);
    is_volume(&ring, 2.4, -FRAC_PI_4, expected, 1e-5);
}

/// A disc without a wedge grows until the arc has closed around it.
#[test]
fn an_arc_beyond_a_circle() {
    let (r, half) = (6.0, 0.4f64);
    let tip = |angle: f64| v(r * angle.cos(), r * angle.sin());
    let shape = border(vec![
        arc(v(0.0, 0.0), r, half, TAU - half),
        line(tip(-half), v(0.0, 0.0)),
        line(v(0.0, 0.0), tip(half)),
    ]);
    // The tip of the wedge runs along its middle, until it lies on the circle
    let closes = r * half.sin() / (1.0 - half.sin());
    let area = |by: f64| {
        let (r, s) = (r + by, by / half.sin());
        if s >= r {
            return PI * r * r;
        }
        let turn = half - (s * half.sin() / r).asin();
        PI * r * r - (r * r * turn - s * r * turn.sin())
    };
    let height = 5.0;
    let expected = between(&area, &[0.0, closes, height], FRAC_PI_4);
    let (shapes, body) = is_volume(&[shape], height, FRAC_PI_4, expected, 2e-6);
    let widest = level(&body, height);
    assert!(widest.iter().all(|p| (p.length() - r - height).abs() < 1e-9));
    assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 5);
}

/// The narrow tip between a circle and a line that touches it, as the area gets smaller.
#[test]
fn a_tip_between_two_that_touch() {
    let shape = border(vec![
        arc(v(0.0, 5.0), 5.0, 0.0, -FRAC_PI_2),
        line(v(0.0, 0.0), v(5.0, 0.0)),
        line(v(5.0, 0.0), v(5.0, 5.0)),
    ]);
    // Between x = 5 - g and the circle with the radius 5 + g around (0, 5), above y = g
    let area = |by: f64| {
        let (g, r) = (-by, 5.0 - by);
        let low = (r * r - (5.0 - g) * (5.0 - g)).max(0.0).sqrt();
        let under = |x: f64| (x * (r * r - x * x).sqrt() + r * r * (x / r).asin()) / 2.0;
        (5.0 - g) * (5.0 - g - low) - (under(5.0 - g) - under(low))
    };
    let stops = [0.0, 1e-3, 1e-2, 0.1, 0.3];
    let expected = between(&area, &stops, -FRAC_PI_4);
    is_volume(&[shape], 0.3, -FRAC_PI_4, expected, 1e-4);
}

/// The four sides of a plate, each with its own taper. The area at every height is a rectangle.
#[test]
fn a_taper_for_each_side() {
    let areas = [vec![rectangle(v(0.0, 0.0), v(12.0, 7.0))]];
    let slopes: [f64; 4] = [0.3, -0.2, 0.0, 0.5];
    let single: Vec<(u32, [f64; 2])> = (0..3).map(|i| (i as u32, [0.0, slopes[i].atan()])).collect();
    let mut shapes = Shapes::default();
    let step = Extrusion {
        place: Frame::WORLD,
        areas: &areas,
        direction: None,
        start: Start::At(0.0),
        ends: [None, Some(Until::At(4.0))],
        taper: [0.0, slopes[3].atan()],
        single: &single,
        thin: None,
        solid: true,
        closes: false,
    };
    let body = extrusion(&mut shapes, &step).unwrap();
    let area = |h: f64| (12.0 + (slopes[1] + slopes[3]) * h) * (7.0 + (slopes[0] + slopes[2]) * h);
    near(nearly_sound(&shapes, &body).volume, volume_of(&area, 4.0, FRAC_PI_4), 1e-9);
    // No curve has this number
    let wrong = Extrusion { single: &[(9, [0.0, 0.1])], ..step };
    assert_eq!(extrusion(&mut shapes, &wrong).unwrap_err().fault, Fault::Argument);
}

/// Sides that pass smoothly into each other cannot lean apart.
#[test]
fn smooth_neighbours_lean_alike() {
    let areas = [vec![rounded(v(0.0, 0.0), v(12.0, 7.0), 2.0)]];
    let step = Extrusion {
        place: Frame::WORLD,
        areas: &areas,
        direction: None,
        start: Start::At(0.0),
        ends: [None, Some(Until::At(4.0))],
        taper: [0.0, 0.1],
        single: &[(0, [0.0, 0.2])],
        thin: None,
        solid: true,
        closes: false,
    };
    assert_eq!(extrusion(&mut Shapes::default(), &step).unwrap_err().fault, Fault::Refused);
}

/// An open outline that leans: each wall is a part of a plane or of a cone.
#[test]
fn an_open_outline() {
    let way = border(vec![
        line(v(0.0, 0.0), v(8.0, 0.0)),
        arc(v(8.0, 3.0), 3.0, -FRAC_PI_2, 0.0),
        line(v(11.0, 3.0), v(11.0, 9.0)),
    ]);
    let areas = [vec![way]];
    for angle in [0.4f64, -0.4, 0.0] {
        let mut shapes = Shapes::default();
        let step = Extrusion {
            place: Frame::WORLD,
            areas: &areas,
            direction: None,
            start: Start::At(0.0),
            ends: [None, Some(Until::At(4.0))],
            taper: [0.0, angle],
            single: &[],
            thin: None,
            solid: false,
            closes: false,
        };
        let body = extrusion(&mut shapes, &step).unwrap();
        fits(&shapes, &body);
        let slant = 4.0 / angle.cos();
        let expected = 14.0 * slant + (3.0 + 2.0 * angle.tan()) * FRAC_PI_2 * slant;
        near(body::measure(&shapes, &body).unwrap().area, expected, 1e-5);
    }
}

/// Far away and tiny on huge: nothing here depends on where it lies.
#[test]
fn far_away() {
    let plate = rectangle(v(1e4, -1e4), v(1e4 + 100.0, -1e4 + 80.0));
    let hole = polygon(&[v(1e4 + 50.0, -1e4 + 40.0), v(1e4 + 50.0, -1e4 + 40.01), v(1e4 + 50.01, -1e4 + 40.0)]);
    let area = |by: f64| {
        let (inner, k) = (0.01 * (2.0 + 2f64.sqrt()), 3.0 + 2.0 * 2f64.sqrt());
        (100.0 + 2.0 * by) * (80.0 + 2.0 * by) - (0.5e-4 - inner * by + k * by * by)
    };
    let expected = volume_of(&area, 3.0, -0.2);
    let (_, body) = is_volume(&[plate, hole], 3.0, -0.2, expected, 1e-7);
    assert!(body.mesh.points.iter().any(|p| (*p - Vec3::new(1e4 + 50.0, -1e4 + 40.0, 0.0)).length() < 1e-9));
}
