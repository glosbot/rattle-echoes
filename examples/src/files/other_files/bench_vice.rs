// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bench vice sent as the BREP text of OpenCascade: repeated parts, and a foot with its mirror image.

use super::exchange::{Placing, came_back, compare, model, towards};
use super::vice_parts::{AXIS, PLATES, parts};
use crate::{Example, Setting, Stage, Values};
use echoes_kernel::{
    Matrix, Result, Vec3,
    file::{brep, brep::Brep},
    moved,
};

pub(super) const EXAMPLE: Example = Example {
    key: "bench_vice",
    name: "Bench vice sent as BREP text",
    about: "A vice with a sliding jaw, a screw with a sliding handle, two jaw plates held by four countersunk screws and \
            two bolt-on feet, the right one the mirror image of the left. It is written as the BREP text of OpenCascade \
            and read again. The format keeps exact faces and places, but no names or colours.",
    look_at: "All that you see was read from the text; its colours were given again by the order of the parts. Open the \
              vice, turn the handle and slide it to one side.",
    variants: &["OpenCascade's own BREP text in and out"],
    settings: &[
        Setting::length("opening", "Opening of the jaws", 24.0, 0.0, 50.0),
        Setting::length("width", "Width of the jaws", 76.0, 60.0, 100.0),
        Setting::angle("handle", "Turn of the screw", 30.0, -90.0, 90.0),
        Setting::length("slid", "Handle slid to one side", 14.0, -28.0, 28.0),
    ],
    build,
};

/// How often a line stands in a text.
fn lines(data: &[u8], word: &[u8]) -> f64 {
    data.split(|&byte| byte == b'\n').filter(|line| line.trim_ascii() == word).count() as f64
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (opening, width) = (values.number("opening")?, values.number("width")?);
    let (turn, slid) = (values.angle("handle")?, values.number("slid")?);
    stage.step("Parts", "Base, moving jaw, screw, handle, knobs, jaw plates, plate screws and a foot.");
    let parts = parts(&mut stage.shapes, width)?;
    let shift = |x: f64, y: f64, z: f64| Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY };
    let jaw = -opening;
    // The screw and all on it turn about the axis of the screw.
    let up = Vec3::new(0.0, -turn.sin(), turn.cos());
    let side = up.cross(Vec3::X);
    let nose = Vec3::new(jaw - 34.0, 0.0, AXIS);
    let turned = towards(nose, Vec3::X, side);
    let eye = nose - Vec3::X * 14.5 + up * slid;
    let mut places: Vec<Placing> = vec![
        ("Base".into(), 0, Matrix::IDENTITY),
        ("Moving jaw".into(), 1, shift(jaw, 0.0, 0.0)),
        ("Screw".into(), 2, turned),
        ("Handle bar".into(), 3, Matrix { x: Vec3::X, y: up.cross(Vec3::X), z: up, origin: eye }),
    ];
    for (name, way) in [("Upper knob", up), ("Lower knob", -up)] {
        let place = Matrix { x: Vec3::X, y: way.cross(Vec3::X), z: way, origin: eye + way * 47.0 };
        places.push((name.into(), 4, place));
    }
    let fixed = shift(-5.0, 0.0, PLATES);
    let moving = towards(Vec3::new(jaw - 5.0, 0.0, PLATES), -Vec3::X, -Vec3::Y);
    places.push(("Fixed plate".into(), 5, fixed));
    places.push(("Moving plate".into(), 5, moving));
    for (number, (plate, y)) in (1..).zip([(fixed, 1.0), (fixed, -1.0), (moving, 1.0), (moving, -1.0)]) {
        places.push((format!("Plate screw {number}"), 6, shift(0.0, y * (width / 2.0 - 12.0), 0.0).then(&plate)));
    }
    places.push(("Left foot".into(), 7, Matrix::IDENTITY));
    places.push(("Right foot".into(), 7, Matrix { y: -Vec3::Y, ..Matrix::IDENTITY }));
    let mut sent = Vec::new();
    for (name, part, place) in &places {
        let body = moved(&mut stage.shapes, &parts[*part].body, place)?;
        stage.before(format!("{name} as sent"), body.clone())?;
        sent.push(body);
    }

    stage.step("Write BREP", "Each part once and its places; the mirrored foot gets shapes of its own.");
    let file = Brep { model: model(&stage.shapes, &parts, &places)?, ..Brep::default() };
    let data = brep::write(&file)?;
    stage.note("Size of the file", data.len() as f64, "bytes");
    // Eight parts and the mirrored foot.
    stage.proof("Solids in the text", lines(&data, b"So"), "", parts.len() as f64 + 1.0);

    stage.step("Read it back", "The bodies come back at their places; names and colours are not in the format.");
    let read = brep::read(&data)?;
    let back = came_back(&mut stage.shapes, &read.model)?;
    compare(stage, &sent, &back)?;
    for (one, (name, part, _)) in back.into_iter().zip(&places) {
        stage.show(name.clone(), one.look.unwrap_or(parts[*part].look), one.body)?;
    }
    Ok(())
}
