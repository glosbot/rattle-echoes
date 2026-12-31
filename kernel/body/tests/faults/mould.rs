// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moulds and silhouettes.

use crate::make::*;
use body::{Body, Shapes, join, topology};
use feature::{Axis, Extrude};
use geom::Frame;
use num::{Fault, Vec3};
use std::f64::consts::PI;

/// A look that is tilted against the axis of a ring with two balls: the lines on the ring are fitted curves of many
/// pieces.
#[test]
fn a_tilted_look_at_a_ring_with_balls() {
    for way in [Vec3::new(1.0, 0.0, 1.0), Vec3::new(0.766, 0.0, 0.643), Vec3::new(0.0, 0.766, 0.643)] {
        let mut shapes = Shapes::default();
        let ring = feature::torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 18.0, 4.0).unwrap();
        let balls = [-18.0, 18.0].map(|x| feature::sphere(&mut shapes, Vec3::X * x, 7.0).unwrap());
        let body = join(&shapes, &[&ring, &balls[0], &balls[1]]).unwrap();
        let faces = topology(&shapes, &body).unwrap();
        let all: Vec<u32> = (0..faces.faces.len() as u32).collect();
        let old = size(&shapes, &body);
        let (done, _) = timed("tilted", || feature::split_silhouette(&mut shapes, &body, &faces, &all, way).unwrap());
        let new = size(&shapes, &done);
        near("volume", new[0], old[0], 1e-5 * old[0]);
        near("area", new[1], old[1], 1e-5 * old[1]);
        // The body is the same turned around its middle point, so every face in front has its twin behind
        let faces = topology(&shapes, &done).unwrap();
        assert_eq!(faces.faces.len(), 8);
        let mut areas: Vec<f64> = faces.faces.iter().map(|face| face.area).collect();
        areas.sort_by(f64::total_cmp);
        for pair in areas.chunks(2) {
            near("twins", pair[0], pair[1], 1e-5 * pair[1]);
        }
    }
}

/// The mould of a part that lies with its axis along `axis`, opened along `pull`, both of length 1 and square to each
/// other. The part has a plane of symmetry across the pull, so both halves get half of what is left of the block.
fn halves_alike(shapes: &mut Shapes, part: &Body, pull: Vec3, axis: Vec3, what: &str) {
    let faces = topology(shapes, part).unwrap();
    let place = Frame { origin: Vec3::ZERO, x: axis, y: pull.cross(axis), z: pull };
    let outline = border([
        line(at(-50.0, -28.0), at(50.0, -28.0)),
        line(at(50.0, -28.0), at(50.0, 28.0)),
        line(at(50.0, 28.0), at(-50.0, 28.0)),
        line(at(-50.0, 28.0), at(-50.0, -28.0)),
    ]);
    let step = Extrude { place, borders: &[outline], start: -28.0, end: 28.0, taper: [0.0; 2], solid: true };
    let whole = feature::extrude(shapes, &step).unwrap();
    let (halves, _) = timed(what, || {
        let parting = feature::parting(shapes, part, &faces, pull, false).unwrap();
        feature::split_mould(shapes, &parting, &whole, None).unwrap()
    });
    let left = 100.0 * 56.0 * 56.0 - size(shapes, part)[0];
    let (front, back) = (size(shapes, &halves.front)[0], size(shapes, &halves.back)[0]);
    println!("{what}: front {:.1e} back {:.1e} off", front - left / 2.0, back - left / 2.0);
    near("front", front, left / 2.0, 1e-5 * left);
    near("back", back, left / 2.0, 1e-5 * left);
}

/// Rods end to end along `axis`, each from one place on it to the next with a radius, and the volume that they enclose.
fn shaft(shapes: &mut Shapes, axis: Vec3, rods: &[(f64, f64, f64)]) -> (Body, f64) {
    let bodies: Vec<Body> =
        rods.iter().map(|&(from, to, r)| cone(shapes, axis * from, r, axis * to, r).unwrap()).collect();
    let body = join(shapes, &bodies.iter().collect::<Vec<_>>()).unwrap();
    let volume = rods.iter().map(|&(from, to, r)| PI * r * r * (to - from)).sum();
    (body, volume)
}

