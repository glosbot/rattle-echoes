// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mesh whose triangles know their neighbours, so that single edges can change.

use super::piece::Mark;
use crate::Mesh;
use std::collections::{BTreeMap, BTreeSet};

/// The other of two triangles, and what both become when their common edge goes across them.
pub type Turn = (usize, [[u32; 3]; 2]);

pub struct Net<'a> {
    pub mesh: Mesh,
    marks: Vec<Mark>,
    /// Points at which there are other triangles, too, that nobody sees here.
    rim: &'a BTreeSet<u32>,
    /// The triangle that runs from one point to another.
    sides: BTreeMap<(u32, u32), usize>,
    gone: Vec<bool>,
}

impl Net<'_> {
    pub fn new(mesh: Mesh, marks: Vec<Mark>, rim: &BTreeSet<u32>) -> Net<'_> {
        let mut net = Net { gone: vec![false; marks.len()], mesh, marks, rim, sides: BTreeMap::new() };
        (0..net.gone.len()).for_each(|t| net.set(t, net.mesh.triangles[t]));
        net
    }

    /// The mesh without the triangles that are gone, and what is known of the others.
    pub fn done(self) -> (Mesh, Vec<Mark>) {
        let mut made = Mesh { points: self.mesh.points, ..Mesh::default() };
        let mut marks = Vec::with_capacity(self.gone.len());
        for t in (0..self.gone.len()).filter(|&t| !self.gone[t]) {
            made.triangles.push(self.mesh.triangles[t]);
            made.surfaces.push(self.mesh.surfaces[t]);
            marks.push(self.marks[t]);
        }
        (made, marks)
    }

    pub fn is_gone(&self, t: usize) -> bool {
        self.gone[t]
    }

    pub fn is_clear(&self, t: usize) -> bool {
        self.marks[t].clear
    }

    /// How the edge at side `k` of a triangle can turn. `None` where the new edge is there already, or could be.
    pub fn turn(&self, t: usize, k: usize) -> Option<Turn> {
        let [u, v, x] = [0, 1, 2].map(|i| self.mesh.triangles[t][(k + i) % 3]);
        let behind = *self.sides.get(&(v, u))?;
        let y = *self.mesh.triangles[behind].iter().find(|&&corner| corner != u && corner != v)?;
        let is_seen = !(self.rim.contains(&x) && self.rim.contains(&y));
        let is_new = is_seen && x != y && !self.sides.contains_key(&(x, y)) && !self.sides.contains_key(&(y, x));
        is_new.then_some((behind, [[u, y, x], [y, v, x]]))
    }

    /// Lets the common edge of two triangles go across them. Both belong to the face of the second one then.
    pub fn apply(&mut self, t: usize, (behind, parts): Turn) {
        self.forget(t);
        self.forget(behind);
        self.set(t, parts[0]);
        self.set(behind, parts[1]);
        self.mesh.surfaces[t] = self.mesh.surfaces[behind];
        self.marks[t].clear = self.marks[behind].clear;
    }

    /// Makes one point of two and gives back the triangles that are gone, or nothing where that would fold the mesh.
    pub fn join(&mut self, stays: u32, goes: u32) -> Vec<usize> {
        if self.rim.contains(&stays) || self.rim.contains(&goes) {
            return Vec::new();
        }
        if self.beside(stays).intersection(&self.beside(goes)).count() != 2 {
            return Vec::new();
        }
        let own = self.around(goes);
        own.iter().for_each(|&t| self.forget(t));
        let (gone, others): (Vec<usize>, Vec<usize>) =
            own.into_iter().partition(|&t| self.mesh.triangles[t].contains(&stays));
        gone.iter().for_each(|&t| self.gone[t] = true);
        for t in others {
            let corners = self.mesh.triangles[t];
            self.set(t, corners.map(|corner| if corner == goes { stays } else { corner }));
        }
        gone
    }

    /// The points to which an edge goes from a point.
    pub fn beside(&self, point: u32) -> BTreeSet<u32> {
        let corners = self.around(point).into_iter().flat_map(|t| self.mesh.triangles[t]);
        corners.filter(|&other| other != point).collect()
    }

    /// The triangles around a point.
    pub fn around(&self, point: u32) -> Vec<usize> {
        self.sides.range((point, 0)..=(point, u32::MAX)).map(|(_, &t)| t).collect()
    }

    fn set(&mut self, t: usize, corners: [u32; 3]) {
        self.mesh.triangles[t] = corners;
        (0..3).for_each(|k| {
            self.sides.insert((corners[k], corners[(k + 1) % 3]), t);
        });
    }

    fn forget(&mut self, t: usize) {
        let corners = self.mesh.triangles[t];
        (0..3).for_each(|k| {
            self.sides.remove(&(corners[k], corners[(k + 1) % 3]));
        });
    }
}
