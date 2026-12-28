// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An egg tray near a wave function.

use super::{between, farthest, shifted};
use crate::draw::{at, border, dots, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    measure,
    solid::{Revolve, revolve},
    surface::SplineSurface,
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "egg_tray",
    name: "Egg tray near a wave function",
    about: "An egg tray is a wave in two directions: round hills with a cup between each four. The operation takes this \
            function and makes a surface near it, as a spline whose control points lie on the function. Such a surface \
            never swings beyond the values of the function, so the hills are a little lower and the cups less deep.",
    look_at: "The orange dots are places where the function is zero, half way down the slopes. There the surface meets the \
              function exactly. Divide each half wave into more parts and the hills grow towards the full height of the function.",
    variants: &["near a function"],
    settings: &[
        Setting::length("depth", "Height of the wave", 11.0, 8.0, 11.0),
        Setting::count("cups", "Cups along", 4, 3, 4),
        Setting::count("fineness", "Parts per half wave", 2, 2, 3),
    ],
    build,
};

/// From one cup to the next.
const PITCH: f64 = 44.0;
/// Rows of cups.
const ROWS: u32 = 3;
/// The radius and the height of an egg.
const EGG: (f64, f64) = (15.0, 40.0);
/// How thick the tray is.
const WALL: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let depth = values.number("depth")?;
    // An even number of parts to each wave, so that the zeros stay where they are.
    let (cups, parts) = (values.count("cups")?, 2 * values.count("fineness")?);
    let wave = TAU / PITCH;
    let height = move |x: f64, y: f64| depth * ((wave * x).cos() + (wave * y).cos()) / 2.0;
    let (long, wide) = (f64::from(cups) * PITCH, f64::from(ROWS) * PITCH);
    stage.step("Function", "A height that rises and falls with a cosine along and across, one wave for each cup.");
    // Where the function is zero, away from the rim: a quarter of a wave beside every cup, along and across.
    let quarter = |i: u32| (f64::from(i) + 0.5) * PITCH / 2.0;
    let known: Vec<Vec3> = (1..2 * cups - 1)
        .flat_map(|i| (1..2 * ROWS - 1).map(move |j| (quarter(i), quarter(j))))
        .map(|(x, y)| Vec3::new(x, y, height(x, y)))
        .collect();
    let marks = dots(&mut stage.shapes, &known, 3.0)?;
    stage.mark("Places where the function is zero", marks)?;

    stage.step("Surface near the function", "Each wave is divided into equal parts, along and across.");
    let spans = [(cups * parts) as usize, (ROWS * parts) as usize];
    let surface = SplineSurface::near_function((0.0, long), (0.0, wide), spans, |x, y| Vec3::new(x, y, height(x, y)))
        .map_err(Error::refused)?;
    stage.proof("Greatest distance of the surface from the dots", farthest(&surface, &known), "mm", 0.0);
    // At a knot away from the rim, a cubic spline keeps of a cosine the share (2 + cos of the step) / 3.
    let share = (2.0 + (TAU / f64::from(parts)).cos()) / 3.0;
    let hill = surface.point(PITCH, PITCH).z;
    stage.proof("Height of a hill inside the tray", hill, "mm", depth * share);
    stage.note("Height of the function there", depth, "mm");

    stage.step("Tray", "The same surface 1.5 mm lower, and straight walls around, sewn to a solid.");
    let tray = between(&mut stage.shapes, &surface, &shifted(&surface, -Vec3::Z * WALL))?;
    // Straight down the wall is equally thick everywhere, so that the volume is that of a flat plate.
    stage.proof("Volume of the tray", measure(&stage.shapes, &tray)?.volume, "mm³", WALL * long * wide);
    stage.show("Tray", Look::Green, tray)?;

    stage.step("Eggs", "Three eggs in the back row, each set as low as it goes without touching the wall.");
    let egg = egg(&mut stage.shapes)?;
    for (number, i) in [(1, 0), (2, 1), (3, cups - 1)] {
        let (x, y) = ((f64::from(i) + 0.5) * PITCH, wide - PITCH / 2.0);
        let low = rest(&surface, &egg.1, x, y);
        stage.note(format!("Foot of egg {number} above the bottom of its cup"), low - surface.point(x, y).z, "mm");
        let place = echoes_kernel::Matrix { origin: Vec3::new(x, y, low), ..Matrix::IDENTITY };
        let body = echoes_kernel::moved(&mut stage.shapes, &egg.0, &place)?;
        stage.show(format!("Egg {number}"), Look::White, body)?;
    }
    Ok(())
}

/// An egg that stands on its blunt end at the origin, and the outline it is turned from.
fn egg(shapes: &mut Shapes) -> Result<(Body, Segment)> {
    let (r, h) = EGG;
    let points = [at(0.0, 0.0), at(r * 0.82, h * 0.13), at(r, h * 0.42), at(r * 0.7, h * 0.8), at(0.0, h)];
    let spline = Spline::through(&points, Some(Vec3::X), Some(-Vec3::X)).map_err(Error::argument)?;
    let (start, end) = spline.domain();
    let side = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let outline = border([side.clone(), line(at(0.0, h), at(0.0, 0.0))?]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    Ok((revolve(shapes, &turn)?, side))
}

/// How high an egg has to stand in the cup about (x, y) to keep 0.5 mm above the surface everywhere.
fn rest(surface: &SplineSurface, side: &Segment, x: f64, y: f64) -> f64 {
    let mut low = f64::NEG_INFINITY;
    for i in 0..=60 {
        let t = side.start + (side.end - side.start) * f64::from(i) / 60.0;
        let on = side.curve.point(t);
        for k in 0..48 {
            let angle = TAU * f64::from(k) / 48.0;
            // u and v of this surface are x and y, so this is the height under this point of the egg.
            let under = surface.point(x + on.x * angle.cos(), y + on.x * angle.sin()).z;
            low = low.max(under + 0.5 - on.y);
        }
    }
    low
}
