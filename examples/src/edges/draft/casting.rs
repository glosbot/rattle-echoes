// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast bearing flange with its parting line, and the two halves of the mould that it comes out of.

use super::{Lean, lean};
use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Vec3, cut,
    face::{Around, Slant},
    join, measure, moved, turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "casting",
    name: "Cast bearing flange and its mould",
    about: "A part that is cast in a mould of two halves. The halves meet in one plane, the parting line, and both pull \
            straight away from it, so every wall has to lean towards its own half: one angle above the parting line and \
            another below. The holes get wider away from the line, too.",
    look_at: "The flange floats above, and its widest outline is the parting line. Below it on the left lies the lower half \
              of the mould, on the right the upper half, turned over so that you look into it. Give the two halves \
              different angles.",
    variants: &[
        "two angles on both sides of a parting line",
        "cylinders and cones",
        "with the faces that go on from them",
    ],
    settings: &[
        Setting::angle("upper", "Angle above the parting line", 10.0, 2.0, 14.0),
        Setting::angle("lower", "Angle below the parting line", 5.0, 2.0, 14.0),
        Setting::length("corner", "Radius of the upright corners", 14.0, 8.0, 20.0),
    ],
    build,
};

/// Half the flange: length, width and thickness. The hub and its bore, and how far it stands out on both sides.
const HALF: Vec3 = Vec3::new(48.0, 30.0, 8.0);
const HUB: f64 = 19.0;
const BORE: f64 = 9.0;
const PROUD: f64 = 18.0;
/// Where the two bolt holes lie and how wide they are.
const BOLT: f64 = 35.0;
const SCREW: f64 = 4.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (upper, lower) = (values.angle("upper")?, values.angle("lower")?);
    let corner = values.number("corner")?;

    stage.step("Shape with upright walls", "A flange with a hub on both sides, a bore and two bolt holes.");
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-HALF.x, -HALF.y), at(HALF.x, HALF.y), corner)?;
    let flange = raise(shapes, &level(-HALF.z), &[outline], 2.0 * HALF.z)?;
    let hub = rod(shapes, Vec3::Z * -PROUD, Vec3::Z * PROUD, HUB)?;
    let mut sharp = join(shapes, &[&flange, &hub])?;
    for (x, radius) in [(0.0, BORE), (-BOLT, SCREW), (BOLT, SCREW)] {
        let drill = rod(shapes, Vec3::new(x, 0.0, -30.0), Vec3::new(x, 0.0, 30.0), radius)?;
        sharp = cut(shapes, &sharp, &[&drill])?;
    }
    stage.before("Flange with upright walls", sharp.clone())?;

    stage.step(
        "Draft from the parting line",
        format!(
            "All walls turn around the middle plane: {} degrees above it and {} degrees below.",
            upper.to_degrees().round(),
            lower.to_degrees().round()
        ),
    );
    // The flat faces that look up or down do not lean; the middle of each round wall or side lies between them.
    let walls = |c: Vec3| c.z.abs() < PROUD - 0.5 && (c.z.abs() - HALF.z).abs() > 0.5;
    let middle = level(0.0);
    let slant = Slant::Both([upper, lower]);
    let step = Lean { choose: &walls, pull: Vec3::Z, around: Around::Plane(&middle), slant };
    let part = lean(&mut stage.shapes, &sharp, &step)?;

    // Each half is a tapered plate with a cone on top of it, less the tapered holes. Simpson's rule is exact for them.
    let half = |angle: f64| {
        let slope = angle.tan();
        let plate = |z: f64| {
            let d = z * slope;
            4.0 * (HALF.x - d) * (HALF.y - d) - (4.0 - PI) * (corner - d) * (corner - d)
        };
        let circle = |radius: f64| PI * radius * radius;
        let simpson = |from: f64, to: f64, area: &dyn Fn(f64) -> f64| {
            (to - from) / 6.0 * (area(from) + 4.0 * area((from + to) / 2.0) + area(to))
        };
        let holes = |z: f64| circle(BORE + z * slope);
        let screws = |z: f64| 2.0 * circle(SCREW + z * slope);
        simpson(0.0, HALF.z, &plate) + simpson(HALF.z, PROUD, &|z| circle(HUB - z * slope))
            - simpson(0.0, PROUD, &holes)
            - simpson(0.0, HALF.z, &screws)
    };
    stage.proof("Volume of the casting", measure(&stage.shapes, &part)?.volume, "mm³", half(upper) + half(lower));

    stage.step("Mould", "A block with the flange cut out of it, divided along the parting plane.");
    let shapes = &mut stage.shapes;
    let size = Vec3::new(HALF.x + 12.0, HALF.y + 12.0, PROUD + 7.0);
    let whole = block(shapes, -size, size)?;
    let hollow = cut(shapes, &whole, &[&part])?;
    let above = block(shapes, Vec3::new(-100.0, -100.0, 0.0), Vec3::new(100.0, 100.0, 50.0))?;
    let below = block(shapes, Vec3::new(-100.0, -100.0, -50.0), Vec3::new(100.0, 100.0, 0.0))?;
    let bottom = cut(shapes, &hollow, &[&above])?;
    let top = cut(shapes, &hollow, &[&below])?;

    stage.step(
        "Open the mould",
        "The casting is lifted out. The lower half moves to the left, the upper one to the right and turns over.",
    );
    let above = Matrix { origin: Vec3::new(0.0, 30.0, 58.0), ..Matrix::IDENTITY };
    let part = moved(&mut stage.shapes, &part, &above)?;
    stage.show("Casting", Look::Aluminium, part)?;
    let apart = size.x + 6.0;
    let left = Matrix { origin: Vec3::X * -apart, ..Matrix::IDENTITY };
    let bottom = moved(&mut stage.shapes, &bottom, &left)?;
    stage.show("Lower half of the mould", Look::Green, bottom)?;
    let over = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, PI)?;
    let over = Matrix { origin: over.origin + Vec3::X * apart, ..over };
    let top: Body = moved(&mut stage.shapes, &top, &over)?;
    stage.show("Upper half of the mould", Look::Copper, top)
}
