// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The best plane between points, and the plane in which edges lie.

use crate::{circle, close, line, v};
use feature::helpers::{best_plane, plane_of_edges};
use geom::{Frame, Segment};
use num::{Fault, Vec3};

/// Points beside a known plane in pairs above and below the same place: the plane itself is the best one.
#[test]
fn noise_that_cancels() {
    for far in [0.0, 5000.0] {
        let place = Frame::new(v(far, -far, 7.0), v(1.0, -2.0, 3.0), Vec3::X).unwrap();
        let mut points = Vec::new();
        for (x, y, h) in [(30.0, 0.0, 0.2), (-30.0, 0.0, 0.2), (0.0, 20.0, 0.3), (0.0, -20.0, 0.3)] {
            points.extend([v(x, y, h), v(x, y, -h)].map(|p| place.point(p)));
        }
        let (found, left) = best_plane(&points).unwrap();
        close(found.z, place.z, 1e-12);
        close(found.origin, place.origin, 1e-11);
        assert!((found.x.dot(place.x).abs() - 1.0).abs() < 1e-12);
        assert!((left - 0.3).abs() < 1e-11);
    }
}

/// The sum of the squared distances is the smallest one: no plane turned or moved a little has a smaller one.
#[test]
fn no_other_plane_is_better() {
    let points: Vec<Vec3> = (0..60)
        .map(|k| {
            let k = f64::from(k);
            v((k * 12.9).sin() * 40.0, (k * 78.2).sin() * 25.0, (k * 37.7).sin() * 3.0 + (k * 12.9).sin() * 9.0)
        })
        .collect();
    let (found, left) = best_plane(&points).unwrap();
    let sum = |plane: &Frame| points.iter().map(|p| (*p - plane.origin).dot(plane.z).powi(2)).sum::<f64>();
    let least = sum(&found);
    for (way, by) in [(found.x, 1e-3), (found.x, -1e-3), (found.y, 1e-3), (found.y, -1e-3)] {
        let other = Frame::around(found.origin, found.z + way * by).unwrap();
        assert!(sum(&other) > least);
    }
    for by in [1e-3, -1e-3] {
        assert!(sum(&Frame { origin: found.origin + found.z * by, ..found }) > least);
    }
    let far = points.iter().map(|p| (*p - found.origin).dot(found.z).abs()).fold(0.0, f64::max);
    assert!((far - left).abs() < 1e-12);
}

/// The corners of a square lifted and lowered in turn: its own plane, and each corner is as far away as it was moved.
#[test]
fn a_square_with_lifted_corners() {
    let h = 0.7;
    let corners = [v(5.0, 5.0, h), v(-5.0, 5.0, -h), v(-5.0, -5.0, h), v(5.0, -5.0, -h)];
    let (found, left) = best_plane(&corners).unwrap();
    close(found.z, Vec3::Z, 1e-15);
    assert!((left - h).abs() < 1e-15);
}

#[test]
fn points_without_one_plane() {
    let on_a_line: Vec<Vec3> = (0..5).map(|k| v(1.0, 2.0, 3.0) + v(1.0, 1.0, 0.0) * f64::from(k)).collect();
    let cube: Vec<Vec3> = (0..8).map(|k| v(f64::from(k & 1), f64::from(k >> 1 & 1), f64::from(k >> 2))).collect();
    for points in [&on_a_line[..], &cube, &on_a_line[..2], &[Vec3::X; 4]] {
        assert_eq!(best_plane(points).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(best_plane(&[Vec3::X, Vec3::Y, v(0.0, f64::NAN, 0.0)]).unwrap_err().fault, Fault::Argument);
}

#[test]
fn the_plane_of_edges() {
    let place = Frame::new(v(4.0, 5.0, 6.0), v(1.0, 1.0, 3.0), Vec3::X).unwrap();
    let ring = circle(place.origin, place.z, 8.0);
    let ray = line(place.point(v(8.0, 0.0, 0.0)), place.point(v(20.0, 3.0, 0.0)));
    let found = plane_of_edges(&[ring.clone(), ray.clone()], 0.0).unwrap().unwrap();
    close(found.z, place.z, 1e-12);
    // One alone is enough when it is bent; a piece of it too
    let piece = Segment { end: 0.3, ..ring.clone() };
    close(plane_of_edges(&[piece], 1e-6).unwrap().unwrap().z, place.z, 1e-6);
    // Square with corners in turn at +h and -h: a plane within h, none within less
    let (a, h) = (5.0, 0.01);
    let c = [v(a, a, h), v(-a, a, -h), v(-a, -a, h), v(a, -a, -h)];
    let around: Vec<Segment> = (0..4).map(|i| line(c[i], c[(i + 1) % 4])).collect();
    assert!(plane_of_edges(&around, h * 1.0001).unwrap().is_some());
    assert!(plane_of_edges(&around, h * 0.999).unwrap().is_none());
    // Three corners in the plane and one lifted by h: the best leaves h / 4, though the smallest squares leave no less
    let c = [v(a, a, h), v(-a, a, 0.0), v(-a, -a, 0.0), v(a, -a, 0.0), v(0.5 * a, -a, 0.0), v(0.0, -a, 0.0)];
    let around: Vec<Segment> = (0..6).map(|i| line(c[i], c[(i + 1) % 6])).collect();
    let plane = plane_of_edges(&around, h / 4.0 * 1.001).unwrap().unwrap();
    assert!(c.iter().all(|p| (*p - plane.origin).dot(plane.z).abs() <= h / 4.0 * 1.001));
    assert!(plane_of_edges(&around, h / 4.0 * 0.999).unwrap().is_none());
    // All edges of a cube, and edges on one line
    let mut cube = Vec::new();
    for k in 0..4u32 {
        let (x, y) = (f64::from(k & 1), f64::from(k >> 1));
        cube.extend([
            line(v(x, y, 0.0), v(x, y, 1.0)),
            line(v(x, 0.0, y), v(x, 1.0, y)),
            line(v(0.0, x, y), v(1.0, x, y)),
        ]);
    }
    assert!(plane_of_edges(&cube, 0.1).unwrap().is_none());
    let straight = [line(Vec3::ZERO, Vec3::X), line(Vec3::X * 3.0, Vec3::X * 5.0)];
    assert_eq!(plane_of_edges(&straight, 0.1).unwrap_err().fault, Fault::Refused);
    assert_eq!(plane_of_edges(&[], 0.1).unwrap_err().fault, Fault::Argument);
    assert_eq!(plane_of_edges(&around, f64::NAN).unwrap_err().fault, Fault::Argument);
}
