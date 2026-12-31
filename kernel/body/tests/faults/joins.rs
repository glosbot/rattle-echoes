// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Joins, contacts and common parts.

use crate::make::*;
use body::{Body, Shapes, contact, cut, intersect, join};
use feature::Axis;
use num::Vec3;
use std::f64::consts::PI;

/// A torus of the tube's radius 3 and a cone that begins inside of the tube with the same radius.
#[test]
fn a_claw_on_a_ring() {
    let mut shapes = Shapes::default();
    let torus = feature::torus(&mut shapes, &Axis { origin: at(100.0, 0.0), direction: Vec3::Z }, 13.6, 3.0).unwrap();
    let claw = cone(&mut shapes, v(109.6, 9.6, 0.0), 3.0, v(131.0, 31.0, 26.0), 2.6).unwrap();
    let (both, _) = timed("a claw on a ring", || join(&shapes, &[&torus, &claw]).unwrap());
    let shared = size(&shapes, &intersect(&shapes, &torus, &claw).unwrap());
    let [volume, area] = size(&shapes, &both);
    println!("{volume} {area}, common {shared:?}, {:?}", counts(&shapes, &both));
    let whole = 2.0 * PI * PI * 13.6 * 9.0 + size(&shapes, &claw)[0];
    near("volume", volume + shared[0], whole, 1e-3);
    // What OpenCascade makes of the same two solids.
    near("volume", volume, 3329.870242819, 1e-5);
    near("area", area, 2263.935002773, 1e-5);
}

/// Rods that already carry a ball at each end, and touch nothing else.
fn lamp(shapes: &mut Shapes, joined: bool) -> Vec<Body> {
    let mut all = Vec::new();
    for (low, high) in around(14, 58.0, 0.0).zip(around(14, 46.0, 90.0)) {
        let high = high + Vec3::Z * 125.0;
        let stick = rod(shapes, low, high, 1.4).unwrap();
        let balls = [low, high].map(|end| feature::sphere(shapes, end, 3.0).unwrap());
        if joined {
            all.push(join(shapes, &[&stick, &balls[0], &balls[1]]).unwrap());
        } else {
            all.push(stick);
            all.extend(balls);
        }
    }
    all
}

/// A ball of radius R on a rod of radius r: what the ball adds beyond the rod that ends in its middle.
fn ball_on_rod(big: f64, r: f64) -> f64 {
    let deep = (big * big - r * r).sqrt();
    // The rod up to the middle has a cylinder and a cap in the ball.
    let shared = PI * r * r * deep + PI * (big - deep).powi(2) * (2.0 * big + deep) / 3.0;
    4.0 / 3.0 * PI * big.powi(3) - shared
}

