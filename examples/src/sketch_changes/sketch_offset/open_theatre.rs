// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model of an open-air theatre: rows of seats that are all curves at a distance from the back wall.

use super::{drawn, nearest, plate};
use crate::draw::{arc as round, at, border, level, line as straight, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    sketch::{
        Corners, Drawing, Ends, offset_with, outline_around,
        shapes::{arc, line},
    },
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "open_theatre",
    name: "Open-air theatre model",
    about: "The back wall of this little theatre is drawn as one open run of two straight sides and an arc. Each row \
            of seats is the same run moved one step towards the stage, so the rows stay parallel.",
    look_at: "The orange wire above is the back wall as drawn. Every row keeps the same distance to it at the sides, \
              in the sharp corners and round the arc. Change the step between rows.",
    variants: &["open run of lines and arcs", "sharp corners"],
    settings: &[
        Setting::count("rows", "Rows in front of the wall", 3, 2, 3),
        Setting::length("gap", "Step from row to row", 6.0, 5.0, 6.0),
        Setting::length("seat", "Depth of a row", 4.5, 3.0, 5.0),
        Setting::length("rise", "Height step of the rows", 2.0, 1.0, 3.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rows, gap) = (values.count("rows")?, values.number("gap")?);
    let (seat, rise) = (values.number("seat")?, values.number("rise")?);

    stage.step("Ground", "A base plate of 84 x 70 mm.");
    let ground = rounded_rectangle(at(-42.0, -18.0), at(42.0, 52.0), 6.0)?;
    let base = raise(&mut stage.shapes, &level(-3.0), &[ground], 3.0)?;
    stage.show("Ground", Look::Green, base)?;

    stage.step("Back wall", "An open run of 68 mm width: side, arc, side. The corners between them stay sharp.");
    let mut drawing = Drawing::default();
    let wall = run(&mut drawing)?;
    let inside = at(0.0, 0.0);
    let high = f64::from(rows) * rise + 5.0;
    let wire = drawn(&mut stage.shapes, &drawing, &wall, high + 10.0, 0.7)?;
    stage.mark("Back wall as drawn", wire)?;

    stage.step("Rows", format!("{rows} rows, each {gap} mm further towards the stage and {rise} mm lower."));
    let looks = [Look::Red, Look::Blue, Look::Yellow];
    for k in 0..=rows {
        let distance = f64::from(k) * gap;
        let curves = if k == 0 {
            wall.clone()
        } else {
            let curves = offset_with(&mut drawing, &wall, inside, distance, Corners::Sharp)?;
            stage.proof(format!("Row {k} from the wall"), nearest(&drawing, &wall, &curves)?, "mm", distance);
            curves
        };
        let band = outline_around(&mut drawing, &curves, inside, [seat, 0.0], Corners::Sharp, Ends::Flat)?;
        let height = if k == 0 { high + 3.0 } else { high - f64::from(k) * rise };
        let body = plate(&mut stage.shapes, &drawing, &band, [0.0, height])?;
        let (name, look) = match k {
            0 => ("Back wall".to_string(), Look::White),
            _ => (format!("Row {k}"), looks[(k as usize - 1) % looks.len()]),
        };
        stage.show(name, look, body)?;
    }

    stage.step("Stage", "A half round wooden stage in front.");
    let half = border([round(Vec3::ZERO, 9.0, 0.0, PI), straight(at(-9.0, 0.0), at(9.0, 0.0))?]);
    let floor = raise(&mut stage.shapes, &level(0.0), &[half], 2.5)?;
    stage.show("Stage", Look::Wood, floor)
}

/// The back wall from the left front to the right front.
fn run(d: &mut Drawing) -> Result<Vec<u32>> {
    let (side, low, shoulder) = (34.0, -10.0, 25.0);
    let mut curves = vec![line(d, at(-side, low), at(-side, shoulder))?];
    curves.push(arc(d, at(-side, shoulder), at(0.0, 47.0), at(side, shoulder))?);
    curves.push(line(d, at(side, shoulder), at(side, low))?);
    Ok(curves)
}
