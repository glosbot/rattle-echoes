// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Operations of `feature` that stand on cutting and joining.

use crate::make::*;
use body::{Body, Shapes, join, topology};
use feature::plastic::{Rest, rest};
use feature::surface::{Cutter, Keep, trim};
use feature::{Axis, FaceKnife, offset, split_face};
use geom::Frame;
use num::Vec3;
use std::f64::consts::{FRAC_PI_4, PI};

#[test]
fn a_ball_in_eight_gores() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 30.0).unwrap();
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let levels = [27.8, -27.8].map(|z| border([line(at(-40.0, z), at(40.0, z))]));
    let faces = topology(&shapes, &ball).unwrap();
    let ball = split_face(&mut shapes, &ball, &faces, &[], FaceKnife::Sketch(&front, &levels)).unwrap();
    let faces = topology(&shapes, &ball).unwrap();
    let belt = (0u32..).zip(&faces.faces).max_by(|a, b| a.1.area.total_cmp(&b.1.area)).unwrap().0;
    let lines: Vec<_> = (0..4)
        .map(|i| {
            let (sin, cos) = (FRAC_PI_4 * f64::from(i)).sin_cos();
            border([line(at(-40.0 * cos, -40.0 * sin), at(40.0 * cos, 40.0 * sin))])
        })
        .collect();
    let (gores, _) = timed("eight gores", || {
        split_face(&mut shapes, &ball, &faces, &[belt], FaceKnife::Sketch(&Frame::WORLD, &lines)).unwrap()
    });
    let faces = topology(&shapes, &gores).unwrap();
    assert_eq!(faces.faces.len(), 10);
    let mut areas: Vec<f64> = faces.faces.iter().map(|face| face.area).collect();
    areas.sort_by(f64::total_cmp);
    let ring = 2.0 * PI * 30.0;
    areas[..2].iter().for_each(|&area| near("a cap", area, ring * 2.2, 1e-3));
    areas[2..].iter().for_each(|&area| near("a gore", area, ring * 55.6 / 8.0, 1e-3));
}

/// The look runs along the axis of a torus that carries two balls.
#[test]
fn equators_of_a_ring_with_balls() {
    for (major, minor, r, x) in [(18.0, 4.0, 7.0, 18.0), (28.0, 6.0, 11.0, 28.0)] {
        let mut shapes = Shapes::default();
        let ring = feature::torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, major, minor).unwrap();
        let balls = [-x, x].map(|x| feature::sphere(&mut shapes, Vec3::X * x, r).unwrap());
        let body = join(&shapes, &[&ring, &balls[0], &balls[1]]).unwrap();
        let faces = topology(&shapes, &body).unwrap();
        let all: Vec<u32> = (0..faces.faces.len() as u32).collect();
        let old = size(&shapes, &body);
        let (done, _) =
            timed("equators", || feature::split_silhouette(&mut shapes, &body, &faces, &all, Vec3::Z).unwrap());
        let new = size(&shapes, &done);
        near("volume", new[0], old[0], 1e-5 * old[0]);
        near("area", new[1], old[1], 1e-5 * old[1]);
        // Two balls and two halves of the ring, each above and below.
        assert_eq!(counts(&shapes, &done)[0], 8);
        let faces = topology(&shapes, &done).unwrap();
        let [ball, arc] = ring_with_balls_areas(major, minor, r);
        let mut wanted = [ball, ball, ball, ball, arc, arc, arc, arc];
        wanted.sort_by(f64::total_cmp);
        let mut areas: Vec<f64> = faces.faces.iter().map(|face| face.area).collect();
        areas.sort_by(f64::total_cmp);
        for (found, wanted) in areas.into_iter().zip(wanted) {
            println!("face {found} off {:.1e}", found - wanted);
            near("a face", found, wanted, 1e-6 * wanted);
        }
    }
}

