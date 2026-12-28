// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A coat hook, lying on the print bed the way it is printed, and the triangles that the printer receives.

use super::{body_of, file_of, mesh_volume, read, volume};
use crate::draw::{arc, at, block, border, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Result, Shapes, Vec3, cut, measure, sketch, solid};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "coat_hook",
    name: "Printable coat hook",
    about: "A double coat hook for the wall, lying flat on the print bed so that its layers follow the curves and it \
            does not break. It is written as an STL file, and the second hook has its corners from the triangles of that \
            file.",
    look_at: "The hook on the left has its true round faces. The one on the right is the file: 50 bytes a triangle, and \
              every round face is a run of flat strips. Change the width and the reach of the hook.",
    variants: &["write, binary"],
    settings: &[
        Setting::length("width", "Width of the hook", 18.0, 12.0, 28.0),
        Setting::length("reach", "Radius of the big hook", 20.0, 14.0, 28.0),
        Setting::length("screw", "Screw holes", 5.0, 4.0, 7.0),
    ],
    build,
};

/// The thickness of the arms and of the back plate.
const BAR: f64 = 7.0;
const TALL: f64 = 110.0;

fn hook(shapes: &mut Shapes, width: f64, reach: f64, screw: f64) -> Result<Body> {
    let inner = reach - BAR / 2.0;
    let big = at(BAR + inner + 1.0, 26.0);
    // The back plate with round ends, then the two hooks as bent bars around their centres.
    let plate = border([
        line(at(0.0, 0.0), at(BAR, 0.0))?,
        line(at(BAR, 0.0), at(BAR, TALL - BAR / 2.0))?,
        arc(at(BAR / 2.0, TALL - BAR / 2.0), BAR / 2.0, 0.0, PI),
        line(at(0.0, TALL - BAR / 2.0), at(0.0, 0.0))?,
    ]);
    let bend = |centre: Vec3, radius: f64, rise: f64| -> Result<sketch::Border> {
        let (inside, outside) = (radius - BAR / 2.0, radius + BAR / 2.0);
        let tip = centre + at(radius, rise);
        let clockwise = border([
            line(centre + at(-outside, 0.0), centre + at(-inside, 0.0))?,
            arc(centre, inside, PI, TAU),
            line(centre + at(inside, 0.0), centre + at(inside, rise))?,
            arc(tip, BAR / 2.0, PI, 0.0),
            line(centre + at(outside, rise), centre + at(outside, 0.0))?,
            arc(centre, outside, 0.0, -PI),
        ]);
        Ok(border(clockwise.iter().rev().map(|(_, piece)| piece.reversed())))
    };
    let lower = bend(big, reach, 16.0)?;
    let small = 8.0 + BAR / 2.0;
    let upper = bend(at(BAR + small - 1.0, 74.0), small, 10.0)?;
    let mut bodies = Vec::new();
    for part in [plate, lower, upper] {
        bodies.push(raise(shapes, &level(0.0), &[part], width)?);
    }
    let whole = echoes_kernel::join(shapes, &[&bodies[0], &bodies[1], &bodies[2]])?;
    let mut drills = Vec::new();
    for y in [58.0, 98.0] {
        let spot = Vec3::new(0.0, y, width / 2.0);
        drills.push(rod(shapes, spot - Vec3::X * 2.0, spot + Vec3::X * (BAR + 1.0), screw / 2.0)?);
    }
    cut(shapes, &whole, &[&drills[0], &drills[1]])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, reach, screw) = (values.number("width")?, values.number("reach")?, values.number("screw")?);
    stage.step(
        "Draw the hook",
        format!("A back plate with two screw holes, a large and a small hook, {width} mm wide."),
    );
    let body = hook(&mut stage.shapes, width, reach, screw)?;

    stage.step("Print bed", "The hook lies on its side: no support is needed, and the layers run along the curves.");
    let span = 2.0 * reach + BAR + 20.0;
    let bed = block(&mut stage.shapes, Vec3::new(-14.0, -14.0, -5.0), Vec3::new(2.0 * span + 14.0, TALL + 14.0, -0.1))?;
    stage.show("Print bed", Look::Black, bed)?;
    let mut lines = Vec::new();
    let mut x = -4.0;
    while x < 2.0 * span {
        lines.push(block(&mut stage.shapes, Vec3::new(x, -10.0, -0.08), Vec3::new(x + 0.6, TALL + 10.0, -0.02))?);
        x += 20.0;
    }
    stage.show("Lines on the bed", Look::Grey, together(&lines)?)?;
    stage.show("Hook as drawn", Look::Yellow, body.clone())?;

    stage.step("Write the STL file", "The body goes into the file as triangles, 50 bytes each.");
    let file = file_of(&stage.shapes, &body, "mm", 1.0)?;
    let triangles = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.proof("Triangles in the file", triangles.len() as f64, "", body.mesh.triangles.len() as f64);
    stage.proof("Bytes: header and 50 per triangle", file.len() as f64, "bytes", 84.0 + 50.0 * triangles.len() as f64);
    stage.proof("Volume inside the triangles of the file", volume(&triangles), "mm³", mesh_volume(&body));
    stage.note("Volume of the exact body", measure(&stage.shapes, &body)?.volume, "mm³");

    stage.step("What the printer gets", "A hook with every corner taken from the file, beside the drawn one.");
    let from = body_of(&mut stage.shapes, &body, &triangles, 1.0, 1.0, Vec3::X * span)?;
    stage.show("Hook from the triangles", Look::Green, from)?;

    stage.step("Screws", "Two screws for the wall, lying beside the hooks.");
    let mut screws = Vec::new();
    for k in 0..2 {
        let spot = Vec3::new(2.0 * span - 14.0 + 16.0 * f64::from(k), 40.0, screw);
        let shank = rod(&mut stage.shapes, spot, spot + Vec3::Y * 18.0, screw / 2.0 - 0.2)?;
        let low = solid::End { centre: spot + Vec3::Y * 17.5, radius: screw / 2.0 };
        let high = solid::End { centre: spot + Vec3::Y * 22.0, radius: screw };
        let head = solid::cone(&mut stage.shapes, low, high)?;
        screws.push(echoes_kernel::join(&stage.shapes, &[&shank, &head])?);
    }
    stage.show("Screws", Look::Steel, together(&screws)?)
}
