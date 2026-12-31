// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls along meshes, against closed formulas and against the distance itself.

use body::Mesh;
use body::measure::{Place, Tree};
use common::{ball, cuboid, heap, turned, volume};
use mesh::repair::reversed;
use mesh::unclean::{Inside, cut, join, touches};
use mesh::wall::{Corners, Wall, offset, wall};
use num::Vec3;
use std::f64::consts::PI;

mod common;

fn is_clean(mesh: &Mesh) {
    mesh.check().unwrap();
    assert!(touches(mesh).unwrap().is_empty());
}

fn is_near(is: f64, wanted: f64, part: f64) {
    assert!((is / wanted - 1.0).abs() <= part, "{is} instead of {wanted}: {:e}", is / wanted - 1.0);
}

/// The volume of a box that is rounder and larger by a distance on all sides (J. Steiner, 1840).
fn steiner([a, b, c]: [f64; 3], t: f64) -> f64 {
    a * b * c + 2.0 * (a * b + b * c + c * a) * t + PI * (a + b + c) * t * t + 4.0 / 3.0 * PI * t.powi(3)
}

#[test]
fn a_hollow_block() {
    let block = cuboid([0.0; 3], [20.0, 16.0, 12.0]);
    let made = wall(&block, &Wall::inside(2.0, 0.01)).unwrap();
    is_clean(&made.mesh);
    is_near(volume(&made.mesh), 20.0 * 16.0 * 12.0 - 16.0 * 12.0 * 8.0, 1e-14);
    assert_eq!((made.mesh.triangles.len(), made.hollows, made.step), (24, 1, 6));
    let [low, _] = made.inner.unwrap();
    assert!((low - 2.0).abs() < 1e-12 && made.outer.is_none());
    // The new skin tells which side it came from
    assert!(made.mesh.surfaces[12..].iter().all(|&surface| (12..18).contains(&surface)));
}

#[test]
fn a_wall_around_a_block_is_sharp_or_round() {
    let size = [20.0, 16.0, 12.0];
    let block = cuboid([0.0; 3], size);
    let sharp = wall(&block, &Wall::outside(2.0, Corners::Sharp, 0.01)).unwrap();
    is_clean(&sharp.mesh);
    is_near(volume(&sharp.mesh), 24.0 * 20.0 * 16.0 - 20.0 * 16.0 * 12.0, 1e-13);
    let round = wall(&block, &Wall::outside(2.0, Corners::Round, 0.001)).unwrap();
    is_clean(&round.mesh);
    is_near(volume(&round.mesh), steiner(size, 2.0) - 20.0 * 16.0 * 12.0, 3e-4);
    let [low, high] = round.outer.unwrap();
    assert!(low >= 1.999 && high < 2.0 + 1e-9, "{low} {high}");
}

#[test]
fn a_wall_on_both_sides() {
    let size = [20.0, 16.0, 12.0];
    let how = Wall { inside: 1.0, outside: 1.5, corners: Corners::Sharp, within: 0.01 };
    let made = wall(&cuboid([0.0; 3], size), &how).unwrap();
    is_clean(&made.mesh);
    is_near(volume(&made.mesh), 23.0 * 19.0 * 15.0 - 18.0 * 14.0 * 10.0, 1e-13);
}

/// An L with inner and outer edges.
fn angle() -> Mesh {
    join(&[&cuboid([0.0; 3], [30.0, 10.0, 10.0]), &cuboid([0.0; 3], [10.0, 25.0, 10.0])], Inside::Positive).unwrap()
}

#[test]
fn inner_edges_are_sharp_outside_and_round_inside() {
    let size = volume(&angle());
    is_near(size, 10.0 * (300.0 + 150.0), 1e-14);
    // Inside, the wall is round where the L has its inner edge: a quarter of a circle less a square is missing
    let made = wall(&angle(), &Wall::inside(2.0, 0.0002)).unwrap();
    is_clean(&made.mesh);
    is_near(volume(&made.mesh), size - hollow_of_l(2.0, 10.0), 1e-6);
}

