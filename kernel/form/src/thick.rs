// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thickness: a second layer of a cage at a distance, and a cage whose smooth surface runs at a distance from another.

use crate::cage::{Cage, FAR, edge};
use crate::crossing::uncrossed;
use crate::straighten::eigen;
use num::{Error, Result, Vec3};

/// A direction of the faces around a point counts as unsettled when its eigenvalue is below this part of the largest.
/// Between two faces this is an angle of 3.6 degrees; to leave such a direction out costs 0.05 % of the distance.
const FLAT: f64 = 1e-3;
/// The farthest a point may go, as a multiple of the distance. Farther, the faces around fold back on each other.
const FARTHEST: f64 = 10.0;

/// What the rim of a thickened open cage looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    /// Quads between the two layers, all edges smooth: a round rim.
    Smooth,
    /// Quads between the two layers, both rims sharp for ever.
    Sharp,
    /// No wall: two separate open layers.
    Open,
}

/// A thickened cage. The points of the old cage keep their numbers, those of the new layer follow in the same order.
/// The faces of the old cage keep their numbers too.
#[derive(Clone, Debug, PartialEq)]
pub struct Thick {
    /// The new cage.
    pub cage: Cage,
    /// The faces of the new layer, in the order of the old faces.
    pub layer: Vec<u32>,
    /// The faces of the rim wall; none for a closed cage and for `Wall::Open`.
    pub wall: Vec<u32>,
}

/// The angle of a face at its corner number `at`.
pub(crate) fn angle_at(cage: &Cage, face: &[u32], at: usize) -> f64 {
    let n = face.len();
    let p = cage.points[face[at] as usize];
    let a = cage.points[face[(at + 1) % n] as usize] - p;
    let b = cage.points[face[(at + n - 1) % n] as usize] - p;
    a.cross(b).length().atan2(a.dot(b))
}

/// The normal of each point of the cage: the mean of the normals of its faces, weighted by their angles there.
pub(crate) fn vertex_normals(cage: &Cage) -> Vec<Option<Vec3>> {
    let mut sums = vec![Vec3::ZERO; cage.points.len()];
    for (f, face) in cage.faces.iter().enumerate() {
        if let Some(n) = cage.normal(f as u32) {
            for (at, &p) in face.iter().enumerate() {
                sums[p as usize] = sums[p as usize] + n * angle_at(cage, face, at);
            }
        }
    }
    sums.into_iter().map(Vec3::unit).collect()
}

/// The way of a point so that each plane (normal, weight) through it moves `distance` along its normal: the shortest
/// least-squares solution of normal · way = distance. `point` names the point for the message.
pub(crate) fn offset_way(planes: &[(Vec3, f64)], distance: f64, point: u32) -> Result<Vec3> {
    let mut matrix = [[0.0; 3]; 3];
    let mut right = Vec3::ZERO;
    for &(n, weight) in planes {
        let row = [n.x, n.y, n.z];
        for i in 0..3 {
            for j in 0..3 {
                matrix[i][j] += weight * row[i] * row[j];
            }
        }
        right = right + n * weight;
    }
    let (values, vectors) = eigen(matrix);
    let largest = values[2];
    if !(largest > 0.0 && largest.is_finite()) {
        return Err(Error::refused(format!("the faces at point {point} of the cage have no area")));
    }
    let mut way = Vec3::ZERO;
    for (value, vector) in values.iter().zip(vectors) {
        if *value > FLAT * largest {
            way = way + vector * (vector.dot(right) / value);
        }
    }
    if !(way.length() <= FARTHEST) {
        return Err(Error::refused(format!("the faces at point {point} of the cage fold back on each other")));
    }
    Ok(way * distance)
}

/// The way of every point of the cage to the layer at `distance`.
fn ways(cage: &Cage, distance: f64) -> Result<Vec<Vec3>> {
    let mut planes: Vec<Vec<(Vec3, f64)>> = vec![Vec::new(); cage.points.len()];
    for (f, face) in cage.faces.iter().enumerate() {
        let normal =
            cage.normal(f as u32).ok_or_else(|| Error::refused(format!("face {f} of the cage has no area")))?;
        for (at, &p) in face.iter().enumerate() {
            planes[p as usize].push((normal, angle_at(cage, face, at)));
        }
    }
    planes.iter().enumerate().map(|(i, around)| offset_way(around, distance, i as u32)).collect()
}

