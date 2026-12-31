// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives a patch over a hole as fine triangles as its surroundings have, and lets it go on where the skin around it
//! bends (P. Liepa, "Filling holes in meshes", 2003).

use super::sides::key;
use body::Mesh;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// So many times the triangles are divided at most: each time makes them about 1.7 times shorter.
const ROUNDS: usize = 12;
/// A patch gets no more triangles than this.
const MOST: usize = 200_000;
/// So many steps the search for the smoothest places may take, and so exact are they, as a part of the first error.
const STEPS: usize = 4000;
const CLOSE: f64 = 1e-10;

/// Divides the triangles with these numbers and moves their new points. The border stays. Gives back the new numbers.
pub fn smooth(mesh: &mut Mesh, patch: &[u32]) -> Vec<u32> {
    let first = mesh.points.len();
    let mut own: Vec<[u32; 3]> = patch.iter().map(|&t| mesh.triangles[t as usize]).collect();
    refine(mesh, patch, &mut own);
    let surface = patch.first().map_or(0, |&t| mesh.surfaces[t as usize]);
    let mut numbers = patch.to_vec();
    for (i, t) in own.iter().enumerate() {
        match patch.get(i) {
            Some(&place) => mesh.triangles[place as usize] = *t,
            None => {
                numbers.push(mesh.triangles.len() as u32);
                mesh.triangles.push(*t);
                mesh.surfaces.push(surface);
            }
        }
    }
    if mesh.points.len() > first {
        fair(mesh, &own, first);
    }
    numbers
}

/// Divides triangles that are larger than the sides around the hole ask for.
fn refine(mesh: &mut Mesh, patch: &[u32], own: &mut Vec<[u32; 3]>) {
    // How long the sides at each point of the border are, outside of the patch
    let border: BTreeSet<u32> = own.iter().flatten().copied().collect();
    let mut sums: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    let within: BTreeSet<u32> = patch.iter().copied().collect();
    for (_, t) in (0..).zip(&mesh.triangles).filter(|(i, _)| !within.contains(i)) {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let long = (mesh.points[a as usize] - mesh.points[b as usize]).length();
            for p in [a, b].into_iter().filter(|p| border.contains(p)) {
                let sum = sums.entry(p).or_insert((0.0, 0.0));
                *sum = (sum.0 + long, sum.1 + 1.0);
            }
        }
    }
    let mut wide: BTreeMap<u32, f64> = sums.into_iter().map(|(p, (sum, count))| (p, sum / count)).collect();
    for _ in 0..ROUNDS {
        let mut next = Vec::with_capacity(own.len());
        let before = own.len();
        for &t in own.iter() {
            let corners = t.map(|p| mesh.points[p as usize]);
            let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
            let wanted = t.iter().map(|p| wide.get(p).copied().unwrap_or(f64::INFINITY)).sum::<f64>() / 3.0;
            let large = (0..3).all(|k| {
                let far = std::f64::consts::SQRT_2 * (middle - corners[k]).length();
                far > wanted && far > wide.get(&t[k]).copied().unwrap_or(f64::INFINITY)
            });
            if large && next.len() < MOST {
                let p = mesh.points.len() as u32;
                mesh.points.push(middle);
                wide.insert(p, wanted);
                next.extend((0..3).map(|k| [t[k], t[(k + 1) % 3], p]));
            } else {
                next.push(t);
            }
        }
        *own = next;
        even_out(&mesh.points, own);
        if own.len() == before {
            break;
        }
    }
}

