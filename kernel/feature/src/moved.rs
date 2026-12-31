// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies in another place, and the matrices for it.

use crate::checks::{finite, sized};
use crate::deform::image;
use crate::outline::SAME;
use body::{Body, Border, Mesh, Shapes, topology};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

/// A straight line without ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// Any point on it, in millimetres.
    pub origin: Vec3,
    /// Its length is 1. Angles around the axis are right-handed around it.
    pub direction: Vec3,
}

/// Facets may lie this many times further from their surface after a body was made larger. They were made for
/// `DISTANCE`, and a quarter more still keeps the volume within what a mesh is allowed.
const COARSER: f64 = 1.25;

/// The body in another place; `matrix` counts in millimetres. Moves, mirrors, pattern copies and even scaling all come
/// here. A mirror turns the triangles around, so the inside stays inside. A curved body that becomes more than 1.25 times
/// as large gets new, finer facets on the same surfaces. Stretching and shearing are refused here, because they change
/// the kind of surfaces: [`deform::transformed`](crate::deform::transformed) does them.
pub fn moved(shapes: &mut Shapes, body: &Body, matrix: &Matrix) -> Result<Body> {
    let scale = matrix.even_scale().filter(|_| finite(matrix.origin));
    let scale = scale.ok_or_else(|| Error::refused("a body cannot be stretched, sheared or flattened by a move"))?;
    if *matrix == Matrix::IDENTITY {
        return Ok(body.clone());
    }
    let points: Vec<Vec3> = body.mesh.points.iter().map(|p| matrix.point(*p)).collect();
    fits(&body.mesh.points, &points, scale.abs())?;
    let old: BTreeSet<u32> = body.mesh.surfaces.iter().copied().collect();
    let is_curved = |old: &u32| !matches!(shapes.surfaces.get(*old as usize), Some(Surface::Plane { .. }));
    if scale.abs() > COARSER && old.iter().any(is_curved) {
        let parts = topology(shapes, body)?;
        return image(shapes, body, &parts, matrix);
    }
    let mut places = Vec::new();
    for old in &old {
        let surface = shapes.surfaces.get(*old as usize);
        let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
        places.push(surface.moved(matrix).ok_or_else(|| Error::broken("a surface does not follow its body"))?);
    }
    let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
    let mut taken = BTreeSet::new();
    let found = shapes.numbers(places.iter().cloned());
    for ((old, surface), mut new) in old.into_iter().zip(places).zip(found) {
        // The parts of a divided face have numbers of their own for one surface, and have to keep that
        if !taken.insert(new) {
            new = shapes.surfaces.len() as u32;
            shapes.surfaces.push(surface);
        }
        numbers.insert(old, new);
    }
    let mut borders = Vec::new();
    for border in &shapes.borders {
        if let [Some(a), Some(b)] = border.surfaces.map(|old| numbers.get(&old)) {
            let curve = border.curve.moved(matrix).ok_or_else(|| Error::broken("a border does not follow its body"))?;
            borders.push(Border { surfaces: [*a.min(b), *a.max(b)], curve });
        }
    }
    shapes.store(borders);
    let mut triangles = body.mesh.triangles.clone();
    if scale < 0.0 {
        triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let surfaces = body.mesh.surfaces.iter().map(|old| numbers[old]).collect();
    Ok(Body { mesh: Mesh { points, triangles, surfaces }, solid: body.solid })
}

/// Refuses a move after which the body is too far away to be computed with, or has shrunk to nothing.
fn fits(before: &[Vec3], after: &[Vec3], scale: f64) -> Result<()> {
    for p in after {
        sized("a body moved to a place", &[p.x, p.y, p.z])?;
    }
    let far = before.iter().map(|p| (*p - before[0]).length()).fold(0.0, f64::max);
    if scale < 1.0 && !before.is_empty() && far * scale <= SAME {
        return Err(Error::refused(format!("a body scaled by {scale} is smaller than {SAME} mm")));
    }
    Ok(())
}

/// The matrix that turns around an axis, right-handed, by an angle in radians. Quarter turns are exact: what was level
/// stays level to the last digit.
pub fn turn(axis: &Axis, angle: f64) -> Result<Matrix> {
    let along = axis.direction;
    if !(finite(axis.origin) && (along.length() - 1.0).abs() < 1e-9 && angle.is_finite()) {
        return Err(Error::argument("a turn needs an axis with a direction of length 1, and an angle"));
    }
    let quarters = angle / FRAC_PI_2;
    let (sin, cos) = if (quarters - quarters.round()).abs() < 1e-14 {
        [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarters.round().rem_euclid(4.0) as usize]
    } else {
        angle.sin_cos()
    };
    let put = |v: Vec3| v * cos + along.cross(v) * sin + along * (along.dot(v) * (1.0 - cos));
    Ok(around(axis.origin, put))
}

/// The matrix that mirrors at the x-y plane of a frame. Its z has length 1.
pub fn mirror(plane: &Frame) -> Result<Matrix> {
    if !(finite(plane.origin) && (plane.z.length() - 1.0).abs() < 1e-9) {
        return Err(Error::argument("a mirror needs a plane with a normal of length 1"));
    }
    Ok(around(plane.origin, |v| v - plane.z * (2.0 * plane.z.dot(v))))
}

/// The matrix that makes everything larger or smaller around a point that stays. `factor` is above 0.
pub fn scale(centre: Vec3, factor: f64) -> Result<Matrix> {
    if !(finite(centre) && factor > 0.0 && factor.is_finite()) {
        return Err(Error::argument(format!("a body cannot be scaled by {factor}")));
    }
    Ok(around(centre, |v| v * factor))
}

/// The matrix that changes directions like `put` and leaves one point where it is.
fn around(still: Vec3, put: impl Fn(Vec3) -> Vec3) -> Matrix {
    Matrix { x: put(Vec3::X), y: put(Vec3::Y), z: put(Vec3::Z), origin: still - put(still) }
}

/// Keeps a border between two surfaces that only touch, once.
pub(crate) fn store(shapes: &mut Shapes, border: Border) {
    if !shapes.borders.contains(&border) {
        shapes.borders.push(border);
    }
}
