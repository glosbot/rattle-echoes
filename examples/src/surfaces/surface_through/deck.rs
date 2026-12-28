// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The deck of a skateboard through a grid of measured points.

use super::{between, farthest, sheet, shifted};
use crate::draw::{block, dots, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::{Ends, Way},
    cut, join,
    surface::SplineSurface,
};

pub(super) const EXAMPLE: Example = Example {
    key: "deck",
    name: "Skateboard deck through a grid of points",
    about: "The shape of a skateboard deck is given as heights and widths at thirteen places along it, five points at each. \
            The operation lays one smooth surface through this open grid of 65 points. A second surface 4 mm \
            lower closes it to a solid, and trucks and wheels are set under it.",
    look_at: "The orange dots are the given points, and the deck goes through every one of them. Raise the nose or the \
              tail, or hollow the deck more, and watch the points and the surface move together.",
    variants: &["through a grid of points, open or closed"],
    settings: &[
        Setting::length("nose", "Height of the nose", 14.0, 4.0, 22.0),
        Setting::length("tail", "Height of the tail", 10.0, 4.0, 22.0),
        Setting::length("hollow", "Hollow across the deck", 3.5, 0.0, 6.0),
        Setting::length("width", "Width of the deck", 56.0, 46.0, 66.0),
    ],
    build,
};

/// Where the points lie along the deck, from the tail to the nose.
const ALONG: [f64; 13] = [-100.0, -93.0, -82.0, -68.0, -50.0, -26.0, 0.0, 26.0, 50.0, 68.0, 82.0, 93.0, 100.0];
/// The places across, as shares of half the width.
const ACROSS: [f64; 5] = [-1.0, -0.6, 0.0, 0.6, 1.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (nose, tail) = (values.number("nose")?, values.number("tail")?);
    let (hollow, half) = (values.number("hollow")?, values.number("width")? / 2.0);
    let points: Vec<Vec3> = ALONG
        .iter()
        .flat_map(|&x| ACROSS.iter().map(move |&s| point(x, s, half, hollow, if x > 0.0 { nose } else { tail })))
        .collect();
    stage.step("Points", "Thirteen places along the deck with five points across each: an open grid.");
    let marks = dots(&mut stage.shapes, &points, 2.6)?;
    stage.mark("Given points", marks)?;

    stage.step("Surface through the grid", "One smooth surface goes through all 65 points.");
    let along = Way { places: ALONG.to_vec(), ends: Ends::Open };
    let across = Way { places: ACROSS.to_vec(), ends: Ends::Open };
    let surface = SplineSurface::through_grid(&points, &along, &across).map_err(Error::refused)?;
    stage.proof("Greatest distance from the given points", farthest(&surface, &points), "mm", 0.0);

    stage.step("Deck", "The same surface 4 mm lower, and straight walls from border to border, sewn to a solid.");
    let top = sheet(&mut stage.shapes, &surface)?;
    stage.tool("Surface", top.clone())?;
    let deck = between(&mut stage.shapes, &surface, &shifted(&surface, -Vec3::Z * 4.0))?;
    stage.show("Deck", Look::Wood, deck)?;

    stage.step("Trucks and wheels", "Two axles on short feet, each with two wheels.");
    for (end, x) in [("Front", 52.0), ("Rear", -52.0)] {
        let truck = truck(&mut stage.shapes, x, half)?;
        stage.show(format!("{end} truck"), Look::Steel, truck)?;
        for (side, y) in [("left", 1.0), ("right", -1.0)] {
            let wheel = wheel(&mut stage.shapes, x, y * (half - 8.0), y)?;
            stage.show(format!("{end} {side} wheel"), Look::Red, wheel)?;
        }
    }
    Ok(())
}

/// One point of the grid: the ends bend up, the edges stand a little higher than the middle and the ends are narrower.
fn point(x: f64, across: f64, half: f64, hollow: f64, rise: f64) -> Vec3 {
    let end = ((x.abs() - 62.0) / 38.0).max(0.0);
    let narrow = (1.0 - 0.75 * ((x.abs() - 62.0) / 38.0).max(0.0).powi(2)).sqrt();
    Vec3::new(x, across * half * narrow, rise * end * end + hollow * across * across)
}

/// A foot under the deck with the axle through it.
fn truck(shapes: &mut Shapes, x: f64, half: f64) -> Result<Body> {
    let plate = block(shapes, Vec3::new(x - 8.0, -10.0, -7.0), Vec3::new(x + 8.0, 10.0, -5.0))?;
    let foot = block(shapes, Vec3::new(x - 3.0, -5.0, -14.0), Vec3::new(x + 3.0, 5.0, -6.0))?;
    let out = Vec3::Y * (half + 1.0);
    let axle = rod(shapes, Vec3::new(x, 0.0, -13.0) - out, Vec3::new(x, 0.0, -13.0) + out, 2.0)?;
    join(shapes, &[&plate, &foot, &axle])
}

/// A wheel on the axle, with a hollow for the nut. `side` is 1 on the left and -1 on the right.
fn wheel(shapes: &mut Shapes, x: f64, y: f64, side: f64) -> Result<Body> {
    let at = |y: f64| Vec3::new(x, y, -13.0);
    let tyre = rod(shapes, at(y - 4.5), at(y + 4.5), 7.5)?;
    let bore = rod(shapes, at(y - 10.0), at(y + 10.0), 2.2)?;
    let hollow = rod(shapes, at(y + side * 2.0), at(y + side * 9.0), 4.5)?;
    cut(shapes, &tyre, &[&bore, &hollow])
}
