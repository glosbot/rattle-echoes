// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Shoot a ray at a body.

mod ball_valve;
mod piston_scan;
mod solar_dish;

use crate::draw::{dots, line, wires};
use crate::{Example, Look, Stage};
use echoes_kernel::{
    Result, Vec3,
    curve::Segment,
    inspect::{Meet, Passes},
};

pub(super) const ABOUT: &str = "Sends a straight line into a body and lists every face that it meets, in order, on the \
    exact surfaces: how far away each place is, whether the line goes into the material there, comes out of it or only \
    touches, and where it runs along a face. The quick form gives the first place only, with the direction of the face, \
    so that a ray can be reflected there.";

pub(super) const EXAMPLES: &[Example] = &[ball_valve::EXAMPLE, piston_scan::EXAMPLE, solar_dish::EXAMPLE];

/// The length of the way inside the material.
fn inside(meets: &[Meet]) -> f64 {
    let mut from = None;
    let mut sum = 0.0;
    for meet in meets {
        match meet.passes {
            Passes::In => from = Some(meet.t),
            Passes::Out => sum += from.take().map_or(0.0, |from| meet.t - from),
            _ => {}
        }
    }
    sum
}

/// What rays look like: thin where they are free, thick where they are inside material, with a ball at every place.
#[derive(Default)]
struct Beams {
    free: Vec<Segment>,
    held: Vec<Segment>,
    enters: Vec<Vec3>,
    leaves: Vec<Vec3>,
    grazes: Vec<Vec3>,
}

impl Beams {
    /// One ray from `origin` with its places, drawn as far as `length`.
    fn add(&mut self, origin: Vec3, way: Vec3, length: f64, meets: &[Meet]) -> Result<()> {
        let unit = way / way.length();
        let at = |t: f64| origin + unit * t;
        let mut from = 0.0;
        let mut is_in = false;
        for meet in meets {
            let pieces = if is_in { &mut self.held } else { &mut self.free };
            if meet.t - from > 0.01 {
                pieces.push(line(at(from), at(meet.t))?);
            }
            from = meet.t;
            match meet.passes {
                Passes::In => (is_in, _) = (true, self.enters.push(meet.point)),
                Passes::Out => (is_in, _) = (false, self.leaves.push(meet.point)),
                _ => self.grazes.push(meet.point),
            }
            // A way along a face is drawn thick, with a ball at its end too.
            if let Some(until) = meet.until {
                self.held.push(line(at(meet.t), at(until))?);
                self.grazes.push(at(until));
                from = until;
            }
        }
        if length - from > 0.01 {
            (if is_in { &mut self.held } else { &mut self.free }).push(line(at(from), at(length))?);
        }
        Ok(())
    }

    /// Shows everything, with wires `thin` thick.
    fn show(self, stage: &mut Stage, thin: f64) -> Result<()> {
        if !self.free.is_empty() {
            let free = wires(&mut stage.shapes, &self.free, thin)?;
            stage.mark("Rays", free)?;
        }
        if !self.held.is_empty() {
            let held = wires(&mut stage.shapes, &self.held, 2.4 * thin)?;
            stage.show("Ways in the material", Look::Yellow, held)?;
        }
        let balls = [
            ("Where a ray goes in", Look::Green, self.enters),
            ("Where a ray comes out", Look::Red, self.leaves),
            ("Where a ray only touches", Look::White, self.grazes),
        ];
        for (name, look, places) in balls {
            if !places.is_empty() {
                let balls = dots(&mut stage.shapes, &places, 3.4 * thin)?;
                stage.show(name, look, balls)?;
            }
        }
        Ok(())
    }
}
