// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a point is inside a solid.

use super::{Bounds, Tree};
use num::{Vec2, Vec3, side_of_line, side_of_plane};
use std::cmp::Ordering;

/// Where a point is, seen from a solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// In the material, farther from the surface than the tolerance.
    Inside,
    /// Not farther from the surface than the tolerance, on either side.
    On,
    /// Outside of the material or in a cavity, farther from the surface than the tolerance.
    Outside,
}

impl Tree {
    /// Whether a point is inside, on or outside the solid. `None` for an open surface, which has no inside, and for a
    /// point or a tolerance that is no finite number. The tolerance is a distance in millimetres; with 0 only points of
    /// the facets themselves are "on".
    ///
    /// The facets lie up to 0.002 mm beside the curved surface that they stand for. To find a point of the exact
    /// surface "on" the solid, the tolerance must cover that.
    pub fn place(&self, p: Vec3, tolerance: f64) -> Option<Place> {
        if !self.closed || !p.is_finite() || !tolerance.is_finite() {
            return None;
        }
        // The nearest point itself is only right up to the last digits of the coordinates.
        let Bounds { min, max } = self.bounds();
        let largest =
            [min.x, min.y, min.z, max.x, max.y, max.z, p.x, p.y, p.z].iter().fold(0.0f64, |far, c| far.max(c.abs()));
        if self.nearest(p).distance <= tolerance.max(1e-15 * largest) {
            return Some(Place::On);
        }
        Some(if self.encloses(p) { Place::Inside } else { Place::Outside })
    }

    /// Whether a point that is not on the surface is inside: a ray from it along z must leave the solid once more
    /// than it enters it.
    ///
    /// The ray may run through edges and corners. A triangle counts what the outline of its shadow on the plane of x
    /// and y counts, side by side. A side counts the exact opposite in the two triangles that share it, so what a
    /// side leaves out in one of them is made good in the other.
    pub(super) fn encloses(&self, p: Vec3) -> bool {
        let mut count = 0;
        let mut open = vec![0usize];
        while let Some(node) = open.pop() {
            let here = self.nodes[node];
            let Bounds { min, max } = here.bounds;
            if p.x < min.x || p.x > max.x || p.y < min.y || p.y > max.y || p.z > max.z {
                continue;
            }
            let start = here.start as usize;
            if here.count == 0 {
                open.push(start);
                open.push(node + 1);
                continue;
            }
            for &[a, b, c] in &self.triangles[start..start + here.count as usize] {
                let turn = side(a, b, p) + side(b, c, p) + side(c, a, p);
                // The point must be behind a triangle that faces up, or before one that faces down.
                let below = if turn > 0 { Ordering::Less } else { Ordering::Greater };
                if turn != 0 && side_of_plane(a, b, c, p) == below {
                    count += turn;
                }
            }
        }
        count > 0
    }
}

/// What the side from a to b counts in the shadow: 1 where it crosses the half-line from p along +x towards +y, -1
/// where it crosses it back.
fn side(a: Vec3, b: Vec3, p: Vec3) -> i32 {
    let up = a.y <= p.y && p.y < b.y;
    let down = b.y <= p.y && p.y < a.y;
    if !up && !down {
        return 0;
    }
    let left = side_of_line(Vec2::new(a.x, a.y), Vec2::new(b.x, b.y), Vec2::new(p.x, p.y));
    match (up, left) {
        (true, Ordering::Greater) => 1,
        (false, Ordering::Less) => -1,
        _ => 0,
    }
}
