// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gem in the emerald cut, shown in the stages of its cutting, and set in a ring.

use super::bevel;
use crate::draw::{at, block, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, edge::BevelSize, join, measure, moved};
use std::f64::consts::SQRT_2;

pub(super) const EXAMPLE: Example = Example {
    key: "emerald",
    name: "Emerald-cut gem in a ring",
    about: "A gem in the step cut, made only with bevels from a plain block: first the four upright edges, then two \
            flat steps around the top and one deep slope around the bottom. The ring it sits in has bevelled rims too.",
    look_at: "Follow the four stones from left to right, each one more step of bevels. Where two bevels meet at a \
              corner of the stone they end in a sharp slanted line. Change the angle of the crown or of the underside.",
    variants: &[
        "same distance on both sides, straight edge",
        "circle: rim of a pin or hole",
        "distance and angle",
        "two bevels that meet in a mitre",
    ],
    settings: &[
        Setting::length("corner", "Cut of the four corners", 2.5, 2.0, 3.0),
        Setting::angle("crown", "Angle of the first step on top", 36.0, 28.0, 42.0),
        Setting::angle("under", "Angle of the underside", 45.0, 38.0, 50.0),
        Setting::length("step", "Width of the first step on top", 1.5, 1.0, 2.0),
    ],
    build,
};

