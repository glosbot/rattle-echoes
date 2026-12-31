// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds a surface in a long table without a look at every entry.
//!
//! Each surface gets one number, its mark. Two surfaces that `Surface::same` calls one have marks that hardly differ,
//! whatever frame each of them came in: the mark is made only of what the frame does not change, such as the way from
//! the origin to a plane. So the few entries whose marks are near enough are the only ones that have to be compared.

use geom::{Frame, Surface};
use num::Vec3;
use std::collections::BTreeSet;

/// How far, in millimetres, places may differ between two surfaces that count as one, with room for rounding. What counts
/// is `Surface::same` with its 1e-6 mm; here a larger number only means a few more comparisons.
const NEAR: f64 = 1e-5;
/// The same for directions, whose limit there is 1e-9.
const TURNED: f64 = 1e-8;
/// Rounding in the mark itself, as a share of the largest number that went into it.
const ROUNDING: f64 = 1e-13;

/// Any direction that no drawing has, so that different planes and axes seldom get equal marks.
const ACROSS: Vec3 = Vec3::new(0.541_196_1, 0.306_562_9, 0.783_082_7);
/// A second one, for the place of an axis.
const ASIDE: Vec3 = Vec3::new(0.217_638_4, 0.893_412_6, 0.392_871_5);

/// The marks of a table.
#[derive(Default)]
pub struct Known {
    /// The kind of the surface, its mark in the order of the numbers, and its place in the table.
    marks: BTreeSet<(u8, u64, u32)>,
    /// The largest number that went into a mark so far. Far from the origin a small turn moves a mark further.
    far: f64,
    /// Entries whose mark is no number.
    odd: Vec<u32>,
}

impl Known {
    pub fn add(&mut self, surface: &Surface, number: u32) {
        let (kind, mark, far) = mark(surface);
        if mark.is_finite() && far.is_finite() {
            self.far = self.far.max(far);
            self.marks.insert((kind, order(mark), number));
        } else {
            self.odd.push(number);
        }
    }

    /// The entries that can be the same as this surface, in rising order. `None` when all of them can.
    pub fn like(&self, surface: &Surface) -> Option<Vec<u32>> {
        let (kind, mark, far) = mark(surface);
        let far = self.far.max(far);
        let slack = NEAR + (TURNED + ROUNDING) * far;
        if !(mark - slack).is_finite() || !(mark + slack).is_finite() {
            return None;
        }
        let range = (kind, order(mark - slack), 0)..=(kind, order(mark + slack), u32::MAX);
        let mut found: Vec<u32> =
            self.marks.range(range).map(|entry| entry.2).chain(self.odd.iter().copied()).collect();
        found.sort_unstable();
        Some(found)
    }
}

/// A whole number for each number, in the same order.
fn order(x: f64) -> u64 {
    // Both zeros are one
    let bits = (x + 0.0).to_bits();
    if bits >> 63 == 0 { bits | 1 << 63 } else { !bits }
}

/// The kind of a surface, its mark, and the largest number that went into it.
fn mark(surface: &Surface) -> (u8, f64, f64) {
    // An axis by its direction and its moment around the origin. Both change their sign when it runs the other way, and
    // neither changes when its beginning slides along it.
    let axis = |frame: &Frame, share: f64| (frame.z.dot(ACROSS) + share * frame.origin.cross(frame.z).dot(ASIDE)).abs();
    match surface {
        Surface::Plane { frame } => {
            let mark = (frame.z.dot(ACROSS) + frame.origin.dot(frame.z)).abs();
            (0, mark, 1.0 + frame.origin.length())
        }
        Surface::Cylinder { frame, radius } => {
            (1, axis(frame, 1.0) + 2.0 * radius, 1.0 + frame.origin.length() + radius.abs())
        }
        Surface::Cone { frame, radius, half_angle } => {
            // Two flat cones may lie further apart sideways than they differ, hence the cosine. How far the line of the
            // cone passes from the foot of the origin on the axis is the same for both ways to write it.
            let (sin, cos) = half_angle.sin_cos();
            let line = (radius * cos - frame.origin.dot(frame.z) * sin).abs();
            let far = 1.0 + frame.origin.length() + radius.abs();
            (2, axis(frame, cos) + sin.abs() + 2.0 * line, far)
        }
        Surface::Sphere { frame, radius } => {
            (3, frame.origin.dot(ACROSS) + radius, 1.0 + frame.origin.length() + radius.abs())
        }
        Surface::Torus { frame, major, minor } => {
            let mark = frame.origin.dot(ACROSS) + major + 2.0 * minor;
            (4, mark, 1.0 + frame.origin.length() + major.abs() + minor.abs())
        }
        Surface::Spline(spline) => {
            // The four corners together stay the same when u and v are turned round or exchanged
            let (wide, points) = (spline.count_v(), &spline.points);
            let corners = [0, wide - 1, points.len() - wide, points.len() - 1].map(|i| points[i]);
            let middle = (corners[0] + corners[3]) + (corners[1] + corners[2]);
            (5, middle.dot(ACROSS), corners.iter().fold(1.0, |far, p| far + p.length()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::order;

    #[test]
    fn order_of_numbers() {
        let rising = [-1e9, -1.0, -1e-300, 0.0, 1e-300, 0.5, 1.0, 1e9];
        assert!(rising.windows(2).all(|pair| order(pair[0]) < order(pair[1])));
        assert_eq!(order(-0.0), order(0.0));
    }
}
