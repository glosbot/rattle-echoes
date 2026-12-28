// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving, boxes, lengths and areas of pieces, each against many points of the piece.

use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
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

    fn frame(&mut self) -> Frame {
        if self.between(0.0, 1.0) < 0.3 {
            return Frame { origin: self.vector(50.0), ..Frame::WORLD };
        }
        Frame::new(self.vector(50.0), self.vector(1.0), self.vector(1.0)).unwrap()
    }

    /// Both ends of a piece, in either order; angles may lie several turns away.
    fn range(&mut self, start: f64, size: f64) -> (f64, f64) {
        let from = self.between(-start, start);
        (from, from + self.between(-size, size))
    }

    fn matrix(&mut self, number: usize) -> (Matrix, f64) {
        let frame = self.frame();
        let scale = [1.0, -1.0, 0.1, -25.4][number % 4];
        let turn = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
        // -1 turns everything inside out, so the mirror comes with half a turn.
        let size = Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin: Vec3::ZERO };
        (size.then(&turn), scale)
    }

    fn piece(&mut self, number: usize) -> Segment {
        let frame = self.frame();
        let curve = match number % 4 {
            0 => Curve::Line { origin: frame.origin, direction: frame.x },
            1 => Curve::Circle { frame, radius: self.between(0.1, 30.0) },
            2 => Curve::Ellipse { frame, major: 20.0, minor: self.between(0.05, 20.0) },
            _ => Curve::Ellipse { frame, major: self.between(0.05, 20.0), minor: 20.0 },
        };
        let (start, end) = self.range(10.0, 6.28);
        Segment { curve, start, end }
    }

    /// A surface with a range of u and one of v.
    fn patch(&mut self, number: usize) -> (Surface, (f64, f64), (f64, f64)) {
        let frame = self.frame();
        let radius = self.between(0.1, 30.0);
        let (u, height) = (self.range(10.0, 6.28), self.range(30.0, 40.0));
        match number % 5 {
            0 => (Surface::Plane { frame }, height, self.range(30.0, 40.0)),
            1 => (Surface::Cylinder { frame, radius }, u, height),
            2 => {
                let half_angle = self.between(0.02, 1.5) * if self.between(-1.0, 1.0) < 0.0 { -1.0 } else { 1.0 };
                (Surface::Cone { frame, radius, half_angle }, u, height)
            }
            3 => (Surface::Sphere { frame, radius }, u, (self.between(-FRAC_PI_2, 0.0), self.between(0.0, FRAC_PI_2))),
            _ => (Surface::Torus { frame, major: radius, minor: self.between(0.1, 30.0) }, u, self.range(10.0, 6.28)),
        }
    }
}

/// Moves a box out to a point.
fn stretch(corners: &mut (Vec3, Vec3), p: Vec3) {
    let (low, high) = *corners;
    *corners = (
        Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
        Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
    );
}

/// The samples lie inside the box and reach its sides within `reach`.
fn compare_boxes(exact: (Vec3, Vec3), samples: (Vec3, Vec3), reach: f64, what: &dyn std::fmt::Debug) {
    let (below, above) = (samples.0 - exact.0, exact.1 - samples.1);
    for gap in [below.x, below.y, below.z, above.x, above.y, above.z] {
        assert!((-1e-12..=reach).contains(&gap), "{gap:e} (at most {reach:e}): {what:?}");
    }
}

/// Gauss's rule with five points on each of some equal steps.
fn integral(from: f64, to: f64, steps: usize, f: impl Fn(f64) -> f64) -> f64 {
    const RULE: [(f64, f64); 5] = [
        (-0.906179845938664, 0.236926885056189),
        (-0.538469310105683, 0.478628670499366),
        (0.0, 0.568888888888889),
        (0.538469310105683, 0.478628670499366),
        (0.906179845938664, 0.236926885056189),
    ];
    let half = (to - from) / steps as f64 / 2.0;
    let step = |i: usize| RULE.iter().map(|(x, w)| w * f(from + half * (2.0 * i as f64 + 1.0 + x))).sum::<f64>();
    (0..steps).map(step).sum::<f64>() * half
}

#[test]
fn box_and_length_of_a_piece_of_a_curve() {
    let mut random = Random(1);
    for number in 0..800 {
        let piece = random.piece(number);
        let (start, end) = (piece.start, piece.end);
        let mut samples = (piece.start_point(), piece.start_point());
        for i in 0..=400 {
            stretch(&mut samples, piece.curve.point(start + (end - start) * i as f64 / 400.0));
        }
        let step = (end - start) / 400.0;
        compare_boxes(piece.bounds(), samples, 30.0 * step * step / 8.0 + 1e-12, &piece);
        let speed = |t: f64| piece.curve.derivatives(t)[1].length();
        let length = integral(start, end, 3000, speed).abs();
        assert!((piece.length() - length).abs() < 1e-10, "{} is not {length}: {piece:?}", piece.length());
    }
}

#[test]
fn length_of_known_ellipses() {
    let whole = |major: f64, minor: f64| {
        let curve = Curve::Ellipse { frame: Frame::WORLD, major, minor };
        Segment { curve, start: 1.0, end: 1.0 + TAU }.length()
    };
    // The first is a circle, the last a line there and back; the middle one stands in tables of E(k) with k² = 3/4.
    assert!((whole(3.0, 3.0) - 3.0 * TAU).abs() < 1e-14);
    assert!((whole(2.0, 1.0) - 9.688448220547676).abs() < 1e-14);
    assert!((whole(1.0, 2.0) - 9.688448220547676).abs() < 1e-14);
    assert!((whole(1.0, 1e-9) - 4.0).abs() < 1e-13, "{:e}", whole(1.0, 1e-9) - 4.0);
}

