// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What others make of the triangles: places on a picture that is laid over the faces, and points in the middles of the
//! sides.

use super::Triangles;
use crate::measure::Ground;
use crate::{Shapes, Topology};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::HashMap;

/// How a picture lies on each face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Texture {
    /// In millimetres along u and v, so a pattern has the same size on every face. Where a face is not as wide
    /// everywhere, as on a cone or a ball, that holds in the middle of the face.
    Millimetres,
    /// The whole picture once on every face: both numbers from 0 to 1.
    Whole,
}

/// Points in the middles of all sides, for curved pieces with six and eight points as the calculation of strength uses
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct Middles {
    /// On the exact edges and surfaces, in millimetres. Each side has one, whichever pieces share it.
    pub points: Vec<Vec3>,
    /// For each triangle the numbers in `points` of the middles behind its first, second and third corner.
    pub triangles: Vec<[u32; 3]>,
    /// The same for four-sided pieces.
    pub quads: Vec<[u32; 4]>,
    /// The largest distance of a middle from its straight side, in millimetres.
    pub bend: f64,
}

impl Triangles {
    /// The places of all corners on a picture. The first number runs along u, the second along v.
    pub fn texture(&self, shapes: &Shapes, topology: &Topology, texture: Texture) -> Result<Vec<[f64; 2]>> {
        self.fits(topology)?;
        let mut result: Vec<[f64; 2]> = Vec::with_capacity(self.corners.len());
        let mut from = 0;
        for (number, face) in topology.faces.iter().enumerate() {
            let count = self.corners[from..].iter().take_while(|corner| corner.face as usize == number).count();
            let own = &self.corners[from..from + count];
            from += count;
            let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for corner in own {
                for axis in 0..2 {
                    (low[axis], high[axis]) = (low[axis].min(corner.at[axis]), high[axis].max(corner.at[axis]));
                }
            }
            let scale = match texture {
                Texture::Whole => [0, 1].map(|axis| 1.0 / (high[axis] - low[axis]).max(f64::MIN_POSITIVE)),
                Texture::Millimetres => {
                    let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
                    lengths(&shapes.surfaces[face.surface as usize], middle)
                }
            };
            result.extend(own.iter().map(|corner| [0, 1].map(|axis| (corner.at[axis] - low[axis]) * scale[axis])));
        }
        Ok(result)
    }

    fn fits(&self, topology: &Topology) -> Result<()> {
        if self.faces.len() != topology.faces.len() + 1 || self.lines.len() != topology.edges.len() {
            return Err(Error::argument("this is the topology of another body"));
        }
        Ok(())
    }

    /// Points in the middles of all sides, on the exact shape.
    pub fn middles(&self, shapes: &Shapes, topology: &Topology) -> Result<Middles> {
        self.fits(topology)?;
        let mut middles = Middles { points: Vec::new(), triangles: Vec::new(), quads: Vec::new(), bend: 0.0 };
        let mut known: HashMap<[u32; 2], u32> = HashMap::new();
        let key = |a: u32, b: u32| [a.min(b), a.max(b)];
        let chord = |a: u32, b: u32| (self.points[a as usize] + self.points[b as usize]) * 0.5;
        let put = |place: Vec3, chord: Vec3, middles: &mut Middles| {
            middles.bend = middles.bend.max((place - chord).length());
            middles.points.push(place);
            middles.points.len() as u32 - 1
        };
        for (edge, line) in topology.edges.iter().zip(&self.lines) {
            for step in line.windows(2) {
                let chord = chord(step[0], step[1]);
                let place = edge.curve.curve.point(edge.curve.nearest(chord));
                known.insert(key(step[0], step[1]), put(place, chord, &mut middles));
            }
        }
        for (number, face) in topology.faces.iter().enumerate() {
            let surface: &Surface = &shapes.surfaces[face.surface as usize];
            let ground = Ground::new(surface);
            let mut middle = |a: u32, b: u32, middles: &mut Middles| {
                let [a, b] = [a, b].map(|corner| self.corners[corner as usize].point);
                *known.entry(key(a, b)).or_insert_with(|| {
                    let chord = chord(a, b);
                    let foot = ground.nearest(chord);
                    put(surface.point(foot.u, foot.v), chord, middles)
                })
            };
            let ([t0, q0], [t1, q1]) = (self.faces[number], self.faces[number + 1]);
            for t in &self.triangles[t0 as usize..t1 as usize] {
                let own = [0, 1, 2].map(|k| middle(t[k], t[(k + 1) % 3], &mut middles));
                middles.triangles.push(own);
            }
            for q in &self.quads[q0 as usize..q1 as usize] {
                let own = [0, 1, 2, 3].map(|k| middle(q[k], q[(k + 1) % 4], &mut middles));
                middles.quads.push(own);
            }
        }
        Ok(middles)
    }
}

/// How many millimetres one unit of u and one of v are at a place.
fn lengths(surface: &Surface, [u, v]: [f64; 2]) -> [f64; 2] {
    let inside = |t: f64, (low, high): (f64, f64)| {
        if (low..=high).contains(&t) { t } else { low + (t - low).rem_euclid(high - low) }
    };
    let (u, v) = match surface {
        Surface::Spline(spline) => (inside(u, spline.domain_u()), inside(v, spline.domain_v())),
        _ => (u, v),
    };
    let there = surface.derivatives(u, v);
    [there.u.length(), there.v.length()]
}
