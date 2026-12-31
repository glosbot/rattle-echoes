// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines get their names back. What each of them is, is known, because the test makes the spline from the shape.

use geom::recognise::{closest, curve, surface, surface_between};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface, patches::as_spline};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// Numbers that look random and are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn way(&mut self) -> Vec3 {
        let mut one = || self.between(-1.0, 1.0);
        Vec3::new(one(), one(), one() + 0.01)
    }

    fn frame(&mut self, far: f64) -> Frame {
        let origin = self.way() * far;
        Frame::new(origin, self.way(), self.way()).unwrap()
    }
}

fn spline(curve: Spline) -> Segment {
    let (start, end) = curve.domain();
    Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
}

fn sheet(surface: &Surface, u: (f64, f64), v: (f64, f64)) -> Surface {
    Surface::Spline(Arc::new(as_spline(surface, u, v).unwrap()))
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}, but {:e} beside it", (a - b).abs());
}

/// Both walk the same way: the ends agree, and the middle of the one lies on the other.
fn same_way(one: &Segment, two: &Segment, by: f64) {
    near((one.start_point() - two.start_point()).length(), 0.0, by);
    near((one.end_point() - two.end_point()).length(), 0.0, by);
    near(one.length(), two.length(), by);
    for k in 1..8 {
        let p = one.curve.point(one.start + (one.end - one.start) * f64::from(k) / 8.0);
        near((two.curve.point(two.nearest(p)) - p).length(), 0.0, by);
    }
}

#[test]
fn lines_circles_and_ellipses_from_their_splines() {
    let mut dice = Dice(3);
    for round in 0..200 {
        let far = [0.0, 100.0, 10_000.0][round % 3];
        let frame = dice.frame(far);
        let size = 10f64.powf(dice.between(-1.0, 3.0));
        let (start, turn) = (dice.between(-3.0, 3.0), dice.between(0.05, TAU));
        let curve_of = [
            Curve::Line { origin: frame.origin, direction: frame.x },
            Curve::Circle { frame, radius: size },
            Curve::Ellipse { frame, major: size, minor: size * dice.between(0.1, 0.95) },
        ];
        // Seen from 10 m away the last digits of a place are 2e-12 mm. A short arc says little about its middle, but
        // it stays the same arc.
        let by = 1e-9 * (1.0 + size) + 1e-11 * far;
        for (kind, original) in curve_of.into_iter().enumerate() {
            // A very short piece of an ellipse is a circle within the limit, too, and then rightly called one
            let turn = [size, turn, turn.max(0.6)][kind];
            let own = Segment { curve: original.clone(), start, end: start + turn };
            let written = spline(own.to_spline());
            for (written, own) in [(written.clone(), own.clone()), (written.reversed(), own.reversed())] {
                let known = curve(&written, 1e-6).unwrap().unwrap_or_else(|| panic!("round {round}, kind {kind}"));
                assert!(known.gap <= by, "round {round}, kind {kind}: {:e}", known.gap);
                same_way(&known.shape, &own, 10.0 * by);
                let fits = matches!(
                    (&known.shape.curve, kind),
                    (Curve::Line { .. }, 0) | (Curve::Circle { .. }, 1) | (Curve::Ellipse { .. }, 2)
                );
                assert!(fits, "round {round}: {:?} for kind {kind}", known.shape.curve);
                if let (Curve::Circle { radius, .. }, true) = (&known.shape.curve, turn > 1.0) {
                    near(*radius, size, 10.0 * by);
                }
                if let (Curve::Ellipse { major, minor, .. }, Curve::Ellipse { major: a, minor: b, .. }, true) =
                    (&known.shape.curve, &original, turn > 3.0)
                {
                    near(*major, *a, 100.0 * by);
                    near(*minor, *b, 100.0 * by);
                }
            }
        }
    }
}

#[test]
fn whole_turns_stay_closed() {
    let frame = Frame::around(Vec3::new(3.0, 4.0, 5.0), Vec3::new(1.0, 2.0, 2.0)).unwrap();
    for original in [Curve::Circle { frame, radius: 7.0 }, Curve::Ellipse { frame, major: 7.0, minor: 2.0 }] {
        let whole = spline(Segment { curve: original, start: 1.0, end: 1.0 + TAU }.to_spline());
        let known = curve(&whole, 1e-6).unwrap().unwrap().shape;
        assert_eq!(known.end - known.start, TAU);
        near((known.start_point() - whole.start_point()).length(), 0.0, 1e-9);
    }
}

