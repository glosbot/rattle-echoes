// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wrought garden gate whose square bars are twisted in their middle, left and right in turn.

use crate::draw::{at, block, level, polygon, raise, rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    deform::{Between, twist},
    measure, moved,
    solid::{End, cone, sphere},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "gate",
    name: "Twisted garden gate",
    about: "The bars of a wrought gate are square steel rods, twisted while hot in their middle part. A twist only turns \
            each cross-section, so a bar keeps its volume, and its two ends stay square to the rails.",
    look_at: "The bars are twisted to the left and to the right in turn, and each has a collar where the twist begins and \
              ends. A plain bar lies behind the gate for comparison. Change the number of quarter turns and the part that \
              is twisted.",
    variants: &["twist"],
    settings: &[
        Setting::count("quarters", "Quarter turns", 4, 2, 6),
        Setting::length("part", "Length of the twisted part", 240.0, 160.0, 300.0),
        Setting::length("side", "Side of the square bars", 12.0, 9.0, 14.0),
        Setting::count("bars", "Bars", 5, 3, 7),
    ],
    build,
};

/// Height of the bars, of the two rails, and the distance from one bar to the next.
const HIGH: f64 = 440.0;
const RAILS: [f64; 2] = [30.0, 370.0];
const RAIL: f64 = 16.0;
const APART: f64 = 52.0;
/// The twisted faces lie this near to the exact shape.
const WITHIN: f64 = 2e-3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (quarters, part) = (values.count("quarters")?, values.number("part")?);
    let (side, bars) = (values.number("side")?, values.count("bars")?);
    let middle = (RAILS[0] + RAILS[1] + RAIL) / 2.0;
    let (from, to) = (middle - part / 2.0, middle + part / 2.0);

    stage.step("Bar", format!("A square rod {side} x {side} mm, {HIGH} mm long, standing upright."));
    let half = side / 2.0;
    let bar = block(&mut stage.shapes, Vec3::new(-half, -half, 0.0), Vec3::new(half, half, HIGH))?;
    stage.step(
        "Twist",
        format!("Between {from} and {to} mm the cross-section turns by {quarters} quarter turns, in the next bar the other way."),
    );
    let angle = f64::from(quarters) * FRAC_PI_2;
    let right = twist(&mut stage.shapes, &bar, &Between { frame: Frame::WORLD, from, to }, angle, WITHIN)?.body;
    // Mirrored, the same bar turns the other way round.
    let flip = echoes_kernel::mirror(&Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })?;
    let left = moved(&mut stage.shapes, &right, &flip)?;
    let whole = measure(&stage.shapes, &right)?.volume;
    stage.proof("Volume of a twisted bar", whole, "mm³", side * side * HIGH);

    stage.step("Collars", "A thick square ring on the straight bar at each end of the twisted part.");
    let collar = ring(&mut stage.shapes, side)?;
    stage.step("Gate", "The bars stand in two flat rails; each ends in a ball or a point.");
    let width = APART * f64::from(bars + 1);
    let mut twisted = Vec::new();
    let mut collars = Vec::new();
    let mut tips = Vec::new();
    let mut places = Vec::new();
    for k in 0..bars {
        let x = APART * f64::from(k + 1);
        let shift = Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY };
        places.push(x);
        twisted.push(moved(&mut stage.shapes, if k % 2 == 0 { &right } else { &left }, &shift)?);
        for height in [from - 10.0, to] {
            let up = Matrix { origin: Vec3::new(x, 0.0, height), ..Matrix::IDENTITY };
            collars.push(moved(&mut stage.shapes, &collar, &up)?);
        }
        // Points on the odd bars, balls on the even ones.
        let top = Vec3::new(x, 0.0, HIGH);
        tips.push(if k % 2 == 0 {
            let base = End { centre: top, radius: side * 0.8 };
            cone(&mut stage.shapes, base, End { centre: top + Vec3::Z * 2.6 * side, radius: 0.0 })?
        } else {
            sphere(&mut stage.shapes, top + Vec3::Z * side * 0.6, side * 0.75)?
        });
    }
    let frame = frame(&mut stage.shapes, width, side, &places)?;
    stage.show("Frame and rails", Look::Black, frame)?;
    stage.show("Twisted bars", Look::Black, together(&twisted)?)?;
    stage.show("Collars", Look::Brass, together(&collars)?)?;
    stage.show("Tips", Look::Brass, together(&tips)?)?;
    let beside = Matrix { origin: Vec3::new(-55.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let plain = moved(&mut stage.shapes, &bar, &beside)?;
    stage.show("Plain bar, not twisted", Look::Grey, plain)
}

/// A collar 10 mm high around a bar that stands on the z axis.
fn ring(shapes: &mut Shapes, side: f64) -> Result<Body> {
    let (out, half) = (side * 0.95, side / 2.0);
    let outer = rectangle(at(-out, -out), at(out, out))?;
    let hole = polygon(&[at(-half, -half), at(-half, half), at(half, half), at(half, -half)])?;
    raise(shapes, &level(0.0), &[outer, hole], 10.0)
}

/// Two posts and two rails with a square hole for every bar.
fn frame(shapes: &mut Shapes, width: f64, side: f64, places: &[f64]) -> Result<Body> {
    let half = side / 2.0;
    let mut parts = Vec::new();
    for height in RAILS {
        let mut borders = vec![rectangle(at(0.0, -half - 3.0), at(width, half + 3.0))?];
        for &x in places {
            let corners = [at(x - half, -half), at(x - half, half), at(x + half, half), at(x + half, -half)];
            borders.push(polygon(&corners)?);
        }
        parts.push(raise(shapes, &level(height), &borders, RAIL)?);
    }
    for x in [0.0, width] {
        let post = block(shapes, Vec3::new(x - 14.0, -14.0, -20.0), Vec3::new(x + 14.0, 14.0, HIGH + 10.0))?;
        let cap = sphere(shapes, Vec3::new(x, 0.0, HIGH + 22.0), 14.0)?;
        parts.push(cap);
        for rail in &mut parts[..2] {
            *rail = cut(shapes, rail, &[&post])?;
        }
        parts.push(post);
    }
    together(&parts)
}
