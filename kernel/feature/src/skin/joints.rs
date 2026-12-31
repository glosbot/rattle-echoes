// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What belongs together where the pieces of the outlines do not simply follow each other: outlines with different
//! numbers of corners, corners joined by hand, and an edge as an end.
//!
//! Between outlines with different numbers of corners every corner keeps a line of its own: the outline with the most
//! corners leads, each corner of another one goes to one of the leader's, in their order and so that all lines together
//! are shortest, and the lines that are left end on the sides between them, as far along as in the leader. That is a
//! choice; what Fusion 360 does there is not known.

use super::matching::Faced;
use super::pins::{NEAR, crossed};
use super::ring::{Ring, Side};
use super::start;
use num::{Error, Result, Vec3};

/// Heights along an edge that differ by less than this part of the whole are one.
const LEVEL: f64 = 1e-7;

/// The lengths at which corners lie; an open outline begins with one.
fn corners(ring: &Ring) -> Vec<f64> {
    let first = if ring.closed { Vec::new() } else { vec![0.0] };
    first.into_iter().chain(ring.corners().into_iter().map(|piece| ring.pieces[piece].from)).collect()
}

/// For each section the lengths at which its strips begin, and the end behind them.
pub(super) fn uneven(sections: &[&Faced], number: usize) -> Result<Vec<Vec<f64>>> {
    let ring = |i: usize| &sections[i].rings[number];
    let corners: Vec<Vec<f64>> = (0..sections.len()).map(|i| corners(ring(i))).collect();
    let most = corners.iter().map(Vec::len).max().unwrap_or(0);
    let leader = corners.iter().rposition(|corners| corners.len() == most).unwrap_or(0);
    let first = if most == 0 { vec![0.0] } else { corners[leader].clone() };
    let count = first.len();
    let whole = |mut starts: Vec<f64>, i: usize| {
        starts.push(if ring(i).closed { starts[0] + ring(i).length } else { ring(i).length });
        starts
    };
    let leading = whole(first, leader);
    // How far along the leader each joint lies behind the first, twice around
    let shares: Vec<f64> = (0..=2 * count)
        .map(|k| {
            let (around, k) = (k / count, k % count);
            around as f64 + (leading[k] - leading[0]) / ring(leader).length
        })
        .collect();
    let mut result = vec![Vec::new(); sections.len()];
    if !ring(0).closed {
        for (i, corners) in corners.iter().enumerate() {
            let length = ring(i).length;
            let cost = |joint: usize, place: f64| (place / length - shares[joint]).powi(2);
            result[i] = whole(fit(corners, length, &shares[..=count], &cost).1, i);
        }
        return Ok(result);
    }
    let spokes = |i: usize, starts: &[f64]| -> Vec<Vec3> {
        starts[..count].iter().map(|&at| ring(i).place_at(at, Side::Ahead).0 - sections[i].middles[number]).collect()
    };
    let follow = |i: usize, from: usize, there: &[f64]| -> Vec<f64> {
        if corners[i].is_empty() {
            let length = ring(i).length;
            let parts: Vec<f64> = shares[..=count].windows(2).map(|share| share[1] - share[0]).collect();
            let mut before = start::spokes(ring(from), sections[from].middles[number], there, &parts);
            before.iter_mut().for_each(|spoke| spoke.out = sections[from].carry(sections[i], spoke.out));
            let (first, _) = start::least_twist(&before, ring(i), sections[i].middles[number], sections[i].normal);
            return whole(shares[..count].iter().map(|share| first + share * length).collect(), i);
        }
        let before = spokes(from, there);
        let carried: Vec<Vec3> = before.iter().map(|v| sections[from].carry(sections[i], *v)).collect();
        let (own, length, middle) = (&corners[i], ring(i).length, sections[i].middles[number]);
        let mut best = (f64::INFINITY, Vec::new());
        for turn in 0..count {
            let behind: Vec<f64> = shares[turn..=turn + count].iter().map(|share| share - shares[turn]).collect();
            let cost = |joint: usize, place: f64| {
                let off = ring(i).place_at(place, Side::Ahead).0 - middle - carried[(joint + turn) % count];
                off.dot(off)
            };
            let (cost, places) = fit(own, own[0] + length, &behind, &cost);
            if cost < best.0 * (1.0 - 1e-6) || best.1.is_empty() {
                let at = |k: usize| if k < turn { places[k + count - turn] - length } else { places[k - turn] };
                best = (cost, (0..count).map(at).collect());
            }
        }
        whole(best.1, i)
    };
    result[leader] = leading;
    for i in (0..leader).rev() {
        result[i] = follow(i, i + 1, &result[i + 1]);
    }
    for i in leader + 1..sections.len() {
        result[i] = follow(i, i - 1, &result[i - 1]);
    }
    Ok(result)
}

