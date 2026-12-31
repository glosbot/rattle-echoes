// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies from the rows of numbers in the cases `mesh-parts-*`.

use body::{Body, Shapes, cut, join};
use feature::{End, cone, cuboid, sphere};
use geom::Frame;
use num::{Result, Vec3};

/// One row: 1 is a block from corner to corner, 2 a rod from end to end with a radius, 3 a ball.
pub fn one(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let (low, high) = (Vec3::new(row[1], row[2], row[3]), Vec3::new(row[4], row[5], row[6]));
    let radius = row[7];
    match row[0].abs() as u32 {
        1 => cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low),
        2 => cone(shapes, End { centre: low, radius }, End { centre: high, radius }),
        _ => sphere(shapes, low, radius),
    }
}

/// All rows as one body, those with a minus cut out of the ones before.
#[allow(dead_code)]
pub fn built(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let mut whole = one(shapes, &rows[0])?;
    for row in &rows[1..] {
        let body = one(shapes, row)?;
        whole = if row[0] > 0.0 { join(shapes, &[&whole, &body])? } else { cut(shapes, &whole, &[&body])? };
    }
    Ok(whole)
}
