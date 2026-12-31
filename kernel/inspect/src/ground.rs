// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface under a face, ready for many questions about places near it.

use geom::{Finder, Foot, Surface};
use num::Vec3;
use std::cell::Cell;

/// A walk along a spline surface that ends this close to the point, in millimetres, has found the place that was meant.
const NEAR: f64 = 0.01;

/// The exact surface under a face.
pub(crate) struct Ground<'a> {
    pub surface: &'a Surface,
    /// The outside of the body lies against the normal of the surface.
    pub reversed: bool,
    finder: Option<Finder<'a>>,
    closed: bool,
    /// The last answer on a spline surface: the next question is mostly about a place beside it.
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface, reversed: bool) -> Ground<'a> {
        let (finder, closed) = match surface {
            Surface::Spline(spline) => (Some(spline.finder()), spline.is_closed_u() || spline.is_closed_v()),
            _ => (None, false),
        };
        Ground { surface, reversed, finder, closed, last: Cell::new(None) }
    }

    /// The nearest place on the whole surface.
    pub fn nearest(&self, p: Vec3) -> Foot {
        self.finder.as_ref().map_or_else(|| self.surface.nearest(p), |finder| finder.nearest(p))
    }

    /// The place that belongs to a point close to the surface, as those of the facets are. Quicker than `nearest` on a
    /// spline surface.
    pub fn place(&self, p: Vec3) -> Foot {
        let Surface::Spline(spline) = self.surface else { return self.surface.nearest(p) };
        // A closed surface is not walked across its seam, so there the whole of it is searched.
        let walked = self.last.get().filter(|_| !self.closed).map(|(u, v)| spline.nearest_from(p, u, v));
        let foot = walked.filter(|foot| foot.distance.abs() < NEAR).unwrap_or_else(|| self.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    /// The direction out of the body, with length 1. `None` in a tip.
    pub fn out(&self, u: f64, v: f64) -> Option<Vec3> {
        let normal = self.surface.normal(u, v)?;
        Some(if self.reversed { -normal } else { normal })
    }
}
