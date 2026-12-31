// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::*;
use geom::SplineSurface;
use geom::patches::{Blend, coons, whole};
use num::Fault;
use std::f64::consts::PI;

fn traced(surfaces: &[Surface], points: &[Vec3], ends: Option<[Vec3; 2]>, borders: &[Curve]) -> Vec<Traced> {
    let grounds: Vec<Ground> = surfaces.iter().map(Ground::new).collect();
    let whole = |curve: &Curve| {
        let (start, end) = if let Curve::Spline(spline) = curve { spline.domain() } else { (0.0, TAU) };
        Segment { curve: curve.clone(), start, end }
    };
    let borders: Vec<Segment> = borders.iter().map(whole).collect();
    trace(points, ends, &grounds.iter().collect::<Vec<_>>(), &borders.iter().collect::<Vec<_>>()).unwrap()
}

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

#[test]
fn circles_where_surfaces_touch() {
    // Every second mesh point lies 0.0008 beside the edge. The surfaces know better where it is; only the radius
    // on the plane and on the cone has to come from the points.
    let ring = |frame: Frame| Surface::Torus { frame, major: 4.0, minor: 1.0 };
    let half_angle = 0.5f64;
    let cone = Surface::Cone { frame: Frame::WORLD, radius: 2.0 / half_angle.cos(), half_angle };
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 2.0 };
    let tube = Frame { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(4.0, 0.0, 0.0) };
    let cases = [
        ([Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 }, ring(Frame::WORLD)], Frame::WORLD, 5.0, 1e-12),
        ([Surface::Plane { frame: at(0.0, 0.0, 1.0) }, ring(Frame::WORLD)], at(0.0, 0.0, 1.0), 4.0, 5e-4),
        ([cone, ball], at(0.0, 0.0, -2.0 * half_angle.sin()), 2.0 * half_angle.cos(), 5e-4),
        ([ring(Frame::WORLD), ring(at(8.0, 0.0, 0.0))], tube, 1.0, 1e-12),
    ];
    for (surfaces, frame, radius, tolerance) in cases {
        let place = |angle: f64, out: f64| frame.origin + (frame.x * angle.cos() + frame.y * angle.sin()) * out;
        for sweep in [1.0, -0.6] {
            let beside = |i: usize| if i % 2 == 0 { 0.0008 } else { 0.0 };
            let points: Vec<Vec3> = (0..=9).map(|i| place(0.2 + sweep * i as f64 / 9.0, radius + beside(i))).collect();
            let ends = [place(0.2, radius), place(0.2 + sweep, radius)];
            let found = traced(&surfaces, &points, Some(ends), &[]);
            let [Traced { segment: Segment { curve: Curve::Circle { frame: own, radius: r }, start, end }, .. }] =
                &found[..]
            else {
                panic!("{} pieces", found.len())
            };
            assert!((own.origin - frame.origin).length() < 1e-9, "{own:?} instead of {frame:?}");
            assert!((own.z - frame.z * sweep.signum()).length() < 1e-9, "{own:?} instead of {frame:?}");
            assert!((r - radius).abs() < tolerance, "{r} instead of {radius}");
            assert!(*start == 0.0 && (end - sweep.abs()).abs() < 1e-9, "{start} to {end}");
        }
    }
}

#[test]
fn a_stored_line_that_runs_the_other_way() {
    let surfaces = [
        Surface::Plane { frame: at(0.0, 0.0, 1.0) },
        Surface::Cylinder { frame: Frame::around(Vec3::ZERO, Vec3::X).unwrap(), radius: 1.0 },
    ];
    let points = [0.0, 1.0, 2.0, 3.0].map(|x| Vec3::new(x, 0.002 * (x - 1.0), 1.0));
    let ends = [Vec3::Z, Vec3::new(3.0, 0.0, 1.0)];
    let stored = Curve::Line { origin: Vec3::new(10.0, 0.0, 1.0), direction: -Vec3::X };
    let found = traced(&surfaces, &points, Some(ends), &[stored]);
    assert_eq!(found.len(), 1);
    let Segment { curve, start, end } = &found[0].segment;
    assert!((curve.point(*start) - ends[0]).length() < 1e-12 && (curve.point(*end) - ends[1]).length() < 1e-12);
    assert!(*start == 0.0 && (end - 3.0).abs() < 1e-12 && (found[0].length - 3.0).abs() < 1e-12);
}

