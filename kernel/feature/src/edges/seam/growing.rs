// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way of a ball whose radius changes along the edges.
//!
//! It goes by the length walked on the edges, not by that of its centre: where the ball grows, the centre also moves
//! away from the edge.

use super::super::site::Sight;
use super::super::{SAME, missing};
use super::ball::{Place, Side, settle};
use super::law::Law;
use super::roll::{FAR, JUMP, Stop, Touch, Way};
use body::Topology;
use num::{Error, Result, Vec3};

/// A chain on which each edge has one radius where it begins and another one where it ends, in the order of the chain.
/// Between them the radius grows evenly.
pub(in super::super) struct Grown {
    pub edges: Vec<u32>,
    pub radii: Vec<[f64; 2]>,
}

/// The edges of each changing radius, with the law of that radius.
pub(super) type Laws = Vec<(Vec<u32>, Law)>;

/// What the ball does not get around.
pub(super) fn narrow() -> Error {
    missing("a rounding whose radius changes around a bend with less room than its ball")
}

/// A chain with a changing radius stands alone: no other rounding may meet it.
pub(super) fn alone(topology: &Topology, edges: &[(u32, f64)], laws: &Laws) -> Result<()> {
    let ends = |edge: u32| topology.edges[edge as usize].corners.into_iter().flatten();
    for (own, _) in laws {
        let corners: Vec<u32> = own.iter().flat_map(|edge| ends(*edge)).collect();
        let others = edges.iter().filter(|(edge, _)| !own.contains(edge));
        if others.into_iter().flat_map(|(edge, _)| ends(*edge)).any(|corner| corners.contains(&corner)) {
            return Err(missing("a rounding whose radius changes and that meets another one"));
        }
    }
    Ok(())
}

impl Way<'_, '_> {
    /// How far ahead of a ball another one lies, in the direction of the way. None where it lies elsewhere.
    pub fn ahead(&self, here: &Place, place: &Place, along: Vec3, step: f64) -> Option<f64> {
        /// Two balls at almost the same length are not farther apart than so many steps, unless they lie elsewhere.
        const APART: f64 = 8.0;
        let way = place.centre - here.centre;
        let Some(law) = &self.ring.law else {
            let part = way.dot(along);
            return ((way - along * part).length() < 0.5 * step).then_some(part);
        };
        let part = law.between(here.at, place.at) * law.sign(here.at, along)?;
        (way.length() < APART * step).then_some(part)
    }

    /// The ball at a part of the way from one place to another.
    pub fn between(&self, sides: &mut [Side; 2], [from, to]: [&Place; 2], part: f64) -> Option<Place> {
        let way = to.centre - from.centre;
        let guess = from.centre + way * part;
        match &self.ring.law {
            Some(law) => law.ball(sides, guess, from.at + law.between(from.at, to.at) * part, self.ring.sign()),
            None => settle(sides, guess, guess, way.unit()?, self.ring.sign() * self.ring.radius),
        }
    }

    /// The ball after a step on the edges. It is a shorter one where the centre moves much faster than that.
    pub fn grown(&self, law: &Law, sides: &mut [Side; 2], here: &Place, step: Vec3) -> Option<Place> {
        const HALVES: i32 = 10;
        let (length, sign) = (step.length(), law.sign(here.at, step)?);
        (0..HALVES).find_map(|half| {
            let part = 0.5f64.powi(half);
            for (side, touch) in sides.iter_mut().zip(here.touch) {
                side.look(touch);
            }
            let next = law.ball(sides, here.centre + step * part, here.at + sign * length * part, self.ring.sign())?;
            ((next.centre - here.centre).length() < FAR * length).then_some(next)
        })
    }

    /// Why there is no ball behind this place.
    pub fn lost(&self, law: &Law, here: &Place) -> Error {
        let step = self.ring.radius;
        let least = [-step, 0.0, step].map(|step| law.radius(here.at + step)).into_iter().fold(f64::INFINITY, f64::min);
        if least <= SAME {
            return Error::refused(format!("a rounding with a radius of {least} mm"));
        }
        missing("a rounding whose ball loses the faces beside its edges, as in a bend with less room than the ball")
    }

    /// Does the ball roll on evenly from one place to the next? The places that it touches on faces have to go forward,
    /// and they must not jump: in a bend that is narrower than the ball they go from one wall to the other.
    pub fn steady(&self, law: &Law, touches: [Touch; 2], places: &[Place]) -> Result<()> {
        let [.., before, from, to] = places else { return Ok(()) };
        for side in 0..2 {
            let Touch::Face(_) = touches[side] else { continue };
            for [one, other] in [[before, from], [from, to]] {
                let (_, along) = law.at(one.at).ok_or_else(narrow)?;
                let forward = law.between(one.at, other.at).signum();
                if (other.touch[side] - one.touch[side]).dot(along) * forward <= 0.0 {
                    return Err(narrow());
                }
            }
            if self.jumps(touches[side], side, places) {
                self.unbroken(touches, side, [*from, *to])?;
                self.unbroken(touches, side, [*before, *from])?;
            }
        }
        Ok(())
    }

    /// Halves a step again and again where the place that the ball touches moves most.
    fn unbroken(&self, touches: [Touch; 2], side: usize, [mut from, mut to]: [Place; 2]) -> Result<()> {
        let mut sides = self.beside(touches, &from);
        for _ in 0..60 {
            let moved = |one: &Place, other: &Place| (one.touch[side] - other.touch[side]).length();
            if moved(&from, &to) < JUMP {
                return Ok(());
            }
            let middle = self.between(&mut sides, [&from, &to], 0.5).ok_or_else(narrow)?;
            if moved(&from, &middle) > moved(&middle, &to) { to = middle } else { from = middle }
        }
        Err(narrow())
    }

    /// The ball that touches a face at a place with this way out, and how far outside of the body its centre lies.
    pub fn resting(&self, touch: Vec3, out: Vec3) -> Option<(f64, f64)> {
        let sign = self.ring.sign();
        let Some(law) = &self.ring.law else { return Some((0.0, sign * self.ring.radius)) };
        let at = law.resting(touch, out, sign)?;
        let radius = law.radius(at);
        (radius > 0.0).then_some((at, sign * radius))
    }

    /// A ball that grows may become too large for a face. Then it comes to an edge that runs along with the chain, and
    /// not to one across it.
    pub fn fits_beside(&self, stop: &Stop, along: Vec3) -> Result<()> {
        if self.ring.law.is_none() {
            return Ok(());
        }
        let sight = Sight::new(self.shapes, self.topology, stop.edge, stop.at)?;
        let beside = sight.out.iter().all(|out| out.dot(along).abs() < 1e-3);
        if beside { Err(self.wider(stop)) } else { Ok(()) }
    }

    /// The error for a ball that does not get past an edge that runs along with the chain.
    pub fn wider(&self, stop: &Stop) -> Error {
        let radius = stop.place.radius;
        if self.ring.law.is_some() {
            return Error::refused(format!(
                "a ball with a radius of {radius} mm is too large for a face beside its edges"
            ));
        }
        missing("a rounding that ends at a face across its edges")
    }
}
