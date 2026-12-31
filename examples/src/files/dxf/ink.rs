// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves of a drawing as flat lines of ink: what the sheet shows of a file.

use super::sheet::INK;
use crate::Stage;
use crate::draw::{arc, at, border, circle, level, line, polygon, raise, round_hole, together};
use echoes_kernel::{
    Body, Error, Result, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::Border,
};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Every curve as a line this wide, lying on the paper. One body.
pub(super) fn strokes(stage: &mut Stage, pieces: &[Segment], width: f64) -> Result<Body> {
    let mut all = Vec::new();
    for piece in pieces {
        let borders = stroke(piece, width / 2.0)?;
        all.push(raise(&mut stage.shapes, &level(-0.05), &borders, INK)?);
    }
    together(&all)
}

/// The border of the ink around one curve, `half` to each side of it.
fn stroke(piece: &Segment, half: f64) -> Result<Vec<Border>> {
    let (start, end) = (piece.start_point(), piece.end_point());
    Ok(match &piece.curve {
        Curve::Line { .. } => {
            let way = (end - start).unit().ok_or_else(|| Error::argument("a line without length"))?;
            let (along, side) = (way * half, at(-way.y, way.x) * half);
            vec![polygon(&[start - along - side, end + along - side, end + along + side, start - along + side])?]
        }
        Curve::Circle { frame, radius } => {
            let (centre, sweep) = (at(frame.origin.x, frame.origin.y), (piece.end - piece.start).abs());
            // A small hole stays open.
            let half = half.min(radius * 0.4);
            if sweep >= TAU - 1e-9 {
                return Ok(vec![circle(centre, radius + half), round_hole(centre, radius - half)]);
            }
            // The same arc walked counter-clockwise, from the x axis.
            let middle = piece.curve.point((piece.start + piece.end) / 2.0);
            let turns_left = (start - centre).cross(middle - centre).z > 0.0;
            let first = if turns_left { start } else { end } - centre;
            let (from, to) = (first.y.atan2(first.x), first.y.atan2(first.x) + sweep);
            let at_angle = |a: f64, r: f64| centre + at(a.cos(), a.sin()) * r;
            let (outer, inner) = (radius + half, radius - half);
            vec![border([
                arc(centre, outer, from, to),
                line(at_angle(to, outer), at_angle(to, inner))?,
                arc(centre, inner, to, from),
                line(at_angle(from, inner), at_angle(from, outer))?,
            ])]
        }
        _ if (start - end).length() < 1e-9 => ring(piece, half)?,
        _ => return Err(Error::refused("this sheet draws only closed splines")),
    })
}

/// A closed spline as the ring between two splines, each through points a little to one side of it.
fn ring(piece: &Segment, half: f64) -> Result<Vec<Border>> {
    const COUNT: usize = 160;
    let step = (piece.end - piece.start) / COUNT as f64;
    let points: Vec<Vec3> = (0..COUNT).map(|k| piece.curve.point(piece.start + step * k as f64)).collect();
    let next = |k: usize| points[(k + 1) % COUNT];
    let turn: f64 = (0..COUNT).map(|k| points[k].cross(next(k)).z).sum();
    let outwards = half * turn.signum();
    let through = |side: f64| -> Result<Border> {
        let moved: Vec<Vec3> = (0..COUNT)
            .map(|k| {
                let way = next(k) - points[(k + COUNT - 1) % COUNT];
                points[k] + at(way.y, -way.x) * (side / way.length())
            })
            .collect();
        let spline = Spline::through_closed(&moved).map_err(Error::refused)?;
        let (from, to) = spline.domain();
        // Counter-clockwise for the outer side, clockwise for the hole.
        let (from, to) = if (side.signum() == turn.signum()) == (turn > 0.0) { (from, to) } else { (to, from) };
        Ok(border([Segment { curve: Curve::Spline(Arc::new(spline)), start: from, end: to }]))
    };
    Ok(vec![through(outwards)?, through(-outwards)?])
}
