// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact curves at the ends of surface bodies.
//!
//! A free border lies on one surface only, so nobody can compute it from the body: it is stored in `Shapes` with that
//! surface twice. It is an edge that the face had before, an edge of another body that stands on the face, or the curve in
//! which another face crosses it.

use super::Partition;
use crate::{Border, Shapes, topology};
use geom::{Curve, Segment};
use num::{Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// How far a point between facets may lie from the curve that it stands for: the facets are up to 0.002 mm beside their
/// surface, and the curve up to 0.001 mm beside its own points.
pub(super) const ALONG: f64 = 0.004;
/// Points this near to a line show it well enough.
const EXACT: f64 = 1e-8;

/// How far the farther end of a line lies from a curve.
pub(super) fn beside(curve: &Segment, ends: [Vec3; 2]) -> f64 {
    ends.map(|p| (curve.curve.point(curve.nearest(p)) - p).length()).into_iter().fold(0.0, f64::max)
}

impl Partition {
    /// Stores the free borders of surface bodies made of the triangles `chosen`, each with the number of its surface.
    pub(super) fn store_rims(&self, shapes: &mut Shapes, chosen: &BTreeMap<u32, u32>) -> Result<()> {
        let mut sides: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
        for &t in chosen.keys() {
            let [a, b, c] = self.net.triangles[t as usize];
            [[a, b], [b, c], [c, a]]
                .iter()
                .for_each(|s| sides.entry([s[0].min(s[1]), s[0].max(s[1])]).or_default().push(t));
        }
        let mut lines: BTreeMap<u32, BTreeSet<[u32; 2]>> = BTreeMap::new();
        for (ends, triangles) in sides.iter().filter(|(_, triangles)| triangles.len() != 2) {
            triangles.iter().for_each(|t| {
                lines.entry(chosen[t]).or_default().insert(*ends);
            });
        }
        if lines.is_empty() {
            return Ok(());
        }
        let mut known: Vec<Segment> = Vec::new();
        for body in self.bodies.iter().filter(|body| !body.mesh.triangles.is_empty()) {
            known.extend(topology(shapes, body)?.edges.into_iter().map(|edge| edge.curve));
        }
        let mut stored = Vec::new();
        for (surface, lines) in lines {
            let place = |line: [u32; 2]| line.map(|i| self.net.pool.at(i));
            let mut left: BTreeSet<[u32; 2]> = BTreeSet::new();
            let mut used: BTreeSet<usize> = BTreeSet::new();
            for &line in &lines {
                let far = known.iter().enumerate().map(|(i, curve)| (i, beside(curve, place(line))));
                match far.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|best| best.1 <= ALONG) {
                    Some((i, off)) if off > EXACT || !matches!(known[i].curve, Curve::Line { .. }) => {
                        used.insert(i);
                    }
                    Some(_) => {}
                    None => {
                        left.insert(line);
                    }
                }
            }
            let mut curves: Vec<Segment> = used.into_iter().map(|i| known[i].clone()).collect();
            if !left.is_empty() {
                let own = chosen.iter().filter(|own| *own.1 == surface);
                let mut tags = own.flat_map(|(&t, _)| &self.net.lists[self.net.tags[t as usize] as usize]);
                let same = |s: u32| s == surface || shapes.surfaces[s as usize] == shapes.surfaces[surface as usize];
                let body = tags.find(|tag| same(tag.surface)).map_or(0, |tag| tag.thing);
                let points = left.iter().flatten().copied().collect();
                curves.extend(self.crossing(shapes, &points, (body, surface), &|t| chosen.get(&t) == Some(&surface))?);
            }
            stored.extend(curves.into_iter().map(|curve| Border { surfaces: [surface; 2], curve }));
        }
        stored.retain(|border| !shapes.borders.contains(border));
        shapes.borders.extend(stored);
        Ok(())
    }
}
