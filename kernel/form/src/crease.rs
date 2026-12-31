// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which edges and points of a cage stay sharp.

use crate::cage::{Cage, SHARPEST, edge};
use crate::choose::{beside, edges_between};
use num::{Error, Result};
use std::collections::BTreeSet;

/// The angle, in radians, by which the faces at an edge have to turn more than asked: below it lies rounding.
const ANGLE: f64 = 1e-9;

fn fits(sharpness: f64) -> Result<()> {
    if (sharpness > 0.0 && sharpness <= SHARPEST) || sharpness == f64::INFINITY {
        return Ok(());
    }
    Err(Error::refused(format!("a sharpness is above 0 and at most {SHARPEST}, or infinite, not {sharpness}")))
}

/// The edges as the cage knows them; refused when there is none or one that is not in the cage.
fn chosen_edges(cage: &Cage, edges: &[[u32; 2]]) -> Result<BTreeSet<[u32; 2]>> {
    if edges.is_empty() {
        return Err(Error::refused("no edges are chosen"));
    }
    let all = cage.edge_faces();
    edges.iter().map(|&e| beside(&all, e).map(|_| edge(e[0], e[1]))).collect()
}

fn chosen_points(cage: &Cage, points: &[u32]) -> Result<BTreeSet<u32>> {
    if points.is_empty() {
        return Err(Error::refused("no points are chosen"));
    }
    if let Some(i) = points.iter().find(|i| **i as usize >= cage.points.len()) {
        return Err(Error::refused(format!("point {i} is not in the cage")));
    }
    Ok(points.iter().copied().collect())
}

/// Gives edges a sharpness (above 0 to `SHARPEST`, or infinite), in place of the one that they had.
pub fn crease(cage: &Cage, edges: &[[u32; 2]], sharpness: f64) -> Result<Cage> {
    cage.check()?;
    fits(sharpness)?;
    let mut result = cage.clone();
    result.creases.extend(chosen_edges(cage, edges)?.into_iter().map(|e| (e, sharpness)));
    result.check()?;
    Ok(result)
}

/// Makes edges smooth again. An edge of a rim stays sharp by itself.
pub fn uncrease(cage: &Cage, edges: &[[u32; 2]]) -> Result<Cage> {
    cage.check()?;
    let mut result = cage.clone();
    for e in chosen_edges(cage, edges)? {
        result.creases.remove(&e);
    }
    result.check()?;
    Ok(result)
}

/// Gives a sharpness to all edges at which the faces turn by more than an angle (radians, 0 up to but not π): the angle
/// between the directions out of the two faces. Says which edges these are; there may be none. Edges at a rim have one
/// face and are left as they are. Refused when a face beside an edge has no area.
pub fn crease_angle(cage: &Cage, angle: f64, sharpness: f64) -> Result<(Cage, Vec<[u32; 2]>)> {
    cage.check()?;
    fits(sharpness)?;
    if !(0.0..std::f64::consts::PI).contains(&angle) {
        return Err(Error::refused("the angle of sharp edges is at least 0 and below 180 degrees"));
    }
    let mut found = Vec::new();
    for (e, faces) in cage.edge_faces() {
        let [first, second] = faces[..] else { continue };
        let (Some(a), Some(b)) = (cage.normal(first), cage.normal(second)) else {
            return Err(Error::refused(format!("a face at the edge {}-{} has no area", e[0], e[1])));
        };
        if a.cross(b).length().atan2(a.dot(b)) > angle + ANGLE {
            found.push(e);
        }
    }
    let mut result = cage.clone();
    result.creases.extend(found.iter().map(|&e| (e, sharpness)));
    result.check()?;
    Ok((result, found))
}

/// Gives a sharpness to the edges around a set of faces, see `edges_between`. A set without a border (all of a closed
/// cage) is refused.
pub fn crease_border(cage: &Cage, faces: &[u32], sharpness: f64) -> Result<Cage> {
    let edges: Vec<[u32; 2]> = edges_between(cage, faces)?.iter().flat_map(|chain| chain.edges()).collect();
    if edges.is_empty() {
        return Err(Error::refused("these faces have no border"));
    }
    crease(cage, &edges, sharpness)
}

/// Gives points a sharpness, in place of the one that they had. With `f64::INFINITY` the surface goes through them.
pub fn sharp_points(cage: &Cage, points: &[u32], sharpness: f64) -> Result<Cage> {
    cage.check()?;
    fits(sharpness)?;
    let mut result = cage.clone();
    result.corners.extend(chosen_points(cage, points)?.into_iter().map(|i| (i, sharpness)));
    result.check()?;
    Ok(result)
}

/// Makes points smooth again.
pub fn unsharp_points(cage: &Cage, points: &[u32]) -> Result<Cage> {
    cage.check()?;
    let mut result = cage.clone();
    for i in chosen_points(cage, points)? {
        result.corners.remove(&i);
    }
    result.check()?;
    Ok(result)
}
