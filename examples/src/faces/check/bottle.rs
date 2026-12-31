// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A perfume bottle drawn as a skin: its seam was not closed and a patch is missing. The check lists both as open
//! borders, each with its length.

use super::{lamp::lamp, marks};
use crate::draw::{arc, at, block, border, line};
use crate::faces::history::pick::only;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    inspect::{Flaw, Limits, Subject, weak_spots},
    moved,
    solid::{Revolve, revolve},
    surface::Surface,
    topology,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bottle",
    name: "Perfume bottle skin with an open seam",
    about: "A designer hands over the skin of a bottle. Before it can get a wall, it has to be closed: the check finds \
            where it is not, chains the open sides into whole borders and gives the length of each.",
    look_at: "Left the closed bottle with a green lamp. Right the skin as it came: the red lines are the open borders, \
              one along the seam that was never closed and one around the missing patch. Open the seam wider and it \
              stays one border; the length stays as the formula says.",
    variants: &["small faces, short edges, open borders as a list"],
    settings: &[
        Setting::angle("seam", "Width of the open seam", 8.0, 1.0, 30.0),
        Setting::length("wide", "Width of the missing patch", 16.0, 8.0, 24.0),
        Setting::length("high", "Height of the missing patch", 24.0, 10.0, 30.0),
    ],
    build,
};

/// The radius of the body, its height up to the shoulder, the radius of the shoulder and of the neck, the top.
const BODY: f64 = 24.0;
const WAIST: f64 = 46.0;
const ROUND: f64 = 12.0;
const NECK: f64 = 7.0;
const TOP: f64 = 78.0;

/// The bottle with its axis along z, turned as far as `end`.
fn bottle(shapes: &mut Shapes, end: f64) -> Result<Body> {
    // The outline in the plane of x and z: x is the distance from the axis.
    let shoulder = arc(at(BODY - ROUND, WAIST), ROUND, 0.0, FRAC_PI_2);
    let outline = border([
        line(at(0.0, 0.0), at(BODY, 0.0))?,
        line(at(BODY, 0.0), at(BODY, WAIST))?,
        shoulder,
        line(at(BODY - ROUND, WAIST + ROUND), at(NECK, WAIST + ROUND))?,
        line(at(NECK, WAIST + ROUND), at(NECK, TOP))?,
        line(at(NECK, TOP), at(0.0, TOP))?,
        line(at(0.0, TOP), at(0.0, 0.0))?,
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end, solid: true })
}

/// The length of the outline without the piece on the axis: that is one seam.
fn outline_length() -> f64 {
    let lines = BODY + WAIST + (BODY - ROUND - NECK) + (TOP - WAIST - ROUND) + NECK;
    lines + FRAC_PI_2 * ROUND
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let seam = values.angle("seam")?;
    let (wide, high) = (values.number("wide")?, values.number("high")?);
    stage.step("Bottle", "A round bottle with a flat foot, a rounded shoulder and a neck, as one closed body.");
    let sound = bottle(&mut stage.shapes, TAU)?;

    stage.step("Skin", "The skin as it was handed over: the seam is not closed, and a patch at the side was left out.");
    let part = bottle(&mut stage.shapes, TAU - seam)?;
    let window =
        block(&mut stage.shapes, Vec3::new(-wide / 2.0, -BODY - 6.0, 12.0), Vec3::new(wide / 2.0, -12.0, 12.0 + high))?;
    let body = cut(&stage.shapes, &part, &[&window])?;
    let parts = topology(&stage.shapes, &body)?;
    // Kept are the faces of the round bottle: not the faces of the cut, and not the two ends of the turn.
    let kept: Vec<u32> = (0..parts.faces.len() as u32)
        .filter(|&number| {
            let face = &parts.faces[number as usize];
            match &stage.shapes.surfaces[face.surface as usize] {
                Surface::Plane { frame } => {
                    frame.z.z.abs() > 0.5 && face.centre.z < 0.5 || frame.z.z.abs() > 0.5 && face.centre.z > WAIST
                }
                _ => true,
            }
        })
        .collect();
    let skin = only(&body, &parts, &kept)?;

    stage
        .step("Check", "The skin is to become a solid, so the check asks for a closed one and lists the open borders.");
    let claimed = Body { mesh: skin.mesh.clone(), solid: true };
    let found = weak_spots(&stage.shapes, &claimed, &Limits::CARS)?;
    let own = topology(&stage.shapes, &skin)?;
    let subject = Subject::new(&stage.shapes, &skin, &own)?;
    let chains = subject.free_borders();
    drop(subject);
    // The patch: two straight sides as high as it is, and two arcs on the round wall.
    let patch = 2.0 * high + 4.0 * BODY * (wide / 2.0 / BODY).asin();
    let seams = 2.0 * outline_length();
    let longest = chains.iter().map(|chain| chain.length).fold(0.0, f64::max);
    let shortest = chains.iter().map(|chain| chain.length).fold(f64::INFINITY, f64::min);
    // Edges of the window: one of their two faces is kept. Not those of the two ends of the turn, which run elsewhere.
    let rim: f64 = parts
        .edges
        .iter()
        .filter(|edge| edge.faces.iter().filter(|face| kept.contains(face)).count() == 1)
        .filter(|edge| {
            let middle = edge.curve.curve.point(0.5 * (edge.curve.start + edge.curve.end));
            middle.y < -12.0 && middle.z < 12.0 + high + 1e-6 && middle.x.abs() < wide / 2.0 + 1e-6
        })
        .map(|edge| edge.length)
        .sum();
    stage.proof("Open borders", found.count(Flaw::OpenBorder) as f64, "", 2.0);
    stage.proof("Length around the open seam", longest, "mm", seams.max(patch));
    // On a skin an open side follows the triangles, to 0.002 mm; the body it was cut from has the exact edges.
    stage.note("Length around the missing patch, on the skin", shortest, "mm");
    stage.proof("Length around the missing patch, on the cut body", rim, "mm", patch);
    stage.proof("Weak places beside the borders", (found.weak.len() - found.count(Flaw::OpenBorder)) as f64, "", 0.0);
    let good = weak_spots(&stage.shapes, &sound, &Limits::CARS)?;
    stage.proof("Weak places of the closed bottle", good.weak.len() as f64, "", 0.0);

    stage.step("Show", "Red lines run along every open side; the closed bottle stands beside the skin.");
    let shift = Vec3::X * (BODY + 12.0);
    let left = moved(&mut stage.shapes, &sound, &Matrix { origin: -shift, ..Matrix::IDENTITY })?;
    stage.show("Closed bottle", Look::Blue, left)?;
    let right = moved(&mut stage.shapes, &skin, &Matrix { origin: shift, ..Matrix::IDENTITY })?;
    stage.show("Bottle skin as it came", Look::Aluminium, right)?;
    marks::borders(stage, &own, shift, 1.6)?;
    lamp(stage, "Closed", Vec3::new(-2.0 * BODY - 26.0, 0.0, 0.0), 6.0, good.is_sound())?;
    lamp(stage, "Skin", Vec3::new(2.0 * BODY + 26.0, 0.0, 0.0), 6.0, found.is_sound())
}