/// A spline of degree 3 without weights is no exact circle. One of eight equal pieces lies beside it by the known
/// distance of the usual cubic arc of 45 degrees: 4.2e-6 of the radius.
#[test]
fn a_circle_without_weights_lies_near() {
    let radius = 100.0;
    let pull = 4.0 / 3.0 * (PI / 16.0).tan() * radius;
    let at = |k: usize| Vec3::new((k as f64 * PI / 4.0).cos(), (k as f64 * PI / 4.0).sin(), 0.0);
    let mut points = vec![at(0) * radius];
    let mut knots = vec![0.0; 4];
    for k in 0..8 {
        let ahead = |p: Vec3| Vec3::new(-p.y, p.x, 0.0) * pull;
        points.extend([at(k) * radius + ahead(at(k)), at(k + 1) * radius - ahead(at(k + 1)), at(k + 1) * radius]);
        knots.extend([k as f64 + 1.0; 3]);
    }
    knots.push(8.0);
    let written = spline(Spline { degree: 3, knots, points, weights: Vec::new() });
    assert_eq!(curve(&written, 1e-5).unwrap(), None);
    let known = curve(&written, 1e-3).unwrap().unwrap();
    assert!(matches!(known.shape.curve, Curve::Circle { .. }));
    // The true curve is up to 4.2e-4 mm outside; the nearest circle halves that
    assert!(known.gap > 2.0e-4 && known.gap < 2.4e-4, "{}", known.gap);
}

#[test]
fn what_is_no_line_circle_or_ellipse() {
    // A parabola, a wave, a line that turns back, a circle that turns back, and a curve that leaves its plane
    let bezier = |points: Vec<Vec3>| {
        let p = points.len() - 1;
        spline(Spline { degree: p, knots: [vec![0.0; p + 1], vec![1.0; p + 1]].concat(), points, weights: Vec::new() })
    };
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let parabola = bezier(vec![at(0.0, 0.0), at(5.0, 10.0), at(10.0, 0.0)]);
    let wave = bezier(vec![at(0.0, 0.0), at(3.0, 4.0), at(6.0, -4.0), at(9.0, 0.0)]);
    let back = bezier(vec![at(0.0, 0.0), at(10.0, 0.0), at(4.0, 0.0)]);
    let bent = bezier(vec![at(0.0, 0.0), at(3.0, 4.0), at(6.0, 4.0), Vec3::new(9.0, 0.0, 3.0)]);
    for (number, other) in [parabola, wave, back, bent].iter().enumerate() {
        assert_eq!(curve(other, 1e-4).unwrap(), None, "number {number}");
    }
    let arc = |start: f64, end: f64| Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 }, start, end };
    let turning = Spline::joined(&[arc(0.0, 2.0), arc(2.0, 1.0)], 1e-6).unwrap();
    assert_eq!(curve(&spline(turning), 1e-4).unwrap(), None);
    // Smaller than the distance, it could be anything
    let crumb = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5e-4 }, start: 0.0, end: TAU };
    assert_eq!(curve(&spline(crumb.to_spline()), 1e-2).unwrap(), None);
    // Wrong input
    assert_eq!(curve(&spline(crumb.to_spline()), 0.0).unwrap_err().fault, Fault::Refused);
    let broken = Spline { degree: 3, knots: vec![0.0; 3], points: vec![Vec3::ZERO], weights: Vec::new() };
    let broken = Segment { curve: Curve::Spline(Arc::new(broken)), start: 0.0, end: 1.0 };
    assert_eq!(curve(&broken, 1e-6).unwrap_err().fault, Fault::Refused);
    // What has a name keeps it
    let plain = arc(0.0, 1.0);
    assert_eq!(curve(&plain, 1e-6).unwrap().unwrap().shape, plain);
}

fn kind(surface: &Surface) -> usize {
    match surface {
        Surface::Plane { .. } => 0,
        Surface::Cylinder { .. } => 1,
        Surface::Cone { .. } => 2,
        Surface::Sphere { .. } => 3,
        Surface::Torus { .. } => 4,
        Surface::Spline(_) => 5,
    }
}

/// The spline lies on the surface that was found, measured at places that the search did not use.
fn lies_on(written: &Surface, found: &Surface, by: f64) {
    let Surface::Spline(own) = written else { return };
    let (u, v) = (own.domain_u(), own.domain_v());
    for i in 0..=40 {
        for j in 0..=40 {
            let part = |(a, b): (f64, f64), k: i32| a + (b - a) * f64::from(k) / 40.0;
            let far = found.nearest(own.point(part(u, i), part(v, j))).distance.abs();
            assert!(far <= by, "{far:e} beside {found:?}");
        }
    }
}

