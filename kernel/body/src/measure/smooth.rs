// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The spline for an edge that is no line, circle or ellipse.

use geom::{Curve, Segment, Spline};
use num::Vec3;
use std::sync::Arc;

/// A spline of degree 3 that runs through every sample in the right direction, and places on it: one for every mesh
/// point and one between each two. Every `stride`-th sample is a mesh point. `known` are the directions at the samples,
/// or against them, and zero where nobody knows them.
pub(super) fn spline(samples: &[Vec3], known: &[Vec3], stride: usize) -> (Segment, Vec<Vec3>) {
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
    let ways: Vec<Vec3> = (0..count).map(|i| way(&nodes, &along, i)).collect();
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

/// The direction of the edge at node i: the known one, or else that of the circle through three nodes.
fn way(nodes: &[Vec3], known: &[Vec3], i: usize) -> Vec3 {
    let last = nodes.len() - 1;
    let ring = (nodes[0] - nodes[last]).length() <= 1e-9;
    let before = if i > 0 { Some(i - 1) } else { ring.then(|| last - 1) };
    let after = if i < last { Some(i + 1) } else { ring.then_some(1) };
    if let Some(way) = known[i].unit() {
        // In a tight turn a chord can run against the way at one of its ends, but not against both
        let step = |a: usize, b: usize| (nodes[b] - nodes[a]).dot(known[a] + known[b]);
        let forward = before.map_or(0.0, |before| step(before, i)) + after.map_or(0.0, |after| step(i, after));
        return if forward < 0.0 { -way } else { way };
    }
    let (here, before, after) = (nodes[i], before.map(|i| nodes[i]), after.map(|i| nodes[i]));
    let chord = after.unwrap_or(here) - before.unwrap_or(here);
    // At a circle's point the direction is the mean of the chords, each weighted with the length of the other. At
    // an end it is that of the only chord, mirrored at the next one.
    let way = match (before, after) {
        (Some(a), Some(b)) => bend(a, here, b),
        (None, Some(b)) if last > 1 => mirrored(b - here, bend(here, b, nodes[i + 2])),
        (Some(a), None) if last > 1 => mirrored(here - a, bend(nodes[i - 2], a, here)),
        _ => chord,
    };
    way.unit().or(chord.unit()).unwrap_or(Vec3::X)
}

/// The direction in b of the circle through a, b and c.
fn bend(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (to, from) = (b - a, c - b);
    let (long, short) = (to.length(), from.length());
    to * (short / long) + from * (long / short)
}

/// The direction at the one end of an arc when it is `way` at the other.
fn mirrored(chord: Vec3, way: Vec3) -> Vec3 {
    chord * (2.0 * chord.dot(way) / chord.dot(chord)) - way
}
