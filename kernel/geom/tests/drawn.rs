// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that are drawn in the parameters of a surface, compared with the formula of the curve in space.

use geom::{Curve, Ends, Frame, Segment, Spline, SplineSurface, Surface, Way};
use num::{Fault, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn circle(radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start, end }
}

/// Compares the drawn curve with the true one at 2000 places. Both have the same parameter.
fn compare(surface: &Surface, path: &Segment, limit: f64) -> Segment {
    let drawn = surface.drawn(path, limit).unwrap();
    assert_eq!((drawn.start, drawn.end), (path.start, path.end));
    for k in 0..=2000 {
        let t = path.start + (path.end - path.start) * k as f64 / 2000.0;
        let at = path.curve.point(t);
        let off = (drawn.curve.point(t) - surface.point(at.x, at.y)).length();
        assert!(off <= limit, "{off} mm beside the curve at {t}");
    }
    drawn
}

#[test]
fn on_a_plane_it_is_exact() {
    let frame = Frame { origin: Vec3::new(1.0, 2.0, 3.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let drawn = Surface::Plane { frame }.drawn(&circle(2.0, 0.5, 3.0), 1e-6).unwrap();
    assert_eq!(drawn, Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 0.5, end: 3.0 });
}

#[test]
fn a_screw_line() {
    let pin = Surface::Cylinder { frame: Frame::WORLD, radius: 2.0 };
    let path = line(Vec3::ZERO, Vec3::new(3.0 * TAU, 9.0, 0.0));
    let drawn = compare(&pin, &path, 1e-5);
    // Unrolled it is a straight line, 2 * 6π long and 9 high. Three turns that run 1e-5 mm nearer to the axis are
    // 6π * 1e-5 mm shorter
    let length = (6.0 * TAU).hypot(9.0);
    assert!((drawn.length() - length).abs() < 3.0 * TAU * 1e-5, "{} for {length}", drawn.length());
    // A cubic with the points and directions at the ends of a turn by h radians misses it by 2 h^4 / 384 in the middle.
    // For four fifths of the limit 0.01 the 6π need 17 steps, by halving 32; for 1e-8 it is 536, so 1024
    let count = |limit| match compare(&pin, &path, limit).curve {
        Curve::Spline(spline) => spline.points.len(),
        _ => 0,
    };
    assert_eq!([count(1e-2), count(1e-8)], [2 + 2 * 32, 2 + 2 * 1024]);
}

/// z = u v over the square from -2 to 2.
fn saddle() -> Surface {
    let corner = |u: f64, v: f64| Vec3::new(u, v, u * v);
    let way = Way::even(2, -2.0, 2.0, Ends::Open);
    let points = [corner(-2.0, -2.0), corner(-2.0, 2.0), corner(2.0, -2.0), corner(2.0, 2.0)];
    Surface::Spline(Arc::new(SplineSurface::through_grid(&points, &way, &way).unwrap()))
}

#[test]
fn a_ring_on_a_saddle() {
    let drawn = compare(&saddle(), &circle(1.5, 0.0, TAU), 1e-7);
    assert!((drawn.start_point() - Vec3::X * 1.5).length() < 1e-12);
    assert!((drawn.start_point() - drawn.end_point()).length() < 1e-12);
    // At 45° it is highest, at 1.5² / 2
    assert!((drawn.curve.point(TAU / 8.0).z - 1.125).abs() < 1e-7);
    // The other way round
    let back = compare(&saddle(), &circle(1.5, TAU, 0.0), 1e-7);
    assert_eq!(back.reversed().start, drawn.start);
}

#[test]
fn a_kink_stays_sharp() {
    let points = vec![Vec3::ZERO, Vec3::new(1.0, 1.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
    let path = Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 2.0, 2.0], points, weights: Vec::new() };
    let path = Segment { curve: Curve::Spline(Arc::new(path)), start: 0.0, end: 2.0 };
    let pin = Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 };
    let drawn = compare(&pin, &path, 1e-6);
    // The corner itself: 3 (cos 1, sin 1) at the height 1
    let corner = Vec3::new(3.0 * 1f64.cos(), 3.0 * 1f64.sin(), 1.0);
    assert!((drawn.curve.point(1.0) - corner).length() < 1e-12);
    let Curve::Spline(spline) = &drawn.curve else { panic!("a line on a cylinder is a spline") };
    assert_eq!(spline.knots.iter().filter(|t| **t == 1.0).count(), 3);
    compare(&pin, &path.reversed(), 1e-6);
    compare(&pin, &Segment { start: 1.7, end: 0.2, ..path }, 1e-6);
}

#[test]
fn what_is_refused() {
    let stops = |fault: Fault, path: &Segment, limit: f64, words: &str| {
        let error = saddle().drawn(path, limit).unwrap_err();
        assert!(error.fault == fault && error.text.contains(words), "{error:?}");
    };
    let refused = |path: &Segment, limit: f64, words: &str| stops(Fault::Refused, path, limit, words);
    refused(&circle(2.1, 0.0, TAU), 1e-6, "leaves its surface");
    refused(&circle(1.0, 0.0, TAU), 1e-12, "at least 1e-9 mm");
    refused(&circle(1.0, 1.0, 1.0), 1e-6, "no length");
    refused(&line(Vec3::ZERO, Vec3::new(1.0, 0.0, 1.0)), 1e-6, "z = 0");
    stops(Fault::Limit, &line(Vec3::ZERO, Vec3::Z), 1e-6, "stands still");
}