/// The places of all joints on an outline with fewer corners. The first corner takes the first joint, every other one a
/// later joint than the corner before, and the joints between two corners are spread as `shares` says; those are the
/// places of the joints from 0 to 1, with the end behind them. Of all ways the one for which the sum of `cost` is
/// smallest: what it costs to have a joint at a place.
fn fit(corners: &[f64], end: f64, shares: &[f64], cost: &dyn Fn(usize, f64) -> f64) -> (f64, Vec<f64>) {
    let (joints, count) = (shares.len() - 1, corners.len());
    let free = joints - count;
    let place = |corner: usize| if corner < count { corners[corner] } else { end };
    let spread = |corner: usize, from: usize, to: usize, joint: usize| {
        let (low, high) = (place(corner), place(corner + 1));
        low + (high - low) * (shares[joint] - shares[from]) / (shares[to] - shares[from])
    };
    // For each corner and each number of joints that were passed over before it: the cost, and that number one corner
    // earlier
    let mut table = vec![vec![(f64::INFINITY, 0); free + 1]; count + 1];
    table[0][0].0 = cost(0, corners[0]);
    for corner in 0..count {
        for passed in 0..=free {
            let so_far = table[corner][passed].0;
            if so_far == f64::INFINITY || (corner + 1 == count && free < passed) {
                continue;
            }
            for next in passed..=free {
                if corner + 1 == count && next != free {
                    continue;
                }
                let (from, to) = (corner + passed, corner + 1 + next);
                let between: f64 = (from + 1..to).map(|k| cost(k, spread(corner, from, to, k))).sum();
                let own = if corner + 1 < count { cost(to, place(corner + 1)) } else { 0.0 };
                let sum = so_far + between + own;
                if sum < table[corner + 1][next].0 {
                    table[corner + 1][next] = (sum, passed);
                }
            }
        }
    }
    let mut takes = vec![0; count + 1];
    let mut passed = free;
    for corner in (0..=count).rev() {
        takes[corner] = corner + passed;
        passed = table[corner][passed].1;
    }
    let mut places = Vec::new();
    for corner in 0..count {
        let (from, to) = (takes[corner], takes[corner + 1]);
        places.push(corners[corner]);
        places.extend((from + 1..to).map(|k| spread(corner, from, to, k)));
    }
    (table[count][free].0, places)
}

