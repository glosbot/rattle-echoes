// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that vanish behind a wall although they are no rounding, and corners that fall apart.

use crate::parts::{Part, circle, close, polygon, rectangle, v};
use crate::{area, common, face, hollow, slabs, try_offset, try_shell};
use body::{Body, Shapes, join};
use feature::{End, OwnWall, Shell, cone, sew};
use num::Vec3;
use std::f64::consts::PI;

/// The solid with a wall `inside` around a closed cavity: that is what is left of its slabs.
#[track_caller]
fn slab_wall(part: &Part, inside: f64) -> Part {
    let made = hollow(part, &[], inside, 0.0);
    close(made.volume(), part.volume() - common(&slabs(part, |_| -inside)));
    made
}

/// From which wall on a bevel of `a` at a square edge is gone inside.
fn limit(a: f64) -> f64 {
    a / (2.0 - 2f64.sqrt())
}

#[test]
fn bevels_at_upright_edges() {
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let block = block.bevel(upright, 3.0);
    let top = face(&block, 0.0, 0.0, 20.0);
    let solid = (40.0 * 30.0 - 18.0) * 20.0;
    for (wall, faces) in
        [(5.0, 19), (limit(3.0) - 1e-3, 19), (limit(3.0), 15), (limit(3.0) + 1e-3, 15), (6.0, 15), (9.0, 15)]
    {
        let made = hollow(&block, &[top], wall, 0.0);
        let left = (3.0 - wall * (2.0 - 2f64.sqrt())).max(0.0);
        let room = (40.0 - 2.0 * wall) * (30.0 - 2.0 * wall) - 2.0 * left * left;
        close(made.volume(), solid - room * (20.0 - wall));
        assert_eq!(made.topology.faces.len(), faces, "{wall}");
    }
}

#[test]
fn bevels_all_around() {
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let all = block.edges(|_| true);
    let block = block.bevel(all, 2.0);
    for wall in [1.0, limit(2.0) - 1e-3, limit(2.0) + 1e-3, 4.0, 8.0] {
        slab_wall(&block, wall);
    }
    // Six sides, twelve bevels and eight small triangles between them; inside only the sides
    assert_eq!(slab_wall(&block, 4.0).topology.faces.len(), 26 + 6);
}

#[test]
fn bevels_of_different_size() {
    // The small ones vanish first, and then the larger ones
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 25.0);
    let one = block.edges(|p| p.x == 20.0 && p.y.abs() == 15.0);
    let mut block = block.bevel(one, 5.0);
    let two = block.edges(|p| p.x == -20.0 && p.z == 25.0);
    let block = block.bevel(two, 2.0);
    for wall in [2.0, 4.0, 7.0, 9.0, 12.0] {
        slab_wall(&block, wall);
    }
}

/// A solid with flat faces over these corners.
pub fn flat(corners: &[Vec3], faces: &[&[usize]]) -> Part {
    let mut shapes = Shapes::default();
    let faces: Vec<Vec<Vec<Vec3>>> =
        faces.iter().map(|face| vec![face.iter().map(|i| corners[*i]).collect()]).collect();
    let body: Body = sew(&mut shapes, &faces).expect("a solid");
    Part::new(shapes, body)
}

/// A surface body of flat faces.
pub fn flat_sheet(corners: &[Vec3], faces: &[&[usize]]) -> Part {
    let mut shapes = Shapes::default();
    let faces: Vec<Vec<Vec<Vec3>>> =
        faces.iter().map(|face| vec![face.iter().map(|i| corners[*i]).collect()]).collect();
    let body = sew(&mut shapes, &faces).expect("a sheet");
    assert!(!body.solid);
    Part::new(shapes, body)
}

