// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scoop for flour or grain: a lofted flange between two open U outlines, a wide low mouth and a narrow high back.

use super::pattern::{flat, solid};
use crate::draw::{arc, at, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Allowance, LoftStyle, LoftedFlange, Rule};
use echoes_kernel::sketch::Border;
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, solid::sphere};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "grain_scoop",
    name: "Grain scoop",
    about: "The shovel of a scoop for flour or grain is one sheet between two open outlines: a U with low sides at the \
            mouth and a narrower one with high sides at the back. It is rolled smooth, or folded on a press brake.",
    look_at: "The two outlines stand upright at the mouth and at the end wall, and everything between them is the \
              lofted sheet. Switch from rolled to folded, change the number of folds, and compare the flat patterns.",
    variants: &["bent or folded in facets"],
    settings: &[
        Setting::choice("style", "How the round bottom is made", &["rolled", "folded"]),
        Setting::count("folds", "Facets in each quarter when folded", 3, 2, 6),
        Setting::length("mouth", "Radius of the bottom at the mouth", 48.0, 40.0, 60.0),
        Setting::length("back", "Height of the sides at the back", 34.0, 20.0, 45.0),
        Setting::length("length", "Length of the shovel", 170.0, 130.0, 220.0),
    ],
    build,
};

const T: f64 = 1.5;
/// The radius of the bottom at the back, and the height of the sides above its middle at the mouth.
const REAR: f64 = 36.0;
const LOW: f64 = 2.0;

/// A U: down the left side, round the bottom and up the right side. Its middle is at the origin.
fn outline(radius: f64, side: f64) -> Result<Border> {
    Ok(border([
        line(at(-radius, side), at(-radius, 0.0))?,
        arc(Vec3::ZERO, radius, PI, TAU),
        line(at(radius, 0.0), at(radius, side))?,
    ]))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (mouth, back) = (values.number("mouth")?, values.number("back")?);
    let (length, folds) = (values.number("length")?, values.count("folds")?);
    let rule = Rule { allowance: Allowance::K(0.5), ..Rule::new(T) };
    let style = match values.choice("style")? {
        "folded" => LoftStyle::Facets(FRAC_PI_2 / f64::from(folds)),
        _ => LoftStyle::Bent,
    };
    // The outlines lie in upright planes and follow each other from the mouth at the front right to the back
    let (sin, cos) = 0.75_f64.sin_cos();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::new(-sin, -cos, 0.0), y: Vec3::Z, z: Vec3::new(-cos, sin, 0.0) };

    stage.step("Outlines", "A wide, low U at the mouth and a narrower, high one at the back.");
    let flange =
        LoftedFlange { place, style, ..LoftedFlange::new(&rule, outline(mouth, LOW)?, outline(REAR, back)?, length) };

    stage.step("Shovel", "One sheet of 1.5 mm lies outside of the two outlines.");
    let volume = solid(stage, &flange, "Shovel", Look::Aluminium)?;

    stage.step("End wall", "A flat piece with the outline of the back closes the shovel.");
    let outer = [
        line(at(-REAR - T, back), at(-REAR - T, 0.0))?,
        arc(Vec3::ZERO, REAR + T, PI, TAU),
        line(at(REAR + T, 0.0), at(REAR + T, back))?,
        line(at(REAR + T, back), at(-REAR - T, back))?,
    ];
    let end = Frame { origin: place.z * length, ..place };
    let wall = raise(&mut stage.shapes, &end, &[border(outer)], 3.0)?;
    stage.show("End wall", Look::Steel, wall)?;

    stage.step("Handle", "A ferrule and a turned wooden grip on the end wall.");
    let along = |x: f64| place.point(Vec3::new(0.0, -4.0, length + x));
    let ferrule = rod(&mut stage.shapes, along(3.0), along(22.0), 14.0)?;
    stage.show("Ferrule", Look::Brass, ferrule)?;
    let grip = rod(&mut stage.shapes, along(22.0), along(125.0), 12.5)?;
    stage.show("Grip", Look::Wood, grip)?;
    let knob = sphere(&mut stage.shapes, along(125.0 + 12.0), 15.0)?;
    stage.show("Knob", Look::Wood, knob)?;

    stage.step("Grain", "A heap of grain shows that it holds something.");
    let heap = heap(&mut stage.shapes, &place, [mouth, REAR], length)?;
    stage.show("Grain", Look::Yellow, heap)?;

    stage.step(
        "Flat pattern",
        "The shovel unrolled: the blank with its folds, or with the lines where the roller works.",
    );
    let corner = Vec3::new(-length - 40.0, -mouth - 270.0, -mouth - T);
    let area = flat(stage, &flange, corner, "Flat pattern", style == LoftStyle::Bent)?;
    stage.proof("Volume of the shovel", volume, "mm³", area * T);
    Ok(())
}

/// Balls in layers, highest at the back, inside of the bottom that narrows from the mouth to the back.
fn heap(shapes: &mut Shapes, place: &Frame, radii: [f64; 2], length: f64) -> Result<Body> {
    let (size, pitch) = (6.0, 12.6);
    let mut balls = Vec::new();
    for row in 0..16 {
        let along = length - 8.0 - pitch * f64::from(row);
        let bottom = radii[0] + (radii[1] - radii[0]) * along / length;
        // Also inside of the facets of a folded bottom
        let room = bottom * (PI / 8.0).cos() - size - 0.3;
        for layer in 0..5 {
            let z = -room + pitch * f64::from(layer);
            for column in -4..=4 {
                // Every other layer lies between the balls below it
                let y = pitch * (f64::from(column) + 0.5 * f64::from(layer % 2));
                let low = y * y + z * z <= room * room;
                // The heap slopes down towards the mouth
                if low && z < -34.0 + 0.4 * (along - 0.3 * length) && y * y + z.min(0.0).powi(2) <= room * room {
                    balls.push(sphere(shapes, place.point(Vec3::new(y, z, along)), size)?);
                }
            }
        }
    }
    together(&balls)
}
