// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of a skin that meet in a place: do they cross there, or do they only touch?
//!
//! The skin divides a small ball around the place into rooms. From room to room it is counted how often the skin is
//! left through its front, less how often it is entered. A solid is right when there are two such numbers at most, one
//! outside and one inside, however many of its parts touch there. Where two parts cross there are always three. For a
//! surface body the parts are looked at in pairs: when two cross, places lie on both sides of the one on both sides of
//! the other; when they touch, one of the four is missing.
//!
//! Every count is made with exact signs. A place that lies too near to a facet for a clear answer is left out, so a
//! crossing can be missed here where the skins hardly part, but none is ever made up.

use super::triangle::Triangle;
use crate::measure::NONE;
use num::{Vec3, side_of_plane};
use std::cmp::Ordering;

/// So many directions of facets around a place are looked at.
const MOST: usize = 10;
/// Places nearer to a facet than this, in millimetres, say nothing: twice what counts as touching.
const CLEAR: f64 = 4e-6;

/// The skin near a place.
pub(super) struct Around<'a> {
    pub triangles: &'a [Triangle],
    pub corners: &'a [[u32; 3]],
    /// For each side the one of the neighbour, `NONE` at a free border.
    pub across: &'a [u32],
    pub solid: bool,
    /// The triangles whose boxes come into the ball.
    pub own: Vec<usize>,
    pub at: Vec3,
    /// Of the ball, in millimetres.
    pub radius: f64,
}

impl Around<'_> {
    /// `beside` says how far a facet lies beside its surface at most. The two facets of `pair` met at the place.
    pub fn cross(&self, pair: [usize; 2], beside: &mut dyn FnMut(usize) -> f64) -> bool {
        let reaches = |t: &usize| self.triangles[*t].distance(self.at) <= self.radius;
        let own: Vec<usize> = self.own.iter().copied().filter(reaches).collect();
        let parts = self.parts(&own);
        let places = self.places(&own, pair, beside);
        let Some((&first, others)) = places.split_first() else { return false };
        let mut turns: Vec<Vec<i32>> = vec![vec![0; parts.count]];
        turns.extend(others.iter().filter_map(|&place| self.turns(&own, &parts, first, place)));
        if self.solid {
            let sums = turns.iter().map(|own| own.iter().sum::<i32>());
            let (least, most) = sums.fold((0, 0), |(least, most), sum| (least.min(sum), most.max(sum)));
            return most - least > 1;
        }
        let kinds = |a: usize, b: usize| {
            let mut kinds: Vec<(i32, i32)> = turns.iter().map(|own| (own[a], own[b])).collect();
            kinds.sort_unstable();
            kinds.dedup();
            kinds.len()
        };
        (0..parts.count).any(|a| (a + 1..parts.count).any(|b| kinds(a, b) > 3))
    }

    /// Which facets hang together inside the ball. A part whose free border comes into the ball is left out: it ends
    /// there and has no two sides.
    fn parts(&self, own: &[usize]) -> Parts {
        let mut part: Vec<usize> = (0..own.len()).collect();
        fn root(part: &[usize], mut i: usize) -> usize {
            while part[i] != i {
                i = part[i];
            }
            i
        }
        let mut ends = Vec::new();
        for (i, &t) in own.iter().enumerate() {
            for (k, one) in own.iter().enumerate().take(i) {
                if self.corners[t].iter().any(|corner| self.corners[*one].contains(corner)) {
                    let (a, b) = (root(&part, i), root(&part, k));
                    part[a.max(b)] = a.min(b);
                }
            }
            let is_end = |side: usize| {
                let (a, b) = self.triangles[t].side(side);
                self.across[3 * t + side] == NONE
                    && (super::triangle::on_side(self.at, a, b) - self.at).length() <= self.radius
            };
            if (0..3).any(is_end) {
                ends.push(i);
            }
        }
        let ends: Vec<usize> = ends.into_iter().map(|i| root(&part, i)).collect();
        let mut names: Vec<usize> = Vec::new();
        let mut of = vec![None; own.len()];
        for (i, of) in of.iter_mut().enumerate() {
            let own = root(&part, i);
            if ends.contains(&own) {
                continue;
            }
            *of = Some(names.iter().position(|name| *name == own).unwrap_or_else(|| {
                names.push(own);
                names.len() - 1
            }));
        }
        Parts { of, count: names.len() }
    }

    /// Places in all rooms: two flat walls make four rooms, and the sum and the difference of their normals lead into
    /// each of them.
    fn places(&self, own: &[usize], pair: [usize; 2], beside: &mut dyn FnMut(usize) -> f64) -> Vec<Vec3> {
        let mut normals: Vec<Vec3> = Vec::new();
        for &t in pair.iter().chain(own) {
            let normal = self.triangles[t].normal;
            if normal != Vec3::ZERO && normals.len() < MOST && normals.iter().all(|n| n.dot(normal).abs() < 0.9999) {
                normals.push(normal);
            }
        }
        let mut ways: Vec<Vec3> = Vec::new();
        for (i, &a) in normals.iter().enumerate() {
            ways.extend([a, -a]);
            for &b in &normals[..i] {
                ways.extend([a + b, a - b, b - a, -a - b].into_iter().filter_map(Vec3::unit));
            }
        }
        // A little beside the even directions, where ways between two places would run along edges
        let aside = Vec3::new(0.0137, -0.0071, 0.0113);
        let far: Vec<f64> = own.iter().map(|&t| 1.1 * beside(t) + CLEAR).collect();
        ways.into_iter()
            .enumerate()
            .map(|(i, way)| self.at + (way + aside * (1.0 + 0.01 * i as f64)) * (0.5 * self.radius))
            .filter(|p| own.iter().zip(&far).all(|(&t, far)| self.triangles[t].distance(*p) > *far))
            .collect()
    }

    /// How often each part is left through its front on the straight way between two places, less how often it is
    /// entered. `None` when the way meets an edge.
    fn turns(&self, own: &[usize], parts: &Parts, from: Vec3, to: Vec3) -> Option<Vec<i32>> {
        let mut turns = vec![0; parts.count];
        for (&t, part) in own.iter().zip(&parts.of) {
            let (Some(part), false) = (part, self.triangles[t].is_sliver()) else { continue };
            let [a, b, c] = self.triangles[t].corners;
            let (before, behind) = (side_of_plane(a, b, c, from), side_of_plane(a, b, c, to));
            if before == behind {
                continue;
            }
            let sides = [side_of_plane(from, to, a, b), side_of_plane(from, to, b, c), side_of_plane(from, to, c, a)];
            let (less, more) = (sides.contains(&Ordering::Less), sides.contains(&Ordering::Greater));
            if less && more {
                continue;
            }
            if sides.contains(&Ordering::Equal) || before.is_eq() || behind.is_eq() {
                return None;
            }
            // Which sign means the front does not matter as long as it is always the same
            turns[*part] += if before.is_lt() { 1 } else { -1 };
        }
        Some(turns)
    }
}

/// The facets in the ball by what hangs together.
struct Parts {
    /// The part of each facet, `None` for one that ends in the ball.
    of: Vec<Option<usize>>,
    count: usize,
}