/// The same with lines that the caller gives. `touches` are the lengths at which each of them touches each outline,
/// `edges` says which outlines are an edge that is walked twice.
pub(super) fn by_hand(rings: &[&Ring], touches: &[Vec<f64>], edges: &[bool]) -> Result<Vec<Vec<f64>>> {
    let closed = rings[0].closed;
    let full = |i: usize| rings[i].length;
    // Their order, from the sections in which they are apart
    let behind = |line: usize, i: usize| {
        let off = touches[line][i] - if closed { touches[0][i] } else { 0.0 };
        if closed { off.rem_euclid(full(i)) / full(i) } else { off / full(i) }
    };
    let plain: Vec<usize> = (0..rings.len()).filter(|&i| !edges[i]).collect();
    let is_near = |share: f64, i: usize| closed && share.min(1.0 - share) * full(i) <= NEAR;
    let mean = |line: usize| {
        let apart = plain.iter().map(|&i| (behind(line, i), i)).filter(|&(share, i)| !is_near(share, i));
        let (sum, count) = apart.fold((0.0, 0.0), |(sum, count), (share, _)| (sum + share, count + 1.0));
        if count > 0.0 { sum / count } else { 0.0 }
    };
    let mut order: Vec<(f64, usize)> = (0..touches.len()).map(|line| (mean(line), line)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    if order.windows(2).any(|pair| pair[1].0 - pair[0].0 <= 1e-9) {
        return Err(Error::refused("two joining lines are the same"));
    }
    let mut result = Vec::new();
    for i in 0..rings.len() {
        let mut starts = Vec::new();
        if edges[i] {
            starts = doubled(&order.iter().map(|&(_, line)| touches[line][i]).collect::<Vec<f64>>(), full(i))?;
        } else {
            let first = if closed { touches[order[0].1][i] } else { 0.0 };
            for &(mean, line) in &order {
                let mut share = behind(line, i);
                // Where a line meets the first one, it does so from the side on which it lies elsewhere
                if is_near(share, i) {
                    share = if mean > 0.5 { 1.0 } else { 0.0 };
                }
                starts.push(first + share * full(i));
            }
        }
        for k in 1..starts.len() {
            if starts[k] < starts[k - 1] - NEAR {
                return Err(crossed("joining lines"));
            }
            if starts[k] <= starts[k - 1] + NEAR {
                starts[k] = starts[k - 1];
            }
        }
        if closed {
            starts.push(starts[0] + full(i));
        } else {
            if starts[0] > NEAR {
                starts.insert(0, 0.0);
            }
            if starts[starts.len() - 1] < full(i) - NEAR {
                starts.push(full(i));
            }
            let last = starts.len() - 1;
            (starts[0], starts[last]) = (0.0, full(i));
        }
        result.push(starts);
    }
    if result.iter().any(|starts| starts.len() != result[0].len()) {
        return Err(Error::refused("a joining line runs from the end of an open outline to its inside"));
    }
    with_corners(rings, result)
}

/// Places on an edge that is walked there and back, for joints that go around once: from its one end to the other
/// and back again.
fn doubled(touches: &[f64], length: f64) -> Result<Vec<f64>> {
    let half = length / 2.0;
    // Each touch is known on either half; here it is its distance from the start of the edge
    let heights: Vec<f64> = touches.iter().map(|&touch| touch.min(length - touch) / half).collect();
    let is_end = |end: f64| heights.iter().any(|height| (height - end).abs() * half <= NEAR);
    if !is_end(0.0) || !is_end(1.0) {
        return Err(Error::refused("lines that join an edge by hand have to lead to both of its ends"));
    }
    there_and_back(&heights, length, NEAR / half)
}

/// The same for heights from 0 to 1. Joints within `tie` of an end are at that end.
fn there_and_back(heights: &[f64], length: f64, tie: f64) -> Result<Vec<f64>> {
    let count = heights.len();
    let is_low = |k: usize| heights[k % count] <= tie;
    let first = (0..count).find(|&k| is_low(k) && !is_low(k + 1));
    let first = first.ok_or_else(|| Error::refused("an edge needs a line to each of its ends"))?;
    let half = length / 2.0;
    let mut places = vec![0.0; count];
    let (mut height, mut back) = (0.0_f64, false);
    for k in first..first + count {
        let own = heights[k % count];
        if !back {
            height = height.max(own);
            if own >= 1.0 - tie {
                (height, back) = (1.0, true);
            }
        } else {
            height = height.min(if own <= tie { 0.0 } else { own });
        }
        // What lies before the first joint belongs to the round before
        let place = if back { length - height * half } else { height * half };
        places[k % count] = if k >= count { place - length } else { place };
    }
    if !back {
        return Err(Error::refused("an edge needs a line to each of its ends"));
    }
    Ok(places)
}

/// Between two lines the corners that are left are joined in their order.
fn with_corners(rings: &[&Ring], lines: Vec<Vec<f64>>) -> Result<Vec<Vec<f64>>> {
    let mut result: Vec<Vec<f64>> = vec![Vec::new(); rings.len()];
    for k in 0..lines[0].len() - 1 {
        // The corners of each section between the lines, as parts of the way
        let inner = |i: usize| -> Vec<f64> {
            let (from, to) = (lines[i][k], lines[i][k + 1]);
            let ring = rings[i];
            let mut found: Vec<f64> = Vec::new();
            for corner in ring.corners() {
                let mut place = ring.pieces[corner].from;
                if ring.closed {
                    place = from + (place - from).rem_euclid(ring.length);
                }
                if place > from + NEAR && place < to - NEAR {
                    found.push((place - from) / (to - from));
                }
            }
            found.sort_by(f64::total_cmp);
            found
        };
        let inner: Vec<Vec<f64>> = (0..rings.len()).map(inner).collect();
        let most = inner.iter().map(Vec::len).max().unwrap_or(0);
        let full: Vec<&Vec<f64>> = inner.iter().filter(|corners| corners.len() == most).collect();
        let mut shares = vec![0.0];
        shares.extend((0..most).map(|n| full.iter().map(|corners| corners[n]).sum::<f64>() / full.len() as f64));
        shares.push(1.0);
        for (i, own) in inner.iter().enumerate() {
            let (from, to) = (lines[i][k], lines[i][k + 1]);
            let corners: Vec<f64> = [0.0].into_iter().chain(own.iter().copied()).collect();
            let places = fit(&corners, 1.0, &shares, &|joint, place| (place - shares[joint]).powi(2)).1;
            result[i].extend(places.iter().map(|place| from + (to - from) * place));
        }
    }
    for (all, lines) in result.iter_mut().zip(&lines) {
        all.push(lines[lines.len() - 1]);
    }
    Ok(result)
}

/// Adds the places on the edges in which a skin begins or ends. `rings` and `starts` are those of the other sections.
/// The part of the outline that lies farthest to one end of the edge goes to that end, and what lies between goes
/// between, in the same proportion.
pub(super) fn onto_edge(rings: &[&Ring], starts: &mut Vec<Vec<f64>>, edges: [Option<&Ring>; 2]) -> Result<()> {
    let beside = [0, rings.len() - 1];
    let way = |edge: &Ring| {
        let start = edge.place_at(0.0, Side::Ahead).0;
        let way = edge.place_at(edge.length / 2.0, Side::Behind).0 - start;
        (start, way)
    };
    let height = |edge: &Ring, ring: &Ring, at: f64| {
        let (start, way) = way(edge);
        (ring.place_at(at, Side::Ahead).0 - start).dot(way)
    };
    for (edge, own) in edges.iter().zip(beside) {
        let Some(edge) = edge else { continue };
        let ring = rings[own];
        for sign in [-1.0, 1.0] {
            let of = |at: f64| sign * height(edge, ring, at);
            let far = farthest(ring, &starts[own], &of);
            if starts[own]
                .iter()
                .any(|start| (start - far).rem_euclid(ring.length).min((far - start).rem_euclid(ring.length)) <= NEAR)
            {
                continue;
            }
            let only =
                starts[own].len() == 2 && rings.iter().zip(starts.iter()).all(|(ring, own)| ring.goes_on(own[0]));
            let far = starts[own][0] + (far - starts[own][0]).rem_euclid(ring.length);
            let strip = starts[own].partition_point(|&start| start <= far) - 1;
            let part = (far - starts[own][strip]) / (starts[own][strip + 1] - starts[own][strip]);
            for (starts, ring) in starts.iter_mut().zip(rings) {
                let place = starts[strip] + (starts[strip + 1] - starts[strip]) * part;
                if only && sign < 0.0 {
                    // The place where a round outline begins was free
                    *starts = vec![place, place + ring.length];
                } else {
                    starts.insert(strip + 1, place);
                }
            }
        }
    }
    let mut places = [None, None];
    for (end, (edge, own)) in edges.iter().zip(beside).enumerate() {
        let Some(edge) = edge else { continue };
        let count = starts[own].len() - 1;
        let heights: Vec<f64> = starts[own][..count].iter().map(|&at| height(edge, rings[own], at)).collect();
        let low = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let high = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if high - low <= LEVEL * way(edge).1.length() {
            return Err(Error::refused("an edge that stands across its neighbour section does not say how they meet"));
        }
        let shares: Vec<f64> = heights.iter().map(|height| (height - low) / (high - low)).collect();
        let mut own = there_and_back(&shares, edge.length, LEVEL)?;
        own.push(own[0] + edge.length);
        places[end] = Some(own);
    }
    let [first, last] = places;
    if let Some(first) = first {
        starts.insert(0, first);
    }
    starts.extend(last);
    Ok(())
}

/// The place of a closed outline where `of` is largest. A joint counts first; of a whole stretch its middle does.
fn farthest(ring: &Ring, starts: &[f64], of: &dyn Fn(f64) -> f64) -> f64 {
    const STEPS: usize = 512;
    let step = ring.length / STEPS as f64;
    let at = |i: i64| starts[0] + step * i as f64;
    let mut best = (0, f64::NEG_INFINITY);
    for i in 0..STEPS as i64 {
        if of(at(i)) > best.1 {
            best = (i, of(at(i)));
        }
    }
    let size = (0..STEPS as i64).map(|i| (of(at(i)) - best.1).abs()).fold(0.0, f64::max);
    let is_level = |i: i64| best.1 - of(at(i)) <= LEVEL * size;
    let (mut low, mut high) = (best.0, best.0);
    while is_level(high + 1) && high - best.0 < STEPS as i64 {
        high += 1;
    }
    while is_level(low - 1) && best.0 - low < STEPS as i64 {
        low -= 1;
    }
    let far = if high > low {
        (at(low) + at(high)) / 2.0
    } else {
        let (mut from, mut to) = (at(low - 1), at(high + 1));
        for _ in 0..100 {
            let third = (to - from) / 3.0;
            if of(from + third) < of(to - third) { from += third } else { to -= third }
        }
        (from + to) / 2.0
    };
    let most = of(far);
    let joint = starts[..starts.len() - 1].iter().copied().find(|&start| most - of(start) <= LEVEL * size);
    joint.unwrap_or(far)
}
