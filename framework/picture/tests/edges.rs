// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lines where faces meet.

mod common;

use body::{Body, Shapes};
use common::{PLAIN, dot, from_the_front, item, look};
use geom::Frame;
use num::Vec3;
use picture::{Lens, Picture, Scene, Style, draw};

fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    let [low, high] = [low, high].map(|[x, y, z]| Vec3::new(x, y, z));
    feature::cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low).unwrap()
}

/// White bodies from the front, 10 dots for a millimetre.
fn pictured(shapes: &Shapes, bodies: &[&Body], edges: bool) -> Picture {
    let items = bodies.iter().map(|body| item(body, 0)).collect();
    let scene = Scene { shapes, looks: vec![look("#ffffff")], items };
    let camera = from_the_front(Lens::Flat { height: 10.0 });
    draw(&scene, &camera, 100, 100, &Style { edges, ..PLAIN }).unwrap()
}

/// The front of a box: 60 dots wide and high, with a line of 1.4 dots along each side. In the middle there is none.
#[test]
fn a_box_has_lines_along_its_sides() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [-3.0, 0.0, -3.0], [3.0, 5.0, 3.0]);
    let picture = pictured(&shapes, &[&body], true);
    // It covers two thirds of the dots on both sides of the border
    for border in [20, 80] {
        for beside in [border - 1, border] {
            let seen = [dot(&picture, beside, 50), dot(&picture, 50, beside)];
            assert!(seen.iter().all(|colour| colour[0] < 150), "{beside}: {seen:?}");
        }
    }
    assert_eq!(dot(&picture, 50, 50), dot(&picture, 40, 45));
    assert_eq!(dot(&picture, 10, 50), [255; 3]);
}

/// A bar before a wall: the line of the wall's upper side ends where the bar begins, and goes on behind it.
#[test]
fn a_nearer_body_hides_lines() {
    let mut shapes = Shapes::default();
    let wall = block(&mut shapes, [-4.0, 10.0, -4.0], [4.0, 12.0, 0.0]);
    let bar = block(&mut shapes, [-1.0, 0.0, -4.5], [1.0, 1.0, 4.5]);
    let [with, without] = [true, false].map(|edges| pictured(&shapes, &[&wall, &bar], edges));
    let changed =
        |column| (45..55).filter(|&row| dot(&with, column, row) != dot(&without, column, row)).collect::<Vec<_>>();
    assert_eq!([20, 50, 80].map(changed), [vec![49, 50], vec![], vec![49, 50]]);
}

/// The triangles of a round wall are no faces: a tube has the lines of its two rims only.
#[test]
fn a_tube_has_no_lines_along_it() {
    let mut shapes = Shapes::default();
    let [bottom, top] = [-3.0, 3.0].map(|z| feature::End { centre: Vec3::new(0.0, 0.0, z), radius: 3.0 });
    let tube = feature::cone(&mut shapes, bottom, top).unwrap();
    let [with, without] = [true, false].map(|edges| pictured(&shapes, &[&tube], edges));
    let is_other = |&row: &usize| (0..100).any(|column| dot(&with, column, row) != dot(&without, column, row));
    assert_eq!((0..100).filter(is_other).collect::<Vec<_>>(), [19, 20, 79, 80]);
}
