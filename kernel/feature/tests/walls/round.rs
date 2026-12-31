// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Skins that go round the edges from which their faces part.

use crate::parts::{Part, arc, circle, close, hole, line, outline, polygon, rectangle, v};
use crate::vanish::{flat, pyramid};
use crate::{face, try_shell};
use body::{Mesh, join};
use feature::{Corners, End, OwnWall, Shell, cone};
use num::{Fault, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

fn try_round(part: &Part, open: &[u32], inside: f64, outside: f64) -> Result<Part> {
    try_shell(part, &Shell { open, inside, outside, corners: Corners::Round, ..Shell::default() })
}

#[track_caller]
fn round(part: &Part, open: &[u32], inside: f64, outside: f64) -> Part {
    try_round(part, open, inside, outside).unwrap_or_else(|error| panic!("{error}"))
}

/// Steiner: what a skin at the distance `t` around a convex body adds to its volume. The body has flat faces only, and
/// the sum of its edges times half the angle by which each bends is all that has to be known.
fn steiner(mesh: &Mesh, t: f64) -> f64 {
    let (mut area, mut bend) = (0.0, 0.0);
    let mut sides: BTreeMap<(u32, u32), Vec3> = BTreeMap::new();
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.points[i as usize]);
        let across = (b - a).cross(c - a);
        area += across.length() / 2.0;
        for i in 0..3 {
            sides.insert((corners[i], corners[(i + 1) % 3]), across.unit().expect("a triangle"));
        }
    }
    for ((a, b), normal) in &sides {
        let long = (mesh.points[*a as usize] - mesh.points[*b as usize]).length();
        let other = sides[&(*b, *a)];
        // Each edge is there twice
        bend += long * normal.cross(other).length().atan2(normal.dot(other)) / 4.0;
    }
    area * t + bend * t * t + 4.0 / 3.0 * PI * t.powi(3)
}

#[track_caller]
fn convex(part: &Part, t: f64) -> Part {
    let made = round(part, &[], 0.0, t);
    close(made.volume(), steiner(&part.body.mesh, t));
    made
}

#[test]
fn a_block() {
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    // Six sides, twelve cylinders, eight balls, and the six sides of the room
    assert_eq!(convex(&block, 2.0).topology.faces.len(), 26 + 6);
    assert_eq!(round(&block, &[], 0.0, 2.0).round_faces(), [12, 12, 8, 0]);
    for t in [0.01, 0.5, 30.0] {
        convex(&block, t);
    }
    // Open at the top: there the skin ends flat
    let top = face(&block, 0.0, 0.0, 20.0);
    for (inside, outside) in [(0.0, 2.0), (1.0, 1.5)] {
        let made = round(&block, &[top], inside, outside);
        let (a, b, c, t) = (40.0, 30.0, 20.0, outside);
        let out = (a * b + 2.0 * (a + b) * t + PI * t * t) * c + a * b * t + (a + b) * PI * t * t / 2.0;
        let out = out + 2.0 / 3.0 * PI * t * t * t;
        close(made.volume(), out - (a - 2.0 * inside) * (b - 2.0 * inside) * (c - inside));
    }
    // Two openings beside each other, and all but one
    let side = face(&block, 20.0, 0.0, 10.0);
    let made = round(&block, &[top, side], 0.0, 2.0);
    // Three walls: the bottom, x = -20 and the two at y = ±15. Of eight edges between them five are round
    let quarter = PI * 4.0 / 4.0;
    let walls = 2.0 * (40.0 * 30.0 + 30.0 * 20.0 + 2.0 * 40.0 * 20.0);
    close(made.volume(), walls + quarter * (30.0 + 2.0 * 40.0 + 2.0 * 20.0) + 2.0 * 4.0 / 3.0 * PI);
    let others: Vec<u32> = (0..6).filter(|face| *face != top).collect();
    close(round(&block, &others, 0.0, 2.0).volume(), 40.0 * 30.0 * 2.0);
}

