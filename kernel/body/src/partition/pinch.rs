// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Crumbs of a net that lie on both sides of a skin.
//!
//! Where several equal bars leave one corner, their facets cut each other into triangles of some 0.00001 mm. A new point
//! lies up to the reach beside the triangle that it divides, so among such triangles nothing tells reliably which one is
//! in front of the other: seen from one of its sides a crumb is inside of a solid, and from another one outside. Through
//! it the inside and the outside of that solid would be one room. Such a crumb becomes a point.

use super::cells::sides;
use super::net::{Net, sorted};
use crate::solid::meet::Groups;
use std::collections::{BTreeMap, BTreeSet};

/// A side longer than this, in millimetres, belongs to no crumb. It is the width that `divide` leaves out as nothing.
const CRUMB: f64 = 1e-4;

impl Net {
    /// Makes points of the crumbs that lie on both sides of a skin. `false` where there is none.
    pub fn pinch(&mut self) -> bool {
        let through = self.through();
        let mut one = Groups::new(self.pool.points.len());
        let mut any = false;
        for t in through {
            let corners = self.triangles[t as usize];
            for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b])) {
                if (self.pool.at(a) - self.pool.at(b)).length() <= CRUMB {
                    one.join(a, b);
                    any = true;
                }
            }
        }
        if any {
            let mut all = Vec::with_capacity(self.triangles.len());
            for t in 0..self.triangles.len() {
                let (corners, same) = sorted(self.triangles[t].map(|corner| one.of(corner)));
                let list = if same { self.tags[t] } else { self.turned(self.tags[t]) };
                all.push((corners, list, self.divided[t]));
            }
            self.gather(Vec::new(), all);
        }
        any
    }

    /// The triangles that lie inside of a solid as one of their sides tells it, and outside as another one does.
    fn through(&self) -> BTreeSet<u32> {
        // For the front and the back of a triangle and a solid what the first side said
        let mut told: BTreeMap<(u32, bool, u32), bool> = BTreeMap::new();
        let mut through = BTreeSet::new();
        for around in sides(self) {
            // Behind the triangle at this place around the side one is inside of the solid, or outside, if that is known
            let passes = |i: usize, solid: u32| {
                let (_, t, forward) = around[i];
                self.solids(t as usize).find(|tag| tag.thing == solid).map(|tag| tag.forward == forward)
            };
            let solids: BTreeSet<u32> =
                around.iter().flat_map(|&(_, t, _)| self.solids(t as usize).map(|tag| tag.thing)).collect();
            for solid in solids {
                let Some(mut inside) = (0..around.len()).rev().find_map(|i| passes(i, solid)) else { continue };
                for (i, &(_, t, forward)) in around.iter().enumerate() {
                    // What the triangle looks at with its front lies to where the angles rise if it runs forward
                    for front in [!forward, forward] {
                        if front == forward {
                            inside = passes(i, solid).unwrap_or(inside);
                        }
                        if *told.entry((t, front, solid)).or_insert(inside) != inside {
                            through.insert(t);
                        }
                    }
                }
            }
        }
        through
    }
}
