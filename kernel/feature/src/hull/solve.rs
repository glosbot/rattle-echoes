// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rolls until nothing sticks out, and until everything that the hull rests on is there.

use super::carrier::{Carrier, Shape};
use super::envelope::{Envelope, turned};
use super::facet::Side;
use super::read::Read;
use super::roll::{Rolled, roll};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// How often it is tried again with a part of a ball in place of the whole one, or with more directions.
const TRIES: usize = 40;
/// A place this far beside the body that it should lie on, in millimetres, is not on it. Facets lie up to 0.002 mm beside
/// their surface.
const BESIDE: f64 = 0.005;
/// Angles, in radians, by which a place may lie past the end of its part.
const PAST: f64 = 1e-6;
/// What sticks out by less than this, in millimetres, does not.
const OUT: f64 = 1e-7;

/// What a hull rests on, with its flat sides and strips.
pub(super) struct Solved {
    pub envelope: Envelope,
    pub rolled: Rolled,
    /// The carriers that the hull touches.
    pub used: BTreeSet<usize>,
    /// From the place of the envelope to that of the bodies.
    pub origin: Vec3,
}

/// The hull of everything that was read.
pub(super) fn solve(read: &Read) -> Result<Solved> {
    let mut carriers = read.carriers.clone();
    let origin = middle(&carriers)?;
    carriers.iter_mut().for_each(|carrier| carrier.shift(-origin));
    let mut envelope = Envelope { carriers, live: Vec::new() };
    let mut seeds: Vec<Vec3> = Vec::new();
    for _ in 0..TRIES {
        envelope.choose()?;
        let rolled = match roll(&envelope, &seeds) {
            Ok(rolled) => rolled,
            // Whole circles that cross each other may stop the plane where the parts do not
            Err(error) => {
                let part = |carrier: &&mut Carrier| !carrier.limited && carrier.is_part();
                let parts: Vec<&mut Carrier> = envelope.carriers.iter_mut().filter(part).collect();
                if parts.is_empty() {
                    return Err(error);
                }
                parts.into_iter().for_each(|carrier| carrier.limited = true);
                continue;
            }
        };
        let looks = grid();
        let mut used: BTreeSet<usize> = rolled.strips.iter().flat_map(|strip| strip.pair).collect();
        for n in &looks {
            used.insert(envelope.winner(*n)?.0);
        }
        used.extend(
            rolled
                .facets
                .iter()
                .flat_map(|facet| &facet.sides)
                .filter_map(|side| if let Side::Arc { carrier, .. } = side { Some(*carrier) } else { None }),
        );
        let strays = strays(read, &envelope, &rolled, &looks, origin)?;
        if !strays.is_empty() {
            for stray in strays {
                let carrier = &mut envelope.carriers[stray];
                if carrier.limited || !carrier.is_part() {
                    let p = carrier.centre() + origin;
                    let text = format!(
                        "a hull of a part of a ball or a ring whose border is no circle, around {:.3} {:.3} {:.3},",
                        p.x, p.y, p.z
                    );
                    return Err(Error::missing(&text, "feature"));
                }
                carrier.limited = true;
            }
            continue;
        }
        let more: Vec<Vec3> =
            envelope.live.iter().filter(|i| !used.contains(i)).filter_map(|i| out(&envelope, *i, &used)).collect();
        if more.is_empty() {
            return Ok(Solved { envelope, rolled, used, origin });
        }
        seeds.extend(more);
    }
    Err(Error::limit("a hull with more small places that stick out than 40 looks can find"))
}

/// The middle of everything. Refuses nothing at all and numbers that nobody can compute with.
fn middle(carriers: &[Carrier]) -> Result<Vec3> {
    if carriers.is_empty() {
        return Err(Error::refused("a hull of nothing"));
    }
    let reach = |way: Vec3| carriers.iter().map(|carrier| carrier.reach(way)).fold(f64::NEG_INFINITY, f64::max);
    let ends = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| [reach(way), -reach(-way)]);
    crate::checks::sized("a hull", &ends.concat())?;
    let [x, y, z] = ends.map(|[high, low]| (high + low) / 2.0);
    Ok(Vec3::new(x, y, z))
}

/// Directions all around, about 5 degrees apart.
fn grid() -> Vec<Vec3> {
    let mut found = vec![Vec3::Z, -Vec3::Z];
    for j in 1..36 {
        let (out, up) = (std::f64::consts::PI * f64::from(j) / 36.0).sin_cos();
        let count = (72.0 * out).ceil().max(4.0) as u32;
        for i in 0..count {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / f64::from(count)).sin_cos();
            found.push(Vec3::new(out * cos, out * sin, up));
        }
    }
    found
}

/// The whole balls and circles that the hull touches where the body has no part of them.
fn strays(read: &Read, envelope: &Envelope, rolled: &Rolled, looks: &[Vec3], origin: Vec3) -> Result<BTreeSet<usize>> {
    let mut found = BTreeSet::new();
    let mut look = |i: usize, n: Vec3| {
        let carrier = &envelope.carriers[i];
        if found.contains(&i)
            || matches!(carrier.shape, Shape::Point(_))
            || carrier.round().is_some_and(|round| round.is_flat_on(n))
        {
            return;
        }
        let apart =
            || read.vague[i].is_some_and(|tree| read.trees[tree].nearest(carrier.place(n) + origin).distance > BESIDE);
        if !carrier.has_within(n, PAST) || apart() {
            found.insert(i);
        }
    };
    for n in looks {
        look(envelope.winner(*n)?.0, *n);
    }
    for strip in &rolled.strips {
        for n in &strip.path[1..strip.path.len() - 1] {
            strip.pair.iter().for_each(|i| look(*i, *n));
        }
    }
    for side in rolled.facets.iter().flat_map(|facet| &facet.sides) {
        if let Side::Arc { carrier, from, to } = *side
            && let Some(round) = envelope.carriers[carrier].round()
            && (0..=16).any(|i| !round.has_angle(from + (to - from) * f64::from(i) / 16.0, PAST))
        {
            found.insert(carrier);
        }
    }
    Ok(found)
}

/// The direction in which a carrier sticks out of what the others make, if it does: uphill from the best of a few.
fn out(envelope: &Envelope, k: usize, used: &BTreeSet<usize>) -> Option<Vec3> {
    let carrier = &envelope.carriers[k];
    let most = |n: Vec3| {
        let reach = |i: &usize| (envelope.carriers[*i].reach(n), *i);
        let holding = used.iter().filter(|i| envelope.carriers[**i].holds(n));
        holding.map(reach).max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let over = |n: Vec3| {
        if carrier.holds(n) { carrier.reach(n) - most(n).map_or(0.0, |(reach, _)| reach) } else { f64::NEG_INFINITY }
    };
    let mut n = grid().into_iter().step_by(7).max_by(|a, b| over(*a).total_cmp(&over(*b)))?;
    let (mut best, mut step) = (over(n), 0.1);
    while step > 1e-7 && best < 100.0 * OUT {
        let way = most(n).map(|(_, i)| carrier.place(n) - envelope.carriers[i].place(n));
        let next = way.and_then(|way| (way - n * way.dot(n)).unit()).map(|way| turned(n, way, step));
        match next.map(|next| (over(next), next)) {
            Some((higher, next)) if higher > best => (best, n) = (higher, next),
            _ => step /= 2.0,
        }
    }
    (best > OUT).then_some(n)
}
