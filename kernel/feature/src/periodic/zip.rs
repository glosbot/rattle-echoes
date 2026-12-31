// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points that are found by their place, and triangles that get new points on their sides.

use num::Vec3;
use std::collections::HashMap;

/// Points by their place. Those closer together than the reach are one.
pub struct Near {
    reach: f64,
    points: Vec<Vec3>,
    /// The points of each cell; a cell is twice as wide as the reach.
    cells: HashMap<[i64; 3], Vec<u32>>,
}

impl Near {
    pub fn new(reach: f64) -> Near {
        Near { reach, points: Vec::new(), cells: HashMap::new() }
    }

    fn cell(&self, p: Vec3) -> [i64; 3] {
        [p.x, p.y, p.z].map(|x| (x / (2.0 * self.reach)).floor() as i64)
    }

    /// The nearest point within the reach, of equally near ones the first.
    pub fn find(&self, p: Vec3) -> Option<u32> {
        let mut best: Option<(f64, u32)> = None;
        let around = Vec3::new(self.reach, self.reach, self.reach);
        let (low, high) = (self.cell(p - around), self.cell(p + around));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    for &i in self.cells.get(&[x, y, z]).into_iter().flatten() {
                        let far = (self.points[i as usize] - p).length();
                        if far <= self.reach && best.is_none_or(|known| (far, i) < known) {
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
        self.find(p).unwrap_or_else(|| {
            let number = self.points.len() as u32;
            self.points.push(p);
            self.cells.entry(self.cell(p)).or_default().push(number);
            number
        })
    }
}

/// How far a point is from the way between two others, and where its foot lies on it, from 0 to 1.
pub fn beside(p: Vec3, [a, b]: [Vec3; 2]) -> (f64, f64) {
    let way = b - a;
    let share = ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
    ((p - a - way * share).length(), share)
}

/// A triangle whose sides carry more points: `on[k]` those from corner k to corner k + 1, in this order.
pub struct Studded {
    pub corners: [u32; 3],
    pub on: [Vec<u32>; 3],
}

/// The triangle divided until its sides carry nothing. Always the longest side with a point is divided next, at the point
/// in the middle of its row, so that few narrow triangles come into being.
pub fn cut_up(whole: Studded, points: &[Vec3], out: &mut Vec<[u32; 3]>) {
    let mut left = vec![whole];
    while let Some(Studded { corners, on }) = left.pop() {
        let length = |k: usize| (points[corners[(k + 1) % 3] as usize] - points[corners[k] as usize]).length();
        let side = (0..3).filter(|&k| !on[k].is_empty()).max_by(|&a, &b| length(a).total_cmp(&length(b)));
        let Some(k) = side else {
            out.push(corners);
            continue;
        };
        let turn = |k: usize| k % 3;
        let [a, b, c] = [0, 1, 2].map(|i| corners[turn(k + i)]);
        let mut on = on;
        let (row, next, last) =
            (std::mem::take(&mut on[k]), std::mem::take(&mut on[turn(k + 1)]), std::mem::take(&mut on[turn(k + 2)]));
        let middle = row.len() / 2;
        let p = row[middle];
        left.push(Studded { corners: [p, b, c], on: [row[middle + 1..].to_vec(), next, Vec::new()] });
        left.push(Studded { corners: [a, p, c], on: [row[..middle].to_vec(), Vec::new(), last] });
    }
}
