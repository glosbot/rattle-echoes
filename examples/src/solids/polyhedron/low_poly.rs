// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the fox is made of: rings of corners and the triangles between them, a little solid and two slabs.

use super::faceted::{Face, outward};
use echoes_kernel::{Body, Result, Shapes, Vec3, surface::sew};
use std::f64::consts::TAU;

/// A ring of six corners around a centre, spanned by two half axes. With no axes it is a single point.
pub(super) struct Ring {
    pub centre: Vec3,
    pub side: Vec3,
    pub up: Vec3,
}

impl Ring {
    /// A ring that stands across the way forwards, which climbs by `slope` degrees in the plane of x and z.
    pub(super) fn across(x: f64, z: f64, slope: f64, wide: f64, high: f64) -> Ring {
        let (s, c) = slope.to_radians().sin_cos();
        Ring { centre: Vec3::new(x, 0.0, z), side: Vec3::Y * wide, up: Vec3::new(-s, 0.0, c) * high }
    }

    /// A ring that lies flat, for a leg.
    pub(super) fn flat(x: f64, y: f64, z: f64, long: f64, wide: f64) -> Ring {
        Ring { centre: Vec3::new(x, y, z), side: Vec3::X * long, up: Vec3::Y * wide }
    }

    pub(super) fn corners(&self) -> Vec<Vec3> {
        if self.side == Vec3::ZERO {
            return vec![self.centre];
        }
        (0..6)
            .map(|k| {
                let angle = TAU * (f64::from(k) + 0.5) / 6.0;
                self.centre + self.side * angle.cos() + self.up * angle.sin()
            })
            .collect()
    }
}

pub(super) fn point(centre: Vec3) -> Ring {
    Ring { centre, side: Vec3::ZERO, up: Vec3::ZERO }
}

/// The faces of a tube through the rings, closed at both ends.
pub(super) fn tube(rings: &[Ring]) -> Vec<Face> {
    let mut faces = Vec::new();
    for pair in rings.windows(2) {
        let (a, b) = (pair[0].corners(), pair[1].corners());
        let inside = (pair[0].centre + pair[1].centre) * 0.5;
        for k in 0..6 {
            let next = (k + 1) % 6;
            let both = a.len() > 1 && b.len() > 1;
            if a.len() > 1 {
                faces.push(outward(vec![vec![a[k], a[next], b[next % b.len()]]], inside));
            }
            if b.len() > 1 && both {
                faces.push(outward(vec![vec![a[k], b[next], b[k]]], inside));
            } else if b.len() > 1 {
                faces.push(outward(vec![vec![a[0], b[next], b[k]]], inside));
            }
        }
    }
    for (end, near) in [(0, 1), (rings.len() - 1, rings.len() - 2)] {
        let ring = rings[end].corners();
        if ring.len() > 1 {
            faces.push(outward(vec![ring], rings[near].centre));
        }
    }
    faces
}

/// The sewn solid of a tube.
pub(super) fn solid(shapes: &mut Shapes, rings: &[Ring]) -> Result<Body> {
    sew(shapes, &tube(rings))
}

/// A small solid of eight triangles.
pub(super) fn gem(shapes: &mut Shapes, centre: Vec3, size: f64) -> Result<Body> {
    let mut faces = Vec::new();
    for x in [Vec3::X, -Vec3::X] {
        for y in [Vec3::Y, -Vec3::Y] {
            for z in [Vec3::Z, -Vec3::Z] {
                let corners = vec![centre + x * size, centre + y * size, centre + z * size];
                faces.push(outward(vec![corners], centre));
            }
        }
    }
    sew(shapes, &faces)
}

/// A box from its eight corners.
pub(super) fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let ring = |z: f64| {
        vec![
            Vec3::new(low.x, low.y, z),
            Vec3::new(high.x, low.y, z),
            Vec3::new(high.x, high.y, z),
            Vec3::new(low.x, high.y, z),
        ]
    };
    let (bottom, top) = (ring(low.z), ring(high.z));
    let centre = (low + high) * 0.5;
    let mut faces = vec![outward(vec![bottom.clone()], centre), outward(vec![top.clone()], centre)];
    for k in 0..4 {
        let next = (k + 1) % 4;
        faces.push(outward(vec![vec![bottom[k], bottom[next], top[next], top[k]]], centre));
    }
    sew(shapes, &faces)
}

/// A slab of eight corners under the paws.
pub(super) fn meadow(shapes: &mut Shapes) -> Result<Body> {
    let ring = |grow: f64, z: f64| {
        (0..8)
            .map(|k| {
                let angle = TAU * (f64::from(k) + 0.5) / 8.0;
                Vec3::new(-20.0 + (130.0 + grow) * angle.cos(), (65.0 + grow) * angle.sin(), z)
            })
            .collect::<Vec<_>>()
    };
    let (top, bottom) = (ring(0.0, 0.0), ring(10.0, -14.0));
    let centre = Vec3::new(-20.0, 0.0, -7.0);
    let mut faces = vec![outward(vec![top.clone()], centre), outward(vec![bottom.clone()], centre)];
    for k in 0..8 {
        let next = (k + 1) % 8;
        faces.push(outward(vec![vec![bottom[k], bottom[next], top[next]]], centre));
        faces.push(outward(vec![vec![bottom[k], top[next], top[k]]], centre));
    }
    sew(shapes, &faces)
}
