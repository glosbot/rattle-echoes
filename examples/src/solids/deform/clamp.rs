// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A saddle clamp that holds a pipe to a wall plate: a flat perforated strap, bent three times.

use crate::draw::{at, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    deform::{Between, bend},
    measure, moved,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "clamp",
    name: "Saddle clamp for a pipe",
    about: "A strap of sheet steel with holes is cut flat and then bent three times: up at the first foot, over the pipe in \
            a half circle, and out again at the second foot. Holes in the bent part bend with it.",
    look_at: "The flat blank lies beside the finished clamp. Both are the same strap: the middle line keeps its length. \
              Change the pipe, the thickness and the number of holes over the pipe.",
    variants: &["bend around an axis"],
    settings: &[
        Setting::length("pipe", "Diameter of the pipe", 33.5, 26.0, 48.0),
        Setting::length("thick", "Thickness of the strap", 2.0, 1.5, 3.0),
        Setting::length("width", "Width of the strap", 24.0, 18.0, 30.0),
        Setting::count("holes", "Holes over the pipe", 3, 0, 5),
    ],
    build,
};

/// Length of each foot, the diameter of its screw hole, and of the holes over the pipe.
const FOOT: f64 = 20.0;
const SCREW: f64 = 7.0;
const SMALL: f64 = 6.0;
/// The fitted faces lie this near to the exact shape.
const WITHIN: f64 = 1e-3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pipe, thick) = (values.number("pipe")?, values.number("thick")?);
    let (width, holes) = (values.number("width")?, values.count("holes")?);
    // Radii of the middle line: at the feet, and over the pipe. The legs rise from the foot to the middle of the pipe.
    let (knee, over) = (1.5 * thick, pipe / 2.0 + thick / 2.0);
    let leg = pipe / 2.0 - thick / 2.0 - knee;
    let (quarter, half) = (knee * FRAC_PI_2, over * PI);
    let length = 2.0 * (FOOT + quarter + leg) + half;
    // Where each bend begins, measured along the flat strap from its first end.
    let starts = [FOOT, FOOT + quarter + leg, length - FOOT - quarter];

    stage.step(
        "Blank",
        format!("A flat strap {length:.1} x {width} x {thick} mm with a screw hole at each end and {holes} holes."),
    );
    let blank = blank(&mut stage.shapes, length, width, thick, holes, [starts[1], starts[1] + half])?;
    let flat = measure(&stage.shapes, &blank)?;
    let mut strap = blank.clone();
    // The feet come first, while the middle of the strap is still straight. Each bend moves what lies beyond its
    // height, so the first foot is bent with heights counted downwards.
    for (name, z, x, from, long, angle) in [
        ("First foot", -Vec3::Z, -Vec3::X, -starts[0] - quarter, quarter, FRAC_PI_2),
        ("Second foot", Vec3::Z, -Vec3::X, starts[2], quarter, FRAC_PI_2),
        ("Over the pipe", Vec3::Z, Vec3::X, starts[1], half, PI),
    ] {
        stage.step(name, format!("A bend of {:.0} degrees over {long:.1} mm of the strap.", angle.to_degrees()));
        let frame = Frame { origin: Vec3::ZERO, x, y: z.cross(x), z };
        strap = bend(&mut stage.shapes, &strap, &Between { frame, from, to: from + long }, angle, WITHIN)?.body;
    }
    let bent = measure(&stage.shapes, &strap)?;
    // A strip that is bent about its middle line keeps its volume (Pappus).
    stage.proof("Volume of the bent strap", bent.volume, "mm³", flat.volume);
    stage.note("Length of the middle line", length, "mm");

    // Set the feet on the plate at z = 0; the pipe runs along y.
    let down = Matrix { origin: Vec3::Z * -bent.low.z, ..Matrix::IDENTITY };
    let clamp = moved(&mut stage.shapes, &strap, &down)?;
    let size = echoes_kernel::Measure { low: bent.low + down.origin, high: bent.high + down.origin, ..bent };
    let span = 2.0 * (FOOT + knee) + 2.0 * over;
    stage.proof("From the end of one foot to the other", size.high.x - size.low.x, "mm", span);
    stage.proof("Height over the plate", size.high.z, "mm", pipe + thick);
    let middle = 0.5 * (size.low.x + size.high.x);

    stage.step("On the wall plate", "The clamp over its pipe, with a screw in each foot.");
    let plate = plate(&mut stage.shapes, size.low.x - 6.0, size.high.x + 6.0, width, [size.low.x, size.high.x])?;
    let outer =
        rod(&mut stage.shapes, Vec3::new(middle, -45.0, pipe / 2.0), Vec3::new(middle, 45.0, pipe / 2.0), pipe / 2.0)?;
    let inner = rod(
        &mut stage.shapes,
        Vec3::new(middle, -50.0, pipe / 2.0),
        Vec3::new(middle, 50.0, pipe / 2.0),
        pipe / 2.0 - 2.5,
    )?;
    let tube = cut(&stage.shapes, &outer, &[&inner])?;
    let mut screws = Vec::new();
    for x in [size.low.x + FOOT / 2.0, size.high.x - FOOT / 2.0] {
        let shank = rod(&mut stage.shapes, Vec3::new(x, 0.0, -5.0), Vec3::new(x, 0.0, thick + 0.5), 3.2)?;
        let head = rod(&mut stage.shapes, Vec3::new(x, 0.0, thick), Vec3::new(x, 0.0, thick + 3.5), 5.5)?;
        let screw = echoes_kernel::join(&stage.shapes, &[&shank, &head])?;
        let slot = crate::draw::block(
            &mut stage.shapes,
            Vec3::new(x - 6.0, -0.8, thick + 2.0),
            Vec3::new(x + 6.0, 0.8, thick + 5.0),
        )?;
        screws.push(cut(&stage.shapes, &screw, &[&slot])?);
    }
    stage.show("Clamp", Look::Steel, clamp)?;
    stage.show("Screws", Look::Brass, crate::draw::together(&screws)?)?;
    stage.show("Pipe", Look::Copper, tube)?;
    stage.show("Wall plate", Look::Wood, plate)?;

    // The blank, flat on the table behind the plate.
    let turned = echoes_kernel::turn(&echoes_kernel::Axis { origin: Vec3::ZERO, direction: Vec3::Y }, FRAC_PI_2)?;
    let back = Vec3::new(middle - length / 2.0, 45.0 + width / 2.0 + 8.0, -6.0 + thick / 2.0);
    let beside = turned.then(&Matrix { origin: back, ..Matrix::IDENTITY });
    let beside = moved(&mut stage.shapes, &blank, &beside)?;
    stage.show("Flat blank", Look::Grey, beside)
}