#[test]
fn planes_cylinders_cones_balls_and_rings_from_their_splines() {
    let mut dice = Dice(11);
    for round in 0..120 {
        let far = [0.0, 100.0, 10_000.0][round % 3];
        let frame = dice.frame(far);
        let size = 10f64.powf(dice.between(-1.0, 2.5));
        let start = dice.between(-3.0, 3.0);
        let turn = if round % 4 == 0 { TAU } else { dice.between(0.3, 6.0) };
        let u = (start, start + turn);
        let height = (0.1 * size, size * dice.between(0.3, 3.0));
        let half_angle = dice.between(0.1, 1.3);
        let bow = (dice.between(-1.4, 0.0), dice.between(0.2, 1.5));
        let shapes = [
            (Surface::Plane { frame }, (-size, size), height),
            (Surface::Cylinder { frame, radius: size }, u, height),
            (Surface::Cone { frame, radius: 0.0, half_angle }, u, height),
            (Surface::Sphere { frame, radius: size }, u, bow),
            (Surface::Torus { frame, major: size, minor: size * dice.between(0.05, 0.9) }, u, (start, start + turn)),
        ];
        let by = 1e-9 * (1.0 + size) + 1e-11 * far;
        for (number, (original, u, v)) in shapes.iter().enumerate() {
            let written = sheet(original, *u, *v);
            let known = surface(&written, 1e-6).unwrap().unwrap_or_else(|| panic!("round {round}, kind {number}"));
            assert_eq!(kind(&known.shape), number, "round {round}");
            assert!(known.gap <= 1e-7, "round {round}, kind {number}: {:e}", known.gap);
            lies_on(&written, &known.shape, by);
            // The sizes themselves, where the piece is large enough to tell them
            match (&known.shape, original) {
                (Surface::Cylinder { radius, .. }, Surface::Cylinder { radius: other, .. })
                | (Surface::Sphere { radius, .. }, Surface::Sphere { radius: other, .. }) => {
                    near(*radius, *other, 1e3 * by);
                }
                (Surface::Torus { major, minor, .. }, Surface::Torus { major: a, minor: b, .. }) => {
                    near(*major, *a, 1e3 * by);
                    near(*minor, *b, 1e3 * by);
                }
                (Surface::Cone { half_angle, .. }, Surface::Cone { half_angle: other, .. }) => {
                    near(*half_angle, *other, 1e3 * by / size);
                }
                _ => {}
            }
        }
    }
}

/// A cone from its tip on, a whole ball from pole to pole, and a whole ring.
#[test]
fn sides_that_are_a_point() {
    let frame = Frame::around(Vec3::new(50.0, -20.0, 10.0), Vec3::new(1.0, 1.0, 1.0)).unwrap();
    let cone = Surface::Cone { frame, radius: 0.0, half_angle: 0.4 };
    let known = surface(&sheet(&cone, (0.0, TAU), (0.0, 30.0)), 1e-6).unwrap().unwrap();
    assert!(cone.same(&known.shape).is_some(), "{known:?}");
    let ball = Surface::Sphere { frame, radius: 12.0 };
    let known = surface(&sheet(&ball, (0.0, TAU), (-FRAC_PI_2, FRAC_PI_2)), 1e-6).unwrap().unwrap();
    assert!(ball.same(&known.shape).is_some(), "{known:?}");
    let ring = Surface::Torus { frame, major: 12.0, minor: 5.0 };
    let known = surface(&sheet(&ring, (0.0, TAU), (0.0, TAU)), 1e-6).unwrap().unwrap();
    assert!(ring.same(&known.shape).is_some(), "{known:?}");
}

