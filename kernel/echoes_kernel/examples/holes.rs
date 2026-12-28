// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A plate with a row of four holes: `cargo run --example holes`.

use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, moved,
    pattern::{Row, rows},
    solid::{End, cone, cuboid},
};

/// The plate, cut by four pins.
pub fn plate(shapes: &mut Shapes) -> Result<Body> {
    let plate = cuboid(shapes, &Frame::WORLD, Vec3::new(80.0, 20.0, 5.0))?;
    let end = |z: f64| End { centre: Vec3::new(-30.0, 0.0, z), radius: 2.0 };
    let pin = cone(shapes, end(-3.0), end(3.0))?;
    let row = Row { direction: Vec3::X, count: 4, spacing: 20.0, symmetric: false };
    let mut pins = Vec::new();
    for place in rows(&row, None)? {
        pins.push(moved(shapes, &pin, &place)?);
    }
    echoes_kernel::cut(shapes, &plate, &pins.iter().collect::<Vec<_>>())
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = plate(&mut shapes)?;
    let faces = echoes_kernel::topology(&shapes, &plate)?.faces.len();
    // 80 x 20 x 5 without four times 2 x 2 x pi x 5: 7748.7 mm³ and 10 faces.
    println!("{faces} faces, {:.1} mm³", echoes_kernel::measure(&shapes, &plate)?.volume);
    Ok(())
}