#[test]
fn bodies_that_lie_apart() {
    let mut shapes = Shapes::default();
    let all = lamp(&mut shapes, true);
    let (one, seconds) = timed("14 rods apart", || join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap());
    let sum: f64 = all.iter().map(|body| size(&shapes, body)[0]).sum();
    near("volume", size(&shapes, &one)[0], sum, 1e-6 * sum);
    assert_eq!(body::pieces(&one).unwrap().len(), 14);
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

#[test]
fn many_balls_and_rods() {
    let mut shapes = Shapes::default();
    let all = lamp(&mut shapes, false);
    let (one, seconds) = timed("14 rods and 28 balls", || join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap());
    let long = (all[0].mesh.points.iter().fold(0.0, |_: f64, _| 0.0), {
        let (a, b) = (at(58.0, 0.0), v(0.0, 46.0, 125.0));
        (b - a).length()
    })
        .1;
    let wanted = 14.0 * (PI * 1.4 * 1.4 * long + 2.0 * ball_on_rod(3.0, 1.4));
    near("volume", size(&shapes, &one)[0], wanted, 1e-6 * wanted);
    assert_eq!(body::pieces(&one).unwrap().len(), 14);
    assert!(seconds < 20.0 * BUSY, "{seconds} s");
}

/// Rods of one radius from one point to the corners of a cube, with a ball of the same radius in the middle.
#[test]
fn rods_that_meet_in_a_point() {
    let mut shapes = Shapes::default();
    let mut all = vec![feature::sphere(&mut shapes, Vec3::ZERO, 2.0).unwrap()];
    for way in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
        all.push(rod(&mut shapes, Vec3::ZERO, way * 12.0, 2.0).unwrap());
    }
    let (one, seconds) = timed("6 rods and a ball", || join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap());
    // Three whole rods of one radius share 16 r³/3 in pairs and (16 - 8 sqrt 2) r³ all together.
    let r = 2.0f64;
    let wanted = 3.0 * PI * r * r * 24.0 - 3.0 * 16.0 / 3.0 * r.powi(3) + (16.0 - 8.0 * 2f64.sqrt()) * r.powi(3);
    near("volume", size(&shapes, &one)[0], wanted, 1e-5 * wanted);
    println!("{:?}", counts(&shapes, &one));
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

/// Eight aslant rods with balls of their own radius at both ends, as the bars of a lattice.
#[test]
fn a_cell_of_a_lattice() {
    let mut shapes = Shapes::default();
    let mut all = vec![feature::sphere(&mut shapes, Vec3::ZERO, 1.5).unwrap()];
    for i in 0..8 {
        let sign = |bit: i32| if i & bit == 0 { 10.0 } else { -10.0 };
        let corner = v(sign(1), sign(2), sign(4));
        all.push(rod(&mut shapes, Vec3::ZERO, corner, 1.5).unwrap());
        all.push(feature::sphere(&mut shapes, corner, 1.5).unwrap());
    }
    let refs: Vec<&Body> = all.iter().collect();
    let (one, seconds) = timed("8 aslant rods and 9 balls", || join(&shapes, &refs).unwrap());
    let back: Vec<&Body> = all.iter().rev().collect();
    let other = join(&shapes, &back).unwrap();
    let (a, b) = (size(&shapes, &one), size(&shapes, &other));
    near("volume", a[0], b[0], 1e-6 * a[0]);
    println!("{a:?} {b:?} {:?} {:?}", counts(&shapes, &one), counts(&shapes, &other));
    assert!(seconds < 10.0 * BUSY, "{seconds} s");
}

/// The gearbox foot with round corners.
#[test]
fn a_contact_with_a_round_outline() {
    let mut shapes = Shapes::default();
    let holes = [(-37.0, -24.0), (37.0, -24.0), (37.0, 24.0), (-37.0, 24.0)].map(|(x, y)| at(x, y));
    let mut upper = vec![rounded(90.0, 64.0, 8.0)];
    upper.extend(holes.iter().map(|p| hole(*p, 4.5)));
    let flange = raise(&mut shapes, level(0.0), &upper, 0.0, 7.0).unwrap();
    let mut lower = vec![rectangle(at(-66.0, -44.0), at(66.0, 44.0))];
    lower.extend(holes.iter().map(|p| hole(*p, 3.0)));
    let plate = raise(&mut shapes, level(0.0), &lower, -10.0, 0.0).unwrap();
    let groove =
        raise(&mut shapes, level(0.0), &[circle(Vec3::ZERO, 23.5), hole(Vec3::ZERO, 18.5)], -2.0, 1.0).unwrap();
    let plate = cut(&shapes, &plate, &[&groove]).unwrap();
    let touch = contact(&shapes, &flange, &plate).unwrap();
    let wanted = 90.0 * 64.0 - (4.0 - PI) * 64.0 - 4.0 * PI * 4.5 * 4.5 - PI * (23.5 * 23.5 - 18.5 * 18.5);
    let [_, area] = size(&shapes, &touch);
    println!("{:?}", counts(&shapes, &touch));
    near("area", area, wanted, 1e-6 * wanted);
}

/// Prisms with many corners are no cylinders, and a plate can end on a round outline and on a polygon at once.
#[test]
fn contacts_of_polygons() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-30.0, -30.0, -5.0), v(30.0, 30.0, 0.0)).unwrap();
    for count in [6, 16, 24, 60] {
        let corners: Vec<Vec3> = around(count, 10.0, 7.0).collect();
        let post = raise(&mut shapes, level(0.0), &[polygon(&corners)], 0.0, 9.0).unwrap();
        let area = count as f64 / 2.0 * 100.0 * (2.0 * PI / count as f64).sin();
        let touch = contact(&shapes, &post, &plate).unwrap();
        near(&format!("{count} corners"), size(&shapes, &touch)[1], area, 1e-9 * area);
        assert_eq!(counts(&shapes, &touch), [1, count, count]);
        // Half of it beyond the end of the plate
        let end = block(&mut shapes, v(-30.0, 0.0, -5.0), v(30.0, 30.0, 0.0)).unwrap();
        let wanted: f64 = (0..count)
            .map(|i| {
                let ([a, b], zero) = ([corners[i], corners[(i + 1) % count]], |p: Vec3| p.y <= 0.0);
                let (a, b) = match [zero(a), zero(b)] {
                    [true, true] => return 0.0,
                    [false, false] => (a, b),
                    [below, _] => {
                        let cross = a + (b - a) * (a.y / (a.y - b.y));
                        if below { (cross, b) } else { (a, cross) }
                    }
                };
                (a.x * b.y - a.y * b.x) / 2.0
            })
            .sum();
        near(
            &format!("{count} corners, cut"),
            size(&shapes, &contact(&shapes, &post, &end).unwrap())[1],
            wanted,
            1e-5 * area,
        );
    }
}

