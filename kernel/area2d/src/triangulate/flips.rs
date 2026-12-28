// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flips edges between two triangles until none is thinner than it has to be: Lawson's method for Delaunay triangles.

use super::{Cutter, NONE};
use crate::lines::turn;

impl Cutter {
    pub(super) fn flip_edges(&mut self) {
        let mut open: Vec<u32> = (0..self.across.len() as u32).rev().collect();
        while let Some(edge) = open.pop() {
            let other = self.across[edge as usize];
            if other == NONE || !self.better_flipped(edge, other) {
                continue;
            }
            // Edge a b with the triangles a b c and b a d becomes d c, with d b c and c a d.
            let (edge_after, edge_before) = (after(edge), after(after(edge)));
            let (other_after, other_before) = (after(other), after(after(other)));
            self.corners[edge as usize] = self.corners[other_before as usize];
            self.corners[other as usize] = self.corners[edge_before as usize];
            let (behind_c_a, behind_d_b) = (self.across[edge_before as usize], self.across[other_before as usize]);
            self.join(edge, behind_d_b);
            self.join(other, behind_c_a);
            self.join(edge_before, other_before);
            open.extend([edge, edge_after, other, other_after]);
        }
    }

    fn join(&mut self, edge: u32, other: u32) {
        self.across[edge as usize] = other;
        if other != NONE {
            self.across[other as usize] = edge;
        }
    }

    fn better_flipped(&self, edge: u32, other: u32) -> bool {
        let place = |edge: u32| self.border.at[self.corners[edge as usize] as usize];
        let (a, b, c, d) = (place(edge), place(other), place(after(after(edge))), place(after(after(other))));
        if turn(d, b, c) <= 0 || turn(c, a, d) <= 0 {
            return false;
        }
        if turn(a, b, c) <= 0 || turn(b, a, d) <= 0 {
            return true;
        }
        // The angles at c and d together are more than half a turn: their sum has a sine below 0. The margin is wider
        // than the rounding, so every flip is a true gain and they come to an end.
        let (ca, cb, da, db) = (a - c, b - c, a - d, b - d);
        let sine = ca.dot(cb) * db.cross(da) + da.dot(db) * ca.cross(cb);
        sine < -1e-12 * (ca.length() * cb.length()) * (da.length() * db.length())
    }
}

/// The next edge of the same triangle.
fn after(edge: u32) -> u32 {
    if edge % 3 == 2 { edge - 2 } else { edge + 1 }
}
