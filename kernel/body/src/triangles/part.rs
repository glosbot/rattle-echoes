// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The finished triangles of one face.

use super::wanted::size;
use super::work::pieces;
use geom::Surface;
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// A number with this bit is a point of the face alone, the others are points on edges.
pub(super) const OWN: u32 = 1 << 31;

/// A corner of triangles of one face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    /// `OWN` and a number in `Part::own`, or the number of a point on an edge.
    pub point: u32,
    /// Of the surface, on its own side.
    pub normal: Vec3,
    /// The parameters on the surface. Where it closes they go on, so no triangle reaches back over a whole turn.
    pub at: [f64; 2],
}

/// Triangles and four-sided pieces of a face, counter-clockwise when seen from the side to which the normal of the surface
/// points.
#[derive(Clone, Debug, Default)]
pub(super) struct Part {
    pub own: Vec<Vec3>,
    pub spots: Vec<Spot>,
    pub triangles: Vec<[u32; 3]>,
    pub quads: Vec<[u32; 4]>,
}

/// After how much the parameters of a surface come back to the same place.
pub(super) fn periods(surface: &Surface) -> [f64; 2] {
    match surface {
        Surface::Plane { .. } => [0.0; 2],
        Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => [TAU, 0.0],
        Surface::Torus { .. } => [TAU, TAU],
        Surface::Spline(spline) => {
            let turn = |closed: bool, (from, to): (f64, f64)| if closed { to - from } else { 0.0 };
            [turn(spline.is_closed_u(), spline.domain_u()), turn(spline.is_closed_v(), spline.domain_v())]
        }
    }
}

/// The value of `t` that is nearest to `to`, after whole turns.
pub(super) fn near(t: f64, to: f64, period: f64) -> f64 {
    if period > 0.0 { t - ((t - to) / period).round() * period } else { t }
}

/// These parameters brought back into the area on which a free surface is known. Beyond its seam the formula goes on to
/// another place. Where the surface is open its end is the nearest place.
pub(super) fn inside(surface: &Surface, at: [f64; 2]) -> [f64; 2] {
    let Surface::Spline(spline) = surface else { return at };
    let within = |t: f64, (low, high): (f64, f64), closed: &dyn Fn() -> bool| {
        if (low..=high).contains(&t) {
            t
        } else if closed() {
            low + (t - low).rem_euclid(high - low)
        } else {
            t.clamp(low, high)
        }
    };
    [
        within(at[0], spline.domain_u(), &|| spline.is_closed_u()),
        within(at[1], spline.domain_v(), &|| spline.is_closed_v()),
    ]
}

/// The normal where these parameters are, on any turn.
fn normal(surface: &Surface, at: [f64; 2]) -> Option<Vec3> {
    let [u, v] = inside(surface, at);
    surface.normal(u, v)
}

/// Corners that one thread works on in one go.
const MANY: usize = 20_000;

impl Part {
    pub fn place(&self, points: &[Vec3], spot: u32) -> Vec3 {
        let point = self.spots[spot as usize].point;
        if point & OWN != 0 { self.own[(point ^ OWN) as usize] } else { points[point as usize] }
    }

