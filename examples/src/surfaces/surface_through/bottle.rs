// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A drinking bottle through rings of points: the grid is closed around.

use super::{between, farthest};
use crate::draw::{dots, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::{Ends, Way},
    cut,
    surface::SplineSurface,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bottle",
    name: "Ribbed bottle through rings of points",
    about: "A bottle is given as rings of points at ten heights. The operation lays one smooth surface through them. The \
            grid is closed around, so that the surface meets itself without a seam that one could see, and it is open at \
            the foot and at the neck. The ribs twist because each ring is turned a little further than the one below.",
    look_at: "Every orange dot is a given point, and the wall goes through all of them. Change the number of ribs, their \
              depth and their twist. The cap floats above the neck.",
    variants: &["through a grid of points, open or closed"],
    settings: &[
        Setting::count("ribs", "Ribs around", 4, 3, 6),
        Setting::factor("depth", "Depth of the ribs", 0.15, 0.0, 0.2),
        Setting::angle("twist", "Twist of the ribs", 55.0, 0.0, 90.0),
    ],
    build,
};

/// The heights of the rings with their mean radius and how much of the ribs they have.
const RINGS: [(f64, f64, f64); 10] = [
    (0.0, 27.0, 0.4),
    (10.0, 31.0, 0.9),
    (32.0, 30.0, 1.0),
    (56.0, 29.0, 1.0),
    (80.0, 30.0, 1.0),
    (100.0, 30.0, 0.8),
    (117.0, 24.0, 0.3),
    (131.0, 15.0, 0.0),
    (141.0, 11.5, 0.0),
    (152.0, 11.5, 0.0),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (ribs, depth) = (values.count("ribs")?, values.number("depth")?);
    let twist = values.angle("twist")?;
    let around = (4 * ribs) as usize;
    // The rings, made smaller by `less` for the inside of the wall.
    let rings = |less: f64| -> Vec<Vec3> {
        RINGS
            .iter()
            .flat_map(|&(z, radius, share)| {
                (0..around).map(move |i| {
                    let angle = TAU * i as f64 / around as f64;
                    let rib = (f64::from(ribs) * (angle - twist * z / 120.0)).cos();
                    let r = radius * (1.0 + depth * share * rib) - less;
                    Vec3::new(r * angle.cos(), r * angle.sin(), z)
                })
            })
            .collect()
    };
    let points = rings(0.0);
    stage.step("Rings of points", "Ten rings, one above the other, with four points for each rib.");
    let marks = dots(&mut stage.shapes, &points, 2.0)?;
    stage.mark("Given points", marks)?;

    stage.step("Surface through the grid", "Closed around, open from the foot to the neck.");
    let up = Way { places: RINGS.iter().map(|ring| ring.0).collect(), ends: Ends::Open };
    let ring = Way::even(around, 0.0, 100.0, Ends::Ring);
    let through = |points: &[Vec3]| SplineSurface::through_grid(points, &up, &ring).map_err(Error::refused);
    let surface = through(&points)?;
    stage.proof("Greatest distance from the given points", farthest(&surface, &points), "mm", 0.0);

    stage.step(
        "Wall",
        "A second surface through rings 1.2 mm smaller, closed with a flat ring at the foot and at the neck.",
    );
    let wall = between(&mut stage.shapes, &surface, &through(&rings(1.2))?)?;
    stage.show("Bottle", Look::Blue, wall)?;

    stage.step("Cap", "A cap with flutes for the fingers, lifted off the neck.");
    let cap = cap(&mut stage.shapes, 166.0)?;
    stage.show("Cap", Look::White, cap)
}

fn cap(shapes: &mut Shapes, low: f64) -> Result<Body> {
    let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
    let shell = rod(shapes, at(0.0, 0.0, low), at(0.0, 0.0, low + 14.0), 15.0)?;
    let mut tools = vec![rod(shapes, at(0.0, 0.0, low - 2.0), at(0.0, 0.0, low + 11.5), 12.6)?];
    for flute in 0..20 {
        let angle = TAU * f64::from(flute) / 20.0;
        let (x, y) = (15.6 * angle.cos(), 15.6 * angle.sin());
        tools.push(rod(shapes, at(x, y, low - 2.0), at(x, y, low + 16.0), 1.4)?);
    }
    cut(shapes, &shell, &tools.iter().collect::<Vec<_>>())
}