/// Width and length of the stone, and the height of the band around it that stays upright.
const WIDTH: f64 = 9.0;
const LENGTH: f64 = 12.0;
const GIRDLE: f64 = 1.0;
/// How far the slope of the underside and the second step reach into the stone, measured level.
const UNDER: f64 = 3.2;
const SECOND: f64 = 0.9;
/// The ring: outer and inner radius and half its width.
const OUTER: f64 = 11.0;
const INNER: f64 = 9.0;
const BAND: f64 = 2.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (corner, step) = (values.number("corner")?, values.number("step")?);
    let (crown, under) = (values.angle("crown")?, values.angle("under")?);
    let below = UNDER * under.tan();
    let above = step * crown.tan();
    let top = below + GIRDLE + above;

    stage.step("Rough block", format!("A plain block of {WIDTH} x {LENGTH} x {top:.1} mm."));
    let low = Vec3::new(-WIDTH / 2.0, -LENGTH / 2.0, 0.0);
    let rough = block(&mut stage.shapes, low, Vec3::new(WIDTH / 2.0, LENGTH / 2.0, top))?;
    shown(stage, "Rough block", Look::Grey, &rough, -39.0)?;

    stage.step("Corners", format!("The four upright edges get a bevel of {corner} mm: the block now has eight sides."));
    let upright = |p: Vec3| (p.z - top / 2.0).abs() < 0.1;
    let any = |_: Vec3| true;
    let eight = bevel(&mut stage.shapes, &rough, &any, &[(&upright, BevelSize::Equal(corner))])?;
    shown(stage, "Eight sides", Look::Grey, &eight, -26.0)?;

    stage.step(
        "Slopes",
        format!(
            "Around the top a bevel of {step} mm at {} degrees to the top face, around the bottom one of {UNDER} mm at {} \
             degrees. A distance and an angle set both.",
            crown.to_degrees().round(),
            under.to_degrees().round()
        ),
    );
    let on_top = |p: Vec3| (p.z - top).abs() < 0.1;
    let on_bottom = |p: Vec3| p.z.abs() < 0.1;
    let slopes = [
        (&on_top as &dyn Fn(Vec3) -> bool, BevelSize::Angle { first: step, angle: crown, flipped: false }),
        (&on_bottom, BevelSize::Angle { first: UNDER, angle: under, flipped: false }),
    ];
    let level_faces = |p: Vec3| p.z < 0.1 || p.z > top - 0.1;
    let roof = bevel(&mut stage.shapes, &eight, &level_faces, &slopes)?;
    shown(stage, "First slopes", Look::Grey, &roof, -13.0)?;

    stage.step(
        "Second step",
        format!("A flatter bevel of {SECOND} mm runs around the top face: half the angle of the first one."),
    );
    let angle = crown / 2.0;
    let second = [(&on_top as &dyn Fn(Vec3) -> bool, BevelSize::Angle { first: SECOND, angle, flipped: false })];
    let stone = bevel(&mut stage.shapes, &roof, &level_faces, &second)?;

    // A step cut is a stack of level outlines, each the eight sides moved in by some distance.
    let area = WIDTH * LENGTH - 2.0 * corner * corner;
    let around = 2.0 * (WIDTH + LENGTH) - (8.0 - 4.0 * SQRT_2) * corner;
    let turns = 8.0 * (std::f64::consts::PI / 8.0).tan();
    let slab = |from: f64, to: f64, height: f64| {
        height * (area - around * (from + to) / 2.0 + turns * (from * from + from * to + to * to) / 3.0)
    };
    let cross = (step * crown.tan() - (step + SECOND) * angle.tan()) / (crown.tan() - angle.tan());
    let drop = (step - cross) * crown.tan();
    let volume = slab(UNDER, 0.0, below)
        + slab(0.0, 0.0, GIRDLE)
        + slab(0.0, cross, above - drop)
        + slab(cross, step + SECOND, drop);
    stage.proof("Volume of the cut stone", measure(&stage.shapes, &stone)?.volume, "mm³", volume);

    stage.step("Ring", "A flat band. Its four rims lose 0.6 mm, so that it does not scratch.");
    let shapes = &mut stage.shapes;
    let along = |y: f64| Vec3::new(0.0, y, 0.0);
    let band = rod(shapes, along(-BAND), along(BAND), OUTER)?;
    let drill = rod(shapes, along(-2.0 * BAND), along(2.0 * BAND), INNER)?;
    let band = cut(shapes, &band, &[&drill])?;
    let rims = |p: Vec3| (p.y.abs() - BAND).abs() < 0.1;
    let band = bevel(shapes, &band, &any, &[(&rims, BevelSize::Equal(0.6))])?;

    stage.step(
        "Seat",
        "An eight-sided collar on the ring, sloped below with two distances of its own, and the stone cut out of it.",
    );
    // The stone stands this high above the middle of the ring.
    let seat = OUTER + 0.3;
    let shapes = &mut stage.shapes;
    let (half, long, clip, low) = (WIDTH / 2.0 + 0.8, LENGTH / 2.0 + 0.8, corner + 0.3, OUTER - 1.3);
    let outline = polygon(&[
        at(clip - half, -long),
        at(half - clip, -long),
        at(half, clip - long),
        at(half, long - clip),
        at(half - clip, long),
        at(clip - half, long),
        at(-half, long - clip),
        at(-half, clip - long),
    ])?;
    let height = seat + below + GIRDLE - low;
    let collar = raise(shapes, &level(low), &[outline], height)?;
    let base = |p: Vec3| (p.z - low).abs() < 0.1;
    let taper = [(&base as &dyn Fn(Vec3) -> bool, BevelSize::Two { first: 2.6, second: height - 1.2, flipped: false })];
    let collar = bevel(shapes, &collar, &base, &taper)?;
    let set = raised(shapes, &stone, Vec3::new(0.0, 0.0, seat))?;
    let collar = cut(shapes, &collar, &[&set])?;
    let ring = join(shapes, &[&band, &collar])?;

    stage.step("Set the stone", "The finished stone, once loose and once in its ring.");
    shown(stage, "Finished stone", Look::Blue, &stone, 0.0)?;
    let aside = Vec3::new(18.0, 0.0, 0.0);
    let ring = raised(&mut stage.shapes, &ring, aside)?;
    stage.show("Ring", Look::Brass, ring)?;
    let set = raised(&mut stage.shapes, &set, aside)?;
    stage.show("Stone in the ring", Look::Blue, set)
}

fn raised(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}

/// A copy of a stage of the stone, in its place in the row.
fn shown(stage: &mut Stage, name: &str, look: Look, body: &Body, x: f64) -> Result<()> {
    let copy = raised(&mut stage.shapes, body, Vec3::new(x, -4.0, 0.0))?;
    stage.show(name, look, copy)
}
