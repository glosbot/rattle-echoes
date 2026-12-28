// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The shell of a computer mouse through a net of curves.

use super::{between, farthest, sheet};
use crate::draw::{at, block, border, level, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, common,
    curve::{Segment, Spline},
    cut,
    surface::patches::{through_net, whole},
};

pub(super) const EXAMPLE: Example = Example {
    key: "mouse",
    name: "Computer mouse from a net of curves",
    about: "The top of a mouse is drawn as three curves along it and five curves across it, like the ribs of a basket. The \
            operation lays one surface through the whole net (a Gordon surface). A second net inside makes it a shell, \
            with a slot for the wheel and a slit between the two buttons, on a flat base.",
    look_at: "The orange curves are the given ones: the surface goes through all eight along their whole length. Raise \
              the hump or widen the sides and the surface follows its curves.",
    variants: &["through a net of curves (Gordon)"],
    settings: &[
        Setting::length("hump", "Height of the hump", 40.0, 30.0, 48.0),
        Setting::length("sides", "Bulge of the sides", 38.0, 30.0, 44.0),
        Setting::length("waist", "Waist where the thumb rests", 32.0, 24.0, 38.0),
    ],
    build,
};

/// Half the length of the mouse.
const HALF: f64 = 55.0;
/// Where the curves across stand, as shares of the length.
const AT: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hump, sides, waist) = (values.number("hump")?, values.number("sides")?, values.number("waist")?);
    // The curves along are of degree 3 with x in even steps, so that every curve meets them at the same share.
    let widths = [16.0, sides + 4.0, waist, 14.0];
    let heights = [6.0, hump, hump * 0.85, 4.5];
    stage.step("Curves along", "The left edge, the ridge over the top and the right edge.");
    let (along, across) = net(&widths, &heights);
    stage.step("Curves across", "Five arches, each from one edge over the ridge to the other.");
    let given: Vec<Segment> = along.iter().chain(&across).cloned().collect();
    let lines = wires(&mut stage.shapes, &given, 1.1)?;
    stage.mark("Given curves", lines)?;

    stage.step("Surface through the net", "One surface goes through all eight curves.");
    let laid = through_net(&along, &across, 0.001)?;
    let places: Vec<Vec3> = given
        .iter()
        .flat_map(|c| (0..=40).map(move |i| c.curve.point(c.start + (c.end - c.start) * f64::from(i) / 40.0)))
        .collect();
    stage.proof("Greatest distance from the given curves", farthest(&laid.surface, &places), "mm", 0.0);
    let top = sheet(&mut stage.shapes, &laid.surface)?;
    stage.tool("Surface", top.clone())?;

    stage.step(
        "Shell",
        "A second net 2 mm inside, rims between the two, a slot for the wheel and a slit between buttons.",
    );
    let (inner_along, inner_across) = net(&widths.map(|w| w - 2.0), &heights.map(|h| h - 2.0));
    let inner = through_net(&inner_along, &inner_across, 0.001)?;
    let shell = between(&mut stage.shapes, &laid.surface, &inner.surface)?;
    let slot = block(&mut stage.shapes, Vec3::new(20.0, -4.5, 8.0), Vec3::new(38.0, 4.5, 70.0))?;
    let slit = block(&mut stage.shapes, Vec3::new(37.0, -0.9, 3.0), Vec3::new(70.0, 0.9, 70.0))?;
    let shell = cut(&stage.shapes, &shell, &[&slot, &slit])?;
    // The shell is made in two parts that meet in a fine line across: the palm rest and the buttons.
    for (name, look, from, to) in [("Palm rest", Look::Aluminium, -80.0, 5.0), ("Buttons", Look::White, 5.6, 80.0)] {
        let zone = block(&mut stage.shapes, Vec3::new(from, -60.0, -10.0), Vec3::new(to, 60.0, 80.0))?;
        let part = common(&stage.shapes, &[&shell, &zone])?;
        stage.show(name, look, part)?;
    }

    stage.step("Wheel and base", "A wheel in the slot and a base plate with the outline of the two edges.");
    let height = value(&heights, (29.0 + HALF) / (2.0 * HALF));
    let wheel = wheel(&mut stage.shapes, height)?;
    stage.show("Wheel", Look::Black, wheel)?;
    let (first, last) = (widths[0], widths[3]);
    let outline = border([
        along[0].clone(),
        line(at(HALF, -last), at(HALF, last))?,
        along[2].reversed(),
        line(at(-HALF, first), at(-HALF, -first))?,
    ]);
    let base = raise(&mut stage.shapes, &level(-5.0), &[outline], 4.7)?;
    stage.show("Base", Look::Black, base)
}

/// The three curves along and the five across, for these widths and heights of the control points.
fn net(widths: &[f64; 4], heights: &[f64; 4]) -> (Vec<Segment>, Vec<Segment>) {
    let along = |side: f64, tall: bool| {
        let points = (0..4).map(|i| {
            let z = if tall { heights[i] } else { 0.0 };
            Vec3::new(-HALF + 2.0 * HALF * i as f64 / 3.0, side * widths[i], z)
        });
        bezier(points.collect())
    };
    let across = AT.iter().map(|&t| {
        let (x, width) = (-HALF + 2.0 * HALF * t, value(widths, t));
        let top = value(heights, t) * 4.0 / 3.0;
        bezier(vec![
            Vec3::new(x, -width, 0.0),
            Vec3::new(x, -width, top),
            Vec3::new(x, width, top),
            Vec3::new(x, width, 0.0),
        ])
    });
    (vec![along(-1.0, false), along(0.0, true), along(1.0, false)], across.collect())
}

fn wheel(shapes: &mut Shapes, height: f64) -> Result<Body> {
    let middle = Vec3::new(29.0, 0.0, height - 5.0);
    rod(shapes, middle - Vec3::Y * 3.5, middle + Vec3::Y * 3.5, 7.5)
}

/// The curve of degree 3 with these four control points.
fn bezier(points: Vec<Vec3>) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    whole(Spline { degree: 3, knots, points, weights: Vec::new() })
}

/// What a curve of degree 3 with these four numbers gives at the share t.
fn value(numbers: &[f64; 4], t: f64) -> f64 {
    let s = 1.0 - t;
    s * s * s * numbers[0] + 3.0 * s * s * t * numbers[1] + 3.0 * s * t * t * numbers[2] + t * t * t * numbers[3]
}
