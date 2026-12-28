// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Volume, centre and inertia of what a closed mesh encloses.

use super::axes::Symmetric;
use super::check::{check, closed, corners, neighbours};
use crate::{Body, Mesh};
use num::{Error, Result, Vec3};

/// Moments of inertia about the centre of mass, for axes through it along x, y and z, in mm⁵ for a density of 1. They
/// are the entries of the symmetric inertia matrix, with x, y and z counted from the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inertia {
    /// About the x axis: the volume times the mean of y² + z².
    pub xx: f64,
    /// About the y axis: the volume times the mean of z² + x².
    pub yy: f64,
    /// About the z axis: the volume times the mean of x² + y².
    pub zz: f64,
    /// Minus the volume times the mean of x y.
    pub xy: f64,
    /// Minus the volume times the mean of y z.
    pub yz: f64,
    /// Minus the volume times the mean of z x.
    pub zx: f64,
}

impl Inertia {
    /// The three main axes through the centre of mass with their moments, smallest first. They are right-handed.
    pub fn main_axes(&self) -> [(f64, Vec3); 3] {
        let Inertia { xx, yy, zz, xy, yz, zx } = *self;
        Symmetric { xx, yy, zz, xy, yz, zx }.axes()
    }
}

/// The moments of inertia of the solid that the facets enclose, for a density of 1. A surface body and an empty one are
/// refused; a mesh that is not closed is `broken`.
pub fn inertia(body: &Body) -> Result<Inertia> {
    if !body.solid {
        return Err(Error::refused("a surface body has no mass"));
    }
    check(&body.mesh)?;
    closed(&body.mesh, &neighbours(&body.mesh)?)?;
    Ok(enclosed(&body.mesh)?.inertia)
}

/// What a closed mesh encloses.
pub(crate) struct Enclosed {
    pub volume: f64,
    /// Seen from the first point of the first triangle.
    pub centre: Vec3,
    pub inertia: Inertia,
}

pub(crate) fn enclosed(mesh: &Mesh) -> Result<Enclosed> {
    // Counted from a point of the body, so that a body far from the origin keeps its digits.
    let base = base(mesh);
    let mut volume = 0.0;
    let mut first = Vec3::ZERO;
    let mut second = Symmetric::default();
    // Each triangle spans a tetrahedron with the base; those of triangles that face the base count negative.
    for triangle in 0..mesh.triangles.len() {
        let [a, b, c] = corners(mesh, triangle).map(|p| p - base);
        // Of the sides and not of the corners: a triangle far from the base keeps its digits, too.
        let six = a.dot((b - a).cross(c - a));
        let sum = a + b + c;
        volume += six;
        first = first + sum * six;
        for v in [a, b, c, sum] {
            second.add(v, six);
        }
    }
    volume /= 6.0;
    if volume <= 0.0 {
        return Err(Error::broken("the solid encloses no volume, or its triangles face inwards"));
    }
    let centre = first / (24.0 * volume);
    let mut about = Symmetric::default();
    about.add(centre, -120.0 * volume);
    let part = |all: f64, shift: f64| (all + shift) / 120.0;
    let (x, y, z) = (part(second.xx, about.xx), part(second.yy, about.yy), part(second.zz, about.zz));
    let inertia = Inertia {
        xx: y + z,
        yy: z + x,
        zz: x + y,
        xy: -part(second.xy, about.xy),
        yz: -part(second.yz, about.yz),
        zx: -part(second.zx, about.zx),
    };
    Ok(Enclosed { volume, centre, inertia })
}

/// A point of the body from which amounts are counted.
pub(crate) fn base(mesh: &Mesh) -> Vec3 {
    mesh.points[mesh.triangles[0][0] as usize]
}

pub(crate) fn area_of([a, b, c]: [Vec3; 3]) -> f64 {
    let across = (b - a).cross(c - a);
    across.dot(across).sqrt() / 2.0
}