/// A pyramid over a rectangle.
pub fn pyramid(x: f64, y: f64, high: f64) -> Part {
    let (x, y) = (x / 2.0, y / 2.0);
    let corners = [v(-x, -y, 0.0), v(x, -y, 0.0), v(x, y, 0.0), v(-x, y, 0.0), v(0.0, 0.0, high)];
    flat(&corners, &[&[3, 2, 1, 0], &[0, 1, 4], &[1, 2, 4], &[2, 3, 4], &[3, 0, 4]])
}

/// The lower part of such a pyramid; its top is `share` as large as its base.
fn frustum(x: f64, y: f64, high: f64, share: [f64; 2]) -> Part {
    let (x, y) = (x / 2.0, y / 2.0);
    let (a, b) = (x * share[0], y * share[1]);
    let low = [v(-x, -y, 0.0), v(x, -y, 0.0), v(x, y, 0.0), v(-x, y, 0.0)];
    let top = [v(-a, -b, high), v(a, -b, high), v(a, b, high), v(-a, b, high)];
    let corners = [low, top].concat();
    flat(&corners, &[&[3, 2, 1, 0], &[4, 5, 6, 7], &[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 3, 7, 6], &[3, 0, 4, 7]])
}

#[test]
fn a_tip_over_a_rectangle_becomes_a_ridge() {
    // The tip falls apart at once: one more edge inside, nine instead of eight, and one more corner
    let tent = pyramid(40.0, 24.0, 15.0);
    let made = slab_wall(&tent, 2.0);
    assert_eq!((made.topology.faces.len(), made.topology.edges.len(), made.topology.corners.len()), (10, 17, 11));
    // By hand, over the height: half as wide as 20 - 4/3 z - 10/3, half as deep as 12 - 0.8 z - 2 √(1 + 0.64)
    let (a, b) = (20.0 - 10.0 / 3.0, 12.0 - 2.0 * 1.64f64.sqrt());
    let room = |z: f64| 4.0 * (a * b * z - (a * 0.8 + b * 4.0 / 3.0) * z * z / 2.0 + 0.8 * 4.0 / 3.0 * z.powi(3) / 3.0);
    let top = (a * 0.75).min(b / 0.8);
    close(made.volume(), 40.0 * 24.0 * 15.0 / 3.0 - (room(top) - room(2.0)));
    slab_wall(&pyramid(24.0, 40.0, 15.0), 1.0);
    slab_wall(&pyramid(24.0, 23.0, 40.0), 0.1);
    let bottom = face(&tent, 0.0, 0.0, 0.0);
    // Outwards, too
    let made = hollow(&tent, &[bottom], 0.0, 2.0);
    close(made.volume(), common(&slabs(&tent, |face| if face as u32 == bottom { 0.0 } else { 2.0 })) - tent.volume());
}

#[test]
fn one_side_of_a_tip_with_its_own_wall() {
    let tent = pyramid(20.0, 20.0, 15.0);
    let side = face(&tent, 0.0, -5.0, 7.5);
    for own in [0.5, 1.0 + 1e-3, 1.5, 3.0] {
        let others = [OwnWall { face: side, inside: own, outside: 0.0 }];
        let step = Shell { inside: 1.0, others: &others, ..Shell::default() };
        let made = try_shell(&tent, &step).unwrap_or_else(|error| panic!("{own}: {error}"));
        let room = common(&slabs(&tent, |face| if face as u32 == side { -own } else { -1.0 }));
        close(made.volume(), tent.volume() - room);
    }
}

#[test]
fn a_top_that_becomes_a_ridge_or_a_tip() {
    // The top is 10 x 6 mm, and shrinks to a ridge behind some wall; one that is as large in both ways to a tip
    for (part, walls) in [
        (frustum(40.0, 24.0, 15.0, [0.25, 0.25]), [1.0, 3.0, 5.0]),
        (frustum(30.0, 30.0, 20.0, [0.2, 0.2]), [2.0, 5.0, 7.0]),
        (frustum(40.0, 24.0, 15.0, [0.5, 0.05]), [0.5, 1.5, 4.0]),
    ] {
        for wall in walls {
            slab_wall(&part, wall);
        }
    }
}

