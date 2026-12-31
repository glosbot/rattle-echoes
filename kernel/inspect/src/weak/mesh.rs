// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the triangles alone show, before anything else can be worked out.

use super::{Flaw, Weak};
use body::{Body, Mesh};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// A triangle whose height over its longest side is at most this has no area, in millimetres.
const FLAT: f64 = 1e-9;

/// An edge of a mesh: the triangles beside it, each with the way it walks it (from the smaller number to the larger).
type Sides = BTreeMap<(u32, u32), Vec<(u32, bool)>>;

fn sides(triangles: &[[u32; 3]], used: &[bool]) -> Sides {
    let mut found = Sides::new();
    for (number, triangle) in (0..).zip(triangles) {
        if !used[number as usize] {
            continue;
        }
        for i in 0..3 {
            let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
            found.entry((a.min(b), a.max(b))).or_default().push((number, a < b));
        }
    }
    found
}

/// Finds the faults of the triangles and gives the body without those triangles that are broken. When borders are open
/// or edges crowded, the returned body is a surface body, so that its faces can still be worked out.
pub(crate) fn look(body: &Body, weak: &mut Vec<Weak>) -> Result<Body> {
    let mesh = &body.mesh;
    let count = mesh.points.len();
    if mesh.triangles.iter().flatten().any(|&i| i as usize >= count) {
        return Err(Error::argument("a triangle names a point that the mesh does not have"));
    }
    let bad: Vec<usize> = (0..count).filter(|&i| !mesh.points[i].is_finite()).collect();
    let is_used = |t: &[u32; 3]| t.iter().all(|&i| mesh.points[i as usize].is_finite());
    let mut used: Vec<bool> = mesh.triangles.iter().map(is_used).collect();
    if !bad.is_empty() {
        // The place: a finite neighbour of the first broken point.
        let beside = mesh.triangles.iter().filter(|t| t.iter().any(|&i| i as usize == bad[0]));
        let near = beside.flatten().map(|&i| mesh.points[i as usize]).find(|p| p.is_finite());
        weak.push(Weak::at(Flaw::NotFinite, bad.len() as f64, 0.0, near.unwrap_or(Vec3::ZERO)));
    }
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        if !used[number] {
            continue;
        }
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let height = if longest > 0.0 { (b - a).cross(c - a).length() / longest } else { 0.0 };
        if height <= FLAT {
            weak.push(Weak::at(Flaw::FlatTriangle, height, FLAT, (a + b + c) / 3.0));
            used[number] = false;
        }
    }
    // A flat triangle that is left out would open the mesh, so borders are looked for with all finite triangles.
    let finite: Vec<bool> = mesh.triangles.iter().map(is_used).collect();
    let all = sides(&mesh.triangles, &finite);
    let mut is_open = !bad.is_empty();
    let crowded: Vec<(u32, u32)> = all.iter().filter(|(_, own)| own.len() > 2).map(|(&edge, _)| edge).collect();
    for chain in chains(&crowded) {
        let points: Vec<Vec3> = chain.iter().map(|&i| mesh.points[i as usize]).collect();
        let most = chain.windows(2).filter_map(|p| all.get(&(p[0].min(p[1]), p[0].max(p[1])))).map(Vec::len).max();
        let mut one = Weak::at(Flaw::CrowdedEdge, most.unwrap_or(3) as f64, 2.0, middle(&points));
        one.way = points;
        weak.push(one);
        is_open = true;
    }
    if body.solid {
        for own in free_borders_of_mesh(mesh) {
            let mut one = Weak::at(Flaw::OpenBorder, own.length, 0.0, middle(&own.points));
            one.way = own.points;
            weak.push(one);
            is_open = true;
        }
    }
    let turned = turned(mesh, &finite, &all);
    let patches = turned.len();
    for patch in turned {
        let points: Vec<Vec3> = patch.iter().map(|&t| centre(mesh, t)).collect();
        weak.push(Weak::at(Flaw::TurnedTriangles, patch.len() as f64, 0.0, points[0]));
    }
    if body.solid && !is_open && patches == 0 {
        let volume: f64 = mesh
            .triangles
            .iter()
            .zip(&finite)
            .filter(|(_, used)| **used)
            .map(|(t, _)| {
                let [a, b, c] = t.map(|i| mesh.points[i as usize] - mesh.points[mesh.triangles[0][0] as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        if volume < 0.0 {
            weak.push(Weak::at(Flaw::TurnedFace, -volume, 0.0, centre(mesh, 0)));
        }
    }
    let keep: Vec<usize> = (0..mesh.triangles.len()).filter(|&t| used[t]).collect();
    let flat_gone = keep.len() < mesh.triangles.len();
    let clean = Mesh {
        points: mesh.points.iter().map(|&p| if p.is_finite() { p } else { Vec3::ZERO }).collect(),
        triangles: keep.iter().map(|&t| mesh.triangles[t]).collect(),
        surfaces: keep.iter().filter_map(|&t| mesh.surfaces.get(t).copied()).collect(),
    };
    Ok(Body { mesh: clean, solid: body.solid && !is_open && !flat_gone && patches == 0 })
}

/// A chain of an open border with its length.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// The points along it, in millimetres; the first again at the end when it is closed.
    pub points: Vec<Vec3>,
    /// The length of the way through the points, in millimetres.
    pub length: f64,
    /// Whether it ends where it began.
    pub closed: bool,
}

pub(crate) fn length_of(points: &[Vec3]) -> f64 {
    points.windows(2).map(|p| (p[1] - p[0]).length()).sum()
}

pub(crate) fn middle(points: &[Vec3]) -> Vec3 {
    let sum = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p);
    sum / points.len().max(1) as f64
}

fn centre(mesh: &Mesh, t: usize) -> Vec3 {
    middle(&mesh.triangles[t].map(|i| mesh.points[i as usize]))
}

/// The open borders of a mesh as whole chains: the sides that one triangle has alone, joined end to end. Triangles
/// with a point that is not finite are left out. Lengths are those of the facets, about 0.002 mm off round borders;
/// [`crate::Subject::free_borders`] gives the exact ones.
pub fn free_borders_of_mesh(mesh: &Mesh) -> Vec<Chain> {
    let used: Vec<bool> = mesh
        .triangles
        .iter()
        .map(|t| t.iter().all(|&i| mesh.points.get(i as usize).is_some_and(|p| p.is_finite())))
        .collect();
    let free: Vec<(u32, u32)> =
        sides(&mesh.triangles, &used).iter().filter(|(_, own)| own.len() == 1).map(|(&edge, _)| edge).collect();
    chains(&free)
        .into_iter()
        .map(|chain| {
            let points: Vec<Vec3> = chain.iter().map(|&i| mesh.points[i as usize]).collect();
            Chain { length: length_of(&points), closed: chain.first() == chain.last(), points }
        })
        .collect()
}

/// Joins sides into chains of point numbers: from ends that have one side or more than two first, then the rings.
fn chains(edges: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (number, &(a, b)) in edges.iter().enumerate() {
        at.entry(a).or_default().push(number);
        at.entry(b).or_default().push(number);
    }
    let mut free = vec![true; edges.len()];
    let mut result = Vec::new();
    let ends: Vec<u32> = at.iter().filter(|(_, own)| own.len() != 2).map(|(&p, _)| p).collect();
    let starts = ends.iter().copied().chain(edges.iter().map(|edge| edge.0));
    for start in starts {
        while let Some(&first) = at.get(&start).and_then(|own| own.iter().find(|&&e| free[e])) {
            let mut chain = vec![start];
            let (mut here, mut next) = (start, Some(first));
            while let Some(edge) = next {
                free[edge] = false;
                let (a, b) = edges[edge];
                here = if a == here { b } else { a };
                chain.push(here);
                next = at[&here].iter().copied().find(|&e| free[e] && (at[&here].len() == 2 || here == start));
                if here == start {
                    break;
                }
            }
            result.push(chain);
        }
    }
    result
}

/// The patches of triangles that run against the rest of their part: in each part, the side with less area.
fn turned(mesh: &Mesh, used: &[bool], all: &Sides) -> Vec<Vec<usize>> {
    let count = mesh.triangles.len();
    let mut beside: Vec<Vec<(usize, bool)>> = vec![Vec::new(); count];
    for own in all.values() {
        if let [(a, forward), (b, back)] = own[..] {
            // Sound neighbours walk their side in opposite ways.
            beside[a as usize].push((b as usize, forward == back));
            beside[b as usize].push((a as usize, forward == back));
        }
    }
    let area = |t: usize| {
        let [a, b, c] = mesh.triangles[t].map(|i| mesh.points[i as usize]);
        (b - a).cross(c - a).length()
    };
    let mut side: Vec<Option<bool>> = vec![None; count];
    let mut result = Vec::new();
    for first in 0..count {
        if !used[first] || side[first].is_some() {
            continue;
        }
        side[first] = Some(false);
        let (mut part, mut open) = (Vec::new(), vec![first]);
        while let Some(t) = open.pop() {
            part.push(t);
            for &(other, differs) in &beside[t] {
                if side[other].is_none() {
                    side[other] = side[t].map(|own| own != differs);
                    open.push(other);
                }
            }
        }
        let sum = |which: bool| part.iter().filter(|&&t| side[t] == Some(which)).map(|&t| area(t)).sum::<f64>();
        let wrong = sum(true) <= sum(false);
        let mut left: Vec<bool> = vec![false; count];
        part.iter().filter(|&&t| side[t] == Some(wrong)).for_each(|&t| left[t] = true);
        for t in 0..count {
            if !left[t] {
                continue;
            }
            left[t] = false;
            let (mut patch, mut open) = (Vec::new(), vec![t]);
            while let Some(t) = open.pop() {
                patch.push(t);
                for &(other, _) in &beside[t] {
                    if left[other] {
                        left[other] = false;
                        open.push(other);
                    }
                }
            }
            patch.sort_unstable();
            result.push(patch);
        }
    }
    result
}
