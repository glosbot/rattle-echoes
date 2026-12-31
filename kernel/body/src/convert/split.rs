// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that get corners on their way, for all faces beside them at once.

use super::chart::SAME;
use crate::exact::{Body, Edge, Loop, Side};
use geom::{Curve, Segment, Spline};
use num::Result;
use std::sync::Arc;

/// The same body with corners at places of its edges: `stops` has for each edge parameters of its curve. Places within
/// `near` millimetres of a corner that is there, or of each other, make no new one. A closed edge whose corner nobody else
/// needs, and that is not `held`, begins at the first of its places instead.
pub(super) fn split(body: &Body, stops: &[Vec<f64>], held: &[bool], near: f64) -> Result<Body> {
    let mut result = Body { edges: Vec::new(), ..body.clone() };
    let mut uses = vec![0usize; body.corners.len()];
    for edge in &body.edges {
        uses[edge.start as usize] += 1;
        uses[edge.end as usize] += 1;
    }
    let mut parts: Vec<Vec<u32>> = Vec::with_capacity(body.edges.len());
    for (edge, stops) in body.edges.iter().zip(stops) {
        let mut edge = edge.clone();
        let mut stops = sorted(&edge.curve, stops, near, true);
        let own = edge.start as usize;
        let is_free = edge.start == edge.end && uses[own] == 2 && !held[own] && is_smooth(&edge.curve);
        if let Some(&first) = stops.first().filter(|_| is_free) {
            let rest: Vec<_> = stops[1..].iter().map(|&t| edge.curve.curve.point(t)).collect();
            edge.curve = starting_at(&edge.curve, first)?;
            result.corners[own] = edge.curve.start_point();
            let again: Vec<f64> = rest.into_iter().map(|p| edge.curve.nearest(p)).collect();
            stops = sorted(&edge.curve, &again, near, false);
        }
        let mut row = Vec::with_capacity(stops.len() + 1);
        let (mut at, mut corner) = (edge.curve.start, edge.start);
        for t in stops.into_iter().chain([edge.curve.end]) {
            let next = if t == edge.curve.end {
                edge.end
            } else {
                result.corners.push(edge.curve.curve.point(t));
                result.corners.len() as u32 - 1
            };
            let curve = match &edge.curve.curve {
                // A part of a closed curve that ends where the part does leaves no doubt which part it is
                Curve::Spline(whole) if (at, t) != (edge.curve.start, edge.curve.end) => {
                    Curve::Spline(Arc::new(whole.piece(at.min(t), at.max(t))))
                }
                other => other.clone(),
            };
            let curve = Segment { curve, start: at, end: t };
            result.edges.push(Edge { curve, start: corner, end: next });
            row.push(result.edges.len() as u32 - 1);
            (at, corner) = (t, next);
        }
        parts.push(row);
    }
    for face in &mut result.faces {
        for border in &mut face.loops {
            let Loop::Edges(sides) = border else { continue };
            *sides = sides.iter().flat_map(|side| walked(*side, &parts[side.edge as usize])).collect();
        }
    }
    Ok(result)
}

/// The parts of an edge in the order in which a loop walks them.
fn walked(side: Side, parts: &[u32]) -> Vec<Side> {
    let mut sides: Vec<Side> = parts.iter().map(|&edge| Side { edge, ..side }).collect();
    if !side.forward {
        sides.reverse();
    }
    sides
}

/// Whether the curve goes on smoothly where it closes.
fn is_smooth(curve: &Segment) -> bool {
    match &curve.curve {
        Curve::Line { .. } => false,
        Curve::Circle { .. } | Curve::Ellipse { .. } => true,
        Curve::Spline(spline) => {
            let ways = [curve.start, curve.end].map(|t| spline.derivatives(t)[1].unit());
            let whole = (curve.start.min(curve.end), curve.start.max(curve.end)) == spline.domain();
            whole && matches!(ways, [Some(a), Some(b)] if a.cross(b).length() < 1e-6 && a.dot(b) > 0.0)
        }
    }
}

/// The places in the order of the edge, each more than `near` from the one before and from the ends. The corner of a closed
/// edge that may move does not count.
fn sorted(curve: &Segment, stops: &[f64], near: f64, ends: bool) -> Vec<f64> {
    let mut stops = stops.to_vec();
    stops.sort_by(f64::total_cmp);
    if curve.start > curve.end {
        stops.reverse();
    }
    let place = |t: f64| curve.curve.point(t);
    let apart = |a: f64, b: f64| (place(a) - place(b)).length() > near.max(SAME);
    let mut result: Vec<f64> = Vec::new();
    for t in stops {
        let before = result.last().copied().unwrap_or(curve.start);
        // Two places can be the same point of a curve that comes back to itself
        let is_far =
            |a: f64, b: f64| apart(a, b) || Segment { curve: curve.curve.clone(), start: a, end: b }.length() > 1.0;
        if is_far(before, t) && is_far(t, curve.end) || !ends && result.is_empty() && is_far(before, t) {
            result.push(t);
        }
    }
    result
}

/// A closed curve that begins at another of its places.
fn starting_at(curve: &Segment, t: f64) -> Result<Segment> {
    let Curve::Spline(spline) = &curve.curve else {
        return Ok(Segment { curve: curve.curve.clone(), start: t, end: t + (curve.end - curve.start) });
    };
    // Not `joined`: it may turn around what it joins
    let (one, mut two) = (spline.piece(t, curve.start.max(curve.end)), spline.piece(curve.start.min(curve.end), t));
    let turn = (curve.end - curve.start).abs();
    two.knots.iter_mut().for_each(|knot| *knot += turn);
    let whole = Spline::from_beziers(&[one, two])?;
    let (first, last) = whole.domain();
    let (start, end) = if curve.start < curve.end { (first, last) } else { (last, first) };
    Ok(Segment { curve: Curve::Spline(Arc::new(whole)), start, end })
}
