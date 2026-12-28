// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies divided by each other: the number of rooms, their volumes and what is made of them, by hand.

use crate::block;
use body::partition::Partition;
use body::{Body, Shapes, measure, topology};
use feature::{End, cone, sphere};
use num::Vec3;
use std::f64::consts::PI;

fn volumes(shapes: &Shapes, bodies: &[&Body]) -> Vec<(Vec<u32>, f64)> {
    let parts = Partition::new(shapes, bodies).expect("a partition");
    let rooms = parts.rooms();
    let each: Vec<Vec<u32>> = (0..rooms.len() as u32).map(|room| vec![room]).collect();
    let made = parts.solids(shapes, &each).expect("solids");
    let mut found: Vec<(Vec<u32>, f64)> = Vec::new();
    for (room, body) in rooms.iter().zip(&made) {
        topology(shapes, body).expect("faces");
        found.push((room.inside.clone(), measure(shapes, body).expect("a measure").volume));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    found
}

fn check(found: Vec<(Vec<u32>, f64)>, wanted: &[(&[u32], f64)]) {
    assert_eq!(found.len(), wanted.len(), "{found:?}");
    for ((inside, volume), (own, size)) in found.iter().zip(wanted) {
        assert_eq!(inside, own);
        assert!((volume - size).abs() <= 1e-6 * size, "{volume} and not {size}: {found:?}");
    }
}

#[test]
fn two_blocks_that_overlap() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0; 3]);
    let b = block(&mut shapes, [6.0; 3], [10.0; 3]);
    check(volumes(&shapes, &[&a, &b]), &[(&[0], 936.0), (&[0, 1], 64.0), (&[1], 936.0)]);
}

#[test]
fn faces_and_bodies_that_lie_on_each_other() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0; 3]);
    let b = block(&mut shapes, [10.0, 2.0, 3.0], [5.0; 3]);
    check(volumes(&shapes, &[&a, &b]), &[(&[0], 1000.0), (&[1], 125.0)]);
    check(volumes(&shapes, &[&a, &a]), &[(&[0, 1], 1000.0)]);
    let c = block(&mut shapes, [2.0, 2.0, 0.0], [3.0, 3.0, 10.0]);
    check(volumes(&shapes, &[&a, &c]), &[(&[0], 910.0), (&[0, 1], 90.0)]);
}

#[test]
fn a_ball_a_pin_and_a_block() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, -10.0], [20.0, 20.0, 10.0]);
    let ball = sphere(&mut shapes, Vec3::ZERO, 12.0).expect("a ball");
    let half = 2.0 / 3.0 * PI * 6f64.powi(3);
    let small = sphere(&mut shapes, Vec3::ZERO, 6.0).expect("a ball");
    check(volumes(&shapes, &[&a, &small]), &[(&[0], 4000.0 - half), (&[0, 1], half), (&[1], half)]);
    // A shell between two balls: a cavity with something in it
    let shell = 4.0 / 3.0 * PI * (12f64.powi(3) - 6f64.powi(3));
    check(volumes(&shapes, &[&ball, &small]), &[(&[0], shell), (&[0, 1], 2.0 * half)]);
}

#[test]
fn three_crossing_pins() {
    let mut shapes = Shapes::default();
    let mut pin = |way: Vec3| {
        let end = |along: f64| End { centre: way * along, radius: 5.0 };
        cone(&mut shapes, end(-20.0), end(20.0)).expect("a pin")
    };
    let pins = [pin(Vec3::X), pin(Vec3::Y), pin(Vec3::Z)];
    let found = volumes(&shapes, &[&pins[0], &pins[1], &pins[2]]);
    let common: f64 = found.iter().filter(|(inside, _)| inside.len() == 3).map(|room| room.1).sum();
    // Steinmetz: 8 (2 - sqrt 2) r3
    let wanted = 8.0 * (2.0 - 2f64.sqrt()) * 125.0;
    assert!((common - wanted).abs() < 1e-5 * wanted, "{common} {wanted}");
    let two: f64 = found.iter().filter(|(inside, _)| inside.contains(&0) && inside.contains(&1)).map(|r| r.1).sum();
    assert!((two - 16.0 / 3.0 * 125.0).abs() < 1e-5 * two, "{two}");
}

#[test]
fn two_pins_and_a_ball() {
    let mut shapes = Shapes::default();
    let mut pin = |way: Vec3| {
        let end = |along: f64| End { centre: way * along, radius: 8.0 };
        cone(&mut shapes, end(-20.0), end(20.0)).expect("a pin")
    };
    let pins = [pin(Vec3::X), pin(Vec3::Y)];
    let ball = sphere(&mut shapes, Vec3::ZERO, 11.0).expect("a ball");
    let found = volumes(&shapes, &[&pins[0], &pins[1], &ball]);
    let sum = |body: u32| -> f64 { found.iter().filter(|(inside, _)| inside.contains(&body)).map(|r| r.1).sum() };
    assert!((sum(0) - 2560.0 * PI).abs() < 1e-5 * sum(0), "{}", sum(0));
    assert!((sum(2) - 4.0 / 3.0 * PI * 1331.0).abs() < 1e-5 * sum(2), "{}", sum(2));
}
