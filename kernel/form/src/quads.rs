// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mesh of triangles as a cage: pairs of triangles become faces with four corners.

use crate::cage::{Cage, edge};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The largest corner angle of a face made of two triangles, in radians: 160 degrees.
const WIDEST: f64 = 160.0 * PI / 180.0;

/// How triangles are joined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadOptions {
    /// The largest angle between the normals of two triangles, in radians, up to which their edge may vanish. An edge with
    /// a larger angle stays and becomes a sharp edge of the cage.
    pub sharp: f64,
}

impl Default for QuadOptions {
    /// 45 degrees.
    fn default() -> QuadOptions {
        QuadOptions { sharp: PI / 4.0 }
    }
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// The angles of a face with four corners, seen along `normal`; `None` when it is not convex.
fn corner_angles(corners: [Vec3; 4], normal: Vec3) -> Option<[f64; 4]> {
    let mut angles = [0.0; 4];
    for i in 0..4 {
        let (a, b, c) = (corners[(i + 3) % 4], corners[i], corners[(i + 1) % 4]);
        if (b - a).cross(c - b).dot(normal) <= 0.0 {
            return None;
        }
        angles[i] = angle(a - b, c - b);
    }
    Some(angles)
}

/// A cage from a mesh of triangles, counter-clockwise from outside. Pairs of triangles become faces with four corners, the
/// best first: those that are flat and have corners near a right angle. Only convex faces with corners up to 160 degrees
/// are made; what is left stays as triangles. An edge at which the normals of two triangles differ by more than
/// `options.sharp` never vanishes and becomes a sharp edge (infinity). Points that no triangle uses are left out, the
/// others keep their order.
///
/// Refused: no triangles, a point that is not there or not finite, a triangle with a corner twice, triangles that do not
/// make a cage (more than two at an edge, two that look to different sides), and an angle that is not between 0 and π.
pub fn quads_of(points: &[Vec3], triangles: &[[u32; 3]], options: &QuadOptions) -> Result<Cage> {
    if !(options.sharp >= 0.0 && options.sharp <= PI) {
        return Err(Error::refused("the sharp angle of a mesh has to be between 0 and 180 degrees"));
    }
    if triangles.is_empty() {
        return Err(Error::refused("a mesh without triangles"));
    }
    let mut used = vec![false; points.len()];
    for (number, t) in triangles.iter().enumerate() {
        for &i in t {
            let Some(p) = points.get(i as usize) else {
                return Err(Error::refused(format!("triangle {number} names point {i}, which is not there")));
            };
            if !p.is_finite() {
                return Err(Error::refused(format!("point {i} of the mesh is not finite")));
            }
            used[i as usize] = true;
        }
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            return Err(Error::refused(format!("triangle {number} has a corner twice")));
        }
    }
    let mut renumbered = vec![0u32; points.len()];
    let mut kept = Vec::new();
    for (i, p) in points.iter().enumerate() {
        if used[i] {
            renumbered[i] = kept.len() as u32;
            kept.push(*p);
        }
    }
    let triangles: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|i| renumbered[i as usize])).collect();
    let at = |i: u32| kept[i as usize];
    let normal = |t: [u32; 3]| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
    // Refuses what is no surface before anything is joined
    Cage::new(kept.clone(), triangles.iter().map(|t| t.to_vec()).collect())?;
    let mut beside: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (number, t) in triangles.iter().enumerate() {
        for i in 0..3 {
            beside.entry(edge(t[i], t[(i + 1) % 3])).or_default().push(number);
        }
    }
    let mut creases = BTreeMap::new();
    let mut pairs = Vec::new();
    for (&ends, pair) in &beside {
        let &[one, two] = pair.as_slice() else { continue };
        let (n, m) = (normal(triangles[one]), normal(triangles[two]));
        let turn = angle(n, m);
        if turn > options.sharp {
            creases.insert(ends, f64::INFINITY);
            continue;
        }
        let t = triangles[one];
        // The corner of the first triangle that is not on the edge: a; then b, d, c around the face
        let Some(k) = (0..3).find(|&k| !ends.contains(&t[k])) else { continue };
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let Some(d) = triangles[two].into_iter().find(|i| !ends.contains(i)) else { continue };
        let face = [a, b, d, c];
        let middle = n.unit().unwrap_or(Vec3::ZERO) + m.unit().unwrap_or(Vec3::ZERO);
        if a == d || beside.contains_key(&edge(a, d)) {
            continue;
        }
        let Some(angles) = corner_angles(face.map(at), middle) else { continue };
        if angles.iter().any(|x| *x > WIDEST) {
            continue;
        }
        let skew = angles.iter().map(|x| (x - PI / 2.0).abs()).sum::<f64>() / (2.0 * PI);
        let bent = if options.sharp > 0.0 { turn / options.sharp } else { 0.0 };
        pairs.push((skew + 0.5 * bent, ends, one, two, face));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut joined: Vec<Option<[u32; 4]>> = vec![None; triangles.len()];
    let mut gone = vec![false; triangles.len()];
    for (_, _, one, two, face) in pairs {
        if gone[one] || gone[two] || joined[one].is_some() || joined[two].is_some() {
            continue;
        }
        joined[one] = Some(face);
        gone[two] = true;
    }
    let faces = (0..triangles.len()).filter(|&t| !gone[t]).map(|t| match joined[t] {
        Some(face) => face.to_vec(),
        None => triangles[t].to_vec(),
    });
    let cage = Cage { faces: faces.collect(), points: kept, creases, corners: BTreeMap::new() };
    cage.check()?;
    Ok(cage)
}
