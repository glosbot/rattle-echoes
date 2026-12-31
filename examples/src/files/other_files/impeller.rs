// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pump impeller with twisted blades, sent as IGES trimmed faces and sewn into a solid again.

use super::exchange::{Named, came_back, compare, entries, keyed_bore, model, turned};
use crate::draw::{arc, at, border, line, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    file::{iges, iges::Form, iges::Iges},
    join, moved,
    solid::{Loft, Section, loft},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "impeller",
    name: "Pump impeller sent as loose faces",
    about: "The wheel of a water pump with backward-curved, twisted blades on a disc. It is written to IGES as trimmed \
            faces, each with borders of its own, as older programs read them. The reader sews them into a solid again.",
    look_at: "The red wheel was read from the file. Change the number of blades, how far they sweep back and how much \
              they lean at the eye of the wheel.",
    variants: &["IGES in and out"],
    settings: &[
        Setting::count("blades", "Blades", 5, 5, 8),
        Setting::length("radius", "Radius of the wheel", 60.0, 50.0, 70.0),
        Setting::angle("sweep", "Sweep of a blade", 55.0, 30.0, 75.0),
        Setting::angle("lean", "Lean of a blade at the eye", 16.0, 0.0, 25.0),
    ],
    build,
};

/// Where a blade begins, inside the hub, and the radius of the hub.
const INNER: f64 = 14.5;
const HUB: f64 = 17.0;

fn spline(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through(points, None, None).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(curve.into()), start, end })
}

/// The outline of a blade seen from above: a curve that winds backwards from the eye to the rim, 3 mm thick.
fn outline(radius: f64, sweep: f64, twist: f64) -> Result<Vec<echoes_kernel::sketch::Border>> {
    let outer = radius - 1.5;
    let side = |across: f64| -> Vec<Vec3> {
        (0..=3)
            .map(|k| {
                let part = f64::from(k) / 3.0;
                let r = INNER + (outer - INNER) * part;
                let angle = sweep * part.powf(1.2) + twist * (1.0 - part) * (1.0 - part) + across / r;
                at(r * angle.cos(), r * angle.sin())
            })
            .collect()
    };
    // Counter-clockwise: out along the right side, a line across the rim, back along the left one and across.
    let (right, mut left) = (side(-1.5), side(1.5));
    left.reverse();
    let (out, back) = (spline(&right)?, spline(&left)?);
    let rim = line(out.end_point(), back.start_point())?;
    let eye = line(back.end_point(), out.start_point())?;
    Ok(vec![border([out, rim, back, eye])])
}

/// The same outline the other way round.
fn reversed<const N: usize>(pieces: [Segment; N]) -> echoes_kernel::sketch::Border {
    border(pieces.into_iter().rev().map(|piece| Segment { start: piece.end, end: piece.start, ..piece }))
}

fn wheel(shapes: &mut Shapes, blades: u32, radius: f64, sweep: f64, lean: f64) -> Result<Body> {
    // The disc and the hub as one turned outline with a fillet between them, around the z axis.
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
    let fillet = arc(at(9.0, HUB + 4.0), 4.0, -PI, -FRAC_PI_2);
    let profile = reversed([
        line(at(0.0, 6.0), at(0.0, radius - 1.0))?,
        line(at(0.0, radius - 1.0), at(1.0, radius))?,
        line(at(1.0, radius), at(4.0, radius))?,
        line(at(4.0, radius), at(5.0, radius - 1.0))?,
        line(at(5.0, radius - 1.0), fillet.start_point())?,
        fillet.clone(),
        line(fillet.end_point(), at(26.0, HUB))?,
        line(at(26.0, HUB), at(28.0, HUB - 2.0))?,
        line(at(28.0, HUB - 2.0), at(28.0, 6.0))?,
        line(at(28.0, 6.0), at(0.0, 6.0))?,
    ]);
    let mut body = turned(shapes, upright, &[profile])?;
    let levels = [(4.0, 0.0), (25.5, 1.0)];
    let mut sections = Vec::new();
    for (z, part) in levels {
        let place = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        sections.push((place, outline(radius, sweep, lean * part)?));
    }
    let sections: Vec<Section> = sections.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let blade = loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })?;
    let mut all = Vec::new();
    for number in 0..blades {
        let angle = TAU * f64::from(number) / f64::from(blades);
        let (x, y) = (Vec3::new(angle.cos(), angle.sin(), 0.0), Vec3::new(-angle.sin(), angle.cos(), 0.0));
        all.push(moved(shapes, &blade, &Matrix { x, y, z: Vec3::Z, origin: Vec3::ZERO })?);
    }
    let mut pieces = vec![&body];
    pieces.extend(&all);
    body = join(shapes, &pieces)?;
    // The blades get lower towards the rim: everything above this curve is turned off.
    let curve = spline(&[at(26.5, HUB + 1.0), at(21.0, 28.0), at(16.0, 42.0), at(12.5, radius + 6.0)])?;
    let ring = reversed([
        curve.clone(),
        line(curve.end_point(), at(40.0, radius + 6.0))?,
        line(at(40.0, radius + 6.0), at(40.0, HUB + 1.0))?,
        line(at(40.0, HUB + 1.0), curve.start_point())?,
    ]);
    let ring = turned(shapes, upright, &[ring])?;
    body = cut(shapes, &body, &[&ring])?;
    let hole = raise(shapes, &Frame { origin: Vec3::Z * -5.0, ..Frame::WORLD }, &[keyed_bore(8.0, 5.0, 2.2)?], 40.0)?;
    cut(shapes, &body, &[&hole])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (blades, radius) = (values.count("blades")?, values.number("radius")?);
    let (sweep, lean) = (values.angle("sweep")?, values.angle("lean")?);
    stage.step("Draw the wheel", format!("A disc of {radius} mm radius with a hub, and {blades} lofted blades."));
    let body = wheel(&mut stage.shapes, blades, radius, sweep, lean)?;
    stage.before("Impeller as sent", body.clone())?;

    stage.step("Write IGES faces", "Every face goes into the file alone: its surface and its own borders.");
    let parts = [Named { name: "Impeller", look: Look::Red, body: body.clone() }];
    let file = Iges {
        form: Form::Faces,
        model: model(&stage.shapes, &parts, &[("Impeller".into(), 0, Matrix::IDENTITY)])?,
        ..Iges::default()
    };
    let data = iges::write(&file)?;
    stage.note("Size of the file", data.len() as f64, "bytes");
    stage.note("Trimmed faces in the file (type 144)", entries(&data, 144), "");
    stage.note("Spline surfaces in the file (type 128)", entries(&data, 128), "");
    stage.proof("Solids written into the file (type 186)", entries(&data, 186), "", 0.0);

    stage.step("Sew it together", "The reader joins the faces where their borders are the same into a closed skin.");
    let read = iges::read(&data)?;
    stage.proof("The file was read by sewing", f64::from(u8::from(read.form == Form::Faces)), "", 1.0);
    let back = came_back(&mut stage.shapes, &read.model)?;
    compare(stage, std::slice::from_ref(&body), &back)?;
    for one in back {
        stage.show("Impeller from the file", one.look.unwrap_or(Look::Grey), one.body)?;
    }
    Ok(())
}
