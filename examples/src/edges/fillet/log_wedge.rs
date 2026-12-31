// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A splitting wedge: its cutting edge is almost a knife, and its faces go on into each other with a bend of a few degrees.

use super::{round, same};
use crate::draw::{at, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "log_wedge",
    name: "Splitting wedge for logs",
    about: "A wedge that is driven into a log. The edge that cuts is thin, and a very small rounding keeps it from breaking \
            out. Behind it the flanks go on with a bend of a few degrees, which a very large radius smooths so that wood \
            does not catch there. Both roundings are at the limits of what an edge can be.",
    look_at: "The small slice in front is the tip, five times as large: see how round the knife edge is. Follow the flanks \
              to the two bends; the wide rounding takes the kink away. The sharp wedge behind it has both kinks.",
    variants: &["edge that is almost smooth or almost a knife"],
    settings: &[
        Setting::angle("tip", "Angle of the cutting edge", 20.0, 14.0, 25.0),
        Setting::angle("bend", "Bend of the flanks", 5.0, 2.0, 7.0),
        Setting::length("knife", "Radius at the cutting edge", 0.5, 0.5, 1.5),
        Setting::length("soft", "Radius at the bends", 120.0, 60.0, 200.0),
    ],
    build,
};

/// Length of the wedge, where the flanks bend, and half the width.
const LONG: f64 = 160.0;
const BEND: f64 = 45.0;
const HALF: f64 = 24.0;
/// How much of the tip is shown again, and how many times as large.
const SLICE: f64 = 14.0;
const LARGE: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tip, bend) = (values.angle("tip")?, values.angle("bend")?);
    let (knife, soft) = (values.number("knife")?, values.number("soft")?);
    let steep = BEND * (tip / 2.0).tan();
    let back = steep + (LONG - BEND) * (tip / 2.0 - bend).tan();

    stage.step("Wedge", "The side view, two flanks that bend once, pushed across the width of 48 mm.");
    let outline = polygon(&[at(0.0, 0.0), at(BEND, -steep), at(LONG, -back), at(LONG, back), at(BEND, steep)])?;
    let upright = Frame { origin: Vec3::Y * HALF, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let blank = raise(&mut stage.shapes, &upright, &[outline], 2.0 * HALF)?;
    let eye = rod(&mut stage.shapes, Vec3::new(LONG - 22.0, -40.0, 0.0), Vec3::new(LONG - 22.0, 40.0, 0.0), 6.0)?;
    let blank = cut(&stage.shapes, &blank, &[&eye])?;
    stage.before("Wedge with sharp edges", blank.clone())?;

    stage.step("Cutting edge", format!("{knife} mm on an edge of {:.0} degrees.", tip.to_degrees()));
    let edge = |p: Vec3| same(p.x, 0.0);
    let body = round(&mut stage.shapes, &blank, &[(&edge, knife)])?;

    stage.step("Bends", format!("{soft} mm where the flanks turn by {:.0} degrees.", bend.to_degrees()));
    let bends = |p: Vec3| same(p.x, BEND) && same(p.y, 0.0);
    let body = round(&mut stage.shapes, &body, &[(&bends, soft)])?;
    // By hand: the area between the sharp corner and the arc, times the width.
    let area = |ball: f64, open: f64| ball * ball * (1.0 / (open / 2.0).tan() - (PI - open) / 2.0);
    let lost = measure(&stage.shapes, &blank)?.volume - measure(&stage.shapes, &body)?.volume;
    let wanted = 2.0 * HALF * (area(knife, tip) + 2.0 * area(soft, PI - bend));
    stage.proof("Material that the roundings take away", lost, "mm³", wanted);
    stage.note("Length of the tip that the small rounding takes", knife / (tip / 2.0).sin() - knife, "mm");

    stage.step("Tip, enlarged", "The first 14 mm, five times as large and 5 mm thick, to see the shape of the edge.");
    let (thin, piece) = enlarged(&mut stage.shapes, tip, knife)?;
    stage.before("Sharp tip, five times as large", thin)?;
    stage.show("Wedge", Look::Steel, body)?;
    stage.show("Tip, five times as large", Look::Yellow, piece)?;

    stage.step("Sharp one behind it", "The same wedge with its sharp edges, to compare.");
    let away = Matrix { origin: Vec3::new(0.0, 75.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &blank, &away)?;
    stage.show("Wedge with sharp edges, behind it", Look::Grey, twin)
}

/// The first millimetres five times as large in front of the wedge, sharp and with its edge rounded.
fn enlarged(shapes: &mut Shapes, tip: f64, knife: f64) -> Result<(Body, Body)> {
    let high = SLICE * LARGE * (tip / 2.0).tan();
    let outline = polygon(&[at(0.0, 0.0), at(SLICE * LARGE, -high), at(SLICE * LARGE, high)])?;
    let front = Frame { origin: Vec3::new(-15.0, -70.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let sharp = raise(shapes, &front, &[outline], 5.0)?;
    let edge = |p: Vec3| same(p.x, -15.0);
    let rounded = round(shapes, &sharp, &[(&edge, LARGE * knife)])?;
    Ok((sharp, rounded))
}
