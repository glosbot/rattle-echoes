// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies that begin or end at faces or bodies: a thin wall beside the outline goes there as a solid, and of
//! that only the faces that stand on the outline stay.

use super::extrusion::{Extrusion, Start, extrusion};
use super::side::{Side, flat};
use super::thin::Thin;
use crate::outline::joined;
use body::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::collections::HashMap;

/// Points further beside a side of the outline than this, in millimetres, do not stand on it.
const BESIDE: f64 = 1e-5;

/// The surface body of an extrusion along a unit vector `way` in the axes of its plane.
pub(crate) fn sheet(shapes: &mut Shapes, step: &Extrusion, way: Vec3) -> Result<Body> {
    let mut far = 0f64;
    let mut whole = Mesh::default();
    for outline in step.areas {
        for (_, piece) in outline.iter().flatten() {
            let (low, high) = piece.bounds();
            far = far.max((high - low).length());
        }
    }
    let has = |outline: &[Border], number: u32| outline.iter().flatten().any(|(curve, _)| *curve == number);
    if let Some((number, _)) = step.single.iter().find(|(number, _)| !step.areas.iter().any(|a| has(a, *number))) {
        return Err(Error::argument(format!("no curve of the outlines has the number {number}, which has a taper")));
    }
    for outline in step.areas {
        let single: Vec<_> = step.single.iter().filter(|(number, _)| has(outline, *number)).copied().collect();
        let areas = std::slice::from_ref(outline);
        // As thin as it has to be to fit beside the bends of the outline
        let mut wall = Err(Error::refused("an extrusion needs an outline"));
        for halves in 0..6 {
            let inwards = far * 0.0137 / f64::from(1 << (2 * halves));
            let thin = Some(Thin { inwards, outwards: 0.0 });
            wall = extrusion(shapes, &Extrusion { areas, thin, single: &single, solid: true, ..*step });
            if wall.is_ok() {
                break;
            }
        }
        let part = standing(step, way, &wall?, areas)?;
        let first = whole.points.len() as u32;
        whole.points.extend(part.points);
        whole.triangles.extend(part.triangles.into_iter().map(|t| t.map(|i| i + first)));
        whole.surfaces.extend(part.surfaces);
    }
    Ok(Body { mesh: whole, solid: false })
}

/// The faces of a wall that stand on the outline itself.
fn standing(step: &Extrusion, way: Vec3, wall: &Body, areas: &[Vec<Border>]) -> Result<Mesh> {
    let mut sides = Vec::new();
    for border in areas.iter().map(|area| joined(area)).collect::<Result<Vec<_>>>()?.iter().flatten() {
        for (number, piece) in border {
            let own = step.single.iter().find(|(curve, _)| curve == number);
            let taper = own.map_or(step.taper, |(_, taper)| *taper);
            sides.push([Side::new(piece, taper[0].tan(), 0)?, Side::new(piece, taper[1].tan(), 0)?]);
        }
    }
    let start = if let Start::At(start) = step.start { start } else { 0.0 };
    // In the plane of the outline, moved back along the way, and how high above it on which side
    let flats = wall.mesh.points.iter().map(|p| {
        let p = step.place.local(*p);
        let along = p.z / way.z;
        let height = (along - start) * way.z.abs();
        (flat(p - way * along), usize::from(height >= 0.0), height.abs())
    });
    let flats: Vec<_> = flats.collect();
    let stands = |point: u32, side: &[Side; 2]| {
        let (p, half, height) = flats[point as usize];
        let side = &side[half];
        let [low, high] = side.span;
        let more = (high - low) * 0.25;
        side.foot(p, height, [low - more, high + more]).is_some_and(|(_, off)| off.abs() < BESIDE)
    };
    let mut faces: HashMap<u32, Vec<u32>> = HashMap::new();
    for (t, number) in wall.mesh.triangles.iter().zip(&wall.mesh.surfaces) {
        faces.entry(*number).or_default().extend(t);
    }
    faces.retain(|_, points| {
        points.sort_unstable();
        points.dedup();
        sides.iter().any(|side| points.iter().all(|point| stands(*point, side)))
    });
    let mut mesh = Mesh::default();
    let mut numbers = vec![u32::MAX; wall.mesh.points.len()];
    for (t, number) in wall.mesh.triangles.iter().zip(&wall.mesh.surfaces) {
        if !faces.contains_key(number) {
            continue;
        }
        mesh.triangles.push(t.map(|i| {
            let own = &mut numbers[i as usize];
            if *own == u32::MAX {
                *own = mesh.points.len() as u32;
                mesh.points.push(wall.mesh.points[i as usize]);
            }
            *own
        }));
        mesh.surfaces.push(*number);
    }
    if mesh.triangles.is_empty() {
        return Err(Error::broken("no face of the wall stands on the outline"));
    }
    Ok(mesh)
}
