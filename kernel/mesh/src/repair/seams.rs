// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sews borders that lie beside each other: points of one that lie on a side of the other divide it there.

use super::points::keep;
use super::sides::{key, sides};
use crate::unclean::{Box3, Tree};
use body::Mesh;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// So many times all borders are looked at again. Each time a gap gets smaller; two are usual.
const ROUNDS: usize = 6;

/// Sews borders that are no farther than `gap` from each other, and gives back how many points were joined or put onto a
/// side. A point moves by `gap` at most.
///
/// Only points on borders move: nothing happens to a skin that is closed. Two points of one triangle never become one.
pub fn sew(mesh: &mut Mesh, gap: f64) -> usize {
    let mut count = 0;
    for _ in 0..ROUNDS {
        let step = pairs(mesh, gap) + divided(mesh, gap);
        count += step;
        if step == 0 {
            break;
        }
    }
    count
}

/// The sides with one triangle: the triangle and the place of the side in it.
fn single(mesh: &Mesh) -> Vec<(u32, usize)> {
    let sides = sides(mesh);
    let mut found = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        found.extend((0..3).filter(|&k| sides[&key(t[k], t[(k + 1) % 3])].len() == 1).map(|k| (i as u32, k)));
    }
    found
}

/// A box around a point that reaches so far to each side.
pub fn point_box(p: Vec3, reach: f64) -> Box3 {
    Box3 { low: [p.x - reach, p.y - reach, p.z - reach], high: [p.x + reach, p.y + reach, p.z + reach] }
}

/// Points on borders that lie close to each other become one, the nearest first.
fn pairs(mesh: &mut Mesh, gap: f64) -> usize {
    let border = single(mesh);
    let points: BTreeSet<u32> =
        border.iter().flat_map(|&(t, k)| [k, (k + 1) % 3].map(|k| mesh.triangles[t as usize][k])).collect();
    let points: Vec<u32> = points.into_iter().collect();
    // Points of one triangle stay apart, so no triangle vanishes
    let mut linked: HashSet<[u32; 2]> = HashSet::new();
    for t in &mesh.triangles {
        linked.extend((0..3).map(|k| key(t[k], t[(k + 1) % 3])));
    }
    let tree = Tree::new(points.iter().map(|&p| point_box(mesh.points[p as usize], gap / 2.0)).collect());
    let mut close: Vec<(f64, u32, u32)> = Vec::new();
    for (i, j) in tree.pairs() {
        let (a, b) = (points[i as usize], points[j as usize]);
        let far = (mesh.points[a as usize] - mesh.points[b as usize]).length();
        if far <= gap && !linked.contains(&key(a, b)) {
            close.push((far, a, b));
        }
    }
    close.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    // Each point goes to one other at most in a round, so that a row of points does not run together
    let mut used = BTreeSet::new();
    let mut to: BTreeMap<u32, u32> = BTreeMap::new();
    for (_, a, b) in close {
        if !used.contains(&a) && !used.contains(&b) {
            used.extend([a, b]);
            to.insert(b, a);
        }
    }
    for t in &mut mesh.triangles {
        *t = t.map(|corner| to.get(&corner).copied().unwrap_or(corner));
    }
    keep(mesh, |_, [a, b, c]| a != b && b != c && c != a);
    to.len()
}

/// Sides on borders are divided at the points of borders that lie on them.
fn divided(mesh: &mut Mesh, gap: f64) -> usize {
    let border = single(mesh);
    let ends = |&(t, k): &(u32, usize)| [k, (k + 1) % 3].map(|k| mesh.triangles[t as usize][k]);
    let lines: Vec<[u32; 2]> = border.iter().map(ends).collect();
    let points: Vec<u32> = lines.iter().flatten().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let tree = Tree::new(points.iter().map(|&p| point_box(mesh.points[p as usize], gap)).collect());
    let mut on: BTreeMap<u32, [Vec<(f64, u32)>; 3]> = BTreeMap::new();
    let mut count = 0;
    for (&(t, k), &[a, b]) in border.iter().zip(&lines) {
        let (from, to) = (mesh.points[a as usize], mesh.points[b as usize]);
        let way = to - from;
        let long = way.length();
        let mut found = Vec::new();
        let mut around = point_box(from, 0.0);
        around.add(&point_box(to, 0.0));
        tree.each(&around, |i| {
            let p = points[i as usize];
            let from_start = mesh.points[p as usize] - from;
            let along = from_start.dot(way) / long;
            let beside = (from_start - way * (along / long)).length();
            if !mesh.triangles[t as usize].contains(&p) && beside <= gap && along > gap && along < long - gap {
                found.push((along, p));
            }
            true
        });
        found.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        if !found.is_empty() {
            count += found.len();
            on.entry(t).or_default()[k] = found;
        }
    }
    for (t, points) in on {
        divide(mesh, t as usize, &points);
    }
    count
}

/// Replaces a triangle by ones between its corners and the points on its sides.
fn divide(mesh: &mut Mesh, t: usize, on: &[Vec<(f64, u32)>; 3]) {
    let corners = mesh.triangles[t];
    // Side after side: each one makes a fan to the corner across, and the last piece goes on with the next side
    let mut pieces = Vec::new();
    let mut rest = vec![(corners, [0, 1, 2].map(|k| on[k].iter().map(|(_, p)| *p).collect::<Vec<u32>>()))];
    while let Some((t, on)) = rest.pop() {
        let Some(k) = (0..3).max_by_key(|&k| on[k].len()).filter(|&k| !on[k].is_empty()) else {
            pieces.push(t);
            continue;
        };
        let [a, b, c] = [0, 1, 2].map(|i| t[(k + i) % 3]);
        let [after, before] = [1, 2].map(|i| on[(k + i) % 3].clone());
        // The point in the middle of the side cuts the triangle in two, which have one free side each
        let middle = on[k].len() / 2;
        let p = on[k][middle];
        rest.push(([a, p, c], [on[k][..middle].to_vec(), Vec::new(), before]));
        rest.push(([p, b, c], [on[k][middle + 1..].to_vec(), after, Vec::new()]));
    }
    mesh.triangles[t] = pieces[0];
    for piece in &pieces[1..] {
        mesh.triangles.push(*piece);
        mesh.surfaces.push(mesh.surfaces[t]);
    }
}
