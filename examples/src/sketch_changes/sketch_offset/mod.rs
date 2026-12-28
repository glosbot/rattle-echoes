// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves at a distance.

mod contour_hills;
mod cookie_cutter;
mod garden_pond;
mod marble_lanes;
mod open_theatre;

use crate::Example;
use crate::draw::{together, wires};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{Area, Border, Drawing, areas},
    solid::{Extrude, extrude},
};
use std::collections::HashSet;

pub(super) const ABOUT: &str = "Draws new curves at a distance beside the curves of a sketch: one side or both, with \
                                sharp, round or cut corners, and as a closed outline around an open curve.";

pub(super) const EXAMPLES: &[Example] = &[
    cookie_cutter::EXAMPLE,
    garden_pond::EXAMPLE,
    contour_hills::EXAMPLE,
    open_theatre::EXAMPLE,
    marble_lanes::EXAMPLE,
];

/// A place far outside of every drawing here: an offset towards it goes outwards.
const OUTSIDE: Vec3 = Vec3 { x: -4321.0, y: 54321.0, z: 0.0 };

/// The areas between these curves alone, without what lies in their holes.
fn within(drawing: &Drawing, curves: &[u32]) -> Result<Vec<Area>> {
    let curves = curves.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let all = areas(&Drawing { curves, ..drawing.clone() })?;
    let used = |border: &Border| border.iter().map(|(curve, _)| *curve).collect::<HashSet<u32>>();
    let holes: Vec<_> = all.iter().flat_map(|area| area.borders[1..].iter().map(used)).collect();
    Ok(all.into_iter().filter(|area| !holes.contains(&used(&area.borders[0]))).collect())
}

/// The areas between these curves as a plate from one height to another.
fn plate(shapes: &mut Shapes, drawing: &Drawing, curves: &[u32], [low, high]: [f64; 2]) -> Result<Body> {
    let mut bodies = Vec::new();
    for area in within(drawing, curves)? {
        let borders = &area.borders;
        let step = Extrude { place: area.place, borders, start: low, end: high, taper: [0.0; 2], solid: true };
        bodies.push(extrude(shapes, &step)?);
    }
    together(&bodies)
}

/// The exact curves with these numbers, lifted to a height.
fn lifted(drawing: &Drawing, curves: &[u32], height: f64) -> Result<Vec<Segment>> {
    let up = Matrix { origin: Vec3::new(0.0, 0.0, height), ..Matrix::IDENTITY };
    let one =
        |&curve: &u32| drawing.segment(curve)?.moved(&up).ok_or_else(|| Error::broken("a curve that cannot be lifted"));
    curves.iter().map(one).collect()
}

/// These curves as thin wires at a height, so that one sees what was drawn.
fn drawn(shapes: &mut Shapes, drawing: &Drawing, curves: &[u32], height: f64, thickness: f64) -> Result<Body> {
    wires(shapes, &lifted(drawing, curves, height)?, thickness)
}

/// The shortest way from any place of the new curves to the old ones, found by trying places. This does not use the
/// offset itself, so it can prove the distance.
fn nearest(drawing: &Drawing, old: &[u32], new: &[u32]) -> Result<f64> {
    const PLACES: u32 = 24;
    const COARSE: u32 = 200;
    let olds = lifted(drawing, old, 0.0)?;
    let mut least = f64::MAX;
    for piece in lifted(drawing, new, 0.0)? {
        for i in 0..=PLACES {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / f64::from(PLACES);
            let place = piece.curve.point(t);
            for other in &olds {
                let way = |s: f64| (other.curve.point(s) - place).length();
                let step = (other.end - other.start) / f64::from(COARSE);
                let tries = (0..=COARSE).map(|k| other.start + step * f64::from(k));
                let best = tries.min_by(|a, b| way(*a).total_cmp(&way(*b))).unwrap_or(other.start);
                // Narrow the gap around the best try, a third at a time.
                let (mut low, mut high) = ((best - step).max(other.start), (best + step).min(other.end));
                for _ in 0..60 {
                    let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                    if way(a) < way(b) { high = b } else { low = a }
                }
                least = least.min(way(low));
            }
        }
    }
    Ok(least)
}
