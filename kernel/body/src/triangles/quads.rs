// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Four-sided pieces from pairs of triangles.

use super::net::{NONE, Net, before, next};
use super::wanted::size;
use num::Vec3;

/// A piece whose worst corner is worse than this stays two triangles: 1 is a right angle, 0 a straight line.
const LEAST: f64 = 0.35;

/// How good the corners of a four-sided piece are: the sine of the worst one, 0 or less when it is bent inwards.
pub(super) fn quality(corners: [Vec3; 4], up: Vec3) -> f64 {
    let mut worst: f64 = 1.0;
    for k in 0..4 {
        let (from, to) = (corners[k] - corners[(k + 3) % 4], corners[(k + 1) % 4] - corners[k]);
        let turn = from.cross(to).dot(up) / (size(from) * size(to)).max(f64::MIN_POSITIVE);
        worst = worst.min(turn);
    }
    worst
}

/// Pairs neighbouring triangles, the best pieces first, and then exchanges pairs so that fewer triangles are left alone.
/// The answer says for each triangle the side over which it is joined, or `NONE`.
pub(super) fn paired(net: &Net) -> Vec<u32> {
    let count = net.tiles.len();
    let mut good: Vec<(f64, u32)> = Vec::new();
    for side in 0..3 * count as u32 {
        let other = net.beyond(side);
        if net.is_there(side / 3) && other != NONE && other > side && other / 3 != side / 3 {
            let value = value(net, side);
            if value > LEAST {
                good.push((value, side));
            }
        }
    }
    good.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut joined = vec![NONE; count];
    for (_, side) in &good {
        let other = net.beyond(*side);
        let (a, b) = (*side as usize / 3, other as usize / 3);
        if joined[a] == NONE && joined[b] == NONE {
            (joined[a], joined[b]) = (*side, other);
        }
    }
    // A lonely triangle takes the partner of a neighbour, whose partner goes on searching, for a few steps
    let mut seen = vec![0u32; count];
    let mut turn = 0;
    for first in 0..count {
        if net.tiles[first].dots[0] == NONE || joined[first] != NONE {
            continue;
        }
        turn += 1;
        exchange(net, first, &mut joined, &mut seen, turn);
    }
    joined
}

fn value(net: &Net, side: u32) -> f64 {
    let other = net.beyond(side);
    let dots = [net.from(side), net.from(before(other)), net.from(next(side)), net.from(before(side))];
    let corners = dots.map(|dot| net.place(dot));
    let up = dots.iter().fold(Vec3::ZERO, |sum, dot| sum + net.dots[*dot as usize].normal);
    let long = size(up);
    if long < 1e-9 { 0.0 } else { quality(corners, up * (1.0 / long)) }
}

/// Looks for a chain of pairs that can be exchanged so that two lonely triangles find partners (Berge 1957), through at
/// most sixty triangles.
fn exchange(net: &Net, first: usize, joined: &mut [u32], seen: &mut [u32], turn: u32) {
    // Each entry: a triangle that is free when the way up to it is exchanged, the entry before it, and the side taken
    let mut way: Vec<(usize, usize, u32)> = vec![(first, usize::MAX, NONE)];
    seen[first] = turn;
    let mut at = 0;
    while at < way.len() && way.len() < 60 {
        let own = way[at].0;
        for k in 0..3 {
            let side = 3 * own as u32 + k;
            let other = net.beyond(side);
            if other == NONE || seen[other as usize / 3] == turn || value(net, side) <= LEAST {
                continue;
            }
            let there = other as usize / 3;
            seen[there] = turn;
            if joined[there] == NONE {
                // Found: exchange along the way back
                let (mut entry, mut side) = (at, side);
                loop {
                    let (own, from, taken) = way[entry];
                    let other = net.beyond(side);
                    joined[own] = side;
                    joined[other as usize / 3] = other;
                    if from == usize::MAX {
                        return;
                    }
                    (entry, side) = (from, taken);
                }
            }
            let partner = net.beyond(joined[there]) as usize / 3;
            if seen[partner] != turn {
                seen[partner] = turn;
                way.push((partner, at, side));
            }
        }
        at += 1;
    }
}
