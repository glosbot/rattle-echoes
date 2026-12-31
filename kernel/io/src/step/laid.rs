// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lays edges again that run beside their faces.
//!
//! An edge between a small cylinder and a free surface, or between two walls that hardly differ, is a spline through a few
//! places that lie on both, or an arc that fits nearly. In between it can be a few thousandths of a millimetre away from
//! them. Here such an edge goes through more places, each moved onto both faces first.

use super::ends::{Ground, LEAST, places};
use super::scene::Pieces;
use crate::exact::Loop;
use geom::{Curve, Segment, Spline};
use num::Vec3;
use std::sync::Arc;

/// An edge that runs this far beside a face is laid again, in millimetres: half of what is told in a note.
const BESIDE: f64 = 5e-4;
/// A place counts as moved onto both faces at this distance, in millimetres.
const THERE: f64 = 1e-7;
/// So often a place moves to come there.
const MOVES: usize = 30;
/// A place that has to go farther, as so many times the gap of its edge, belongs to another part of the faces.
const FAR: f64 = 20.0;
/// Two faces that meet at a smaller sine than this touch: a place moves straight onto the middle between them.
const TOUCH: f64 = 1e-4;
/// Above this sine their normals tell the direction of the edge, and it is taken when it leads about where the old one
/// led, by the cosine between both.
const CLEAR: f64 = 0.01;
const NEARLY: f64 = 0.9;
/// So many more places at most, and never more than this along one edge.
const FINER: [usize; 5] = [2, 4, 8, 16, 32];
const MOST: usize = 3000;

/// Lays the edges again that are beside their faces, when that brings them closer.
pub fn again(pieces: &mut Pieces) {
    let mut faces: Vec<Vec<usize>> = vec![Vec::new(); pieces.edges.len()];
    for (number, face) in pieces.faces.iter().enumerate() {
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                faces[side.edge as usize].push(number);
            }
        }
    }
    let grounds: Vec<Ground> = pieces.faces.iter().map(|face| Ground::new(&face.surface)).collect();
    for (edge, faces) in pieces.edges.iter_mut().zip(faces) {
        let [a, b] = faces[..] else { continue };
        let ends = [edge.start, edge.end].map(|corner| pieces.corners[corner as usize]);
        if a != b
            && let Some(curve) = closer(&edge.curve, [&grounds[a], &grounds[b]], ends)
        {
            edge.curve = curve;
        }
    }
}

/// The largest distance of a curve from both faces.
fn gap(curve: &Segment, grounds: [&Ground; 2]) -> f64 {
    let line = places(curve);
    let far = |ground: &Ground| {
        let mut last = None;
        line.iter().map(|p| ground.distance(*p, &mut last)).fold(0.0, f64::max)
    };
    grounds.map(far).into_iter().fold(0.0, f64::max)
}

/// A curve that is nearer to both faces, when this one is not near enough and there is one. An edge more than `LEAST` away
/// is a fault of the body, which `scene` tells.
fn closer(old: &Segment, grounds: [&Ground; 2], ends: [Vec3; 2]) -> Option<Segment> {
    let first = gap(old, grounds);
    if first <= BESIDE || first > LEAST {
        return None;
    }
    // An arc or a line that is beside its faces was taken for one by mistake
    let own = if let Curve::Spline(_) = &old.curve { None } else { Some(as_spline(old)) };
    let old = own.as_ref().unwrap_or(old);
    let Curve::Spline(spline) = &old.curve else { return None };
    if !is_smooth(spline) {
        return None;
    }
    let (low, high) = (old.start.min(old.end), old.start.max(old.end));
    let mut knots = vec![low];
    knots.extend(spline.knots.iter().copied().filter(|knot| *knot > low && *knot < high));
    knots.push(high);
    knots.dedup();
    let mut best = (first, None);
    for parts in FINER {
        if parts * knots.len() > MOST {
            break;
        }
        let mut at: Vec<f64> = Vec::with_capacity(parts * knots.len());
        for two in knots.windows(2) {
            at.extend((0..parts).map(|i| two[0] + (two[1] - two[0]) * i as f64 / parts as f64));
        }
        at.push(high);
        if old.start > old.end {
            at.reverse();
        }
        let Some(new) = through(old, &at, grounds, ends, FAR * first) else { continue };
        let far = gap(&new, grounds);
        if far < best.0 {
            best = (far, Some(new));
        }
        if far <= BESIDE / 5.0 {
            break;
        }
    }
    best.1
}

