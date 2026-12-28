// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sewing faces and sheets together, and taking bodies apart.

use super::help::*;
use body::faces::Piece;
use body::{Shapes, topology};
use feature::surface::{delete_faces, reverse, stitch, stitch_pieces, unstitch};
use feature::{cuboid, sphere};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// The two half walls of a tube with r = 5 and h = 8 and its two lids, whose circles are whole.
fn can() -> Vec<Piece> {
    let ring =
        |z: f64, start: f64, end: f64| Segment { curve: Curve::Circle { frame: level(z), radius: 5.0 }, start, end };
    let half = |from: f64| {
        let p = |t: f64, z: f64| at(5.0 * t.cos(), 5.0 * t.sin(), z);
        let to = from + PI;
        let borders = vec![vec![
            ring(0.0, from, to),
            line(p(to, 0.0), p(to, 8.0)),
            ring(8.0, to, from),
            line(p(from, 8.0), p(from, 0.0)),
        ]];
        Piece { surface: Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 }, borders }
    };
    let lid = |z: f64| Piece { surface: Surface::Plane { frame: level(z) }, borders: vec![vec![ring(z, 0.0, TAU)]] };
    vec![half(0.3), half(0.3 + PI), lid(0.0), lid(8.0)]
}

#[test]
fn a_circle_beside_two_halves_of_one() {
    let mut shapes = Shapes::default();
    let made = stitch_pieces(&mut shapes, &can(), 1e-6, true).expect("a can");
    assert_eq!((made.bodies.len(), made.free.len()), (1, 0));
    assert!(made.bodies[0].solid);
    let (size, faces, edges) = size(&shapes, &made.bodies[0]);
    // The halves lie on one cylinder and become one face
    assert_eq!((faces, edges), (3, 2));
    near(size.volume, 200.0 * PI, 1e-6);
    near(size.area, 130.0 * PI, 1e-6);
}

#[test]
fn closed_but_left_a_surface_body() {
    let mut shapes = Shapes::default();
    let made = stitch_pieces(&mut shapes, &can(), 1e-6, false).expect("a can");
    assert!(!made.bodies[0].solid && made.free.is_empty());
    area(&shapes, &made.bodies[0], 130.0 * PI);
}

#[test]
fn a_can_without_its_lid_is_open() {
    let mut shapes = Shapes::default();
    let made = stitch_pieces(&mut shapes, &can()[..3], 1e-6, true).expect("a cup");
    assert_eq!((made.bodies.len(), made.bodies[0].solid), (1, false));
    let open: f64 = made.free.iter().map(|side| (side.end - side.start).abs() * 5.0).sum();
    near(open, 10.0 * PI, 1e-9);
    area(&shapes, &made.bodies[0], 105.0 * PI);
}

#[test]
fn a_gap_is_measured_and_a_wider_one_stays_open() {
    let mut shapes = Shapes::default();
    let one = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [10.0, 6.0]), &[]);
    let two = flat(&mut shapes, Frame::WORLD, &rectangle([10.02, 0.0], [15.0, 6.0]), &[]);
    let shut = stitch(&mut shapes, &[&one, &two], 0.05, false).expect("sewn");
    assert_eq!(shut.bodies.len(), 1);
    near(shut.gap, 0.02, 1e-9);
    let open = stitch(&mut shapes, &[&one, &two], 0.01, false).expect("two sheets");
    assert_eq!((open.bodies.len(), open.free.len()), (2, 8));
}

#[test]
fn a_long_side_beside_three_short_ones() {
    let mut shapes = Shapes::default();
    let floor = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [12.0, 5.0]), &[]);
    let upright = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).expect("a frame");
    let mut sheets = vec![floor];
    for (from, to, high) in [(0.0, 3.0, 2.0), (3.0, 7.0, 4.0), (7.0, 12.0, 1.0)] {
        sheets.push(flat(&mut shapes, upright, &rectangle([from, 0.0], [to, high]), &[]));
    }
    let made = stitch(&mut shapes, &sheets.iter().collect::<Vec<_>>(), 1e-6, true).expect("an L");
    assert_eq!(made.bodies.len(), 1);
    let (size, faces, _) = size(&shapes, &made.bodies[0]);
    assert_eq!(faces, 2);
    near(size.area, 60.0 + 6.0 + 16.0 + 5.0, 1e-9);
}