#[test]
fn small_flats_at_a_corner() {
    // A corner is cut off by a plane, 3 mm on one edge, 4 and 5 mm on the others
    let corners = [
        v(0.0, 0.0, 0.0),
        v(30.0, 0.0, 0.0),
        v(30.0, 24.0, 0.0),
        v(0.0, 24.0, 0.0),
        v(0.0, 0.0, 20.0),
        v(30.0, 0.0, 20.0),
        v(0.0, 24.0, 20.0),
        v(27.0, 24.0, 20.0),
        v(30.0, 20.0, 20.0),
        v(30.0, 24.0, 15.0),
    ];
    let part = flat(
        &corners,
        &[
            &[3, 2, 1, 0],
            &[4, 5, 8, 7, 6],
            &[0, 1, 5, 4],
            &[1, 2, 9, 8, 5],
            &[2, 3, 6, 7, 9],
            &[3, 0, 4, 6],
            &[7, 8, 9],
        ],
    );
    for wall in [1.0, 2.0, 2.5, 3.0, 4.0, 6.0, 9.0] {
        slab_wall(&part, wall);
    }
}

#[test]
fn a_hip_roof_with_sides_of_different_slope() {
    // A house with the ridge from (-6, 0) to (9, 0) at the height 22
    let corners = [
        v(-20.0, -12.0, 0.0),
        v(20.0, -12.0, 0.0),
        v(20.0, 12.0, 0.0),
        v(-20.0, 12.0, 0.0),
        v(-20.0, -12.0, 10.0),
        v(20.0, -12.0, 10.0),
        v(20.0, 12.0, 10.0),
        v(-20.0, 12.0, 10.0),
        v(-6.0, 0.0, 22.0),
        v(9.0, 0.0, 22.0),
    ];
    let house = flat(
        &corners,
        &[
            &[3, 2, 1, 0],
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[2, 3, 7, 6],
            &[3, 0, 4, 7],
            &[4, 5, 9, 8],
            &[5, 6, 9],
            &[6, 7, 8, 9],
            &[7, 4, 8],
        ],
    );
    for wall in [1.0, 3.0, 5.0, 7.0] {
        slab_wall(&house, wall);
    }
}

#[test]
fn a_cone_whose_top_vanishes() {
    // From the radius 12 to 1 over 22 mm: half a millimetre in for each millimetre up
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let body = cone(&mut shapes, end(0.0, 12.0), end(22.0, 1.0)).unwrap();
    let part = Part::new(shapes, body);
    let solid = PI / 3.0 * 22.0 * (144.0 + 12.0 + 1.0);
    let side = 1.25f64.sqrt();
    for wall in [1.0, 2.0, 4.0] {
        let radius = |z: f64| (12.0 - z / 2.0 - wall * side).max(0.0);
        let room = |low: f64, high: f64| PI * 2.0 / 3.0 * (radius(low).powi(3) - radius(high).powi(3));
        let made = hollow(&part, &[], wall, 0.0);
        close(made.volume(), solid - room(wall, 22.0 - wall));
        assert_eq!(made.topology.faces.len(), if radius(22.0 - wall) > 0.0 { 6 } else { 5 }, "{wall}");
    }
}

#[test]
fn a_rod_with_bevelled_rims() {
    let mut rod = Part::prism(&[circle(0.0, 0.0, 15.0)], 0.0, 30.0);
    let rims = rod.edges(|_| true);
    let rod = rod.bevel(rims, 2.0);
    for wall in [2.0, limit(2.0) - 1e-3, limit(2.0) + 1e-3, 5.0] {
        let made = hollow(&rod, &[], wall, 0.0);
        let (r, h, a) = (15.0 - wall, 30.0 - 2.0 * wall, (2.0 - wall * (2.0 - 2f64.sqrt())).max(0.0));
        // What a bevel takes away: a ring with a triangle as its section
        let cut = |r: f64, a: f64| 2.0 * PI * (r - a / 3.0) * a * a / 2.0;
        close(made.volume(), rod.volume() - (PI * r * r * h - 2.0 * cut(r, a)));
        assert_eq!(made.topology.faces.len(), if a > 0.0 { 10 } else { 8 }, "{wall}");
    }
}

