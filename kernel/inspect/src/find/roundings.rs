// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings: chains of faces that go on smoothly into their neighbours and bend with one radius across.

use super::bevels::Bevelled;
use super::bosses::Boss;
use super::holes::Hole;
use super::look::{Form, Look, SAME, SMOOTH};
use crate::Subject;
use num::Result;
use std::f64::consts::PI;

/// A round wall may cover half a turn and no more than this beyond it, in radians.
const HALF: f64 = 0.01;
/// The radius of a free face may differ from its mean by this part to count as constant.
const STEADY: f64 = 1e-3;
/// So many stations along a free face, and places across at each.
const STATIONS: usize = 7;

/// A chain of rounded faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Blend {
    /// The smallest radius of its cross-sections, in millimetres.
    pub radius: f64,
    /// The largest one; the same as `radius` when it does not change.
    pub largest: f64,
    /// The body is convex across it; false for a rounded inner corner.
    pub convex: bool,
    /// In rising order.
    pub faces: Vec<u32>,
    /// Along the chain, in millimetres; pieces of balls in corners count for nothing.
    pub length: f64,
    /// The faces that it goes on into, in rising order.
    pub between: Vec<u32>,
}

impl Subject<'_> {
    /// The roundings, sorted by the lowest number of their faces.
    ///
    /// A rounded face is a cylinder of at most half a turn, a ring-shaped or ball-shaped face, a cone, or a free face
    /// whose bend across is constant, that goes on smoothly (less than half a degree) into at least two neighbours of
    /// other surfaces. Walls of holes and of bosses are none, and neither are
    /// bevels, but the rounded rims of holes and bosses are. Faces with the same radius
    /// and the same side that go on into each other form one chain, as the twelve edges and eight corners of a rounded
    /// box do.
    pub fn roundings(&self) -> Result<Vec<Blend>> {
        let look = Look::new(self)?;
        let holes = look.holes()?;
        let bosses = look.bosses(&holes)?;
        let bevels = look.bevels(f64::INFINITY)?;
        look.roundings(&holes, &bosses, &bevels)
    }
}

impl Look<'_, '_> {
    pub(super) fn roundings(&self, holes: &[Hole], bosses: &[Boss], bevels: &[Bevelled]) -> Result<Vec<Blend>> {
        let taken: Vec<u32> = holes
            .iter()
            .flat_map(|h| h.faces.iter())
            .chain(bosses.iter().flat_map(|b| b.faces.iter()))
            .copied()
            .filter(|&f| !matches!(self.faces[f as usize].form, Form::Torus { .. }))
            // The cone of a bevel around a corner goes on smoothly into the flat bevels beside it.
            .chain(bevels.iter().flat_map(|b| b.faces.iter().copied()))
            .collect();
        // Cylinders of more than half a turn, however many faces they are cut into.
        let all: Vec<u32> = (0..self.number_of_faces()).collect();
        let cylinders: Vec<u32> =
            all.iter().copied().filter(|&f| matches!(self.faces[f as usize].form, Form::Cylinder { .. })).collect();
        let same =
            |a: u32, b: u32| self.adjacent(a, b) && self.faces[a as usize].form.same(&self.faces[b as usize].form);
        let mut whole = Vec::new();
        for group in self.groups(&cylinders, same) {
            let Some(line) = self.faces[group[0] as usize].form.line() else { continue };
            if self.turn(&group, &line) > PI + HALF {
                whole.extend(group);
            }
        }
        // Face, radii from least to largest, convex.
        let mut found: Vec<(u32, [f64; 2], bool)> = Vec::new();
        for &face in &all {
            let form = self.faces[face as usize].form;
            if taken.contains(&face) || whole.contains(&face) || matches!(form, Form::Plane { .. }) {
                continue;
            }
            let smooth = self.faces[face as usize].next.iter().filter(|&&(other, edge)| {
                self.links[edge as usize].kink < SMOOTH && !self.faces[other as usize].form.same(&form)
            });
            if smooth.count() < 2 {
                continue;
            }
            let radii = match form {
                Form::Cylinder { radius, .. } | Form::Sphere { radius, .. } => Some([radius, radius]),
                Form::Torus { minor, .. } => Some([minor, minor]),
                Form::Cone { line, slope, .. } => {
                    let cos = 1.0 / (1.0 + slope * slope).sqrt();
                    let ends = self.range(face, line.dir, line.origin).map(|t| form.radius_at(&line, t) / cos);
                    Some([ends[0].min(ends[1]), ends[0].max(ends[1])])
                }
                _ => self.steady(face)?,
            };
            if let Some(radii) = radii {
                found.push((face, radii, !self.concave(face)?));
            }
        }
        let faces: Vec<u32> = found.iter().map(|f| f.0).collect();
        let entry = |face: u32| found.iter().find(|f| f.0 == face);
        let joins = |a: u32, b: u32| {
            let (Some(one), Some(two)) = (entry(a), entry(b)) else { return false };
            let smooth = self.between(a, b).any(|e| self.links[e as usize].kink < SMOOTH);
            let fits = one.1[0] <= two.1[1] + SAME && two.1[0] <= one.1[1] + SAME;
            smooth && one.2 == two.2 && fits
        };
        let mut chains = Vec::new();
        for group in self.groups(&faces, joins) {
            let mut radius = f64::INFINITY;
            let mut largest: f64 = 0.0;
            let mut length = 0.0;
            let mut between = Vec::new();
            for &face in &group {
                let Some(&(_, radii, _)) = entry(face) else { continue };
                radius = radius.min(radii[0]);
                largest = largest.max(radii[1]);
                length += self.run(face);
                for &(other, edge) in &self.faces[face as usize].next {
                    if self.links[edge as usize].kink < SMOOTH && !group.contains(&other) {
                        between.push(other);
                    }
                }
            }
            between.sort_unstable();
            between.dedup();
            let convex = entry(group[0]).is_some_and(|f| f.2);
            chains.push(Blend { radius, largest, convex, faces: group, length, between });
        }
        Ok(chains)
    }

