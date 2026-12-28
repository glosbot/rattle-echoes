// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines that follow a function.

use geom::Spline;
use num::{Fault, Result, Vec3};
use std::f64::consts::PI;

/// A quarter of a circle with the radius 5 up to the parameter 1, and then its tangent for 3 mm up to 2.
fn hook(t: f64) -> Result<Vec3> {
    let angle = t.min(1.0) * PI / 2.0;
    Ok(Vec3::new(5.0 * angle.sin(), 5.0 - 5.0 * angle.cos() + 3.0 * (t - 1.0).max(0.0), 0.0))
}

/// Up to 1 along x, and then along y.
fn corner(t: f64) -> Result<Vec3> {
    Ok(Vec3::new(t.min(1.0), (t - 1.0).max(0.0), 0.0))
}

#[test]
fn stays_within_the_limit() {
    for limit in [1e-3, 1e-6, 1e-9] {
        let spline = Spline::along(2.0, &[1.0], limit, &hook).unwrap();
        assert_eq!(spline.domain(), (0.0, 2.0));
        for i in 0..=1000 {
            let t = i as f64 / 500.0;
            let beside = (spline.point(t) - hook(t).unwrap()).length();
            // It is measured at five places in each piece, and between them it can be a little farther away
            assert!(beside <= 1.2 * limit, "{beside} beside {t} with {limit}");
        }
    }
}

#[test]
fn a_jump_of_the_speed_costs_no_pieces_when_it_is_named() {
    let named = Spline::along(2.0, &[1.0], 1e-9, &hook).unwrap();
    // A jump that no knot marks is halved again and again
    let not = Spline::along(2.0, &[], 1e-6, &|t| hook(1.03 * t)).unwrap();
    assert!(named.points.len() < 60, "{}", named.points.len());
    assert!(not.points.len() > named.points.len(), "{}", not.points.len());
    // A corner needs its stop, too
    let bent = Spline::along(2.0, &[1.0], 1e-9, &corner).unwrap();
    assert!((bent.point(1.0) - Vec3::X).length() < 1e-9);
}

#[test]
fn what_is_refused() {
    let fault = |result: Result<Spline>| result.unwrap_err().fault;
    assert_eq!(fault(Spline::along(0.0, &[], 1e-6, &hook)), Fault::Argument);
    assert_eq!(fault(Spline::along(f64::NAN, &[], 1e-6, &hook)), Fault::Argument);
    assert_eq!(fault(Spline::along(2.0, &[], 0.0, &hook)), Fault::Argument);
    // A gap of 1 mm: no number of pieces gets over it
    let gap = |t: f64| Ok(Vec3::new(t, if t < 0.7 { 0.0 } else { 1.0 }, 0.0));
    assert_eq!(fault(Spline::along(2.0, &[], 1e-6, &gap)), Fault::Refused);
    let lost = |_: f64| Err(num::Error::missing("a place", "geom"));
    assert_eq!(fault(Spline::along(2.0, &[], 1e-6, &lost)), Fault::Missing);
}
