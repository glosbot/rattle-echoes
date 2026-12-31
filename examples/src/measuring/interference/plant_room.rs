// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clash check for the pipes of a building: every pair of parts is asked, and each clash is shown in red.

use super::{missing, shared, volume};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, join, measure,
    measures::{ClashKind, ClashOptions, clashes},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "plant_room",
    name: "Pipes that clash in a building",
    about: "The corner of a cellar, one to twenty: water pipes, a drain, an air duct and a steel beam under the ceiling, each \
            drawn by somebody else. Before they are built, the operation takes them two by two and asks for their common \
            room. Whatever is red has to be drawn anew. The whole list can also be asked at once, and then it names the \
            pairs that come too near as well.",
    look_at: "All parts are clear, so that the red clashes shine through. Move the drain, the duct or the riser until \
              nothing is red any more.",
    variants: &["common room of two solids, with its volume", "clashes of a whole assembly"],
    settings: &[
        Setting::length("drain", "Height of the drain", 84.0, 60.0, 100.0),
        Setting::length("riser", "Riser, from the wall", 34.0, 20.0, 60.0),
        Setting::length("duct", "Depth of the air duct", 26.0, 16.0, 40.0),
        Setting::length("pipe", "Thickness of the water pipes", 12.0, 8.0, 16.0),
    ],
    build,
};

/// Parts nearer to each other than this leave no room for a hand or for insulation, in mm.
const NEAR: f64 = 10.0;
/// The cellar: length, depth and height.
const ROOM: Vec3 = Vec3::new(200.0, 120.0, 140.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (drain, riser) = (values.number("drain")?, values.number("riser")?);
    let (deep, wide) = (values.number("duct")?, values.number("pipe")?);

    stage.step("Cellar", "A floor and two walls, 200 x 120 x 140 mm.");
    let shapes = &mut stage.shapes;
    let floor = block(shapes, Vec3::new(-6.0, -ROOM.y, -6.0), Vec3::new(ROOM.x, 6.0, 0.0))?;
    let back = block(shapes, Vec3::new(-6.0, 0.0, 0.0), Vec3::new(ROOM.x, 6.0, ROOM.z))?;
    let side = block(shapes, Vec3::new(-6.0, -ROOM.y, 0.0), Vec3::new(0.0, 0.0, ROOM.z))?;
    let room = join(shapes, &[&floor, &back, &side])?;
    stage.show("Cellar", Look::White, room)?;

    stage.step("Parts from different drawings", "Two water pipes, a riser, a drain, an air duct and a beam.");
    let shapes = &mut stage.shapes;
    let r = wide / 2.0;
    let along = |y: f64, z: f64| [Vec3::new(1.0, y, z), Vec3::new(ROOM.x, y, z)];
    let [from, to] = along(-riser, 40.0);
    let cold = rod(shapes, from, to, r)?;
    let [from, to] = along(-riser, 62.0);
    let warm = rod(shapes, from, to, r)?;
    let up = rod(shapes, Vec3::new(150.0, -riser, 1.0), Vec3::new(150.0, -riser, ROOM.z), r)?;
    let away = rod(shapes, Vec3::new(62.0, -ROOM.y, drain), Vec3::new(62.0, -1.0, drain), 13.0)?;
    let duct = block(shapes, Vec3::new(1.0, -80.0, 118.0 - deep), Vec3::new(ROOM.x, -46.0, 118.0))?;
    let [low, web, high] =
        [(20.0, 100.0, 104.0), (4.0, 104.0, 132.0), (20.0, 132.0, 136.0)].map(|(wide, low, high)| {
            block(shapes, Vec3::new(105.0 - wide / 2.0, -ROOM.y, low), Vec3::new(105.0 + wide / 2.0, -1.0, high))
        });
    let beam = join(shapes, &[&low?, &web?, &high?])?;
    let parts: [(&str, Look, Body); 6] = [
        ("Cold water", Look::Clear, cold),
        ("Warm water", Look::Clear, warm),
        ("Riser", Look::Clear, up),
        ("Drain", Look::Clear, away),
        ("Air duct", Look::Clear, duct),
        ("Beam", Look::Clear, beam),
    ];

    stage.step("Ask every pair", "Six parts are fifteen pairs. Each answer is a body with its volume, or nothing.");
    let (mut rooms, mut total, mut expected) = (Vec::new(), 0.0, 0.0);
    for (number, (name, _, one)) in parts.iter().enumerate() {
        for (other, _, two) in &parts[..number] {
            let Some(room) = shared(&stage.shapes, one, two)? else { continue };
            let size = volume(&stage.shapes, Some(&room))?;
            if (*name, *other) == ("Riser", "Cold water") {
                // Two equal round bars that cross at a right angle share 16/3 of their radius cubed (Archimedes).
                stage.proof("Riser in the cold water pipe", size, "mm³", 16.0 / 3.0 * r.powi(3));
            }
            total += size;
            expected += missing(&stage.shapes, one, two)?;
            rooms.push((format!("{name} in {}", other.to_lowercase()), room));
        }
    }
    stage.note("Clashes", rooms.len() as f64, "");
    stage.proof("All common rooms, beside what is lost when the pairs are joined", total, "mm³", expected);

    let (list, options) =
        (parts.iter().map(|part| (&part.2, Matrix::IDENTITY)), ClashOptions { clearance: NEAR, touching: false });
    let (mut at_once, mut near) = (0.0, 0);
    for clash in clashes(&stage.shapes, &list.collect::<Vec<_>>(), options)? {
        match clash.kind {
            ClashKind::Overlap { volume, .. } => at_once += volume,
            _ => near += 1,
        }
    }
    stage.proof("The same rooms when the whole list is asked at once", at_once, "mm³", total);
    stage.note("Pairs that do not clash but are nearer than 10 mm", f64::from(near), "");
    let water = measure(&stage.shapes, &parts[0].2)?.volume;
    stage.proof("Volume of a water pipe", water, "mm³", PI * r * r * (ROOM.x - 1.0));

    stage.step("Show the clashes", "The parts as clear glass, and in red whatever two of them want for themselves.");
    for (name, look, body) in parts {
        stage.show(name, look, body)?;
    }
    for (name, room) in rooms {
        stage.show(name, Look::Red, room)?;
    }
    Ok(())
}
