// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces beside a spline surface: how far they really lie from it, and where there is none.

use geom::{Ends, SplineSurface, Surface, Way};
use num::{Fault, Vec3};
use std::sync::Arc;

const LIMIT: f64 = 1e-6;

/// A quarter of a cylinder around z, 0 to 8 high, whose normal leads away from the axis.
fn quarter(radius: f64) -> SplineSurface {
    let side = 0.5f64.sqrt();
    let corners = [(radius, 0.0, 1.0), (radius, radius, side), (0.0, radius, 1.0)];
    SplineSurface {
        degree_u: 2,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 8.0, 8.0],
        points: corners.iter().flat_map(|&(x, y, _)| [Vec3::new(x, y, 0.0), Vec3::new(x, y, 8.0)]).collect(),
        weights: corners.iter().flat_map(|&(_, _, w)| [w, w]).collect(),
    }
}

/// The height x² / 2 over -4 to 4 in x and 0 to 1 in y. At x = 0 it bends upwards with the radius 1, at x with the
/// radius (1 + x²)^1.5.
fn trough() -> SplineSurface {
    // The control points of x² over -4 to 4 are 16, -16 and 16
    let point = |i: usize, y: f64| Vec3::new(4.0 * (i as f64 - 1.0), y, [8.0, -8.0, 8.0][i]);
    SplineSurface {
        degree_u: 2,
        degree_v: 1,
        knots_u: vec![-4.0, -4.0, -4.0, 4.0, 4.0, 4.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: (0..3).flat_map(|i| [point(i, 0.0), point(i, 1.0)]).collect(),
        weights: Vec::new(),
    }
}

/// A sheet with waves, smooth to the second order.
fn waves() -> SplineSurface {
    let height = |i: usize, j: usize| (i as f64 * 0.7).sin() * 1.5 + (j as f64 * 0.9).cos();
    let points: Vec<Vec3> = (0..9)
        .flat_map(|i| (0..7).map(move |j| (i, j)))
        .map(|(i, j)| Vec3::new(4.0 * i as f64, 4.0 * j as f64, height(i, j)))
        .collect();
    let (u, v) = (Way::even(9, 0.0, 1.0, Ends::Open), Way::even(7, 0.0, 1.0, Ends::Open));
    SplineSurface::through_grid(&points, &u, &v).unwrap()
}

fn beside(old: &SplineSurface, distance: f64) -> num::Result<(SplineSurface, f64)> {
    let found = Surface::Spline(Arc::new(old.clone())).parallel(distance, [old.domain_u(), old.domain_v()], LIMIT)?;
    let Surface::Spline(new) = found.surface else { panic!() };
    new.check().unwrap();
    Ok((new.as_ref().clone(), found.gap))
}

/// Looks at places all over the new surface, not at the parameters where it was measured: each has to be as far from the
/// nearest place of the old one as asked, up to the stated gap.
fn measured(old: &SplineSurface, distance: f64) -> SplineSurface {
    let (new, gap) = beside(old, distance).unwrap();
    assert!(gap > 0.0 && gap <= LIMIT, "{gap}");
    let finder = old.finder();
    let (u, v) = (new.domain_u(), new.domain_v());
    let mut largest = 0.0f64;
    for i in 1..60 {
        for j in 1..40 {
            let (u, v) = (u.0 + (u.1 - u.0) * i as f64 / 60.0, v.0 + (v.1 - v.0) * j as f64 / 40.0);
            let foot = finder.nearest(new.point(u, v));
            largest = largest.max((foot.distance - distance).abs());
        }
    }
    // The measured places are not exactly the worst ones
    assert!(largest <= 1.3 * gap + 1e-12, "{largest} {gap}");
    new
}

#[test]
fn beside_a_cylinder_lies_a_cylinder() {
    for distance in [-3.0, -0.5, 2.0, 20.0] {
        let new = measured(&quarter(5.0), distance);
        for i in 0..=50 {
            let point = new.point(i as f64 / 50.0, 8.0 - i as f64 / 7.0);
            assert!((point.x.hypot(point.y) - 5.0 - distance).abs() < LIMIT, "{distance}: {point:?}");
        }
        // The borders stay where they were: beside the x axis, from 0 to 8
        let corner = new.point(0.0, 8.0) - Vec3::new(5.0 + distance, 0.0, 8.0);
        assert!(corner.length() < 1e-12, "{corner:?}");
    }
}

#[test]
fn beside_waves() {
    for distance in [-2.0, 0.8, 2.0] {
        measured(&waves(), distance);
    }
}

#[test]
fn a_part_of_the_surface_is_enough() {
    let old = waves();
    let surface = Surface::Spline(Arc::new(old.clone()));
    let found = surface.parallel(1.0, [(0.2, 0.45), (0.5, 0.6)], LIMIT).unwrap();
    let Surface::Spline(new) = found.surface else { panic!() };
    assert_eq!((new.domain_u(), new.domain_v()), ((0.2, 0.45), (0.5, 0.6)));
    let wanted = old.point(0.3, 0.55) + old.normal(0.3, 0.55).unwrap();
    assert!((new.point(0.3, 0.55) - wanted).length() < LIMIT);
    for range in [[(0.5, 1.2), (0.0, 1.0)], [(0.5, 0.5), (0.0, 1.0)], [(0.0, 1.0), (-0.1, 1.0)]] {
        assert_eq!(surface.parallel(1.0, range, LIMIT).unwrap_err().fault, Fault::Argument);
    }
    assert_eq!(surface.parallel(1.0, [(0.0, 1.0), (0.0, 1.0)], 0.0).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_radius_that_the_distance_reaches_is_refused() {
    // Exactly the radius, a tenth of a millionth to both sides, and turned round
    for distance in [-5.0, -5.0 + 1e-7, -5.0 - 1e-7, -7.0] {
        let error = beside(&quarter(5.0), distance).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        assert!(error.text.contains("radius 5.0000 mm"), "{}", error.text);
    }
    measured(&quarter(5.0), -4.5);
    // The normal of the trough leads up, and its least radius 1 is at one line in the middle of the only piece
    for distance in [1.0, 1.0 + 1e-7, 1.0 - 1e-7, 1.2] {
        let error = beside(&trough(), distance).unwrap_err();
        assert!(error.text.contains("radius 1.0000 mm near (0.0000"), "{}", error.text);
    }
    measured(&trough(), 0.8);
    measured(&trough(), -3.0);
    // From x = 1 on the least radius is 2 √2
    let part = |distance: f64| Surface::Spline(Arc::new(trough())).parallel(distance, [(1.0, 4.0), (0.0, 1.0)], LIMIT);
    part(2.7).unwrap();
    assert!(part(2.9).unwrap_err().text.contains("radius 2.8284 mm near (1.0000"));
}

/// Two quarters one after the other, so that the pieces join in a knot that is there twice.
fn half_and(second: [(f64, f64); 2]) -> SplineSurface {
    let side = 0.5f64.sqrt();
    let corners = [(5.0, 0.0), (5.0, 5.0), (0.0, 5.0), second[0], second[1]];
    SplineSurface {
        degree_u: 2,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0],
        knots_v: vec![0.0, 0.0, 8.0, 8.0],
        points: corners.iter().flat_map(|&(x, y)| [Vec3::new(x, y, 0.0), Vec3::new(x, y, 8.0)]).collect(),
        weights: [1.0, side, 1.0, side, 1.0].into_iter().flat_map(|w| [w, w]).collect(),
    }
}

#[test]
fn a_joint_is_no_crease() {
    // A half circle, and an S: after the joint it bends the other way, with a jump in its curvature
    measured(&half_and([(-5.0, 5.0), (-5.0, 0.0)]), -2.0);
    measured(&half_and([(-5.0, 5.0), (-5.0, 10.0)]), -2.0);
    // Upwards instead of on to the left
    let error = beside(&half_and([(0.0, 10.0), (5.0, 10.0)]), -2.0).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("crease near (0.0000, 5.0000"), "{}", error.text);
}

#[test]
fn a_pole_has_room_and_a_tip_only_outside() {
    // A quarter of a ball: the quarter circle from the x axis to the z axis, turned by a quarter around z
    let side = 0.5f64.sqrt();
    let ring = [(1.0, 0.0, 1.0), (1.0, 1.0, side), (0.0, 1.0, 1.0)];
    let turned = |rise: [(f64, f64, f64); 3]| {
        let all = ring.iter().flat_map(|&(x, y, w)| {
            rise.map(|(out, height, weight)| (Vec3::new(5.0 * x * out, 5.0 * y * out, 5.0 * height), w * weight))
        });
        let (points, weights) = all.unzip();
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        SplineSurface { degree_u: 2, degree_v: 2, knots_u: knots.clone(), knots_v: knots, points, weights }
    };
    let ball = turned([(1.0, 0.0, 1.0), (1.0, 1.0, side), (0.0, 1.0, 1.0)]);
    for distance in [-3.0, 1.0] {
        let new = measured(&ball, distance);
        for i in 0..=100 {
            let length = new.point((i % 7) as f64 / 6.0, i as f64 / 100.0).length();
            assert!((length - 5.0 - distance).abs() < LIMIT, "{length}");
        }
    }
    // A cone: straight from the x axis to the tip
    let cone = turned([(1.0, 0.0, 1.0), (0.5, 0.5, 1.0), (0.0, 1.0, 1.0)]);
    measured(&cone, 1.0);
    let error = beside(&cone, -0.1).unwrap_err();
    assert!(error.text.contains("near (0.0000, 0.0000, 5.0000"), "{}", error.text);
}
