// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Helices and spirals: on a cylinder, on a cone and flat, with an even or a changing pitch.

use crate::curve_tools::{follow, integral};
use crate::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A curve that winds around the z axis of its frame. The parameter is the angle in radians, from 0 to 2π `turns`; at 0
/// it lies on the x axis.
///
/// The radius and the height grow with the angle. How fast, per turn, is given for the start and the end; between them
/// it changes evenly with the angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helix {
    /// The axis is z. The curve starts on x, at height 0.
    pub frame: Frame,
    /// The radius at the start, in millimetres, 0 or more.
    pub radius: f64,
    /// The pitch: how many millimetres it climbs per turn, at the start and at the end. Below 0 it goes down.
    pub rise: [f64; 2],
    /// How many millimetres the radius grows per turn, at the start and at the end.
    pub grow: [f64; 2],
    /// How often it goes around, above 0. It need not be a whole number.
    pub turns: f64,
    /// It turns from x away from y. With a pitch above 0 it is then left-handed, otherwise right-handed.
    pub left: bool,
}

impl Helix {
    /// On a cylinder, with an even pitch.
    pub fn cylinder(frame: Frame, radius: f64, pitch: f64, turns: f64) -> Result<Helix> {
        Helix { frame, radius, rise: [pitch; 2], grow: [0.0; 2], turns, left: false }.checked()
    }

    /// On a cylinder, by its height: the pitch is height / turns.
    pub fn of_height(frame: Frame, radius: f64, height: f64, turns: f64) -> Result<Helix> {
        Helix::cylinder(frame, radius, height / turns, turns)
    }

    /// On a cone whose wall leans away from the axis by `half_angle` (radians, within a quarter turn). The pitch is
    /// measured along the axis, at the start and at the end. Both have the same sign, or one is 0.
    pub fn cone(frame: Frame, radius: f64, half_angle: f64, pitch: [f64; 2], turns: f64) -> Result<Helix> {
        let lean = half_angle.tan();
        if half_angle.abs() >= std::f64::consts::FRAC_PI_2 || !lean.is_finite() {
            return Err(Error::refused("the wall of the cone has to lean by less than a right angle"));
        }
        if pitch[0] * pitch[1] < 0.0 {
            return Err(Error::refused("a pitch that changes its sign would run back over itself"));
        }
        Helix { frame, radius, rise: pitch, grow: pitch.map(|pitch| pitch * lean), turns, left: false }.checked()
    }

    /// Flat, in the plane of x and y: the distance between neighbouring turns is `pitch`, at the start and at the end.
    /// Below 0 it winds inwards.
    pub fn spiral(frame: Frame, radius: f64, pitch: [f64; 2], turns: f64) -> Result<Helix> {
        if pitch[0] * pitch[1] < 0.0 {
            return Err(Error::refused("a pitch that changes its sign would run back over itself"));
        }
        Helix { frame, radius, rise: [0.0; 2], grow: pitch, turns, left: false }.checked()
    }

    /// The same one, winding the other way.
    pub fn other_hand(&self) -> Helix {
        Helix { left: !self.left, ..*self }
    }

    /// Whether the numbers describe a helix: refused are a radius that falls below 0 on the way and turns that are not
    /// above 0.
    pub fn checked(self) -> Result<Helix> {
        let all = [self.radius, self.rise[0], self.rise[1], self.grow[0], self.grow[1], self.turns];
        if all.iter().any(|value| !value.is_finite()) || self.turns <= 0.0 {
            return Err(Error::refused("a helix needs a number of turns above 0 and finite sizes"));
        }
        if self.turns > 1e5 {
            return Err(Error::refused("a helix with more than 100000 turns"));
        }
        let [from, to] = self.grow;
        let mut lowest = self.radius.min(self.radius_at(self.end()));
        // The radius is lowest where it stops growing
        let turning = -from / (to - from) * self.end();
        if turning > 0.0 && turning < self.end() {
            lowest = lowest.min(self.radius_at(turning));
        }
        let largest = self.radius.max(self.radius_at(self.end()));
        if !(lowest >= -1e-12 * largest && largest > 0.0) {
            return Err(Error::refused("the radius of the helix falls below 0"));
        }
        Ok(self)
    }

    /// The angle at the end, in radians. The one at the start is 0.
    pub fn end(&self) -> f64 {
        TAU * self.turns
    }

    /// The height at the end, in millimetres.
    pub fn height(&self) -> f64 {
        self.height_at(self.end())
    }

    /// How far a value has grown at an angle, and its derivatives by the angle.
    fn grown(&self, [from, to]: [f64; 2], angle: f64) -> [f64; 3] {
        let bend = (to - from) / (TAU * self.end());
        [angle * (from / TAU + bend * angle * 0.5), from / TAU + bend * angle, bend]
    }

    /// The radius at an angle.
    pub fn radius_at(&self, angle: f64) -> f64 {
        self.radius + self.grown(self.grow, angle)[0]
    }

    /// The height at an angle.
    pub fn height_at(&self, angle: f64) -> f64 {
        self.grown(self.rise, angle)[0]
    }

    /// The point at an angle.
    pub fn point(&self, angle: f64) -> Vec3 {
        self.derivatives(angle)[0]
    }

    /// The point with its first three derivatives by the angle.
    pub fn derivatives(&self, angle: f64) -> [Vec3; 4] {
        let (sin, cos) = angle.sin_cos();
        let Frame { origin, x, y, z } = self.frame;
        let y = if self.left { -y } else { y };
        let (out, ahead) = (x * cos + y * sin, y * cos - x * sin);
        let ([grown, one, two], [height, climb, more]) = (self.grown(self.grow, angle), self.grown(self.rise, angle));
        let radius = self.radius + grown;
        [
            origin + out * radius + z * height,
            out * one + ahead * radius + z * climb,
            out * (two - radius) + ahead * (2.0 * one) + z * more,
            ahead * (3.0 * two - radius) - out * (3.0 * one),
        ]
    }

    /// The length between two angles, never below 0.
    pub fn length(&self, from: f64, to: f64) -> f64 {
        let ends = (from.min(to), from.max(to));
        if self.grow == [0.0; 2] && self.rise[0] == self.rise[1] {
            return self.radius.hypot(self.rise[0] / TAU) * (ends.1 - ends.0);
        }
        // One turn after the other, so that the integral sees every one of them
        let steps = ((ends.1 - ends.0) / TAU).ceil().max(1.0);
        let at = |i: f64| ends.0 + (ends.1 - ends.0) * i / steps;
        (0..steps as usize)
            .map(|i| integral(&|angle| self.derivatives(angle)[1].length(), at(i as f64), at(i as f64 + 1.0)))
            .sum()
    }

    /// The whole helix as a spline of degree 5 that lies within `limit` millimetres of it, and has its direction and its
    /// bend at every knot. The parameter is the angle. No spline is exactly a helix.
    pub fn segment(&self, limit: f64) -> Result<Segment> {
        self.checked()?;
        let steps = (self.end() / 1.6).ceil().max(1.0);
        let stops: Vec<f64> = (0..=steps as usize).map(|i| self.end() * i as f64 / steps).collect();
        let function = |angle: f64, _: bool| {
            let [point, one, two, _] = self.derivatives(angle);
            Ok([point, one, two])
        };
        let spline = follow(&function, &stops, limit)?;
        let (start, end) = spline.domain();
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    }
}
