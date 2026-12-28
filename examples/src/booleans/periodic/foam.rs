// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A foam of equal cells: cubes with their corners cut off, which fill space without a gap.

use super::{placed, share};
use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Result, Shapes, Vec3, cut, solid::cuboid};

pub(super) const EXAMPLE: Example = Example {
    key: "foam",
    name: "Foam of equal cells",
    about: "A model of a foam for simulation. Every bubble is a cube with its eight corners cut off, so that it has \
            six squares and eight hexagons. Such cells fill space: a second layer settles into the dents of the first, \
            and each touching pair gets one face in common.",
    look_at: "One cell of the upper layer is lifted out of its dent. The red faces left there are what it had in \
              common with the four cells below and with its neighbours. Add more cells and see the foam grow.",
    variants: &["neighbours that share one common face, for simulation"],
    settings: &[
        Setting::length("size", "Width of a cell", 20.0, 12.0, 28.0),
        Setting::count("cells", "Cells along a side of the lower layer", 3, 2, 4),
        Setting::length("lift", "How far a cell is lifted out", 20.0, 10.0, 30.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (size, lift) = (values.number("size")?, values.number("lift")?);
    let count = values.count("cells")?;
    // A quarter of the width: the squares lie at 2 s from the middle, the hexagons at x + y + z = 3 s.
    let s = size / 4.0;

    stage.step("One cell", format!("A cube of {size} mm with its eight corners cut off at half of each edge."));
    let cell = cell(&mut stage.shapes, s)?;

    stage.step("Stack the cells", "A square layer, and a second one that sits in the dents between four cells.");
    let mut bodies = Vec::new();
    for (layer, along) in [(0_u32, count), (1, count - 1)] {
        let shift = Vec3::new(1.0, 1.0, 1.0) * (2.0 * s * f64::from(layer));
        for row in 0..along {
            for column in 0..along {
                let place = Vec3::new(f64::from(column), f64::from(row), 0.0) * size;
                bodies.push(placed(stage, &cell, place + shift)?);
            }
        }
    }

    stage.step("Common faces", "Cells of one layer meet in squares, cells of two layers in hexagons.");
    let foam = share(&mut stage.shapes, &bodies)?;
    let (n, inner) = (count, count - 1);
    let squares = 2 * n * inner + 2 * inner * inner.saturating_sub(1);
    let hexagons = 4 * inner * inner;
    let area = f64::from(squares) * 2.0 * s * s + f64::from(hexagons) * 3.0 * 3.0_f64.sqrt() * s * s;
    foam.prove(stage, squares + hexagons, area)?;

    stage.step("Lift one out", "A cell of the upper layer comes out; what it shared stays behind in red.");
    let chosen = count * count;
    let prints = foam.prints(&mut stage.shapes, chosen, |_| true)?;
    for (number, body) in (0..).zip(&foam.cells) {
        if number == chosen {
            let out = placed(stage, body, Vec3::Z * lift)?;
            stage.show("Cell lifted out", Look::Blue, out)?;
        } else if number < count * count {
            stage.show(format!("Lower cell {}", number + 1), Look::Aluminium, body.clone())?;
        } else {
            stage.show(format!("Upper cell {}", number - count * count + 1), Look::Yellow, body.clone())?;
        }
    }
    stage.show("Common faces of the lifted cell", Look::Red, prints)
}

/// A cube of side 4 s around the middle, less what lies beyond x + y + z = 3 s at each of its corners.
fn cell(shapes: &mut Shapes, s: f64) -> Result<Body> {
    let cube = block(shapes, Vec3::new(-2.0, -2.0, -2.0) * s, Vec3::new(2.0, 2.0, 2.0) * s)?;
    let mut corners = Vec::new();
    for number in 0..8 {
        let sign = |bit: u32| if number & bit == 0 { -1.0 } else { 1.0 };
        let out = Vec3::new(sign(1), sign(2), sign(4)) * (1.0 / 3.0_f64.sqrt());
        // A box that begins at the plane, which is s times the root of 3 from the middle.
        let middle = out * (s * 3.0_f64.sqrt() + 2.0 * s);
        let frame = Frame::around(middle, out).ok_or_else(|| Error::argument("a corner without a direction"))?;
        corners.push(cuboid(shapes, &frame, Vec3::new(8.0, 8.0, 4.0) * s)?);
    }
    cut(shapes, &cube, &corners.iter().collect::<Vec<_>>())
}
