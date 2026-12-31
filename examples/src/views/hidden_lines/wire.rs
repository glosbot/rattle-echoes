// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves and runs of points as round wires, so that one sees them.

use super::SHORT;
use crate::draw::{line, rod, together, wires};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    solid::{PathCorners, Pipe, PipeSection, pipe},
};
use std::f64::consts::TAU;

/// Curves of space as round wires. Straight and round pieces are followed exactly, any other curve by a few arcs close
/// to it, which are quick to make and show hardly any joints. `None` when there are none.
pub(super) fn strung(shapes: &mut Shapes, curves: &[Segment], thick: f64) -> Result<Option<Body>> {
    let mut pieces = Vec::new();
    for curve in curves.iter().filter(|curve| curve.length() > SHORT) {
        match curve.curve {
            Curve::Line { .. } => pieces.push(curve.clone()),
            Curve::Circle { radius, .. } if radius > thick => pieces.push(curve.clone()),
            _ => arcs(curve, (curve.start, curve.end), thick, 6, &mut pieces)?,
        }
    }
    let pieces: Vec<Segment> = pieces.into_iter().filter(|piece| piece.length() > SHORT).collect();
    if pieces.is_empty() { Ok(None) } else { wires(shapes, &pieces, thick).map(Some) }
}

/// Arcs and straight pieces that follow a part of a curve to within a sixth of the wire, halved at most `left` times.
fn arcs(curve: &Segment, (from, to): (f64, f64), thick: f64, left: u32, out: &mut Vec<Segment>) -> Result<()> {
    let at = |share: f64| curve.curve.point(from + (to - from) * share);
    let (p, m, q) = (at(0.0), at(0.5), at(1.0));
    let (u, v) = (m - p, q - p);
    let normal = u.cross(v);
    let off = |x: Vec3| normal.unit().is_some_and(|n| (x - p).dot(n).abs() > thick / 6.0);
    let straight = normal.length() < 1e-9 * u.dot(u).max(v.dot(v));
    let (piece, near) = if straight {
        let near = [0.25, 0.75].iter().all(|&t| (at(t) - (p + v * t)).length() < thick / 6.0);
        (line(p, q).ok(), near)
    } else {
        // The circle through the start, the middle and the end.
        let middle = p + (normal.cross(u) * v.dot(v) + v.cross(normal) * u.dot(u)) / (2.0 * normal.dot(normal));
        let radius = (p - middle).length();
        let z = normal / normal.length();
        let x = (p - middle) / radius;
        let y = z.cross(x);
        let end = (q - middle).dot(y).atan2((q - middle).dot(x)).rem_euclid(TAU);
        let frame = Frame { origin: middle, x, y, z };
        let near = radius > thick
            && [0.25, 0.75].iter().all(|&t| !off(at(t)) && ((at(t) - middle).length() - radius).abs() < thick / 6.0);
        (Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end }), near)
    };
    if near {
        out.extend(piece);
    } else if left == 0 {
        out.extend(line(p, m).ok());
        out.extend(line(m, q).ok());
    } else {
        let half = (from + to) / 2.0;
        arcs(curve, (from, half), thick, left - 1, out)?;
        arcs(curve, (half, to), thick, left - 1, out)?;
    }
    Ok(())
}

/// One round wire along points, with mitred corners. `None` when the points are all at one place.
pub(super) fn mitred(shapes: &mut Shapes, points: &[Vec3], thick: f64) -> Result<Option<Body>> {
    // A very short piece makes no sound corner: it goes into its neighbour.
    let Some(&first) = points.first() else { return Ok(None) };
    let mut kept = vec![first];
    for &point in &points[1..] {
        if (point - kept[kept.len() - 1]).length() > thick {
            kept.push(point);
        }
    }
    if let Some(&end) = points.last()
        && kept.len() > 1
    {
        let last = kept.len() - 1;
        kept[last] = end;
    } else if let Some(&end) = points.last() {
        kept.push(end);
    }
    let path = kept.windows(2).filter(|two| (two[1] - two[0]).length() > SHORT);
    let path = path.map(|two| line(two[0], two[1])).collect::<Result<Vec<_>>>()?;
    if path.is_empty() {
        return Ok(None);
    }
    let wire = |path| Pipe {
        path,
        section: PipeSection::Round,
        size: thick,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    match pipe(shapes, &wire(&path)) {
        Ok(body) => Ok(Some(body)),
        // A line that turns back on itself: each piece by itself.
        Err(_) => {
            let pieces = path.chunks(1).map(|one| pipe(shapes, &wire(one)));
            together(&pieces.collect::<Result<Vec<_>>>()?).map(Some)
        }
    }
}

/// Straight pieces as round bars. `None` when there are none.
pub(super) fn bars(shapes: &mut Shapes, pieces: &[[Vec3; 2]], thick: f64) -> Result<Option<Body>> {
    let all = pieces.iter().filter(|[a, b]| (*b - *a).length() > SHORT);
    let all = all.map(|[a, b]| rod(shapes, *a, *b, thick / 2.0)).collect::<Result<Vec<_>>>()?;
    if all.is_empty() { Ok(None) } else { together(&all).map(Some) }
}
