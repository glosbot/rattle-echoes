// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lists that ask for a number and not for a limit: the smallest faces, the shortest edges, the narrowest faces, the
//! open borders, the angles of the edges.

use super::mesh::Chain;
use super::{Limits, Weak};
use crate::{Seam, Subject};
use num::{Result, Vec3};
use std::f64::consts::PI;

/// A face or an edge in a list of the smallest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smallness {
    /// The number of the face or of the edge in the topology.
    pub number: u32,
    /// Its size: area in mm², length or width in mm.
    pub size: f64,
    /// A point of it: on the face, or the middle of the edge.
    pub point: Vec3,
}

/// Which way an edge folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// The body is convex there.
    Convex,
    /// The body is hollow there.
    Hollow,
    /// Both faces go on into each other: below the smooth limit of the check all along.
    Smooth,
    /// Convex in one place and hollow in another.
    Both,
}

/// The angle of the faces along an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeAngle {
    /// The number of the edge.
    pub edge: u32,
    /// Which way it folds.
    pub turn: Turn,
    /// The smallest angle between the normals of the two faces along the edge, in radians: 0 where they go on smoothly.
    pub least: f64,
    /// The largest one. The angle inside the material is π minus this at a convex edge, π plus it at a hollow one.
    pub most: f64,
    /// The length of the edge in millimetres.
    pub length: f64,
}

/// How many places of an edge are read for its angle.
const PLACES: usize = 9;

fn smallest(mut all: Vec<Smallness>, count: usize) -> Vec<Smallness> {
    all.sort_by(|a, b| a.size.total_cmp(&b.size).then(a.number.cmp(&b.number)));
    all.truncate(count);
    all
}

