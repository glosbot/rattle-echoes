// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The spline for an edge that is no line, circle or ellipse.

use geom::{Curve, Segment, Spline};
use num::Vec3;
use std::sync::Arc;

/// A spline of degree 3 that runs through every sample in the right direction, and places on it: one for every mesh
/// point and one between each two. Every `stride`-th sample is a mesh point. `known` are the directions at the samples,
/// or against them, and zero where nobody knows them. A `ring` goes on smoothly where it ends; a line that ends where it
/// begins without being one has a corner there.
pub(super) fn spline(samples: &[Vec3], known: &[Vec3], stride: usize, ring: bool) -> (Segment, Vec<Vec3>) {
    let (mut nodes, mut along) = (Vec::with_capacity(samples.len()), Vec::with_capacity(samples.len()));
    for (&p, &way) in samples.iter().zip(known) {
        if nodes.last().is_none_or(|&last: &Vec3| (p - last).length() > 1e-9) {
            nodes.push(p);
            along.push(way);
        }
    }
    let count = nodes.len();
    if count < 2 {
        let curve = Curve::Line { origin: samples[0], direction: Vec3::X };
        return (Segment { curve, start: 0.0, end: 0.0 }, vec![samples[0]; 2 * (samples.len() - 1) / stride + 1]);
    }
    let ways: Vec<Vec3> = (0..count).map(|i| way(&nodes, &along, i, ring)).collect();
    let (mut points, mut knots, mut t) = (vec![nodes[0]], vec![0.0; 4], 0.0);
    for i in 1..count {
        let step = (nodes[i] - nodes[i - 1]).length();
        points.extend([nodes[i - 1] + ways[i - 1] * (step / 3.0), nodes[i] - ways[i] * (step / 3.0), nodes[i]]);
        t += step;
        knots.extend([t; 3]);
    }
    knots.push(t);
    let places = if stride == 2 {
        samples.to_vec()
    } else {
        let mut places = vec![samples[0]];
        let mut piece = 0;
        for ends in samples.windows(2) {
            if (ends[1] - points[3 * piece]).length() > 1e-9 {
                let p = &points[3 * piece..];
                places.push((p[0] + (p[1] + p[2]) * 3.0 + p[3]) * 0.125);
                piece += 1;
            } else {
                places.push(ends[1]);
            }
            places.push(ends[1]);
        }
        places
    };
    let curve = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
    (Segment { curve, start: 0.0, end: t }, places)
}

/// A step this much shorter than the one on the other side of a node tells no direction.
const TINY: f64 = 0.02;
/// Nodes nearer to each other than this, in mm, are almost one: ten times what the mesh may lie beside its place.
const ALMOST: f64 = 10.0 * geom::DISTANCE;

/// The direction of the edge at node i: the known one, or else that of the circle through three nodes.
///
/// Where nobody knows the direction, the nodes are as good as the triangles, and a direction between two that are
/// 0.00001 mm apart is chance. The long step beside them would swing far out with it. So the circle goes through the
/// next nodes that are far enough away.
fn way(nodes: &[Vec3], known: &[Vec3], i: usize, ring: bool) -> Vec3 {
    let last = nodes.len() - 1;
    let before = if i > 0 { Some(i - 1) } else { ring.then(|| last - 1) };
    let after = if i < last { Some(i + 1) } else { ring.then_some(1) };
    if let Some(way) = known[i].unit() {
        // In a tight turn a chord can run against the way at one of its ends, but not against both
        let step = |a: usize, b: usize| (nodes[b] - nodes[a]).dot(known[a] + known[b]);
        let forward = before.map_or(0.0, |before| step(before, i)) + after.map_or(0.0, |after| step(i, after));
        return if forward < 0.0 { -way } else { way };
    }
    let here = nodes[i];
    let distance = |k: usize| (nodes[k] - here).length();
    // Short steps on an arc beside a long straight side are longer than that, and tell the direction well
    let least = (TINY * before.map_or(0.0, distance).max(after.map_or(0.0, distance))).min(ALMOST);
    let far = |&k: &usize| distance(k) >= least;
    // Not over the end, and in a ring not around to the other side. Where nothing is far enough on one side, the node is
    // as good as an end
    let before = before.and_then(|a| (i.saturating_sub(last / 2).min(a)..=a).rev().find(far));
    let after = after.and_then(|b| (b..=last.min(i + last / 2).max(b)).find(far));
    let chord = after.map_or(here, |b| nodes[b]) - before.map_or(here, |a| nodes[a]);
    // At a circle's point the direction is the mean of the chords, each weighted with the length of the other. At
    // an end it is that of the only chord, mirrored at the next one.
    let way = match (before, after) {
        (Some(a), Some(b)) => bend(nodes[a], here, nodes[b]),
        (None, Some(b)) if b < last => mirrored(nodes[b] - here, bend(here, nodes[b], nodes[b + 1])),
        (Some(a), None) if a > 0 => mirrored(here - nodes[a], bend(nodes[a - 1], nodes[a], here)),
        _ => chord,
    };
    way.unit().or(chord.unit()).unwrap_or(Vec3::X)
}

/// The direction in b of the circle through a, b and c.
///
/// Where one of the chords is next to nothing, it is that of the other one.
fn bend(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (to, from) = (b - a, c - b);
    let (long, short) = (to.length(), from.length());
    if long.min(short) < TINY * long.max(short) {
        return if long < short { from } else { to };
    }
    to * (short / long) + from * (long / short)
}

/// The direction at the one end of an arc when it is `way` at the other.
fn mirrored(chord: Vec3, way: Vec3) -> Vec3 {
    chord * (2.0 * chord.dot(way) / chord.dot(chord)) - way
}