#[test]
fn sizes_and_places() {
    convex(&Part::prism(&[rectangle(1000.0, 800.0)], 0.0, 500.0), 0.05);
    convex(&Part::prism(&[rectangle(1.0, 0.8)], 0.0, 0.5), 50.0);
    let far = polygon(&[(100_000.0, 0.0), (100_020.0, 0.0), (100_020.0, 10.0), (100_000.0, 10.0)]);
    convex(&Part::prism(&[far], 0.0, 15.0), 2.0);
}

#[test]
fn slanted_and_sharp_edges() {
    // The sharp skin would go far beyond the tip of this wedge
    convex(&Part::prism(&[polygon(&[(0.0, 0.0), (60.0, 0.0), (0.0, 3.0)])], 0.0, 20.0), 2.0);
    let corners: Vec<(f64, f64)> =
        (0..7).map(|i| (f64::from(i) * PI / 3.5).sin_cos()).map(|(y, x)| (9.0 * x, 9.0 * y)).collect();
    convex(&Part::prism(&[polygon(&corners)], 0.0, 20.0), 1.5);
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let all = block.edges(|_| true);
    convex(&block.bevel(all, 3.0), 2.0);
}

/// A tip over a regular polygon with the radius 12.
fn tip(sides: usize, high: f64) -> Part {
    let around = |i: usize| (i as f64 * 2.0 * PI / sides as f64).sin_cos();
    let mut corners: Vec<Vec3> = (0..sides).map(|i| v(12.0 * around(i).1, 12.0 * around(i).0, 0.0)).collect();
    corners.push(v(0.0, 0.0, high));
    let mut faces: Vec<Vec<usize>> = vec![(0..sides).rev().collect()];
    faces.extend((0..sides).map(|i| vec![i, (i + 1) % sides, sides]));
    flat(&corners, &faces.iter().map(Vec::as_slice).collect::<Vec<_>>())
}

#[test]
fn tips_with_many_faces() {
    // One piece of a ball at the tip, however many faces meet there
    for sides in [3, 4, 5, 8] {
        let made = convex(&tip(sides, 15.0), 2.0);
        assert_eq!(made.round_faces(), [2 * sides + 2, 2 * sides, sides + 1, 0], "{sides}");
    }
    convex(&pyramid(40.0, 24.0, 15.0), 2.0);
    // Open at the bottom: the walls run on along themselves to its plane, and the slanted cylinders end there in ellipses
    let tent = pyramid(20.0, 20.0, 15.0);
    let made = round(&tent, &[face(&tent, 0.0, 0.0, 0.0)], 0.0, 2.0);
    // The sum with a ball of a pyramid that goes on below, above z = 0: on each side a slab, along each edge a slanted
    // piece of a cylinder, and at the tip one of a ball
    let slope = 325f64.sqrt();
    // At the height s over its side a slab reaches down to the level -s cos of the solid, and is that much wider there
    let side = |s: f64| 20.0 * slope / 2.0 * (1.0 + s * 10.0 / slope / 15.0).powi(2);
    let slabs = 4.0 * crate::parts::sum(0.0, 2.0, side);
    let edge = v(-10.0, -10.0, 15.0);
    let m = v(15.0, 0.0, 10.0).unit().unwrap();
    let n = v(0.0, 15.0, 10.0).unit().unwrap();
    let angle = m.cross(n).length().atan2(m.dot(n));
    let wedges = 4.0 * angle / 2.0 * 4.0 * edge.length();
    // What the tip has: the solid angle of its normals, by its spherical excess, a square with four equal corners
    let corner = {
        let (a, b, c) = (m, n, v(-15.0, 0.0, 10.0).unit().unwrap());
        let (p, q) = (b.cross(a).unit().unwrap(), b.cross(c).unit().unwrap());
        p.cross(q).length().atan2(p.dot(q))
    };
    let ball = (4.0 * corner - 2.0 * PI) * 8.0 / 3.0;
    // Each wedge grows with the height above the plane across the edge
    let foot = {
        let lean = edge.x.hypot(edge.y) / edge.z;
        4.0 * crate::parts::sum(-angle / 2.0, angle / 2.0, f64::cos) * 8.0 / 3.0 * lean
    };
    close(made.volume(), slabs + wedges + ball + foot);
}