fn as_spline(old: &Segment) -> Segment {
    let spline = old.to_spline();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// Whether a spline has no kink that it could need.
fn is_smooth(spline: &Spline) -> bool {
    let (low, high) = spline.domain();
    let inner = spline.knots.iter().filter(|knot| **knot > low && **knot < high);
    let mut inner: Vec<f64> = inner.copied().collect();
    inner.dedup();
    inner.into_iter().all(|knot| spline.knots.iter().filter(|other| **other == knot).count() < spline.degree)
}

/// The curve through the places of the old one at these parameters, each moved onto both faces. The ends stay corners.
fn through(old: &Segment, at: &[f64], grounds: [&Ground; 2], ends: [Vec3; 2], far: f64) -> Option<Segment> {
    let mut feet = [None, None];
    let mut points: Vec<Vec3> = vec![ends[0]];
    let sign = if old.start > old.end { -1.0 } else { 1.0 };
    let way = |t: f64| old.curve.tangent(t).map(|way| way * sign);
    for t in &at[1..at.len() - 1] {
        let place = moved(old.curve.point(*t), grounds, &mut feet, far)?;
        let step = place - points[points.len() - 1];
        // Places that have come too close to each other, or back, would make the curve run back and forth
        if step.dot(way(*t)?) > THERE.sqrt() {
            points.push(place);
        }
    }
    if points.len() > 1 && (ends[1] - points[points.len() - 1]).dot(way(old.end)?) <= THERE.sqrt() {
        points.pop();
    }
    points.push(ends[1]);
    let leaves = along(way(old.start)?, ends[0], grounds);
    let new = Spline::through(&points, Some(leaves), Some(along(way(old.end)?, ends[1], grounds))).ok()?;
    let (start, end) = new.domain();
    Some(Segment { curve: Curve::Spline(Arc::new(new)), start, end })
}

/// The direction at a corner in which both faces go on together, on the side of `way`. Where they touch, or one of them has
/// no normal, it is `way` itself.
fn along(way: Vec3, corner: Vec3, grounds: [&Ground; 2]) -> Vec3 {
    let [one, two] = grounds.map(|ground| ground.height(corner, &mut None).0);
    let both = one.zip(two).map(|(one, two)| one.cross(two)).filter(|both| both.length() > CLEAR);
    match both.and_then(Vec3::unit) {
        Some(both) if both.dot(way).abs() > NEARLY => both * both.dot(way).signum(),
        _ => way,
    }
}

/// The place on both faces next to this one.
fn moved(p: Vec3, grounds: [&Ground; 2], feet: &mut [Option<(f64, f64)>; 2], far: f64) -> Option<Vec3> {
    let mut place = p;
    for _ in 0..MOVES {
        let [(one, off), (two, other)] = [0, 1].map(|i| grounds[i].height(place, &mut feet[i]));
        let (one, two) = (one?, two?);
        if off.abs().max(other.abs()) <= THERE {
            return Some(place);
        }
        let lean = one.dot(two);
        let square = 1.0 - lean * lean;
        let step = if square > TOUCH * TOUCH {
            // The shortest step to where both planes at the feet meet
            one * ((lean * other - off) / square) + two * ((lean * off - other) / square)
        } else {
            (one * off + two * other) * -0.5
        };
        place = place + step;
        if (place - p).length() > far {
            return None;
        }
    }
    None
}
