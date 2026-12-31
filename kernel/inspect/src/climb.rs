// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a place on a face to the best place near it.

use crate::{Reading, Spot, Subject};
use num::{Error, Result};
use std::f64::consts::TAU;

/// Where a search goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    /// To smaller values.
    Least,
    /// To larger ones.
    Most,
}

/// So many directions are tried around a place: along a border at least one of them stays on the face and leads on.
const WAYS: usize = 16;
/// The search ends when its steps are this small, in millimetres.
const FINE: f64 = 1e-6;
/// A value that is better by a smaller part than this is not better.
const NOISE: f64 = 1e-9;
/// So many steps at the most.
const STEPS: usize = 400;

impl Subject<'_> {
    /// Walks over the face from a place to one with the smallest or the largest value near it, with steps that begin with
    /// `step` millimetres and end at a millionth. It stays on the face. A place without a value is not entered; `None`
    /// when the first one has none.
    ///
    /// It finds the best place of the neighbourhood, not of the face: begin in the best places of a [`Map`](crate::Map).
    /// A `Limit` when 400 steps do not lead there.
    pub fn climb(
        &self,
        from: &Spot,
        step: f64,
        toward: Toward,
        value: impl Fn(&Spot) -> Result<Option<f64>>,
    ) -> Result<Option<Reading>> {
        let sign = if toward == Toward::Least { 1.0 } else { -1.0 };
        let Some(first) = value(from)? else { return Ok(None) };
        let mut best = Reading { spot: *from, value: first };
        let mut step = step;
        // Less than this is the noise of the last digits: it would lead on and on along an edge. With small steps the
        // gain is small too, so there it is less.
        let noise = NOISE * first.abs();
        for _ in 0..STEPS {
            if !(step > FINE) {
                return Ok(Some(best));
            }
            let normal = best.spot.normal;
            let Some(frame) = geom::Frame::around(best.spot.point, normal) else { return Ok(Some(best)) };
            let mut next = best;
            for way in 0..WAYS {
                let (sin, cos) = (TAU * way as f64 / WAYS as f64).sin_cos();
                let there = best.spot.point + (frame.x * cos + frame.y * sin) * step;
                let ground = self.ground(best.spot.face)?;
                let foot = ground.nearest(there);
                let point = ground.surface.point(foot.u, foot.v);
                // Around a small rounding a long step ends far from where it was meant to go.
                let Some(normal) = ground.out(foot.u, foot.v).filter(|_| (point - there).length() <= step) else {
                    continue;
                };
                if !self.holds_place(best.spot.face, point)? {
                    continue;
                }
                let spot = Spot { u: foot.u, v: foot.v, point, normal, ..best.spot };
                if let Some(value) = value(&spot)?
                    && sign * value < sign * next.value
                {
                    next = Reading { spot, value };
                }
            }
            if sign * (best.value - next.value) <= noise.min(1e-6 * step) {
                step *= 0.5;
            } else {
                best = next;
            }
        }
        Err(Error::limit("the way to the best place takes too many steps, begin nearer to it or with a larger step"))
    }
}