/// The room inside an L of arms 30 and 25 long and 10 wide that keeps a distance from its skin: the L of the moved sides,
/// where the inner corner has a quarter of a disc around it.
fn hollow_of_l(t: f64, wide: f64) -> f64 {
    let arm = wide - 2.0 * t;
    let sides = (30.0 - 2.0 * t) * arm + (25.0 - 2.0 * t - arm) * arm;
    // Moved sides would meet at the corner's own mirror place; the round takes the square in between less a quarter disc
    let more = t * t - PI * t * t / 4.0;
    (sides + more) * (10.0 - 2.0 * t)
}

#[test]
fn a_ball_gets_a_wall_as_thick_as_asked() {
    let fine = ball(Vec3::new(4.0, 5.0, 6.0), 10.0, 40);
    for how in
        [Wall::inside(1.0, 0.02), Wall::outside(1.0, Corners::Round, 0.02), Wall::outside(1.0, Corners::Sharp, 0.02)]
    {
        let made = wall(&fine, &how).unwrap();
        is_clean(&made.mesh);
        let [low, high] = made.inner.or(made.outer).unwrap();
        assert!(low > 0.96 && high < 1.021);
        let solid = 4.0 / 3.0 * PI * if how.inside > 0.0 { 1000.0 - 729.0 } else { 1331.0 - 1000.0 };
        is_near(volume(&made.mesh), solid, 0.03);
    }
}

#[test]
fn a_narrow_part_stays_solid() {
    // Two rooms joined by a bar of 3 mm, with walls of 2 mm: two hollows, and a bar without any
    let parts = [
        cuboid([0.0; 3], [10.0; 3]),
        cuboid([9.0, 3.5, 3.5], [21.0, 6.5, 6.5]),
        cuboid([20.0, 0.0, 0.0], [30.0, 10.0, 10.0]),
    ];
    let whole = join(&[&heap(&parts)], Inside::Positive).unwrap();
    let made = wall(&whole, &Wall::inside(2.0, 0.01)).unwrap();
    is_clean(&made.mesh);
    assert_eq!(made.hollows, 2);
    // Towards the bar each hollow bulges: its wall there is a round around the rim of the opening. The bulge over a square
    // of 3 mm is less than a cube of 3 x 3 x 0.7
    let hollow = volume(&whole) - volume(&made.mesh);
    assert!(hollow > 432.0 && hollow < 432.0 + 2.0 * 6.3);
}

#[test]
fn a_narrow_hole_closes_outside() {
    // A square ring whose hole of 3 mm is gone within walls of 2 mm, and no false hollow is left where it was
    let ring = mesh::unclean::cut(
        &cuboid([0.0; 3], [20.0, 20.0, 10.0]),
        &[&cuboid([8.5, 8.5, -1.0], [11.5, 11.5, 11.0])],
        Inside::Positive,
    )
    .unwrap();
    let made = offset(&ring, 2.0, Corners::Sharp, 0.01).unwrap();
    is_clean(&made);
    is_near(volume(&made), 24.0 * 24.0 * 14.0, 1e-12);
    let round = offset(&ring, 2.0, Corners::Round, 0.002).unwrap();
    is_clean(&round);
    // Over the closed hole the round edges leave a dent
    assert!(
        volume(&round) < steiner([20.0, 20.0, 10.0], 2.0) && volume(&round) > 0.995 * steiner([20.0, 20.0, 10.0], 2.0)
    );
}

#[test]
fn larger_then_smaller_is_the_same_block() {
    let block = turned(&cuboid([0.0; 3], [20.0, 16.0, 12.0]), 0.3, 0.5, 0.7);
    let larger = offset(&block, 3.0, Corners::Sharp, 0.01).unwrap();
    is_near(volume(&larger), 26.0 * 22.0 * 18.0, 1e-13);
    let back = offset(&larger, -3.0, Corners::Sharp, 0.01).unwrap();
    is_near(volume(&back), 20.0 * 16.0 * 12.0, 1e-13);
    assert!(offset(&block, -6.1, Corners::Sharp, 0.01).unwrap_err().to_string().contains("nothing"));
    assert!(offset(&block, -6.0, Corners::Sharp, 0.01).is_err());
}

