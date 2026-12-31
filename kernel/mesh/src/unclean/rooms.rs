// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How often each mesh of a heap goes around the space on both sides of every tile.
//!
//! Around a side the tiles are sorted by their angle; what lies between one and the next is one room. Whoever walks
//! through a tile from its front to its back gets once deeper into each mesh whose triangle looks that way there (A.
//! Jacobson, L. Kavan, O. Sorkine-Hornung, "Robust inside-outside segmentation using generalized winding numbers", 2013;
//! Q. Zhou, E. Grinspun, D. Zorin, A. Jacobson, "Mesh arrangements for solid geometry", 2016).

use super::boxes::Box3;
use super::groups::Groups;
use super::heap::{Heap, Item, Tile};
use super::meet::Triangle;
use num::Vec3;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// The numbers of turns, one for each mesh.
pub type Turns = Vec<i32>;

/// A tile at one of its sides.
#[derive(Clone, Copy)]
pub struct Wing {
    pub tile: u32,
    /// The tile runs from the lower point of the side to the higher one.
    pub forward: bool,
}

/// The tiles at one side, sorted by their angle around the way from its lower point to the higher one, to the left.
pub struct Side {
    pub ends: [u32; 2],
    pub wings: Vec<Wing>,
}

fn triangle<'a>(heap: &'a Heap, tile: &Tile) -> Result<&'a Triangle, String> {
    heap.triangles[tile.plane as usize].as_ref().ok_or_else(|| "a tile without a plane".to_string())
}

/// The sides of all tiles.
pub fn sides(heap: &Heap) -> Result<Vec<Side>, String> {
    let mut all: Vec<([u32; 2], Wing)> = Vec::with_capacity(3 * heap.tiles.len());
    for (i, tile) in heap.tiles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tile.corners[k], tile.corners[(k + 1) % 3]);
            all.push(([a.min(b), a.max(b)], Wing { tile: i as u32, forward: a < b }));
        }
    }
    all.sort_unstable_by_key(|(ends, wing)| (*ends, wing.tile));
    let mut sides = Vec::with_capacity(all.len() / 2);
    for same in all.chunk_by(|a, b| a.0 == b.0) {
        let mut wings: Vec<Wing> = same.iter().map(|(_, wing)| *wing).collect();
        if wings.len() > 2 {
            sort(heap, same[0].0, &mut wings)?;
        }
        sides.push(Side { ends: same[0].0, wings });
    }
    Ok(sides)
}

/// Sorts by the angle, beginning with the first one.
fn sort(heap: &Heap, ends: [u32; 2], wings: &mut [Wing]) -> Result<(), String> {
    let mut placed = Vec::with_capacity(wings.len());
    let first = wings[0];
    let base = triangle(heap, &heap.tiles[first.tile as usize])?;
    for (i, &wing) in wings.iter().enumerate() {
        let quarter = if i == 0 { 0 } else { quarter(heap, ends, (base, first), wing)? };
        placed.push((quarter, wing));
    }
    let mut fault = None;
    placed.sort_by(|a, b| {
        a.0.cmp(&b.0).then_with(|| match cross(heap, ends, a.1, b.1) {
            Ok(sign) => sign.reverse(),
            Err(text) => {
                fault = Some(text);
                Ordering::Equal
            }
        })
    });
    for (wing, (_, sorted)) in wings.iter_mut().zip(placed) {
        *wing = sorted;
    }
    fault.map_or(Ok(()), Err)
}

/// Whether the second wing lies to the left of the first one (`Greater`) by less than half a turn, seen along the side.
fn cross(heap: &Heap, ends: [u32; 2], a: Wing, b: Wing) -> Result<Ordering, String> {
    let [p, q] = [a, b].map(|wing| triangle(heap, &heap.tiles[wing.tile as usize]));
    // A wing goes from the side to normal x way, or against it. Of two such directions the product along the way is that
    // of the normals along it
    let Some((axis, sign)) = p?.plane.crossing(&q?.plane) else { return Ok(Ordering::Equal) };
    let way = heap.places.order(ends[1], ends[0], axis);
    if way.is_eq() {
        return Err("two planes do not cross along their common side".to_string());
    }
    Ok(if (way == sign) == (a.forward == b.forward) { Ordering::Greater } else { Ordering::Less })
}

/// In which part of a turn from the first wing another one lies: 0 on it, 1 before the half, 2 at the half, 3 beyond.
fn quarter(heap: &Heap, ends: [u32; 2], (base, first): (&Triangle, Wing), wing: Wing) -> Result<u8, String> {
    Ok(match cross(heap, ends, first, wing)? {
        Ordering::Greater => 1,
        Ordering::Less => 3,
        Ordering::Equal => {
            let own = triangle(heap, &heap.tiles[wing.tile as usize])?;
            let same = own.plane.facing(&base.plane).is_gt() == (wing.forward == first.forward);
            if same { 0 } else { 2 }
        }
    })
}

