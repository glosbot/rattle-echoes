// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The triangles of one leaning wall.
//!
//! A wall is laid out flat with the parameter u of its side to the right and the height upwards. On every wall the ways
//! straight up are straight lines in space, so a triangle between two neighbouring lines of the grid lies as close to
//! the wall as the grid is fine, however high it is. The wall is cut along the lines of the grid, and every strip is
//! filled by itself. Nothing is added inside a wall, and its border keeps the points that its neighbours have, too.

use area2d::triangulate;
use num::{Error, Result, Vec2};
use std::collections::BTreeMap;

/// A point of a wall: where it lies on the flat wall, and its number in the mesh.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub u: f64,
    pub h: f64,
    pub id: u32,
}

/// Fills a wall. `chains` are the parts of its border, each with the wall on the left when u runs to the right and the
/// height upwards; they are put together where their ends have the same number. `size` is the length of a step of u.
pub(crate) fn fill(chains: Vec<Vec<Spot>>, stops: &[f64], size: f64) -> Result<Vec<[u32; 3]>> {
    let mut triangles = Vec::new();
    let mut spots: Vec<Spot> = Vec::new();
    let mut edges: Vec<[usize; 2]> = Vec::new();
    for ring in rings(chains)? {
        let ring = on_grid(ring, stops);
        let first = spots.len();
        let count = ring.len();
        spots.extend(ring);
        edges.extend((0..count).map(|i| [first + i, first + (i + 1) % count]));
    }
    // The strip or the line of the grid on which a place lies: 2k + 1 on line k, 2k before it
    let column = |u: f64| {
        let k = stops.partition_point(|stop| *stop < u);
        if stops.get(k) == Some(&u) { 2 * k + 1 } else { 2 * k }
    };
    let columns: Vec<usize> = spots.iter().map(|spot| column(spot.u)).collect();
    let mut lines: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, column) in columns.iter().enumerate().filter(|(_, column)| *column % 2 == 1) {
        lines.entry(*column).or_default().push(i);
    }
    // Points in one place of a line count once; the one that is kept stands for the others
    let mut same: Vec<usize> = (0..spots.len()).collect();
    for line in lines.values_mut() {
        line.sort_by(|a, b| spots[*a].h.total_cmp(&spots[*b].h).then(a.cmp(b)));
        let mut kept: Vec<usize> = Vec::new();
        for &i in line.iter() {
            match kept.last() {
                Some(&last) if spots[last].h == spots[i].h || spots[last].id == spots[i].id => same[i] = last,
                _ => kept.push(i),
            }
        }
        *line = kept;
    }
    let mut strips: BTreeMap<usize, Vec<[usize; 2]>> = BTreeMap::new();
    for [a, b] in edges {
        let (one, two) = (columns[a], columns[b]);
        let strip = match (one % 2, two % 2) {
            (0, _) => one,
            (_, 0) => two,
            // Along a line: the strips beside it find that by themselves
            _ if one == two => continue,
            _ => one.min(two) + 1,
        };
        strips.entry(strip).or_default().push([same[a], same[b]]);
    }
    for (strip, mut edges) in strips {
        // Along the line at the right the border goes up, along the one at the left it goes down
        for (column, up) in [(strip + 1, true), (strip.wrapping_sub(1), false)] {
            let Some(line) = lines.get(&column) else { continue };
            let mut balance: BTreeMap<usize, i32> = BTreeMap::new();
            for [a, b] in &edges {
                if columns[*b] == column {
                    *balance.entry(*b).or_default() += 1;
                }
                if columns[*a] == column {
                    *balance.entry(*a).or_default() -= 1;
                }
            }
            let order: Vec<usize> = if up { line.clone() } else { line.iter().rev().copied().collect() };
            let mut open = 0;
            for (k, spot) in order.iter().enumerate() {
                open += balance.get(spot).copied().unwrap_or(0);
                if open < 0 {
                    return Err(Error::broken("the border of a leaning wall runs the wrong way"));
                }
                if open > 0 {
                    let next = order.get(k + 1).ok_or_else(|| Error::broken("a leaning wall is open at a side"))?;
                    edges.push([*spot, *next]);
                }
            }
        }
        for ring in cycles(&edges, &spots)? {
            let mut ring: Vec<Spot> = ring.into_iter().map(|i| spots[i]).collect();
            ring.dedup_by(|b, a| b.u == a.u && b.h == a.h);
            if ring.len() < 3 {
                continue;
            }
            let middle = ring.iter().map(|spot| spot.u).sum::<f64>() / ring.len() as f64;
            let points: Vec<Vec2> = ring.iter().map(|spot| Vec2::new((spot.u - middle) * size, spot.h)).collect();
            let filled = triangulate(&points, &[(0..ring.len() as u32).collect()])
                .map_err(|error| Error::refused(format!("a leaning wall cannot be filled: {error}")))?;
            for t in filled.triangles {
                let t = t.map(|i| ring[i as usize].id);
                if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                    triangles.push(t);
                }
            }
        }
    }
    Ok(triangles)
}