#[test]
fn what_cannot_be_sewn() {
    let mut shapes = Shapes::default();
    let cube = cuboid(&mut shapes, &Frame::WORLD, at(4.0, 4.0, 4.0)).expect("a cube");
    refused(stitch(&mut shapes, &[&cube], 1e-3, true), "solid");
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [4.0, 4.0]), &[]);
    refused(stitch(&mut shapes, &[&sheet], 0.0, true), "limit");
    // Three sheets at one edge, like the pages of a book
    let page = |shapes: &mut Shapes, angle: f64| {
        let x = at(angle.cos(), 0.0, angle.sin());
        let place = Frame::new(Vec3::ZERO, x.cross(Vec3::Y), x).expect("a frame");
        flat(shapes, place, &rectangle([0.0, 0.0], [4.0, 4.0]), &[])
    };
    let pages = [page(&mut shapes, 0.0), page(&mut shapes, 2.0), page(&mut shapes, 4.0)];
    refused(stitch(&mut shapes, &pages.iter().collect::<Vec<_>>(), 1e-6, false), "more than two");
}

#[test]
fn a_cube_taken_apart_and_put_together() {
    let mut shapes = Shapes::default();
    let cube = cuboid(&mut shapes, &Frame::WORLD, at(3.0, 4.0, 5.0)).expect("a cube");
    let parts = topology(&shapes, &cube).expect("faces");
    let faces = unstitch(&mut shapes, &cube, &parts, &[]).expect("six sheets");
    assert_eq!(faces.len(), 6);
    let sum: f64 = faces.iter().map(|face| size(&shapes, face).0.area).sum();
    near(sum, 94.0, 1e-9);
    let made = stitch(&mut shapes, &faces.iter().collect::<Vec<_>>(), 1e-6, true).expect("the cube again");
    assert!(made.bodies[0].solid);
    near(size(&shapes, &made.bodies[0]).0.volume, 60.0, 1e-9);
    // Two faces that lie opposite, and the ring between them
    let two = unstitch(&mut shapes, &cube, &parts, &[0, 1]).expect("two and the rest");
    let rest: f64 = two[2..].iter().map(|body| size(&shapes, body).0.area).sum();
    near(rest, 94.0 - parts.faces[0].area - parts.faces[1].area, 1e-9);
    refused(unstitch(&mut shapes, &cube, &parts, &[6]), "no face 6");
    refused(unstitch(&mut shapes, &cube, &parts, &[2, 2]), "twice");
}

#[test]
fn faces_deleted_without_closing() {
    let mut shapes = Shapes::default();
    let half = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, true);
    let parts = topology(&shapes, &half).expect("faces");
    let lid = parts.faces.iter().position(|face| face.centre.z > 7.9).expect("a lid") as u32;
    let cup = delete_faces(&mut shapes, &half, &parts, &[lid]).expect("a cup");
    assert!(!cup.solid);
    area(&shapes, &cup, 105.0 * PI);
    let all: Vec<u32> = (0..3).collect();
    assert!(delete_faces(&mut shapes, &half, &parts, &all).expect("nothing").mesh.triangles.is_empty());
}

#[test]
fn a_ball_without_borders() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, at(1.0, 2.0, 3.0), 4.0).expect("a ball");
    let parts = topology(&shapes, &ball).expect("a face");
    let skin = unstitch(&mut shapes, &ball, &parts, &[]).expect("its skin");
    let made = stitch(&mut shapes, &[&skin[0]], 1e-6, true).expect("a ball again");
    assert!(made.bodies[0].solid);
    near(size(&shapes, &made.bodies[0]).0.volume, 256.0 / 3.0 * PI, 1e-4);
}

#[test]
fn the_front_turned_round() {
    let mut shapes = Shapes::default();
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [4.0, 3.0]), &[circle([2.0, 1.5], 1.0)]);
    let back = reverse(&sheet).expect("the other side");
    area(&shapes, &back, 12.0 - PI);
    let looks = |body| topology(&shapes, body).expect("a face").faces[0].reversed;
    assert_eq!((looks(&sheet), looks(&back)), (false, true));
    assert_eq!(reverse(&back).expect("the first side").mesh.triangles, sheet.mesh.triangles);
    let cube = cuboid(&mut shapes, &Frame::WORLD, at(1.0, 1.0, 1.0)).expect("a cube");
    refused(reverse(&cube), "solid");
}
