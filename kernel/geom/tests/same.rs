// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces that are the same one however they are written, and surfaces that are not.

use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

struct Random(u64);

impl Random {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn vector(&mut self, size: f64) -> Vec3 {
        Vec3::new(self.between(-size, size), self.between(-size, size), self.between(-size, size))
    }

    fn surface(&mut self, number: usize) -> Surface {
        let frame = Frame::new(self.vector(100.0), self.vector(1.0), self.vector(1.0)).unwrap();
        let radius = self.between(0.1, 50.0);
        match number % 5 {
            0 => Surface::Plane { frame },
            1 => Surface::Cylinder { frame, radius },
            2 => {
                let half_angle = self.between(0.02, 1.5) * if self.between(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
                Surface::Cone { frame, radius, half_angle }
            }
            3 => Surface::Sphere { frame, radius },
            _ => Surface::Torus { frame, major: radius, minor: self.between(0.1, 60.0) },
        }
    }

    /// The same points in other words.
    fn rewritten(&mut self, surface: &Surface) -> Surface {
        let (turn, slide, back) = (self.between(0.0, TAU), self.between(-200.0, 200.0), self.between(0.0, 1.0) < 0.5);
        let around = |frame: &Frame, along: f64| {
            let x = frame.x * turn.cos() + frame.y * turn.sin();
            let z = if back { -frame.z } else { frame.z };
            Frame::new(frame.origin + frame.z * along, z, x).unwrap()
        };
        match surface {
            Surface::Plane { frame } => {
                let origin = frame.origin + frame.x * slide + frame.y * self.between(-200.0, 200.0);
                Surface::Plane { frame: Frame { origin, ..around(frame, 0.0) } }
            }
            Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: around(frame, slide), radius: *radius },
            Surface::Cone { frame, radius, half_angle } => {
                let radius = radius + slide * half_angle.tan();
                let half_angle = if back { -half_angle } else { *half_angle };
                // Beyond the tip the radius is negative; from there the cone opens the other way.
                let (radius, half_angle) = if radius < 0.0 { (-radius, -half_angle) } else { (radius, half_angle) };
                Surface::Cone { frame: around(frame, slide), radius, half_angle }
            }
            Surface::Sphere { frame, radius } => {
                let other = Frame::new(frame.origin, self.vector(1.0), self.vector(1.0)).unwrap();
                Surface::Sphere { frame: other, radius: *radius }
            }
            Surface::Torus { frame, major, minor } => {
                Surface::Torus { frame: around(frame, 0.0), major: *major, minor: *minor }
            }
            Surface::Spline(_) => unreachable!(),
        }
    }

    /// Moved, tilted and resized by about `size` millimetres.
    fn disturbed(&mut self, surface: &Surface, size: f64) -> Surface {
        let part = |random: &mut Random| random.between(0.0, 1.0).powi(3) * size;
        let tilt = if self.between(0.0, 1.0) < 0.5 { part(self) / 1000.0 } else { 0.0 };
        let (shift, tilt, wider, angle) = (part(self), self.vector(tilt), part(self), part(self) / 1000.0);
        let shift = self.vector(shift);
        let put = |frame: &Frame| Frame::new(frame.origin + shift, frame.z + tilt, frame.x).unwrap();
        match surface {
            Surface::Plane { frame } => Surface::Plane { frame: put(frame) },
            Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: put(frame), radius: radius + wider },
            Surface::Cone { frame, radius, half_angle } => {
                Surface::Cone { frame: put(frame), radius: radius + wider, half_angle: half_angle + angle }
            }
            Surface::Sphere { frame, radius } => Surface::Sphere { frame: put(frame), radius: radius + wider },
            Surface::Torus { frame, major, minor } => {
                Surface::Torus { frame: put(frame), major: major + wider, minor: minor - angle }
            }
            Surface::Spline(_) => unreachable!(),
        }
    }
}

/// How far points of `a` within 1 m of its origin, or of where a cone passes closest to it, lie from `b` at most.
fn farthest(random: &mut Random, a: &Surface, b: &Surface) -> f64 {
    let mut most = 0.0f64;
    for i in 0..400 {
        // Half of them as far out as they get.
        let far = if i % 2 == 0 { 1000.0 } else { random.between(0.0, 1000.0) };
        let (u, side) = (random.between(0.0, TAU), if i % 4 < 2 { -1.0 } else { 1.0 });
        let p = match a {
            Surface::Plane { .. } => a.point(far * u.cos(), far * u.sin()),
            Surface::Cylinder { .. } => a.point(u, side * far),
            Surface::Cone { radius, half_angle, .. } => {
                let (sin, cos) = half_angle.sin_cos();
                a.point(u, side * far * cos - radius * sin * cos)
            }
            _ => a.point(u, random.between(0.0, TAU)),
        };
        most = most.max(b.nearest(p).distance.abs());
    }
    most
}

#[test]
fn words_do_not_matter() {
    let mut random = Random(1);
    for number in 0..20_000 {
        let surface = random.surface(number);
        let other = random.rewritten(&surface);
        for (a, b) in [(&surface, &other), (&other, &surface), (&surface, &surface)] {
            let gap = a.same(b).unwrap_or_else(|| panic!("{a:?} {b:?}"));
            assert!(gap < 1e-9, "{gap:e} {a:?} {b:?}");
        }
    }
}

