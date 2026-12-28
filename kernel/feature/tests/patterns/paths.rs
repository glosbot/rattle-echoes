// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::{arc, line, v};
use feature::{Along, Axis, Distance, along, screw};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn same(a: Vec3, b: Vec3, limit: f64) {
    assert!((a - b).length() < limit, "{a:?} is not {b:?}");
}

fn whole(path: &[Segment], count: u32) -> Along<'_> {
    Along { path, count, distance: Distance::Whole, start: 0.0, symmetric: false, turns: true }
}

fn square() -> Vec<Segment> {
    let corners = [v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)];
    (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect()
}

#[test]
fn along_a_line_an_arc_and_a_line() {
    // 10 mm along x, a quarter to the left with the radius 6, 10 mm along y.
    let path =
        [line(v(0.0, 0.0), v(10.0, 0.0)), arc(v(10.0, 6.0), 6.0, -FRAC_PI_2, 0.0), line(v(16.0, 6.0), v(16.0, 16.0))];
    let round = 3.0 * PI;
    let step = |step: f64| Along { distance: Distance::Step(step), ..whole(&path, 3) };
    let all = along(&step(10.0 + round / 2.0)).unwrap();
    let half = 0.5f64.sqrt();
    same(all[1].origin, v(10.0 + 6.0 * half, 6.0 - 6.0 * half), 1e-12);
    same(all[1].x, v(half, half), 1e-12);
    same(all[2].origin, v(16.0, 16.0), 1e-9);
    same(all[2].x, Vec3::Y, 1e-12);
    // The original need not lie on the path.
    let start = Along { start: 5.0, symmetric: true, distance: Distance::Total(10.0), ..whole(&path, 3) };
    let all = along(&start).unwrap();
    assert_eq!(all[0], Matrix::IDENTITY);
    same(all[1].origin, v(-5.0, 0.0), 1e-12);
    same(all[2].origin, v(5.0, 0.0), 1e-12);
    // Backwards from the end, where the path runs along y.
    let length = 20.0 + round;
    let back = Along { start: length, distance: Distance::Total(-length), ..whole(&path, 2) };
    same(along(&back).unwrap()[1].point(v(16.0, 17.0)), v(1.0, 0.0), 1e-9);
    let level = Along { turns: false, ..whole(&path, 2) };
    assert_eq!(Matrix { origin: Vec3::ZERO, ..along(&level).unwrap()[1] }, Matrix::IDENTITY);
    let beyond = along(&step(length)).unwrap_err();
    assert!(beyond.fault == Fault::Refused && beyond.text.contains("long"), "{beyond}");
    assert!(along(&step(0.0)).is_err());
}

#[test]
fn closed_paths_share_evenly_and_corners_turn() {
    let square = square();
    let all = along(&whole(&square, 4)).unwrap();
    let ways = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
    for (i, place) in all.iter().enumerate() {
        same(place.origin, square[i].start_point(), 1e-12);
        same(place.x, ways[i], 1e-12);
    }
    // Around the corner where it is closed.
    let both = Along { distance: Distance::Step(5.0), symmetric: true, ..whole(&square, 3) };
    let all = along(&both).unwrap();
    same(all[1].origin, v(0.0, 5.0), 1e-12);
    same(all[1].x, -Vec3::Y, 1e-12);
    let circle = [arc(v(0.0, 0.0), 7.0, 0.0, TAU)];
    let all = along(&whole(&circle, 6)).unwrap();
    same(all[2].point(v(8.0, 0.0)), v(-4.0, 8.0 * 0.75f64.sqrt()), 1e-12);
    assert!(along(&Along { distance: Distance::Step(20.0), ..whole(&square, 3) }).is_err());
}

#[test]
fn chains_in_any_direction_and_with_gaps() {
    let mut path = square();
    path[0] = path[0].reversed();
    path[2] = path[2].reversed();
    assert_eq!(along(&whole(&path, 4)).unwrap(), along(&whole(&square(), 4)).unwrap());
    path[1] = line(v(10.0, 0.5), v(10.0, 10.0));
    let gap = along(&whole(&path[..2], 4)).unwrap_err();
    assert!(gap.text.contains("gap of 0.5"), "{gap}");
    let there_and_back = [line(v(0.0, 0.0), v(5.0, 0.0)), line(v(5.0, 0.0), v(3.0, 0.0))];
    assert!(along(&whole(&there_and_back, 4)).is_err());
    assert!(along(&whole(&[], 4)).is_err());
}

/// On a helix a frame that never turns around the path falls behind the staircase by a known angle: 2 pi sin(rise) in
/// each round.
#[test]
fn a_spline_in_space() {
    let (radius, rise) = (10.0, 5.0);
    let at = |t: f64| Vec3::new(radius * t.cos(), radius * t.sin(), rise * t);
    let points: Vec<Vec3> = (0..=400).map(|i| at(i as f64 * TAU / 400.0)).collect();
    let spline = Spline::through(&points, None, None).unwrap();
    let (start, end) = spline.domain();
    let path = [Segment { curve: Curve::Spline(Arc::new(spline)), start, end }];
    let all = along(&whole(&path, 5)).unwrap();
    let stairs =
        screw(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 5, FRAC_PI_2, rise * FRAC_PI_2, false).unwrap();
    let way = Vec3::new(0.0, radius, rise).unit().unwrap();
    let slope = rise / radius.hypot(rise);
    for (k, (place, stair)) in all.iter().zip(&stairs).enumerate() {
        same(place.point(at(0.0)), stair.point(at(0.0)), 1e-5);
        same(place.vector(way), stair.vector(way), 1e-3);
        let (out, across) = (Vec3::X, way.cross(Vec3::X));
        let angle = -(k as f64) * FRAC_PI_2 * slope;
        let by_hand = stair.vector(out * angle.cos() + across * angle.sin());
        same(place.vector(out), by_hand, 1e-3);
    }
}

#[test]
fn an_ellipse_is_shared_by_its_length() {
    let path =
        [Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 20.0, minor: 10.0 }, start: 0.0, end: TAU }];
    let all = along(&whole(&path, 4)).unwrap();
    same(all[1].point(v(20.0, 0.0)), v(0.0, 10.0), 1e-9);
    same(all[1].x, Vec3::Y, 1e-9);
    same(all[3].point(v(20.0, 0.0)), v(0.0, -10.0), 1e-9);
}
