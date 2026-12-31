// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles for a hole whose border lies in no plane.
//!
//! Among all ways to connect the points of the border the one is taken whose triangles bend least, and of equally good
//! ones that with the least area (G. Barequet, M. Sharir, "Filling gaps in the boundary of a polyhedron", 1995; P. Liepa,
//! "Filling holes in meshes", 2003). That takes time that grows with the third power of the number of points, so a long
//! border loses its flattest corners first.

use num::Vec3;

/// A border with more points than this gets shorter first.
const LONG: usize = 160;

/// How good a set of triangles is: the largest angle between neighbours, as 1 - cos, then the area.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Cost(f64, f64);

/// Triangles between the points of a border, in its direction, without new points.
pub fn filled(points: &[Vec3], border: &[u32]) -> Vec<[u32; 3]> {
    let at = |i: u32| points[i as usize];
    let mut left = border.to_vec();
    let mut made = Vec::new();
    // Corners are cut off where the way bends most evenly: the shortest cut first
    while left.len() > LONG {
        let count = left.len();
        let cut = |i: usize| (at(left[(i + 2) % count]) - at(left[i])).length();
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| cut(a).total_cmp(&cut(b)).then(a.cmp(&b)));
        // Corners that are not neighbours, a third of them at most
        let mut gone = vec![false; count];
        for &i in &order {
            let middle = (i + 1) % count;
            if [i, middle, (i + 2) % count].iter().all(|&k| !gone[k]) {
                gone[middle] = true;
                made.push([left[i], left[middle], left[(i + 2) % count]]);
            }
            if count - gone.iter().filter(|is| **is).count() <= LONG || made.len() >= border.len() {
                break;
            }
        }
        left = left.iter().zip(&gone).filter(|(_, gone)| !**gone).map(|(p, _)| *p).collect();
    }
    let count = left.len();
    if count < 3 {
        return made;
    }
    let normal = |a: usize, b: usize, c: usize| {
        let (a, b, c) = (at(left[a]), at(left[b]), at(left[c]));
        (b - a).cross(c - a)
    };
    let place = |i: usize, j: usize| i * count + j;
    let mut best = vec![Cost(0.0, 0.0); count * count];
    let mut middle = vec![0usize; count * count];
    for wide in 2..count {
        for i in 0..count - wide {
            let j = i + wide;
            let mut least = Cost(f64::INFINITY, f64::INFINITY);
            for m in i + 1..j {
                let own = normal(i, m, j);
                let mut bend = best[place(i, m)].0.max(best[place(m, j)].0);
                for (from, to) in [(i, m), (m, j)] {
                    if to > from + 1 {
                        let other = normal(from, middle[place(from, to)], to);
                        let long = own.length() * other.length();
                        bend = bend.max(if long > 0.0 { 1.0 - own.dot(other) / long } else { 2.0 });
                    }
                }
                let cost = Cost(bend, best[place(i, m)].1 + best[place(m, j)].1 + own.length());
                // Angles that differ by rounding alone do not decide
                let better = cost.0 < least.0 - 1e-9 || cost.0 <= least.0 + 1e-9 && cost.1 < least.1;
                if better {
                    least = cost;
                    middle[place(i, j)] = m;
                }
            }
            best[place(i, j)] = least;
        }
    }
    let mut waiting = vec![(0, count - 1)];
    while let Some((i, j)) = waiting.pop() {
        if j > i + 1 {
            let m = middle[place(i, j)];
            made.push([left[i], left[m], left[j]]);
            waiting.extend([(i, m), (m, j)]);
        }
    }
    made
}
