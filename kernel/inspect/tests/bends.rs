// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the six kinds of surface bend, against the formulas of analytic geometry.

mod help;

use body::Shapes;
use feature::{Axis, End, cone, sphere, torus};
use geom::{Frame, SplineSurface, Surface};
use help::*;
use inspect::{Bend, Subject};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a} {b}");
}

/// The two bends of a place, the smaller first.
fn bends(bend: Option<Bend>, expected: [f64; 2]) {
    let bend = bend.expect("a bend");
    let mut expected = expected;
    expected.sort_by(f64::total_cmp);
    near(bend.least, expected[0]);
    near(bend.most, expected[1]);
    near(bend.least_way.length(), 1.0);
    near(bend.most_way.dot(bend.least_way), 0.0);
}

/// A patch of degree 2 x 2 (or 1 x 1) with these control points and weights.
fn patch(degree: usize, points: Vec<Vec3>, weights: Vec<f64>) -> Surface {
    patch_of([degree; 2], points, weights)
}

/// A patch of one piece with the degrees along u and along v.
fn patch_of([u, v]: [usize; 2], points: Vec<Vec3>, weights: Vec<f64>) -> Surface {
    let knots = |degree: usize| [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    Surface::Spline(Arc::new(SplineSurface {
        degree_u: u,
        degree_v: v,
        knots_u: knots(u),
        knots_v: knots(v),
        points,
        weights,
    }))
}

/// z = (a x^2 + b y^2) / 2 over the square from -s to s, as a polynomial patch.
fn paraboloid(a: f64, b: f64, s: f64) -> Surface {
    let xs = [-s, 0.0, s];
    // The control values of x^2 over [-s, s] are s^2, -s^2, s^2.
    let squares = [s * s, -s * s, s * s];
    let mut points = Vec::new();
    for i in 0..3 {
        for j in 0..3 {
            points.push(v(xs[i], xs[j], (a * squares[i] + b * squares[j]) / 2.0));
        }
    }
    patch(2, points, Vec::new())
}

/// An eighth of an ellipsoid with the half axes a, b, c: a circle turned a quarter, then stretched.
fn ellipsoid(a: f64, b: f64, c: f64) -> Surface {
    let arc = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let weight = [1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0];
    let (mut points, mut weights) = (Vec::new(), Vec::new());
    for i in 0..3 {
        for j in 0..3 {
            points.push(v(a * arc[j].0 * arc[i].0, b * arc[j].1 * arc[i].0, c * arc[i].1));
            weights.push(weight[i] * weight[j]);
        }
    }
    patch(2, points, weights)
}

const PARTS: [f64; 5] = [0.02, 0.2, 0.5, 0.71, 0.98];

#[test]
fn a_plane_and_a_cylinder() -> Result<()> {
    let plane = Surface::Plane { frame: Frame::WORLD };
    let cylinder = Surface::Cylinder { frame: Frame::WORLD, radius: 4.0 };
    for u in [0.0, 1.0, 4.0] {
        bends(Bend::of(&plane, u, 3.0, false), [0.0, 0.0]);
        bends(Bend::of(&cylinder, u, -2.0, false), [0.0, 0.25]);
        bends(Bend::of(&cylinder, u, -2.0, true), [-0.25, 0.0]);
        // The direction without a bend is the axis.
        let bend = Bend::of(&cylinder, u, 1.0, false).expect("a bend");
        near(bend.least_way.dot(Vec3::Z).abs(), 1.0);
    }
    Ok(())
}

#[test]
fn a_cone() -> Result<()> {
    let half = 0.4f64;
    let cone_ = Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: half };
    for h in [-2.0, 0.0, 5.0] {
        let radius = 3.0 + h * half.tan();
        bends(Bend::of(&cone_, 1.0, h, false), [0.0, half.cos() / radius]);
        bends(Bend::of(&cone_, 2.0, h, true), [-half.cos() / radius, 0.0]);
    }
    // The tip has none.
    assert!(Bend::of(&cone_, 1.0, -3.0 / half.tan(), false).is_none());
    Ok(())
}

#[test]
fn a_sphere_with_its_poles() -> Result<()> {
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 8.0 };
    for v_ in [-FRAC_PI_2, -0.3, 0.0, 1.1, FRAC_PI_2] {
        bends(Bend::of(&ball, 2.0, v_, false), [0.125, 0.125]);
        bends(Bend::of(&ball, 2.0, v_, true), [-0.125, -0.125]);
    }
    Ok(())
}

#[test]
fn a_torus() -> Result<()> {
    let (major, minor) = (10.0, 3.0);
    let ring = Surface::Torus { frame: Frame::WORLD, major, minor };
    for phi in [0.0f64, 0.5, FRAC_PI_2, 2.0, PI, -1.0] {
        let around = phi.cos() / (major + minor * phi.cos());
        bends(Bend::of(&ring, 0.7, phi, false), [around, 1.0 / minor]);
        bends(Bend::of(&ring, 0.7, phi, true), [-around, -1.0 / minor]);
    }
    Ok(())
}

