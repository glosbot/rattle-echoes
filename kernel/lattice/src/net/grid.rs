// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The places where the function is asked, and what it said there.

use super::many::{each, pieces};
use num::{Error, Result, Vec3, functions};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::hash::{BuildHasherDefault, Hasher};

/// So often a cell can be halved.
const LEVELS: u32 = 10;
/// So many cells the net has at most before any is divided.
const MOST: f64 = (1u32 << 24) as f64;

/// So far a plane of the net is moved at most, as a part of the width of a cell.
const UNEVEN: f64 = 0.15;

/// A place of the net: its three whole numbers, 21 bits each.
pub type Node = u64;
/// A table that is only asked, never gone through: so the same input gives the same mesh.
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// Mixes the bits of whole numbers. No secret is needed: nobody chooses the places of a net to make it slow.
#[derive(Default)]
pub struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            self.write_u64(part.iter().rev().fold(0, |all, &byte| all << 8 | u64::from(byte)));
        }
    }
    fn write_u64(&mut self, value: u64) {
        let mixed = (self.0.rotate_left(23) ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = mixed ^ (mixed >> 29);
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }
}

pub fn node(at: [u32; 3]) -> Node {
    u64::from(at[0]) | u64::from(at[1]) << 21 | u64::from(at[2]) << 42
}

pub fn place(node: Node) -> [u32; 3] {
    [0, 21, 42].map(|shift| (node >> shift) as u32 & 0x1f_ffff)
}

/// The box, divided into cells of the first level, and the values of the function.
pub struct Grid<'a> {
    pub function: &'a (dyn Fn(Vec3) -> f64 + Sync),
    pub low: Vec3,
    pub high: Vec3,
    /// How many cells of the first level there are along each axis.
    pub count: [u32; 3],
    /// How wide such a cell is in whole numbers, a power of 2. The smallest cells are 2 wide, so that they have a middle.
    pub unit: u32,
    /// The number of the finest level.
    pub finest: u32,
    /// The values at the corners and in the middles of the first cells, and at all other places that were asked.
    corners: Vec<f64>,
    middles: Vec<f64>,
    others: Map<Node, f64>,
    /// Places that were moved onto an edge of the surface.
    moved: Map<Node, Vec3>,
}

