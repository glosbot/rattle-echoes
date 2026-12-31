// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Connecting rods of an engine: one is drawn, the longer one is the same rod with its shank stretched.

use crate::draw::{at, block, border, circle, level, line, raise, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, common, cut,
    deform::{Between, stretch},
    join, measure, moved,
};

pub(super) const EXAMPLE: Example = Example {
    key: "rods",
    name: "Connecting rods of two lengths",
    about: "An engine with a longer stroke needs a longer connecting rod with the same two bearings. Only the middle of \
            the shank is stretched: both eyes, their bores and their bolts stay exactly as they are and move apart.",
    look_at: "The rod as drawn lies in front, the stretched one behind it, with pins in the eyes. The middle part that is \
              stretched is yellow on each. Change the factor and the holes in the shank.",
    variants: &["stretch a middle part"],
    settings: &[
        Setting::factor("factor", "Length of the middle part", 1.6, 0.5, 2.2),
        Setting::count("holes", "Holes in the middle part", 2, 0, 3),
        Setting::length("middle", "Length of the part that is stretched", 30.0, 20.0, 36.0),
        Setting::switch("marks", "Colour the part that is stretched", true),
    ],
    build,
};

/// Distance of the two eyes, their radii and bores, and the thickness.
const APART: f64 = 110.0;
const BIG: [f64; 2] = [30.0, 19.0];
const SMALL: [f64; 2] = [17.0, 9.0];
const THICK: f64 = 18.0;
/// Half the width of the shank, the thickness of its web and the width of each flange.
const SHANK: f64 = 11.0;
const WEB: f64 = 5.0;
const FLANGE: f64 = 3.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (factor, holes, middle) = (values.number("factor")?, values.count("holes")?, values.number("middle")?);
    // The part to stretch lies in the middle of the straight shank.
    let centre = 64.0;
    let (from, to) = (centre - middle / 2.0, centre + middle / 2.0);

    stage.step("Rod", "Two eyes and a shank with a flange along each edge, forged in one piece, with their bores.");
    let part = drawn(&mut stage.shapes, holes, [from, to])?;
    stage.step(
        "Stretch",
        format!("The piece from {from} to {to} mm is made {factor} times as long; the small eye moves along."),
    );
    // z of this frame runs along the rod, which lies along x.
    let along = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let long = stretch(&mut stage.shapes, &part, &Between { frame: along, from, to }, factor)?;
    // A second way: the volume grows by (factor - 1) times that of the piece which is stretched.
    let slice = block(&mut stage.shapes, Vec3::new(from, -40.0, -20.0), Vec3::new(to, 40.0, 20.0))?;
    stage.tool("Part that is stretched", slice.clone())?;
    let inside = common(&stage.shapes, &[&part, &slice])?;
    let piece = measure(&stage.shapes, &inside)?.volume;
    let (old, new) = (measure(&stage.shapes, &part)?, measure(&stage.shapes, &long)?);
    stage.proof("Volume of the stretched rod", new.volume, "mm³", old.volume + (factor - 1.0) * piece);
    stage.proof(
        "Length of the stretched rod",
        new.high.x - new.low.x,
        "mm",
        BIG[0] + APART + (factor - 1.0) * middle + SMALL[0],
    );

    stage.step("Side by side", "The rod as drawn in front, the stretched one behind, each with a pin in both eyes.");
    let behind = Matrix { origin: Vec3::Y * 80.0, ..Matrix::IDENTITY };
    for (name, body, y, more) in
        [("Rod as drawn", &part, 0.0, 0.0), ("Stretched rod", &long, 80.0, (factor - 1.0) * middle)]
    {
        let body = if y == 0.0 { body.clone() } else { moved(&mut stage.shapes, body, &behind)? };
        let look = if y == 0.0 { Look::Steel } else { Look::Aluminium };
        if values.is_on("marks")? {
            // The same rod in two bodies: the piece that is stretched, and the two ends that only move.
            let (a, b) = (Vec3::new(from, y - 40.0, -20.0), Vec3::new(to + more, y + 40.0, 20.0));
            let slab = block(&mut stage.shapes, a, b)?;
            let middle = common(&stage.shapes, &[&body, &slab])?;
            stage.show(format!("{name}: middle part"), Look::Yellow, middle)?;
            let ends = cut(&stage.shapes, &body, &[&slab])?;
            stage.show(format!("{name}: ends"), look, ends)?;
        } else {
            stage.show(name, look, body)?;
        }
        let mut pins = Vec::new();
        for (x, bore) in [(0.0, BIG[1]), (APART + more, SMALL[1])] {
            let low = Vec3::new(x, y, -THICK);
            pins.push(rod(&mut stage.shapes, low, low + Vec3::Z * (2.0 * THICK), bore - 0.1)?);
        }
        stage.show(format!("{name}: pins"), Look::Brass, together(&pins)?)?;
    }
    Ok(())
}

/// The rod flat on its side: the eyes on the x axis, the big one at the origin.
fn drawn(shapes: &mut Shapes, holes: u32, [from, to]: [f64; 2]) -> Result<Body> {
    let disc = |shapes: &mut Shapes, x: f64, radius: f64| {
        raise(shapes, &level(-THICK / 2.0), &[circle(at(x, 0.0), radius)], THICK)
    };
    let big = disc(shapes, 0.0, BIG[0])?;
    let small = disc(shapes, APART, SMALL[0])?;
    // The shank widens into both eyes.
    let outline = border([
        line(at(10.0, -22.0), at(40.0, -SHANK))?,
        line(at(40.0, -SHANK), at(88.0, -SHANK))?,
        line(at(88.0, -SHANK), at(APART - 5.0, -14.0))?,
        line(at(APART - 5.0, -14.0), at(APART - 5.0, 14.0))?,
        line(at(APART - 5.0, 14.0), at(88.0, SHANK))?,
        line(at(88.0, SHANK), at(40.0, SHANK))?,
        line(at(40.0, SHANK), at(10.0, 22.0))?,
        line(at(10.0, 22.0), at(10.0, -22.0))?,
    ]);
    let shank = raise(shapes, &level(-THICK / 2.0 + 1.5), &[outline], THICK - 3.0)?;
    let part = join(shapes, &[&big, &small, &shank])?;
    // A groove in each face of the shank leaves a web and two flanges.
    let mut cutters = Vec::new();
    for low in [WEB / 2.0, -THICK] {
        let slot = rectangle(at(36.0, -SHANK + FLANGE), at(92.0, SHANK - FLANGE))?;
        cutters.push(raise(shapes, &level(low), &[slot], THICK - WEB / 2.0)?);
    }
    for (x, radius) in [(0.0, BIG[1]), (APART, SMALL[1])] {
        let low = Vec3::new(x, 0.0, -THICK);
        cutters.push(rod(shapes, low, low + Vec3::Z * (2.0 * THICK), radius)?);
    }
    for k in 0..holes {
        let x = from + (to - from) * (f64::from(k) + 0.5) / f64::from(holes);
        let low = Vec3::new(x, 0.0, -THICK);
        cutters.push(rod(shapes, low, low + Vec3::Z * (2.0 * THICK), 3.6)?);
    }
    let part = cut(shapes, &part, &cutters.iter().collect::<Vec<_>>())?;
    Ok(part)
}
