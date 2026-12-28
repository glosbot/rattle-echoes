// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A valve body written as a STEP file, read again, and then worked on: drilled and cut open.

use super::{Named, count, file_of, read_back, volume};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "valve_body",
    name: "Valve body from its own file",
    about: "A pipe fitting with three flanges. It is written to a STEP file, and the file is read again. The body that \
            comes back is exact, so it can be worked on: here it gets its bolt holes and is cut in half to show the \
            passages.",
    look_at: "The brass body on the left is what was drawn and written. The blue one on the right was read from the \
              file, then drilled and cut. Change the bore or the number of bolt holes.",
    variants: &["read bodies with exact faces, names, colours, parts", "write the same"],
    settings: &[
        Setting::length("bore", "Bore of the passage", 22.0, 14.0, 26.0),
        Setting::count("bolts", "Pairs of bolt holes in each flange", 3, 2, 4),
        Setting::length("flange", "Thickness of a flange", 9.0, 6.0, 14.0),
    ],
    build,
};

/// The radius of the pipe and of a flange, how far the flanges are from the middle, and the raised face on them.
const PIPE: f64 = 20.0;
const DISC: f64 = 38.0;
const REACH: f64 = 62.0;
const SEAL: f64 = 23.0;
const RAISE: f64 = 1.5;

/// The faces of the three flanges: where the outer face lies and which way it looks.
fn ends() -> [(Vec3, Vec3, Frame); 3] {
    [(-Vec3::X, -Vec3::X), (Vec3::X, Vec3::X), (Vec3::Z, Vec3::Z)].map(|(way, normal)| {
        let x = if normal.x.abs() > 0.5 { Vec3::Y } else { Vec3::X };
        let frame = Frame { origin: way * REACH, x, y: normal.cross(x), z: normal };
        (way * REACH, normal, frame)
    })
}

fn drawn(shapes: &mut Shapes, bore: f64, flange: f64) -> Result<Body> {
    let along = rod(shapes, -Vec3::X * (REACH - 0.5), Vec3::X * (REACH - 0.5), PIPE)?;
    let up = rod(shapes, Vec3::ZERO, Vec3::Z * (REACH - 0.5), PIPE)?;
    let mut flanges = Vec::new();
    for (centre, way, _) in ends() {
        flanges.push(rod(shapes, centre - way * flange, centre, DISC)?);
    }
    // A raised ring on each flange is the face that seals against the next pipe.
    for (centre, way, _) in ends() {
        flanges.push(rod(shapes, centre - way * 0.5, centre + way * RAISE, SEAL)?);
    }
    let mut pieces = vec![&along, &up];
    pieces.extend(&flanges);
    let whole = join(shapes, &pieces)?;
    let through = rod(shapes, -Vec3::X * (REACH + 2.0), Vec3::X * (REACH + 2.0), bore / 2.0)?;
    let rise = rod(shapes, Vec3::ZERO, Vec3::Z * (REACH + 2.0), bore / 2.0)?;
    cut(shapes, &whole, &[&through, &rise])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bore, flange) = (values.number("bore")?, values.number("flange")?);
    let bolts = 2 * values.count("bolts")?;
    stage.step("Draw the body", format!("A pipe with a branch, three flanges and a passage of {bore} mm."));
    let body = drawn(&mut stage.shapes, bore, flange)?;
    let one = [Named { name: "Valve body", look: Look::Brass, body: body.clone() }];
    stage.show("Valve body as drawn", Look::Brass, body.clone())?;

    stage.step("Write and read", "The body goes into a STEP file with exact faces, and a new body is made from it.");
    let file = file_of(&stage.shapes, &one, &[("Valve body".into(), 0, Matrix::IDENTITY)])?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.note("Round faces in the file", count(&file, "=CYLINDRICAL_SURFACE("), "");
    let back = read_back(&mut stage.shapes, &file)?;
    let read = back[0].body.clone();
    let drawn_volume = volume(&stage.shapes, [&body])?;
    stage.proof("Volume of the read body", volume(&stage.shapes, [&read])?, "mm³", drawn_volume);
    // Two tubes of one radius share half a Steinmetz body: 8/3 R³ for the run and a branch that starts at its axis.
    let tubes = |radius: f64, long: f64| PI * radius * radius * 3.0 * long - 8.0 / 3.0 * radius.powi(3);
    let discs = 3.0 * PI * DISC * DISC * flange;
    let outer = tubes(PIPE, REACH - flange) + discs + 3.0 * PI * SEAL * SEAL * RAISE;
    let passage = tubes(bore / 2.0, REACH) + 3.0 * PI * bore * bore / 4.0 * RAISE;
    stage.proof("Volume by formula", drawn_volume, "mm³", outer - passage);
    stage.before("The body as it came from the file", read.clone())?;

    stage.step("Drill the read body", format!("{bolts} bolt holes of 8 mm in each flange."));
    let mut drills = Vec::new();
    for (centre, way, frame) in ends() {
        // Both halves of the body get the same holes, whatever their number is.
        let first = if way.z > 0.5 { 0.0 } else { FRAC_PI_2 };
        for k in 0..bolts {
            let angle = TAU * f64::from(k) / f64::from(bolts) + first;
            let spot = centre + frame.x * (29.0 * angle.cos()) + frame.y * (29.0 * angle.sin());
            drills.push(rod(&mut stage.shapes, spot - frame.z * (flange + 1.0), spot + frame.z, 4.0)?);
        }
    }
    let drilled = cut(&stage.shapes, &read, &drills.iter().collect::<Vec<_>>())?;
    let removed = f64::from(3 * bolts) * PI * 16.0 * flange;
    let after = volume(&stage.shapes, [&drilled])?;
    stage.proof("Volume after drilling", after, "mm³", drawn_volume - removed);

    stage.step("Cut it open", "The front half is taken away, to show how the two passages meet.");
    let front = block(&mut stage.shapes, Vec3::new(-100.0, -100.0, -100.0), Vec3::new(100.0, 0.0, 100.0))?;
    let half = cut(&stage.shapes, &drilled, &[&front])?;
    stage.proof("Volume of the half", volume(&stage.shapes, [&half])?, "mm³", after / 2.0);
    stage.tool("Cutting block", front)?;
    let shift = Matrix { origin: Vec3::X * (2.0 * REACH + 46.0), ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &shift)?;
    stage.show("Read, drilled and cut", Look::Blue, half)?;

    Ok(())
}
