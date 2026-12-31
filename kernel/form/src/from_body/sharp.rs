// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sharp edges and corners of the cage, and how far its surface is from the body.

use super::{FACETS, angle, at_length, direction};
use crate::cage::{Cage, edge};
use body::measure::Tree;
use body::{Body, Face, Shapes, Topology};
use num::{Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The normal of a face of the body at a place, out of the body.
pub(super) fn outward(shapes: &Shapes, face: &Face, p: Vec3) -> Option<Vec3> {
    let surface = &shapes.surfaces[face.surface as usize];
    let foot = surface.nearest(p);
    surface.normal(foot.u, foot.v).map(|n| if face.reversed { -n } else { n })
}

/// The sharp edges and corners of the cage.
pub(super) fn sharpness(shapes: &Shapes, parts: &Topology, edges: &[Vec<u32>], limit: f64, cage: &mut Cage) {
    let mut sharp: BTreeSet<usize> = BTreeSet::new();
    for (number, piece) in parts.edges.iter().enumerate() {
        let [one, two] = piece.faces.as_slice() else { continue };
        let bent = [0.25, 0.5, 0.75].iter().any(|&share| {
            let p = at_length(&piece.curve, share);
            let n = outward(shapes, &parts.faces[*one as usize], p);
            let m = outward(shapes, &parts.faces[*two as usize], p);
            n.zip(m).is_some_and(|(n, m)| angle(n, m) > limit)
        });
        if bent {
            sharp.insert(number);
            for pair in edges[number].windows(2) {
                cage.creases.insert(edge(pair[0], pair[1]), f64::INFINITY);
            }
        }
    }
    // Where just two sharp edges or borders end and do not go on smoothly, the point is a corner
    let mut ends: BTreeMap<u32, Vec<(usize, bool)>> = BTreeMap::new();
    for (number, piece) in parts.edges.iter().enumerate() {
        if sharp.contains(&number) || piece.faces.len() == 1 {
            let ids = &edges[number];
            ends.entry(ids[0]).or_default().push((number, false));
            ends.entry(ids[ids.len() - 1]).or_default().push((number, true));
        }
    }
    for (point, at) in ends {
        let &[one, two] = at.as_slice() else { continue };
        let leaving = |(number, end): (usize, bool)| direction(parts, (number as u32, end), false);
        if let Some((a, b)) = leaving(one).zip(leaving(two))
            && angle(a, -b) > limit
        {
            cage.corners.insert(point, f64::INFINITY);
        }
    }
}

/// The largest distance of the smooth surface from the body.
pub(super) fn distance(shapes: &Shapes, body: &Body, parts: &Topology, cage: &Cage, home: &[usize]) -> Result<f64> {
    let steps = if cage.faces.len() > 20_000 { 1 } else { 2 };
    let fine = cage.refined(steps)?;
    let places = fine.on_surface()?;
    let tree = Tree::new(&body.mesh)?;
    let mut most: f64 = 0.0;
    let mut seen: BTreeSet<(usize, u32)> = BTreeSet::new();
    for (number, face) in fine.faces.iter().enumerate() {
        let own = home[number >> (2 * steps)];
        let surface = &shapes.surfaces[parts.faces[own].surface as usize];
        for &point in face {
            if seen.insert((own, point)) {
                let p = places[point as usize];
                most = most.max(surface.nearest(p).distance.abs());
                let off = tree.nearest(p).distance;
                if off > FACETS {
                    most = most.max(off);
                }
            }
        }
    }
    Ok(most)
}
