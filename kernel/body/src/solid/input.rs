// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a body from outside can be worked with: its numbers must lead somewhere, and its surfaces must be its own.

use crate::{Mesh, Shapes};
use geom::{Frame, Surface};
use num::Vec3;

/// So far a corner may lie beside a surface that it is on, in millimetres. In bodies from a file it can be some
/// hundredths; with the table of another design it is as much as the bodies are large.
const BESIDE: f64 = 0.1;

/// Can the numbers of a mesh be followed at all? Whether it is closed shows later.
pub fn sound(mesh: &Mesh) -> Result<(), String> {
    if mesh.triangles.len() != mesh.surfaces.len() {
        return Err(format!("has {} triangles, but {} surfaces for them", mesh.triangles.len(), mesh.surfaces.len()));
    }
    let count = mesh.points.len();
    if let Some(i) = mesh.triangles.iter().position(|t| t.iter().any(|&corner| corner as usize >= count)) {
        return Err(format!("has a corner in triangle {i} that is not there"));
    }
    match mesh.points.iter().position(|p| !p.is_finite()) {
        Some(i) => Err(format!("has a point {i} that is no place")),
        None => Ok(()),
    }
}

/// Can the numbers of a mesh be followed, those of its surfaces too?
pub fn leads(shapes: &Shapes, mesh: &Mesh) -> Result<(), String> {
    sound(mesh)?;
    match mesh.surfaces.iter().find(|&&number| number as usize >= shapes.surfaces.len()) {
        Some(number) => Err(format!("names surface {number}, which is not there")),
        None => Ok(()),
    }
}

/// Is this the table on which the body counts? Every surface that a triangle names must be there, and on each of them a
/// triangle must lie with all its corners.
///
/// Spline surfaces are not counted, because to measure them takes as long as an operation. Nor is the plane of
/// `Frame::WORLD`: tools have it for sides that are no surface of the design. A tool with sides that name a face beside
/// them and lean away from it is asked with `leads` alone.
pub fn belongs(shapes: &Shapes, mesh: &Mesh) -> Result<(), String> {
    leads(shapes, mesh)?;
    let mut lies = vec![None; shapes.surfaces.len()];
    for (corners, &number) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let (surface, lies) = (&shapes.surfaces[number as usize], &mut lies[number as usize]);
        if *lies != Some(true) {
            let near = |corner: &&u32| beside(surface, mesh.points[**corner as usize]).is_some_and(|off| off <= BESIDE);
            *lies = beside(surface, Vec3::ZERO).map(|_| corners.iter().filter(near).count() == 3);
        }
    }
    let [on, off] = [true, false].map(|is_on| lies.iter().filter(|lies| **lies == Some(is_on)).count());
    match lies.iter().position(|lies| *lies == Some(false)) {
        Some(first) => Err(format!(
            "lies beside {off} of the {} surfaces that it names, first surface {first}: it belongs to another table",
            on + off
        )),
        None => Ok(()),
    }
}

/// Does every triangle lie on the surface that it names, as exactly as facets do?
pub fn rests(surfaces: &[Surface], mesh: &Mesh) -> bool {
    mesh.triangles.iter().zip(&mesh.surfaces).all(|(corners, &number)| {
        surfaces.get(number as usize).is_some_and(|surface| {
            let off = |corner: &u32| surface.nearest(mesh.points[*corner as usize]).distance.abs();
            corners.iter().all(|corner| off(corner) <= 2.0 * geom::DISTANCE)
        })
    })
}

/// How far a point is from a surface, in millimetres, if it is one that counts.
fn beside(surface: &Surface, p: Vec3) -> Option<f64> {
    let off = match surface {
        Surface::Plane { frame } if *frame == Frame::WORLD => return None,
        Surface::Plane { frame } => (p - frame.origin).dot(frame.z),
        Surface::Cylinder { frame, radius } => {
            let p = frame.local(p);
            p.x.hypot(p.y) - radius
        }
        Surface::Cone { frame, radius, half_angle } => {
            let p = frame.local(p);
            (p.x.hypot(p.y) - (radius + p.z * half_angle.tan()).abs()) * half_angle.cos()
        }
        Surface::Sphere { frame, radius } => (p - frame.origin).length() - radius,
        Surface::Torus { frame, major, minor } => {
            let p = frame.local(p);
            let around = |middle: f64| (p.x.hypot(p.y) - middle).hypot(p.z) - minor;
            // A tube thicker than its ring reaches across the axis and has an inner side there. A ball that rolls around
            // a corner narrower than itself leaves such a side.
            let [near, across] = [around(*major), around(-major)];
            if minor > major && across.abs() < near.abs() { across } else { near }
        }
        Surface::Spline(_) => return None,
    };
    Some(off.abs())
}
