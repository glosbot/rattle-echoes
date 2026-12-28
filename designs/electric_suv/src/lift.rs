// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The way of a door glass: it is drawn in a little, and then goes down into its door along its own curve.

use crate::drawing::{Drawing, Flat, at};
use crate::form::{belt, glass_half};
use crate::solids::{shifted, turned};
use crate::windows::{WINDOWS, Window};
use echoes_kernel::{Body, Result, Shapes, Vec3};

/// The glass is drawn in so far before it goes down.
pub const DRAWN: f64 = 10.0;
/// The space that stays free on both sides of the moving glass.
const FREE: f64 = 3.0;

/// The way of the glass of one door.
#[derive(Debug)]
pub struct Way {
    /// The window that moves.
    pub window: Window,
    /// Here along the car the way is laid out.
    pub middle: f64,
    /// The glass goes down so far, measured along itself.
    pub down: f64,
}

/// The ways of the front and of the rear door glass.
pub const WAYS: [Way; 2] = [
    Way { window: WINDOWS[0], middle: 1_160.0, down: 465.0 },
    Way { window: WINDOWS[1], middle: 2_160.0, down: 448.0 },
];

impl Way {
    /// The point of the outer face so far over the belt, and how much the glass leans there.
    fn face(&self, over: f64) -> (Flat, f64) {
        let belt = belt(self.middle);
        let half = |over: f64| glass_half(self.middle, belt + over);
        ((half(over), belt + over), ((half(over - 1.0) - half(over + 1.0)) / 2.0).atan())
    }

    /// The step of the glass that is drawn in by `drawn` and lowered by `down`: the point that comes to the belt, how far
    /// it is moved, and the angle by which the glass turns around it.
    fn step(&self, drawn: f64, down: f64) -> (Flat, Flat, f64) {
        let ((from, lean), (to, first)) = (self.face(down), self.face(0.0));
        (from, (to.0 - drawn / first.cos() - from.0, to.1 - from.1), first - lean)
    }

    /// Where a point of the closed glass, across the car and up, comes to.
    pub fn place(&self, (y, z): Flat, down: f64) -> Flat {
        let (from, by, angle) = self.step(DRAWN, down);
        let (dy, dz) = (y - from.0, z - from.1);
        (from.0 + by.0 + dy * angle.cos() - dz * angle.sin(), from.1 + by.1 + dy * angle.sin() + dz * angle.cos())
    }

    /// The closed glass of the right side, or what is fixed to it, drawn in by `drawn` and lowered by `down`.
    pub fn moved(&self, shapes: &mut Shapes, body: &Body, drawn: f64, down: f64) -> Result<Body> {
        let (from, by, angle) = self.step(drawn, down);
        let turned = turned(shapes, body, at(0.0, from.0, from.1), Vec3::X, angle)?;
        shifted(shapes, &turned, at(0.0, by.0, by.1))
    }

    /// How far a line on the glass, given in its closed place, reaches at the height `z` on its way down: the smallest
    /// and the largest distance from the middle of the car.
    pub fn reach(&self, line: &[Flat], z: f64) -> Option<(f64, f64)> {
        let steps = 60;
        let mut found: Option<(f64, f64)> = None;
        for i in 0..=steps {
            let down = self.down * f64::from(i) / f64::from(steps);
            let line: Vec<Flat> = line.iter().map(|p| self.place(*p, down)).collect();
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if (a.1 - z) * (b.1 - z) <= 0.0 && a.1 != b.1 {
                    let y = a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1);
                    let (low, high) = found.unwrap_or((y, y));
                    found = Some((low.min(y), high.max(y)));
                }
            }
        }
        found
    }

    /// The space that the glass needs on its way through the door, as an outline across the car.
    pub fn space(&self) -> Result<Drawing> {
        let count = 12;
        let line = |u: f64, level: f64| -> Result<Vec<Flat>> {
            let place = |i: i32| self.window.spot(u, f64::from(i) / f64::from(count), level).map(|p| (p.y, p.z));
            (0..=count).map(place).collect()
        };
        let mut lines = Vec::new();
        for u in [0.0, 0.5, 1.0] {
            lines.push([line(u, 0.0)?, line(u, -5.0)?]);
        }
        // Both faces of the glass are there from the higher one of their two lower ends on
        let ends = |pair: &[Vec<Flat>; 2]| [0, 1].map(|side| self.place(pair[side][0], self.down).1);
        let low = lines.iter().map(|pair| ends(pair)[0].max(ends(pair)[1])).fold(f64::MAX, f64::min) + 0.1;
        let foot = lines.iter().flat_map(ends).fold(f64::MAX, f64::min) - FREE;
        let high = belt(self.window.spot(1.0, 0.0, 0.0)?.x) + 12.0;
        let steps = 24;
        let (mut inside, mut outside) = (Vec::new(), Vec::new());
        for i in 0..=steps {
            let z = low + (high - low) * f64::from(i) / f64::from(steps);
            let reach = |side: usize| lines.iter().filter_map(move |pair| self.reach(&pair[side], z));
            let near = reach(1).map(|(near, _)| near).fold(f64::MAX, f64::min) - FREE;
            let far = reach(0).map(|(_, far)| far).fold(0.0, f64::max) + FREE;
            if near < far {
                // The lowest pair closes the space a little below the glass
                let z = if inside.is_empty() { foot } else { z };
                inside.push((near, z));
                outside.push((far, z));
            }
        }
        inside.reverse();
        Ok(Drawing::sharp(&[outside, inside].concat()))
    }
}
