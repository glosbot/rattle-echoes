// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Shorter sides on the same skin.

use crate::reduce::ground::long;
use crate::reduce::net::{Keep, Net};
use body::Mesh;
use num::{Error, Result};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A mesh gets no more triangles than this.
pub const MOST: usize = 5_000_000;

/// A side with its length, longest first in a heap.
pub struct Side {
    pub length: f64,
    pub ends: [u32; 2],
}
impl PartialEq for Side {
    fn eq(&self, other: &Side) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Side {}
impl PartialOrd for Side {
    fn partial_cmp(&self, other: &Side) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Side {
    fn cmp(&self, other: &Side) -> Ordering {
        self.length.total_cmp(&other.length).then(other.ends.cmp(&self.ends))
    }
}

/// The same skin with no side longer than `longest` millimetres: always the longest side is halved, with the triangles
/// beside it. All old points stay, nothing moves, and each part keeps the surface number of its triangle.
///
/// Refused: a length that is not above 0, a mesh with more than two triangles at a side, and more than five million
/// triangles.
pub fn refine(mesh: &Mesh, longest: f64) -> Result<Mesh> {
    if !(longest > 0.0) {
        return Err(Error::refused("a finer mesh needs a longest side above 0"));
    }
    let mut net = Net::new(mesh, Keep { sharp: f64::INFINITY, groups: false })?;
    let side = |net: &Net, a: u32, b: u32| Side {
        length: long(net.points[a as usize] - net.points[b as usize]),
        ends: [a.min(b), a.max(b)],
    };
    let mut heap: BinaryHeap<Side> = BinaryHeap::new();
    for p in 0..net.points.len() as u32 {
        heap.extend(net.neighbours(p).into_iter().filter(|&q| q > p).map(|q| side(&net, p, q)));
    }
    while let Some(Side { length, ends: [a, b] }) = heap.pop() {
        if length <= longest {
            break;
        }
        // A side is halved once; what is in the heap is still there
        let middle = (net.points[a as usize] + net.points[b as usize]) / 2.0;
        let new = net.split(a, b, middle);
        if net.count > MOST {
            return Err(Error::limit(format!("sides of {longest} mm make more than {MOST} triangles")));
        }
        heap.extend(net.neighbours(new).into_iter().map(|q| side(&net, new, q)));
    }
    Ok(net.mesh())
}
