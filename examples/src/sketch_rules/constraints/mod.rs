// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rules between curves.

mod belt_drive;
mod butterfly;
mod butterfly_sketch;
mod cam_followers;
mod cam_followers_sketch;
mod chute_rib;
mod rose_window;
mod rose_window_sketch;
mod tube_rack;
mod tube_rack_sketch;

use crate::draw::{arc, border, line, raise, together, wires};
use crate::{Example, Stage};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec2, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::solver::{CurveId, PointId, Shape, Sketch},
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Holds curves to one another by rules: ends meet, lines stay level, circles touch, one \
                                side mirrors the other, copies keep step. The solver moves a rough drawing until every \
                                rule holds.";

pub(super) const EXAMPLES: &[Example] = &[
    belt_drive::EXAMPLE,
    butterfly::EXAMPLE,
    tube_rack::EXAMPLE,
    rose_window::EXAMPLE,
    cam_followers::EXAMPLE,
    chute_rib::EXAMPLE,
];

fn flat(at: Vec2) -> Vec3 {
    Vec3::new(at.x, at.y, 0.0)
}

fn pt(sketch: &Sketch, point: PointId) -> Vec3 {
    flat(sketch.points[point].at)
}

/// A whole ellipse; its exact form wants the longer axis first.
fn oval(centre: Vec3, direction: f64, first: f64, second: f64) -> Segment {
    let turn = if first < second { TAU / 4.0 } else { 0.0 };
    let (sin, cos) = (direction + turn).sin_cos();
    let frame = Frame { origin: centre, x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z };
    let curve = Curve::Ellipse { frame, major: first.max(second), minor: first.min(second) };
    Segment { curve, start: 0.0, end: TAU }
}

/// A curve of a sketch as a piece of an exact curve, in the plane of the sketch.
fn segment(sketch: &Sketch, curve: CurveId) -> Result<Segment> {
    let at = |point: PointId| pt(sketch, point);
    let whole = |spline: Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(spline.into()), start, end }
    };
    Ok(match &sketch.curves[curve].shape {
        Shape::Line { start, end } => line(at(*start), at(*end))?,
        Shape::Circle { centre, radius } => arc(at(*centre), *radius, 0.0, TAU),
        Shape::Arc { centre, start, end } => {
            let turn = |point: PointId| {
                let way = at(point) - at(*centre);
                way.y.atan2(way.x)
            };
            let (from, to) = (turn(*start), turn(*end));
            arc(at(*centre), (at(*start) - at(*centre)).length(), from, from + (to - from).rem_euclid(TAU))
        }
        Shape::Ellipse { centre, direction, first, second, .. } => oval(at(*centre), *direction, *first, *second),
        Shape::Control { points, degree, .. } => {
            let points: Vec<Vec3> = points.iter().map(|&point| at(point)).collect();
            let spans = points.len() - degree;
            let knots = (0..points.len() + degree + 1).map(|i| i.saturating_sub(*degree).min(spans) as f64);
            whole(Spline { degree: *degree, knots: knots.collect(), points, weights: Vec::new() })
        }
        _ => return Err(Error::argument("no picture of this curve")),
    })
}

/// The curves of a sketch as thin wires, its circles and ellipses as flat rings, moved from the plane of the drawing
/// into space.
fn drawing(stage: &mut Stage, sketch: &Sketch, place: &Matrix, thickness: f64) -> Result<Body> {
    let plane = Frame { origin: place.origin - place.z * (thickness / 2.0), x: place.x, y: place.y, z: place.z };
    let (mut open, mut parts) = (Vec::new(), Vec::new());
    for (curve, entry) in sketch.curves.iter().enumerate() {
        let [out, within] = match entry.shape {
            Shape::Circle { centre, radius } => {
                [thickness, -thickness].map(|w| arc(pt(sketch, centre), radius + w / 2.0, 0.0, TAU))
            }
            Shape::Ellipse { centre, direction, first, second, .. } => {
                [thickness, -thickness].map(|w| oval(pt(sketch, centre), direction, first + w / 2.0, second + w / 2.0))
            }
            _ => {
                // Straight pieces from place to place along the curve: as good to look at, and quick to make.
                let piece = segment(sketch, curve)?.moved(place);
                let piece = piece.ok_or_else(|| Error::broken("a drawing without a plane"))?;
                let count = if matches!(piece.curve, Curve::Line { .. }) { 1 } else { 16 };
                let step = (piece.end - piece.start) / f64::from(count);
                for k in 0..count {
                    let [from, to] = [k, k + 1].map(|k| piece.curve.point(piece.start + step * f64::from(k)));
                    open.push(line(from, to)?);
                }
                continue;
            }
        };
        let hole = Segment { start: within.end, end: within.start, ..within };
        parts.push(raise(&mut stage.shapes, &plane, &[border([out]), border([hole])], thickness)?);
    }
    parts.push(wires(&mut stage.shapes, &open, thickness)?);
    together(&parts)
}

/// The shortest way from a place to the curve, and the parameter of the curve where it ends.
fn nearest(curve: &Segment, from: Vec3) -> (f64, f64) {
    let length = |t: f64| (curve.curve.point(t) - from).length();
    let step = (curve.end - curve.start) / 400.0;
    let samples = (0..=400).map(|k| curve.start + step * f64::from(k));
    let near = samples.min_by(|&a, &b| length(a).total_cmp(&length(b))).unwrap_or(curve.start);
    let (mut low, mut high) = (near - step, near + step);
    for _ in 0..80 {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        (low, high) = if length(one) < length(two) { (low, two) } else { (one, high) };
    }
    (length(low), low)
}
