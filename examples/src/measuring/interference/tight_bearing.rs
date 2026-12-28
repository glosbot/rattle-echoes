// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A shaft that is too thick for its bearing: the material that is in the way is shown in red.

use super::{missing, shared, volume};
use crate::draw::{arc, at, block, border, circle, line, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Error, Frame, Matrix, Result, Vec3, cut, join, moved, turn};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "tight_bearing",
    name: "Shaft that is too thick for its bearing",
    about: "A bearing block with a brass bush, and the shaft that shall turn in it. The bush has a hole of 30 mm. The \
            operation asks whether the shaft and the bush want to be in the same place, and gives the room that both \
            take: a thin tube when the shaft is too thick, two crescents when it only stands askew.",
    look_at: "The shaft is drawn beside its place, and the bearing is cut open. Red is the material that is in the way. Make \
              the shaft thinner than 30 mm and it is gone; then tilt the shaft and it comes back at both ends.",
    variants: &["common room of two solids, with its volume"],
    settings: &[
        Setting::length("shaft", "Diameter of the shaft", 32.0, 27.0, 34.0),
        Setting::angle("tilt", "Shaft askew by", 0.0, 0.0, 8.0),
        Setting::length("aside", "Shaft drawn beside its place by", 95.0, 80.0, 120.0),
    ],
    build,
};

/// The hole of the bush, its outer radius, and its length.
const HOLE: f64 = 15.0;
const BUSH: f64 = 21.0;
const LONG: f64 = 50.0;
/// The height of the axis, and the radius of the block around it.
const HIGH: f64 = 42.0;
const BLOCK: f64 = 32.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thick, tilt) = (values.number("shaft")?, values.angle("tilt")?);
    let middle = Vec3::Z * HIGH;

    stage.step(
        "Bearing",
        "A block on a foot with two screw holes, and in it a bush of brass, 50 mm long, for a shaft of 30 mm.",
    );
    let across = Frame::new(middle - Vec3::X * 21.0, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
    let outline = border([
        line(at(BLOCK, 12.0 - HIGH), at(BLOCK, 0.0))?,
        arc(at(0.0, 0.0), BLOCK, 0.0, PI),
        line(at(-BLOCK, 0.0), at(-BLOCK, 12.0 - HIGH))?,
        line(at(-BLOCK, 12.0 - HIGH), at(BLOCK, 12.0 - HIGH))?,
    ]);
    let head = raise(&mut stage.shapes, &across, &[outline, round_hole(Vec3::ZERO, BUSH)], 42.0)?;
    let foot = block(&mut stage.shapes, Vec3::new(-21.0, -62.0, 0.0), Vec3::new(21.0, 62.0, 12.0))?;
    let holes = [-48.0, 48.0].map(|y| rod(&mut stage.shapes, Vec3::new(0.0, y, -1.0), Vec3::new(0.0, y, 13.0), 6.0));
    let holes = holes.into_iter().collect::<Result<Vec<_>>>()?;
    let foot = cut(&stage.shapes, &foot, &holes.iter().collect::<Vec<_>>())?;
    let housing = join(&stage.shapes, &[&head, &foot])?;
    let across = Frame { origin: middle - Vec3::X * (LONG / 2.0), ..across };
    let ring = [circle(Vec3::ZERO, BUSH), round_hole(Vec3::ZERO, HOLE)];
    let bush = raise(&mut stage.shapes, &across, &ring, LONG)?;

    stage.step("Shaft", format!("A shaft of {thick} mm with two thinner ends, as it shall lie in the bearing."));
    let far = Vec3::X * 65.0;
    let bar = rod(&mut stage.shapes, middle - far, middle + far, thick / 2.0)?;
    let ends = [-1.0, 1.0]
        .map(|side| rod(&mut stage.shapes, middle + far * (side * 0.9), middle + Vec3::X * (side * 85.0), 9.0));
    let ends = ends.into_iter().collect::<Result<Vec<_>>>()?;
    let shaft = join(&stage.shapes, &[&bar, &ends[0], &ends[1]])?;
    let askew = turn(&Axis { origin: middle, direction: -Vec3::Y }, tilt)?;
    let shaft = moved(&mut stage.shapes, &shaft, &askew)?;
    stage.tool("Shaft in its place", shaft.clone())?;

    stage.step("Do they overlap?", "The question goes to the shaft and the bush. The answer is a body, or nothing.");
    let room = shared(&stage.shapes, &shaft, &bush)?;
    let found = volume(&stage.shapes, room.as_ref())?;
    stage.proof(
        "Common room, beside what is lost when both are joined",
        found,
        "mm³",
        missing(&stage.shapes, &shaft, &bush)?,
    );
    if tilt == 0.0 {
        let ring = PI * ((thick / 2.0).powi(2) - HOLE * HOLE) * LONG;
        stage.proof("Common room of a straight shaft, as a tube", found, "mm³", ring.max(0.0));
    }

    stage.step(
        "Show it",
        "The front half of the bearing is cut away. What is in the way stays whole, and the shaft lies in front.",
    );
    let front = block(&mut stage.shapes, Vec3::new(-60.0, -70.0, -1.0), Vec3::new(60.0, 0.0, 100.0))?;
    let housing = cut(&stage.shapes, &housing, &[&front])?;
    let bush = cut(&stage.shapes, &bush, &[&front])?;
    stage.show("Bearing block, cut open", Look::Blue, housing)?;
    stage.show("Bush, cut open", Look::Brass, bush)?;
    let aside = Matrix { origin: Vec3::new(0.0, -values.number("aside")?, -14.0), ..Matrix::IDENTITY };
    let shaft = moved(&mut stage.shapes, &shaft, &aside)?;
    stage.show("Shaft beside its place", Look::Steel, shaft)?;
    let feet = [-50.0, 50.0].map(|x| {
        let low = Vec3::new(x - 5.0, aside.origin.y - 14.0, 0.0);
        let under = HIGH - 14.0 - thick / 2.0 / tilt.cos() + (x - 5.0).min(-x - 5.0) * tilt.tan();
        let high = low + Vec3::new(10.0, 28.0, under - 0.5);
        block(&mut stage.shapes, low, high)
    });
    let feet = feet.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Rests for the shaft", Look::Wood, together(&feet)?)?;
    if let Some(room) = room {
        stage.show("In the way", Look::Red, room)?;
    }
    Ok(())
}
