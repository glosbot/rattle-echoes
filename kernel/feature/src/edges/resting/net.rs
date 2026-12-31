// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles on the part of a ball between the arcs around it.

use super::Dome;
use body::Mesh;
use geom::DISTANCE;
use num::Vec3;
use std::f64::consts::FRAC_PI_2;

/// The places between the arcs, as directions with length 1. `u` runs once around, one step for each arc.
struct Border<'a> {
    arcs: &'a [Vec<Vec3>],
}

impl Border<'_> {
    fn at(&self, u: f64) -> Vec3 {
        let k = (u.floor() as usize).min(self.arcs.len() - 1);
        let arc = &self.arcs[k];
        turned(arc[0], arc[arc.len() - 1], u - k as f64)
    }
}

/// The first direction turned by a share of the way to the second one, both of length 1.
fn turned(from: Vec3, to: Vec3, share: f64) -> Vec3 {
    let width = between(from, to);
    if width < 1e-12 {
        return from;
    }
    (from * ((1.0 - share) * width).sin() + to * (share * width).sin()) * (1.0 / width.sin())
}

fn between(from: Vec3, to: Vec3) -> f64 {
    from.cross(to).length().atan2(from.dot(to))
}

/// Puts the ball into the mesh, seen from inside. The result are the numbers of the points along each arc. Places
/// between the arcs that are not `clear` are left out.
pub(super) fn patch(dome: &Dome, arcs: &[Vec<Vec3>], clear: impl Fn(Vec3) -> bool, mesh: &mut Mesh) -> Vec<Vec<u32>> {
    let count = arcs.len();
    let ways: Vec<Vec<Vec3>> =
        arcs.iter().map(|arc| arc.iter().map(|p| (*p - dome.centre) * (1.0 / dome.radius)).collect()).collect();
    let border = Border { arcs: &ways };
    let middle = dome.ways.iter().fold(Vec3::ZERO, |sum, way| sum + *way).unit().unwrap_or(dome.ways[0]);
    let add = |mesh: &mut Mesh, p: Vec3| {
        mesh.points.push(p);
        mesh.points.len() as u32 - 1
    };
    let mut row: Vec<(f64, u32)> = Vec::new();
    let mut ring = Vec::new();
    for (k, arc) in arcs.iter().enumerate() {
        let width = between(ways[k][0], ways[k][arc.len() - 1]);
        // The first point of an arc is the last one of the arc before it.
        for (way, p) in ways[k].iter().zip(arc).take(arc.len() - 1) {
            row.push((k as f64 + between(ways[k][0], *way) / width, add(mesh, *p)));
        }
    }
    let mut first = 0;
    for arc in arcs {
        let numbers = (first..first + arc.len()).map(|i| row[i % row.len()].1).collect();
        first += arc.len() - 1;
        ring.push(numbers);
    }
    // The steps inwards are as long as the longest ones along the border.
    let steps = ways.iter().flat_map(|arc| arc.windows(2)).map(|ends| between(ends[0], ends[1])).fold(1e-3, f64::max);
    let far = ways.iter().flatten().map(|way| between(middle, *way)).fold(0.0, f64::max);
    let rows = (far / steps).ceil().max(1.0) as usize;
    for number in 1..rows {
        let share = 1.0 - number as f64 / rows as f64;
        let mut next: Vec<(f64, u32)> = Vec::new();
        for (k, arc) in ways.iter().enumerate() {
            let width = between(arc[0], arc[arc.len() - 1]);
            let parts = (width * share / steps).ceil().max(1.0) as usize;
            for part in 0..parts {
                let u = k as f64 + part as f64 / parts as f64;
                let p = dome.centre + turned(middle, border.at(u), share) * dome.radius;
                if clear(p) {
                    next.push((u, add(mesh, p)));
                }
            }
        }
        if next.len() < 3 {
            break;
        }
        strip(mesh, &row, &next, count as f64, dome.surface);
        row = next;
    }
    let last = add(mesh, dome.centre + middle * dome.radius);
    for k in 0..row.len() {
        mesh.triangles.push([row[(k + 1) % row.len()].1, row[k].1, last]);
        mesh.surfaces.push(dome.surface);
    }
    ring
}

/// Triangles between two closed rows, the second one inside of the first. `turn` is once around.
fn strip(mesh: &mut Mesh, outer: &[(f64, u32)], inner: &[(f64, u32)], turn: f64, surface: u32) {
    let at = |row: &[(f64, u32)], i: usize| row[i % row.len()].0 + turn * (i / row.len()) as f64;
    let point = |row: &[(f64, u32)], i: usize| row[i % row.len()].1;
    let (mut i, mut j) = (0, 0);
    while i < outer.len() || j < inner.len() {
        let first =
            j == inner.len() || i < outer.len() && at(outer, i) + at(outer, i + 1) <= at(inner, j) + at(inner, j + 1);
        let triangle = if first {
            i += 1;
            [point(outer, i), point(outer, i - 1), point(inner, j)]
        } else {
            j += 1;
            [point(outer, i), point(inner, j - 1), point(inner, j)]
        };
        mesh.triangles.push(triangle);
        mesh.surfaces.push(surface);
    }
}

/// How many steps the arcs need, at least `count`. Where a face bends around the ball, some of the places beside it are
/// left out, and the others have to stand closer.
pub(super) fn needs(dome: &Dome, bent: bool, count: usize) -> usize {
    let limit = if bent { 0.4 * DISTANCE } else { 0.9 * DISTANCE };
    let mut count = count.max(1);
    loop {
        let arcs: Vec<Vec<Vec3>> = (0..dome.ways.len())
            .map(|k| {
                let ends = dome.ends_of_arc(k).map(|p| (p - dome.centre) * (1.0 / dome.radius));
                (0..=count)
                    .map(|i| dome.centre + turned(ends[0], ends[1], i as f64 / count as f64) * dome.radius)
                    .collect()
            })
            .collect();
        let mut mesh = Mesh::default();
        patch(dome, &arcs, |_| true, &mut mesh);
        let off = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|point| mesh.points[point as usize] - dome.centre);
            dome.radius - (b - a).cross(c - a).unit().map_or(dome.radius, |normal| normal.dot(a).abs())
        };
        let off = mesh.triangles.iter().map(off).fold(0.0, f64::max);
        if off <= limit || count as f64 > 1e3 * FRAC_PI_2 {
            return count;
        }
        count = (count + 1).max((count as f64 * (off / limit).sqrt()) as usize);
    }
}