#[test]
fn box_and_area_of_a_piece_of_a_surface() {
    let mut random = Random(2);
    for number in 0..600 {
        let (surface, u, v) = random.patch(number);
        let at = |range: (f64, f64), i: usize| range.0 + (range.1 - range.0) * i as f64 / 100.0;
        let mut samples = (surface.point(u.0, v.0), surface.point(u.0, v.0));
        for i in 0..=10200 {
            stretch(&mut samples, surface.point(at(u, i % 101), at(v, i / 101)));
        }
        let what = (&surface, u, v);
        // Radii reach 60 mm here, on a steep cone much more, and each step is 1/100 of a turn at most.
        let reach = match &surface {
            Surface::Cone { half_angle, .. } => 0.002 * (100.0 + 100.0 * half_angle.tan().abs()),
            _ => 0.1,
        };
        compare_boxes(surface.bounds(u, v), samples, reach, &what);
        // The element of area does not depend on u.
        let element = |v: f64| {
            let d = surface.derivatives(0.3, v);
            d.u.cross(d.v).length()
        };
        let area = integral(v.0, v.1, 4000, element).abs() * (u.1 - u.0).abs();
        let ours = surface.area(u, v);
        // Where a cone or a torus passes its axis, the element has a kink that costs the integral some digits.
        assert!((ours - area).abs() <= 1e-6 * area + 1e-9, "{ours} is not {area}: {what:?}");
    }
}

#[test]
fn moved_things_have_moved_points_and_normals() {
    let mut random = Random(3);
    for number in 0..4000 {
        let (matrix, scale) = random.matrix(number / 4);
        let size = scale.abs();
        let piece = random.piece(number);
        let moved = piece.moved(&matrix).unwrap();
        for i in 0..=8 {
            let t = i as f64 / 8.0;
            let before = piece.curve.point(piece.start + (piece.end - piece.start) * t);
            let after = moved.curve.point(moved.start + (moved.end - moved.start) * t);
            assert!((matrix.point(before) - after).length() < 1e-11 * (1.0 + size), "{piece:?} {matrix:?}");
        }
        assert!((moved.length() - piece.length() * size).abs() < 1e-11 * (1.0 + size));

        let (surface, u, v) = random.patch(number);
        let after = surface.moved(&matrix).unwrap();
        for (u, v) in [(u.0, v.0), (u.1, v.1), (u.0, v.1)] {
            // As the text at `Surface::moved` says.
            let turned = if scale < 0.0 { -1.0 } else { 1.0 };
            let (new_u, new_v) = match surface {
                Surface::Plane { .. } => (u * size, v * size * turned),
                Surface::Cylinder { .. } | Surface::Cone { .. } => (u * turned, v * size),
                _ => (u * turned, v),
            };
            let far = 1.0 + surface.point(u, v).length();
            let off = (matrix.point(surface.point(u, v)) - after.point(new_u, new_v)).length();
            assert!(off < 1e-13 * far * (1.0 + size), "{off:e}: {surface:?} {matrix:?}");
            let normal = matrix.vector(surface.normal(u, v).unwrap()) * (1.0 / size);
            assert!((normal - after.normal(new_u, new_v).unwrap()).length() < 1e-13, "{surface:?} {matrix:?}");
        }
    }
}

#[test]
fn shifting_changes_nothing_but_the_place() {
    let mut random = Random(4);
    let shift = Matrix { origin: Vec3::new(0.1, 0.2, 0.3), ..Matrix::IDENTITY };
    for number in 0..100 {
        let (surface, ..) = random.patch(number);
        assert_eq!(surface.moved(&Matrix::IDENTITY), Some(surface.clone()));
        let (Surface::Plane { frame: old }
        | Surface::Cylinder { frame: old, .. }
        | Surface::Cone { frame: old, .. }
        | Surface::Sphere { frame: old, .. }
        | Surface::Torus { frame: old, .. }) = surface
        else {
            unreachable!()
        };
        let moved = Surface::Plane { frame: old }.moved(&shift).unwrap();
        assert_eq!(moved, Surface::Plane { frame: Frame { origin: old.origin + shift.origin, ..old } });
    }
}

#[test]
fn stretching_is_refused() {
    let stretch = Matrix { z: Vec3::Z * 1.001, ..Matrix::IDENTITY };
    let mut random = Random(5);
    for number in 0..5 {
        assert_eq!(random.piece(number).moved(&stretch), None);
        assert_eq!(random.patch(number).0.moved(&stretch), None);
    }
}

/// The rounding of a place 2,000 km away is 0.0000005 mm. Halving until nothing changes would take for ever there.
#[test]
fn far_from_the_origin_a_length_and_an_area_have_an_end() {
    let points = [(0.0, 0.0), (2.0, 4.0), (4.0, 8.5)].map(|(y, z)| Vec3::new(1.5, y, z - 2_333_333_333.0)).to_vec();
    let spline = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let near =
        Spline { points: spline.points.iter().map(|p| *p + Vec3::Z * 2_333_333_333.0).collect(), ..spline.clone() };
    let long = near.length(0.0, 1.0);
    assert!((spline.length(0.0, 1.0) - long).abs() < 1e-4);
    let sheet = Surface::Spline(Arc::new(SplineSurface::extruded(&spline, Vec3::X * 5.0)));
    let Surface::Spline(made) = &sheet else { unreachable!() };
    assert!((sheet.area(made.domain_u(), made.domain_v()) - 5.0 * long).abs() < 1e-3);
    // Numbers that nobody can compute with
    for (major, minor) in [(1e200, 1e-200), (1e-200, 1e200)] {
        let curve = Curve::Ellipse { frame: Frame::WORLD, major, minor };
        assert!(!(Segment { curve, start: 0.0, end: 1.0 }.length() < 0.0));
    }
}
