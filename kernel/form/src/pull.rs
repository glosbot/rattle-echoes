// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving parts of a cage: points, faces and edges by a matrix, soft moves, moves along the normals, and moves that
//! put the smooth surface through given places.

use crate::cage::{Cage, edge};
use crate::thick::vertex_normals;
use num::{Error, Matrix, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The most rounds of `pull_surface`, as in `Cage::through`.
const ROUNDS: usize = 2000;
/// How near the surface has to come to its targets, as a part of the size of the cage.
const NEAR: f64 = 1e-12;
/// How near it has to come at least, as a part of the size of the cage.
const LEAST: f64 = 1e-9;

/// How the pull of `pull_soft` gets less from the chosen points to the end of its reach. `t` is the distance as a
/// part of the reach, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falloff {
    /// 1 - t: a cone with a tip.
    Linear,
    /// 1 - 3t² + 2t³: flat at the chosen points and at the end.
    Smooth,
    /// √(1 - t²): a dome, flat at the chosen points and steep at the end.
    Round,
}

impl Falloff {
    fn weight(self, t: f64) -> f64 {
        match self {
            Falloff::Linear => 1.0 - t,
            Falloff::Smooth => 1.0 - t * t * (3.0 - 2.0 * t),
            Falloff::Round => ((1.0 - t) * (1.0 + t)).sqrt(),
        }
    }
}

/// Checks the cage and that the numbers name points of it; each point once, in the order of the numbers.
pub(crate) fn chosen_points(cage: &Cage, points: &[u32]) -> Result<BTreeSet<u32>> {
    cage.check()?;
    if points.is_empty() {
        return Err(Error::refused("no points are chosen"));
    }
    if let Some(p) = points.iter().find(|p| **p as usize >= cage.points.len()) {
        return Err(Error::refused(format!("point {p} is not in the cage")));
    }
    Ok(points.iter().copied().collect())
}

/// Checks the cage and that the numbers name faces of it; each face once, in the order of the numbers.
pub(crate) fn chosen_faces(cage: &Cage, faces: &[u32]) -> Result<BTreeSet<u32>> {
    cage.check()?;
    if faces.is_empty() {
        return Err(Error::refused("no faces are chosen"));
    }
    if let Some(f) = faces.iter().find(|f| **f as usize >= cage.faces.len()) {
        return Err(Error::refused(format!("face {f} is not in the cage")));
    }
    Ok(faces.iter().copied().collect())
}

fn usable(matrix: &Matrix) -> Result<()> {
    if [matrix.x, matrix.y, matrix.z, matrix.origin].iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(Error::refused("the matrix is not finite"))
    }
}

/// Turns the faces of those pieces of the cage around whose points are all chosen.
fn turn_over(cage: &mut Cage, chosen: &BTreeSet<u32>) {
    // Each point gets the smallest number of its piece
    let mut piece: Vec<u32> = (0..cage.points.len() as u32).collect();
    let root = |piece: &mut Vec<u32>, mut i: u32| {
        while piece[i as usize] != i {
            piece[i as usize] = piece[piece[i as usize] as usize];
            i = piece[i as usize];
        }
        i
    };
    for face in &cage.faces {
        for &other in &face[1..] {
            let (a, b) = (root(&mut piece, face[0]), root(&mut piece, other));
            piece[a.max(b) as usize] = a.min(b);
        }
    }
    let mut whole = vec![true; cage.points.len()];
    for i in 0..cage.points.len() as u32 {
        if !chosen.contains(&i) {
            whole[root(&mut piece, i) as usize] = false;
        }
    }
    for face in &mut cage.faces {
        if whole[root(&mut piece, face[0]) as usize] {
            face.reverse();
        }
    }
}

fn moved(cage: &Cage, chosen: &BTreeSet<u32>, matrix: &Matrix) -> Result<Cage> {
    usable(matrix)?;
    let mut result = cage.clone();
    for &i in chosen {
        result.points[i as usize] = matrix.point(cage.points[i as usize]);
    }
    if matrix.determinant() < 0.0 {
        turn_over(&mut result, chosen);
    }
    result.check()?;
    Ok(result)
}

/// The cage with the chosen points moved by a matrix (millimetres), each point once. Numbers, creases and corners stay.
/// A matrix that mirrors turns the faces of each piece around whose points are all chosen; a mirrored part of a piece
/// keeps its faces as they are.
pub fn move_points(cage: &Cage, points: &[u32], matrix: &Matrix) -> Result<Cage> {
    moved(cage, &chosen_points(cage, points)?, matrix)
}

/// The cage with the points of the chosen faces moved by a matrix, each point once. See `move_points`.
pub fn move_faces(cage: &Cage, faces: &[u32], matrix: &Matrix) -> Result<Cage> {
    let points = chosen_faces(cage, faces)?.iter().flat_map(|f| cage.faces[*f as usize].iter().copied()).collect();
    moved(cage, &points, matrix)
}

