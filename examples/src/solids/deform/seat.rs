// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tractor seat: a flat perforated sheet pulled into a saddle shape with a net of control points.

use crate::draw::{at, circle, dots, level, line, raise, rod, round_hole, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    deform::{ControlNet, reshape},
    measure, moved, turn,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "seat",
    name: "Pressed metal seat",
    about: "A seat of the kind that old farm machines have. It begins as a flat sheet with drain holes. A net of control \
            points around it is pulled up at the back and the sides and down in the middle, and the sheet follows.",
    look_at: "The flat sheet lies beside the seat. Switch the net on to see which points were pulled. Change the height of \
              the back, the depth of the hollow and the sides.",
    variants: &["move with a net of control points"],
    settings: &[
        Setting::length("back", "Height of the back", 100.0, 60.0, 130.0),
        Setting::length("dish", "Depth of the hollow", 30.0, 15.0, 42.0),
        Setting::length("sides", "Height of the sides", 45.0, 20.0, 60.0),
        Setting::switch("net", "The net of control points", true),
    ],
    build,
};

/// Length from front to back, width, thickness of the sheet.
const LONG: f64 = 260.0;
const WIDE: f64 = 300.0;
const SHEET: f64 = 4.0;
const WITHIN: f64 = 2e-3;
/// Thickness of the pad under the seat.
const PAD: f64 = 10.0;
/// Points in a row from front to back, across and through the sheet.
const POINTS: [usize; 3] = [4, 3, 2];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (back, dish, sides) = (values.number("back")?, values.number("dish")?, values.number("sides")?);

    stage.step("Flat sheet", "The outline of the seat with four drain holes, 4 mm thick.");
    let flat = sheet(&mut stage.shapes)?;
    stage.step("Net", "A box of 4 x 3 x 2 control points around the sheet.");
    // The box reaches below the sheet, so that the pad under it can follow the same net.
    let low = Frame { origin: Vec3::new(0.0, -WIDE / 2.0, -SHEET / 2.0 - PAD), ..Frame::WORLD };
    let mut net = ControlNet::new(&low, Vec3::new(LONG, WIDE, SHEET + PAD), POINTS)?;
    stage.step(
        "Pull",
        format!("The back row rises by {back} mm, the sides by {sides} mm and the middle sinks by {dish} mm."),
    );
    // Rows from front (0) to back (3), columns from side to side.
    net.change(|[i, j, _], p| {
        let side = (j as f64 - 1.0).abs();
        let rise = [0.0, 0.0, 0.15, 1.0][i] * back;
        let flank = [0.0, 0.9, 1.0, 0.6][i] * sides * side;
        let hollow = [0.0, 1.0, 0.8, 0.0][i] * (1.0 - side) * -dish * 1.8;
        let nose = if i == 0 { -18.0 * side } else { 0.0 };
        p + Vec3::Z * (rise + flank + hollow + nose)
    })?;
    let seat = reshape(&mut stage.shapes, &flat, &net, WITHIN)?;
    stage.note("Largest distance to the exact shape", seat.gap, "mm");
    let seat = seat.body;

    stage.step("Stem", "A round pad bent by the same net, so that it fits the underside, on a tube and a foot.");
    let disc = circle(at(LONG / 2.0, 0.0), 45.0);
    let pad = raise(&mut stage.shapes, &level(-SHEET / 2.0 - PAD), &[disc], PAD)?;
    let pad = reshape(&mut stage.shapes, &pad, &net, WITHIN)?.body;
    // Where the underside of the sheet is in the middle of the seat.
    let under = net.place(Vec3::new(LONG / 2.0, 0.0, -SHEET / 2.0));
    let foot = under.z - 130.0;
    let top = Vec3::new(under.x, 0.0, under.z - PAD / 2.0);
    let stem = rod(&mut stage.shapes, Vec3::new(under.x, 0.0, foot), top, 17.0)?;
    let stem = cut(&stage.shapes, &stem, &[&pad])?;
    let base = rod(&mut stage.shapes, Vec3::new(under.x, 0.0, foot - 10.0), Vec3::new(under.x, 0.0, foot), 80.0)?;

    // The back of the seat to the far side, so that one looks into the hollow.
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let round = turn(&up, FRAC_PI_2)?;
    for (name, look, body) in
        [("Seat", Look::Red, seat), ("Pad", Look::Steel, pad), ("Stem", Look::Steel, stem), ("Foot", Look::Black, base)]
    {
        let body = moved(&mut stage.shapes, &body, &round)?;
        stage.show(name, look, body)?;
    }
    let aside = Matrix { origin: Vec3::new(WIDE + 40.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let blank = moved(&mut stage.shapes, &flat, &round.then(&aside))?;
    stage.show("Flat sheet", Look::Grey, blank)?;
    let volume = measure(&stage.shapes, &flat)?.volume;
    stage.note("Volume of the flat sheet", volume, "mm³");

    if values.is_on("net")? {
        let turned = |p: Vec3| Vec3::new(-p.y, p.x, p.z);
        let mut points = Vec::new();
        let mut links = Vec::new();
        for i in 0..POINTS[0] {
            for j in 0..POINTS[1] {
                let Some(p) = net.point([i, j, 1]) else { continue };
                points.push(turned(p));
                for next in [net.point([i + 1, j, 1]), net.point([i, j + 1, 1])].into_iter().flatten() {
                    links.push(line(turned(p), turned(next))?);
                }
            }
        }
        let balls = dots(&mut stage.shapes, &points, 6.0)?;
        stage.tool("Control points", balls)?;
        let lines = wires(&mut stage.shapes, &links, 1.2)?;
        stage.tool("Net", lines)?;
    }
    Ok(())
}

/// The flat sheet: x from front to back, y across, z through the sheet about z = 0.
fn sheet(shapes: &mut Shapes) -> Result<Body> {
    let half = WIDE / 2.0;
    let mut borders = vec![rounded_rectangle(at(0.0, -half), at(LONG, half), 100.0)?];
    for x in [95.0, 155.0] {
        for y in [-75.0, 75.0] {
            borders.push(round_hole(at(x, y), 11.0));
        }
    }
    raise(shapes, &level(-SHEET / 2.0), &borders, SHEET)
}
