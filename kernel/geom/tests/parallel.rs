// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parallel surfaces: every place of one lies at the asked distance from the other, on the side of the normal.

use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Of no use to surfaces that have an exact parallel one.
const LIMIT: f64 = 1e-6;

fn slanted() -> Frame {
    Frame::new(Vec3::new(3.0, -2.0, 5.0), Vec3::new(1.0, 2.0, 2.0), Vec3::new(0.0, 1.0, -1.0)).unwrap()
}

/// Looks at a grid of places on the new surface: how far they lie from the old one, and where its normal points.
fn beside(old: &Surface, distance: f64, range: [(f64, f64); 2]) -> Surface {
    let found = old.parallel(distance, range, LIMIT).unwrap();
    assert_eq!(found.gap, 0.0);
    let new = found.surface;
    for i in 0..=8 {
        for j in 0..=8 {
            let at = |k: usize, i: usize| range[k].0 + (range[k].1 - range[k].0) * i as f64 / 8.0;
            let (u, v) = (at(0, i), at(1, j));
            let (point, normal) = (old.point(u, v), old.normal(u, v).unwrap());
            let foot = new.nearest(point + normal * distance);
            assert!(foot.distance.abs() < 1e-12, "{old:?} at {u} {v}: {}", foot.distance);
            let other = new.normal(foot.u, foot.v).unwrap();
            assert!((other - normal).length() < 1e-9, "{old:?} at {u} {v}: {normal:?} {other:?}");
        }
    }
    new
}

#[test]
fn of_the_five_simple_surfaces() {
    let frame = slanted();
    let whole = (0.0, TAU);
    for distance in [-1.5, 0.0, 2.0] {
        beside(&Surface::Plane { frame }, distance, [(-3.0, 3.0), (0.0, 2.0)]);
        beside(&Surface::Cylinder { frame, radius: 2.0 }, distance, [whole, (0.0, 7.0)]);
        beside(&Surface::Sphere { frame, radius: 2.0 }, distance, [whole, (-1.5, 1.5)]);
        beside(&Surface::Torus { frame, major: 6.0, minor: 2.0 }, distance, [whole, whole]);
        // 3 mm wide at its origin and 7 mm at the other end; then the same one from the other side of its tip
        beside(&Surface::Cone { frame, radius: 3.0, half_angle: FRAC_PI_4 }, distance, [whole, (0.0, 4.0)]);
        beside(&Surface::Cone { frame, radius: 3.0, half_angle: FRAC_PI_4 }, distance, [whole, (-12.0, -7.0)]);
    }
}

#[test]
fn a_cone_keeps_its_angle_and_moves_its_tip() {
    // The tip is at height -3. A distance d from the wall moves it along the axis by d / sin 45°
    let old = Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: FRAC_PI_4 };
    let tip = |surface: &Surface| {
        let Surface::Cone { frame, radius, half_angle } = surface else { panic!("{surface:?}") };
        frame.origin.z - radius / half_angle.tan()
    };
    let new = old.parallel(-1.0, [(0.0, TAU), (0.0, 4.0)], LIMIT).unwrap().surface;
    assert!((tip(&new) - (-3.0 + 2f64.sqrt())).abs() < 1e-12);
    // So far in that the tip lies above all of the old part: -3 + 8 * 1.414 = 8.31
    let new = old.parallel(-8.0, [(0.0, TAU), (0.0, 4.0)], LIMIT).unwrap().surface;
    assert!((tip(&new) - (-3.0 + 8.0 * 2f64.sqrt())).abs() < 1e-12);
    let Surface::Cone { radius, .. } = new else { panic!() };
    assert!(radius > 0.0);
}

#[test]
fn a_radius_that_reaches_nothing_is_refused() {
    let frame = slanted();
    let range = [(0.0, FRAC_PI_2), (0.0, FRAC_PI_2)];
    for surface in [
        Surface::Cylinder { frame, radius: 2.0 },
        Surface::Sphere { frame, radius: 2.0 },
        Surface::Torus { frame, major: 6.0, minor: 2.0 },
    ] {
        // Exactly nothing, a tenth of a millionth to both sides, and turned round
        for distance in [-2.0, -2.0 + 1e-7, -2.0 - 1e-7, -3.0] {
            let error = surface.parallel(distance, range, LIMIT).unwrap_err();
            assert_eq!(error.fault, Fault::Refused);
            assert!(error.text.contains("radius 2 mm"), "{}", error.text);
        }
        assert!(surface.parallel(-2.0 + 1e-5, range, LIMIT).is_ok());
    }
    assert!(Surface::Plane { frame }.parallel(f64::NAN, range, LIMIT).is_err());
}

#[test]
fn a_ring_does_not_close_over_its_axis() {
    // The hole has the radius 1. Seen from the axis the tube may grow by 1 at the most
    let ring = Surface::Torus { frame: Frame::WORLD, major: 3.0, minor: 2.0 };
    let whole = (0.0, TAU);
    assert!(ring.parallel(0.9, [whole, whole], LIMIT).is_ok());
    assert_eq!(ring.parallel(1.1, [whole, whole], LIMIT).unwrap_err().fault, Fault::Refused);
    // The outer half has no hole
    assert!(ring.parallel(1.1, [whole, (-FRAC_PI_2, FRAC_PI_2)], LIMIT).is_ok());
    assert!(ring.parallel(1.1, [whole, (FRAC_PI_2, PI)], LIMIT).is_err());
    assert!(ring.parallel(1.1, [whole, (3.0 + TAU, 3.3 + TAU)], LIMIT).is_err());
}
