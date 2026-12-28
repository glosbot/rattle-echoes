// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that are divided, and faces that two bodies share.

use crate::*;
use body::partition::with_common_faces;
use feature::{End, FaceKnife, cone, split_face};

fn areas(shapes: &Shapes, body: &Body) -> Vec<f64> {
    let parts = topology(shapes, body).expect("faces and edges");
    let mut areas: Vec<f64> = parts.faces.iter().map(|face| face.area).collect();
    areas.sort_by(f64::total_cmp);
    areas
}

/// The number of the face whose middle is nearest to a point.
fn face(shapes: &Shapes, body: &Body, near: Vec3) -> u32 {
    let parts = topology(shapes, body).unwrap();
    let far = |i: &usize| (parts.faces[*i].centre - near).length();
    (0..parts.faces.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap() as u32
}

fn divided(shapes: &mut Shapes, body: &Body, near: Option<Vec3>, knife: FaceKnife) -> num::Result<Body> {
    let parts = topology(shapes, body).unwrap();
    let faces: Vec<u32> = near.map(|near| face(shapes, body, near)).into_iter().collect();
    split_face(shapes, body, &parts, &faces, knife)
}

#[test]
fn a_block_by_planes() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0, 6.0, 4.0]);
    let place = Frame { origin: Vec3::new(3.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let top = divided(&mut shapes, &a, Some(Vec3::new(5.0, 3.0, 4.0)), FaceKnife::Plane(&place)).unwrap();
    same(&areas(&shapes, &top), &[18.0, 24.0, 24.0, 40.0, 40.0, 42.0, 60.0]);
    same(&[volume(&shapes, &top)], &[240.0]);
    let all = divided(&mut shapes, &a, None, FaceKnife::Plane(&place)).unwrap();
    same(&areas(&shapes, &all), &[12.0, 12.0, 18.0, 18.0, 24.0, 24.0, 28.0, 28.0, 42.0, 42.0]);
    let parts = topology(&shapes, &all).unwrap();
    same(&[parts.edges.iter().map(|e| e.length).sum()], &[4.0 * 20.0 + 20.0]);
    let beside = Frame { origin: Vec3::new(30.0, 0.0, 0.0), ..place };
    assert!(divided(&mut shapes, &a, None, FaceKnife::Plane(&beside)).is_err());
}

#[test]
fn a_pin_by_a_plane_aslant() {
    let mut shapes = Shapes::default();
    let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
    let pin = cone(&mut shapes, end(0.0), end(20.0)).unwrap();
    let s = 0.5f64.sqrt();
    let place =
        Frame { origin: Vec3::new(0.0, 0.0, 8.0), x: Vec3::Y, y: Vec3::new(-s, 0.0, s), z: Vec3::new(s, 0.0, s) };
    let made = divided(&mut shapes, &pin, None, FaceKnife::Plane(&place)).unwrap();
    same(&areas(&shapes, &made), &[25.0 * PI, 25.0 * PI, 80.0 * PI, 120.0 * PI]);
}

#[test]
fn a_block_by_a_sketch_and_by_curves() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 5.0]);
    let ring = [vec![(0, arc(0.0, 0.0, 4.0, 0.0, TAU))]];
    let top = Some(Vec3::new(0.0, 0.0, 5.0));
    let disc = 16.0 * PI;
    let made = divided(&mut shapes, &a, top, FaceKnife::Sketch(&Frame::WORLD, &ring)).unwrap();
    same(&areas(&shapes, &made), &[disc, 100.0, 100.0, 100.0, 100.0, 400.0 - disc, 400.0]);
    let both = divided(&mut shapes, &a, None, FaceKnife::Sketch(&Frame::WORLD, &ring)).unwrap();
    same(&areas(&shapes, &both), &[disc, disc, 100.0, 100.0, 100.0, 100.0, 400.0 - disc, 400.0 - disc]);
    // The same circle as a curve on the top
    let circle = Segment { curve: Curve::Circle { frame: at(0.0, 0.0, 5.0), radius: 4.0 }, start: 0.0, end: TAU };
    let made = divided(&mut shapes, &a, top, FaceKnife::Curves(&[circle.clone()])).unwrap();
    same(&areas(&shapes, &made), &[disc, 100.0, 100.0, 100.0, 100.0, 400.0 - disc, 400.0]);
    // From edge to edge, with a corner
    let up = |x: f64, y: f64| Vec3::new(x, y, 5.0);
    let lines = [line(up(-10.0, 0.0), up(0.0, 0.0)), line(up(0.0, 0.0), up(0.0, 10.0))];
    let made = divided(&mut shapes, &a, top, FaceKnife::Curves(&lines)).unwrap();
    same(&areas(&shapes, &made), &[100.0, 100.0, 100.0, 100.0, 100.0, 300.0, 400.0]);
    // Ends inside; lies beside
    assert!(divided(&mut shapes, &a, top, FaceKnife::Curves(&lines[..1])).is_err());
    let beside = Segment { curve: Curve::Circle { frame: at(0.0, 0.0, 5.1), radius: 4.0 }, start: 0.0, end: TAU };
    assert!(divided(&mut shapes, &a, top, FaceKnife::Curves(&[beside])).is_err());
}