/// A circle with a radius of 3 mm that is stored as a closed spline, as other programs do it. It begins at angle 0.
fn stored_ring() -> (Spline, impl Fn(f64) -> Vec3) {
    let circle = Curve::Circle { frame: at(0.0, 0.0, 1.0), radius: 3.0 };
    let ring = Segment { curve: circle, start: 0.0, end: TAU }.to_spline();
    (ring, |angle: f64| Vec3::new(3.0 * angle.cos(), 3.0 * angle.sin(), 1.0))
}

/// Parts of a closed curve in both directions, by the angles at their ends, and by how much of it they are. Those
/// that run over angle 0 are most of them.
const PARTS: [[f64; 2]; 12] = [
    [-0.8, 1.3],
    [1.3, -0.8],
    [1.3, TAU - 0.8],
    [TAU - 0.8, 1.3],
    [-3.0, 2.9],
    [2.9, -3.0],
    [0.0, 2.0],
    [2.0, 0.0],
    [4.0, TAU],
    [0.0, 5.0],
    [-0.001, 0.4],
    [2.0, 2.0 + TAU],
];

#[test]
fn a_part_of_a_closed_spline_that_runs_over_its_beginning() {
    let (ring, place) = stored_ring();
    assert!(ring.is_closed());
    let stored = [Curve::Spline(Arc::new(ring))];
    let level = Surface::Plane { frame: at(0.0, 0.0, 1.0) };
    let round = Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 };
    // The same wall as a free surface
    let upright = Segment { curve: Curve::Line { origin: Vec3::X * 3.0, direction: Vec3::Z }, start: 0.0, end: 2.0 };
    let free = SplineSurface::revolved(&upright.to_spline(), &Frame::WORLD, 0.0, TAU);
    let free = Surface::Spline(Arc::new(free));
    for surfaces in [&[][..], &[level.clone(), round], &[level, free]] {
        for [from, to] in PARTS {
            let points: Vec<Vec3> = (0..=50).map(|i| place(from + (to - from) * f64::from(i) / 50.0)).collect();
            let found = traced(surfaces, &points, Some([points[0], points[50]]), &stored);
            let [Traced { segment, length, .. }] = &found[..] else { panic!("{} pieces", found.len()) };
            assert!(matches!(segment.curve, Curve::Spline(_)), "{segment:?}");
            let long = 3.0 * (to - from).abs();
            assert!((segment.length() - long).abs() < 1e-9, "{from} to {to}: {} of {long}", segment.length());
            assert!((length - long).abs() < 1e-5, "{from} to {to}: {length} of {long}");
            let ends = [segment.start_point() - points[0], segment.end_point() - points[50]];
            assert!(ends.iter().all(|off| off.length() < 1e-9), "{from} to {to}: {ends:?}");
            // It passes the points one after the other
            let mut last = segment.start;
            for p in &points[1..50] {
                let t = segment.nearest(*p);
                assert!((segment.curve.point(t) - *p).length() < 1e-9, "{from} to {to}: beside {p:?}");
                assert!((t - last) * (segment.end - segment.start) > 0.0, "{from} to {to}: back at {p:?}");
                last = t;
            }
        }
    }
}

