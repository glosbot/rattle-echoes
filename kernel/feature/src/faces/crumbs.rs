// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that are noise. Where a rounding leaves a flat face the two are as good as one for some thousandths of the way, so
//! where several roundings meet there, their borders can miss each other by less than a thousandth of a millimetre. Then
//! edges stay between them that nobody asked for, some without any length, and tiny faces of such edges. A face that is
//! put together anew cannot have them.

use super::curves::CLOSE;
use super::gap::finish;
use super::parts::{Edge, Part, Parts};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// An edge shorter than this, in millimetres, is no edge of a drawing: files and other programs take its ends for one.
const NOTHING: f64 = 1e-3;
/// One that is longer goes with them when both of its ends come together by that, up to this length.
const LITTLE: f64 = 1e-2;

/// The same parts with every such edge shrunk to one corner. Faces that only had such edges are gone. The parts stay as
/// they are where none of the ends lies on all faces around it.
pub(super) fn swept(parts: Parts) -> Parts {
    let is_nothing = |edge: &Edge| edge.curve.as_ref().is_some_and(|curve| curve.length() < NOTHING);
    let gone: BTreeSet<usize> = (0..).zip(&parts.edges).filter(|(_, edge)| is_nothing(edge)).map(|(n, _)| n).collect();
    if gone.is_empty() {
        return parts;
    }
    without(&parts, &gone).unwrap_or(parts)
}

fn without(parts: &Parts, gone: &BTreeSet<usize>) -> Option<Parts> {
    let mut own = parts.clone();
    // Corners between which such an edge runs become the first of them
    let mut first: Vec<usize> = (0..own.corners.len()).collect();
    for edge in gone {
        let [a, b] = [first[own.edges[*edge].start], first[own.edges[*edge].end]];
        for name in &mut first {
            if *name == a.max(b) {
                *name = a.min(b);
            }
        }
    }
    let mut places: BTreeMap<usize, Vec<Vec3>> = BTreeMap::new();
    for edge in gone {
        let (start, end) = (parts.edges[*edge].start, parts.edges[*edge].end);
        places.entry(first[start]).or_default().extend([parts.corners[start], parts.corners[end]]);
    }
    for (number, face) in parts.faces.iter().enumerate() {
        let Some(face) = face else { continue };
        if !face.loops.iter().flatten().any(|side| gone.contains(&side.edge)) {
            continue;
        }
        let mut loops = face.loops.clone();
        for border in &mut loops {
            border.retain(|side| !gone.contains(&side.edge));
        }
        // A hole or an outer border that was nothing
        loops.retain(|border| !border.is_empty());
        own.changed.insert(number);
        own.faces[number] = (!loops.is_empty()).then(|| Part { loops, ..face.clone() });
    }
    let mut touched = BTreeSet::new();
    let mut around: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (number, face) in own.faces.iter().enumerate() {
        for side in face.iter().flat_map(|face| face.loops.iter().flatten()) {
            let ends = [parts.edges[side.edge].start, parts.edges[side.edge].end].map(|end| first[end]);
            for end in ends.into_iter().filter(|end| places.contains_key(end)) {
                around.entry(end).or_default().insert(number);
                touched.insert(side.edge);
            }
        }
    }
    for edge in &touched {
        let edge = &mut own.edges[*edge];
        (edge.start, edge.end) = (first[edge.start], first[edge.end]);
    }
    // Both ends of another edge have become one
    let closes = |edge: &usize| {
        own.edges[*edge].start == own.edges[*edge].end && parts.edges[*edge].start != parts.edges[*edge].end
    };
    let closed: Vec<usize> = touched.iter().copied().filter(closes).collect();
    if !closed.is_empty() {
        let is_little = |edge: &usize| parts.edges[*edge].curve.as_ref().is_some_and(|curve| curve.length() < LITTLE);
        return if closed.iter().all(is_little) {
            without(parts, &gone.iter().copied().chain(closed).collect())
        } else {
            None
        };
    }
    for (corner, faces) in &around {
        let off = |p: Vec3| {
            let gap =
                |face: &usize| own.faces[*face].as_ref().map_or(0.0, |face| face.surface.nearest(p).distance.abs());
            faces.iter().map(gap).fold(0.0, f64::max)
        };
        let best = places[corner].iter().copied().min_by(|a, b| off(*a).total_cmp(&off(*b)))?;
        if off(best) > CLOSE {
            return None;
        }
        own.corners[*corner] = best;
    }
    finish(&mut own, &touched, false).ok()?;
    Some(own)
}
