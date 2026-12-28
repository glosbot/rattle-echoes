// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How surfaces bend, against `cases/judged/curves_bend_surface.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, vec};
use geom::{Frame, SplineSurface, Surface};
use judged::{Case, Ours};
use num::Vec3;
use std::sync::Arc;

fn surface(case: &Case) -> Surface {
    if case.word("what") == "spline" {
        let mut weights = case.list("weights");
        if weights.iter().all(|&w| w == weights[0]) {
            weights.clear();
        }
        return Surface::Spline(Arc::new(SplineSurface {
            degree_u: case.number("degree_u") as usize,
            degree_v: case.number("degree_v") as usize,
            knots_u: case.list("knots_u"),
            knots_v: case.list("knots_v"),
            points: points(case, "points"),
            weights,
        }));
    }
    let frame = Frame::new(vec(case.three("origin")), vec(case.three("z")), vec(case.three("x"))).expect("a frame");
    match case.word("what") {
        "plane" => Surface::Plane { frame },
        "cylinder" => Surface::Cylinder { frame, radius: case.number("radius") },
        "cone" => Surface::Cone { frame, radius: case.number("radius"), half_angle: case.number("angle") },
        "sphere" => Surface::Sphere { frame, radius: case.number("radius") },
        "torus" => Surface::Torus { frame, major: case.number("major"), minor: case.number("minor") },
        other => panic!("{other}"),
    }
}

/// The outer product of a direction with itself, which has no sign.
fn outer(d: Vec3) -> Vec<f64> {
    vec![d.x * d.x, d.y * d.y, d.z * d.z, d.x * d.y, d.y * d.z, d.z * d.x]
}

#[test]
fn curves_bend_surface() {
    judged::compare("curves_bend_surface", |case| {
        let bend = surface(case).bend(case.number("u"), case.number("v"))?;
        // The two directions and the normal are right-handed and of length 1
        let [one, two] = bend.directions;
        assert!((one.cross(two) - bend.normal).length() < 1e-9, "{}: not right-handed", case.name);
        assert!((one.length() - 1.0).abs() < 1e-9 && one.dot(two).abs() < 1e-9, "{}", case.name);
        let along = bend.along(vec(case.three("way"))).expect("a direction");
        Ok::<_, num::Error>(Ours {
            values: vec![
                ("point".into(), list(bend.point)),
                ("normal".into(), list(bend.normal)),
                ("curvatures".into(), bend.curvatures.to_vec()),
                ("mean".into(), vec![bend.mean()]),
                ("gauss".into(), vec![bend.gauss()]),
                ("even".into(), vec![f64::from(u8::from(bend.is_even()))]),
                ("least_way".into(), outer(one)),
                ("most_way".into(), outer(two)),
                ("along".into(), vec![along]),
            ],
            ..Ours::default()
        })
    });
}

/// At the pole of a ball u has no direction, and OpenCascade gives no curvature there; the formula is -1/r.
#[test]
fn pole_of_a_ball() {
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 4.0 };
    let bend = ball.bend(1.0, std::f64::consts::FRAC_PI_2).expect("a ball bends everywhere");
    assert_eq!(bend.curvatures, [-0.25; 2]);
    assert!((bend.normal - Vec3::Z).length() < 1e-12 && bend.along(Vec3::Z).is_none());
}

/// A quarter of z = r^2 / 10 turned around z, as a spline with one side that is a single point. OpenCascade gives no
/// curvature there; the formula is -1/5 both ways (the normal u x v points down). We take it from a step beside.
#[test]
fn pole_of_a_turned_parabola() {
    let quarter = std::f64::consts::FRAC_1_SQRT_2;
    let (mut around, mut weights) = (Vec::new(), Vec::new());
    for (c, s, weight) in [(1.0, 0.0, 1.0), (1.0, 1.0, quarter), (0.0, 1.0, 1.0)] {
        for (r, z) in [(0.0, 0.0), (2.5, 0.0), (5.0, 2.5)] {
            around.push(vec([r * c, r * s, z]));
            weights.push(weight);
        }
    }
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let dome = Surface::Spline(Arc::new(SplineSurface {
        degree_u: 2,
        degree_v: 2,
        knots_u: knots.clone(),
        knots_v: knots,
        points: around,
        weights,
    }));
    let bend = dome.bend(0.4, 0.0).expect("the dome is smooth at its pole");
    for curvature in bend.curvatures {
        assert!((curvature + 0.2).abs() < 1e-6, "{:?}", bend.curvatures);
    }
}
