// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline surfaces that go on beyond their borders.

use geom::{Ends, SplineSurface, Way};
use num::Vec3;

fn near(one: Vec3, other: Vec3, limit: f64) {
    assert!((one - other).length() <= limit, "{one:?} {other:?}");
}

/// Heights over a flat grid with even control points, of the degree 3 along x and 1 along y.
fn heights(rows: [f64; 4]) -> SplineSurface {
    let point = |i: usize, j: usize| Vec3::new(i as f64 / 3.0, j as f64, rows[i]);
    SplineSurface {
        degree_u: 3,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: (0..4).flat_map(|i| [point(i, 0), point(i, 1)]).collect(),
        weights: Vec::new(),
    }
}

/// A quarter of a cylinder around z with the radius 5, from the x axis to the y axis, 0 to 8 high.
fn quarter() -> SplineSurface {
    let side = 0.5f64.sqrt();
    let corners = [(5.0, 0.0, 1.0), (5.0, 5.0, side), (0.0, 5.0, 1.0)];
    SplineSurface {
        degree_u: 2,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 8.0, 8.0],
        points: corners.iter().flat_map(|&(x, y, _)| [Vec3::new(x, y, 0.0), Vec3::new(x, y, 8.0)]).collect(),
        weights: corners.iter().flat_map(|&(_, _, w)| [w, w]).collect(),
    }
}

#[test]
fn a_cubic_goes_on_as_a_parabola() {
    // The height is x³: at 1 it has the value 1, the slope 3 and the second derivative 6; at 0 all three are 0
    let cubic = heights([0.0, 0.0, 0.0, 1.0]);
    let long = cubic.longer((-0.5, 1.5), (-1.0, 3.0)).unwrap();
    long.check().unwrap();
    assert_eq!((long.domain_u(), long.domain_v()), ((-0.5, 1.5), (-1.0, 3.0)));
    for i in 0..=40 {
        let x = -0.5 + i as f64 / 20.0;
        let height = if x < 0.0 {
            0.0
        } else if x <= 1.0 {
            x * x * x
        } else {
            1.0 + 3.0 * (x - 1.0) + 3.0 * (x - 1.0) * (x - 1.0)
        };
        for y in [-1.0, 0.0, 0.4, 1.0, 3.0] {
            near(long.point(x, y), Vec3::new(x, y, height), 1e-14);
        }
    }
}

#[test]
fn an_arc_stays_an_arc() {
    let long = quarter().longer((-0.2, 1.3), (-2.0, 8.0)).unwrap();
    long.check().unwrap();
    for i in 0..=30 {
        let point = long.point(-0.2 + 0.05 * i as f64, -2.0 + i as f64 / 3.0);
        assert!((point.x.hypot(point.y) - 5.0).abs() < 1e-13, "{point:?}");
    }
    // Beyond the x axis at one end and beyond the y axis at the other
    assert!(long.point(-0.2, 0.0).y < -1.0 && long.point(1.3, 0.0).x < -1.0);
}

#[test]
fn many_pieces_stay_and_the_curvature_goes_through() {
    let points: Vec<Vec3> = (0..9)
        .flat_map(|i| (0..6).map(move |j| (i, j)))
        .map(|(i, j)| Vec3::new(i as f64, j as f64, ((3 * i * i + 5 * i * j + 7 * j) % 11) as f64 / 8.0))
        .collect();
    let (u, v) = (Way::even(9, 0.0, 1.0, Ends::Open), Way::even(6, 2.0, 4.0, Ends::Open));
    let old = SplineSurface::through_grid(&points, &u, &v).unwrap().raised(5, 4);
    let long = old.longer((-0.1, 1.1), (1.5, 4.25)).unwrap();
    for i in 0..=20 {
        for j in 0..=20 {
            let (u, v) = (i as f64 / 20.0, 2.0 + j as f64 / 10.0);
            near(long.point(u, v), old.point(u, v), 1e-12);
        }
    }
    // At a border the derivatives are those of the new part, which begins there
    for v in [2.0, 2.7, 3.9] {
        let (one, other) = (old.derivatives(1.0, v), long.derivatives(1.0, v));
        near(one.u, other.u, 1e-9);
        near(one.uu, other.uu, 1e-7);
        near(one.uv, other.uv, 1e-8);
    }
    for u in [0.0, 0.33, 0.9] {
        let (one, other) = (old.derivatives(u, 4.0), long.derivatives(u, 4.0));
        near(one.v, other.v, 1e-9);
        near(one.vv, other.vv, 1e-7);
        // Just before the beginning, where the new part ends
        let (one, other) = (old.derivatives(u, 2.0), long.derivatives(u, 2.0 - 1e-9));
        near(one.v, other.v, 1e-6);
        near(one.vv, other.vv, 1e-5);
    }
}

#[test]
fn what_has_no_border_does_not_go_on() {
    let flat = heights([0.0; 4]);
    assert!(flat.longer((0.1, 1.0), (0.0, 1.0)).is_err());
    assert!(flat.longer((0.0, 0.9), (0.0, 1.0)).is_err());
    assert!(flat.longer((0.0, f64::INFINITY), (0.0, 1.0)).is_err());
    assert_eq!(flat.longer((0.0, 1.0), (0.0, 1.0)).unwrap(), flat);
    // The first row is one point: the tip of a fan
    let mut fan = flat.clone();
    fan.points[1] = fan.points[0];
    assert!(fan.longer((-0.1, 1.0), (0.0, 1.0)).unwrap_err().contains("one point"));
    assert!(fan.longer((0.0, 1.1), (0.0, 1.0)).is_ok());
    // The first and the last row are the same: a sleeve
    let mut sleeve = flat;
    for j in 0..2 {
        sleeve.points[6 + j] = sleeve.points[j];
        sleeve.points[2 + j].z = 1.0;
    }
    assert!(sleeve.longer((0.0, 1.1), (0.0, 1.0)).unwrap_err().contains("closed"));
    assert!(sleeve.longer((0.0, 1.0), (0.0, 1.1)).is_ok());
}
