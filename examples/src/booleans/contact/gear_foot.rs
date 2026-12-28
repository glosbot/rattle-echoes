// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gearbox foot bolted to its base: the two touch only beside the bolt holes and the oil groove.

use crate::draw::{at, block, circle, level, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Vec3, contact, cut, join, measure, moved};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gear_foot",
    name: "Gearbox foot on its base",
    about: "The flange of a small gearbox stands on a thick base plate. The plate has an oil groove and threaded holes, the \
            flange has wider holes for the screws. The operation finds the part of the two faces that really touch: that is \
            the area that carries the box and keeps the oil in.",
    look_at: "The parts are pulled apart. The red surface in the middle is the contact: it has holes where the screws go and \
              a ring missing where the groove is. Change the groove width or the holes and see the red area change.",
    variants: &["common part of their faces, as a surface"],
    settings: &[
        Setting::length("width", "Width of the flange", 90.0, 80.0, 104.0),
        Setting::length("groove", "Width of the oil groove", 5.0, 2.0, 8.0),
        Setting::length("hole", "Diameter of the screw holes in the flange", 9.0, 7.0, 11.0),
        Setting::length("lift", "Distance that the parts are pulled apart", 46.0, 30.0, 60.0),
    ],
    build,
};

/// Depth of the flange, the height of the base plate, and how much is cut off each corner of the flange.
const DEPTH: f64 = 64.0;
const PLATE: f64 = 14.0;
const CUT: f64 = 8.0;
/// The middle radius of the oil groove and the radius of the threaded holes.
const RING: f64 = 21.0;
const TAP: f64 = 3.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, groove) = (values.number("width")?, values.number("groove")?);
    let (hole, lift) = (values.number("hole")? / 2.0, values.number("lift")?);
    let screws = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| at(x * (width / 2.0 - 9.0), y * (DEPTH / 2.0 - 9.0)));

    stage.step("Base plate", "A thick plate with four threaded holes and a round oil groove in its top face.");
    let base = plate(stage, &screws, groove)?;
    stage.show("Base plate", Look::Steel, base.clone())?;

    stage.step("Gearbox foot", "The flange with its wider screw holes, and above it the bearing housing of the box.");
    let foot = foot(stage, &screws, width, hole)?;

    stage.step(
        "Where they touch",
        "The foot stands on the plate. The operation gives back the common part of their faces as a surface body.",
    );
    let touching = contact(&stage.shapes, &foot, &base)?;
    let area = measure(&stage.shapes, &touching)?.area;
    let flange = width * DEPTH - 2.0 * CUT * CUT;
    let expected = flange - 4.0 * PI * hole * hole - TAU * RING * groove;
    stage.proof("Area that touches", area, "mm²", expected);
    stage.before("Foot on the plate", foot.clone())?;

    stage
        .step("Pull them apart", "The contact goes up by one step and the foot by two, so that all three can be seen.");
    let up = |height: f64| Matrix { origin: Vec3::Z * height, ..Matrix::IDENTITY };
    let patch = moved(&mut stage.shapes, &touching, &up(lift))?;
    stage.show("Contact surface", Look::Red, patch)?;
    let raised = moved(&mut stage.shapes, &foot, &up(2.0 * lift))?;
    stage.show("Gearbox foot", Look::Blue, raised)?;
    for (number, place) in screws.iter().enumerate() {
        let screw = screw(stage, *place, 2.0 * lift + 30.0)?;
        stage.show(format!("Screw {}", number + 1), Look::Black, screw)?;
    }
    Ok(())
}

/// A rectangle around the origin by half its sides, with its corners cut off.
fn cut_corners(x: f64, y: f64, by: f64) -> [Vec3; 8] {
    let low = [at(-x + by, -y), at(x - by, -y), at(x, -y + by), at(x, y - by)];
    let high = [at(x - by, y), at(-x + by, y), at(-x, y - by), at(-x, -y + by)];
    [low[0], low[1], low[2], low[3], high[0], high[1], high[2], high[3]]
}

/// The base plate from z = 0 to its top.
fn plate(stage: &mut Stage, screws: &[Vec3; 4], groove: f64) -> Result<Body> {
    let outline = polygon(&cut_corners(66.0, 44.0, 7.0))?;
    let raw = raise(&mut stage.shapes, &level(0.0), &[outline], PLATE)?;
    let mut tools = Vec::new();
    for place in screws {
        let drill = [circle(*place, TAP)];
        tools.push(raise(&mut stage.shapes, &level(PLATE - 11.0), &drill, 12.0)?);
    }
    let ring = [circle(Vec3::ZERO, RING + groove / 2.0), round_hole(Vec3::ZERO, RING - groove / 2.0)];
    tools.push(raise(&mut stage.shapes, &level(PLATE - 2.0), &ring, 3.0)?);
    cut(&stage.shapes, &raw, &tools.iter().collect::<Vec<_>>())
}

/// The foot as it stands on the plate: flange, neck, and a round bearing housing with its bore.
fn foot(stage: &mut Stage, screws: &[Vec3; 4], width: f64, hole: f64) -> Result<Body> {
    let mut outline = vec![polygon(&cut_corners(width / 2.0, DEPTH / 2.0, CUT))?];
    outline.extend(screws.iter().map(|place| round_hole(*place, hole)));
    let flange = raise(&mut stage.shapes, &level(PLATE), &outline, 7.0)?;
    let neck = block(&mut stage.shapes, Vec3::new(-24.0, -15.0, PLATE + 7.0), Vec3::new(24.0, 15.0, PLATE + 28.0))?;
    let axis = PLATE + 34.0;
    let barrel = crate::draw::rod(&mut stage.shapes, Vec3::new(0.0, -23.0, axis), Vec3::new(0.0, 23.0, axis), 21.0)?;
    let solid = join(&stage.shapes, &[&flange, &neck, &barrel])?;
    let bore = crate::draw::rod(&mut stage.shapes, Vec3::new(0.0, -30.0, axis), Vec3::new(0.0, 30.0, axis), 11.0)?;
    cut(&stage.shapes, &solid, &[&bore])
}

/// A screw with a round head and a socket, its underside at this height above the plate.
fn screw(stage: &mut Stage, place: Vec3, height: f64) -> Result<Body> {
    let low = Vec3::new(place.x, place.y, height);
    let shank = crate::draw::rod(&mut stage.shapes, low - Vec3::Z * 16.0, low, TAP - 0.1)?;
    let head = crate::draw::rod(&mut stage.shapes, low, low + Vec3::Z * 6.0, 6.0)?;
    let whole = join(&stage.shapes, &[&shank, &head])?;
    let socket = crate::draw::rod(&mut stage.shapes, low + Vec3::Z * 2.0, low + Vec3::Z * 8.0, 2.8)?;
    cut(&stage.shapes, &whole, &[&socket])
}
