// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the tests of the crate share.

use body::{Body, Shapes};
use material::{Colour, Library, Look};
use num::{Matrix, Vec3};
use picture::{Camera, Item, Lens, Picture, Scene, Style, draw};

/// Nothing but the scene, on white.
pub const PLAIN: Style = Style { background: Colour([255; 3]), floor: None, edges: false, corners: false };

/// A matt look of this colour. It mirrors nothing, because light passes into it as if there were no border.
pub fn look(colour: &str) -> Look {
    let text = format!(
        r##"{{ "format": "materials-1", "materials": [], "looks": [
  {{ "id": "none", "name": "Plain", "category": "other", "colour": "{colour}", "roughness": 1, "metalness": 0,
    "ior": 1, "transmission": 0, "absorption": null, "coat": 0, "sheen": 0, "anisotropy": 0, "emission": null,
    "textures": {{ "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 }}, "layers": null,
    "pattern": null, "status": "provisional" }} ] }}"##
    );
    let library = Library::read(&[("looks".to_string(), text)], None, None).unwrap();
    library.looks.find("none").unwrap().clone()
}

/// Looks along y, so x goes to the right and z upwards, with the origin in the middle of the picture.
pub fn from_the_front(lens: Lens) -> Camera {
    Camera { eye: Vec3::new(0.0, -100.0, 0.0), target: Vec3::ZERO, up: Vec3::Z, lens }
}

/// A body where it is, with the look of this number.
pub fn item(body: &Body, look: usize) -> Item<'_> {
    Item { body, place: Matrix::IDENTITY, look, own: Vec::new(), opacity: 1.0 }
}

/// Bodies where they are, each with a colour, on white.
#[allow(dead_code)]
pub fn pictured(shapes: &Shapes, things: &[(&Body, &str)], camera: &Camera, width: usize, height: usize) -> Picture {
    let looks = things.iter().map(|(_, colour)| look(colour)).collect();
    let items = things.iter().enumerate().map(|(look, (body, _))| item(body, look)).collect();
    draw(&Scene { shapes, looks, items }, camera, width, height, &PLAIN).unwrap()
}

/// The colour of a dot, counted from the left and from the top.
pub fn dot(picture: &Picture, column: usize, row: usize) -> [u8; 3] {
    let [red, green, blue, cover] = picture.dots[row * picture.width + column];
    assert_eq!(cover, 255);
    [red, green, blue]
}

/// The value of a screen for an amount of light, from 0 to 255: the formula of sRGB.
#[allow(dead_code)]
pub fn on_a_screen(light: f64) -> f64 {
    255.0 * if light <= 0.0031308 { 12.92 * light } else { 1.055 * light.min(1.0).powf(1.0 / 2.4) - 0.055 }
}
