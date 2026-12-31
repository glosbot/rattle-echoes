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

/// Surfaces that meet in a flatter angle than about 2 degrees count as parallel. Where they go over into each other
/// smoothly, a small gap would move the place many times as far to the side, and the edge would wave.
const LEAN: f64 = 1e-3;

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
            // The steps above are short where surfaces meet in a flat angle. This one goes to where their tangent planes meet
            for _ in 0..ROUNDS {
                let next = self.meeting(best, faces);
                let far = look(next).1;
                if far >= least || far.is_nan() {
                    break;
                }
                (best, least) = (next, far);
            }
        }
        if least > ON {
            for _ in 0..ROUNDS {
                best = faces.iter().fold(best, |p, face| self.on_plane(*face, p));
            }
        }
        best
    }

    /// The place near `p` where the planes that touch these surfaces beside it meet, or come closest to it.
    fn meeting(&self, p: Vec3, faces: &[u32]) -> Vec3 {
        // The sum of n nᵀ, a little larger on the diagonal so that it has an inverse, and the sum of n times the distance
        let mut columns = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| axis * (LEAN * faces.len() as f64));
        let mut right = Vec3::ZERO;
        for face in faces {
            let ground = &self.grounds[*face as usize];
            let foot = ground.place(p);
            let Some(normal) = ground.normal(&foot) else { continue };
            columns[0] = columns[0] + normal * normal.x;
            columns[1] = columns[1] + normal * normal.y;
            columns[2] = columns[2] + normal * normal.z;
            right = right + normal * normal.dot(ground.surface.point(foot.u, foot.v) - p);
        }
        let [a, b, c] = columns;
        let size = a.dot(b.cross(c));
        p + Vec3::new(right.dot(b.cross(c)), right.dot(c.cross(a)), right.dot(a.cross(b))) * (1.0 / size)
    }

    /// How far a place on an edge lies beside the surfaces that meet there, in millimetres.
    pub fn apart(&self, number: usize, place: Vec3) -> f64 {
        let off = |face: &u32| {
            let ground = &self.grounds[*face as usize];
            let foot = ground.place(place);
            (ground.surface.point(foot.u, foot.v) - place).length()
        };
        self.edges[number].iter().map(off).fold(0.0, f64::max)
    }

    fn on_plane(&self, face: u32, p: Vec3) -> Vec3 {
        let Surface::Plane { frame } = self.grounds[face as usize].surface else { return p };
        p - frame.z * frame.z.dot(p - frame.origin)
    }
}
