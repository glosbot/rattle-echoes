// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Planes: halfway between two, through edges and points, touching round faces.

use crate::{circle, close, line, plane, v};
use feature::Axis;
use feature::helpers::{
    middle_plane, plane_across, plane_beside, plane_of_two_lines, plane_through, plane_turned, touching,
    touching_at_angle,
};
use geom::{Frame, SplineSurface, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

fn before(plane: &Frame, p: Vec3) -> f64 {
    (p - plane.origin).dot(plane.z)
}

/// Each point of the middle plane is equally far behind both, at every angle and also far away.
#[test]
fn the_middle_is_equally_far_from_both() {
    for far in [0.0, 5000.0] {
        for degrees in [0.0f64, 1.0, 45.0, 90.0, 179.0, 180.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let place = v(far, far * 0.5, -far);
            let one = plane(place, v(0.0, 0.0, 1.0));
            let other = plane(place + v(3.0, 4.0, 12.0), v(sin * 0.6, sin * 0.8, cos));
            let middle = middle_plane(&one, &other).unwrap();
            for k in 0..20 {
                let (sin, cos) = (f64::from(k) * 0.7).sin_cos();
                let p = middle.point(v(f64::from(k) * 5.0 * cos, f64::from(k) * 5.0 * sin, 0.0));
                let (a, b) = (before(&one, p), before(&other, p));
                // Parallel planes that look the same way have it halfway, so that one distance is minus the other
                let gap = if degrees == 0.0 { a + b } else { a - b };
                assert!(
                    gap.abs() <= 1e-12 * (100.0 + far) * if degrees == 1.0 { 60.0 } else { 1.0 },
                    "{degrees}: {gap:e}"
                );
            }
            assert!(middle.z.dot(one.z) >= -1e-12, "{degrees}");
        }
    }
    let wrong = Frame { origin: v(f64::NAN, 0.0, 0.0), ..Frame::WORLD };
    assert_eq!(middle_plane(&wrong, &Frame::WORLD).unwrap_err().fault, Fault::Argument);
}

#[test]
fn through_two_edges() {
    let one = line(v(1.0, 1.0, 5.0), v(4.0, 5.0, 5.0));
    // Crossing, beyond the ends, parallel, and turned around
    for other in [
        line(v(4.0, 1.0, 5.0), v(1.0, 5.0, 5.0)),
        line(v(50.0, 0.0, 5.0), v(60.0, 0.0, 5.0)),
        line(v(11.0, 1.0, 5.0), v(14.0, 5.0, 5.0)),
        line(v(14.0, 5.0, 5.0), v(11.0, 1.0, 5.0)),
    ] {
        let found = plane_of_two_lines(&one, &other).unwrap();
        close(found.z, v(0.0, 0.0, found.z.z.signum()), 1e-12);
        close(found.origin, v(1.0, 1.0, 5.0), 0.0);
        close(found.x, v(0.6, 0.8, 0.0), 1e-12);
    }
    let missing = plane_of_two_lines(&one, &line(v(4.0, 1.0, 5.3), v(1.0, 5.0, 5.3))).unwrap_err();
    assert_eq!(missing.fault, Fault::Refused);
    assert!(missing.to_string().contains("by 0.29999") || missing.to_string().contains("by 0.3"), "{missing}");
    for wrong in [line(v(7.0, 9.0, 5.0), v(10.0, 13.0, 5.0)), one.clone(), circle(Vec3::ZERO, Vec3::Z, 3.0)] {
        assert_eq!(plane_of_two_lines(&one, &wrong).unwrap_err().fault, Fault::Refused);
    }
}

#[test]
fn through_points_beside_turned_and_across() {
    let found = plane_through([v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)]).unwrap();
    close(found.z, v(1.0, 1.0, 1.0) / 3f64.sqrt(), 1e-15);
    let beside = plane_beside(&found, 3f64.sqrt()).unwrap();
    assert!((before(&beside, v(1.0, 1.0, 1.0)) + 1.0 / 3f64.sqrt()).abs() < 1e-14);
    let turned =
        plane_turned(&Frame::WORLD, &Axis { origin: v(0.0, 2.0, 0.0), direction: Vec3::X }, FRAC_PI_2).unwrap();
    close(turned.z, -Vec3::Y, 1e-15);
    close(turned.origin, v(0.0, 2.0, -2.0), 1e-15);
    let many = plane_through([v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0), v(5.0, 5.0, 5.0)]);
    assert_eq!(many.unwrap_err().fault, Fault::Refused);
    let path = [line(Vec3::ZERO, v(10.0, 0.0, 0.0)), line(v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0))];
    let across = plane_across(&path, 13.0).unwrap();
    close(across.origin, v(10.0, 3.0, 0.0), 1e-12);
    close(across.z, Vec3::Y, 1e-15);
    close(plane_across(&path, 10.0).unwrap().z, Vec3::X, 1e-15);
    for far in [-1.0, 21.0, f64::NAN] {
        assert_eq!(plane_across(&path, far).unwrap_err().fault, Fault::Refused);
    }
}

