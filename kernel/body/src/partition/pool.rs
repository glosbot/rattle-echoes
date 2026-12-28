// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All points of a partition. No two of them are closer together than the reach.

use num::Vec3;
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Pool {
    pub points: Vec<Vec3>,
    /// What is closer together than this, in millimetres, is one point.
    pub reach: f64,
    /// The middle of everything, so that squares of lengths do not lose digits far away from the origin.
    pub middle: Vec3,
    /// The points of each cell. A cell is twice as wide as the reach, so a search looks into at most two along each axis.
    cells: BTreeMap<(i64, i64, i64), Vec<u32>>,
}

impl Pool {
    pub fn new(reach: f64, middle: Vec3) -> Pool {
        Pool { points: Vec::new(), reach, middle, cells: BTreeMap::new() }
    }

    fn cell(&self, x: f64) -> i64 {
        (x / (2.0 * self.reach)).floor() as i64
    }

    /// The nearest point within the reach, or `None`.
    pub fn find(&self, p: Vec3) -> Option<u32> {
        let mut best: Option<(f64, u32)> = None;
        for x in self.cell(p.x - self.reach)..=self.cell(p.x + self.reach) {
            for y in self.cell(p.y - self.reach)..=self.cell(p.y + self.reach) {
                for z in self.cell(p.z - self.reach)..=self.cell(p.z + self.reach) {
                    for &i in self.cells.get(&(x, y, z)).into_iter().flatten() {
                        let far = (self.points[i as usize] - p).length();
                        if far <= self.reach && best.is_none_or(|(least, _)| far < least) {
                            best = Some((far, i));
                        }
                    }
                }
            }
        }
        best.map(|(_, i)| i)
    }

    /// The number of the point in this place, a new one if there is none within the reach.
    pub fn number(&mut self, p: Vec3) -> u32 {
        if let Some(known) = self.find(p) {
            return known;
        }
        let number = self.points.len() as u32;
        self.points.push(p);
        let cell = (self.cell(p.x), self.cell(p.y), self.cell(p.z));
        self.cells.entry(cell).or_default().push(number);
        number
    }

    pub fn at(&self, i: u32) -> Vec3 {
        self.points[i as usize]
    }
}

/// How far a point is from a straight piece, and where its foot lies on it, from 0 to 1.
pub fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let way = b - a;
    let t = (p - a).dot(way) / way.dot(way);
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    ((p - a - way * t).length(), t)
}