#[test]
fn an_open_mesh_becomes_a_plate() {
    let mut sheet = cuboid([0.0; 3], [20.0, 16.0, 12.0]);
    sheet.triangles.truncate(4);
    sheet.surfaces.truncate(4);
    sheet.triangles.drain(0..2);
    sheet.surfaces.drain(0..2);
    // One side alone, with a wall above and below
    let how = Wall { inside: 1.0, outside: 2.0, corners: Corners::Round, within: 0.01 };
    let made = wall(&sheet, &how).unwrap();
    is_clean(&made.mesh);
    is_near(volume(&made.mesh), 20.0 * 16.0 * 3.0, 1e-13);
    // A box without its lid: straight rims, sharp or round outside
    let mut open = cuboid([0.0; 3], [20.0, 16.0, 12.0]);
    open.triangles.drain(2..4);
    open.surfaces.drain(2..4);
    let sharp = wall(&open, &Wall::outside(2.0, Corners::Sharp, 0.01)).unwrap();
    is_clean(&sharp.mesh);
    is_near(volume(&sharp.mesh), 24.0 * 20.0 * 14.0 - 20.0 * 16.0 * 12.0, 1e-13);
    let inside = wall(&open, &Wall::inside(2.0, 0.01)).unwrap();
    is_clean(&inside.mesh);
    is_near(volume(&inside.mesh), 20.0 * 16.0 * 12.0 - 16.0 * 12.0 * 10.0, 1e-13);
    let round = wall(&open, &Wall::outside(2.0, Corners::Round, 0.0005)).unwrap();
    is_clean(&round.mesh);
    let (a, b, c, t) = (20.0, 16.0, 12.0, 2.0);
    let edges = PI * t * t / 4.0 * (2.0 * (a + b) + 4.0 * c);
    let wanted = t * (a * b + 2.0 * c * (a + b)) + edges + 4.0 / 8.0 * 4.0 / 3.0 * PI * t.powi(3);
    is_near(volume(&round.mesh), wanted, 2e-4);
}

#[test]
fn wrong_input_is_refused() {
    let block = cuboid([0.0; 3], [10.0; 3]);
    for (inside, outside, within) in
        [(0.0, 0.0, 0.01), (-1.0, 0.0, 0.01), (1.0, 0.0, 0.0), (1.0, 0.0, 0.6), (f64::NAN, 1.0, 0.1)]
    {
        assert!(wall(&block, &Wall { inside, outside, corners: Corners::Round, within }).is_err());
    }
    for thick in [5.0, 6.0, 20.0] {
        let why = wall(&block, &Wall::inside(thick, 0.01)).unwrap_err();
        assert!(why.to_string().contains("no hollow"), "{why}");
    }
    let crossing = heap(&[block.clone(), cuboid([5.0; 3], [15.0; 3])]);
    assert!(wall(&crossing, &Wall::inside(1.0, 0.01)).unwrap_err().to_string().contains("repair"));
    let mut turned_over = block.clone();
    turned_over.triangles[0].swap(1, 2);
    let why = wall(&turned_over, &Wall::inside(1.0, 0.01)).unwrap_err();
    assert!(matches!(why.fault, num::Fault::Refused), "{why}");
    assert!(wall(&Mesh::default(), &Wall::inside(1.0, 0.01)).is_err());
    assert!(offset(&block, 0.0, Corners::Round, 0.01).is_err());
    assert!(offset(&reversed(&block), 1.0, Corners::Round, 0.01).is_err());
}

/// Even numbers from 0 to 1 without a pattern.
fn chance(i: u32) -> f64 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    f64::from(x ^ (x >> 16)) / f64::from(u32::MAX)
}