#[test]
fn round_faces_with_rims() {
    let rod = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0);
    let t = 2.0;
    let around = |r: f64, h: f64| {
        let (area, bend) = (2.0 * PI * r * (h + r), PI * h + PI * PI * r);
        area * t + bend * t * t + 4.0 / 3.0 * PI * t.powi(3)
    };
    let made = round(&rod, &[], 0.0, t);
    close(made.volume(), around(10.0, 20.0));
    assert_eq!(made.round_faces(), [4, 2, 0, 2]);
    let top = face(&rod, 0.0, 0.0, 20.0);
    let made = round(&rod, &[top], 0.0, t);
    let ring = PI * (100.0 * t + 10.0 * PI * t * t / 2.0 + 2.0 * t.powi(3) / 3.0);
    close(made.volume(), PI * (144.0 - 100.0) * 20.0 + ring);
    // Guldin: the section of a ring grows by a border of 2 mm, and its middle stays where it is
    let ring = Part::prism(&[circle(0.0, 0.0, 20.0), hole(circle(0.0, 0.0, 10.0))], 0.0, 15.0);
    close(round(&ring, &[], 0.0, t).volume(), 2.0 * PI * 15.0 * (2.0 * (10.0 + 15.0) * t + PI * t * t));
}

#[test]
fn a_cone_and_a_quarter_of_a_rod() {
    let mut shapes = body::Shapes::default();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let body = cone(&mut shapes, end(0.0, 12.0), end(20.0, 5.0)).expect("a cone");
    let part = Part::new(shapes, body);
    let slant = 7f64.hypot(20.0);
    let bend = PI * 20.0 + PI * (12.0 * (-7.0 / slant).acos() + 5.0 * (7.0 / slant).acos());
    let area = PI * (144.0 + 25.0 + 17.0 * slant);
    let t = 1.5;
    close(round(&part, &[], 0.0, t).volume(), area * t + bend * t * t + 4.0 / 3.0 * PI * t.powi(3));
    // Rings and cylinders meet in balls
    let (r, h) = (16.0, 20.0);
    let sides = vec![
        line(v(0.0, 0.0, 0.0), v(r, 0.0, 0.0)),
        arc(0.0, 0.0, r, 0.0, PI / 2.0),
        line(v(0.0, r, 0.0), v(0.0, 0.0, 0.0)),
    ];
    let part = Part::prism(&[outline(sides)], 0.0, h);
    // Of a prism: level by level the outline grows, inside of the height by t, and beyond it as a quarter of a circle
    let (area, around) = (PI * r * r / 4.0, 2.0 * r + PI * r / 2.0);
    let sum = (around * t + PI * t * t) * h + 2.0 * (area * t + around * PI * t * t / 4.0 + PI * 2.0 / 3.0 * t.powi(3));
    let made = round(&part, &[], 0.0, t);
    close(made.volume(), sum);
    assert_eq!(made.round_faces()[2], 6);
    // A rounded edge between flat faces goes on smoothly, and its rim with it
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let block = block.round(upright, 5.0);
    let (area, around) = (1200.0 - 25.0 * (4.0 - PI), 100.0 + 10.0 * PI);
    let sum = (around * t + PI * t * t) * h + 2.0 * (area * t + around * PI * t * t / 4.0 + PI * 2.0 / 3.0 * t.powi(3));
    close(round(&block, &[], 0.0, t).volume(), sum);
}

/// An L of 40 x 30 mm, 12 and 15 mm wide, 20 mm high.
fn ell() -> Part {
    let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 12.0), (15.0, 12.0), (15.0, 30.0), (0.0, 30.0)];
    Part::prism(&[polygon(&corners)], 0.0, 20.0)
}