/// A block and a parting surface with two spline ramps that ends inside of it.
#[test]
fn a_mould_for_a_joined_pawn() {
    let mut shapes = Shapes::default();
    // The ball goes through the end of the last cone.
    let last = 11.0 * (1.0 - (8.43f64 / 11.0).powi(2)).sqrt();
    let steps = [
        (-40.0, 18.0),
        (-35.0, 18.0),
        (-31.0, 14.0),
        (-27.0, 14.0),
        (-24.0, 12.0),
        (5.0, 5.5),
        (7.0, 10.0),
        (9.0, 10.0),
        (11.57, last),
    ];
    let mut all: Vec<Body> = steps
        .windows(2)
        .map(|pair| {
            let [(x, r), (y, s)] = [pair[0], pair[1]];
            cone(&mut shapes, Vec3::X * x, r, Vec3::X * y, s).unwrap()
        })
        .collect();
    all.push(feature::sphere(&mut shapes, Vec3::X * 20.0, 11.0).unwrap());
    let pawn = join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap();
    println!("{:?}", counts(&shapes, &pawn));
    let faces = topology(&shapes, &pawn).unwrap();
    let whole = block(&mut shapes, v(-50.0, -28.0, -28.0), v(41.0, 28.0, 28.0)).unwrap();
    let (halves, _) = timed("a mould", || {
        let parting = feature::parting(&mut shapes, &pawn, &faces, Vec3::Z, false).unwrap();
        feature::split_mould(&mut shapes, &parting, &whole, None).unwrap()
    });
    let left = 91.0 * 56.0 * 56.0 - size(&shapes, &pawn)[0];
    let (front, back) = (size(&shapes, &halves.front)[0], size(&shapes, &halves.back)[0]);
    near("front", front, left / 2.0, 1e-5 * left);
    near("back", back, left / 2.0, 1e-5 * left);
}

#[test]
fn a_rest_on_a_joined_handle() {
    let mut shapes = Shapes::default();
    let bar = rod(&mut shapes, Vec3::ZERO, Vec3::X * 120.0, 18.0).unwrap();
    let ball = feature::sphere(&mut shapes, Vec3::X * 120.0, 18.0).unwrap();
    let front = cone(&mut shapes, Vec3::X * -14.0, 12.0, Vec3::ZERO, 18.0).unwrap();
    let handle = join(&shapes, &[&bar, &ball, &front]).unwrap();
    let place = Frame { origin: Vec3::Z * 16.0, ..Frame::WORLD };
    let borders = [rectangle(at(28.0, -10.0), at(78.0, 10.0))];
    let step = Rest { place, borders: &borders, wall: None };
    let (done, seconds) = timed("a rest", || rest(&mut shapes, &handle, &step).unwrap());
    // Beyond the plane is the part of a circle with the half angle acos(16/18), 2 sqrt(68) = 16.5 mm wide; beside it, up
    // to the borders at 10 mm, the rest fills what lies between the circle and the plane.
    let r = 18.0f64;
    let half = (16.0 / r).acos();
    let above = r * r * (half - half.sin() * half.cos());
    // From y = sqrt(68) to 10: 16 - sqrt(324 - y²).
    let under = |y: f64| (y * (r * r - y * y).sqrt() + r * r * (y / r).asin()) / 2.0;
    let a = 68f64.sqrt();
    let beside = 2.0 * (16.0 * (10.0 - a) - (under(10.0) - under(a)));
    near("volume", size(&shapes, &done)[0], size(&shapes, &handle)[0] - 50.0 * (above - beside), 0.05);
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

#[test]
fn a_ball_of_surface_trimmed() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 130.0).unwrap();
    let mut skin = Body { mesh: ball.mesh, solid: false };
    let mut wanted = f64::NAN;
    let ways = [v(0.3, 0.2, 1.0), v(1.0, 0.1, 0.2), v(-0.3, 1.0, 0.4)];
    for (i, way) in ways.into_iter().enumerate() {
        let normal = way.unit().unwrap();
        let plane = Frame::around(normal * -40.0, normal).unwrap();
        let (done, seconds) =
            timed("trim", || trim(&mut shapes, &skin, &[Cutter::Plane(&plane)], &Keep::Front).unwrap());
        skin = done;
        if i == 0 {
            wanted = 2.0 * PI * 130.0 * 170.0;
            near("area", size(&shapes, &skin)[1], wanted, 1e-5 * wanted);
        }
        assert!(seconds < 2.0 * BUSY, "{seconds} s");
    }
    assert!(size(&shapes, &skin)[1] < wanted);
}

