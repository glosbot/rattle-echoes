// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Draws the kernel's own examples into PNG files, for its pages: `cargo run --example kernel FOLDER`.
//!
//! The pictures have no ground, so they fit a light page and a dark one.

#[path = "../../../kernel/echoes_kernel/examples/bracket.rs"]
#[allow(dead_code)]
mod bracket;
#[path = "../../../kernel/echoes_kernel/examples/flange.rs"]
#[allow(dead_code)]
mod flange;
#[path = "../../../kernel/echoes_kernel/examples/letters.rs"]
#[allow(dead_code)]
mod letters;

use body::{Body, Shapes};
use material::{Library, Look};
use num::{Matrix, Vec3};
use picture::{Camera, Item, Lens, Scene, Style, cut_out, draw};
use std::error::Error;
use std::path::{Path, PathBuf};

/// From where a part is seen (not to scale), what lies in the middle of its picture, and how many millimetres the picture
/// shows from its bottom to its top.
type Sight = ([f64; 3], [f64; 3], f64);
const BRACKET: Sight = ([0.9, -1.0, 0.75], [17.0, 0.0, 19.0], 64.0);
const FLANGE: Sight = ([0.62, -1.0, 0.72], [0.0, 0.0, 15.0], 78.0);
/// From where the letters are seen, what lies in the middle of the picture, and how wide the lens looks up and down.
const LETTERS: Sight = ([-200.0, -520.0, 150.0], [-16.0, -15.0, -1.0], 0.235);

/// A smooth plastic of this colour.
fn look(colour: &str) -> Result<Look, Box<dyn Error>> {
    let text = format!(
        r##"{{ "format": "materials-1", "materials": [], "looks": [
  {{ "id": "none", "name": "Plastic", "category": "other", "colour": "{colour}", "roughness": 0.45, "metalness": 0,
    "ior": 1.5, "transmission": 0, "absorption": null, "coat": 0, "sheen": 0, "anisotropy": 0, "emission": null,
    "textures": {{ "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 }}, "layers": null,
    "pattern": null, "status": "provisional" }} ] }}"##
    );
    let library = Library::read(&[("looks".to_string(), text)], None, None)?;
    Ok(library.looks.find("none")?.clone())
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("needed is a folder to write to")?);
    let points = |[from, middle]: [[f64; 3]; 2]| [from, middle].map(|[x, y, z]| Vec3::new(x, y, z));
    let flat = |(from, middle, height): Sight| {
        let [way, target] = points([from, middle]);
        Camera { eye: target + way * 1000.0, target, up: Vec3::Z, lens: Lens::Flat { height } }
    };

    let mut shapes = Shapes::default();
    let bracket = bracket::bracket(&mut shapes)?;
    draw_free(&folder.join("bracket.png"), &shapes, &[bracket], &flat(BRACKET), [1200, 800])?;

    let mut shapes = Shapes::default();
    for (number, step) in (1..).zip(flange::steps(&mut shapes)?) {
        draw_free(&folder.join(format!("flange-{number}.png")), &shapes, &[step], &flat(FLANGE), [840, 640])?;
    }

    let mut shapes = Shapes::default();
    let [eye, target] = points([LETTERS.0, LETTERS.1]);
    let camera = Camera { eye, target, up: Vec3::Z, lens: Lens::Perspective { angle: LETTERS.2 } };
    let letters = letters::letters(&mut shapes)?;
    draw_free(&folder.join("letters.png"), &shapes, &letters, &camera, [1960, 880])
}

/// Draws these bodies without a ground.
fn draw_free(
    file: &Path,
    shapes: &Shapes,
    bodies: &[Body],
    camera: &Camera,
    size: [usize; 2],
) -> Result<(), Box<dyn Error>> {
    let item = |body| Item { body, place: Matrix::IDENTITY, look: 0, own: Vec::new(), opacity: 1.0 };
    let scene = Scene { shapes, looks: vec![look("#f28c55")?], items: bodies.iter().map(item).collect() };
    let picture = cut_out(|background| {
        let style = Style { background, floor: None, edges: true, corners: true };
        draw(&scene, camera, size[0], size[1], &style)
    })?;
    std::fs::write(file, io::png::write(&picture)?)?;
    println!("{}", file.display());
    Ok(())
}
