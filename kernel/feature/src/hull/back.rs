// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divides strips where the place on a circle turns back.
//!
//! A plane that rolls over a circle and something else may go along the circle for a while and then come back. The piece of
//! the circle that it goes over twice is an edge between two parts of the strip, and it ends where the place turns. There
//! the strip is divided, so that each part goes along its circles one way.

use super::carrier::Round;
use super::envelope::{Envelope, PLACE, between};
use super::roll::Strip;
use super::strip::turns;
use num::Vec3;

/// A way back shorter than this, in millimetres, is none.
const LEAST: f64 = 1e-3 * PLACE;

/// The parts of a strip, in its order.
pub(super) fn parts(envelope: &Envelope, strip: &Strip) -> Vec<Strip> {
    let rounds = strip.pair.map(|i| envelope.carriers[i].round().filter(|round| round.tube == 0.0));
    let mut parts = vec![strip.clone()];
    for (side, round) in rounds.iter().enumerate() {
        let Some(round) = round else { continue };
        if let [whole] = &parts[..]
            && whole.closed
            && let Some(opened) = opened(envelope, whole, side, round)
        {
            parts = vec![opened];
        }
        parts = parts.iter().flat_map(|part| divided(envelope, part, side, round)).collect();
    }
    parts
}

/// A closed strip that begins and ends where it turns back.
fn opened(envelope: &Envelope, strip: &Strip, side: usize, round: &Round) -> Option<Strip> {
    // Twice around, so that a turn at the beginning is found too
    let mut path = strip.path.clone();
    path.extend_from_slice(&strip.path[1..]);
    let twice = Strip { path, ..strip.clone() };
    let count = strip.path.len() - 1;
    let (at, n) = first_turn(envelope, &twice, side, round)?;
    let mut path = vec![n];
    path.extend((at..at + count).map(|i| twice.path[i]).filter(|p| (*p - n).length() > 1e-9));
    path.push(n);
    let places = strip.pair.map(|i| envelope.carriers[i].place(n));
    Some(Strip { pair: strip.pair, path, first: places, last: places, closed: false })
}

fn divided(envelope: &Envelope, strip: &Strip, side: usize, round: &Round) -> Vec<Strip> {
    let mut found = Vec::new();
    let mut rest = strip.clone();
    // Each part begins where the last one ended, and one that is closed was opened before
    while !rest.closed
        && let Some((at, n)) = first_turn(envelope, &rest, side, round)
    {
        let places = strip.pair.map(|i| envelope.carriers[i].place(n));
        let far = |p: &Vec3| (*p - n).length() > 1e-9;
        let mut before: Vec<Vec3> = rest.path[..at].iter().copied().filter(far).collect();
        let mut after = vec![n];
        after.extend(rest.path[at..].iter().copied().filter(far));
        if before.is_empty() || after.len() < 2 {
            break;
        }
        before.push(n);
        found.push(Strip { pair: rest.pair, path: before, first: rest.first, last: places, closed: false });
        rest = Strip { pair: rest.pair, path: after, first: places, last: rest.last, closed: false };
    }
    found.push(rest);
    found
}

/// The first normal at which the place on the circle turns back, and the number of the first one of the path behind it.
fn first_turn(envelope: &Envelope, strip: &Strip, side: usize, round: &Round) -> Option<(usize, Vec3)> {
    let turns = turns(round, strip, side);
    let least = LEAST / round.largest();
    let (mut low, mut high) = (0, 0);
    for i in 1..turns.len() {
        // The farthest place so far to both sides, and a way back from it that counts. Beyond a way back at the very
        // beginning nothing is left to divide
        for (best, sign) in [(&mut high, 1.0), (&mut low, -1.0)] {
            if sign * (turns[i] - turns[*best]) >= 0.0 {
                *best = i;
            }
        }
        let back = [(high, 1.0), (low, -1.0)].into_iter().find(|(best, sign)| {
            *best < i && sign * (turns[*best] - turns[i]) > least && sign * (turns[*best] - turns[0]) > least
        });
        if let Some((best, sign)) = back {
            return turn(envelope, strip, round, best, sign);
        }
    }
    None
}

/// The normal beside number `at` of the path at which the place on the circle is farthest to one side.
fn turn(envelope: &Envelope, strip: &Strip, round: &Round, at: usize, sign: f64) -> Option<(usize, Vec3)> {
    let middle = strip.path[at];
    let (from, to) = (strip.path[at.checked_sub(1)?], *strip.path.get(at + 1)?);
    let known = round.angle(middle);
    let normal = |share: f64| {
        let guess = if share < 0.0 { middle + (from - middle) * -share } else { middle + (to - middle) * share };
        envelope.level(guess.unit()?, strip.pair)
    };
    let far = |share: f64| normal(share).map_or(f64::NEG_INFINITY, |n| sign * between(known, round.angle(n)));
    let (mut low, mut high) = (-1.0_f64, 1.0_f64);
    while high - low > 1e-9 {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if far(one) < far(two) { low = one } else { high = two }
    }
    let share = (low + high) / 2.0;
    Some((if share < 0.0 { at } else { at + 1 }, normal(share)?))
}
