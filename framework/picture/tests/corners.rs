// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Darker corners, and the light on the floor.

mod common;

use body::{Body, Shapes};
use common::{PLAIN, dot, from_the_front, item, look};
use geom::Frame;
use material::Colour;
use num::Vec3;
use picture::{Camera, Floor, Lens, Picture, Scene, Style, draw};

fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    let [low, high] = [low, high].map(|[x, y, z]| Vec3::new(x, y, z));
    feature::cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low).unwrap()
}

/// White bodies from the front, 200 x 200 dots for 100 mm.
fn pictured(shapes: &Shapes, bodies: &[&Body], corners: bool) -> Picture {
    let items = bodies.iter().map(|body| item(body, 0)).collect();
    let scene = Scene { shapes, looks: vec![look("#ffffff")], items };
    draw(&scene, &from_the_front(Lens::Flat { height: 100.0 }), 200, 200, &Style { corners, ..PLAIN }).unwrap()
}

/// A post stands on a wall: beside it the wall gets darker towards the post, evenly on both sides. The front of the post
/// and what lies far away stay as they are.
#[test]
fn a_wall_is_darker_beside_what_stands_on_it() {
    let mut shapes = Shapes::default();
    let wall = block(&mut shapes, [-60.0, 0.0, -60.0], [60.0, 2.0, 60.0]);
    let post = block(&mut shapes, [-6.0, -10.0, -60.0], [6.0, 0.0, 60.0]);
    let [with, without] = [true, false].map(|corners| pictured(&shapes, &[&wall, &post], corners));
    let bare = f64::from(dot(&without, 20, 100)[0]);
    let share = |column| f64::from(dot(&with, column, 100)[0]) / bare;
    // The post covers the columns from 88 to 112, and the half balls on the wall have a radius of 23.6 dots
    let [near, middle, far] = [85, 76, 20].map(share);
    assert!(near < 0.75 && near < middle && middle < 0.98 && far > 0.99, "{near} {middle} {far}");
    for beside in [3, 8, 14] {
        let [left, right] = [87 - beside, 112 + beside].map(share);
        assert!((left - right).abs() < 0.04, "{beside}: {left} {right}");
    }
    assert_eq!(dot(&with, 100, 100), dot(&without, 100, 100));
}

/// What hangs far before a wall does not darken it, although it hides a part of it.
#[test]
fn what_is_far_before_a_wall_does_not_darken_it() {
    let mut shapes = Shapes::default();
    let wall = block(&mut shapes, [-60.0, 0.0, -60.0], [60.0, 2.0, 60.0]);
    let bar = block(&mut shapes, [-5.0, -50.0, -60.0], [5.0, -40.0, 60.0]);
    let [with, without] = [true, false].map(|corners| pictured(&shapes, &[&wall, &bar], corners));
    assert_eq!(with.dots, without.dots);
}

/// The outside of a ball has no corners, although it consists of flat facets.
#[test]
fn a_ball_does_not_darken_itself() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 40.0).unwrap();
    let [with, without] = [true, false].map(|corners| pictured(&shapes, &[&ball], corners));
    assert_eq!(with.dots, without.dots);
}

/// Light on the floor 10 mm below the origin, black on white: whole up to 20 mm from its middle, half of it at 30 mm,
/// nothing from 40 mm on. From above it is round, from the front and from below nobody sees it.
#[test]
fn light_on_the_floor_is_a_round_patch() {
    let floor = Floor { colour: Colour([0; 3]), middle: Vec3::new(0.0, 0.0, -10.0), from: 20.0, to: 40.0 };
    let empty = Scene { shapes: &Shapes::default(), looks: Vec::new(), items: Vec::new() };
    let from = |eye: Vec3, up| {
        let camera = Camera { eye, target: Vec3::ZERO, up, lens: Lens::Flat { height: 100.0 } };
        draw(&empty, &camera, 100, 100, &Style { floor: Some(floor), ..PLAIN }).unwrap()
    };
    let above = from(Vec3::new(0.0, 0.0, 100.0), Vec3::Y);
    let red = |column, row| dot(&above, column, row)[0];
    assert_eq!([red(50, 50), red(69, 50), red(50, 31), red(95, 50), red(50, 5)], [0, 0, 0, 255, 255]);
    // The middle of the dot is half a millimetre farther on
    assert!((125..=140).contains(&red(80, 50)), "{}", red(80, 50));
    for (eye, up) in [(Vec3::new(0.0, -100.0, 0.0), Vec3::Z), (Vec3::new(0.0, 0.0, -100.0), Vec3::Y)] {
        assert!(from(eye, up).dots.iter().all(|dot| *dot == [255; 4]));
    }
}

/// Without a middle part that is whole, or with an end before the beginning, a patch says nothing.
#[test]
fn a_patch_ends_after_it_begins() {
    let empty = Scene { shapes: &Shapes::default(), looks: Vec::new(), items: Vec::new() };
    for (from, to) in [(5.0, 5.0), (5.0, 1.0), (f64::NAN, 1.0), (1.0, f64::INFINITY)] {
        let floor = Floor { colour: Colour([0; 3]), middle: Vec3::ZERO, from, to };
        let style = Style { floor: Some(floor), ..PLAIN };
        assert!(draw(&empty, &from_the_front(Lens::Flat { height: 1.0 }), 10, 10, &style).is_err());
    }
}
