// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the points of a net go when it is refined for ever, and how the surface stands there.
//!
//! A step of refinement is a matrix for a point and its neighbours. What stays after endless steps is the point's share
//! in the left eigenvector of the eigenvalue 1, and the two eigenvectors after it give the tangents: J. Stam (1998) for the
//! rules of Catmull and Clark, H. Biermann, A. Levin and D. Zorin (2000) for sharp edges.
//!
//! All functions here want faces with four corners and only sharpnesses of 0 and infinity around the point.

use crate::net::{Net, Rule, Sector};
use num::Vec3;
use std::f64::consts::PI;

/// Steps with which a point at the end of a sharp edge is followed to its place: its error falls by a third or more with
/// each of them.
const STEPS: usize = 100;
/// Steps after which the neighbours of such a point lie in its tangent plane, and are still far enough apart to tell it.
const FLAT: usize = 30;

/// The point and its neighbours: the ends of the edges and the far corners of the faces, relative to the point.
struct Ring {
    ends: Vec<Vec3>,
    far: Vec<Vec3>,
}

fn ring(net: &Net, point: u32, sector: &Sector) -> Ring {
    let p = net.place(point);
    let ends = sector.edges.iter().map(|e| net.place(net.other_end(*e, point)) - p).collect();
    let far = sector.faces.iter().map(|f| {
        let corners = net.face(*f);
        let at = corners.iter().position(|c| *c == point).unwrap_or(0);
        net.place(corners[(at + 2) % corners.len()]) - p
    });
    Ring { ends, far: far.collect() }
}

/// The place of a point on the surface.
pub(crate) fn place(net: &Net, point: u32) -> Vec3 {
    let p = net.place(point);
    match net.rule(point, 0.0) {
        Rule::Corner => p,
        Rule::Crease([a, b]) => (p * 4.0 + net.place(a) + net.place(b)) / 6.0,
        Rule::Smooth => {
            let sector = net.sector(point, net.faces_at(point)[0]);
            let ring = ring(net, point, &sector);
            if !sector.round {
                return p + dart(&ring, STEPS).0;
            }
            let n = sector.faces.len() as f64;
            let sum = |all: &[Vec3]| all.iter().fold(Vec3::ZERO, |sum, q| sum + *q);
            p + (sum(&ring.ends) * 4.0 + sum(&ring.far)) / (n * (n + 5.0))
        }
    }
}

/// The normal of the surface in a point, on the side of a face. `None` where the surface has a corner there, and where only
/// one face lies between two sharp edges: its two sides run into each other there.
pub(crate) fn normal(net: &Net, point: u32, face: u32) -> Option<Vec3> {
    let sector = net.sector(point, face);
    let ring = ring(net, point, &sector);
    let n = sector.faces.len();
    match net.rule(point, 0.0) {
        Rule::Corner => None,
        Rule::Crease(_) if n == 1 => None,
        Rule::Crease(_) => {
            let turn = PI / n as f64;
            let cos = turn.cos();
            // Relative to the point, so its own share falls out
            let mut across = (ring.ends[0] + ring.ends[n]) * (-(1.0 + cos) * (1.0 + 2.0 * cos));
            for i in 1..n {
                across = across + ring.ends[i] * (4.0 * (turn * i as f64).sin());
            }
            for i in 0..n {
                across = across + ring.far[i] * ((turn * i as f64).sin() + (turn * (i + 1) as f64).sin());
            }
            (ring.ends[0] - ring.ends[n]).cross(across).unit()
        }
        Rule::Smooth if !sector.round => {
            let ring = dart(&ring, FLAT).1;
            ring.ends.windows(2).fold(Vec3::ZERO, |sum, pair| sum + pair[0].cross(pair[1])).unit()
        }
        Rule::Smooth => {
            let turn = 2.0 * PI / n as f64;
            let share = 1.0 + turn.cos() + (turn / 2.0).cos() * (2.0 * (9.0 + turn.cos())).sqrt();
            let along = |start: f64| {
                let wave = |i: usize| (turn * (i as f64 - start)).cos();
                (0..n).fold(Vec3::ZERO, |sum, i| {
                    sum + ring.ends[i] * (share * wave(i)) + ring.far[i] * (wave(i) + wave(i + 1))
                })
            };
            // A quarter of a turn apart
            along(0.0).cross(along(n as f64 / 4.0)).unit()
        }
    }
}

/// Follows a point in which one sharp edge ends: how far it has moved, and its neighbours then, relative to it. The sector
/// begins and ends with the sharp edge.
fn dart(ring: &Ring, steps: usize) -> (Vec3, Ring) {
    let n = ring.far.len();
    let mut way = Vec3::ZERO;
    let mut now = Ring { ends: ring.ends.clone(), far: ring.far.clone() };
    for _ in 0..steps {
        let middles: Vec<Vec3> = (0..n).map(|i| (now.ends[i] + now.ends[i + 1] + now.far[i]) * 0.25).collect();
        let sum = middles.iter().chain(&now.ends[..n]).fold(Vec3::ZERO, |sum, q| sum + *q);
        let step = sum / (n * n) as f64;
        let mut ends: Vec<Vec3> = Vec::with_capacity(n + 1);
        ends.push(now.ends[0] * 0.5 - step);
        for i in 1..n {
            ends.push((now.ends[i] + middles[i - 1] + middles[i]) * 0.25 - step);
        }
        ends.push(ends[0]);
        now = Ring { ends, far: middles.iter().map(|q| *q - step).collect() };
        way = way + step;
    }
    (way, now)
}
