// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids that belong to a wall whatever lies around them: the prism on a triangle, the wedge along an outer edge and the
//! ball around a corner.
//!
//! The raw skin counts a place by the pieces and holes that a ball around it has in common with the solid. That may be 0
//! though the place is near: then there is a false hollow in the wall. What parts it from the outside can be thinner than
//! the accuracy, and then flat triangles leave a gap. Such places are filled with the solids over the nearest triangles.

use super::raw::{Raw, between, start};
use super::{Corners, Skin};
use crate::reduce::ground::{beside, long};
use body::Mesh;
use num::{Result, Vec3};
use std::collections::HashSet;

pub struct Filling<'a> {
    raw: Raw<'a>,
    skin: &'a Skin,
    beside: Vec<[u32; 3]>,
    /// What is there already: a triangle, an edge from the triangle with the smaller number, a corner.
    had: HashSet<(u8, u32, u32)>,
}

impl<'a> Filling<'a> {
    /// The solids stay a little inside of the wall, so that no side of them lies in one of the raw skin.
    pub fn new(mesh: &'a Mesh, skin: &'a Skin, distance: f64, within: f64) -> Result<Filling<'a>> {
        let mut raw = start(mesh, distance, Corners::Round, within)?;
        raw.distance -= within / 4.0;
        raw.made.points.clear();
        Ok(Filling { raw, skin, beside: beside(&mesh.triangles), had: HashSet::new() })
    }

    /// All solids so far. Each looks outwards, so together they go around every place in one of them at least once.
    pub fn mesh(&self) -> &Mesh {
        &self.raw.made
    }

    /// Adds what lies over the triangle nearest to a place and those beside it. Gives back whether there was something new.
    pub fn add(&mut self, place: Vec3) -> Result<bool> {
        let foot = self.skin.foot(place);
        let t = foot.triangle;
        let own = self.raw.mesh.triangles[t as usize];
        let mut is_new = false;
        // The place may lie over the side of the triangle: those beside it come as well
        for t in [t].into_iter().chain(self.beside[t as usize]) {
            if t != u32::MAX && self.had.insert((0, t, 0)) {
                self.prism(t);
                is_new = true;
            }
        }
        for k in 0..3 {
            let other = self.beside[t as usize][k];
            if other != u32::MAX && self.had.insert((1, t.min(other), t.max(other))) {
                self.wedge([t, other], [own[k], own[(k + 1) % 3]]);
                is_new = true;
            }
            let is_at = long(self.raw.mesh.points[own[k] as usize] - foot.point) < 0.1 * self.raw.distance;
            if is_at && self.had.insert((2, own[k], 0)) {
                self.ball(own[k])?;
                is_new = true;
            }
        }
        Ok(is_new)
    }

    fn prism(&mut self, t: u32) {
        let step = self.raw.ups[t as usize] * self.raw.distance;
        let low = self.raw.mesh.triangles[t as usize].map(|p| self.raw.mesh.points[p as usize]);
        let [a, b, c] = low.map(|p| self.raw.point(p));
        let [d, e, f] = low.map(|p| self.raw.point(p + step));
        self.raw.add([a, c, b], 0);
        self.raw.add([d, e, f], 0);
        for [p, q, r, s] in [[a, b, e, d], [b, c, f, e], [c, a, d, f]] {
            self.raw.add([p, q, r], 0);
            self.raw.add([p, r, s], 0);
        }
    }

    /// Between the prisms on two triangles, along the side that runs from one point to another in the first.
    fn wedge(&mut self, [one, two]: [u32; 2], ends: [u32; 2]) {
        let bend = self.raw.bend(one, two, ends[0], ends[1]);
        if bend <= 1e-9 {
            return;
        }
        let steps = ((bend / self.raw.turn).ceil() as usize).max(1);
        let [from, to] = [one, two].map(|t| self.raw.ups[t as usize] * self.raw.distance);
        let ways: Vec<Vec3> = (0..=steps).map(|i| between(from, to, i as f64 / steps as f64)).collect();
        let rows = ends.map(|p| {
            let here = self.raw.mesh.points[p as usize];
            let row: Vec<u32> = ways.iter().map(|way| self.raw.point(here + *way)).collect();
            (self.raw.point(here), row)
        });
        let [(a, near), (b, far)] = rows;
        for i in 0..steps {
            let (p, q, r, s) = (near[i], near[i + 1], far[i], far[i + 1]);
            for t in [[a, p, q], [b, s, r], [p, r, q], [q, r, s]] {
                self.raw.add([t[0], t[2], t[1]], 0);
            }
        }
        for t in [[a, b, far[0]], [a, far[0], near[0]], [a, near[steps], b], [b, near[steps], far[steps]]] {
            self.raw.add([t[0], t[2], t[1]], 0);
        }
    }

    fn ball(&mut self, p: u32) -> Result<()> {
        let here = self.raw.mesh.points[p as usize];
        let r = self.raw.distance;
        let [e, n, t, w, s, b] =
            [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z].map(|way| self.raw.point(here + way * r));
        let sides = [[e, n, t], [n, w, t], [w, s, t], [s, e, t], [n, e, b], [w, n, b], [s, w, b], [e, s, b]];
        self.raw.divide(p, sides.to_vec(), &HashSet::new(), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unclean::six_volumes;

    #[test]
    fn every_solid_looks_outwards() {
        // A corner of a block: its own volume tells whether a solid is inside out
        let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        let mesh = Mesh { points, triangles, surfaces: vec![0; 4] };
        let skin = Skin::new(&mesh).unwrap();
        let mut filling = Filling::new(&mesh, &skin, 0.5, 0.01).unwrap();
        let mut last = 0.0;
        let mut size = |filling: &Filling| {
            let made = filling.mesh();
            made.check().unwrap();
            let all = six_volumes(made.triangles.iter().map(|t| t.map(|p| made.points[p as usize]))) / 6.0;
            std::mem::replace(&mut last, all) - all
        };
        filling.prism(0);
        assert!((size(&filling) + 0.5 * 0.4975).abs() < 1e-12);
        filling.wedge([0, 1], [1, 0]);
        // A quarter of a cylinder, in flat steps
        let quarter = std::f64::consts::PI / 4.0 * 0.4975 * 0.4975;
        let wedge = -size(&filling);
        assert!(wedge > 0.95 * quarter && wedge < quarter, "{wedge} of {quarter}");
        filling.ball(3).unwrap();
        let ball = 4.0 / 3.0 * std::f64::consts::PI * 0.4975f64.powi(3);
        let made = -size(&filling);
        assert!(made > 0.9 * ball && made < ball, "{made} of {ball}");
    }
}