/// How often each mesh goes around the front and the back of every tile. The front is where its normal points.
///
/// The meshes are closed: at each side as many triangles run one way as the other.
pub fn turns(heap: &Heap, items: &[Item], meshes: usize, sides: &[Side]) -> Result<Vec<[Turns; 2]>, String> {
    let count = heap.tiles.len();
    // What a walk through a tile from its front to its back changes
    let steps: Vec<Turns> = heap
        .tiles
        .iter()
        .map(|tile| {
            let mut step = vec![0; meshes];
            for &(item, same) in &tile.of {
                step[items[item as usize].mesh as usize] += if same { 1 } else { -1 };
            }
            step
        })
        .collect();
    // The front of tile t is number 2 t, its back 2 t + 1
    let mut rooms = Groups::new(2 * count);
    let mut parts = Groups::new(count);
    for side in sides {
        for (i, wing) in side.wings.iter().enumerate() {
            let next = side.wings[(i + 1) % side.wings.len()];
            // Seen along the side, what runs with it has its front on its left, where the angles rise
            rooms.join(2 * wing.tile + u32::from(!wing.forward), 2 * next.tile + u32::from(next.forward));
            parts.join(wing.tile, next.tile);
        }
    }
    let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for t in 0..count as u32 {
        members.entry(parts.of(t)).or_default().push(t);
    }
    let parts: Vec<Vec<u32>> = members.into_values().collect();
    let place = |t: u32| heap.tiles[t as usize].corners.map(|p| near(heap, p));
    let boxes: Vec<Box3> = parts
        .iter()
        .map(|own| Box3::of(&own.iter().flat_map(|&t| place(t)).map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()))
        .collect();
    let mut found: Vec<[Turns; 2]> = vec![[Vec::new(), Vec::new()]; count];
    for (i, own) in parts.iter().enumerate() {
        // The room around the part: what its tiles enclose, counted from it, is less than nothing
        let around = &boxes[i];
        let middle =
            Vec3::new(around.low[0] + around.high[0], around.low[1] + around.high[1], around.low[2] + around.high[2])
                / 2.0;
        let mut volume: BTreeMap<u32, f64> = BTreeMap::new();
        let mut largest = (-1.0, Vec3::ZERO);
        for &t in own {
            let [a, b, c] = place(t).map(|p| p - middle);
            let size = a.dot(b.cross(c));
            *volume.entry(rooms.of(2 * t)).or_insert(0.0) -= size;
            *volume.entry(rooms.of(2 * t + 1)).or_insert(0.0) += size;
            let area = (b - a).cross(c - a).length();
            if area > largest.0 {
                largest = (area, a * 0.41 + b * 0.27 + c * 0.32 + middle);
            }
        }
        let outer = volume.iter().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(room, _)| *room);
        // What the other parts do at a point of this one
        let mut base = vec![0.0; meshes];
        let sample = largest.1;
        for (j, other) in parts.iter().enumerate() {
            if j == i || !boxes[j].holds(&[sample.x, sample.y, sample.z]) {
                continue;
            }
            for &t in other {
                let step = &steps[t as usize];
                if step.iter().any(|&n| n != 0) {
                    let angle = solid_angle(place(t), sample);
                    base.iter_mut().zip(step).for_each(|(sum, &n)| *sum += angle * f64::from(n));
                }
            }
        }
        let base: Turns = base.iter().map(|sum| (sum / (2.0 * TAU)).round() as i32).collect();
        walk(own, &steps, &mut rooms, (outer, base), &mut found)?;
    }
    Ok(found)
}

/// From the room around a part through its tiles into all others.
fn walk(
    own: &[u32],
    steps: &[Turns],
    rooms: &mut Groups,
    (outer, base): (u32, Turns),
    found: &mut [[Turns; 2]],
) -> Result<(), String> {
    let mut doors: BTreeMap<u32, Vec<(u32, u32, bool)>> = BTreeMap::new();
    for &t in own {
        let (front, back) = (rooms.of(2 * t), rooms.of(2 * t + 1));
        doors.entry(front).or_default().push((back, t, true));
        doors.entry(back).or_default().push((front, t, false));
    }
    let mut known: BTreeMap<u32, Turns> = BTreeMap::from([(outer, base)]);
    let mut waiting = vec![outer];
    while let Some(room) = waiting.pop() {
        let here = known[&room].clone();
        for &(next, t, inwards) in &doors[&room] {
            let there: Turns = here
                .iter()
                .zip(&steps[t as usize])
                .map(|(n, step)| if inwards { n + step } else { n - step })
                .collect();
            match known.get(&next) {
                Some(known) if *known != there => return Err("two ways into a room do not agree".to_string()),
                Some(_) => {}
                None => {
                    known.insert(next, there);
                    waiting.push(next);
                }
            }
        }
    }
    for &t in own {
        let sides = [rooms.of(2 * t), rooms.of(2 * t + 1)].map(|room| known.get(&room).cloned());
        let [Some(front), Some(back)] = sides else { return Err("a room without a door".to_string()) };
        found[t as usize] = [front, back];
    }
    Ok(())
}

fn near(heap: &Heap, point: u32) -> Vec3 {
    let [x, y, z] = heap.places.near[point as usize];
    Vec3::new(x, y, z)
}

/// How much of the view from a point a triangle covers, from -2 pi to 2 pi, above 0 when the point is behind it (A. van
/// Oosterom, J. Strackee, "The solid angle of a plane triangle", 1983).
pub fn solid_angle(corners: [Vec3; 3], from: Vec3) -> f64 {
    let [a, b, c] = corners.map(|p| p - from);
    let (x, y, z) = (a.length(), b.length(), c.length());
    let above = a.dot(b.cross(c));
    let below = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
    2.0 * above.atan2(below)
}