/// The flat strap: it runs along z, its thickness along x about x = 0 and its width along y about y = 0.
fn blank(shapes: &mut Shapes, length: f64, width: f64, thick: f64, holes: u32, [from, to]: [f64; 2]) -> Result<Body> {
    // The sketch plane: x of the sketch along the length, y across, pushed through the thickness.
    let flat = Frame { origin: Vec3::X * (-thick / 2.0), x: Vec3::Z, y: -Vec3::Y, z: Vec3::X };
    let corner = 0.3 * width;
    let mut borders = vec![rounded_rectangle(at(0.0, -width / 2.0), at(length, width / 2.0), corner)?];
    for end in [FOOT / 2.0, length - FOOT / 2.0] {
        borders.push(round_hole(at(end, 0.0), SCREW / 2.0));
    }
    for k in 0..holes {
        let along = from + (to - from) * (f64::from(k) + 0.5) / f64::from(holes);
        borders.push(round_hole(at(along, 0.0), SMALL / 2.0));
    }
    raise(shapes, &flat, &borders, thick)
}

/// The board that the clamp is screwed to, with a hole for each screw.
fn plate(shapes: &mut Shapes, from: f64, to: f64, width: f64, ends: [f64; 2]) -> Result<Body> {
    let mut borders = vec![rounded_rectangle(at(from, -width / 2.0 - 8.0), at(to, width / 2.0 + 8.0), 5.0)?];
    for x in [ends[0] + FOOT / 2.0, ends[1] - FOOT / 2.0] {
        borders.push(round_hole(at(x, 0.0), 3.2));
    }
    raise(shapes, &crate::draw::level(-6.0), &borders, 6.0)
}