/// Asks at many places whether they lie in the larger or smaller solid just when their distance to the old one says so.
fn agrees_with_the_distance(name: &str, old: &Mesh, distance: f64, within: f64) {
    let made = offset(old, distance, Corners::Round, within).unwrap_or_else(|why| panic!("{name} {distance}: {why}"));
    is_clean(&made);
    let [before, after] = [old, &made].map(|mesh| Tree::new(mesh).unwrap());
    let mut asked = 0;
    for i in 0..4000 {
        // Near the skin, where something can go wrong
        let corners = old.triangles[i as usize % old.triangles.len()].map(|p| old.points[p as usize]);
        let (u, v) = (chance(8 * i), chance(8 * i + 1));
        let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
        let on = corners[0] + (corners[1] - corners[0]) * u + (corners[2] - corners[0]) * v;
        let step = [2, 3, 4].map(|k| (chance(8 * i + k) - 0.5) * 4.0 * distance.abs());
        let place = on + Vec3::new(step[0], step[1], step[2]);
        let away = before.nearest(place).distance;
        let away = if before.place(place, 0.0) == Some(Place::Inside) { -away } else { away };
        if (away - distance).abs() > 2.0 * within {
            asked += 1;
            assert_eq!(
                after.place(place, 0.0) == Some(Place::Inside),
                away < distance,
                "{name} {distance} at {place:?}: {away}"
            );
        }
    }
    assert!(asked > 3000);
}

#[test]
fn creases_and_saddles_keep_the_distance() {
    let block = cuboid([0.0; 3], [10.0, 10.0, 4.0]);
    let knob = |x: f64, rows: u32| ball(Vec3::new(x, 5.0, 4.0), 3.0, rows);
    let leaning = turned(&cuboid([-2.0; 3], [5.0, 6.0, 9.0]), 0.3, 0.5, 0.7);
    let shapes = [
        ("a knob", join(&[&block, &knob(5.0, 12)], Inside::Positive)),
        ("a dent", cut(&block, &[&knob(5.0, 12)], Inside::Positive)),
        ("a coarse dent", cut(&block, &[&knob(5.0, 6)], Inside::Positive)),
        ("a bite", cut(&block, &[&knob(10.0, 6)], Inside::Positive)),
        ("two leaning blocks", join(&[&block, &leaning], Inside::Positive)),
        ("a leaning cut", cut(&block, &[&leaning], Inside::Positive)),
    ];
    for (name, shape) in shapes {
        for distance in [0.5, -0.5] {
            agrees_with_the_distance(name, shape.as_ref().unwrap(), distance, 0.02);
        }
    }
}

/// Four blocks and a ball that lean any way, less another ball.
fn heap_of_blocks(seed: u32) -> Mesh {
    let part = |k: u32| chance(seed * 1000 + k);
    let mut parts = Vec::new();
    for i in 0..4 {
        let k = 20 * i;
        let block = cuboid([0.0; 3], [3.0 + 12.0 * part(k), 3.0 + 12.0 * part(k + 1), 2.0 + 8.0 * part(k + 2)]);
        let block = turned(&block, 3.0 * part(k + 3), 3.0 * part(k + 4), 3.0 * part(k + 5));
        let at = Vec3::new(part(k + 6), part(k + 7), part(k + 8)) * 8.0;
        parts.push(Mesh { points: block.points.iter().map(|p| *p + at).collect(), ..block });
    }
    parts.push(ball(Vec3::new(part(90), part(91), part(92)) * 6.0, 4.0 + 3.0 * part(93), 12));
    let all = join(&parts.iter().collect::<Vec<_>>(), Inside::Positive).unwrap();
    let hole = ball(Vec3::new(part(94), part(95), part(96)) * 9.0, 2.0 + 3.0 * part(97), 10);
    cut(&all, &[&hole], Inside::Positive).unwrap()
}

#[test]
fn heaps_of_blocks_keep_the_distance() {
    // Here the wall has false hollows that hang together with the outside, and needles without number
    for seed in 0..3 {
        for distance in [0.5, -0.5] {
            agrees_with_the_distance(&format!("heap {seed}"), &heap_of_blocks(seed), distance, 0.02);
        }
    }
}

#[test]
#[ignore = "takes two minutes"]
fn many_heaps_of_blocks_keep_the_distance() {
    for seed in 3..60 {
        for distance in [0.5, -0.5] {
            agrees_with_the_distance(&format!("heap {seed}"), &heap_of_blocks(seed), distance, 0.02);
        }
    }
}
