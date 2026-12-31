// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! View with hidden lines.

mod bearing;
mod engine;
mod flanged;
mod housing;
mod parts;
mod quick;
mod teapot;
mod wire;

use crate::draw::{arc, at, border, line, raise, rectangle, together};
use crate::{Example, Look, Stage};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec2, Vec3,
    curve::{Curve, Segment},
    drawing::{Anchor, Kind, Line, Words, font},
};
use std::f64::consts::FRAC_PI_2;
use wire::{bars, mitred, strung};

pub(super) const ABOUT: &str = "Shows bodies from any direction as lines: the edges and the outlines of round faces, \
                                each cut where something comes before it, so that one knows which piece is seen and \
                                which is hidden. The lines are exact curves. A quick version works on triangles.";

pub(super) const EXAMPLES: &[Example] = &[bearing::EXAMPLE, teapot::EXAMPLE, engine::EXAMPLE, housing::EXAMPLE];

/// Shorter pieces of lines, in millimetres, make no wire that one could see.
const SHORT: f64 = 0.2;

/// The curves of a view as a drawing sorts them.
#[derive(Default)]
struct Sorted {
    seen: Vec<Segment>,
    hidden: Vec<Segment>,
    smooth: Vec<Segment>,
}

/// The pieces on the drawing. What lies right under another line is left out, as a drawing does.
fn sorted(lines: &[Line]) -> Sorted {
    let mut out = Sorted::default();
    for line in lines.iter().filter(|line| !line.under) {
        let into = match (line.kind, line.visible) {
            (Kind::Smooth | Kind::Grid, true) => &mut out.smooth,
            (Kind::Smooth | Kind::Grid, false) => continue,
            (_, true) => &mut out.seen,
            (_, false) => &mut out.hidden,
        };
        into.extend(line.flat.iter().filter(|curve| curve.length() > SHORT).cloned());
    }
    out
}

/// A thin plate whose front face is the plane of `frame`, from one corner to the other of the drawing.
fn board(shapes: &mut Shapes, frame: &Frame, low: Vec2, high: Vec2) -> Result<Body> {
    let thick = 3.0;
    let behind = Frame { origin: frame.origin - frame.z * thick, ..*frame };
    let outline = rectangle(at(low.x, low.y), at(high.x, high.y))?;
    raise(shapes, &behind, &[outline], thick)
}

/// Where a curve of the drawing lies when the drawing is put onto a plane of space, grown by `size`.
fn placed(frame: &Frame, size: f64, lift: f64, curve: &Segment) -> Result<Segment> {
    let put = Matrix { x: frame.x * size, y: frame.y * size, z: frame.z * size, origin: frame.origin + frame.z * lift };
    curve.moved(&put).ok_or_else(|| echoes_kernel::Error::broken("a line does not follow its drawing"))
}

/// The curves cut into dashes of `dash` with gaps of `gap`, measured along each curve.
fn dashed(curves: &[Segment], dash: f64, gap: f64) -> Result<Vec<Segment>> {
    let mut out = Vec::new();
    for curve in curves {
        let length = curve.length();
        // A whole number of dashes, so that each line begins and ends with one.
        let count = ((length + gap) / (dash + gap)).round().max(1.0);
        let one = (length - (count - 1.0) * gap) / count;
        for number in 0..count as usize {
            let from = number as f64 * (one + gap);
            let start = curve.at_length(from)?;
            let end = curve.at_length((from + one).min(length))?;
            out.push(Segment { curve: curve.curve.clone(), start, end });
        }
    }
    Ok(out)
}

/// Lines of a drawing as wires on the front of a board. `None` when there are none.
fn ink(shapes: &mut Shapes, frame: &Frame, curves: &[Segment], thick: f64) -> Result<Option<Body>> {
    let there = curves.iter().map(|curve| placed(frame, 1.0, thick / 2.0, curve));
    let there = there.collect::<Result<Vec<_>>>()?;
    strung(shapes, &there, thick)
}

/// A line of words on a board as a thin plate for each letter, so that no joints show: the area within half the width
/// of its strokes.
fn lettering(shapes: &mut Shapes, frame: &Frame, text: &str, middle: Vec2, height: f64) -> Result<Body> {
    let words = Words { at: middle, height, angle: 0.0, anchor: Anchor::Middle, text: text.into() };
    let half = height / 11.0;
    let mut loops = Vec::new();
    for stroke in font::strokes(&words)? {
        let places = stroke.polyline(0.1, 0.5)?;
        for two in places.windows(2) {
            let (a, b) = (stroke.curve.point(two[0]), stroke.curve.point(two[1]));
            let Some(way) = (b - a).unit() else { continue };
            let (side, turn) = (Vec3::new(-way.y, way.x, 0.0) * half, way.y.atan2(way.x));
            loops.push(border([
                line(a - side, b - side)?,
                arc(b, half, turn - FRAC_PI_2, turn + FRAC_PI_2),
                line(b + side, a + side)?,
                arc(a, half, turn + FRAC_PI_2, turn + 3.0 * FRAC_PI_2),
            ]));
        }
    }
    let areas = echoes_kernel::area::join(&loops)?;
    let plates = areas.iter().map(|area| raise(shapes, frame, &area.borders, 0.8));
    let plates = plates.collect::<Result<Vec<_>>>()?;
    together(&plates)
}

/// Shows a part of a drawing when there is something of it.
fn show(stage: &mut Stage, name: &str, look: Look, body: Option<Body>) -> Result<()> {
    body.map_or(Ok(()), |body| stage.show(name, look, body))
}

/// The length of all these curves.
fn total(curves: &[Segment]) -> f64 {
    curves.iter().map(Segment::length).sum()
}

/// Whether a curve in space is a circle of this radius.
fn is_circle(curve: &Segment, radius: f64) -> bool {
    matches!(curve.curve, Curve::Circle { radius: r, .. } if (r - radius).abs() < 1e-6)
}
