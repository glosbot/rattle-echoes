// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The facets of a body close to a point.

use crate::Mesh;
use crate::measure::{Bounds, Tree};
use num::Vec3;
use std::cell::RefCell;

/// So many times as far as somebody looks from a point the first box goes around it.
const FIRST: f64 = 100.0;

/// The facets of a body in a tree that knows only the surroundings of the places where somebody has asked: the body can
/// be a hundred times as large as what is of interest in it.
pub struct Near<'a> {
    mesh: &'a Mesh,
    known: RefCell<Option<Known>>,
}

/// A box and the triangles that can reach into it.
struct Known {
    bounds: Bounds,
    tree: Tree,
}

impl<'a> Near<'a> {
    pub fn new(mesh: &'a Mesh) -> Near<'a> {
        Near { mesh, known: RefCell::new(None) }
    }

    /// The numbers of the triangles that come this close to a point, in rising order.
    pub fn at(&self, p: Vec3, distance: f64) -> Vec<u32> {
        let mut known = self.known.borrow_mut();
        let holds = |known: &Known| {
            let [low, high] = [p - known.bounds.min, known.bounds.max - p];
            [low.x, low.y, low.z, high.x, high.y, high.z].into_iter().all(|side| side >= distance)
        };
        if let Some(known) = known.as_ref().filter(|known| holds(known)) {
            return known.tree.near(p, distance);
        }
        let old = known.take().map_or(Bounds { min: p, max: p }, |known| known.bounds);
        let made = self.around(old, p, distance);
        let near = made.tree.near(p, distance);
        *known = Some(made);
        near
    }

    /// A box around another one and a point. It is three times as large, so that it seldom has to grow.
    fn around(&self, old: Bounds, p: Vec3, distance: f64) -> Known {
        let min = Vec3::new(old.min.x.min(p.x), old.min.y.min(p.y), old.min.z.min(p.z));
        let max = Vec3::new(old.max.x.max(p.x), old.max.y.max(p.y), old.max.z.max(p.z));
        let size = max - min;
        let more = size.x.max(size.y).max(size.z).max(FIRST * distance);
        let more = Vec3::new(more, more, more);
        let bounds = Bounds { min: min - more, max: max + more };
        let is_in = |t: &u32| {
            let corners = self.mesh.triangles[*t as usize].map(|corner| self.mesh.points[corner as usize]);
            let is_beside = |of: fn(Vec3) -> f64| {
                corners.iter().all(|p| of(*p) < of(bounds.min)) || corners.iter().all(|p| of(*p) > of(bounds.max))
            };
            !(is_beside(|p| p.x) || is_beside(|p| p.y) || is_beside(|p| p.z))
        };
        let numbers: Vec<u32> = (0..self.mesh.triangles.len() as u32).filter(is_in).collect();
        Known { bounds, tree: Tree::of(self.mesh, &numbers) }
    }
}
