// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface under a face.

use geom::{Finder, Foot, Surface};
use num::Vec3;
use std::cell::Cell;

/// A walk along a spline surface that comes this close to the point, in mm, has found its nearest place. Facets lie
/// 0.002 mm from their surface, and other parts of a surface that comes back to itself lie farther away.
const NEAR: f64 = 0.01;

/// A place this close to a point of the surface, in mm, is the point itself: far below every sewing gap, far above the
/// rounding of a walk.
const ON: f64 = 1e-6;

/// The exact surface under a face, ready for many questions about places near it.
pub(crate) struct Ground<'a> {
    pub surface: &'a Surface,
    finder: Option<Finder<'a>>,
    /// Whether a spline surface goes around in u, and in v.
    closed: [bool; 2],
    /// The parameters of the last answer on a spline surface.
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface) -> Ground<'a> {
        let (finder, closed) = match surface {
            Surface::Spline(spline) => (Some(spline.finder()), [spline.is_closed_u(), spline.is_closed_v()]),
            _ => (None, [false; 2]),
        };
        Ground { surface, finder, closed, last: Cell::new(None) }
    }

    pub fn nearest(&self, p: Vec3) -> Foot {
        let (Surface::Spline(spline), Some(finder)) = (self.surface, &self.finder) else {
            return self.surface.nearest(p);
        };
        // The next question is mostly about a place beside the last one, and walking there is ten times faster than
        // searching. What is this close to the surface can only be the place that was meant, unless the walk ended at
        // the seam: then the place can lie a little beyond.
        let near = self.last.get().and_then(|(u, v)| {
            let foot = spline.nearest_from(p, u, v);
            let ended = self.on_seam(foot.u, foot.v);
            if foot.distance.abs() < NEAR && !ended {
                return Some(foot);
            }
            let there = if ended { self.beyond(foot.u, foot.v) } else { self.beyond(u, v) };
            let other = there.map(|(u, v)| spline.nearest_from(p, u, v));
            let nearer = other.filter(|other| other.distance.abs() < foot.distance.abs()).unwrap_or(foot);
            Some(nearer).filter(|foot| foot.distance.abs() < NEAR)
        });
        let foot = near.unwrap_or_else(|| finder.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    /// The place of a point of the surface itself, as those of its borders are. On a wall that leans over its border a
    /// walk can end a little beside the point, where the distance grows to all sides; then the whole surface is searched.
    pub fn place(&self, p: Vec3) -> Foot {
        let foot = self.nearest(p);
        let Some(finder) = self.finder.as_ref().filter(|_| foot.distance.abs() > ON) else { return foot };
        let found = finder.nearest(p);
        if found.distance.abs() >= foot.distance.abs() {
            return foot;
        }
        self.last.set(Some((found.u, found.v)));
        found
    }

    /// Whether a place lies on the seam of a closed spline surface.
    fn on_seam(&self, u: f64, v: f64) -> bool {
        let Surface::Spline(spline) = self.surface else { return false };
        let ends = |t: f64, (first, last): (f64, f64)| t <= first || t >= last;
        self.closed[0] && ends(u, spline.domain_u()) || self.closed[1] && ends(v, spline.domain_v())
    }

    /// The other side of the seam, for a place in the first or last eighth of a closed surface. A walk ends at the seam.
    fn beyond(&self, u: f64, v: f64) -> Option<(f64, f64)> {
        let Surface::Spline(spline) = self.surface else { return None };
        let other = |t: f64, (first, last): (f64, f64)| {
            let part = (t - first) / (last - first);
            if part < 0.125 {
                last
            } else if part > 0.875 {
                first
            } else {
                t
            }
        };
        let there = (
            if self.closed[0] { other(u, spline.domain_u()) } else { u },
            if self.closed[1] { other(v, spline.domain_v()) } else { v },
        );
        (there != (u, v)).then_some(there)
    }

    /// `None` only where a spline surface has no normal.
    pub fn normal(&self, foot: &Foot) -> Option<Vec3> {
        self.surface.normal(foot.u, foot.v)
    }
}
