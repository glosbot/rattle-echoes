// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How much room there is inside a closed walk through the net.

use crate::net::{Net, Step};
use num::Vec2;
use std::f64::consts::PI;

/// A piece is looked at in the points that cut it into this many parts, and then closer around the best of them.
const PARTS: usize = 8;

/// How often the distance to the next points is halved there.
const HALVES: usize = 12;

/// More steps than a circle needs to shrink until it fits, to 9 digits.
const STEPS: usize = 50;

impl Net<'_> {
    /// Whether no circle wider than `touch` fits inside a closed walk: then it goes around nothing but points that count
    /// as one. `area` is what the walk encloses, negative when that lies to its right, and `length` is its own length.
    pub fn is_thin(&self, steps: &[Step], area: f64, length: f64, touch: f64) -> bool {
        // No point inside is farther from the border than the radius of the widest circle, so that twice the area is at
        // most the width of that circle times the length of the border
        if 2.0 * area.abs() > touch * length {
            return false;
        }
        let largest = (area.abs() / PI).sqrt();
        if 2.0 * largest <= touch {
            return true;
        }
        // The widest circle touches the border. It is looked for in points on it
        steps.iter().all(|&step| {
            let flat = self.flat(step);
            // The width in a point of the piece, from 0 at its start to 1 at its end
            let width = |place: f64| {
                let at = |place: f64| flat.point(flat.start + (flat.end - flat.start) * place.clamp(0.0, 1.0));
                let along = at(place + 0.01) - at(place - 0.01);
                let left = Vec2::new(-along.y, along.x) * area.signum();
                left.unit().map_or(0.0, |inward| 2.0 * self.room(steps, step, at(place), inward, largest))
            };
            let mut best = (0.0, 0.0);
            for i in 1..PARTS {
                let place = i as f64 / PARTS as f64;
                let here = width(place);
                if here > best.1 {
                    best = (place, here);
                }
            }
            let mut apart = 1.0 / PARTS as f64;
            for _ in 0..HALVES {
                if best.1 > touch {
                    return false;
                }
                apart /= 2.0;
                for place in [best.0 - apart, best.0 + apart] {
                    let here = width(place);
                    if here > best.1 {
                        best = (place, here);
                    }
                }
            }
            best.1 <= touch
        })
    }

    /// The radius of the widest circle that lies on this side of a point of a step, touches it there and does not reach
    /// over any other step. It is at most `largest`.
    fn room(&self, steps: &[Step], own: Step, p: Vec2, inward: Vec2, largest: f64) -> f64 {
        let mut radius = largest;
        let others = || steps.iter().filter(|&&step| step / 2 != own / 2);
        for _ in 0..STEPS {
            let centre = p + inward * radius;
            let mut smaller = radius;
            for &step in others() {
                let flat = &self.pieces[step as usize / 2].flat;
                let q = flat.point(flat.nearest(centre));
                if (q - centre).length() < radius * (1.0 - 1e-9) {
                    // The circle through both points
                    let way = q - p;
                    smaller = smaller.min(way.dot(way) / (2.0 * way.dot(inward)));
                }
            }
            if smaller >= radius {
                return smaller;
            }
            radius = smaller;
        }
        radius
    }
}