#[test]
fn inward_edges() {
    let (area, around, h, t) = (40.0 * 12.0 + 15.0 * 18.0, 140.0, 20.0, 2.0);
    // Outside: five round corners in each level, and at the inward one two strips cover each other
    let level = |t: f64| area + around * t + (5.0 * PI / 4.0 - 1.0) * t * t;
    let cap = area * t + around * PI * t * t / 4.0 + (5.0 * PI / 4.0 - 1.0) * 2.0 / 3.0 * t.powi(3);
    let part = ell();
    close(round(&part, &[], 0.0, t).volume(), (level(t) - area) * h + 2.0 * cap);
    let top = face(&part, 5.0, 5.0, 20.0);
    close(round(&part, &[top], 0.0, t).volume(), (level(t) - area) * h + cap);
    // Inside: sharp at five corners, round at the inward one
    let room = area - around * t + 5.0 * t * t - PI * t * t / 4.0;
    let made = round(&part, &[top], t, 0.0);
    close(made.volume(), area * h - room * (h - t));
    assert_eq!(made.round_faces(), [15, 1, 0, 0]);
    // A closed room: at its ends the round edge stands on the floor and under the lid
    close(round(&part, &[], t, 0.0).volume(), area * h - room * (h - 2.0 * t));
}

#[test]
fn a_boss_on_a_plate() {
    // Inward around its foot, which stays sharp outside; its rim and the plate are round
    let mut plate = Part::prism(&[rectangle(60.0, 40.0)], 0.0, 10.0);
    let boss = crate::parts::prism(&mut plate.shapes, &[circle(0.0, 0.0, 8.0)], 5.0, 20.0);
    let body = join(&plate.shapes, &[&plate.body, &boss]).unwrap();
    let part = Part::new(plate.shapes, body);
    let bottom = face(&part, 25.0, 0.0, 0.0);
    let t = 2.0;
    let plate = (60.0 * 40.0 + 200.0 * t + PI * t * t) * 10.0
        + 60.0 * 40.0 * t
        + 200.0 * PI * t * t / 4.0
        + PI * 2.0 / 3.0 * t.powi(3);
    let boss = PI * 100.0 * (10.0 - t) + PI * (64.0 * t + 8.0 * PI * t * t / 2.0 + 2.0 / 3.0 * t.powi(3));
    close(round(&part, &[bottom], 0.0, t).volume(), plate + boss - part.volume());
}

#[test]
fn what_is_refused() {
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let side = face(&block, 20.0, 0.0, 10.0);
    let others = [OwnWall { face: side, inside: 0.0, outside: 3.0 }];
    let step = Shell { outside: 1.0, others: &others, corners: Corners::Round, ..Shell::default() };
    let error = try_shell(&block, &step).err().expect("two radii at one edge");
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("different thickness") && error.text.contains("(20, 0, 10)"), "{error}");
    // Inside all edges of a block stay sharp, so there it does not matter
    let others = [OwnWall { face: side, inside: 3.0, outside: 0.0 }];
    let step = Shell { inside: 1.0, others: &others, corners: Corners::Round, ..Shell::default() };
    close(try_shell(&block, &step).expect("a room").volume(), 24000.0 - 36.0 * 28.0 * 18.0);
    // A slot that the walls close
    let slot =
        [(0.0, 0.0), (23.0, 0.0), (23.0, 20.0), (13.0, 20.0), (13.0, 5.0), (10.0, 5.0), (10.0, 20.0), (0.0, 20.0)];
    let part = Part::prism(&[polygon(&slot)], 0.0, 30.0);
    close(round(&part, &[face(&part, 5.0, 10.0, 30.0)], 1.0, 0.0).volume(), {
        let area = 23.0 * 20.0 - 45.0;
        // Two inward corners inside
        let around = 2.0 * (23.0 + 20.0) + 30.0;
        area * 30.0 - (area - around + 6.0 - 2.0 * PI / 4.0) * 29.0
    });
    let error = try_round(&part, &[], 0.0, 1.6).err().expect("no room in the slot");
    assert!(error.text.contains("face ") && error.text.contains("run into each other"), "{error}");
}
