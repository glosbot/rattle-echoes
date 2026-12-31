// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places on the surface: where the points of a cage come to lie, and a cage whose surface goes through given points.

use crate::cage::Cage;
use crate::limit;
use crate::net::Net;
use num::{Error, Result, Vec3};

/// The most rounds of `Cage::through`. An even net gains a digit every 20 rounds.
const ROUNDS: usize = 2000;
/// How near the surface has to come to its points, as a part of the size of the cage.
const NEAR: f64 = 1e-12;
/// How near it has to come at least, as a part of the size of the cage. More than this is no answer.
const LEAST: f64 = 1e-9;

impl Cage {
    /// The cage after so many steps of refinement. It has the same smooth surface. The points of the cage come first and keep
    /// their numbers, then come those of the edges and of the faces of each step.
    pub fn refined(&self, steps: u32) -> Result<Cage> {
        self.check()?;
        let mut count = self.faces.iter().map(Vec::len).sum::<usize>();
        for _ in 0..steps {
            if count > 4_000_000 {
                return Err(Error::limit("a refined cage with more than four million corners"));
            }
            count *= 4;
        }
        let mut net = Net::new(self);
        (0..steps).for_each(|_| net = net.refined());
        Ok(net.cage())
    }

    /// Where each point of the cage lies on the smooth surface.
    pub fn on_surface(&self) -> Result<Vec<Vec3>> {
        let net = self.settled()?;
        Ok((0..self.points.len() as u32).map(|point| limit::place(&net, point)).collect())
    }

    /// The normals of the smooth surface at the points of the cage, outwards. `None` in corners and at sharp edges, where
    /// the surface has none or two.
    pub fn normals_on_surface(&self) -> Result<Vec<Option<Vec3>>> {
        let net = self.settled()?;
        let is_smooth = |point: u32| net.rule(point, 0.0) == crate::net::Rule::Smooth;
        let normal = |point: u32| {
            // The rim is no edge between two sides: the surface has one normal there
            let sharp = net.edges_at(point).iter().any(|e| {
                let edge = &net.edges[*e as usize];
                edge.sharp > 0.0 && edge.faces[1] != crate::net::NONE
            });
            // The end of a sharp edge has one, the edge itself does not
            let is_edge = sharp && !is_smooth(point);
            (!is_edge).then(|| limit::normal(&net, point, net.faces_at(point)[0])).flatten()
        };
        Ok((0..self.points.len() as u32).map(normal).collect())
    }

    /// The net after so many steps that all faces have four corners and what is sharp stays so.
    fn settled(&self) -> Result<Net> {
        self.check()?;
        let sharp = self.creases.values().chain(self.corners.values()).filter(|s| s.is_finite());
        let steps = sharp.fold(0.0f64, |most, s| most.max(s.ceil())) as u32;
        let four = self.faces.iter().all(|face| face.len() == 4);
        let steps = steps.max(u32::from(!four));
        let mut net = Net::new(self);
        for step in 0..steps {
            // After the first two steps only what lies around the points counts
            if step >= 2 {
                net = around(&net, self.points.len());
            }
            net = net.refined();
        }
        Ok(net)
    }

    /// A cage with the same faces whose smooth surface goes through the points of this one: point i of the new cage comes to
    /// lie where point i of this one is. Refused where no cage does that, as for a cube whose corners are to be moved apart by
    /// turns: its surface cannot follow.
    pub fn through(&self) -> Result<Cage> {
        let mut cage = self.clone();
        let size = self.points.iter().map(|p| (*p - self.points[0]).length()).fold(0.0, f64::max);
        let mut last = f64::INFINITY;
        for _ in 0..ROUNDS {
            let now = cage.on_surface()?;
            let off = self.points.iter().zip(&now).map(|(to, from)| *to - *from);
            let most = off.clone().map(Vec3::length).fold(0.0, f64::max);
            // Near the end rounding decides whether it still gets better
            if most <= NEAR * size || (most <= LEAST * size && most >= last) {
                return Ok(cage);
            }
            last = most;
            cage.points.iter_mut().zip(off).for_each(|(p, step)| *p = *p + step);
        }
        Err(Error::refused(format!(
            "no cage of this kind has a smooth surface through all of its points: {last} mm remain"
        )))
    }
}

/// The part of a net around its first points, which keep their numbers.
fn around(net: &Net, points: usize) -> Net {
    let mut faces: Vec<u32> = (0..points as u32).flat_map(|p| net.faces_at(p).iter().copied()).collect();
    faces.sort_unstable();
    faces.dedup();
    net.part_keeping(&faces, points)
}
