// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wheelbarrow: a tray of five flat plates with leaning walls, thickened in one step, on its frame.

use super::layers::{Face, free_sides, sheet, wall_volume};
use crate::draw::{line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Result, Vec3, join, measure,
    solid::{PathCorners, Pipe, PipeSection, pipe, torus},
    surface::thicken,
};

pub(super) const EXAMPLE: Example = Example {
    key: "wheelbarrow",
    name: "Wheelbarrow tray",
    about: "The tray of a wheelbarrow is folded from one plate: a floor and four walls that lean outwards, the front \
            one the most. It is drawn as a thin surface, five flat faces with sharp folds, and one step gives it the \
            gauge of the plate.",
    look_at: "The corners of the tray stay sharp inside and outside, up to the rim, where the folds arrive at a \
              slant. The orange line is the rim of the thin surface: see on which side of it the wall grew.",
    variants: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
    settings: &[
        Setting::length("wall", "Thickness of the plate", 2.5, 1.0, 6.0),
        Setting::choice("side", "Where the wall grows", &["outwards", "inwards", "half to each side"]),
        Setting::length("nose", "How far the front wall leans out", 62.0, 30.0, 85.0),
        Setting::length("flare", "How far the side walls lean out", 24.0, 8.0, 40.0),
        Setting::length("depth", "Depth of the tray", 58.0, 35.0, 75.0),
    ],
    build,
};

/// The length and half the width of the floor, its height, and the radius of the frame tubes.
const LONG: f64 = 140.0;
const HALF: f64 = 44.0;
const FLOOR: f64 = 100.0;
const TUBE: f64 = 4.0;
/// Where the axle is, the outer radius of the wheel and the radius of its tyre.
const AXLE: Vec3 = Vec3::new(205.0, 0.0, 40.0);
const WHEEL: f64 = 40.0;
const TYRE: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, nose) = (values.number("wall")?, values.number("nose")?);
    let (flare, depth) = (values.number("flare")?, values.number("depth")?);
    let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
    let low = [at(0.0, -HALF, FLOOR), at(LONG, -HALF, FLOOR), at(LONG, HALF, FLOOR), at(0.0, HALF, FLOOR)];
    let (top, wide) = (FLOOR + depth, HALF + flare);
    let high = [at(-14.0, -wide, top), at(LONG + nose, -wide, top), at(LONG + nose, wide, top), at(-14.0, wide, top)];
    // Counter-clockwise as seen from inside the tray, which is the front of the surface.
    let mut faces: Vec<Face> = vec![low.to_vec()];
    faces.extend((0..4).map(|i| vec![low[(i + 1) % 4], low[i], high[i], high[(i + 1) % 4]]));

    stage.step("Thin tray", "A floor and four leaning walls, sewn to one surface with eight sharp folds.");
    let thin = sheet(&mut stage.shapes, &faces)?;
    stage.before("Thin tray", thin.clone())?;

    let side = values.choice("side")?;
    stage.step("Thicken", format!("A wall of {wall} mm, {side}. The rim goes along the normals of each wall."));
    // Measured from the surface into the tray, which is where its normals point.
    let (tray, under, over) = match side {
        "outwards" => (thicken(&mut stage.shapes, &thin, -wall, false)?, -wall, 0.0),
        "inwards" => (thicken(&mut stage.shapes, &thin, wall, false)?, 0.0, wall),
        _ => (thicken(&mut stage.shapes, &thin, wall / 2.0, true)?, -wall / 2.0, wall / 2.0),
    };
    let volume = measure(&stage.shapes, &tray)?.volume;
    stage.proof("Volume of the tray, and layer by layer by hand", volume, "mm³", wall_volume(&faces, under, over)?);
    stage.show("Tray", Look::Green, tray)?;
    let rim = free_sides(&faces).into_iter().map(|(a, b)| line(a, b)).collect::<Result<Vec<_>>>()?;
    let rim = wires(&mut stage.shapes, &rim, 0.9)?;
    stage.mark("Rim of the thin surface", rim)?;

    stage.step("Frame", "Two bent tubes from the grips to the axle, which carry the tray, and two legs.");
    // The tubes and the parts below them touch each other and the floor, and do not go into each other.
    let under_floor = FLOOR + under - TUBE;
    let mut frame = Vec::new();
    let mut grips = Vec::new();
    for way in [-1.0, 1.0] {
        let y = way * 30.0;
        let grip = at(-92.0, way * 46.0, 112.0);
        let path = [grip, at(-8.0, y, under_floor), at(LONG - 6.0, y, under_floor), at(AXLE.x, way * 17.0, AXLE.z)];
        let pieces = path.windows(2).map(|w| line(w[0], w[1])).collect::<Result<Vec<_>>>()?;
        let tube = Pipe {
            path: &pieces,
            section: PipeSection::Round,
            size: 2.0 * TUBE,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        frame.push(pipe(&mut stage.shapes, &tube)?);
        let out = (grip - path[1]) / (grip - path[1]).length();
        grips.push(rod(&mut stage.shapes, grip, grip + out * 32.0, TUBE + 1.5)?);
        let leg = at(22.0, y, under_floor - TUBE);
        frame.push(rod(&mut stage.shapes, leg, at(12.0, y, 0.0), TUBE)?);
    }
    let brace = 30.0 - TUBE;
    frame.push(rod(&mut stage.shapes, at(16.0, -brace, 40.0), at(16.0, brace, 40.0), 2.5)?);
    stage.show("Frame and legs", Look::Steel, together(&frame)?)?;
    stage.show("Grips", Look::Black, together(&grips)?)?;

    stage.step("Wheel", "A tyre on a disc, and the axle between the ends of the two tubes.");
    let across = Axis { origin: AXLE, direction: Vec3::Y };
    let tyre = torus(&mut stage.shapes, &across, WHEEL - TYRE, TYRE)?;
    stage.show("Tyre", Look::Black, tyre)?;
    let disc = rod(&mut stage.shapes, AXLE - Vec3::Y * 4.0, AXLE + Vec3::Y * 4.0, WHEEL - 2.0 * TYRE)?;
    let ends = Vec3::Y * (17.0 - TUBE);
    let axle = rod(&mut stage.shapes, AXLE - ends, AXLE + ends, 4.0)?;
    let hub = join(&stage.shapes, &[&disc, &axle])?;
    stage.show("Wheel disc and axle", Look::Yellow, hub)
}
