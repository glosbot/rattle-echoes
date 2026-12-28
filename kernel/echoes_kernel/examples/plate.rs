// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A plate with holes, from a drawing to files: `cargo run --example plate [FOLDER]` writes plate.step and plate.stl.

use echoes_kernel::{
    Body, Frame, Shapes, Vec3,
    file::{self, Error, Item, Part, Scene, step::Header},
    sketch::{self, Curve, CurveKind, Drawing},
    solid::{Extrude, extrude},
};
use std::path::PathBuf;

/// Length, width and height, in millimetres.
pub const SIZE: [f64; 3] = [80.0, 50.0, 6.0];
/// Where the holes are, from the middle, and the radius of each.
pub const HOLES: [(f64, f64, f64); 5] =
    [(-32.0, -17.0, 2.5), (32.0, -17.0, 2.5), (32.0, 17.0, 2.5), (-32.0, 17.0, 2.5), (0.0, 0.0, 12.0)];

/// The outline and the holes as they would be drawn on paper.
fn drawing() -> Drawing {
    let mut drawing = Drawing::default();
    let (x, y) = (SIZE[0] / 2.0, SIZE[1] / 2.0);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| drawing.point(Vec3::new(x, y, 0.0)));
    let side = |i: usize| CurveKind::Line { start: corners[i], end: corners[(i + 1) % 4] };
    let mut kinds: Vec<CurveKind> = (0..4).map(side).collect();
    for (x, y, radius) in HOLES {
        kinds.push(CurveKind::Circle { centre: drawing.point(Vec3::new(x, y, 0.0)), radius });
    }
    drawing.curves.extend(kinds.into_iter().map(|kind| Curve { kind, construction: false, reference: false }));
    drawing
}

/// The plate: the area with most borders, pushed upwards. The others are the insides of the holes.
pub fn plate(shapes: &mut Shapes) -> echoes_kernel::Result<Body> {
    let areas = sketch::areas(&drawing())?;
    let Some(area) = areas.iter().max_by_key(|area| area.borders.len()) else {
        return Err(echoes_kernel::Error::broken("the drawing has no area"));
    };
    let borders = &area.borders;
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start: 0.0, end: SIZE[2], taper: [0.0; 2], solid: true })
}

/// The plate as a STEP file with exact faces, and as an STL file with triangles.
pub fn files(shapes: &Shapes, plate: &Body) -> Result<[Vec<u8>; 2], Error> {
    let scene = Scene {
        name: "plate",
        program: "example",
        shapes,
        looks: vec![],
        parts: vec![Part { name: "plate", body: plate, look: None, faces: vec![] }],
        items: vec![Item { name: "plate", part: 0, place: None }],
    };
    let made = file::step::model(&scene)?;
    // Here would stand the bodies whose round faces went in as flat facets.
    made.notes.iter().for_each(|note| println!("{note}"));
    let header = Header { name: "plate.step".into(), ..Header::default() };
    Ok([file::step::write(&made.model, &header)?, file::stl::write(&scene)?])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).unwrap_or(".".into()));
    let mut shapes = Shapes::default();
    let plate = plate(&mut shapes)?;
    println!("{:.3} mm³", echoes_kernel::measure(&shapes, &plate)?.volume);
    for (name, file) in ["plate.step", "plate.stl"].iter().zip(files(&shapes, &plate)?) {
        std::fs::write(folder.join(name), &file)?;
        println!("{name}: {} bytes", file.len());
    }
    Ok(())
}
