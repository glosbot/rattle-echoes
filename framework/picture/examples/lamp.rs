// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A plate with a ball on it, drawn into a PNG file: `cargo run --example lamp FILE.png [LOOKS.json]`. Without a file of
//! looks it takes two from the small library of the crate `material`.

use body::Shapes;
use geom::Frame;
use material::{Colour, Library};
use num::{Matrix, Vec3};
use picture::{Camera, Floor, Item, Lens, Scene, Style, draw};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().ok_or("the file to write is missing")?;
    let looks: Vec<_> = match arguments.next() {
        Some(looks) => {
            let library = Library::read(&[("looks".to_string(), std::fs::read_to_string(looks)?)], None, None)?;
            library.looks.all().cloned().collect()
        }
        None => {
            let library = Library::plain()?;
            ["wood-light", "plastic-glossy-white"]
                .map(|id| library.looks.find(id).cloned())
                .into_iter()
                .collect::<Result<_, _>>()?
        }
    };
    let mut shapes = Shapes::default();
    let plate = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(80.0, 80.0, 6.0))?;
    let ball = feature::sphere(&mut shapes, Vec3::new(0.0, 0.0, 28.0), 25.0)?;
    let items = [&plate, &ball].into_iter().enumerate();
    let items = items
        .map(|(i, body)| Item { body, place: Matrix::IDENTITY, look: i % looks.len(), own: Vec::new(), opacity: 1.0 })
        .collect();
    let camera = Camera {
        eye: Vec3::new(120.0, -200.0, 150.0),
        target: Vec3::new(0.0, 0.0, 15.0),
        up: Vec3::Z,
        lens: Lens::Perspective { angle: 0.5 },
    };
    let floor = Floor { colour: Colour([75, 85, 102]), middle: Vec3::new(0.0, 0.0, -3.0), from: 70.0, to: 280.0 };
    let style = Style { background: Colour([51, 61, 74]), floor: Some(floor), edges: true, corners: true };
    let picture = draw(&Scene { shapes: &shapes, looks, items }, &camera, 800, 600, &style)?;
    std::fs::write(file, io::png::write(&picture)?)?;
    Ok(())
}
