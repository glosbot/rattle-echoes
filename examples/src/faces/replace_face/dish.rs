// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A soap dish whose flat rim is replaced by a wavy surface. The walls follow the wave.

use crate::draw::{at, block, border, level, line, raise, rounded_rectangle};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Topology, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    face::{Target, replace_face},
    join, measure, moved,
    solid::{Extrude, extrude},
    topology,
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "dish",
    name: "Soap dish with a wavy rim",
    about: "A soap dish is drawn with a flat rim. Then the flat rim is replaced by a wavy surface body. All walls, inside \
            and outside, grow up or shrink down to the wave, while floor, ribs and drain slots stay as they are.",
    look_at: "From left to right: the flat dish with its rim in red, the same dish after the change, and the finished dish \
              with a bar of soap. Change the number and height of the waves. The wave surface itself can be switched on.",
    variants: &["by a plane, a face or a surface body, neighbours follow"],
    settings: &[
        Setting::count("waves", "Waves along the dish", 3, 1, 4),
        Setting::length("swing", "Height of the waves up and down", 6.0, 2.0, 9.0),
        Setting::length("rim", "Middle height of the rim", 30.0, 26.0, 36.0),
    ],
    build,
};

/// Half the length and half the width of the dish.
const HALF: (f64, f64) = (70.0, 48.0);
const WALL: f64 = 6.0;
const FLOOR: f64 = 6.0;
/// Where the drawn dish ends, and where the long one of the second way does.
const TALL: f64 = 70.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (waves, swing, rim) = (values.count("waves")?, values.number("swing")?, values.number("rim")?);
    stage.step("Flat dish", "A rounded tray with 6 mm walls, five ribs for the soap to rest on, and drain slots.");
    let flat = dish(stage, rim)?;

    stage.step("Wave", "A smooth curve, pushed across the whole dish, gives a surface body.");
    let wave = wave(waves, swing, rim)?;
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step =
        Extrude { place, borders: &[border([wave.clone()])], start: -62.0, end: 62.0, taper: [0.0; 2], solid: false };
    let sheet = extrude(&mut stage.shapes, &step)?;
    stage.tool("Wavy surface", sheet.clone())?;

    stage.step("Replace", "The flat rim is replaced by the wavy surface, and every wall follows it.");
    let own = topology(&stage.shapes, &flat)?;
    let top = chosen(&stage.shapes, &own, |face| face.looks(Vec3::Z) && (face.centre.z - rim).abs() < 1e-6)?;
    let wavy = replace_face(&mut stage.shapes, &flat, &own, &top, Target::Sheet(&sheet))?;
    // The same dish made a second way: drawn too tall, and everything above the wave cut away.
    let tall = dish(stage, TALL)?;
    let corner = |x: f64, z: f64| Vec3::new(x, z, 0.0);
    let (from, to) = (wave.start_point(), wave.end_point());
    let outline = border([
        wave,
        line(to, corner(to.x, TALL + 20.0))?,
        line(corner(to.x, TALL + 20.0), corner(from.x, TALL + 20.0))?,
        line(corner(from.x, TALL + 20.0), from)?,
    ]);
    let step = Extrude { place, borders: &[outline], start: -62.0, end: 62.0, taper: [0.0; 2], solid: true };
    let above = extrude(&mut stage.shapes, &step)?;
    let trimmed = cut(&stage.shapes, &tall, &[&above])?;
    let made = measure(&stage.shapes, &wavy)?.volume;
    stage.proof("Volume of the wavy dish", made, "mm³", measure(&stage.shapes, &trimmed)?.volume);

    stage.step("Paint", "Both dishes side by side, the replaced face in red.");
    let new = topology(&stage.shapes, &wavy)?;
    let rim_faces =
        chosen(&stage.shapes, &new, |face| !face.is_flat() && face.centre.z > rim - swing - 1.0 && face.out.z > 0.5)?;
    painted(stage, "Flat dish", &flat, &own, &top, -195.0)?;
    painted(stage, "Changed dish", &wavy, &new, &rim_faces, 0.0)?;
    stage.before("Flat dish, as drawn", flat)?;

    stage.step("Soap", "The finished dish with a bar of soap on its ribs.");
    let aside = Matrix { origin: Vec3::X * 195.0, ..Matrix::IDENTITY };
    let finished = moved(&mut stage.shapes, &wavy, &aside)?;
    stage.show("Finished dish", Look::White, finished)?;
    let soap =
        raise(&mut stage.shapes, &level(RIBS), &[rounded_rectangle(at(155.0, -26.0), at(235.0, 26.0), 24.0)?], 20.0)?;
    stage.show("Soap", Look::Green, soap)?;
    Ok(())
}

/// The top of the ribs.
const RIBS: f64 = 13.0;

/// The dish with a flat rim at height `high`.
fn dish(stage: &mut Stage, high: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let (x, y) = HALF;
    let outer = rounded_rectangle(at(-x, -y), at(x, y), 22.0)?;
    let outer = raise(shapes, &level(0.0), &[outer], high)?;
    let inner = rounded_rectangle(at(-x + WALL, -y + WALL), at(x - WALL, y - WALL), 22.0 - WALL)?;
    let inner = raise(shapes, &level(FLOOR), &[inner], high)?;
    let tray = cut(shapes, &outer, &[&inner])?;
    let mut ribs = vec![tray];
    for number in -2..=2 {
        let at_x = f64::from(number) * 22.0;
        ribs.push(block(shapes, Vec3::new(at_x - 3.0, -y + 14.0, FLOOR - 1.0), Vec3::new(at_x + 3.0, y - 14.0, RIBS))?);
    }
    let whole = join(shapes, &ribs.iter().collect::<Vec<_>>())?;
    let mut slots = Vec::new();
    for number in 0..4 {
        let at_x = f64::from(number) * 22.0 - 33.0;
        let slot = rounded_rectangle(at(at_x - 3.5, -24.0), at(at_x + 3.5, 24.0), 3.4)?;
        slots.push(raise(shapes, &level(-2.0), &[slot], FLOOR + 4.0)?);
    }
    cut(shapes, &whole, &slots.iter().collect::<Vec<_>>())
}

/// A wave along x at the height of the rim, a little longer than the dish.
fn wave(waves: u32, swing: f64, rim: f64) -> Result<Segment> {
    let reach = HALF.0 + 8.0;
    let count = 10 * waves + 1;
    let length = 2.0 * HALF.0 / f64::from(waves);
    let points: Vec<Vec3> = (0..=count)
        .map(|number| {
            let x = reach * (2.0 * f64::from(number) / f64::from(count) - 1.0);
            Vec3::new(x, rim + swing * (2.0 * PI * x / length).cos(), 0.0)
        })
        .collect();
    let spline = Spline::through(&points, None, None).map_err(Error::argument)?;
    let end = spline.knots.last().copied().unwrap_or(1.0);
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end })
}

/// Shows a dish as two sheets: the face that the operation changes in red, the others calm.
fn painted(stage: &mut Stage, name: &str, body: &Body, own: &Topology, face: &[u32], by: f64) -> Result<()> {
    let others: Vec<u32> = (0..own.faces.len() as u32).filter(|f| !face.contains(f)).collect();
    let shift = Matrix { origin: Vec3::X * by, ..Matrix::IDENTITY };
    for (faces, look, what) in [(face, Look::Red, "rim"), (&others[..], Look::Aluminium, "other faces")] {
        let sheet = only(body, own, faces)?;
        let sheet = moved(&mut stage.shapes, &sheet, &shift)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}