/// A stored curve that goes through all points of the mesh, but leaves the edge between them, is not the edge.
#[test]
fn a_stored_wave_is_not_the_straight_edge() {
    let wave: Vec<Vec3> =
        (0..=200).map(|i| f64::from(i) / 20.0).map(|x| Vec3::new(x, 0.0, 0.05 * (PI * x).sin())).collect();
    let wave = Curve::Spline(Arc::new(Spline::through(&wave, None, None).unwrap()));
    let points: Vec<Vec3> = (0..=10).map(|i| Vec3::X * f64::from(i)).collect();
    let edge = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: 10.0 };
    let wall = Surface::Spline(Arc::new(SplineSurface::extruded(&edge.to_spline(), Vec3::Z)));
    let surfaces = [Surface::Plane { frame: Frame::WORLD }, wall];
    let found = traced(&surfaces, &points, Some([points[0], points[10]]), &[wave]);
    assert!(matches!(found[..], [Traced { segment: Segment { curve: Curve::Line { .. }, .. }, .. }]));
}

#[test]
fn a_part_of_a_closed_spline_without_weights() {
    let place = |angle: f64| Vec3::new(3.0 * angle.cos(), 2.0 * angle.sin(), 0.3 * (2.0 * angle).sin());
    let oval: Vec<Vec3> = (0..90).map(|i| place(TAU * f64::from(i) / 90.0)).collect();
    let oval = Spline::through_closed(&oval).unwrap();
    let (first, last) = oval.domain();
    let along = |angle: f64| first + angle / TAU * (last - first);
    for [from, to] in PARTS {
        let points: Vec<Vec3> = (0..=50)
            .map(|i| (from + (to - from) * f64::from(i) / 50.0).rem_euclid(TAU))
            .map(|angle| oval.point(along(angle)))
            .collect();
        let found = traced(&[], &points, Some([points[0], points[50]]), &[Curve::Spline(Arc::new(oval.clone()))]);
        assert_eq!(found.len(), 1);
        // From the beginning of the oval on, whole turns before it included
        let until = |angle: f64| {
            let turns = (angle / TAU).floor();
            turns * oval.length(first, last) + oval.length(first, along(angle - turns * TAU))
        };
        let (own, long) = (found[0].segment.length(), (until(to) - until(from)).abs());
        assert!((own - long).abs() < 1e-8, "{from} to {to}: {own} of {long}");
    }
}

#[test]
fn the_points_between_the_ends_tell_which_part_it_is() {
    let (ring, place) = stored_ring();
    let ring = Curve::Spline(Arc::new(ring));
    let trace = |angles: &[f64]| {
        let points: Vec<Vec3> = angles.iter().map(|&angle| place(angle)).collect();
        trace(
            &points,
            Some([points[0], points[points.len() - 1]]),
            &[],
            &[&Segment { curve: ring.clone(), start: 0.0, end: TAU }],
        )
    };
    for (between, long) in [(0.0, 6.0), (3.0, 3.0 * TAU - 6.0), (0.9, 6.0), (1.1, 3.0 * TAU - 6.0)] {
        for ends in [[-1.0, 1.0], [1.0, -1.0]] {
            let found = trace(&[ends[0], between, ends[1]]).unwrap();
            let own = found[0].segment.length();
            assert!((own - long).abs() < 1e-9, "past {between}: {own} instead of {long}");
        }
    }
    // Nothing between the ends, or one point on the way around from a corner to itself
    for angles in [&[-1.0, 1.0][..], &[1.0, 1.5], &[2.0, 3.0, 2.0]] {
        let error = trace(angles).err().unwrap();
        assert_eq!(error.fault, Fault::Missing);
        assert!(error.text.contains("which part of the curve"), "{}", error.text);
    }
}

#[test]
fn a_tiny_ring_is_not_a_piece_of_a_large_curve() {
    let corners = [[0.0, 0.0], [0.002, 0.0], [0.002, 0.002], [0.0, 0.002], [0.0, 0.0]];
    let points = corners.map(|[x, y]| Vec3::new(x, y, 0.0));
    let line = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X };
    let circle = Curve::Circle { frame: at(5.0, 0.0, 0.0), radius: 5.0 };
    for stored in [line, circle] {
        assert_eq!(traced(&[Surface::Plane { frame: Frame::WORLD }], &points, None, &[stored]).len(), 4);
    }
}

