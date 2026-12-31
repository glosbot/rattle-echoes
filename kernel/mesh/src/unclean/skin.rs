// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The closed mesh around some of the rooms of a heap.

use super::groups::Groups;
use super::heap::Heap;
use super::rooms::{Side, Turns};
use body::Mesh;
use std::collections::HashMap;

/// The mesh whose inside are the rooms that `inside` takes: every side has two triangles, and where the solid only
/// touches itself the points stay apart. `surface` gives the number of the surface of an item.
pub fn skin(
    heap: &Heap,
    sides: &[Side],
    turns: &[[Turns; 2]],
    inside: impl Fn(&[i32]) -> bool,
    surface: impl Fn(u32) -> u32,
) -> Result<Mesh, String> {
    // Of each tile whether the solid lies behind it, or `None` when it is no border of it
    let behind: Vec<Option<bool>> = turns
        .iter()
        .map(|[front, back]| {
            let (front, back) = (inside(front), inside(back));
            (front != back).then_some(back)
        })
        .collect();
    let mut number = vec![u32::MAX; heap.tiles.len()];
    let mut net = Net::default();
    let mut surfaces = Vec::new();
    for (t, tile) in heap.tiles.iter().enumerate() {
        let Some(back) = behind[t] else { continue };
        number[t] = net.corners.len() as u32;
        let [a, b, c] = tile.corners;
        net.corners.push(if back { [a, b, c] } else { [a, c, b] });
        net.beside.push([u32::MAX; 3]);
        // The surface of a triangle that looks as the result does here, when there is one
        let of = tile.of.iter().find(|(_, same)| *same == back).or(tile.of.first());
        surfaces.push(of.map_or(0, |(item, _)| surface(*item)));
    }
    for side in sides {
        let kept: Vec<_> = side.wings.iter().filter(|wing| behind[wing.tile as usize].is_some()).collect();
        for (i, wing) in kept.iter().enumerate() {
            // The solid on the side where the angles rise is that up to the next one, and nothing else
            let rising = behind[wing.tile as usize] != Some(wing.forward);
            if rising {
                let next = kept[(i + 1) % kept.len()];
                net.link(side.ends, number[wing.tile as usize], number[next.tile as usize])?;
            }
        }
    }
    let corners = net.separate();
    let points = corners.iter().map(|&point| heap.place(point)).collect();
    let mut mesh = Mesh { points, triangles: net.corners, surfaces };
    divide(&mut mesh, &net.beside);
    Ok(mesh)
}

/// Triangles that know their neighbours.
#[derive(Default)]
struct Net {
    corners: Vec<[u32; 3]>,
    beside: Vec<[u32; 3]>,
}

impl Net {
    fn side(&self, t: u32, ends: [u32; 2]) -> Result<usize, String> {
        let corners = self.corners[t as usize];
        (0..3)
            .find(|&k| ends.contains(&corners[k]) && ends.contains(&corners[(k + 1) % 3]))
            .ok_or_else(|| "a tile lost its side".to_string())
    }

    fn link(&mut self, ends: [u32; 2], a: u32, b: u32) -> Result<(), String> {
        for (t, other) in [(a, b), (b, a)] {
            let k = self.side(t, ends)?;
            if std::mem::replace(&mut self.beside[t as usize][k], other) != u32::MAX {
                return Err("a side of a tile has two neighbours".to_string());
            }
        }
        Ok(())
    }

    /// Gives every fan of triangles around a point a point of its own. Gives back the old number of each new point.
    fn separate(&mut self) -> Vec<u32> {
        let mut fans = Groups::new(3 * self.corners.len());
        for t in 0..self.corners.len() {
            for k in 0..3 {
                let other = self.beside[t][k];
                if other == u32::MAX {
                    continue;
                }
                for end in [k, (k + 1) % 3] {
                    if let Some(j) = self.corners[other as usize].iter().position(|&p| p == self.corners[t][end]) {
                        fans.join((3 * t + end) as u32, 3 * other + j as u32);
                    }
                }
            }
        }
        let mut names = vec![u32::MAX; 3 * self.corners.len()];
        let mut old = Vec::new();
        for t in 0..self.corners.len() {
            for k in 0..3 {
                let fan = fans.of((3 * t + k) as u32) as usize;
                if names[fan] == u32::MAX {
                    names[fan] = old.len() as u32;
                    old.push(self.corners[t][k]);
                }
                self.corners[t][k] = names[fan];
            }
        }
        old
    }
}

/// Where the solid touches itself along a side whose ends are joined some other way, two pairs of triangles have the
/// same two points. All but the first pair get a point of their own in the middle.
fn divide(mesh: &mut Mesh, beside: &[[u32; 3]]) {
    let mut first: HashMap<[u32; 2], u32> = HashMap::new();
    let mut middles: HashMap<(u32, usize), u32> = HashMap::new();
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let [a, b] = [corners[k], corners[(k + 1) % 3]];
            // Each pair is met where it runs from the lower number to the higher one
            if a > b || *first.entry([a, b]).or_insert(t as u32) == t as u32 {
                continue;
            }
            let other = beside[t][k];
            let theirs = mesh.triangles[other as usize];
            if let Some(j) = (0..3).find(|&j| theirs[j] == b && theirs[(j + 1) % 3] == a) {
                let middle = mesh.points.len() as u32;
                mesh.points.push((mesh.points[a as usize] + mesh.points[b as usize]) / 2.0);
                middles.insert((t as u32, k), middle);
                middles.insert((other, j), middle);
            }
        }
    }
    if middles.is_empty() {
        return;
    }
    for t in 0..mesh.triangles.len() {
        let corners = mesh.triangles[t];
        let marks = [0, 1, 2].map(|k| middles.get(&(t as u32, k)).copied());
        let turned = |k: usize| {
            let at = |i: usize| (k + i) % 3;
            ([0, 1, 2].map(|i| corners[at(i)]), [0, 1, 2].map(|i| marks[at(i)]))
        };
        // Begin with a mark that has none before it
        let first = (0..3).find(|&k| marks[k].is_some() && marks[(k + 2) % 3].is_none());
        let Some(k) = first.or((0..3).find(|&k| marks[k].is_some())) else { continue };
        let pieces = match turned(k) {
            ([a, b, c], [Some(p), None, None]) => vec![[a, p, c], [p, b, c]],
            ([a, b, c], [Some(p), Some(q), None]) => vec![[p, b, q], [a, p, q], [a, q, c]],
            ([a, b, c], [Some(p), Some(q), Some(r)]) => vec![[a, p, r], [p, b, q], [r, q, c], [p, q, r]],
            _ => continue,
        };
        mesh.triangles[t] = pieces[0];
        for piece in &pieces[1..] {
            mesh.triangles.push(*piece);
            mesh.surfaces.push(mesh.surfaces[t]);
        }
    }
}