/// Turns sides inside of the patch until the two angles across from each add up to half a turn at most.
fn even_out(points: &[Vec3], own: &mut [[u32; 3]]) {
    let angle = |tip: u32, a: u32, b: u32| {
        let [p, a, b] = [tip, a, b].map(|p| points[p as usize]);
        let (a, b) = (a - p, b - p);
        a.cross(b).length().atan2(a.dot(b))
    };
    let mut sides: HashMap<[u32; 2], [u32; 2]> = HashMap::new();
    for (i, t) in own.iter().enumerate() {
        for k in 0..3 {
            sides
                .entry(key(t[k], t[(k + 1) % 3]))
                .and_modify(|side| side[1] = i as u32)
                .or_insert([i as u32, u32::MAX]);
        }
    }
    for _ in 0..10 {
        let mut changed = false;
        for t in 0..own.len() {
            for k in 0..3 {
                let [a, b, c] = [0, 1, 2].map(|i| own[t][(k + i) % 3]);
                let [one, two] = sides[&key(a, b)];
                if two == u32::MAX {
                    continue;
                }
                let other = if one as usize == t { two } else { one };
                let Some(&d) = own[other as usize].iter().find(|&&p| p != a && p != b) else { continue };
                if angle(c, a, b) + angle(d, a, b) <= std::f64::consts::PI + 1e-6 || sides.contains_key(&key(c, d)) {
                    continue;
                }
                sides.remove(&key(a, b));
                sides.insert(key(c, d), [t as u32, other]);
                own[t] = [a, d, c];
                own[other as usize] = [d, b, c];
                for (ends, from, to) in [([b, c], t as u32, other), ([a, d], other, t as u32)] {
                    if let Some(side) = sides.get_mut(&key(ends[0], ends[1])) {
                        side.iter_mut().filter(|i| **i == from).for_each(|i| *i = to);
                    }
                }
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Moves the points from `first` on to where the skin bends as evenly as it can: the sum of the squares of what every
/// point of the patch and of its border lies beside the middle of its neighbours, weighed by how near they are.
fn fair(mesh: &mut Mesh, own: &[[u32; 3]], first: usize) {
    let inner: BTreeSet<u32> = own.iter().flatten().copied().collect();
    let mut around: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if inner.contains(&a) {
                around.entry(a).or_default().insert(b);
            }
            if inner.contains(&b) {
                around.entry(b).or_default().insert(a);
            }
        }
    }
    let rows: Vec<Vec<(u32, f64)>> = around
        .iter()
        .map(|(&p, others)| {
            let at = |p: u32| mesh.points[p as usize];
            let near = |q: u32| 1.0 / (at(q) - at(p)).length().max(1e-12);
            let sum: f64 = others.iter().map(|&q| near(q)).sum();
            let mut row = vec![(p, -1.0)];
            row.extend(others.iter().map(|&q| (q, near(q) / sum)));
            row
        })
        .collect();
    // Least squares by conjugate gradients
    let count = mesh.points.len() - first;
    let misses = |points: &dyn Fn(u32) -> Vec3| -> Vec<Vec3> {
        rows.iter().map(|row| row.iter().fold(Vec3::ZERO, |sum, &(q, share)| sum + points(q) * share)).collect()
    };
    let back = |misses: &[Vec3]| -> Vec<Vec3> {
        let mut sums = vec![Vec3::ZERO; count];
        for (row, miss) in rows.iter().zip(misses) {
            for &(q, share) in row.iter().filter(|(q, _)| *q as usize >= first) {
                let sum = &mut sums[q as usize - first];
                *sum = *sum + *miss * share;
            }
        }
        sums
    };
    let dot = |a: &[Vec3], b: &[Vec3]| -> f64 { a.iter().zip(b).map(|(a, b)| a.dot(*b)).sum() };
    let mut rest: Vec<Vec3> = back(&misses(&|q| mesh.points[q as usize])).iter().map(|v| -*v).collect();
    let mut way = rest.clone();
    let mut size = dot(&rest, &rest);
    let enough = size * CLOSE * CLOSE;
    for _ in 0..STEPS {
        if size <= enough || size == 0.0 {
            break;
        }
        let moved = misses(&|q| if q as usize >= first { way[q as usize - first] } else { Vec3::ZERO });
        let step = size / dot(&moved, &moved);
        if !step.is_finite() {
            break;
        }
        let change = back(&moved);
        for i in 0..count {
            mesh.points[first + i] = mesh.points[first + i] + way[i] * step;
            rest[i] = rest[i] - change[i] * step;
        }
        let next = dot(&rest, &rest);
        for i in 0..count {
            way[i] = rest[i] + way[i] * (next / size);
        }
        size = next;
    }
}