/// The cage with the ends of the chosen edges moved by a matrix, each point once. An edge is given by its two points,
/// in either order; one that is not in the cage is refused. See `move_points`.
pub fn move_edges(cage: &Cage, edges: &[[u32; 2]], matrix: &Matrix) -> Result<Cage> {
    cage.check()?;
    if edges.is_empty() {
        return Err(Error::refused("no edges are chosen"));
    }
    let known = cage.edge_faces();
    if let Some([a, b]) = edges.iter().find(|[a, b]| !known.contains_key(&edge(*a, *b))) {
        return Err(Error::refused(format!("the edge {a}-{b} is not in the cage")));
    }
    moved(cage, &edges.iter().flatten().copied().collect(), matrix)
}

/// The cage with the chosen points moved by a matrix, and the points within `reach` millimetres of one of them going
/// along: each point by the part of its own way (to where the matrix would put it) that `falloff` gives for its
/// straight distance to the nearest chosen point. Chosen points go the whole way, points at `reach` or farther stay.
pub fn pull_soft(cage: &Cage, points: &[u32], matrix: &Matrix, reach: f64, falloff: Falloff) -> Result<Cage> {
    let chosen = chosen_points(cage, points)?;
    usable(matrix)?;
    if !(reach > 0.0 && reach.is_finite()) {
        return Err(Error::refused("the reach of a soft pull has to be above 0 and finite"));
    }
    let mut result = cage.clone();
    for (i, p) in cage.points.iter().enumerate() {
        let near = chosen.iter().map(|c| (cage.points[*c as usize] - *p).length()).fold(f64::INFINITY, f64::min);
        if near < reach {
            let weight = falloff.weight(near / reach);
            result.points[i] = *p + (matrix.point(*p) - *p) * weight;
        }
    }
    result.check()?;
    Ok(result)
}

/// The cage with the chosen points moved `distance` millimetres along their normals, outwards when positive. The normal
/// of a point is that of the smooth surface there; in corners and at sharp edges, where the surface has none or two, it
/// is the mean of the normals of the faces around, weighted by their angles at the point (G. Thürmer and C. Wüthrich,
/// 1998). All normals are those of the cage before the move.
pub fn along_normals(cage: &Cage, points: &[u32], distance: f64) -> Result<Cage> {
    let chosen = chosen_points(cage, points)?;
    if !(distance.is_finite() && distance != 0.0) {
        return Err(Error::refused("the distance along the normals has to be finite and not 0"));
    }
    let surface = cage.normals_on_surface()?;
    let flat = vertex_normals(cage);
    let mut result = cage.clone();
    for &i in &chosen {
        let normal = surface[i as usize]
            .or(flat[i as usize])
            .ok_or_else(|| Error::refused(format!("point {i} of the cage has no normal")))?;
        result.points[i as usize] = cage.points[i as usize] + normal * distance;
    }
    result.check()?;
    Ok(result)
}

/// The cage in which some points are moved so that the smooth surface goes through given places: the surface point of
/// point i of the new cage is at the place given for i (millimetres). All other points of the cage stay where they are.
///
/// The chosen points are corrected again and again by what is missing, as in `Cage::through`. Refused where that does not
/// come to the places, where a point is named twice, and where nothing is named.
pub fn pull_surface(cage: &Cage, targets: &[(u32, Vec3)]) -> Result<Cage> {
    let indices: Vec<u32> = targets.iter().map(|t| t.0).collect();
    let chosen = chosen_points(cage, &indices)?;
    if chosen.len() != targets.len() {
        return Err(Error::refused("a point is given two places"));
    }
    if targets.iter().any(|t| !t.1.is_finite()) {
        return Err(Error::refused("a place for the surface is not finite"));
    }
    let wanted: BTreeMap<u32, Vec3> = targets.iter().copied().collect();
    let first = cage.points[0];
    let all = cage.points.iter().chain(wanted.values());
    let size = all.map(|p| (*p - first).length()).fold(0.0, f64::max);
    let mut result = cage.clone();
    let mut last = f64::INFINITY;
    for _ in 0..ROUNDS {
        let now = result.on_surface()?;
        let off: Vec<(u32, Vec3)> = wanted.iter().map(|(i, to)| (*i, *to - now[*i as usize])).collect();
        let most = off.iter().map(|o| o.1.length()).fold(0.0, f64::max);
        if !most.is_finite() {
            break;
        }
        if most <= NEAR * size || (most <= LEAST * size && most >= last) {
            result.check()?;
            return Ok(result);
        }
        last = most;
        for (i, step) in off {
            result.points[i as usize] = result.points[i as usize] + step;
        }
    }
    Err(Error::refused(format!(
        "the surface cannot be pulled through the places by the chosen points alone: {last} mm remain"
    )))
}
