// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders between groups of triangles, as chains of sides from corner to corner.

use super::net::Net;

/// A border between two groups, or one group and nothing.
#[derive(Clone, Debug)]
pub struct Chain {
    /// The group on its left, seen from outside, and the one on its right.
    pub groups: [Option<u32>; 2],
    /// Its points in their order. A closed one ends with the first again.
    pub points: Vec<u32>,
}

/// A chain as a border of a group walks it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub chain: u32,
    pub forward: bool,
}

/// All chains, and the closed borders of each group with the group on the left.
#[derive(Clone, Debug, Default)]
pub struct Borders {
    pub chains: Vec<Chain>,
    pub loops: Vec<Vec<Vec<Walk>>>,
}

/// Where a side of a triangle is in its chain.
#[derive(Clone, Copy)]
struct Spot {
    walk: Walk,
    /// Whether the chain, walked this way, begins here.
    first: bool,
}

/// `of` is the group of each triangle, `count` how many there are. `is_corner` says for three points of a border that
/// follow each other, and its groups, whether it has a corner in the second one; where three groups and more meet there
/// always is one.
pub fn borders(net: &Net, of: &[u32], count: usize, is_corner: impl Fn([u32; 3], [Option<u32>; 2]) -> bool) -> Borders {
    let triangles = &net.mesh.triangles;
    let side = |(t, k): (u32, usize)| {
        let t = triangles[t as usize];
        [t[k], t[(k + 1) % 3]]
    };
    let other = |(t, k): (u32, usize)| net.beyond[t as usize][k].map(|(t, k)| (t, usize::from(k)));
    let right = |s| other(s).map(|(t, _)| of[t as usize]);
    let is_border = |s: (u32, usize)| right(s) != Some(of[s.0 as usize]);
    // The next side along the border of a group: around the point at the end of this one
    let next = |(t, k): (u32, usize)| {
        let mut at = (t, (k + 1) % 3);
        while !is_border(at) {
            match other(at) {
                Some((t, k)) => at = (t, (k + 1) % 3),
                None => break,
            }
        }
        at
    };
    let sides: Vec<(u32, usize)> =
        (0..triangles.len() as u32).flat_map(|t| (0..3).map(move |k| (t, k))).filter(|s| is_border(*s)).collect();
    let mut meets = vec![0u32; net.mesh.points.len()];
    for &s in &sides {
        let [a, b] = side(s);
        meets[a as usize] += 1;
        if other(s).is_none() {
            meets[b as usize] += 1;
        }
    }
    let mut corner: Vec<bool> = meets.iter().map(|n| *n != 0 && *n != 2).collect();
    for &s in &sides {
        let ([a, b], [_, c]) = (side(s), side(next(s)));
        if !corner[b as usize] && is_corner([a, b, c], [Some(of[s.0 as usize]), right(s)]) {
            corner[b as usize] = true;
        }
    }
    let mut spots: Vec<Option<Spot>> = vec![None; 3 * triangles.len()];
    let place = |(t, k): (u32, usize)| 3 * t as usize + k;
    let mut chains: Vec<Chain> = Vec::new();
    // First those that begin at a corner, then the closed ones without any
    for closed in [false, true] {
        for &start in &sides {
            if spots[place(start)].is_some() || !(closed || corner[side(start)[0] as usize]) {
                continue;
            }
            let number = chains.len() as u32;
            let mut points = vec![side(start)[0]];
            let mut own = vec![start];
            loop {
                let last = own[own.len() - 1];
                let end = side(last)[1];
                points.push(end);
                let on = next(last);
                if corner[end as usize] || on == start || own.len() > sides.len() {
                    break;
                }
                own.push(on);
            }
            for (i, &s) in own.iter().enumerate() {
                spots[place(s)] = Some(Spot { walk: Walk { chain: number, forward: true }, first: i == 0 });
                if let Some(back) = other(s) {
                    let first = i + 1 == own.len();
                    spots[place(back)] = Some(Spot { walk: Walk { chain: number, forward: false }, first });
                }
            }
            chains.push(Chain { groups: [Some(of[start.0 as usize]), right(start)], points });
        }
    }
    let mut loops = vec![Vec::new(); count];
    let mut done = vec![false; spots.len()];
    for &start in &sides {
        if done[place(start)] || !spots[place(start)].is_some_and(|spot| spot.first) {
            continue;
        }
        let (mut own, mut at) = (Vec::new(), start);
        while !std::mem::replace(&mut done[place(at)], true) {
            own.extend(spots[place(at)].filter(|spot| spot.first).map(|spot| spot.walk));
            at = next(at);
        }
        loops[of[start.0 as usize] as usize].push(own);
    }
    Borders { chains, loops }
}
