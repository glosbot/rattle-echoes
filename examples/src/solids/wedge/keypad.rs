// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A number pad: each key is a block whose top is smaller and leans towards the hand, row by row.

use crate::draw::{at, block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{Wedge, wedge},
};

pub(super) const EXAMPLE: Example = Example {
    key: "keypad",
    name: "Number pad",
    about: "The cap of a key is a block with a smaller upper end, and a second, thinner block hollows it out from below. \
            The upper ends are shifted by another amount in each row, so that the rows bow towards the hand.",
    look_at: "The key in front lies on its back and shows its hollow with the post for the switch. Make the tops smaller \
              or let the rows lean more.",
    variants: &["box whose upper end is smaller or shifted"],
    settings: &[
        Setting::length("top", "Width of the top of a key", 12.5, 9.0, 16.0),
        Setting::length("lean", "Shift from row to row", 1.0, 0.0, 1.5),
        Setting::length("height", "Height of a key", 9.0, 6.0, 13.0),
        Setting::count("rows", "Rows", 5, 3, 6),
    ],
    build,
};

/// From key to key, the width of a key at its foot, and the thickness of its walls.
const STEP: f64 = 19.0;
const FOOT: f64 = 18.0;
const WALL: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (top, lean) = (values.number("top")?, values.number("lean")?);
    let (height, rows) = (values.number("height")?, values.count("rows")?);
    let deep = f64::from(rows) * STEP;

    stage.step("Case", "Itself a block with a smaller upper end, with a sunk field for the keys.");
    let place = Frame { origin: Vec3::new(1.5 * STEP, deep / 2.0 - STEP / 2.0, -16.0), ..Frame::WORLD };
    let size = [4.0 * STEP, deep];
    let shape = Wedge {
        bottom: [size[0] + 22.0, size[1] + 24.0],
        top: [size[0] + 12.0, size[1] + 14.0],
        shift: [0.0, 1.0],
        height: 18.0,
    };
    let raw = wedge(&mut stage.shapes, &place, &shape)?;
    let half = at(size[0] + 2.0, size[1] + 2.0) * 0.5;
    let middle = Vec3::new(place.origin.x, place.origin.y, 0.0);
    let field = block(&mut stage.shapes, middle - half - Vec3::Z * 4.0, middle + half + Vec3::Z * 10.0)?;
    let case = cut(&stage.shapes, &raw, &[&field])?;
    stage.show("Case", Look::Black, case)?;

    stage.step(
        "Keys",
        format!("{FOOT} mm wide at the foot, {top} mm at the top. From row to row the top moves by {lean} mm."),
    );
    let (mut light, mut dark, mut red) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..rows {
        for column in 0..4 {
            let place =
                Frame { origin: Vec3::new(f64::from(column) * STEP, f64::from(row) * STEP, -1.0), ..Frame::WORLD };
            // The middle row is even; those above it lean to the front, those below it to the back.
            let shift = [0.0, lean * (f64::from(rows - 1) / 2.0 - f64::from(row))];
            let (cap, hollow) = key(&mut stage.shapes, &place, top, shift, height)?;
            let list = match (column, row) {
                (3, 0) => &mut red,
                (3, _) => &mut dark,
                (_, row) if row + 1 == rows => &mut dark,
                _ => &mut light,
            };
            if (column, row) == (0, 0) {
                let formula =
                    room([FOOT, top + 0.8], height) - room([FOOT - 2.0 * WALL, top + 0.8 - 2.0 * WALL], height - WALL);
                let post = std::f64::consts::PI * 2.6 * 2.6 * (height - WALL - 1.5);
                stage.proof("Plastic in one key", measure(&stage.shapes, &cap)?.volume, "mm³", formula + post);
                stage.tool("Block that hollows out the first key", hollow)?;
            }
            list.push(cap);
        }
    }
    stage.show("Keys", Look::White, together(&light)?)?;
    stage.show("Keys at the edge", Look::Grey, together(&dark)?)?;
    stage.show("Enter key", Look::Red, together(&red)?)?;

    stage.step("A key from below", "A second enter key lies on its back in front of the pad.");
    let (cap, _) = key(&mut stage.shapes, &Frame::WORLD, top, [0.0; 2], height)?;
    let over = Matrix {
        y: -Vec3::Y,
        z: -Vec3::Z,
        origin: Vec3::new(1.5 * STEP, -2.2 * STEP, height - 16.0),
        ..Matrix::IDENTITY
    };
    let cap = moved(&mut stage.shapes, &cap, &over)?;
    stage.show("Key on its back", Look::Red, cap)
}

/// The room of a block between squares, or here between a square and a rectangle 0.8 mm deeper than `top` is wide.
fn room([foot, deep]: [f64; 2], height: f64) -> f64 {
    let wide = deep - 0.8;
    height * (2.0 * foot * foot + 2.0 * wide * deep + foot * deep + foot * wide) / 6.0
}

/// A hollow key with a post inside, and the block that made it hollow.
fn key(shapes: &mut Shapes, place: &Frame, top: f64, shift: [f64; 2], height: f64) -> Result<(Body, Body)> {
    let outside = Wedge { bottom: [FOOT; 2], top: [top, top + 0.8], shift, height };
    let inside = Wedge {
        bottom: [FOOT - 2.0 * WALL; 2],
        top: [top - 2.0 * WALL, top + 0.8 - 2.0 * WALL],
        shift: shift.map(|way| way * (height - WALL) / height),
        height: height - WALL,
    };
    let (raw, hollow) = (wedge(shapes, place, &outside)?, wedge(shapes, place, &inside)?);
    let way = |z: f64| place.origin + Vec3::new(shift[0], shift[1], 0.0) * 0.5 + Vec3::Z * z;
    let post = rod(shapes, way(1.5), way(height - WALL / 2.0), 2.6)?;
    let shell = cut(shapes, &raw, &[&hollow])?;
    Ok((join(shapes, &[&shell, &post])?, hollow))
}