#[test]
fn a_round_face_by_a_line_and_a_circle_on_it() {
    let mut shapes = Shapes::default();
    let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
    let pin = cone(&mut shapes, end(0.0), end(20.0)).unwrap();
    let side = Some(Vec3::new(0.0, 0.0, 10.0));
    let ring = Segment { curve: Curve::Circle { frame: at(0.0, 0.0, 6.0), radius: 5.0 }, start: 0.0, end: TAU };
    let made = divided(&mut shapes, &pin, side, FaceKnife::Curves(&[ring])).unwrap();
    same(&areas(&shapes, &made), &[25.0 * PI, 25.0 * PI, 60.0 * PI, 140.0 * PI]);
    let up = |x: f64, y: f64| line(Vec3::new(x, y, 0.0), Vec3::new(x, y, 20.0));
    let made = divided(&mut shapes, &pin, side, FaceKnife::Curves(&[up(5.0, 0.0), up(0.0, 5.0)])).unwrap();
    same(&areas(&shapes, &made), &[25.0 * PI, 25.0 * PI, 50.0 * PI, 150.0 * PI]);
}

#[test]
fn bodies_that_touch_share_a_face() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0; 3]);
    let b = block(&mut shapes, [10.0, 2.0, 3.0], [5.0; 3]);
    let (made, shared) = with_common_faces(&mut shapes, &[&a, &b]).unwrap();
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].bodies, [0, 1]);
    same(&areas(&shapes, &made[0]), &[25.0, 75.0, 100.0, 100.0, 100.0, 100.0, 100.0]);
    same(&areas(&shapes, &made[1]), &[25.0; 6]);
    let face = body::partition::common_face(&mut shapes, &made[0], &shared[0]).unwrap();
    same(&[area(&shapes, &face)], &[25.0]);
    let c = block(&mut shapes, [9.0, 2.0, 3.0], [5.0; 3]);
    assert!(with_common_faces(&mut shapes, &[&a, &c]).is_err());
}

#[test]
fn a_face_is_divided_twice() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 5.0]);
    let ring = [vec![(0, arc(0.0, 0.0, 4.0, 0.0, TAU))]];
    let one = divided(&mut shapes, &a, None, FaceKnife::Sketch(&Frame::WORLD, &ring)).unwrap();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let two = divided(&mut shapes, &one, None, FaceKnife::Plane(&place)).unwrap();
    let (half, rest) = (8.0 * PI, 200.0 - 8.0 * PI);
    let sides = [50.0, 50.0, 50.0, 50.0, 100.0, 100.0];
    same(&areas(&shapes, &two), &[&[half; 4][..], &sides[..], &[rest; 4][..]].concat());
}

/// Lines that pass smoothly into arcs, as the edge between two faces and as a free border.
#[test]
fn a_slot_on_a_face_and_through_a_sheet() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-20.0, -20.0, 0.0], [40.0, 40.0, 5.0]);
    let up = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let slot = || {
        vec![
            (0, line(up(-8.0, -5.0), up(8.0, -5.0))),
            (1, arc(8.0, 0.0, 5.0, -TAU / 4.0, TAU / 4.0)),
            (2, line(up(8.0, 5.0), up(-8.0, 5.0))),
            (3, arc(-8.0, 0.0, 5.0, TAU / 4.0, 0.75 * TAU)),
        ]
    };
    let size = 160.0 + 25.0 * PI;
    let made = divided(&mut shapes, &a, None, FaceKnife::Sketch(&Frame::WORLD, &[slot()])).unwrap();
    same(&areas(&shapes, &made), &[200.0, 200.0, 200.0, 200.0, size, size, 1600.0 - size, 1600.0 - size]);
    let sheet = plate(&mut shapes, at(0.0, 0.0, 2.0), 20.0);
    let borders = [slot()];
    let step = Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 5.0, taper: [0.0; 2], solid: true };
    let pin = extrude(&mut shapes, &step).unwrap();
    let left = body::partition::cut_sheet(&mut shapes, &sheet, &[&pin]).unwrap();
    same(&[area(&shapes, &left[0])], &[1600.0 - size]);
    let inside = body::partition::common_sheet(&mut shapes, &sheet, &pin).unwrap();
    same(&[area(&shapes, &inside[0])], &[size]);
    assert_eq!(topology(&shapes, &inside[0]).unwrap().edges.len(), 4);
}

#[test]
fn a_divided_face_stays_divided_when_it_moves() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 5.0]);
    let ring = [vec![(0, arc(0.0, 0.0, 4.0, 0.0, TAU))]];
    let one = divided(&mut shapes, &a, None, FaceKnife::Sketch(&Frame::WORLD, &ring)).unwrap();
    let by = num::Matrix { origin: Vec3::new(3.0, 50.0, -7.0), ..num::Matrix::IDENTITY };
    let there = feature::moved(&mut shapes, &one, &by).unwrap();
    same(&areas(&shapes, &there), &areas(&shapes, &one));
}
