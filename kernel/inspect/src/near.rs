// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The nearest place of a body, on its exact surfaces and edges.

use crate::Subject;
use num::{Error, Result, Vec3};

/// The facets lie this close to their surface, in millimetres, and so do their borders to the edges.
const FACETS: f64 = 0.003;

/// The nearest place of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// The place, in millimetres.
    pub point: Vec3,
    /// How far away it is, never below 0.
    pub distance: f64,
    /// The number of its face; one of them at an edge.
    pub face: u32,
}

impl Subject<'_> {
    /// The nearest place of the skin of the body, also for a point inside it. It is that of the exact surfaces and edges.
    /// An `Argument` for a point that is not finite.
    pub fn nearest(&self, p: Vec3) -> Result<Near> {
        if !p.is_finite() {
            return Err(Error::argument("the coordinates of a point must be finite numbers"));
        }
        let rough = self.tree.nearest(p);
        let near = self.boxes.nearest_of_each(p, rough.distance + 2.0 * FACETS, &self.owner);
        let mut best: Option<Near> = None;
        for (face, on_facet) in near {
            let found = self.nearest_on_face(face, p, on_facet)?;
            if let Some(found) = found
                && best.is_none_or(|best| found.distance < best.distance)
            {
                best = Some(found);
            }
        }
        best.ok_or_else(|| Error::broken("no face is near the nearest triangle"))
    }

    /// The nearest place of one face to a point, with a place on its facets that lies nearest to the point.
    pub(crate) fn nearest_on_face(&self, face: u32, p: Vec3, on_facet: Vec3) -> Result<Option<Near>> {
        let ground = &self.grounds[face as usize];
        let mut best: Option<Near> = None;
        let mut consider = |point: Vec3| {
            let distance = (point - p).length();
            if best.is_none_or(|best| distance < best.distance) {
                best = Some(Near { point, distance, face });
            }
        };
        // The nearest place of the whole surface, when the face reaches that far; else the one behind its facets,
        // which can lie beyond the border by as much as the facets do, or a place on the border itself.
        let foot = ground.nearest(p);
        let point = ground.surface.point(foot.u, foot.v);
        if self.boxes.near(point, FACETS).iter().any(|&t| self.owner[t as usize] == face)
            && self.holds_place(face, point)?
        {
            consider(point);
            return Ok(best);
        }
        let behind = ground.place(on_facet);
        let point = ground.surface.point(behind.u, behind.v);
        if self.holds_place(face, point)? {
            consider(point);
        }
        for &(edge, _) in self.topology.faces[face as usize].loops.iter().flat_map(|own| &own.edges) {
            let curve = &self.topology.edges[edge as usize].curve;
            consider(curve.curve.point(self.rails[edge as usize].nearest(p)));
        }
        Ok(best)
    }
}