impl<'a> Grid<'a> {
    pub fn new(function: &'a (dyn Fn(Vec3) -> f64 + Sync), low: Vec3, high: Vec3, step: f64) -> Result<Grid<'a>> {
        let size = high - low;
        // A box of ten steps has ten cells, also when the division gives a little more than 10.
        let count = [size.x, size.y, size.z].map(|size| (size / step * (1.0 - 1e-12)).ceil().max(1.0));
        if count.iter().product::<f64>() > MOST || count.iter().any(|&count| count > 500_000.0) {
            let [x, y, z] = count;
            return Err(Error::limit(format!("a net of {x} x {y} x {z} cells for a function, more than {MOST}")));
        }
        let count = count.map(|count| count as u32);
        let largest = count.iter().copied().max().unwrap_or(1);
        let finest = (0..=LEVELS).rev().find(|level| u64::from(largest) << (level + 1) < 1 << 21).unwrap_or(0);
        let unit = 1 << (finest + 1);
        let mut grid = Grid {
            function,
            low,
            high,
            count,
            unit,
            finest,
            corners: Vec::new(),
            middles: Vec::new(),
            others: Map::default(),
            moved: Map::default(),
        };
        let more = count.map(|count| count as usize + 1);
        let all = |count: [usize; 3], shift: u32| {
            let made = pieces(count[0] * count[1] * count[2], 4096, |range| {
                let at = |i: usize| [i % count[0], i / count[0] % count[1], i / count[0] / count[1]];
                range.map(|i| grid.ask(node(at(i).map(|k| k as u32 * unit + shift)))).collect::<Result<Vec<f64>>>()
            });
            made.into_iter().collect::<Result<Vec<_>>>().map(|made| made.concat())
        };
        let (corners, middles) = (all(more, 0)?, all(count.map(|count| count as usize), unit / 2)?);
        (grid.corners, grid.middles) = (corners, middles);
        Ok(grid)
    }

    /// Where a place of the net lies. The last one lies exactly on the box.
    pub fn point(&self, node: Node) -> Vec3 {
        let [x, y, z] = place(node);
        Vec3::new(self.along(0, x), self.along(1, y), self.along(2, z))
    }

    /// Where the planes of the net lie along an axis. They stand a little unevenly, and the same from both ends: flat faces
    /// at round numbers would lie exactly in evenly spaced planes, where every place is on the surface and no side crosses
    /// it.
    pub fn along(&self, axis: usize, number: u32) -> f64 {
        let ends = |p: Vec3| [p.x, p.y, p.z][axis];
        let (low, high, count) = (ends(self.low), ends(self.high), f64::from(self.count[axis]));
        let all = self.count[axis] * self.unit;
        if number == 0 || number == all {
            return if number == 0 { low } else { high };
        }
        let part = |number: u32| {
            let part = f64::from(number) / f64::from(all);
            part + (UNEVEN / count).min(0.02) * functions::sin(TAU * part)
        };
        // From the nearer end, so that both halves are the same to the last digit.
        if number <= all / 2 { low + (high - low) * part(number) } else { high - (high - low) * part(all - number) }
    }

    /// The number of the last plane that is not above this height.
    pub fn below(&self, axis: usize, height: f64) -> u32 {
        let (mut low, mut high) = (0, self.count[axis] * self.unit);
        while high - low > 1 {
            let middle = (low + high) / 2;
            if self.along(axis, middle) <= height { low = middle } else { high = middle }
        }
        low
    }

    /// The largest number along each axis.
    pub fn end(&self) -> [u32; 3] {
        self.count.map(|count| count * self.unit)
    }

    /// How wide a cell of a level is along each axis, in millimetres, but for the little that the planes are moved.
    pub fn width(&self, level: u32) -> Vec3 {
        let part = |size: f64, count: u32| size / f64::from(count) / f64::from(1u32 << level);
        let size = self.high - self.low;
        Vec3::new(part(size.x, self.count[0]), part(size.y, self.count[1]), part(size.z, self.count[2]))
    }

    /// Asks the function, and takes only a finite number for an answer.
    pub fn at(&self, p: Vec3) -> Result<f64> {
        let value = (self.function)(p);
        if value.is_finite() {
            return Ok(value);
        }
        let Vec3 { x, y, z } = p;
        Err(Error::refused(format!("a mesh of a function: it has no finite value at ({x:.6}, {y:.6}, {z:.6})")))
    }

    fn ask(&self, node: Node) -> Result<f64> {
        self.at(self.point(node))
    }

    /// Asks the function at all of these places that were not asked before.
    pub fn learn(&mut self, mut nodes: Vec<Node>) -> Result<()> {
        nodes.retain(|&node| self.stored(node).is_none());
        nodes.sort_unstable();
        nodes.dedup();
        let values = each(&nodes, |&node| self.ask(node));
        self.others.reserve(nodes.len());
        for (node, value) in nodes.into_iter().zip(values) {
            self.others.insert(node, value?);
        }
        Ok(())
    }

    fn stored(&self, node: Node) -> Option<f64> {
        let at = place(node);
        let (half, mask) = (self.unit / 2, self.unit - 1);
        let number = |more: usize| {
            let [x, y, z] = at.map(|k| (k / self.unit) as usize);
            x + (self.count[0] as usize + more) * (y + (self.count[1] as usize + more) * z)
        };
        if at.iter().all(|k| k & mask == 0) {
            self.corners.get(number(1)).copied()
        } else if at.iter().all(|k| k & mask == half) {
            self.middles.get(number(0)).copied()
        } else {
            self.others.get(&node).copied()
        }
    }

    /// Moves places of the net onto the surface, and all others back to where they belong. A place on the surface counts as
    /// outside of the material.
    pub fn move_only(&mut self, moved: Map<Node, Vec3>) {
        self.moved = moved;
    }

    /// Whether a place was moved.
    pub fn is_moved(&self, node: Node) -> bool {
        !self.moved.is_empty() && self.moved.contains_key(&node)
    }

    /// Where a place is now.
    pub fn spot(&self, node: Node) -> Vec3 {
        if self.is_moved(node) { self.moved[&node] } else { self.point(node) }
    }

    /// The value at a place that was asked before; every place of the net is, before it is used.
    pub fn value(&self, node: Node) -> f64 {
        if self.is_moved(node) {
            return 0.0;
        }
        self.stored(node).unwrap_or_else(|| (self.function)(self.point(node)))
    }

    /// Whether a place is in the material.
    pub fn is_in(&self, node: Node) -> bool {
        self.value(node) < 0.0
    }
}