#[test]
fn a_corner_with_two_points_is_one_corner() {
    let corners = [[0.0, 0.0], [4.0, 0.0], [4.0, 1e-7], [4.0, 3.0], [0.0, 3.0]];
    for first in 0..5 {
        let points: Vec<Vec3> = (0..=5).map(|i| corners[(first + i) % 5]).map(|[x, y]| Vec3::new(x, y, 0.0)).collect();
        let found = traced(&[Surface::Plane { frame: Frame::WORLD }], &points, None, &[]);
        let mut lengths: Vec<f64> = found.iter().map(|edge| edge.length).collect();
        lengths.sort_by(f64::total_cmp);
        assert_eq!(lengths.len(), 4, "{lengths:?}");
        let wanted = [3.0, 3.0, 4.0, 4.0];
        assert!(lengths.iter().zip(wanted).all(|(have, want)| (have - want).abs() < 1e-6), "{lengths:?}");
    }
}

/// How far the only edge of `found`, a spline, leaves the curve to whose nearest place `near` leads.
fn farthest(found: &[Traced], near: &dyn Fn(Vec3) -> Vec3) -> f64 {
    let [Traced { segment: Segment { curve: Curve::Spline(spline), .. }, places, .. }] = found else {
        panic!("{} pieces", found.len())
    };
    let mut all = places.clone();
    // Its pieces are Bézier curves.
    for p in spline.points.windows(4).step_by(3) {
        for t in (0..=20).map(|i| i as f64 / 20.0) {
            let r = 1.0 - t;
            all.push(p[0] * (r * r * r) + p[1] * (3.0 * r * r * t) + p[2] * (3.0 * r * t * t) + p[3] * (t * t * t));
        }
    }
    all.into_iter().map(|p| (near(p) - p).length()).fold(0.0, f64::max)
}

#[test]
fn all_of_a_closed_spline_that_is_a_free_border() {
    let (ring, place) = stored_ring();
    let stored = [Curve::Spline(Arc::new(ring))];
    let level = [Surface::Plane { frame: at(0.0, 0.0, 1.0) }];
    // It begins anywhere and runs in either direction. The points lie a little beside it.
    for (first, way) in [(0.0, 1.0), (2.0, 1.0), (1.0, -1.0)] {
        let point = |i: usize| place(first + way * TAU * i as f64 / 60.0) * (1.0 + 1e-4 * (i % 2) as f64);
        let points: Vec<Vec3> = (0..=60).map(|i| point(i % 60)).collect();
        let found = traced(&level, &points, None, &stored);
        let [Traced { segment, ring: true, length, .. }] = &found[..] else { panic!("{} pieces", found.len()) };
        assert!(matches!(segment.curve, Curve::Spline(_)), "{segment:?}");
        assert!((segment.length() - 3.0 * TAU).abs() < 1e-9 && (length - 3.0 * TAU).abs() < 1e-5, "{length}");
        assert!((segment.start_point() - place(first)).length() < 1e-9);
        let t = segment.start + 0.1 * (segment.end - segment.start);
        // The parameter is no angle; in the other direction it would be 3.5 mm away
        assert!((segment.curve.point(t) - place(first + way * 0.1 * TAU)).length() < 0.5);
    }
}