#[test]
fn a_bowl_and_a_saddle_as_spline_surfaces() -> Result<()> {
    for (a, b) in [(0.3, 0.1), (0.25, -0.2), (0.5, 0.5)] {
        let surface = paraboloid(a, b, 4.0);
        for s in PARTS {
            for t in PARTS {
                let p = surface.point(s, t);
                let w = 1.0 + a * a * p.x * p.x + b * b * p.y * p.y;
                let gauss = a * b / (w * w);
                // Seen from above, where the outside is, a bowl is hollow.
                let mean = -((1.0 + b * b * p.y * p.y) * a + (1.0 + a * a * p.x * p.x) * b) / (2.0 * w.powf(1.5));
                let bend = Bend::of(&surface, s, t, false).expect("a bend");
                near(bend.gauss(), gauss);
                near(bend.mean(), mean);
                let other = Bend::of(&surface, s, t, true).expect("a bend");
                near(other.gauss(), gauss);
                near(other.mean(), -mean);
            }
        }
    }
    Ok(())
}

#[test]
fn a_twisted_saddle_of_degree_one() -> Result<()> {
    let c = 0.2;
    let corner = |x: f64, y: f64| v(x, y, c * x * y);
    let surface =
        patch(1, vec![corner(-3.0, -3.0), corner(-3.0, 3.0), corner(3.0, -3.0), corner(3.0, 3.0)], Vec::new());
    for s in PARTS {
        for t in PARTS {
            let p = surface.point(s, t);
            let w = 1.0 + c * c * (p.x * p.x + p.y * p.y);
            let bend = Bend::of(&surface, s, t, false).expect("a bend");
            near(bend.gauss(), -c * c / (w * w));
            near(bend.mean(), c * c * c * p.x * p.y / w.powf(1.5));
            assert!(bend.least < 0.0 && bend.most > 0.0);
        }
    }
    Ok(())
}

#[test]
fn an_ellipsoid_as_a_spline_surface() -> Result<()> {
    let (a, b, c) = (8.0f64, 5.0f64, 3.0f64);
    let surface = ellipsoid(a, b, c);
    for s in [0.0, 0.2, 0.5, 0.71, 0.98, 1.0] {
        for t in PARTS {
            let p = surface.point(s, t);
            let q = p.x * p.x / a.powi(4) + p.y * p.y / b.powi(4) + p.z * p.z / c.powi(4);
            let abc = a * a * b * b * c * c;
            let bend = Bend::of(&surface, s, t, false).expect("a bend");
            near(bend.gauss(), 1.0 / (abc * q * q));
            near(bend.mean().abs(), (a * a + b * b + c * c - p.dot(p)) / (2.0 * abc * q.powf(1.5)));
        }
    }
    // The pole has the two bends c / a^2 and c / b^2: a smooth place where one parameter stands still.
    for t in PARTS {
        let bend = Bend::of(&surface, 1.0, t, false).expect("a bend in the pole");
        near(bend.least.abs().min(bend.most.abs()), c / (a * a));
        near(bend.least.abs().max(bend.most.abs()), c / (b * b));
    }
    Ok(())
}

#[test]
fn directions_after_euler() -> Result<()> {
    let ring = Surface::Torus { frame: Frame::WORLD, major: 10.0, minor: 3.0 };
    let bend = Bend::of(&ring, 0.0, 0.5, false).expect("a bend");
    let normal = ring.normal(0.0, 0.5).expect("a normal");
    for angle in [0.0f64, 0.3, 1.0, FRAC_PI_2, 2.5] {
        let way = bend.least_way * angle.cos() + bend.most_way * angle.sin();
        let expected = bend.least * angle.cos().powi(2) + bend.most * angle.sin().powi(2);
        near(bend.along(way).expect("a way"), expected);
        // The part along the normal does not count, nor does the length.
        near(bend.along(way * 3.0 + normal * 2.0).expect("a way"), expected);
    }
    assert!(bend.along(normal).is_none());
    assert!(bend.along(Vec3::ZERO).is_none());
    near(bend.convex_radius().expect("a radius"), 1.0 / bend.most);
    assert!(bend.hollow_radius().is_none());
    let hole = Bend::of(&ring, 0.0, 0.5, true).expect("a bend");
    near(hole.hollow_radius().expect("a radius"), 3.0);
    assert!(hole.convex_radius().is_none());
    Ok(())
}

