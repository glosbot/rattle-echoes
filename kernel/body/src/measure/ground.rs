// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface under a face.

use geom::{Derivatives, Finder, Foot, Surface, Walker};
use num::Vec3;
use std::cell::Cell;
use std::sync::Arc;

/// A walk along a spline surface that comes this close to the point, in mm, has found its nearest place. Facets lie
/// 0.002 mm from their surface, and other parts of a surface that comes back to itself lie farther away.
const NEAR: f64 = 0.01;

/// A place this close to a point of the surface, in mm, is the point itself: far below every sewing gap, far above the
/// rounding of a walk.
const ON: f64 = 1e-6;

/// Fitted edges lie closer than this to their surfaces, in mm. Farther beside a surface that folds over
/// itself, as a rounding with a ball wider than its tip does, several places can lie upright under a point.
const FITTED: f64 = 2e-5;

/// A walk has reached a nearest place when the way from there to the point leans from the normal by less than this, as
/// the sine of the angle.
const UPRIGHT: f64 = 1e-3;

/// The sine of the angle between the two directions of a surface under which it counts as folded back there.
const FOLD: f64 = 1e-2;

/// The exact surface under a face, ready for many questions about places near it.
pub(crate) struct Ground<'a> {
    pub surface: &'a Surface,
    finder: Option<Arc<Finder<'a>>>,
    walker: Option<Walker<'a>>,
    /// Whether a spline surface goes around in u, and in v.
    closed: [bool; 2],
    /// The parameters of the last answer on a spline surface.
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface) -> Ground<'a> {
        let (finder, closed) = match surface {
            Surface::Spline(spline) => (Some(Arc::new(spline.finder())), [spline.is_closed_u(), spline.is_closed_v()]),
            _ => (None, [false; 2]),
        };
        Shared { surface, finder, closed }.ground()
    }

    /// What several threads can share; each makes a ground of its own of it.
    pub fn shared(&self) -> Shared<'a> {
        Shared { surface: self.surface, finder: self.finder.clone(), closed: self.closed }
    }

    pub fn nearest(&self, p: Vec3) -> Foot {
        let Some(finder) = &self.finder else { return self.surface.nearest(p) };
        // The next question is mostly about a place beside the last one, and walking there is ten times faster than
        // searching. What is this close to the surface can only be the place that was meant, unless the walk ended at
        // the seam: then the place can lie a little beyond.
        let near = self.last.get().and_then(|(u, v)| {
            let foot = finder.nearest_from(p, u, v);
            let ended = self.on_seam(foot.u, foot.v);
            if foot.distance.abs() < NEAR && !ended {
                return Some(foot);
            }
            let there = if ended { self.beyond(foot.u, foot.v) } else { self.beyond(u, v) };
            let other = there.map(|(u, v)| finder.nearest_from(p, u, v));
            let nearer = other.filter(|other| other.distance.abs() < foot.distance.abs()).unwrap_or(foot);
            Some(nearer).filter(|foot| foot.distance.abs() < NEAR)
        });
        let foot = near.unwrap_or_else(|| finder.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    /// The place of a point of the surface itself, as those of its borders are. On a wall that leans over its border a
    /// walk can end a little beside the point, where the distance grows to all sides; then the whole surface is searched.
    /// That takes a hundred times as long, so a place that is right under the point needs no search: an edge that was
    /// fitted within 0.00001 mm lies as far beside its surface in all its points.
    pub fn place(&self, p: Vec3) -> Foot {
        let foot = self.nearest(p);
        let Some(finder) = self.finder.as_ref().filter(|_| foot.distance.abs() > ON) else { return foot };
        if foot.distance.abs() < FITTED && self.is_under(&foot, p) {
            return foot;
        }
        let found = finder.nearest(p);
        if found.distance.abs() >= foot.distance.abs() {
            return foot;
        }
        self.last.set(Some((found.u, found.v)));
        found
    }

    /// Whether the way from a place on the surface to a point stands upright on the surface. Where a flat surface is folded
    /// back both of its directions are the same, and a way square to them can lie in the surface.
    fn is_under(&self, foot: &Foot, p: Vec3) -> bool {
        let there = self.surface.derivatives(foot.u, foot.v);
        let way = p - there.point;
        let lean = |along: Vec3| way.dot(along).abs() <= UPRIGHT * way.length() * along.length();
        let is_plain = there.u.cross(there.v).length() > FOLD * there.u.length() * there.v.length();
        is_plain && lean(there.u) && lean(there.v)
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

    /// The point at parameters with its derivatives. Places side by side are had quickly.
    pub fn derivatives(&self, u: f64, v: f64) -> Derivatives {
        match &self.walker {
            Some(walker) => walker.derivatives(u, v),
            None => self.surface.derivatives(u, v),
        }
    }

    /// `None` only where a spline surface has no normal.
    pub fn normal(&self, foot: &Foot) -> Option<Vec3> {
        self.surface.normal(foot.u, foot.v)
    }
}

/// A ground without its last answer.
#[derive(Clone)]
pub(crate) struct Shared<'a> {
    surface: &'a Surface,
    finder: Option<Arc<Finder<'a>>>,
    closed: [bool; 2],
}

impl<'a> Shared<'a> {
    pub fn ground(&self) -> Ground<'a> {
        let walker = if let Surface::Spline(spline) = self.surface { Some(Walker::new(spline)) } else { None };
        let (finder, closed) = (self.finder.clone(), self.closed);
        Ground { surface: self.surface, finder, walker, closed, last: Cell::new(None) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::SplineSurface;
    use std::sync::Arc;

    /// Points a little beside a twisted surface have the same place whether one walks there or searches all of it, also
    /// where they lie beyond its border.
    #[test]
    fn a_walk_finds_what_the_search_finds() {
        let points = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 4.0, 0.0),
            Vec3::new(6.0, 0.0, 0.0),
            Vec3::new(6.0, 4.0, 9.0),
        ];
        let knots = vec![0.0, 0.0, 1.0, 1.0];
        let (knots_u, knots_v) = (knots.clone(), knots);
        let twisted = SplineSurface { degree_u: 1, degree_v: 1, knots_u, knots_v, points, weights: Vec::new() };
        let surface = Surface::Spline(Arc::new(twisted.clone()));
        let ground = Ground::new(&surface);
        for i in 0..=20 {
            for (v, off) in [(0.0, 4e-6), (0.3, -4e-6), (1.0, 3e-3)] {
                let u = f64::from(i) / 20.0;
                let normal = surface.normal(u, v).unwrap();
                let p = surface.point(u, v) + normal * off + Vec3::X * (0.1 * off);
                let (walked, found) = (ground.place(p), twisted.nearest(p));
                assert!((walked.distance.abs() - found.distance.abs()).abs() < 1e-12, "{u} {v}: {walked:?}, {found:?}");
                assert!((walked.u - found.u).abs() < 1e-9 && (walked.v - found.v).abs() < 1e-9);
            }
        }
    }
}