#[test]
fn a_free_border_that_goes_on_into_a_round_corner() {
    // A slot: two sides of 8 and two half circles of the radius 2
    let ground = Surface::Plane { frame: Frame::WORLD };
    let line = |x: f64, y: f64, way: Vec3| Segment {
        curve: Curve::Line { origin: Vec3::new(x, y, 0.0), direction: way },
        start: 0.0,
        end: 8.0,
    };
    let arc = |x: f64, start: f64| Segment {
        curve: Curve::Circle { frame: at(x, 0.0, 0.0), radius: 2.0 },
        start,
        end: start + PI,
    };
    let sides = [line(0.0, -2.0, Vec3::X), arc(8.0, -PI / 2.0), line(8.0, 2.0, -Vec3::X), arc(0.0, PI / 2.0)];
    let mut points = Vec::new();
    for (side, steps) in sides.iter().zip([1, 24, 3, 24]) {
        let at = |i: usize| side.start + (side.end - side.start) * i as f64 / steps as f64;
        points.extend((0..steps).map(|i| side.curve.point(at(i))));
    }
    let grounds = [Ground::new(&ground)];
    // The ring of points can begin anywhere
    for first in [0, 1, 7, 40] {
        let mut ring = points.clone();
        ring.rotate_left(first);
        ring.push(ring[0]);
        let found = trace(&ring, None, &[&grounds[0]], &sides.each_ref()).unwrap();
        let mut lengths: Vec<f64> = found.iter().map(|traced| traced.length).collect();
        lengths.sort_by(f64::total_cmp);
        assert_eq!(lengths.len(), 4);
        assert!(lengths.iter().zip([TAU, TAU, 8.0, 8.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{lengths:?}");
    }
}

#[test]
fn free_borders_that_are_no_circles() {
    // A parabola, with steps of different lengths. The spline stays close to it between the points, too.
    let ground = [Surface::Plane { frame: Frame::WORLD }];
    let place = |x: f64| Vec3::new(x, x * x / 10.0, 0.0);
    let points: Vec<Vec3> = (0..=12).map(|i| place(0.25 * i as f64 + 0.08 * (i % 2) as f64)).collect();
    let found = traced(&ground, &points, Some([points[0], points[12]]), &[]);
    let off = farthest(&found, &|p| place(p.x));
    assert!(off < 4e-5, "{off}");
    // The length of y = x²/10 from 0 to 3.
    let slope = 0.6f64;
    let wanted = 2.5 * (slope * slope.hypot(1.0) + slope.asinh());
    assert!((found[0].length - wanted).abs() < 1e-5, "{} instead of {wanted}", found[0].length);
    // An oval that runs around.
    let place = |angle: f64| {
        let out = 3.0 + 0.3 * (2.0 * angle).cos();
        Vec3::new(out * angle.cos(), out * angle.sin(), 0.0)
    };
    let mut points: Vec<Vec3> = (0..120).map(|i| place(TAU * i as f64 / 120.0)).collect();
    points.push(points[0]);
    let found = traced(&ground, &points, None, &[]);
    assert!(found[0].ring);
    let off = farthest(&found, &|p| place(p.y.atan2(p.x)));
    assert!(off < 2e-5, "{off}");
}

#[test]
fn a_free_border_that_is_almost_a_circle() {
    // Where a cylinder along y with radius 5 cuts another one along z with radius 4. A circle comes within 0.005 mm.
    let frame = Frame { origin: Vec3::new(0.0, 0.0, 0.0), ..Frame::WORLD };
    let ground = [Surface::Cylinder { frame, radius: 4.0 }];
    let place = |angle: f64| {
        let (x, y) = (4.0 * angle.cos(), 4.0 * angle.sin());
        Vec3::new(x, y, (25.0 - x * x).sqrt())
    };
    let points: Vec<Vec3> = (0..=40).map(|i| place(1.2 + 0.01 * i as f64)).collect();
    let found = traced(&ground, &points, Some([points[0], points[40]]), &[]);
    assert_eq!(found.len(), 1);
    let off = farthest(&found, &|p| place(p.y.atan2(p.x)));
    assert!(off < 1e-6, "{off}");
}

#[test]
fn an_ellipse_that_no_surface_tells() {
    let long = Vec3::new(0.6, 0.0, 0.8);
    let frame = Frame::new(Vec3::new(40.0, -7.0, 3.0), Vec3::new(-0.8, 0.0, 0.6), long).unwrap();
    for (major, minor) in [(3.0, 2.0), (3.0, 2.99), (3.0, 0.01), (3.0, 3.0 - 1e-7)] {
        let ellipse = Curve::Ellipse { frame, major, minor };
        // Neither the steps nor the beginning fit the axes.
        let mut points: Vec<Vec3> =
            (0..97).map(|i| TAU * i as f64 / 97.0 + 0.4).map(|t| ellipse.point(t + 0.1 * t.sin())).collect();
        points.push(points[0]);
        let found = traced(&[Surface::Plane { frame: Frame::WORLD }], &points, None, &[]);
        assert!(found.len() == 1 && found[0].ring, "{} pieces", found.len());
        match &found[0].segment.curve {
            Curve::Ellipse { frame: own, major: a, minor: b } => {
                assert!((a - major).abs() < 1e-9 && (b - minor).abs() < 1e-9, "{a} and {b}");
                assert!((own.origin - frame.origin).length() < 1e-9 && own.x.dot(long).abs() > 1.0 - 1e-9, "{own:?}");
            }
            Curve::Circle { radius, .. } => assert!(minor > 2.999 && (radius - major).abs() < 1e-6, "{radius}"),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_turn_tighter_than_the_facets_are_fine_is_no_corner() {
    // A bar along z, and a thin rod along x that comes out of it at a small angle. The curve in which they meet runs
    // around the rod, and at the highest line of the rod it turns with a radius of 0.0073 mm.
    let (bar, rod, under) = (1.5, 0.1, 0.004);
    let middle = bar - under - rod;
    let place = |under: f64, angle: f64| {
        let y = bar - under - rod * (1.0 - angle.cos());
        Vec3::new((bar * bar - y * y).sqrt(), y, rod * angle.sin())
    };
    let axis = Frame::around(Vec3::new(0.0, middle, 0.0), Vec3::X).unwrap();
    let surfaces =
        [Surface::Cylinder { frame: Frame::WORLD, radius: bar }, Surface::Cylinder { frame: axis, radius: rod }];
    for count in [300, 60] {
        // The facets are up to 0.002 mm beside the surfaces, each point by another amount
        let beside = |i: i32| 0.0004 * f64::from((7 * i).rem_euclid(11) - 5);
        let step = TAU / f64::from(count);
        let mut points: Vec<Vec3> = (0..count).map(|i| place(under + beside(i), step * (f64::from(i) + 0.5))).collect();
        points.push(points[0]);
        let found = traced(&surfaces, &points, None, &[]);
        assert!(found.len() == 1 && found[0].ring, "{} pieces", found.len());
        // The nearest place of the curve, step by step along it
        let nearest = |p: Vec3| {
            (0..6).fold((p.z.atan2(p.y - middle), p), |(angle, _), _| {
                let q = place(under, angle);
                let along = Vec3::new(q.y * rod * angle.sin() / q.x, -rod * angle.sin(), rod * angle.cos());
                (angle + (p - q).dot(along) / along.dot(along), q)
            })
        };
        let off = farthest(&found, &|p| nearest(p).1);
        assert!(off < 1e-6, "{count} points: {off} mm beside the curve");
        let fine: Vec<Vec3> = (0..=100_000).map(|i| place(under, TAU * f64::from(i) / 1e5)).collect();
        let long: f64 = fine.windows(2).map(|p| (p[1] - p[0]).length()).sum();
        assert!((found[0].length - long).abs() < 1e-6, "{} instead of {long}", found[0].length);
    }
}

#[test]
fn an_edge_that_begins_where_its_surfaces_touch() {
    // Viviani's curve: a bar that reaches from the middle of a ball to its side touches it there from within. The corner
    // lies in that place, and the first mesh point so close to it that the surfaces hardly cross between the two.
    let place = |t: f64| Vec3::new(1.0 + t.cos(), t.sin(), 2.0 * (t / 2.0).sin());
    let surfaces = [
        Surface::Sphere { frame: Frame::WORLD, radius: 2.0 },
        Surface::Cylinder { frame: at(1.0, 0.0, 0.0), radius: 1.0 },
    ];
    let nearest = |p: Vec3| {
        let begin = p.y.atan2(p.x - 1.0).rem_euclid(TAU);
        // Close to the corner the angle does not tell on which end of the curve the place is
        let along = |begin: f64| {
            (0..6).fold((begin, p), |(t, _), _| {
                let way = Vec3::new(-t.sin(), t.cos(), (t / 2.0).cos());
                (t + (p - place(t)).dot(way) / way.dot(way), place(t))
            })
        };
        let all = [begin, begin - TAU, begin + TAU].map(|begin| along(begin).1);
        all.into_iter().min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length())).unwrap()
    };
    // From the corner on, up to it, and once around from the corner to itself
    let some: Vec<f64> = [0.0, 0.02].into_iter().chain((1..=15).map(|i| 0.1 * f64::from(i))).collect();
    let back: Vec<f64> = some.iter().rev().copied().collect();
    let around = some.iter().copied().chain((16..=47).map(|i| 0.1 * f64::from(i))).chain(back.iter().map(|t| TAU - t));
    for row in [some.clone(), back.clone(), around.collect()] {
        // The points lie up to 0.0008 mm beside the curve, the closer to the corner the less
        let beside = |i: usize, t: f64| Vec3::Z * (0.0004 * ((7 * i % 5) as f64 - 2.0) * (t / 2.0).sin().abs());
        let points: Vec<Vec3> = row.iter().enumerate().map(|(i, &t)| place(t) + beside(i, t)).collect();
        let (first, last) = (row[0], row[row.len() - 1]);
        let found = traced(&surfaces, &points, Some([place(first), place(last)]), &[]);
        let off = farthest(&found, &nearest);
        assert!(off < 1e-6, "{off} mm beside the curve");
        let fine: Vec<Vec3> = (0..=100_000).map(|i| place(first + (last - first) * f64::from(i) / 1e5)).collect();
        let long: f64 = fine.windows(2).map(|p| (p[1] - p[0]).length()).sum();
        assert!((found[0].length - long).abs() < 1e-6, "{} instead of {long}", found[0].length);
    }
}

/// Traces an edge from its first place to its last, back again, and with its surfaces the other way round. Each time it has
/// to stay on the curve to whose nearest place `near` leads, and to run in one direction. Its points lie a little beside.
fn both_ways(name: &str, mut surfaces: [Surface; 2], mut row: Vec<Vec3>, near: &dyn Fn(Vec3) -> Vec3) {
    let long: f64 = row.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    for turned in 0..4 {
        let last = row.len() - 1;
        let beside = |i: usize| Vec3::Z * (0.0004 * ((7 * i % 5) as f64 - 2.0) * f64::from(i % last != 0));
        let points: Vec<Vec3> = row.iter().enumerate().map(|(i, &p)| p + beside(i)).collect();
        let found = traced(&surfaces, &points, Some([row[0], row[last]]), &[]);
        let off = farthest(&found, near);
        assert!(off < 1e-6, "{name}, {turned}: {off} mm beside the curve");
        assert!((found[0].length - long).abs() < 0.01, "{name}, {turned}: {} instead of {long}", found[0].length);
        let Segment { curve, start, end } = &found[0].segment;
        let count = 20 * last;
        let places: Vec<Vec3> =
            (0..=count).map(|i| curve.point(start + (end - start) * i as f64 / count as f64)).collect();
        for (i, step) in places.windows(2).enumerate() {
            let along = row[i / 20 + 1] - row[i / 20];
            assert!((step[1] - step[0]).dot(along) > 0.0, "{name}, {turned}: it runs back at {:?}", step[0]);
        }
        row.reverse();
        if turned == 1 {
            surfaces.reverse();
        }
    }
}

#[test]
fn an_edge_that_ends_in_the_tip_of_its_surfaces() {
    // Two leaves with the same long sides. Both shrink to one point there, and the normal that a surface has in it is that
    // of the line which comes to it straight, not of its sides.
    let v = Vec3::new;
    let bent = |points: [Vec3; 3]| {
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        Spline { degree: 2, knots, points: points.to_vec(), weights: Vec::new() }
    };
    let (a, b, tip) = (v(8.0, -3.0, 0.0), v(8.0, 3.0, 0.0), v(50.0, 0.0, 34.0));
    let sides = [bent([b, v(33.0, 14.0, 8.0), tip]), bent([tip, v(33.0, -14.0, 8.0), a])];
    let leaf = |high: f64| {
        let foot = bent([a, v(8.0 - high, 0.0, 2.0 * high), b]);
        let border = [foot, sides[0].clone(), sides[1].clone()].map(whole);
        Surface::Spline(Arc::new(coons(&border, Blend::Even).unwrap()))
    };
    for side in &sides {
        let row = (0..=30).map(|i| side.point(f64::from(i) / 30.0)).collect();
        let near = |p: Vec3| side.point(side.nearest_from(p, 0.5));
        both_ways("leaf", [leaf(3.0), leaf(-1.0)], row, &near);
    }
    // A cone that stands on its tip, and a bar whose side goes through the tip and lies there along the axis of the cone
    let (half_angle, radius) = (0.5f64, 5.0f64);
    let slope = half_angle.tan();
    let cone = Surface::Cone { frame: at(0.0, 0.0, 2.0 / slope), radius: 2.0, half_angle };
    let bar = Surface::Cylinder { frame: Frame::around(v(radius, 0.0, 0.0), Vec3::Y).unwrap(), radius };
    // How far x and y are out at a height, for each millimetre of it
    let out = |z: f64| {
        let x = z / (radius + (radius * radius - z * z).sqrt());
        (x, (slope * slope - x * x).sqrt())
    };
    let place = |z: f64| v(out(z).0 * z, out(z).1 * z, z);
    let near = |p: Vec3| {
        let nearer = |z: f64, _: i32| {
            let (x, y) = out(z);
            let along = z / (radius * radius - z * z).sqrt();
            let way = v(along, (slope * slope - x * along) / y, 1.0);
            (z + (p - place(z)).dot(way) / way.dot(way)).max(0.0)
        };
        place((0..8).fold(p.z.max(0.0), nearer))
    };
    let row = (0..=20).map(|i| place(3.0 * f64::from(i) / 20.0)).collect();
    both_ways("cone", [cone, bar], row, &near);
}

#[test]
fn a_straight_side_between_the_ends_of_a_bent_one() {
    // The side has no mesh point but its ends, and the stored curve goes through both
    let (start, end) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0));
    let plane = Surface::Plane { frame: Frame::WORLD };
    for high in [0.5, 30.0] {
        let points = vec![start, Vec3::new(0.0, high, 0.0), Vec3::new(10.0, high, 0.0), end];
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let bent = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
        let found = traced(&[plane.clone()], &[start, end], Some([start, end]), &[bent.clone()]);
        assert!(matches!(found[0].segment.curve, Curve::Line { .. }), "{:?}", found[0].segment);
        assert!((found[0].length - 10.0).abs() < 1e-9);
        let along: Vec<Vec3> = (0..=200).map(|i| bent.point(f64::from(i) / 200.0)).collect();
        let found = traced(&[plane.clone()], &along, Some([start, end]), &[bent]);
        assert!(matches!(found[0].segment.curve, Curve::Spline(_)));
    }
}

#[test]
fn a_closed_spline_that_begins_a_hair_before_a_knot() {
    let (ring, _) = stored_ring();
    // 100 mm away, as in a part: there a piece as short as the hair holds no direction
    let ring = Spline { points: ring.points.iter().map(|p| *p * 30.0).collect(), ..ring };
    let (first, last) = ring.domain();
    let knot = ring.knots.iter().copied().find(|knot| *knot > first).unwrap();
    for hair in [2e-12, 2e-11] {
        let mut at = [knot - hair * (last - first), last + knot - first - hair * (last - first)];
        let longer = beyond_its_end(&ring, &mut at).unwrap();
        let mut knots = longer.knots.clone();
        knots.dedup();
        assert!(knots.windows(2).all(|pair| pair[1] - pair[0] > 1e-6 * (last - first)), "{knots:?}");
        // The hair is 570 mm times 2e-11 at most
        assert!((longer.point(at[0]) - longer.point(at[1])).length() < 2e-8);
    }
}
