// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Trim, extend and break curves.

mod coat_rack;
mod hand_wheel;
mod vent_grille;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{self, Drawing},
};

pub(super) const ABOUT: &str = "Changes the curves of a sketch where they meet others: takes a piece out between its \
                                neighbours, lets a curve go on to the next one, breaks it and joins it.";

pub(super) const EXAMPLES: &[Example] = &[hand_wheel::EXAMPLE, vent_grille::EXAMPLE, coat_rack::EXAMPLE];

const TRIM: &str = "trim a piece up to its neighbours: all kinds of curves";
const EXTEND: &str = "extend to the next curve or to a point";
const BREAK: &str = "break at crossings, split at a point";
const JOIN: &str = "join two curves";

/// All curves that are there, as pieces.
fn curves(drawing: &Drawing) -> Result<Vec<Segment>> {
    let there = |k: &usize| !matches!(drawing.curves[*k].kind, sketch::CurveKind::Gone);
    (0..drawing.curves.len()).filter(there).map(|k| drawing.segment(k as u32)).collect()
}

/// The number of the curve that runs nearest to a place: the one that a click there would take.
fn curve_at(drawing: &Drawing, place: Vec3) -> Result<u32> {
    let mut best: Option<(f64, u32)> = None;
    for (number, curve) in drawing.curves.iter().enumerate() {
        if matches!(curve.kind, sketch::CurveKind::Gone) {
            continue;
        }
        let far = distance(&drawing.segment(number as u32)?, place);
        if best.is_none_or(|(least, _)| far < least) {
            best = Some((far, number as u32));
        }
    }
    best.map(|(_, number)| number).ok_or_else(|| Error::argument("a sketch without curves"))
}

/// The shortest way from a place to a piece of a curve.
fn distance(piece: &Segment, place: Vec3) -> f64 {
    (piece.curve.point(piece.nearest(place)) - place).length()
}

/// The parts of the curves `of` that lie on none of the curves `on`: what a cut has taken away, or what an extension
/// has added when the two are swapped.
fn outside(of: &[Segment], on: &[Segment]) -> Vec<Segment> {
    const STEPS: u32 = 160;
    let free = |p: Vec3| on.iter().all(|other| distance(other, p) > 1e-4);
    let mut found = Vec::new();
    for piece in of {
        let at = |k: u32| piece.start + (piece.end - piece.start) * f64::from(k) / f64::from(STEPS);
        // The place between a free and a covered parameter where the cover begins.
        let edge = |mut bare: f64, mut covered: f64| {
            for _ in 0..30 {
                let middle = (bare + covered) / 2.0;
                if free(piece.curve.point(middle)) { bare = middle } else { covered = middle }
            }
            bare
        };
        let mut from = None;
        for k in 0..=STEPS {
            let here = free(piece.curve.point(at(k)));
            if here && from.is_none() {
                from = Some(if k == 0 { at(0) } else { edge(at(k), at(k - 1)) });
            }
            let ended = if here { (k == STEPS).then(|| at(k)) } else { from.map(|_| edge(at(k - 1), at(k))) };
            if let (Some(start), Some(end)) = (from, ended) {
                let part = Segment { curve: piece.curve.clone(), start, end };
                if part.length() > 0.05 {
                    found.push(part);
                }
                from = None;
            }
        }
    }
    found
}

/// Curves of the sketch as wires, `above` the plane `place`.
fn on_face(shapes: &mut Shapes, place: &Frame, above: f64, curves: &[Segment], thickness: f64) -> Result<Body> {
    let origin = place.origin + place.z * (above + thickness / 2.0);
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin };
    let lifted = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane")));
    wires(shapes, &lifted.collect::<Result<Vec<_>>>()?, thickness)
}