/// One point of the net is pulled out by a known way: the gap is never smaller than what is measured, and hardly larger.
#[test]
fn the_gap_is_a_bound() {
    let frame = Frame::around(Vec3::new(5.0, 6.0, 7.0), Vec3::new(0.0, 1.0, 3.0)).unwrap();
    for original in [
        Surface::Plane { frame },
        Surface::Cylinder { frame, radius: 20.0 },
        Surface::Cone { frame, radius: 20.0, half_angle: 0.3 },
        Surface::Sphere { frame, radius: 20.0 },
        Surface::Torus { frame, major: 20.0, minor: 6.0 },
    ] {
        let mut own = as_spline(&original, (0.1, 1.4), (0.1, 1.4)).unwrap().raised(3, 3);
        let middle = own.points.len() / 2;
        let normal = original.normal(0.7, 0.7).unwrap();
        own.points[middle] = own.points[middle] + normal * 0.01;
        let written = Surface::Spline(Arc::new(own.clone()));
        assert_eq!(surface(&written, 1e-5).unwrap(), None);
        let Some(known) = surface(&written, 0.02).unwrap() else { panic!("{original:?}") };
        let mut most = 0.0f64;
        for i in 0..=100 {
            for j in 0..=100 {
                let ((a, b), (c, d)) = (own.domain_u(), own.domain_v());
                let p = own.point(a + (b - a) * f64::from(i) / 100.0, c + (d - c) * f64::from(j) / 100.0);
                most = most.max(known.shape.nearest(p).distance.abs());
            }
        }
        assert!(known.gap >= most - 1e-12 && known.gap <= 1.06 * most + 1e-9, "{} beside {most}", known.gap);
    }
}

#[test]
fn an_exact_kind_goes_before_a_simpler_one_that_lies_near() {
    // Within 0.01 mm this cone is a cylinder, too
    let cone = Surface::Cone { frame: Frame::WORLD, radius: 10.0, half_angle: 0.0005 };
    let known = surface(&sheet(&cone, (0.0, 3.0), (0.0, 10.0)), 0.01).unwrap().unwrap();
    assert_eq!(kind(&known.shape), 2);
}

#[test]
fn what_is_none_of_the_five() {
    let ellipse =
        Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 10.0, minor: 9.9 }, start: 0.0, end: 2.0 };
    let wall = SplineSurface::extruded(&ellipse.to_spline(), Vec3::new(0.0, 0.0, 10.0));
    let egg = {
        let mut ball =
            as_spline(&Surface::Sphere { frame: Frame::WORLD, radius: 10.0 }, (0.0, 2.0), (-1.0, 1.0)).unwrap();
        ball.points.iter_mut().for_each(|p| p.z *= 1.05);
        ball
    };
    for other in [wall, egg] {
        let other = Surface::Spline(Arc::new(other));
        assert_eq!(surface(&other, 1e-3).unwrap(), None);
        // `closest` says how much is missing
        let near = closest(&other).unwrap().unwrap();
        assert!(near.gap > 1e-3 && near.gap < 0.5, "{near:?}");
    }
    // A strip that folds back onto itself lies in a plane and is no part of it
    let fold = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, Vec3::X * 10.0, Vec3::X * 2.0],
        weights: Vec::new(),
    };
    let folded = Surface::Spline(Arc::new(SplineSurface::extruded(&fold, Vec3::Y * 5.0)));
    assert_eq!(surface(&folded, 1e-3).unwrap(), None);
    // Wrong input
    assert_eq!(surface(&folded, f64::NAN).unwrap_err().fault, Fault::Refused);
    assert_eq!(surface_between(&folded, (0.5, 0.2), (0.0, 1.0), 1e-3).unwrap_err().fault, Fault::Refused);
    assert_eq!(surface_between(&folded, (0.0, 2.0), (0.0, 1.0), 1e-3).unwrap_err().fault, Fault::Refused);
}

/// Half of the surface is a cylinder, the other half goes on straight. A face on the first half lies on a cylinder.
#[test]
fn only_the_part_under_the_face_counts() {
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 8.0 }, start: 0.0, end: 1.5 };
    let end = arc.end_point();
    let on = Vec3::new(-end.y, end.x, 0.0) / 8.0;
    let line = Segment { curve: Curve::Line { origin: end, direction: on }, start: 0.0, end: 12.0 };
    let both = Spline::joined(&[arc, line], 1e-6).unwrap();
    let wall = Surface::Spline(Arc::new(SplineSurface::extruded(&both, Vec3::Z * 5.0)));
    assert_eq!(surface(&wall, 1e-4).unwrap(), None);
    let Surface::Spline(own) = &wall else { return };
    let (first, last) = own.domain_u();
    let knee = own.knots_u.iter().copied().find(|&u| (own.point(u, 0.0) - end).length() < 1e-9).unwrap();
    let height = own.domain_v();
    let round = surface_between(&wall, (first, knee), height, 1e-6).unwrap().unwrap();
    let Surface::Cylinder { radius, .. } = round.shape else { panic!("{round:?}") };
    near(radius, 8.0, 1e-9);
    let flat = surface_between(&wall, (knee, last), height, 1e-6).unwrap().unwrap();
    assert_eq!(kind(&flat.shape), 0);
}
