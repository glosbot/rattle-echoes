// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round trivet with a pattern of rings, made from one slanted cell that repeats.

use super::placed;
use crate::draw::{at, circle, level, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::pattern::{periodic, repeated_cell};
use echoes_kernel::{Body, Result, Shapes, Vec3, intersect, join, measure};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "trivet",
    name: "Trivet with a pattern of rings",
    about: "Rings that reach to the middle of their neighbours make a pattern of petals. One ring is six times as large as \
            the cell in which it stands. Cut so that everything outside comes back in, that small cell holds the whole \
            pattern, and its copies stand beside each other without a seam. The two steps have 60 degrees between them.",
    look_at: "In front the slanted cell in blue, and beside it four of them with small gaps: the lines go on from one to \
              the next. Behind the trivet, cut out of one body of many cells. The ring that all of it comes from can be \
              switched on.",
    variants: &["cut so that copies fit without a gap"],
    settings: &[
        Setting::length("step", "From ring to ring", 30.0, 24.0, 36.0),
        Setting::length("wide", "Width of a ring", 3.0, 2.0, 4.0),
        Setting::length("high", "Height", 7.0, 4.0, 12.0),
        Setting::length("gap", "Gap between the four copies", 4.0, 1.0, 10.0),
    ],
    build,
};

/// Outer radius of the trivet and the width of its rim.
const ROUND: f64 = 80.0;
const RIM: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (step, wide) = (values.number("step")?, values.number("wide")?);
    let (high, gap) = (values.number("high")?, values.number("gap")?);

    stage.step("One ring", "Its middle line goes through the middles of the six rings around it.");
    let ring = ring(&mut stage.shapes, step + wide / 2.0, step - wide / 2.0, high)?;
    stage.before("One ring", ring.clone())?;

    stage.step("Cell", "Everything outside of the slanted cell comes back in, moved by whole steps.");
    let steps = [Vec3::X * step, Vec3::new(0.5, 0.75_f64.sqrt(), 0.0) * step];
    // The sides lie in the middle between the places where rings cross
    let low = (steps[0] + steps[1]) * -0.5;
    let cell = periodic(&mut stage.shapes, &ring, low, &steps)?;
    let sizes = measure(&stage.shapes, &cell)?;
    let front = Vec3::new(-55.0, -ROUND - 2.0 * step - 10.0, 0.0);
    let single = placed(stage, &cell, front)?;
    stage.show("Cell", Look::Blue, single)?;
    for (number, (i, j)) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
        let apart = (steps[0] * i + steps[1] * j) * (1.0 + gap / step);
        let copy = placed(stage, &cell, front + Vec3::X * (2.0 * step) + apart)?;
        stage.show(format!("Copy {}", number + 1), Look::Yellow, copy)?;
    }

    stage.step("Repeat", "So many cells as the trivet needs, as one body.");
    // The slanted sides are the nearest ones
    let half = (ROUND / step / 0.75_f64.sqrt()).ceil() + 1.0;
    let counts = [2 * half as u32; 2];
    let first = (steps[0] + steps[1]) * -half;
    let sheet = repeated_cell(&mut stage.shapes, &cell, low, &steps, &counts)?;
    let copies = f64::from(counts[0] * counts[1]);
    stage.proof("Volume of all cells", measure(&stage.shapes, &sheet)?.volume, "mm³", copies * sizes.volume);
    let sheet = placed(stage, &sheet, first)?;
    stage.before("All cells", sheet.clone())?;

    stage.step("Trivet", "A round piece of it with a rim.");
    let disc = raise(&mut stage.shapes, &level(0.0), &[circle(at(0.0, 0.0), ROUND - RIM / 2.0)], high)?;
    let inner = intersect(&stage.shapes, &sheet, &disc)?;
    let rim = self::ring(&mut stage.shapes, ROUND, ROUND - RIM, high)?;
    let trivet = join(&stage.shapes, &[&inner, &rim])?;
    let open = 1.0 - measure(&stage.shapes, &trivet)?.volume / (PI * ROUND * ROUND * high);
    stage.note("Part of the trivet that is open", open, "");
    stage.show("Trivet", Look::Brass, trivet)
}

fn ring(shapes: &mut Shapes, outer: f64, inner: f64, high: f64) -> Result<Body> {
    let middle = at(0.0, 0.0);
    raise(shapes, &level(0.0), &[circle(middle, outer), round_hole(middle, inner)], high)
}
