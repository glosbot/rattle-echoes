// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that nearly touch, or whose faces nearly lie in each other, divided by each other.

use crate::make::*;
use body::partition::{Part, divide};
use body::{Body, Shapes};
use geom::Frame;
use num::{Fault, Vec3};
use std::f64::consts::PI;

/// The volumes of the parts of these bodies alone, the smallest first.
fn volumes(shapes: &Shapes, parts: &[Part], from: &[u32]) -> Vec<f64> {
    let own = parts.iter().filter(|part| part.from == from);
    let mut sizes: Vec<f64> = own.map(|part| size(shapes, &part.body)[0]).collect();
    sizes.sort_by(f64::total_cmp);
    sizes
}

fn all_near(what: &str, found: &[f64], wanted: &[f64], slack: f64) {
    assert_eq!(found.len(), wanted.len(), "{what}: {found:?}");
    found.iter().zip(wanted).for_each(|(&found, &wanted)| near(what, found, wanted, slack));
}

/// Their skins run beside each other within 0.0001 mm all around, with crossings that are nearly level.
#[test]
fn two_rods_a_little_apart() {
    let (r, d, low, high) = (7.81f64, 0.0001f64, 6.0, 12.5);
    let mut shapes = Shapes::default();
    let one = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, high), r).unwrap();
    let two = rod(&mut shapes, v(d, 0.0, low - high), v(d, 0.0, low), r).unwrap();
    let (parts, _) = timed("two rods", || divide(&mut shapes, &[&one, &two]).unwrap());
    let lens = 2.0 * r * r * (d / (2.0 * r)).acos() - d / 2.0 * (4.0 * r * r - d * d).sqrt();
    let rest = PI * r * r * high - lens * low;
    all_near("both", &volumes(&shapes, &parts.solids, &[0, 1]), &[lens * low], 1e-5);
    all_near("the first", &volumes(&shapes, &parts.solids, &[0]), &[rest], 1e-5);
    all_near("the second", &volumes(&shapes, &parts.solids, &[1]), &[rest], 1e-5);
}

/// The rim of a cone runs along a ball. Between the facets of both lie thin crumbs, which are no parts.
#[test]
fn a_cone_whose_rim_lies_on_a_ball() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let tip = cone(&mut shapes, v(0.0, 0.0, -4.0), 3.0, v(0.0, 0.0, -0.5), 0.0).unwrap();
    let parts = divide(&mut shapes, &[&ball, &tip]).unwrap();
    let inner = PI * 9.0 * 3.5 / 3.0;
    let cap = PI * (15.0 - 1.0) / 3.0;
    all_near("the cone", &volumes(&shapes, &parts.solids, &[0, 1]), &[inner], 1e-6);
    all_near("the ball", &volumes(&shapes, &parts.solids, &[0]), &[cap, PI * 500.0 / 3.0 - inner - cap], 1e-6);
    assert!(volumes(&shapes, &parts.solids, &[1]).is_empty());
}

/// Two boxes that lean against each other by a ten-thousandth: the faces at the bottom and at the top part by 0.0005 mm.
#[test]
fn a_box_that_leans_a_little() {
    let slope = 0.006f64.to_radians();
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(10.0, 8.0, 5.0)).unwrap();
    let place = Frame {
        origin: Vec3::X * 5.0,
        x: v(slope.cos(), 0.0, slope.sin()),
        y: Vec3::Y,
        z: v(-slope.sin(), 0.0, slope.cos()),
    };
    let two = raise(&mut shapes, place, &[rectangle(Vec3::ZERO, at(10.0, 8.0))], 0.0, 5.0).unwrap();
    let parts = divide(&mut shapes, &[&one, &two]).unwrap();
    // The wedge below the second box, and what is on the other side of its leaning wall
    let below = 8.0 * 25.0 / 2.0 * slope.tan();
    let beside = 8.0 * (25.0 - 25.0 / 2.0 * slope.tan());
    all_near("the first", &volumes(&shapes, &parts.solids, &[0]), &[below, beside], 1e-5);
    all_near("both", &volumes(&shapes, &parts.solids, &[0, 1]), &[400.0 - below - beside], 1e-5);
}

/// The end of a rod touches the wall of a box in nearly a whole line. It is said, and soon, that this is missing.
#[test]
fn what_comes_to_no_end_is_refused_soon() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, v(4.5, -8.0, -1.0), v(10.5, 8.0, 6.0)).unwrap();
    let way = v(0.7548062368981504, 0.08184051620994741, -0.6508223065062709).unit().unwrap();
    let side = (Vec3::X - way * way.x).unit().unwrap();
    let place = Frame { origin: Vec3::ZERO, x: side, y: way.cross(side), z: way };
    let two = raise(&mut shapes, place, &[circle(Vec3::ZERO, 4.5)], 0.0, 5.0).unwrap();
    let all: [&Body; 2] = [&one, &two];
    let (found, seconds) = timed("refused", || divide(&mut shapes, &all));
    match found {
        Err(error) => assert_eq!(error.fault, Fault::Missing, "{}", error.text),
        // Another turn of the facets may well come to an end; then the parts have to be right
        Ok(parts) => {
            let sum: f64 = parts.solids.iter().map(|part| size(&shapes, &part.body)[0]).sum();
            let common = size(&shapes, &body::common(&shapes, &all).unwrap())[0];
            near("the sum", sum, 6.0 * 16.0 * 7.0 + PI * 4.5 * 4.5 * 5.0 - common, 1e-3);
        }
    }
    assert!(seconds < 10.0 * BUSY, "{seconds} s");
}