/// The step between two diameters of a part that lies on its side is formed by both halves.
#[test]
fn moulds_for_shafts_with_steps() {
    let tilted = (Vec3::new(2.0, -1.0, 2.0) / 3.0, Vec3::new(1.0, 2.0, 0.0) / 5f64.sqrt());
    let turned = (Vec3::Z, Vec3::new(0.8, 0.6, 0.0));
    let shafts: [(&str, &[(f64, f64, f64)]); 4] = [
        ("two diameters", &[(-30.0, 0.0, 10.0), (0.0, 30.0, 6.0)]),
        ("three diameters", &[(-30.0, -10.0, 8.0), (-10.0, 12.0, 14.0), (12.0, 30.0, 5.0)]),
        ("a groove", &[(-30.0, -4.0, 12.0), (-4.0, 4.0, 7.0), (4.0, 30.0, 12.0)]),
        ("a collar", &[(-30.0, -3.0, 7.0), (-3.0, 3.0, 15.0), (3.0, 30.0, 7.0)]),
    ];
    for (pull, axis) in [(Vec3::Z, Vec3::X), turned, tilted] {
        for (what, rods) in shafts {
            let mut shapes = Shapes::default();
            let (part, volume) = shaft(&mut shapes, axis, rods);
            near("the shaft", size(&shapes, &part)[0], volume, 1e-5 * volume);
            halves_alike(&mut shapes, &part, pull, axis, what);
        }
    }
}

/// Without the last cone's rim on the ball: the ball crosses the cone.
#[test]
fn a_mould_for_a_pawn_of_cones_and_a_ball() {
    let mut shapes = Shapes::default();
    let steps = [(-40.0, 18.0), (-35.0, 18.0), (-31.0, 14.0), (-27.0, 14.0), (-24.0, 12.0), (5.0, 5.5)];
    let neck = [(5.0, 5.5), (7.0, 10.0), (9.0, 10.0), (11.57, 7.07)];
    let mut all: Vec<Body> = steps
        .windows(2)
        .chain(neck.windows(2))
        .map(|pair| {
            let [(x, r), (y, s)] = [pair[0], pair[1]];
            cone(&mut shapes, Vec3::X * x, r, Vec3::X * y, s).unwrap()
        })
        .collect();
    all.push(feature::sphere(&mut shapes, Vec3::X * 19.5, 11.0).unwrap());
    let pawn = join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap();
    halves_alike(&mut shapes, &pawn, Vec3::Z, Vec3::X, "a pawn");
}

/// A pull that is not square to the axis is held by the step.
#[test]
fn a_step_holds_a_part_that_is_pulled_askew() {
    let mut shapes = Shapes::default();
    let (part, _) = shaft(&mut shapes, Vec3::X, &[(-30.0, 0.0, 10.0), (0.0, 30.0, 6.0)]);
    let faces = topology(&shapes, &part).unwrap();
    let askew = Vec3::new(0.3, 0.0, 1.0);
    let why = feature::parting(&mut shapes, &part, &faces, askew, false).unwrap_err().to_string();
    assert!(why.contains("undercut"), "{why}");
}

/// With the thin rod off the middle of the thick one, the parting lines meet the step at four places of two heights. A
/// straight line cannot join them, and the refusal says so.
#[test]
fn a_step_off_the_middle_is_not_divided() {
    let mut shapes = Shapes::default();
    let thick = cone(&mut shapes, Vec3::X * -30.0, 10.0, Vec3::ZERO, 10.0).unwrap();
    let thin = cone(&mut shapes, Vec3::Z * 2.0, 6.0, v(30.0, 0.0, 2.0), 6.0).unwrap();
    let part = join(&shapes, &[&thick, &thin]).unwrap();
    let faces = topology(&shapes, &part).unwrap();
    let why = feature::parting(&mut shapes, &part, &faces, Vec3::Z, false).unwrap_err();
    assert_eq!(why.fault, Fault::Missing, "{why}");
}
