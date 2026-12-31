// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the faces together: corners on all of their surfaces, exact borders, shells.

use super::borders::{Borders, borders};
use super::curves::{Border, seated};
use super::groups::{Group, Skin};
use super::parts::Parts;
use super::round::{Kind, Round};
use body::exact::{self, Edge, Face, Loop, Shell, Side};
use geom::Surface;
use num::{Error, Result, Vec3};

/// The groups of a mesh as exact faces.
pub struct Build<'a> {
    pub parts: &'a Parts,
    pub groups: &'a [Group],
    /// The group of each triangle.
    pub of: Vec<u32>,
    pub borders: Borders,
    /// How far the flat sides of each group lie inside of its surface.
    pub deep: Vec<f64>,
    /// The chains that divide one smooth skin, by their numbers; empty when there are none.
    pub seams: Vec<Option<Seam>>,
}

/// A border between two pieces of one smooth skin.
#[derive(Clone, Debug)]
pub struct Seam {
    /// The normals of the skin at both ends.
    pub normals: [Vec3; 2],
    /// Which of its points the curve must meet: the corners of the mesh. The others may be left out.
    pub fixed: Vec<bool>,
}

impl<'a> Build<'a> {
    pub fn new(parts: &'a Parts, groups: &'a [Group], patch_groups: &[u32]) -> Build<'a> {
        let of: Vec<u32> = parts.of.iter().map(|&patch| patch_groups[patch as usize]).collect();
        let deep = groups.iter().map(|group| deep(parts, group)).collect();
        let turns = |[a, b, c]: [u32; 3], sides: [Option<u32>; 2]| {
            let [a, b, c] = [a, b, c].map(|p| parts.point(p));
            let skins: Vec<Skin> = sides.iter().flatten().map(|&g| groups[g as usize].skin).collect();
            let normals: Vec<Vec3> = skins.iter().filter_map(|skin| skin.beside(b)).map(|b| b.1).collect();
            // Where two surfaces cross, their common curve has no corner
            if let [n, m] = normals[..]
                && n.cross(m).length() > 0.2
            {
                return false;
            }
            let (one, two) = (b - a, c - b);
            // Where a skin was cut, two points of its border can nearly be one
            let is_free = sides.iter().flatten().any(|&g| groups[g as usize].skin == Skin::Free);
            if is_free && one.length().min(two.length()) < 0.05 * one.length().max(two.length()) {
                return false;
            }
            one.cross(two).length().atan2(one.dot(two)) > parts.bend
        };
        let borders = borders(&parts.net, &of, groups.len(), turns);
        Build { parts, groups, of, borders, deep, seams: Vec::new() }
    }

    /// The most that a point of these groups can lie beside the exact place.
    fn most(&self, groups: impl Iterator<Item = u32>) -> f64 {
        3.0 * groups.map(|g| self.deep[g as usize]).fold(0.0, f64::max) + 20.0 * self.parts.near
    }

    /// The final places of the ends of all chains, by their points.
    fn corners(&self) -> std::collections::BTreeMap<u32, Vec3> {
        let mut around: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
        for chain in &self.borders.chains {
            for end in [chain.points[0], chain.points[chain.points.len() - 1]] {
                around.entry(end).or_default().extend(chain.groups.iter().flatten());
            }
        }
        around
            .into_iter()
            .map(|(point, mut groups)| {
                groups.sort_unstable();
                groups.dedup();
                let skins: Vec<Skin> = groups.iter().map(|&g| self.groups[g as usize].skin).collect();
                (point, seated(self.parts.point(point), &skins, self.most(groups.into_iter())))
            })
            .collect()
    }

    /// All edges, and the corners in which they meet.
    pub fn edges(&self) -> Result<(Vec<Edge>, Vec<Vec3>)> {
        let places = self.corners();
        let numbers: std::collections::BTreeMap<u32, u32> = places.keys().copied().zip(0..).collect();
        let corners: Vec<Vec3> = places.values().copied().collect();
        let mut edges = Vec::new();
        for (number, chain) in self.borders.chains.iter().enumerate() {
            let last = chain.points.len() - 1;
            let mut points: Vec<Vec3> = chain.points.iter().map(|&p| self.parts.point(p)).collect();
            (points[0], points[last]) = (places[&chain.points[0]], places[&chain.points[last]]);
            let groups = || chain.groups.iter().flatten().copied();
            let skins: Vec<Skin> = groups().map(|g| self.groups[g as usize].skin).collect();
            let border = Border {
                points: &points,
                closed: chain.points[0] == chain.points[last],
                skins: &skins,
                seam: self.seams.get(number).and_then(Option::as_ref),
                near: self.parts.near,
                most: self.most(groups()),
            };
            let curve = border.curve()?;
            edges.push(Edge { curve, start: numbers[&chain.points[0]], end: numbers[&chain.points[last]] });
        }
        Ok((edges, corners))
    }

    /// The exact body. `free` has the surfaces of the free groups, by their numbers.
    pub fn faces(
        &self,
        (edges, mut corners): (Vec<Edge>, Vec<Vec3>),
        free: &std::collections::BTreeMap<usize, Surface>,
    ) -> Result<exact::Body> {
        let mut faces = Vec::new();
        for (number, group) in self.groups.iter().enumerate() {
            let mut loops: Vec<Loop> = Vec::new();
            for own in &self.borders.loops[number] {
                loops.push(Loop::Edges(own.iter().map(|w| Side { edge: w.chain, forward: w.forward }).collect()));
            }
            let (surface, flipped) = match group.skin {
                Skin::Flat(flat) => (flat.surface(), false),
                Skin::Round(round, hollow) => (round.surface(), hollow),
                Skin::Free => (free.get(&number).cloned(), false),
            };
            let surface = surface.ok_or_else(|| Error::broken("a surface without a direction"))?;
            if let Skin::Round(round, _) = group.skin
                && let Some(tip) = self.tip(number, &round)
            {
                corners.push(tip);
                loops.push(Loop::Corner(corners.len() as u32 - 1));
            }
            faces.push(Face { name: String::new(), color: None, surface, flipped, loops });
        }
        let solid = self.parts.net.is_closed();
        let shells = self.shells(solid);
        Ok(exact::Body { solid, shells, faces, edges, corners, gap: 0.0, ..exact::Body::default() })
    }

    /// The tip of a cone that lies inside of its face.
    fn tip(&self, group: usize, round: &Round) -> Option<Vec3> {
        if round.kind != Kind::Cone {
            return None;
        }
        let tip = round.at - round.axis * (round.radius / round.second.tan());
        let near = self.most(std::iter::once(group as u32));
        let corners = || self.groups[group].patches.iter().flat_map(|&p| self.parts.corners[p as usize].iter());
        let point = corners().copied().find(|&c| (self.parts.point(c) - tip).length() <= near)?;
        let on_border = self.borders.loops[group]
            .iter()
            .flatten()
            .any(|walk| self.borders.chains[walk.chain as usize].points.contains(&point));
        (!on_border).then_some(tip)
    }

    /// The faces that hang together, those that enclose material first.
    fn shells(&self, closed: bool) -> Vec<Shell> {
        let count = self.groups.len();
        let mut joined = crate::unclean::Groups::new(count);
        for chain in &self.borders.chains {
            if let [Some(a), Some(b)] = chain.groups {
                joined.join(a, b);
            }
        }
        let mut shells: std::collections::BTreeMap<u32, (f64, Vec<u32>)> = std::collections::BTreeMap::new();
        let triangles = &self.parts.net.mesh.triangles;
        for (number, _) in triangles.iter().enumerate() {
            let [a, b, c] = self.parts.net.corners(number as u32);
            shells.entry(joined.of(self.of[number])).or_default().0 += a.dot(b.cross(c));
        }
        for group in 0..count as u32 {
            shells.entry(joined.of(group)).or_default().1.push(group);
        }
        let mut shells: Vec<(f64, Vec<u32>)> = shells.into_values().collect();
        shells.sort_by(|a, b| b.0.total_cmp(&a.0));
        if closed {
            shells.into_iter().map(|(_, faces)| Shell { closed, faces }).collect()
        } else {
            // A surface body has one shell
            vec![Shell { closed, faces: shells.into_iter().flat_map(|(_, faces)| faces).collect() }]
        }
    }
}

/// How far the middles of the sides and triangles lie beside the surface.
fn deep(parts: &Parts, group: &Group) -> f64 {
    let Skin::Round(round, _) = group.skin else { return 0.0 };
    let mut deep: f64 = 0.0;
    for &t in group.patches.iter().flat_map(|&p| &parts.patches[p as usize].triangles) {
        let [a, b, c] = parts.net.corners(t);
        for p in [(a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0, (a + b + c) / 3.0] {
            deep = deep.max(round.beside(p).0.abs());
        }
    }
    deep
}