    /// Finds the parameters and normals of all corners anew. A point on the seam, at a pole or at the tip of a cone gets
    /// one corner for each side from which it is seen. `feet` holds the parameters of every corner, on any turn.
    pub fn seat(&mut self, surface: &Surface, feet: &[[f64; 2]], threads: usize) {
        let period = periods(surface);
        let old = std::mem::take(&mut self.spots);
        // Where the surface shrinks to a point one of the parameters means nothing
        let lost: Vec<Option<usize>> = pieces(feet.len(), MANY, threads, |range| {
            feet[range].iter().map(|at| lost(surface, *at)).collect::<Vec<_>>()
        })
        .concat();
        // The corners of a point hang together in a chain: the first, and for each the next
        let mut first = vec![u32::MAX; old.len()];
        let mut chain: Vec<u32> = Vec::with_capacity(old.len());
        let mut spots: Vec<Spot> = Vec::with_capacity(old.len());
        // The corner of each before, and the middle of the piece that asked for it first
        let mut asked: Vec<(u32, [f64; 2])> = Vec::with_capacity(old.len());
        let mut corner = |i: u32, middle: [f64; 2]| -> u32 {
            let k = i as usize;
            let mut at = [0, 1].map(|axis| near(feet[k][axis], middle[axis], period[axis]));
            if let Some(axis) = lost[k] {
                at[axis] = middle[axis];
            }
            let mut found = first[k];
            while found != u32::MAX {
                let there = spots[found as usize].at;
                if (0..2).all(|axis| (there[axis] - at[axis]).abs() <= 1e-9 * (1.0 + period[axis])) {
                    return found;
                }
                found = chain[found as usize];
            }
            spots.push(Spot { at, ..old[k] });
            asked.push((i, middle));
            chain.push(first[k]);
            first[k] = spots.len() as u32 - 1;
            spots.len() as u32 - 1
        };
        let middle = |corners: &[u32]| -> [f64; 2] {
            // The corner with the most to say leads: one that has both parameters
            let lead = corners.iter().copied().find(|i| lost[*i as usize].is_none()).unwrap_or(corners[0]);
            let from = feet[lead as usize];
            let mut sum = [0.0; 2];
            for axis in 0..2 {
                let mut count = 0.0;
                for &i in corners {
                    if lost[i as usize] != Some(axis) {
                        sum[axis] += near(feet[i as usize][axis], from[axis], period[axis]);
                        count += 1.0;
                    }
                }
                sum[axis] /= f64::max(count, 1.0);
                // One turn for all triangles beside each other
                if period[axis] > 0.0 {
                    let low = match surface {
                        Surface::Spline(spline) => [spline.domain_u().0, spline.domain_v().0][axis],
                        _ => -PI,
                    };
                    sum[axis] -= ((sum[axis] - low) / period[axis]).floor() * period[axis];
                }
            }
            sum
        };
        for t in &mut self.triangles {
            let middle = middle(t.as_slice());
            *t = t.map(|i| corner(i, middle));
        }
        for q in &mut self.quads {
            let middle = middle(q.as_slice());
            *q = q.map(|i| corner(i, middle));
        }
        let normals = pieces(spots.len(), MANY, threads, |range| {
            let one = |(spot, (i, middle)): (&Spot, &(u32, [f64; 2]))| {
                // Exactly at the tip of a cone rounding decides which way the normal looks
                let at_tip = lost[*i as usize].is_some() && matches!(surface, Surface::Cone { .. });
                let own = if at_tip { None } else { normal(surface, spot.at) };
                own.or_else(|| normal(surface, *middle)).unwrap_or(spot.normal)
            };
            spots[range.clone()].iter().zip(&asked[range]).map(one).collect::<Vec<_>>()
        });
        for (spot, normal) in spots.iter_mut().zip(normals.into_iter().flatten()) {
            spot.normal = normal;
        }
        self.spots = spots;
    }

    /// Turns every piece over, for a face whose outside lies against the normal of its surface.
    pub fn turn_over(&mut self) {
        self.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        self.quads.iter_mut().for_each(|q| q.swap(1, 3));
        self.spots.iter_mut().for_each(|spot| spot.normal = -spot.normal);
    }
}

/// The parameter that has no meaning at a place because the surface shrinks to a point there.
fn lost(surface: &Surface, at: [f64; 2]) -> Option<usize> {
    let d = match surface {
        Surface::Plane { .. } | Surface::Cylinder { .. } => return None,
        Surface::Torus { major, minor, .. } if major > minor => return None,
        Surface::Spline(spline) => spline.derivatives(at[0], at[1]),
        _ => surface.derivatives(at[0], at[1]),
    };
    let (u, v) = (size(d.u), size(d.v));
    // Of a sphere of 5 mm this is a place within a millionth of a millimetre of its pole
    if u < 1e-7 * (1.0 + v) {
        Some(0)
    } else if v < 1e-7 * (1.0 + u) {
        Some(1)
    } else {
        None
    }
}