fn ring(frame: Frame) -> Surface {
    Surface::Torus { frame, major: 20.0, minor: 6.0 }
}

/// A saddle z = x y / 10 over the square from -10 to 10: exact as a spline of degree 1 in both directions.
fn saddle() -> Surface {
    let points = [v(-10.0, -10.0, 10.0), v(-10.0, 10.0, -10.0), v(10.0, -10.0, -10.0), v(10.0, 10.0, 10.0)];
    let ends = |from: f64, to: f64| vec![from, from, to, to];
    Surface::Spline(Arc::new(SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: ends(-10.0, 10.0),
        knots_v: ends(-10.0, 10.0),
        points: points.to_vec(),
        weights: Vec::new(),
    }))
}

/// Every point of the surface near the place lies behind the plane of a cylinder, cone or ball; the origin lies on the
/// surface, and `nearest` finds the same normal again.
#[test]
fn touching_each_kind() {
    let frame = Frame::new(v(5.0, -3.0, 2.0), v(1.0, 2.0, 2.0), Vec3::X).unwrap();
    let at = frame.point(v(17.0, 9.0, 4.0));
    let cone = Surface::Cone { frame, radius: 8.0, half_angle: 0.3 };
    let all = [
        Surface::Plane { frame },
        Surface::Cylinder { frame, radius: 7.0 },
        cone.clone(),
        Surface::Sphere { frame, radius: 9.0 },
        ring(frame),
        saddle(),
    ];
    for surface in &all {
        let at = if matches!(surface, Surface::Spline(_)) { v(3.0, 4.0, 6.0) } else { at };
        let found = touching(surface, at).unwrap();
        let foot = surface.nearest(found.origin);
        assert!(foot.distance.abs() < 1e-9, "{surface:?}");
        close(surface.normal(foot.u, foot.v).unwrap(), found.z, 1e-9);
        // The point asked for lies straight above
        close((at - found.origin).cross(found.z), Vec3::ZERO, 1e-7);
    }
    let cylinder = touching(&all[1], at).unwrap();
    let off = (cylinder.origin - frame.origin).dot(cylinder.z);
    assert!((off - 7.0).abs() < 1e-12);
    assert!(cylinder.z.dot(frame.z).abs() < 1e-14);
    // On the hollow side of a ring the plane cuts through it elsewhere, and its normal looks at the axis
    let hollow = touching(&ring(Frame::WORLD), v(3.0, 0.0, 0.0)).unwrap();
    close(hollow.origin, v(14.0, 0.0, 0.0), 1e-12);
    close(hollow.z, -Vec3::X, 1e-12);
    // At the pole of a ball
    let pole = touching(&Surface::Sphere { frame: Frame::WORLD, radius: 2.0 }, v(0.0, 0.0, 5.0)).unwrap();
    close(pole.z, Vec3::Z, 1e-12);
    let tip = frame.point(v(0.0, 0.0, -8.0 / 0.3f64.tan()));
    for (surface, at) in [
        (&cone, tip),
        (&cone, frame.point(v(0.0, 0.0, 9.0))),
        (&all[1], frame.origin),
        (&all[3], frame.origin),
        (&all[4], frame.origin),
        (&all[4], frame.point(v(20.0, 0.0, 0.0))),
    ] {
        let found = touching(surface, at);
        assert_eq!(found.clone().unwrap_err().fault, Fault::Refused, "{surface:?} {at:?} {found:?}");
    }
}

/// The plane holds a whole line of the wall and touches nothing else of it.
#[test]
fn touching_at_an_angle() {
    let frame = Frame::new(v(1.0, 2.0, 3.0), v(2.0, -1.0, 2.0), Vec3::X).unwrap();
    for half_angle in [0.0f64, 0.4, -0.7] {
        let surface = if half_angle == 0.0 {
            Surface::Cylinder { frame, radius: 5.0 }
        } else {
            Surface::Cone { frame, radius: 5.0, half_angle }
        };
        for angle in [0.0, 1.0, 3.0, -2.0] {
            let found = touching_at_angle(&surface, frame.x + frame.z * 0.5, angle).unwrap();
            let (sin, cos) = angle.sin_cos();
            close(found.origin, frame.point(v(5.0 * cos, 5.0 * sin, 0.0)), 1e-12);
            for along in [0.0, 1.0, 4.0] {
                assert!(surface.nearest(found.point(Vec3::Y * along)).distance.abs() < 1e-12);
            }
            for k in 0..64 {
                let p = surface.point(TAU * f64::from(k) / 64.0, 2.0);
                assert!(before(&found, p) < 1e-12);
            }
        }
        assert_eq!(touching_at_angle(&surface, frame.z, 1.0).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(touching_at_angle(&ring(frame), Vec3::X, 1.0).unwrap_err().fault, Fault::Refused);
}
