// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings beside faces that change: they are taken away, and made again on the edges that are there afterwards.

use super::parts::{Parts, middle};
use super::strips::Seam;
use crate::fillet::{Radius, Rounding, fillet};
use body::{Body, Shapes, topology};
use geom::Surface;
use num::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

/// The radius of a face that could be a rounding: the ball that rolls along it.
pub(super) fn radius(surface: &Surface) -> Option<f64> {
    match surface {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => Some(*radius),
        Surface::Torus { minor, .. } => Some(*minor),
        _ => None,
    }
}

/// The neighbours of a face into which it passes without a corner.
pub(super) fn smooth(parts: &Parts, face: usize) -> BTreeSet<usize> {
    let owners = parts.owners();
    let mut result = BTreeSet::new();
    for side in parts.faces[face].iter().flat_map(|face| face.loops.iter().flatten()) {
        if let Some((other, _, _)) = owners.get(&side.back())
            && *other != face
            && parts.smooth(side.edge, [face, *other])
        {
            result.insert(*other);
        }
    }
    result
}

/// A face like one that a rolling ball leaves: round, and smooth beside at least two others.
pub(super) fn is_rounding(parts: &Parts, face: usize) -> bool {
    let round = parts.faces[face].as_ref().is_some_and(|face| radius(&face.surface).is_some());
    round && smooth(parts, face).len() > 1
}

/// These roundings with all that go on from them without a corner. None of `without` is among them.
pub(super) fn whole(parts: &Parts, from: &BTreeSet<usize>, without: &BTreeSet<usize>) -> BTreeSet<usize> {
    let (mut result, mut next) = (from.clone(), from.iter().copied().collect::<Vec<_>>());
    while let Some(face) = next.pop() {
        for other in smooth(parts, face) {
            if !without.contains(&other) && is_rounding(parts, other) && result.insert(other) {
                next.push(other);
            }
        }
    }
    result
}

/// Rounds the edges to which roundings have shrunk. `radii` holds the radius of each such face; one of 0 leaves the
/// corner sharp. `parts` is what `body` was made from.
pub(super) fn again(
    shapes: &mut Shapes,
    body: &Body,
    parts: &Parts,
    seams: &[Seam],
    radii: &BTreeMap<usize, f64>,
) -> Result<Body> {
    let topology = topology(shapes, body)?;
    let mut groups: Vec<(f64, BTreeSet<u32>)> = Vec::new();
    for seam in seams {
        let radius = radii.get(&seam.face).copied();
        let radius = radius.ok_or_else(|| Error::broken("a rounding without a radius"))?;
        let Some(curve) = &parts.edges[seam.edge].curve else { continue };
        if radius <= 0.0 {
            continue;
        }
        let p = middle(curve);
        let gap = |edge: &body::Edge| (edge.curve.curve.point(edge.curve.nearest(p)) - p).length();
        let nearest = topology.edges.iter().map(gap).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((edge, _)) = nearest.filter(|(_, gap)| *gap < 1e-4) else {
            return Err(Error::refused(format!("the edge of the rounding {} is not there any more", seam.face)));
        };
        match groups.iter_mut().find(|(own, _)| (own - radius).abs() < 1e-7) {
            Some((_, edges)) => {
                edges.insert(edge as u32);
            }
            None => groups.push((radius, BTreeSet::from([edge as u32]))),
        }
    }
    if groups.is_empty() {
        return Ok(body.clone());
    }
    let ball = radii.keys().any(|face| parts.faces.get(*face).is_some() && seams.iter().all(|seam| seam.face != *face));
    let rounding = |(radius, edges): (f64, BTreeSet<u32>)| Rounding {
        edges: edges.into_iter().collect(),
        radius: Radius::Constant(radius),
        smooth: false,
    };
    let roundings: Vec<Rounding> = groups.into_iter().map(rounding).collect();
    let mut table = shapes.clone();
    let result = fillet(&mut table, body, &topology, &roundings, ball)?;
    *shapes = table;
    Ok(result)
}
