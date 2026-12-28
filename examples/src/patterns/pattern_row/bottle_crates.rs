// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three rows at right angles: bottles side by side, behind each other and in layers, with some of them taken out.

use crate::draw::{at, level, polygon, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, measure,
    pattern::{Operation, Row, Step, copies, grid, repeated, rows, without},
    solid::{Revolve, revolve},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bottle_crates",
    name: "Stack of bottle crates",
    about: "One bottle fills a whole stack: a row to the left, a row to the back and a row down make a block of copies \
            in one step. The bottles that somebody took from the top crate are single copies left out. The crates are \
            made in the same way, with one cell that is cut again and again in two rows.",
    look_at: "The yellow bottle is the one that is drawn. Move the crates apart to look into them, take more bottles \
              out, and see that their cells stay where they are.",
    variants: &[
        "three directions in space",
        "single copies left out",
        "two directions",
        "of features and of faces instead of bodies",
    ],
    settings: &[
        Setting::count("columns", "Bottles side by side", 5, 3, 6),
        Setting::count("rows", "Bottles behind each other", 4, 2, 5),
        Setting::count("layers", "Crates", 2, 1, 4),
        Setting::length("apart", "From crate to crate", 290.0, 236.0, 400.0),
        Setting::count("taken", "Bottles taken out of the top crate", 4, 0, 5),
    ],
    build,
};

/// The radius of a bottle and its height, and from one bottle to the next.
const BOTTLE: f64 = 31.0;
const TALL: f64 = 220.0;
const PITCH: f64 = 70.0;
/// How high a crate is, how thick its floor, and the width of a cell. What is left between two cells is the wall.
const CRATE: f64 = 130.0;
const FLOOR: f64 = 8.0;
const CELL: f64 = 65.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, lines, layers) = (values.count("columns")?, values.count("rows")?, values.count("layers")?);
    let apart = values.number("apart")?;

    stage.step("One bottle", "Half of its outline, turned around the axis. A cap sits on its mouth.");
    let (bottle, cap) = bottle(&mut stage.shapes)?;
    stage.show("The bottle that is drawn", Look::Yellow, bottle.clone())?;
    let single = measure(&stage.shapes, &bottle)?.volume;

    stage.step(
        "Block of bottles",
        format!("{columns} to the left, {lines} to the back and {layers} down: {} places.", columns * lines * layers),
    );
    let row = |direction, count, spacing| Row { direction, count, spacing, symmetric: false };
    let (left, back) = (row(-Vec3::X, columns, PITCH), row(Vec3::Y, lines, PITCH));
    let down = row(-Vec3::Z, layers, apart);
    // The last row of the list is walked first: so the top crate comes first, line by line.
    let all = grid(&[down, back, left])?;

    let taken = values.count("taken")? as usize;
    stage.step("Taken out", format!("{taken} copies are named by their numbers in the list and left out."));
    let line = columns as usize;
    let places = without(&all, &[line + 1, 1, 2, line + 2, line][..taken])?;
    let bottles = together(&copies(&mut stage.shapes, &bottle, &places)?[1..])?;
    let count = f64::from(columns * lines * layers) - taken as f64;
    stage.proof("Volume of the copies", measure(&stage.shapes, &bottles)?.volume, "mm³", (count - 1.0) * single);
    stage.note("Bottles", count, "");
    stage.show("Copies of the bottle", Look::Green, bottles)?;
    let caps = together(&copies(&mut stage.shapes, &cap, &places)?)?;
    stage.show("Caps", Look::Brass, caps)?;

    stage.step(
        "Crate",
        "A box with one cell. The cell is cut again at all places of two rows, also where no bottle stands.",
    );
    let crate_ = crate_with_cells(stage, left, back)?;
    for (number, one) in copies(&mut stage.shapes, &crate_, &rows(&down, None)?)?.into_iter().enumerate() {
        stage.show(format!("Crate {}", number + 1), Look::Red, one)?;
    }
    Ok(())
}

/// A bottle that stands in the origin, and its cap.
fn bottle(shapes: &mut Shapes) -> Result<(Body, Body)> {
    let turned = |shapes: &mut Shapes, corners: &[Vec3]| {
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        revolve(shapes, &Revolve { place, borders: &[polygon(corners)?], axis, start: 0.0, end: TAU, solid: true })
    };
    let (rim, neck) = (TALL - 14.0, 12.5);
    let glass = [
        at(0.0, 0.0),
        at(BOTTLE - 3.0, 0.0),
        at(BOTTLE, 3.0),
        at(BOTTLE, 122.0),
        at(BOTTLE - 4.0, 136.0),
        at(neck + 2.0, 166.0),
        at(neck, rim),
        at(neck + 1.5, rim),
        at(neck + 1.5, TALL),
        at(0.0, TALL),
    ];
    let metal = [
        at(0.0, TALL + 0.1),
        at(neck + 1.6, TALL + 0.1),
        at(neck + 1.6, TALL - 5.0),
        at(neck + 3.2, TALL - 5.0),
        at(neck + 2.6, TALL + 1.5),
        at(0.0, TALL + 1.5),
    ];
    Ok((turned(shapes, &glass)?, turned(shapes, &metal)?))
}

/// The top crate, around the bottles that stand in it.
fn crate_with_cells(stage: &mut Stage, left: Row, back: Row) -> Result<Body> {
    let (wide, deep) = (f64::from(left.count - 1) * PITCH, f64::from(back.count - 1) * PITCH);
    let edge = PITCH / 2.0 + 4.0;
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-wide - edge, -edge), at(edge, deep + edge), 10.0)?;
    let whole = raise(shapes, &level(-FLOOR), &[outline], CRATE)?;
    let corner = at(CELL / 2.0, CELL / 2.0);
    let cell = raise(shapes, &level(0.0), &[rounded_rectangle(-corner, corner, 8.0)?], CRATE)?;
    let drain = rod(shapes, Vec3::Z * (-FLOOR - 1.0), Vec3::Z, 14.0)?;
    let cell = echoes_kernel::join(shapes, &[&cell, &drain])?;
    let one = cut(shapes, &whole, &[&cell])?;
    let steps = [Step { tool: &cell, operation: Operation::Cut }];
    let made = repeated(shapes, &one, &steps, &rows(&left, Some(&back))?)?;

    // Round corners miss (4 - π) r² of a cell, and the drain has the depth of the floor.
    let cells = f64::from(left.count * back.count);
    let each = (CELL * CELL - (4.0 - PI) * 64.0) * (CRATE - FLOOR) + PI * 14.0 * 14.0 * FLOOR;
    let taken = measure(shapes, &whole)?.volume - measure(shapes, &made)?.volume;

    // Handles through both short sides.
    let grip = rounded_rectangle(at(-30.0, -9.0), at(30.0, 9.0), 8.5)?;
    let grips = [-wide - edge - 1.0, edge - 8.0].map(|x| {
        let origin = Vec3::new(x, deep / 2.0, CRATE - FLOOR - 24.0);
        let side = Frame { origin, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        raise(shapes, &side, std::slice::from_ref(&grip), 9.0)
    });
    let [near, far] = grips;
    let made = cut(shapes, &made, &[&near?, &far?])?;
    stage.proof("Volume of all cells", taken, "mm³", cells * each);
    stage.tool("Cutting body of the first cell", cell)?;
    Ok(made)
}