#[test]
fn faces_of_bodies() -> Result<()> {
    let tube = made(|s| prism(s, &[ellipse(10.0, 4.0), circle([1.0, 0.0], 2.0, true)], 0.0, 12.0))?;
    let subject = tube.subject()?;
    for spot in subject.spots(2.0, None)? {
        let p = spot.point;
        let bend = subject.bend(&spot)?.expect("a bend");
        if spot.normal.z.abs() > 0.5 {
            near(bend.gauss().abs() + bend.mean().abs(), 0.0);
        } else if (v(p.x - 1.0, p.y, 0.0).length() - 2.0).abs() < 1e-6 {
            // A round hole is hollow: -1/r around, nothing along.
            near(bend.least, -0.5);
            near(bend.most, 0.0);
        } else {
            let t = (p.y / 4.0).atan2(p.x / 10.0);
            let curvature = 40.0 / ((10.0 * t.sin()).powi(2) + (4.0 * t.cos()).powi(2)).powf(1.5);
            assert!((bend.most - curvature).abs() < 1e-6 * curvature, "{bend:?} {curvature}");
            assert!(bend.least.abs() < 1e-9);
        }
    }
    // A ball in a ball, and the tip of a cone.
    let tip =
        made(|s| cone(s, End { centre: Vec3::ZERO, radius: 5.0 }, End { centre: v(0.0, 0.0, 12.0), radius: 0.0 }))?;
    let subject = tip.subject()?;
    for face in 0..subject.topology().faces.len() as u32 {
        if let Ok(spot) = subject.spot(face, v(0.0, 0.0, 12.0)) {
            assert!(subject.bend(&spot)?.is_none() || spot.point.z < 11.0, "{spot:?}");
        }
    }
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0)?;
    let faces = body::topology(&shapes, &ball)?;
    let subject = Subject::new(&shapes, &ball, &faces)?;
    let spot = subject.spot(0, v(0.0, 0.0, 5.0))?;
    bends(subject.bend(&spot)?, [0.2, 0.2]);
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)?;
    let faces = body::topology(&shapes, &ring)?;
    let subject = Subject::new(&shapes, &ring, &faces)?;
    let spot = subject.spot(0, v(7.0, 0.0, 0.0))?;
    bends(subject.bend(&spot)?, [-1.0 / 7.0, 1.0 / 3.0]);
    Ok(())
}

#[test]
fn a_drilled_hole_and_a_rounding() -> Result<()> {
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
        let drill = prism(s, &[circle([20.0, 15.0], 5.0, false)], -1.0, 11.0)?;
        without(s, &plate, &[&drill])
    })?;
    let subject = part.subject()?;
    let on_hole = spot(&subject, v(25.0, 15.0, 5.0), -Vec3::X)?;
    bends(subject.bend(&on_hole)?, [-0.2, 0.0]);
    // The hole allows a mill of 5 mm radius at most.
    near(subject.bend(&on_hole)?.expect("a bend").hollow_radius().expect("hollow"), 5.0);
    let flat = spot(&subject, v(3.0, 3.0, 10.0), Vec3::Z)?;
    bends(subject.bend(&flat)?, [0.0, 0.0]);
    Ok(())
}

#[test]
fn a_frame_turned_in_space() -> Result<()> {
    // The bends of a round wall do not depend on where it stands.
    let frame = Frame::new(v(1e5, 2e4, -3e4), v(1.0, 2.0, 2.0) / 3.0, v(2.0, 1.0, -2.0) / 3.0).expect("a frame");
    let cylinder = Surface::Cylinder { frame, radius: 2.5 };
    bends(Bend::of(&cylinder, 1.0, 4.0, false), [0.0, 0.4]);
    let ring = Surface::Torus { frame, major: 8.0, minor: 2.0 };
    bends(Bend::of(&ring, 1.0, 0.0, false), [0.1, 0.5]);
    Ok(())
}

#[test]
fn a_tip_of_a_spline_surface_has_no_bend() -> Result<()> {
    // Three corners and a fourth on the first of them: a cone of degree one with a tip.
    let tip = v(0.0, 0.0, 0.0);
    let points = vec![tip, tip, v(3.0, 0.0, 3.0), v(0.0, 3.0, 3.0)];
    let surface = patch(1, points, Vec::new());
    let found = Bend::of(&surface, 0.0, 0.3, false);
    // It is a flat triangle, so where there is a bend it is 0.
    assert!(found.is_none_or(|bend| bend.least.abs() + bend.most.abs() < 1e-9), "{found:?}");
    // A quarter cone as a rational surface: its tip has a normal in each direction, and no bend.
    let weight = std::f64::consts::FRAC_1_SQRT_2;
    let cone = patch_of(
        [1, 2],
        vec![tip, tip, tip, v(3.0, 0.0, 3.0), v(3.0, 3.0, 3.0), v(0.0, 3.0, 3.0)],
        vec![1.0, weight, 1.0, 1.0, weight, 1.0],
    );
    assert!(Bend::of(&cone, 0.0, 0.5, false).is_none());
    Ok(())
}
