// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lets a tool that was closed with round caps reach a little past them.
//!
//! Two bodies whose round faces lie on each other have different facets there, and between those thin films would stay
//! behind. So before a tool is copied each round cap moves outwards by a few times the distance of facets, and the faces
//! beside it go on to it. The cap lies in the air of a pocket or inside of the body under a boss, so nothing of it is
//! seen in the result.

use crate::checks::missing;
use body::{Body, Shapes};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// How far past a round cap, in millimetres. The facets of the cap and those of the body may each be `DISTANCE` off.
const REACH: f64 = 3.0 * DISTANCE;

/// The tool with the faces on the surfaces `caps` moved out of it. `smallest` is the size of the smallest copy, as a
/// part of the original.
pub(super) fn reaching(shapes: &mut Shapes, tool: &Body, caps: &BTreeSet<u32>, smallest: f64) -> Result<Body> {
    if caps.is_empty() {
        return Ok(tool.clone());
    }
    let by = REACH / smallest.min(1.0);
    let mut tool = tool.clone();
    let mut moved: BTreeMap<u32, Surface> = BTreeMap::new();
    let mut around: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); tool.mesh.points.len()];
    for (triangle, number) in tool.mesh.triangles.iter().zip(&tool.mesh.surfaces) {
        triangle.iter().for_each(|i| _ = around[*i as usize].insert(*number));
        if caps.contains(number) && !moved.contains_key(number) {
            let surface = &shapes.surfaces[*number as usize];
            let middle = triangle.iter().fold(Vec3::ZERO, |sum, i| sum + tool.mesh.points[*i as usize]) / 3.0;
            let foot = surface.nearest(middle);
            let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a cap without a normal"))?;
            let out = across(triangle, &tool.mesh.points).dot(normal);
            moved.insert(*number, beside(surface, if out > 0.0 { by } else { -by })?);
        }
    }
    let old = tool.mesh.points.clone();
    for (point, numbers) in tool.mesh.points.iter_mut().zip(&around) {
        if numbers.iter().any(|number| caps.contains(number)) {
            let surface = |number: &u32| moved.get(number).unwrap_or(&shapes.surfaces[*number as usize]);
            *point = settled(*point, &numbers.iter().map(surface).collect::<Vec<_>>())?;
        }
    }
    for triangle in &tool.mesh.triangles {
        let [before, after] = [&old, &tool.mesh.points].map(|points| across(triangle, points));
        if before != after && before.dot(after) <= 0.0 {
            return Err(too_flat());
        }
    }
    let numbers: BTreeMap<u32, u32> = moved.into_iter().map(|(old, surface)| (old, shapes.number(surface))).collect();
    for number in &mut tool.mesh.surfaces {
        *number = *numbers.get(number).unwrap_or(number);
    }
    Ok(tool)
}

fn too_flat() -> Error {
    missing("a pattern of faces that run out into a round face at a very flat angle")
}

fn across(triangle: &[u32; 3], points: &[Vec3]) -> Vec3 {
    let [a, b, c] = triangle.map(|i| points[i as usize]);
    (b - a).cross(c - a)
}

/// The surface at a distance from another one, on the side to which its normal points.
fn beside(surface: &Surface, by: f64) -> Result<Surface> {
    let mut surface = surface.clone();
    let left = match &mut surface {
        Surface::Plane { frame } => {
            frame.origin = frame.origin + frame.z * by;
            1.0
        }
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } | Surface::Torus { minor: radius, .. } => {
            *radius += by;
            *radius
        }
        Surface::Cone { radius, half_angle, .. } => {
            // Behind the tip the normal points to the other side of the outline; `settled` then finds no place.
            *radius += by / half_angle.cos();
            1.0
        }
        Surface::Spline(_) => return Err(missing("a pattern of faces that end in a spline surface")),
    };
    if left > 0.0 { Ok(surface) } else { Err(Error::refused("a round face that is too small for a pattern of faces")) }
}

/// The place near a point that lies on all of these surfaces: Newton's method with the shortest step that brings the
/// point onto all planes that touch them.
fn settled(from: Vec3, surfaces: &[&Surface]) -> Result<Vec3> {
    let mut p = from;
    for _ in 0..50 {
        let mut step = Vec3::ZERO;
        let mut off: f64 = 0.0;
        let mut basis: Vec<Vec3> = Vec::with_capacity(3);
        for surface in surfaces {
            let foot = surface.nearest(p);
            let normal = surface.normal(foot.u, foot.v).ok_or_else(too_flat)?;
            off = off.max(foot.distance.abs());
            let rest = basis.iter().fold(normal, |rest, e| rest - *e * e.dot(normal));
            // Surfaces that touch smoothly say the same thing twice.
            if rest.length() > 1e-3 {
                let e = rest / rest.length();
                step = step - e * ((foot.distance + step.dot(normal)) / rest.length());
                basis.push(e);
            }
        }
        if off < 1e-9 {
            return Ok(p);
        }
        p = p + step;
    }
    Err(too_flat())
}