    /// The radii of a free face whose cross-sections are arcs: the lines of one of its two parameters are circles, each
    /// of one radius. A radius that changes from line to line is that of a rounding with a changing radius.
    fn steady(&self, face: u32) -> Result<Option<[f64; 2]>> {
        let surface = self.s.grounds[face as usize].surface;
        let geom::Surface::Spline(spline) = surface else { return Ok(None) };
        let (u, v) = (spline.domain_u(), spline.domain_v());
        let at = |range: (f64, f64), i: usize| range.0 + (range.1 - range.0) * (i as f64 / (STATIONS - 1) as f64);
        'ways: for across_v in [false, true] {
            let (mut least, mut most) = (f64::INFINITY, 0.0f64);
            for i in 0..STATIONS {
                let mut radii = Vec::new();
                for j in 0..STATIONS {
                    let (i, j) = if across_v { (i, j) } else { (j, i) };
                    let d = surface.derivatives(at(u, i), at(v, j));
                    let (way, turn) = if across_v { (d.v, d.vv) } else { (d.u, d.uu) };
                    let bend = way.cross(turn).length() / way.length().powi(3);
                    // A straight line, or no line at all.
                    if !(bend > 1e-6 && bend.is_finite()) {
                        continue 'ways;
                    }
                    radii.push(1.0 / bend);
                }
                let mean = radii.iter().sum::<f64>() / radii.len() as f64;
                if radii.iter().any(|r| (r - mean).abs() > STEADY * mean) {
                    continue 'ways;
                }
                (least, most) = (least.min(mean), most.max(mean));
            }
            return Ok(Some([least, most]));
        }
        Ok(None)
    }

    /// How far a rounded face runs along the chain.
    fn run(&self, face: u32) -> f64 {
        match self.faces[face as usize].form {
            Form::Cylinder { line, .. } => {
                let [low, high] = self.range(face, line.dir, line.origin);
                high - low
            }
            Form::Torus { line, major, .. } => major * self.turn(&[face], &line),
            Form::Sphere { .. } => 0.0,
            Form::Cone { line, slope, .. } => {
                let [low, high] = self.range(face, line.dir, line.origin);
                (high - low) * (1.0 + slope * slope).sqrt()
            }
            _ => {
                let edges = self.faces[face as usize].next.iter().filter(|n| self.links[n.1 as usize].kink < SMOOTH);
                edges.map(|n| self.s.topology.edges[n.1 as usize].length).fold(0.0, f64::max)
            }
        }
    }
}