impl Subject<'_> {
    /// The `count` faces with the smallest area, smallest first.
    pub fn smallest_faces(&self, count: usize) -> Vec<Smallness> {
        let faces = (0..).zip(&self.topology.faces).map(|(number, face)| Smallness {
            number,
            size: face.area,
            point: self.on_face(number).unwrap_or(face.centre),
        });
        smallest(faces.collect(), count)
    }

    /// The `count` shortest edges, shortest first.
    pub fn shortest_edges(&self, count: usize) -> Vec<Smallness> {
        let edges = (0..).zip(&self.topology.edges).map(|(number, edge)| Smallness {
            number,
            size: edge.length,
            point: edge.curve.curve.point(0.5 * (edge.curve.start + edge.curve.end)),
        });
        smallest(edges.collect(), count)
    }

    /// The `count` narrowest faces, narrowest first; `size` is the width of [`Subject::face_width`]. Faces without a
    /// border have none and are left out.
    pub fn narrowest_faces(&self, count: usize) -> Result<Vec<Smallness>> {
        let mut all = Vec::new();
        for (number, face) in (0..).zip(&self.topology.faces) {
            let width = self.face_width(number)?.width;
            if width.is_finite() {
                all.push(Smallness { number, size: width, point: self.on_face(number).unwrap_or(face.centre) });
            }
        }
        Ok(smallest(all, count))
    }

    /// The free borders of a surface body as chains, with the lengths of the curves of their edges. A closed chain
    /// begins and ends with the same point. A solid has none. A free edge has one surface only, so where no line or
    /// circle lies on it, it follows the triangles, within 0.002 mm.
    pub fn free_borders(&self) -> Vec<Chain> {
        let free: Vec<u32> =
            (0..).zip(&self.topology.edges).filter(|(_, e)| e.faces.len() == 1).map(|(n, _)| n).collect();
        let mut used = vec![false; self.topology.edges.len()];
        let mut chains = Vec::new();
        // Open ends first, so that a chain with two ends is walked from one of them.
        let count = |corner: u32| {
            let edges = free.iter().filter_map(|&e| self.topology.edges[e as usize].corners);
            edges.map(|c| c.iter().filter(|&&own| own == corner).count()).sum::<usize>()
        };
        let mut order = free.clone();
        order.sort_by_key(|&e| {
            let ends = self.topology.edges[e as usize].corners;
            (ends.is_none_or(|c| c.iter().all(|&c| count(c) == 2)), e)
        });
        for &first in &order {
            if used[first as usize] {
                continue;
            }
            used[first as usize] = true;
            let edge = &self.topology.edges[first as usize];
            let mut points = sample(&edge.curve);
            let mut length = edge.length;
            let mut closed = edge.corners.is_none_or(|[a, b]| a == b);
            if let Some([mut start, mut end]) = edge.corners {
                if count(start) == 2 && count(end) != 2 {
                    std::mem::swap(&mut start, &mut end);
                    points.reverse();
                }
                while !closed {
                    let next = free.iter().find(|&&e| {
                        !used[e as usize] && self.topology.edges[e as usize].corners.is_some_and(|c| c.contains(&end))
                    });
                    let Some(&next) = next else { break };
                    used[next as usize] = true;
                    let own = &self.topology.edges[next as usize];
                    let [a, b] = own.corners.unwrap_or([end, end]);
                    let mut more = sample(&own.curve);
                    if a != end {
                        more.reverse();
                    }
                    end = if a == end { b } else { a };
                    points.extend(more.into_iter().skip(1));
                    length += own.length;
                    closed = end == start;
                }
            }
            chains.push(Chain { points, length, closed });
        }
        chains
    }

    /// How the faces meet at every edge between two faces: convex or hollow, and by which angles.
    pub fn edge_angles(&self, limits: &Limits) -> Result<Vec<EdgeAngle>> {
        limits.check()?;
        let mut all = Vec::new();
        for (number, edge) in (0..).zip(&self.topology.edges) {
            if edge.faces.len() != 2 {
                continue;
            }
            let (mut least, mut most, mut convex, mut hollow) = (PI, 0.0f64, false, false);
            for i in 0..PLACES {
                let part = (i as f64 + 0.5) / PLACES as f64;
                let t = edge.curve.start + (edge.curve.end - edge.curve.start) * part;
                let Ok(border) = self.border(number, t) else { continue };
                (least, most) = (least.min(border.kink), most.max(border.kink));
                if border.kink > limits.smooth {
                    convex |= border.fold > 0.0;
                    hollow |= border.fold < 0.0;
                }
            }
            let turn = match (convex, hollow) {
                (true, true) => Turn::Both,
                (true, false) => Turn::Convex,
                (false, true) => Turn::Hollow,
                (false, false) => Turn::Smooth,
            };
            all.push(EdgeAngle { edge: number, turn, least: least.min(most), most, length: edge.length });
        }
        Ok(all)
    }

    /// The edges between two faces that are almost smooth: the normals of the faces differ somewhere by more than
    /// `limits.smooth` and nowhere by more than `limits.kink`. That is no fault; each entry says by how much the faces
    /// jump in place, direction and bend (see [`Subject::seam`]).
    pub fn almost_smooth(&self, limits: &Limits) -> Result<Vec<Seam>> {
        limits.check()?;
        let mut found = Vec::new();
        for angle in self.edge_angles(limits)? {
            if angle.most > limits.smooth && angle.most <= limits.kink {
                found.push(self.seam(angle.edge)?);
            }
        }
        Ok(found)
    }

    /// Every place that breaks a limit on the faces and edges of this body, as [`crate::weak_spots`] finds it for a
    /// body that is sound enough to be a `Subject`.
    pub fn weak_places(&self, limits: &Limits) -> Result<Vec<Weak>> {
        limits.check()?;
        let mut weak = Vec::new();
        self.weak_faces(limits, &mut weak)?;
        weak.sort_by_key(|a| a.flaw);
        Ok(weak)
    }
}

/// Places along a piece of a curve, from its start to its end.
fn sample(curve: &geom::Segment) -> Vec<Vec3> {
    let steps = 32;
    let at = |i| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / steps as f64);
    (0..=steps).map(at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weak::mesh::{length_of, middle};

    #[test]
    fn a_chain_is_measured_along_its_points() {
        let points = [Vec3::ZERO, Vec3::X * 3.0, Vec3::new(3.0, 4.0, 0.0)];
        assert_eq!(length_of(&points), 7.0);
        assert_eq!(middle(&points), Vec3::new(2.0, 4.0 / 3.0, 0.0));
    }
}
