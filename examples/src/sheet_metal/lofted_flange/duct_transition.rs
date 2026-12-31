// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A transition piece of an air duct, from a square mouth to a round pipe, folded in facets on a press brake.

use super::pattern::{flat, solid};
use crate::draw::{arc, at, border, circle, level, raise, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::curve::Segment;
use echoes_kernel::sheet_metal::{Allowance, LoftStyle, LoftedFlange, Rule};
use echoes_kernel::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "duct_transition",
    name: "Square to round duct transition",
    about: "The piece of a ventilation duct that leads from a square opening into a round pipe. It is one sheet: flat \
            triangles between narrow facets, each crease one stroke of the press brake, and one seam down the front.",
    look_at: "Follow the creases from the corners of the square to the circle, then find the same lines on the flat \
              pattern beside the duct. Change the number of folds, the height and the diameter, and open the seam or \
              close it for welding.",
    variants: &["bent or folded in facets"],
    settings: &[
        Setting::count("folds", "Facets in each corner", 4, 3, 8),
        Setting::length("height", "Height of the transition", 190.0, 120.0, 280.0),
        Setting::length("diameter", "Diameter of the round pipe", 160.0, 100.0, 220.0),
        Setting::length("seam", "Width of the open seam", 1.5, 0.0, 8.0),
    ],
    build,
};

/// Half the side of the square and the radius of its corners.
const HALF: f64 = 130.0;
const CORNER: f64 = 12.0;
const T: f64 = 1.5;
/// How far the frame and the ring reach beyond the duct.
const RIM: f64 = 26.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (folds, height) = (values.count("folds")?, values.number("height")?);
    let (radius, seam) = (values.number("diameter")? / 2.0, values.number("seam")?);
    // With K at a half the neutral layer is the middle of the sheet, so that area times thickness is the volume
    let rule = Rule { allowance: Allowance::K(0.5), ..Rule::new(T) };

    stage.step("Outlines", "A square of 260 mm with round corners below, and the circle of the pipe above it.");
    let square = rounded_rectangle(at(-HALF, -HALF), at(HALF, HALF), CORNER)?;
    // Both begin in the middle of the front, where the seam will be
    let mut lower = square[1..].to_vec();
    let (first, rest) = halves(&square[0].1);
    lower.insert(0, (100, rest));
    lower.push((101, first));
    let upper = border([arc(Vec3::ZERO, radius, -FRAC_PI_2, TAU - FRAC_PI_2)]);
    let flange = LoftedFlange {
        style: LoftStyle::Facets(FRAC_PI_2 / f64::from(folds)),
        gap: seam,
        ..LoftedFlange::new(&rule, lower, upper.clone(), height)
    };

    stage.step(
        "Lofted flange",
        "One sheet of 1.5 mm lies outside of the two outlines, folded in facets; the seam in the middle of the front stays \
         open by the width that is set.",
    );
    let volume = solid(stage, &flange, "Transition", Look::Steel)?;

    stage.step("Frame", "A flat frame with eight holes under the square end joins it to the duct below.");
    let big = HALF + RIM;
    let mut borders = vec![rounded_rectangle(at(-big, -big), at(big, big), 16.0)?];
    let mut inner = square;
    inner.reverse();
    inner.iter_mut().for_each(|(_, piece)| *piece = piece.reversed());
    borders.push(inner);
    let edge = HALF + RIM / 2.0 + 2.0;
    for (x, y) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)]
    {
        borders.push(round_hole(at(x * edge, y * edge), 5.0));
    }
    let base = raise(&mut stage.shapes, &level(-4.0), &borders, 4.0)?;
    stage.show("Frame", Look::Black, base)?;

    stage.step("Collar and pipe", "A ring covers the upper end, and the round pipe goes on above it: a rolled loft.");
    let ring = [circle(Vec3::ZERO, radius + RIM), round_hole(Vec3::ZERO, radius)];
    let ring = raise(&mut stage.shapes, &level(height), &ring, 4.0)?;
    stage.show("Collar", Look::Black, ring)?;
    let pipe =
        LoftedFlange { place: level(height + 4.0), gap: 0.0, ..LoftedFlange::new(&rule, upper.clone(), upper, 70.0) };
    solid(stage, &pipe, "Pipe", Look::Aluminium)?;

    stage.step(
        "Flat pattern",
        "What is cut from the raw sheet, with one line for every fold. Its area times the thickness is the volume of the \
         folded piece, since the neutral layer is taken in the middle.",
    );
    let corner = Vec3::new(big + 60.0, -HALF - RIM, -4.0);
    let area = flat(stage, &flange, corner, "Flat pattern", false)?;
    stage.proof("Volume of the folded transition", volume, "mm³", area * T);
    stage.note("Creases to fold", flange.flat_pattern()?.lines.len() as f64, "");
    let wall = 2.0 * PI * (radius + T / 2.0) * T * 70.0;
    stage.proof("Volume of the pipe", volume_of(stage, "Pipe")?, "mm³", wall);
    Ok(())
}

fn volume_of(stage: &Stage, name: &str) -> Result<f64> {
    let part = stage.parts().iter().find(|part| part.name == name);
    let part = part.ok_or_else(|| echoes_kernel::Error::argument("no such part"))?;
    Ok(echoes_kernel::measure(&stage.shapes, &part.body)?.volume)
}

/// A side of the square cut in its middle: the piece up to there and the one from there on.
fn halves(side: &Segment) -> (Segment, Segment) {
    let middle = (side.start + side.end) / 2.0;
    let mut first = side.clone();
    let mut rest = side.clone();
    first.end = middle;
    rest.start = middle;
    (first, rest)
}
