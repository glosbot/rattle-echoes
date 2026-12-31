// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An extractor hood over a cooker: a smooth lofted flange from a wide rectangle to a round pipe near the wall.

use super::pattern::{flat, solid};
use crate::draw::{arc, at, block, border, circle, level, raise, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::curve::Segment;
use echoes_kernel::sheet_metal::{Allowance, LoftedFlange, Rule};
use echoes_kernel::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "cooker_hood",
    name: "Extractor hood",
    about: "The canopy of an extractor hood is one rolled sheet: it leads from a wide rectangle with round corners to a \
            round pipe that sits near the wall, so the front is shallow and the back is steep. A straight rim below and \
            the pipe above are lofted flanges too.",
    look_at: "The corners of the canopy are parts of slanted cones that run out into flat walls, and the flat pattern \
              beside the cooker shows where the roller works. Move the pipe towards the wall, change the height and the \
              diameter, and open the seam at the front.",
    variants: &["bent or folded in facets"],
    settings: &[
        Setting::length("offset", "How far the pipe sits behind the middle", 90.0, 0.0, 130.0),
        Setting::length("height", "Height of the canopy", 240.0, 160.0, 320.0),
        Setting::length("diameter", "Diameter of the pipe", 160.0, 120.0, 180.0),
        Setting::length("seam", "Width of the open seam", 2.0, 0.0, 8.0),
    ],
    build,
};

/// Half the width and half the depth of the canopy, and the radius of its corners.
const WIDE: f64 = 300.0;
const DEEP: f64 = 225.0;
const CORNER: f64 = 40.0;
const T: f64 = 1.5;
const RIM: f64 = 50.0;
/// Where the pipe ends, and how far below the rim the cooker lies.
const TOP: f64 = 560.0;
const BELOW: f64 = 380.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (offset, height) = (values.number("offset")?, values.number("height")?);
    let (radius, seam) = (values.number("diameter")? / 2.0, values.number("seam")?);
    let rule = Rule { allowance: Allowance::K(0.5), ..Rule::new(T) };

    stage.step("Outlines", "A rectangle of 600 x 450 mm with round corners, and above it the circle of the pipe.");
    let lower = canopy_outline()?;
    let upper = border([arc(at(0.0, offset), radius, -FRAC_PI_2, TAU - FRAC_PI_2)]);

    stage.step(
        "Canopy",
        "One sheet of 1.5 mm rolled between the two outlines, with the seam in the middle of the front.",
    );
    let canopy = LoftedFlange { gap: seam, ..LoftedFlange::new(&rule, lower.clone(), upper.clone(), height) };
    let volume = solid(stage, &canopy, "Canopy", Look::Steel)?;

    stage.step(
        "Rim and pipe",
        "Between two equal outlines the sheet runs straight up: the rim below and the pipe above.",
    );
    let rim = LoftedFlange { place: level(-RIM), gap: 0.0, ..LoftedFlange::new(&rule, lower.clone(), lower, RIM) };
    solid(stage, &rim, "Rim", Look::Black)?;
    let pipe =
        LoftedFlange { place: level(height), gap: 0.0, ..LoftedFlange::new(&rule, upper.clone(), upper, TOP - height) };
    solid(stage, &pipe, "Pipe", Look::Aluminium)?;

    stage.step("Kitchen", "The wall behind, and below the hood a worktop with a glass cooker and a pot.");
    kitchen(stage)?;

    stage.step(
        "Flat pattern",
        "The canopy unrolled, with the lines where each rolled part begins and ends. With the neutral layer in the \
         middle its area times the thickness is the volume of the rolled sheet.",
    );
    let corner = Vec3::new(WIDE + 110.0, -DEEP - 120.0, -RIM - BELOW);
    let area = flat(stage, &canopy, corner, "Flat pattern", true)?;
    stage.proof("Volume of the canopy", volume, "mm³", area * T);
    Ok(())
}

/// The rectangle with round corners, beginning in the middle of its front side.
fn canopy_outline() -> Result<echoes_kernel::sketch::Border> {
    let whole = rounded_rectangle(at(-WIDE, -DEEP), at(WIDE, DEEP), CORNER)?;
    let mut sides: Vec<Segment> = whole.iter().map(|(_, piece)| piece.clone()).collect();
    let front = sides.remove(0);
    let middle = (front.start + front.end) / 2.0;
    sides.insert(0, Segment { start: middle, ..front.clone() });
    sides.push(Segment { end: middle, ..front });
    Ok(border(sides))
}

fn kitchen(stage: &mut Stage) -> Result<()> {
    let floor = -RIM - BELOW;
    let back = DEEP + T + 0.5;
    let tiles =
        block(&mut stage.shapes, Vec3::new(-WIDE - 30.0, back, floor), Vec3::new(WIDE + 30.0, back + 20.0, 110.0))?;
    stage.show("Wall", Look::White, tiles)?;
    let top = block(
        &mut stage.shapes,
        Vec3::new(-WIDE - 30.0, -DEEP - 30.0, floor - 40.0),
        Vec3::new(WIDE + 30.0, back + 20.0, floor),
    )?;
    stage.show("Worktop", Look::Wood, top)?;
    let glass = [rounded_rectangle(at(-270.0, -200.0), at(270.0, 190.0), 12.0)?];
    let glass = raise(&mut stage.shapes, &level(floor), &glass, 6.0)?;
    stage.show("Cooker", Look::Black, glass)?;
    let zones = [(-140.0, -90.0, 85.0), (140.0, -90.0, 65.0), (-140.0, 90.0, 65.0), (140.0, 90.0, 85.0)];
    for (number, (x, y, r)) in zones.into_iter().enumerate() {
        let ring = [circle(at(x, y), r), round_hole(at(x, y), r - 9.0)];
        let ring = raise(&mut stage.shapes, &level(floor + 6.0), &ring, 1.0)?;
        stage.show(format!("Ring {}", number + 1), Look::Red, ring)?;
    }
    let (x, y) = (-140.0, -90.0);
    let wall = [circle(at(x, y), 80.0), round_hole(at(x, y), 77.0)];
    let wall = raise(&mut stage.shapes, &level(floor + 10.0), &wall, 110.0)?;
    stage.show("Pot", Look::Aluminium, wall)?;
    let bottom = raise(&mut stage.shapes, &level(floor + 7.0), &[circle(at(x, y), 80.0)], 3.0)?;
    stage.show("Bottom of the pot", Look::Aluminium, bottom)
}