/// A plate of 60 x 40 x 10 with a rib of the width `wide` on it, 6 mm high and `long` mm long.
fn ribbed(wide: f64, long: f64) -> Part {
    let mut plate = Part::prism(&[rectangle(60.0, 40.0)], 0.0, 10.0);
    let rib = crate::parts::prism(&mut plate.shapes, &[rectangle(wide, long)], 5.0, 16.0);
    let body = join(&plate.shapes, &[&plate.body, &rib]).unwrap();
    Part::new(plate.shapes, body)
}

#[test]
fn a_rib_thinner_than_two_walls() {
    for long in [40.0, 20.0] {
        for wide in [6.0, 3.0] {
            let part = ribbed(wide, long);
            let bottom = face(&part, 20.0, 0.0, 0.0);
            let made = hollow(&part, &[bottom], 2.0, 0.0);
            let rib = f64::max(wide - 4.0, 0.0) * (long - 4.0) * 6.0;
            close(made.volume(), 60.0 * 40.0 * 10.0 + wide * long * 6.0 - 56.0 * 36.0 * 8.0 - rib);
        }
    }
}

#[test]
fn a_round_pin_thinner_than_two_walls() {
    let mut plate = Part::prism(&[rectangle(60.0, 40.0)], 0.0, 10.0);
    let pin = crate::parts::prism(&mut plate.shapes, &[circle(5.0, 3.0, 1.5)], 5.0, 16.0);
    let body = join(&plate.shapes, &[&plate.body, &pin]).unwrap();
    let part = Part::new(plate.shapes, body);
    let bottom = face(&part, 20.0, 0.0, 0.0);
    let made = hollow(&part, &[bottom], 2.0, 0.0);
    close(made.volume(), 60.0 * 40.0 * 10.0 + PI * 2.25 * 6.0 - 56.0 * 36.0 * 8.0);
}

#[test]
fn a_step_lower_than_the_wall() {
    // Both levels go down together, and the step stays
    let step = [(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (20.0, 10.0), (20.0, 11.0), (0.0, 11.0)];
    let part = Part::prism(&[polygon(&step)], 0.0, 30.0);
    let made = hollow(&part, &[], 2.0, 0.0);
    close(made.volume(), (400.0 + 20.0) * 30.0 - (36.0 * 6.0 + 16.0) * 26.0);
    // One level stays where it is: the other one passes it
    let lower = face(&part, 30.0, 10.0, 15.0);
    let text = crate::try_shell(&part, &Shell { open: &[lower], inside: 2.0, ..Shell::default() }).err().unwrap().text;
    assert!(text.contains("a step that is lower than the wall") && text.contains("face "), "{text}");
}

#[test]
fn faces_of_a_sheet_vanish_as_well() {
    // Upright bevels: they end at the free borders. A closed sheet with a tip over a rectangle: a ridge comes into being
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let block = block.bevel(upright, 3.0);
    let level = |z: f64| face(&block, 0.0, 0.0, z);
    let sides: Vec<u32> =
        (0..block.topology.faces.len() as u32).filter(|f| *f != level(0.0) && *f != level(20.0)).collect();
    let made = try_offset(&block, &sides, -6.0).expect("four sides");
    close(area(&made), 2.0 * (28.0 + 18.0) * 20.0);
    assert_eq!(made.topology.faces.len(), 4);
    let roof = pyramid(40.0, 24.0, 15.0);
    let all: Vec<u32> = (0..roof.topology.faces.len() as u32).collect();
    let made = try_offset(&roof, &all, -2.0).expect("a smaller roof");
    let inside = hollow(&roof, &[], 2.0, 0.0);
    close(area(&made), area(&inside) - area(&roof));
}
