// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An instrument foot with a flat underside, fitted onto a pipe by taking over the surface of the pipe.

use crate::draw::{at, circle, level, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Topology, Vec3, cut,
    face::{Target, replace_face},
    join, measure, moved, topology, turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "saddle",
    name: "Instrument foot fitted onto a pipe",
    about: "A cast foot carries an instrument on a pipe. It is drawn with a flat underside first. Then the underside is \
            replaced by the outer face of the pipe itself, and the walls of the pad and of its holes follow down to it, so \
            that the foot sits on the pipe without any gap.",
    look_at: "From left to right: the flat foot upside down, the fitted foot upside down with its new hollow underside in \
              red, and the fitted foot on its pipe. Change the pipe: the underside takes the new curve. A thinner pipe \
              means a deeper saddle.",
    variants: &["by a plane, a face or a surface body, neighbours follow"],
    settings: &[
        Setting::length("pipe", "Diameter of the pipe", 100.0, 84.0, 160.0),
        Setting::length("width", "Width of the pad across the pipe", 66.0, 50.0, 72.0),
        Setting::length("gap", "Height of the flat underside above the pipe", 0.0, 0.0, 6.0),
    ],
    build,
};

/// Half the length of the pad along the pipe, its thickness, and the height of the top flange.
const LONG: f64 = 48.0;
const PAD: f64 = 10.0;
const TOP: f64 = 52.0;
/// The weld holes of the pad.
const HOLE: f64 = 5.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radius = values.number("pipe")? / 2.0;
    let (half, gap) = (values.number("width")? / 2.0, values.number("gap")?);
    stage.step(
        "Flat foot",
        "A pad with four weld holes, a round neck with two ribs, and a flange with four bolt holes.",
    );
    let flat = foot(stage, half, 0.0)?;

    stage.step("Pipe", "The pipe lies along x below the pad. Its outer face is a cylinder.");
    let axis = -gap - radius;
    let along = |x: f64| Vec3::new(x, 0.0, axis);
    let outer = rod(&mut stage.shapes, along(-80.0), along(80.0), radius)?;
    let bore = rod(&mut stage.shapes, along(-81.0), along(81.0), radius - 5.0)?;
    let pipe = cut(&stage.shapes, &outer, &[&bore])?;
    let of_pipe = topology(&stage.shapes, &pipe)?;
    let skin = chosen(&stage.shapes, &of_pipe, |face| face.is_wall(radius))?;
    let surface = stage.shapes.surfaces[of_pipe.faces[skin[0] as usize].surface as usize].clone();

    stage.step("Replace", "The underside of the pad gets the surface of the outer face of the pipe.");
    let own = topology(&stage.shapes, &flat)?;
    let under = chosen(&stage.shapes, &own, |face| face.looks(-Vec3::Z) && face.centre.z.abs() < 1e-6)?;
    let fitted = replace_face(&mut stage.shapes, &flat, &own, &under, Target::Surface(&surface))?;
    let new = topology(&stage.shapes, &fitted)?;
    let saddle = chosen(&stage.shapes, &new, |face| face.is_wall(radius))?;
    // The same part, made a second way: a foot with a long pad, from which the pipe is cut away.
    let long = foot(stage, half, -radius)?;
    let full = rod(&mut stage.shapes, along(-80.0), along(80.0), radius)?;
    let trimmed = cut(&stage.shapes, &long, &[&full])?;
    let made = measure(&stage.shapes, &fitted)?.volume;
    stage.proof("Volume of the fitted foot", made, "mm³", measure(&stage.shapes, &trimmed)?.volume);
    let deep = radius - (radius * radius - half * half).sqrt();
    stage.note("The walls grow down at the sides by", deep + gap, "mm");

    stage.step("Look under it", "Both feet turned over, the replaced face in red.");
    let gone = under;
    painted(stage, "Flat foot", &flat, &own, &gone, -285.0)?;
    painted(stage, "Fitted foot", &fitted, &new, &saddle, -160.0)?;
    stage.before("Flat foot, as drawn", flat)?;
    stage.tool("Pipe surface taken from here", pipe.clone())?;

    stage.step("On the pipe", "The fitted foot sits on the pipe and can be welded around its edge and in the holes.");
    stage.show("Fitted foot on the pipe", Look::Blue, fitted)?;
    stage.show("Pipe", Look::Steel, pipe)?;
    Ok(())
}

/// The foot with its underside at height `from`.
fn foot(stage: &mut Stage, half: f64, from: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    // The corners are cut off straight: rounded corners together with holes are refused here, see made/faults.
    let (x, y, c) = (LONG, half, 12.0);
    let outline =
        [(-x + c, -y), (x - c, -y), (x, -y + c), (x, y - c), (x - c, y), (-x + c, y), (-x, y - c), (-x, c - y)];
    let mut borders = vec![polygon(&outline.map(|(x, y)| at(x, y)))?];
    for x in [-32.0, 32.0] {
        for y in [-1.0, 1.0] {
            borders.push(round_hole(at(x, y * (half - 13.0)), HOLE));
        }
    }
    let pad = raise(shapes, &level(from), &borders, PAD - from)?;
    let neck = raise(shapes, &level(PAD - 1.0), &[circle(Vec3::ZERO, 17.0)], TOP - PAD + 1.0)?;
    let mut flange = vec![rounded_rectangle(at(-38.0, -28.0), at(38.0, 28.0), 8.0)?];
    flange.extend([(-28.0, -18.0), (28.0, -18.0), (28.0, 18.0), (-28.0, 18.0)].map(|(x, y)| round_hole(at(x, y), 4.5)));
    let flange = raise(shapes, &level(TOP), &flange, 9.0)?;
    let side = Frame { origin: Vec3::new(0.0, 3.5, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let rib = polygon(&[
        at(-27.0, PAD - 1.0),
        at(27.0, PAD - 1.0),
        at(27.0, PAD + 4.0),
        at(17.0, TOP + 1.0),
        at(-17.0, TOP + 1.0),
        at(-27.0, PAD + 4.0),
    ])?;
    let rib = raise(shapes, &side, &[rib], 7.0)?;
    let whole = join(shapes, &[&pad, &neck, &rib, &flange])?;
    let bore = rod(shapes, Vec3::Z * (PAD + 6.0), Vec3::Z * (TOP + 12.0), 8.0)?;
    cut(shapes, &whole, &[&bore])
}

/// Turns a foot upside down, sets it beside the pipe, and paints the face that the operation changes.
fn painted(stage: &mut Stage, name: &str, body: &Body, own: &Topology, face: &[u32], by: f64) -> Result<()> {
    let over = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, PI)?;
    let shift = Matrix { origin: Vec3::new(by, 0.0, 25.0), ..Matrix::IDENTITY };
    let others: Vec<u32> = (0..own.faces.len() as u32).filter(|f| !face.contains(f)).collect();
    for (faces, look, what) in [(face, Look::Red, "underside"), (&others[..], Look::Aluminium, "other faces")] {
        let sheet = only(body, own, faces)?;
        let turned = moved(&mut stage.shapes, &sheet, &over)?;
        let turned = moved(&mut stage.shapes, &turned, &shift)?;
        stage.show(format!("{name}: {what}"), look, turned)?;
    }
    Ok(())
}
