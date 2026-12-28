// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Slot.

mod belt_tensioner;
mod mitre_gauge;
mod motor_bracket;

use crate::draw::{at, polygon, raise, rod, wires};
use crate::{Example, Stage};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, moved,
    sketch::{Border, Drawing, areas, shapes},
};
use std::f64::consts::{PI, TAU};

pub(super) const ABOUT: &str = "Draws a slot, the outline that a round cutter leaves on its way: straight or bent along an \
                                arc. A screw or an axle can move in it and is held at its sides.";

pub(super) const EXAMPLES: &[Example] = &[motor_bracket::EXAMPLE, belt_tensioner::EXAMPLE, mitre_gauge::EXAMPLE];

/// The area of a sketch with the most borders: the plate, with all its slots as holes.
fn largest(sketch: &Drawing) -> Result<Vec<Border>> {
    let found = areas(sketch)?;
    Ok(found.iter().max_by_key(|area| area.borders.len()).map(|area| area.borders.clone()).unwrap_or_default())
}

/// The size of a straight slot: a rectangle between its centres and two half circles.
fn straight_area(centres: f64, width: f64) -> f64 {
    centres * width + PI / 4.0 * width * width
}

/// The size of a slot along an arc: the arc of its middle line times the width, and the two round ends.
fn bent_area(radius: f64, sweep: f64, width: f64) -> f64 {
    radius * sweep * width + PI / 4.0 * width * width
}

/// A screw with a round head, a washer and a hexagon socket. `at_point` is under the washer, `up` leads to the head.
fn screw(shapes: &mut Shapes, at_point: Vec3, up: Vec3, radius: f64, length: f64) -> Result<Body> {
    let top = at_point + up * (1.0 + radius * 2.0);
    let washer = rod(shapes, at_point, at_point + up, radius * 2.2)?;
    let head = rod(shapes, at_point + up, top, radius * 1.7)?;
    let shank = rod(shapes, at_point - up * length, at_point, radius)?;
    let body = join(shapes, &[&shank, &washer, &head])?;
    let across = if up.z == 0.0 { Vec3::Z } else { Vec3::Y };
    let face = Frame { origin: top - up * (radius * 1.2), x: across.cross(up), y: across, z: up };
    let corners: Vec<Vec3> =
        (0..6).map(|k| (f64::from(k) * PI / 3.0).sin_cos()).map(|(s, c)| at(c, s) * (radius * 0.8)).collect();
    let socket = raise(shapes, &face, &[polygon(&corners)?], radius * 2.0)?;
    cut(shapes, &body, &[&socket])
}

/// The curves of a sketch as wires, moved to where they are shown.
fn sketch_wires(stage: &mut Stage, name: &str, sketch: &Drawing, place: &Matrix, thickness: f64) -> Result<()> {
    let curves: Result<Vec<Segment>> = (0..sketch.curves.len()).map(|n| sketch.segment(n as u32)).collect();
    let flat = wires(&mut stage.shapes, &curves?, thickness)?;
    let shown = moved(&mut stage.shapes, &flat, place)?;
    stage.mark(name, shown)
}

/// Three curved windows through a pulley: slots bent along an arc around its centre.
fn bent_windows(shapes: &mut Shapes, body: &Body, centre: Vec3) -> Result<Body> {
    let mut sketch = Drawing::default();
    for number in 0..3 {
        let angle = TAU * f64::from(number) / 3.0;
        let from = centre + at(angle.cos(), angle.sin()) * 17.0;
        shapes::slot_bent(&mut sketch, centre, from, TAU / 5.0, 8.0)?;
    }
    let face = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let cutters = areas(&sketch)?.into_iter().map(|area| raise(shapes, &face, &area.borders, 30.0));
    let cutters = cutters.collect::<Result<Vec<_>>>()?;
    cut(shapes, body, &cutters.iter().collect::<Vec<_>>())
}
