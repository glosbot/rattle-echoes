// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dovetail slide: the three faces on which the carriage glides, as long as the two parts overlap.

use crate::draw::{at, block, circle, level, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec3, contact, cut, measure, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "dovetail",
    name: "Dovetail slide",
    about: "The carriage of a machine slide on its rail. The rail has the slanted shape of a dovetail, so the carriage can \
            only move along it. The operation finds the faces on which the two glide, and with them how much of the slide \
            still carries when the carriage hangs over the end.",
    look_at: "The red surface between rail and carriage is the contact: the flat top without the oil groove, and the two \
              slanted flanks. Move the carriage past the end of the rail and watch the red surface get shorter.",
    variants: &["common part of their faces, as a surface"],
    settings: &[
        Setting::length("position", "Carriage moved toward the front", 56.0, 0.0, 70.0),
        Setting::angle("angle", "Slope of the flanks", 60.0, 50.0, 70.0),
        Setting::length("groove", "Width of the oil groove", 6.0, 3.0, 12.0),
        Setting::length("lift", "Distance that the parts are pulled apart", 34.0, 24.0, 44.0),
    ],
    build,
};

/// Half the length of rail and carriage.
const RAIL: f64 = 80.0;
const CARRIAGE: f64 = 36.0;
/// The top of the bed, the height of the dovetail and its width at the top.
const BED: f64 = 10.0;
const HEIGHT: f64 = 14.0;
const TOP: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (position, angle) = (values.number("position")?, values.angle("angle")?);
    let (groove, lift) = (values.number("groove")?, values.number("lift")?);
    let foot = TOP / 2.0 - HEIGHT / angle.tan();

    stage.step("Rail", "A bed with a dovetail on it, wider at the top than at the bottom, and an oil groove along it.");
    let bed = block(&mut stage.shapes, Vec3::new(-46.0, -RAIL, 0.0), Vec3::new(46.0, RAIL, BED))?;
    let tail = [at(-foot, BED - 1.0), at(foot, BED - 1.0), at(foot, BED), at(TOP / 2.0, BED + HEIGHT)];
    let tail = [tail[0], tail[1], tail[2], tail[3], at(-TOP / 2.0, BED + HEIGHT), at(-foot, BED)];
    let tail = prism(stage, &tail, -RAIL, RAIL)?;
    let rail = echoes_kernel::join(&stage.shapes, &[&bed, &tail])?;
    let low = BED + HEIGHT - 2.0;
    let channel = block(
        &mut stage.shapes,
        Vec3::new(-groove / 2.0, -RAIL - 1.0, low),
        Vec3::new(groove / 2.0, RAIL + 1.0, low + 3.0),
    )?;
    let rail = cut(&stage.shapes, &rail, &[&channel])?;
    stage.show("Rail", Look::Steel, rail.clone())?;

    stage.step("Carriage", "A block with the matching slot, and four threaded holes for what it has to carry.");
    let carriage = carriage(stage, foot, -position)?;
    stage.before("Carriage on the rail", carriage.clone())?;

    stage.step(
        "Where they touch",
        "The faces that the two share, as a surface. Where the rail ends, so does the contact.",
    );
    let glides = contact(&stage.shapes, &carriage, &rail)?;
    let overlap = (CARRIAGE - position).min(RAIL) - (-CARRIAGE - position).max(-RAIL);
    // The carriage runs 1 mm above the bed, so the lowest millimetre of each flank stays free
    let flank = (HEIGHT - 1.0) / angle.sin();
    let area = measure(&stage.shapes, &glides)?.area;
    stage.proof("Area that glides", area, "mm²", overlap * (TOP - groove + 2.0 * flank));
    stage.note("Length that still carries", overlap, "mm");

    stage.step(
        "Pull them apart",
        "The contact goes up a little and the carriage much higher, so that nothing hides it.",
    );
    let up = |height: f64| Matrix { origin: Vec3::Z * height, ..Matrix::IDENTITY };
    let patch = moved(&mut stage.shapes, &glides, &up(lift))?;
    stage.show("Contact surface", Look::Red, patch)?;
    let raised = moved(&mut stage.shapes, &carriage, &up(2.8 * lift))?;
    stage.show("Carriage", Look::Blue, raised)
}

/// An outline in x and z, pushed along the y axis from one place to another.
fn prism(stage: &mut Stage, corners: &[Vec3], from: f64, to: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::Y * to, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outline = polygon(corners)?;
    raise(&mut stage.shapes, &place, &[outline], to - from)
}

/// The carriage with its middle at this place along the rail.
fn carriage(stage: &mut Stage, foot: f64, place: f64) -> Result<Body> {
    let top = BED + HEIGHT + 16.0;
    let body = block(
        &mut stage.shapes,
        Vec3::new(-42.0, place - CARRIAGE, BED + 1.0),
        Vec3::new(42.0, place + CARRIAGE, top),
    )?;
    // The slot goes on below the block with the same slope, so that no thin edge is left
    let lower = foot - (TOP / 2.0 - foot) / HEIGHT * 2.0;
    let slot = [at(-lower, BED - 2.0), at(lower, BED - 2.0), at(TOP / 2.0, BED + HEIGHT), at(-TOP / 2.0, BED + HEIGHT)];
    let mut tools = vec![prism(stage, &slot, place - CARRIAGE - 1.0, place + CARRIAGE + 1.0)?];
    for (x, y) in [(-31.0, -22.0), (31.0, -22.0), (31.0, 22.0), (-31.0, 22.0)] {
        let drill = [circle(at(x, place + y), 3.3)];
        tools.push(raise(&mut stage.shapes, &level(top - 10.0), &drill, 11.0)?);
    }
    cut(&stage.shapes, &body, &tools.iter().collect::<Vec<_>>())
}