/// Round outlines that end on each other where no point of either mesh lies.
#[test]
fn a_contact_of_two_discs() {
    let mut shapes = Shapes::default();
    let below = rod(&mut shapes, v(0.0, 0.0, -5.0), Vec3::ZERO, 20.0).unwrap();
    for x in [7.3, 18.0, 31.1] {
        let above = rod(&mut shapes, v(x, 0.7, 0.0), v(x, 0.7, 4.0), 20.0).unwrap();
        let d = x.hypot(0.7);
        let wanted = 800.0 * (d / 40.0).acos() - d / 2.0 * (1600.0 - d * d).sqrt();
        let touch = contact(&shapes, &above, &below).unwrap();
        println!("{:?}", counts(&shapes, &touch));
        near("area", size(&shapes, &touch)[1], wanted, 1e-6 * wanted);
    }
}

/// A ring with a hub and three round spokes.
#[test]
fn a_wheel_with_round_spokes() {
    let mut shapes = Shapes::default();
    let ring =
        feature::torus(&mut shapes, &Axis { origin: v(0.0, 0.0, 330.0), direction: Vec3::Z }, 110.0, 5.0).unwrap();
    let hub = rod(&mut shapes, v(0.0, 0.0, 326.0), v(0.0, 0.0, 334.0), 16.0).unwrap();
    let mut all = vec![ring, hub];
    for way in around(3, 1.0, 0.0) {
        let middle = v(0.0, 0.0, 330.0);
        all.push(rod(&mut shapes, middle + way * 10.0, middle + way * 110.0, 3.0).unwrap());
    }
    let (one, _) = timed("a wheel", || join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap());
    // One spoke: what lies between the hub and the tube. Integrated over the disc of the spoke.
    let count = 2000;
    let mut spoke = 0.0;
    for i in 0..count {
        for j in 0..200 {
            let (r, a) = (3.0 * (f64::from(i) + 0.5) / f64::from(count), PI * 2.0 * (f64::from(j) + 0.5) / 200.0);
            let (y, z) = (r * a.cos(), r * a.sin());
            let end = ((110.0 - (25.0 - z * z).sqrt()).powi(2) - y * y).sqrt();
            let start = (256.0 - y * y).sqrt();
            spoke += (end - start) * r * 3.0 / f64::from(count) * PI * 2.0 / 200.0;
        }
    }
    let wanted = 2.0 * PI * PI * 110.0 * 25.0 + PI * 256.0 * 8.0 + 3.0 * spoke;
    println!("{:?}", counts(&shapes, &one));
    near("volume", size(&shapes, &one)[0], wanted, 2e-6 * wanted);
}
