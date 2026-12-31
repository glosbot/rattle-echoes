// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A milled base plate for a small camera: four pockets to save weight, thin walls between them, countersunk screw holes.

use super::{VARIANTS, foreign, found};
use crate::draw::{at, level, raise, rounded_rectangle};
use crate::{Example, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Vec3, cut,
    edge::{Bevel, BevelSize, chamfer},
    hole::{Depth, Hole, Mouth, hole},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "camera_plate",
    name: "Milled camera plate from a file",
    about: "A milled aluminium plate for a camera arrives as a STEP file. The lists tell a shop what to do: which pockets \
            to mill and how deep, which cutter fits their corners, which screw holes to countersink, and that the walls \
            left between the pockets are thin ribs.",
    look_at: "The coloured skin beside the plate shows pockets in green, the walls between them as red ribs, holes in blue \
              and the countersinks and edge bevels in copper. Try another cutter radius or depth.",
    variants: VARIANTS,
    settings: &[
        Setting::length("deep", "Depth of the pockets", 5.0, 4.0, 6.0),
        Setting::length("cutter", "Radius of the cutter", 4.0, 3.0, 6.0),
        Setting::length("wall", "Thickness of the walls between pockets", 3.0, 2.0, 3.5),
        Setting::length("screw", "Diameter of the screw holes", 4.5, 3.0, 5.5),
    ],
    build,
};

/// Length, width and thickness, and the radius of the corners.
const SIZE: Vec3 = Vec3::new(120.0, 76.0, 8.0);
const CORNER: f64 = 8.0;
/// The bevel around the top, and the edges of the two groups of pockets.
const BEVEL: f64 = 1.0;
const POCKETS: [[f64; 2]; 2] = [[18.0, 46.0], [74.0, 102.0]];
const SPAN: [f64; 2] = [10.0, 66.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (deep, cutter) = (values.number("deep")?, values.number("cutter")?);
    let (wall, screw) = (values.number("wall")?, values.number("screw")?);

    stage.step("Draw the part", "A plate with four pockets, four corner holes and a hole for the camera screw.");
    let made = part(&mut stage.shapes, deep, cutter, wall, screw)?;

    stage.step("Send it as a file", "The part is written as a STEP file and read back: only faces and edges are left.");
    let body = foreign(stage, &made)?;

    stage.step("Recognise", "Every feature is found on the faces and edges and given a colour of its own.");
    let found = found(stage, &body, Vec3::Y * -(SIZE.y + 24.0), 2.0)?;
    stage.proof("Pockets", found.pockets.len() as f64, "", 4.0);
    stage.proof("Holes", found.holes.len() as f64, "", 5.0);
    stage.proof("Walls between pockets", found.ribs.len() as f64, "", 2.0);
    let pocket = found.pockets.first().ok_or_else(|| Error::broken("a pocket"))?;
    stage.proof("Pocket, depth", pocket.depth, "mm", deep);
    stage.proof("Pocket, cutter radius", pocket.corner.unwrap_or(0.0), "mm", cutter);
    let wide = POCKETS[0][1] - POCKETS[0][0];
    let long = (SPAN[1] - SPAN[0] - wall) / 2.0;
    stage.proof("Pocket, opening", pocket.area, "mm²", wide * long - (4.0 - PI) * cutter * cutter);
    let rib = found.ribs.first().ok_or_else(|| Error::broken("a wall"))?;
    stage.proof("Wall, thickness", rib.thickness, "mm", wall);
    let corner = found.holes.iter().find(|h| (h.diameter - screw).abs() < 1e-6);
    let corner = corner.ok_or_else(|| Error::broken("a screw hole"))?;
    stage.proof("Screw hole, countersink", corner.mouth_diameter, "mm", screw + 3.5);
    stage.proof("Screw hole, countersink angle", corner.mouth_angle.unwrap_or(0.0).to_degrees(), "deg", 90.0);
    let edges = found.bevels.iter().filter(|b| (b.width - BEVEL * 2f64.sqrt()).abs() < 1e-6).count();
    stage.proof("Bevels around the top", edges as f64, "", 8.0);
    stage.proof("Roundings, at the corners of plate and pockets", found.roundings.len() as f64, "", 20.0);
    Ok(())
}

fn part(shapes: &mut Shapes, deep: f64, cutter: f64, wall: f64, screw: f64) -> Result<Body> {
    let outline = rounded_rectangle(at(0.0, 0.0), at(SIZE.x, SIZE.y), CORNER)?;
    let plate = raise(shapes, &level(0.0), &[outline], SIZE.z)?;
    let faces = topology(shapes, &plate)?;
    let top = |z: f64| z > SIZE.z - 1e-6;
    let edges = (0..)
        .zip(&faces.edges)
        .filter(|(_, e)| top(e.curve.start_point().z) && top(e.curve.end_point().z))
        .map(|(number, _)| number)
        .collect();
    let plate = chamfer(shapes, &plate, &faces, &[Bevel { edges, size: BevelSize::Equal(BEVEL) }])?;
    let middle = (SPAN[0] + SPAN[1]) / 2.0;
    let halves = [[SPAN[0], middle - wall / 2.0], [middle + wall / 2.0, SPAN[1]]];
    let mut tools = Vec::new();
    for [left, right] in POCKETS {
        for [low, high] in halves {
            let inside = rounded_rectangle(at(left, low), at(right, high), cutter)?;
            tools.push(raise(shapes, &level(SIZE.z - deep), &[inside], deep + 1.0)?);
        }
    }
    let plate = cut(shapes, &plate, &tools.iter().collect::<Vec<_>>())?;
    let faces = topology(shapes, &plate)?;
    let places = [(8.0, 8.0), (112.0, 8.0), (112.0, 68.0), (8.0, 68.0), (60.0, middle)]
        .map(|(x, y)| Axis { origin: Vec3::new(x, y, SIZE.z), direction: -Vec3::Z });
    let sink = |width: f64| Mouth::Sink { diameter: width, angle: PI / 2.0, recess: 0.0 };
    let body = hole(
        shapes,
        &plate,
        &faces,
        &places[..4],
        &Hole { mouth: sink(screw + 3.5), ..Hole::new(screw, Depth::Through) },
    )?;
    let faces = topology(shapes, &body)?;
    let camera = Hole { mouth: Mouth::Bore { diameter: 14.0, depth: 3.5 }, ..Hole::new(6.6, Depth::Through) };
    hole(shapes, &body, &faces, &places[4..], &camera)
}
