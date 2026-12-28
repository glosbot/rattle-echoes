// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surfaces beside the edges and corners of a body.

use crate::exact::{Body, Side};
use crate::measure::Ground;
use geom::Surface;
use num::Vec3;

/// A place this close to a surface lies on it, in millimetres.
const ON: f64 = 1e-6;

/// So often a place moves towards the surfaces beside it.
const ROUNDS: usize = 12;

/// The faces that meet at every edge and corner, with their surfaces.
pub(super) struct Beside<'a> {
    grounds: Vec<Ground<'a>>,
    edges: Vec<Vec<u32>>,
    corners: Vec<Vec<u32>>,
}

impl<'a> Beside<'a> {
    /// `loops` holds the borders of all faces.
    pub fn new(body: &'a Body, loops: &[Vec<Vec<Side>>]) -> Beside<'a> {
        let (mut edges, mut corners) = (vec![Vec::new(); body.edges.len()], vec![Vec::new(); body.corners.len()]);
        for (face, loops) in loops.iter().enumerate() {
            let put = |faces: &mut Vec<u32>| {
                if faces.last() != Some(&(face as u32)) {
                    faces.push(face as u32);
                }
            };
            for side in loops.iter().flatten() {
                let edge = &body.edges[side.edge as usize];
                put(&mut edges[side.edge as usize]);
                put(&mut corners[edge.start as usize]);
                put(&mut corners[edge.end as usize]);
            }
        }
        Beside { grounds: body.faces.iter().map(|face| Ground::new(&face.surface)).collect(), edges, corners }
    }

    pub fn corner(&self, number: usize, place: Vec3) -> Vec3 {
        self.closer(place, &self.corners[number])
    }

    pub fn edge(&self, number: usize, place: Vec3) -> Vec3 {
        self.closer(place, &self.edges[number])
    }

    /// The place itself where it lies on these surfaces. Files are often less exact: then a place near it that is closer
    /// to all of them, on the way to where they meet. Where they do not meet at all it lies on the planes among them,
    /// because one place beside a plane tilts triangles as long as the face.
    fn closer(&self, place: Vec3, faces: &[u32]) -> Vec3 {
        let look = |p: Vec3| {
            let (mut sum, mut far) = (Vec3::ZERO, 0.0f64);
            for face in faces {
                let ground = &self.grounds[*face as usize];
                let foot = ground.place(p);
                let foot = ground.surface.point(foot.u, foot.v);
                sum = sum + foot;
                far = far.max((foot - p).length());
            }
            (sum / faces.len().max(1) as f64, far)
        };
        let (mut middle, first) = look(place);
        let (mut best, mut least) = (place, first);
        for _ in 0..ROUNDS {
            if least <= ON {
                break;
            }
            let (next, far) = look(middle);
            if far >= least {
                break;
            }
            (best, least, middle) = (middle, far, next);
        }
        if least > ON {
            for _ in 0..ROUNDS {
                best = faces.iter().fold(best, |p, face| self.on_plane(*face, p));
            }
        }
        best
    }

    fn on_plane(&self, face: u32, p: Vec3) -> Vec3 {
        let Surface::Plane { frame } = self.grounds[face as usize].surface else { return p };
        p - frame.z * frame.z.dot(p - frame.origin)
    }
}