#[test]
fn the_same_means_nowhere_farther_than_a_millionth() {
    let mut random = Random(2);
    let (mut same, mut different) = ([0; 5], [0; 5]);
    for number in 0..10_000 {
        let surface = random.surface(number);
        let near = random.disturbed(&surface, 3e-6);
        let other = random.rewritten(&near);
        let gap = surface.same(&other);
        assert_eq!(gap.is_some(), other.same(&surface).is_some(), "{surface:?} {other:?}");
        let found = farthest(&mut random, &surface, &other).max(farthest(&mut random, &other, &surface));
        if let Some(gap) = gap {
            assert!(gap <= 1e-6 && found <= gap + 1e-9, "{found:e} is more than {gap:e}: {surface:?} {other:?}");
            same[number % 5] += 1;
        } else {
            // The gap adds up what can hardly come together in one point, so it may be a few times too large.
            assert!(found > 0.25e-6, "only {found:e} apart: {surface:?} {other:?}");
            different[number % 5] += 1;
        }
    }
    println!("same {same:?}, different {different:?}");
    assert!(same.iter().chain(&different).all(|count| *count > 200), "{same:?} {different:?}");
}

#[test]
fn kinds_differ() {
    let mut random = Random(3);
    let all: Vec<Surface> = (0..5).map(|number| random.surface(number)).collect();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate() {
            assert_eq!(a.same(b).is_some(), i == j);
        }
    }
}

/// A surface with weights through four quarters of circles.
fn vase() -> SplineSurface {
    let curves = [(0.0, 3.0), (2.0, 4.0), (5.0, 2.0), (9.0, 6.0)].map(|(height, radius)| {
        let frame = Frame { origin: Vec3::new(radius / 9.0, 0.0, height), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: 1.5 }.to_spline()
    });
    SplineSurface::through(&curves, false, None, None).unwrap()
}

#[test]
fn spline_surfaces_turned_round() {
    let vase = vase();
    let spline = |surface: &SplineSurface| Surface::Spline(Arc::new(surface.clone()));
    let mut ways = vec![vase.clone(), vase.reversed_u(), vase.reversed_v(), vase.reversed_u().reversed_v()];
    ways.extend(ways.clone().iter().map(|way| way.swapped()));
    for a in &ways {
        for b in &ways {
            assert!(spline(a).same(&spline(b)).is_some_and(|gap| gap < 1e-12));
        }
        let mut other = a.clone();
        other.points[5].y += 4e-7;
        assert!(spline(&vase).same(&spline(&other)).is_some_and(|gap| (gap - 4e-7).abs() < 1e-12));
        other.points[5].y += 1e-6;
        assert_eq!(spline(&vase).same(&spline(&other)), None);
    }
    let changed = |change: fn(&mut SplineSurface)| {
        let mut other = vase.clone();
        change(&mut other);
        spline(&vase).same(&spline(&other))
    };
    // Other numbers for the same places, and the same ratio of the weights.
    assert!(changed(|other| other.knots_u.iter_mut().for_each(|knot| *knot = 7.0 + *knot * 3.0)).is_some());
    assert!(changed(|other| other.weights.iter_mut().for_each(|weight| *weight *= 3.0)).is_some());
    assert_eq!(changed(|other| other.weights[4] *= 1.001), None);
    assert_eq!(changed(|other| other.knots_v[4] += 0.001), None);
    assert_eq!(spline(&vase).same(&spline(&vase.piece((0.0, 0.5), (0.0, 1.0)))), None);
}

#[test]
fn flat_spline_surfaces_are_planes() {
    let mut random = Random(4);
    let wave = |i: usize| Vec3::new(i as f64 * 3.0, [0.0, 2.0, -1.0, 0.5, 4.0][i], 0.0);
    let curve = geom::Spline::through(&[0, 1, 2, 3, 4].map(wave), None, None).unwrap();
    for number in 0..200 {
        let frame = Frame::new(random.vector(100.0), random.vector(1.0), random.vector(1.0)).unwrap();
        let mut flat = SplineSurface::extruded(&curve, Vec3::new(1.0, 20.0, 0.0));
        flat.points.iter_mut().for_each(|p| *p = frame.point(*p));
        let mut flat = if number % 2 == 0 { flat } else { flat.reversed_v() };
        let plane = Surface::Plane { frame };
        let plain = Surface::Spline(Arc::new(flat.clone())).plain();
        let Surface::Plane { frame: found } = &plain else { panic!("{plain:?}") };
        assert!(plain.same(&plane).is_some_and(|gap| gap < 1e-9), "{plain:?} {plane:?}");
        assert!(found.z.dot(flat.normal(1.0, 0.5).unwrap()) > 0.999);
        assert!((found.x.cross(found.y) - found.z).length() < 1e-15);
        flat.points[3] = flat.points[3] + frame.z * 1e-4;
        assert!(matches!(Surface::Spline(Arc::new(flat)).plain(), Surface::Spline(_)));
    }
    let vase = Surface::Spline(Arc::new(vase()));
    assert_eq!(vase.clone().plain(), vase);
}
