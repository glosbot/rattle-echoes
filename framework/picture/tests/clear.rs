// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a look does to light: metal, a clear coat, light of its own, and light that goes through.

mod common;

use body::{Body, Shapes};
use common::{PLAIN, dot, from_the_front, item, look, on_a_screen};
use geom::Frame;
use material::{Absorption, Colour, Emission, Look, Stated};
use num::Vec3;
use picture::{Camera, Lens, Picture, Scene, Style, draw};

/// Plates across the line of sight, each from one depth to another, 8 mm wide and high, on black: 100 x 100 dots.
fn plates(shapes: &mut Shapes, plates: &[([f64; 2], &Look)]) -> Picture {
    let bodies: Vec<Body> = plates
        .iter()
        .map(|([from, to], _)| {
            let frame = Frame { origin: Vec3::new(0.0, (from + to) / 2.0, 0.0), ..Frame::WORLD };
            feature::cuboid(shapes, &frame, Vec3::new(8.0, to - from, 8.0)).unwrap()
        })
        .collect();
    let looks = plates.iter().map(|(_, look)| (*look).clone()).collect();
    let items = bodies.iter().enumerate().map(|(look, body)| item(body, look)).collect();
    let style = Style { background: Colour([0; 3]), ..PLAIN };
    draw(&Scene { shapes, looks, items }, &from_the_front(Lens::Flat { height: 10.0 }), 100, 100, &style).unwrap()
}

/// Mirrors nothing and has no colour: all light goes through but what the way inside takes.
fn clear(colour: [u8; 3], distance_mm: f64) -> Look {
    let absorption = Stated::This(Absorption { colour: Colour(colour), distance_mm });
    Look { transmission: 1.0, absorption, ..look("#000000") }
}

/// A plate that gives off so much light of its own, in the middle of the picture; `before` stands before it.
fn lit(strength: f64, before: &[([f64; 2], &Look)]) -> [u8; 3] {
    let glow = Look { emission: Some(Emission { colour: Colour([255; 3]), strength }), ..look("#000000") };
    let mut all = vec![([10.0, 12.0], &glow)];
    all.extend(before);
    dot(&plates(&mut Shapes::default(), &all), 50, 50)
}

fn screen(light: f64) -> u8 {
    on_a_screen(light).round() as u8
}

#[test]
fn light_of_its_own_is_seen_as_it_is() {
    assert_eq!(lit(0.5, &[]), [screen(0.5); 3]);
    assert_eq!(lit(3.0, &[]), [255; 3]);
}

/// The absorption leaves 0.2126 of red (127 on a screen) after 5 mm, of green all. The way is 10 mm: 0.2126² are left.
/// Two plates of 5 mm take the same, in whatever order they come in the scene, and so does one of 20 mm in which the
/// light stands in the middle.
#[test]
fn a_clear_body_takes_light_by_the_way_inside() {
    let half = f64::from(127) / 255.0;
    let left = ((half + 0.055) / 1.055f64).powf(2.4);
    let glass = clear([127, 255, 0], 5.0);
    let expected = [screen(0.8 * left * left), screen(0.8), 0];
    assert_eq!(lit(0.8, &[([-10.0, 0.0], &glass)]), expected);
    assert_eq!(lit(0.8, &[([-10.0, -5.0], &glass), ([0.0, 5.0], &glass)]), expected);
    assert_eq!(lit(0.8, &[([0.0, 5.0], &glass), ([-10.0, -5.0], &glass)]), expected);
    assert_eq!(lit(0.8, &[([0.0, 20.0], &glass)]), expected);
}

/// Without an absorption the surface tints the light, however thick the body is.
#[test]
fn a_clear_body_without_an_absorption_has_a_colour() {
    let tinted = Look { transmission: 0.5, ..look("#ff0000") };
    let [thin, thick] = [1.0, 9.0].map(|depth| lit(0.8, &[([-depth, 0.0], &tinted)]));
    assert_eq!(thin, thick);
    let bare = dot(&plates(&mut Shapes::default(), &[([-1.0, 0.0], &tinted)]), 50, 50);
    assert_eq!(bare[1..], [0, 0]);
    assert!(thin[0] > bare[0] && thin[1..] == [0, 0], "{thin:?} {bare:?}");
}

/// What a wall that faces the eye mirrors comes from around the eye, where the room is neither lightest nor black.
#[test]
fn metal_mirrors_the_room_in_its_colour() {
    let metal = |roughness| Look { metalness: 1.0, roughness, ior: 1.5, ..look("#ff8000") };
    let seen = |look: &Look| dot(&plates(&mut Shapes::default(), &[([0.0, 1.0], look)]), 50, 50);
    let [red, green, blue] = seen(&metal(0.1));
    assert!(red > green && green > blue && blue < 60, "{red} {green} {blue}");
    // A coat adds a little white light and takes some from the metal below
    let coated = seen(&Look { coat: 1.0, ..metal(0.6) });
    assert!(coated[2] > seen(&metal(0.6))[2]);
}

/// The light of a matt plate goes with the eye. What a metal one mirrors stands still, so it changes when the eye goes
/// around it: from the front the lamp at the back is seen in it, from the back the dark sky at the front.
#[test]
fn what_a_metal_mirrors_stands_still() {
    let mut shapes = Shapes::default();
    let plate = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(80.0, 80.0, 2.0)).unwrap();
    let steel = Look { metalness: 1.0, roughness: 0.3, ior: 1.5, ..look("#a0a0a0") };
    let seen = |look: &Look, y: f64| {
        let scene = Scene { shapes: &shapes, looks: vec![look.clone()], items: vec![item(&plate, 0)] };
        let camera = Camera { eye: Vec3::new(0.0, y, 84.0), ..from_the_front(Lens::Flat { height: 10.0 }) };
        dot(&draw(&scene, &camera, 100, 100, &PLAIN).unwrap(), 50, 50)
    };
    let [front, back] = [-100.0, 100.0].map(|y| seen(&steel, y)[0]);
    assert!(front > 130 && back < 60, "{front} {back}");
    let matt = look("#a0a0a0");
    assert_eq!(seen(&matt, -100.0), seen(&matt, 100.0));
}