/// Puts the parts of a border together.
fn rings(chains: Vec<Vec<Spot>>) -> Result<Vec<Vec<Spot>>> {
    let mut left: Vec<Option<Vec<Spot>>> = chains.into_iter().filter(|chain| chain.len() > 1).map(Some).collect();
    let mut rings = Vec::new();
    while let Some(first) = left.iter().position(Option::is_some) {
        let mut ring = left[first].take().unwrap_or_default();
        loop {
            let (end, begin) = (ring[ring.len() - 1], ring[0]);
            let far = |spot: &Spot| (spot.u - end.u).abs() + (spot.h - end.h).abs();
            let mut best: Option<(f64, usize)> = None;
            for (i, chain) in left.iter().enumerate() {
                let Some(chain) = chain else { continue };
                if chain[0].id == end.id && best.is_none_or(|(least, _)| far(&chain[0]) < least) {
                    best = Some((far(&chain[0]), i));
                }
            }
            let closes = end.id == begin.id && best.is_none_or(|(least, _)| far(&begin) <= least);
            if closes {
                ring.pop();
                // A side that has shrunk to a point has several places on the flat wall there
                if far(&begin) > 0.0 {
                    ring.push(end);
                }
                break;
            }
            let Some(next) = best.and_then(|(_, i)| left[i].take()) else {
                return Err(Error::broken("the border of a leaning wall is open"));
            };
            let skip = usize::from(next[0].u == end.u && next[0].h == end.h);
            ring.extend_from_slice(&next[skip..]);
        }
        rings.push(ring);
    }
    Ok(rings)
}

/// No edge of the ring crosses a line of the grid any more.
fn on_grid(mut ring: Vec<Spot>, stops: &[f64]) -> Vec<Spot> {
    let count = ring.len();
    let crossed = |a: f64, b: f64| {
        let (low, high) = (a.min(b), a.max(b));
        let from = stops.partition_point(|stop| *stop <= low);
        let to = stops.partition_point(|stop| *stop < high);
        from..to.max(from)
    };
    // Between two different points only a line that passes one of them closely can be left: that one moves onto it
    for i in 0..count {
        let (a, b) = (ring[i], ring[(i + 1) % count]);
        for k in crossed(a.u, b.u) {
            if a.id != b.id {
                let nearer = if (a.u - stops[k]).abs() < (b.u - stops[k]).abs() { i } else { (i + 1) % count };
                ring[nearer].u = stops[k];
            }
        }
    }
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let (a, b) = (ring[i], ring[(i + 1) % count]);
        result.push(a);
        let mut between: Vec<Spot> = crossed(a.u, b.u)
            .map(|k| {
                let part = (stops[k] - a.u) / (b.u - a.u);
                Spot { u: stops[k], h: a.h + (b.h - a.h) * part, id: a.id }
            })
            .collect();
        if b.u < a.u {
            between.reverse();
        }
        result.extend(between);
    }
    result
}

/// The closed ways along the edges, with the area on the left.
fn cycles(edges: &[[usize; 2]], spots: &[Spot]) -> Result<Vec<Vec<usize>>> {
    let mut from: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, [a, _]) in edges.iter().enumerate() {
        from.entry(*a).or_default().push(i);
    }
    let way = |a: usize, b: usize| (spots[b].h - spots[a].h).atan2(spots[b].u - spots[a].u);
    let mut used = vec![false; edges.len()];
    let mut cycles = Vec::new();
    for first in 0..edges.len() {
        let mut at = first;
        let mut cycle = Vec::new();
        while !used[at] {
            used[at] = true;
            let [a, b] = edges[at];
            cycle.push(a);
            let outs = from.get(&b).map(Vec::as_slice).unwrap_or_default();
            let back = way(b, a);
            // The next edge clockwise from the way back
            let turn = |i: &usize| {
                let turn = (back - way(b, edges[*i][1])).rem_euclid(std::f64::consts::TAU);
                if turn < 1e-12 { std::f64::consts::TAU } else { turn }
            };
            let next = outs.iter().copied().filter(|i| !used[*i] || *i == first);
            match next.min_by(|a, b| turn(a).total_cmp(&turn(b))) {
                Some(next) => at = next,
                None => return Err(Error::broken("a strip of a leaning wall is open")),
            }
            if at == first {
                break;
            }
        }
        if cycle.len() > 1 {
            cycles.push(cycle);
        }
    }
    Ok(cycles)
}