/// Refuses a layer in which a face or an edge has turned over or vanished against the old cage.
fn not_turned(old: &Cage, points: &[Vec3]) -> Result<()> {
    let new = Cage { points: points.to_vec(), faces: old.faces.clone(), ..Cage::default() };
    for f in 0..old.faces.len() as u32 {
        let turned = match (old.normal(f), new.normal(f)) {
            (Some(a), Some(b)) => a.dot(b) <= 0.0,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if turned {
            return Err(Error::refused(format!("face {f} turns over at this distance")));
        }
    }
    for [a, b] in old.edges() {
        let was = old.points[b as usize] - old.points[a as usize];
        let is = points[b as usize] - points[a as usize];
        if was.length() > 0.0 && !(is.dot(was) > 1e-9 * was.dot(was)) {
            return Err(Error::refused(format!("the edge {a}-{b} turns over or vanishes at this distance")));
        }
    }
    Ok(())
}

/// The cage as a sheet with thickness: a second layer `distance` millimetres along the normals (outwards when
/// positive), and for an open cage a rim wall as `wall` says. The layer keeps the distance to the planes of the faces
/// (least squares where a point has more faces than the planes allow), so flat regions and boxes are exact. The layer
/// gets the same creases and corners. A closed cage gives a hollow body of two shells, the inner one turned around;
/// `wall` plays no part then.
///
/// Refused: a distance of 0, a face without area, a distance at which a face or an edge turns over, and layers that
/// cross or touch each other or themselves, as far as [`crate::crossing`] sees it.
pub fn thicken(cage: &Cage, distance: f64, wall: Wall) -> Result<Thick> {
    cage.check()?;
    if !(distance.is_finite() && distance != 0.0) {
        return Err(Error::refused("a thickness has to be finite and not 0"));
    }
    if distance.abs() > FAR {
        return Err(Error::refused(format!("a thickness of {distance} mm goes too far: more than 1e9 mm")));
    }
    let moved: Vec<Vec3> = cage.points.iter().zip(ways(cage, distance)?).map(|(p, w)| *p + w).collect();
    not_turned(cage, &moved)?;
    let n = cage.points.len() as u32;
    let mut result = cage.clone();
    result.points.extend(&moved);
    let layer: Vec<u32> = (0..cage.faces.len()).map(|f| (cage.faces.len() + f) as u32).collect();
    result.faces.extend(cage.faces.iter().map(|f| f.iter().map(|p| p + n).collect::<Vec<_>>()));
    result.creases.extend(cage.creases.iter().map(|([a, b], s)| ([a + n, b + n], *s)));
    result.corners.extend(cage.corners.iter().map(|(i, s)| (i + n, *s)));
    // The layer that lies inside looks the other way
    let inner = if distance > 0.0 { 0..cage.faces.len() } else { cage.faces.len()..2 * cage.faces.len() };
    result.faces[inner].iter_mut().for_each(|f| f.reverse());
    let mut walls = Vec::new();
    if wall != Wall::Open {
        let beside = cage.edge_faces();
        for f in 0..cage.faces.len() as u32 {
            for [a, b] in cage.sides(f) {
                if beside[&edge(a, b)].len() != 1 {
                    continue;
                }
                // Against the two layers: the inner one walks b to a, the outer one a to b
                let quad = if distance > 0.0 { vec![a, b, b + n, a + n] } else { vec![b, a, a + n, b + n] };
                walls.push(result.faces.len() as u32);
                result.faces.push(quad);
                if wall == Wall::Sharp {
                    result.creases.insert(edge(a, b), f64::INFINITY);
                    result.creases.insert(edge(a + n, b + n), f64::INFINITY);
                }
            }
        }
    }
    result.check()?;
    uncrossed(&result, "the thickened cage")?;
    Ok(Thick { cage: result, layer, wall: walls })
}

/// A cage with the same faces whose smooth surface runs `distance` millimetres from that of the old one (outwards when
/// positive): the surface point of each point of the new cage is that of the old one, moved along the normal of the
/// surface there. In corners and at sharp edges it is moved so that the planes of the faces around keep the distance.
/// Between these points the distance is only about kept.
///
/// Refused: a distance of 0, a distance at which a face turns over, and where `Cage::through` finds no cage.
pub fn surface_offset(cage: &Cage, distance: f64) -> Result<Cage> {
    cage.check()?;
    if !(distance.is_finite() && distance != 0.0) {
        return Err(Error::refused("the distance of an offset has to be finite and not 0"));
    }
    if distance.abs() > FAR {
        return Err(Error::refused(format!("an offset of {distance} mm goes too far: more than 1e9 mm")));
    }
    let places = cage.on_surface()?;
    let normals = cage.normals_on_surface()?;
    let flat = ways(cage, distance)?;
    let mut targets = cage.clone();
    for (i, p) in targets.points.iter_mut().enumerate() {
        *p = places[i] + normals[i].map_or(flat[i], |n| n * distance);
    }
    let plain: Vec<Vec3> = cage.points.iter().zip(&flat).map(|(p, w)| *p + *w).collect();
    not_turned(cage, &plain)?;
    let result = targets.through()?;
    not_turned(cage, &result.points)?;
    result.check()?;
    Ok(result)
}
