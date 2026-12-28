// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A floor drain: a square grate over a pot with an outlet, cut open.

use crate::draw::{at, block, level, raise, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut, join, measure,
    plastic::{Grid, Grille, Opening, grille, openings},
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "floor_drain",
    name: "Floor drain of a shower",
    about: "A steel grate on a drain pot with a sideways outlet pipe. The grate has square holes, every second row \
            moved by half a step, so that no long weak line runs across it and a heel finds no slot.",
    look_at: "The pot is cut open toward you, and the grate floats above it. Change the holes and the bars between \
              them; lower the grate onto the pot with the height.",
    variants: &["square holes, every second row shifted"],
    settings: &[
        Setting::length("side", "Side of a square hole", 8.0, 5.0, 14.0),
        Setting::length("bar", "Width of the bars", 3.0, 2.0, 5.0),
        Setting::length("rim", "Rim without holes", 9.0, 6.0, 20.0),
        Setting::length("lift", "Height of the grate above the pot", 55.0, 0.0, 90.0),
    ],
    build,
};

/// Half the side of the grate and its thickness.
const HALF: f64 = 65.0;
const THICK: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, bar) = (values.number("side")?, values.number("bar")?);
    let (rim, lift) = (values.number("rim")?, values.number("lift")?);

    stage.step("Pot", "A round pot with a flange for the tiles and an outlet pipe to the side, cut open.");
    let shapes = &mut stage.shapes;
    let z = |z: f64| Vec3::Z * z;
    let body = cone(shapes, End { centre: z(-70.0), radius: 56.0 }, End { centre: z(0.0), radius: 56.0 })?;
    let flange = raise(shapes, &level(-6.0), &[rectangle(at(-78.0, -78.0), at(78.0, 78.0))?], 6.0)?;
    let out = |x: f64| Vec3::new(x, 0.0, -48.0);
    let pipe = cone(shapes, End { centre: out(40.0), radius: 20.0 }, End { centre: out(115.0), radius: 20.0 })?;
    let pot = join(shapes, &[&body, &flange, &pipe])?;
    let water = cone(shapes, End { centre: z(-64.0), radius: 50.0 }, End { centre: z(1.0), radius: 50.0 })?;
    let bore = cone(shapes, End { centre: out(30.0), radius: 16.0 }, End { centre: out(116.0), radius: 16.0 })?;
    let half = block(shapes, Vec3::new(-100.0, -100.0, -100.0), Vec3::new(130.0, 0.0, 20.0))?;
    let pot = cut(shapes, &pot, &[&water, &bore, &half])?;
    stage.show("Drain pot", Look::Grey, pot)?;

    stage.step("Grate", format!("A square steel plate of {THICK} mm, floating above the pot."));
    let plane = Frame { origin: Vec3::Z * (lift + THICK), ..Frame::WORLD };
    let outline = rectangle(at(-HALF, -HALF), at(HALF, HALF))?;
    let plate = raise(&mut stage.shapes, &level(lift), std::slice::from_ref(&outline), THICK)?;
    stage.before("Grate without holes", plate.clone())?;
    let before = measure(&stage.shapes, &plate)?.volume;

    stage.step("Holes", format!("Squares of {side} mm with bars of {bar} mm, every second row half a step aside."));
    let step = side + bar;
    let grid = Grid { start: at(0.0, 0.0), step: [step, step], shifted: true, turn: 0.0 };
    let squares = Grille { opening: Opening::Square(side), grid, margin: rim, depth: None };
    let outline = [outline];
    let count = openings(&outline, &squares)?.len() as f64;
    let grate = grille(&mut stage.shapes, &plate, &plane, &outline, &squares)?;
    let removed = before - measure(&stage.shapes, &grate)?.volume;
    stage.note("Holes", count, "");
    stage.proof("Material cut out", removed, "mm³", count * side * side * THICK);
    stage.note("Open share of the grate", count * side * side / (4.0 * HALF * HALF), "");
    stage.show("Grate", Look::Steel, grate)?;
    Ok(())
}