/// The areas above the equator of a ball and of one of the two ring pieces between the balls, when balls of radius r sit
/// on the middle line of a torus. Each is a half less what lies inside of the other body, which is one integral.
fn ring_with_balls_areas(major: f64, minor: f64, r: f64) -> [f64; 2] {
    let integral = |to: f64, value: &dyn Fn(f64) -> f64| {
        let count = 200_000;
        let step = to / f64::from(count);
        (0..count).map(|i| value((f64::from(i) + 0.5) * step)).sum::<f64>() * step
    };
    let turn = |cos: f64| cos.clamp(-1.0, 1.0).acos();
    // Of the sphere: every level of height h has the same area for each angle around (Archimedes). Heights are taken as
    // minor * sin t, which keeps the integrand smooth where the tube ends.
    let inside_tube = r * integral(PI / 2.0, &|t| {
        let (h, half) = (minor * t.sin(), minor * t.cos());
        let level = (r * r - h * h).sqrt();
        let cos = |from: f64| (from * from - major * major - level * level) / (2.0 * major * level);
        2.0 * (turn(cos(major - half)) - turn(cos(major + half))) * half
    });
    // Of the torus, above its middle: around the tube by v, around the axis the angle within reach of the ball
    let inside_ball = minor
        * integral(PI, &|v| {
            let (out, up) = (major + minor * v.cos(), minor * v.sin());
            let cos = (out * out + major * major + up * up - r * r) / (2.0 * major * out);
            out * 2.0 * turn(cos)
        });
    let above = 2.0 * PI * PI * major * minor;
    [2.0 * PI * r * r - inside_tube, (above - 2.0 * inside_ball) / 2.0]
}

/// A window with round corners in a round wall, set out by 7 mm: across the wall it grows as the radius does. Its free
/// border has long straight sides beside short steps on the arcs, and only the points tell it there.
#[test]
fn a_window_of_a_round_wall_set_out() {
    let (r, half, high, corner, out) = (120.0f64, 57.0, 28.0, 12.0, 7.0);
    let mut shapes = Shapes::default();
    let wall =
        sheet(&mut shapes, Frame::WORLD, &[border([arc(Vec3::ZERO, r, -PI / 2.0 - 1.4, -PI / 2.0 + 1.4)])], 0.0, 100.0);
    let front = Frame { origin: Vec3::Z * 50.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let pane = [rounded(2.0 * half, 2.0 * high, corner)];
    let cut = [Cutter::Sketch { place: &front, chains: &pane }];
    let window = trim(&mut shapes, &wall.unwrap(), &cut, &Keep::Back).unwrap();
    let parts = topology(&shapes, &window).unwrap();
    let moved = offset(&mut shapes, &window, &parts, &[0], out).unwrap();
    // The straight middle is an angle of the wall, the round corners are added up in strips
    let straight = half - corner;
    let steps = 100_000;
    let corners: f64 = (0..steps)
        .map(|i| {
            let (sin, cos) = ((f64::from(i) + 0.5) * PI / 2.0 / f64::from(steps)).sin_cos();
            let x = straight + corner * sin;
            2.0 * (high - corner * (1.0 - cos)) * r / (r * r - x * x).sqrt() * corner * cos * PI
                / 2.0
                / f64::from(steps)
        })
        .sum();
    let area = 2.0 * (r * (straight / r).asin() * 2.0 * high + corners);
    near("window", size(&shapes, &window)[1], area, 1e-3);
    near("window set out", size(&shapes, &moved)[1], area * (r + out) / r, 0.5);
}
