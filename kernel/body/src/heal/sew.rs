// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds the sides of outlines that run beside each other, and makes one edge of each two.

use super::small::bounds;
use super::soup::{Soup, Way};
use super::{Kind, LEAST};
use num::{Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Joins the borders of all faces. Those that have one edge in the file already stay as they are.
///
/// 1. Ends of free sides that lie within the reach of each other become one, the nearest first.
/// 2. A round side whose beginning belongs to nobody else begins where its neighbour does.
/// 3. A side is divided where an end of another one lies on it.
/// 4. Two sides between the same ends that run beside each other are one edge, the nearest pair first.
pub(super) fn sew(soup: &mut Soup) -> Result<()> {
    // Each round may bring new ends: a side is divided, and its new end lies on a third one
    for _ in 0..8 {
        meet(soup);
        let turned = begin_together(soup)?;
        let cut = divide(soup)?;
        let paired = pair(soup);
        if !turned && !cut && !paired {
            break;
        }
    }
    Ok(())
}

/// The sides that no other one goes along.
fn free(soup: &Soup) -> Vec<[usize; 3]> {
    soup.sides().into_values().filter(|sides| sides.len() == 1).map(|sides| sides[0]).collect()
}

fn meet(soup: &mut Soup) {
    let reach = soup.limits.reach;
    let mut nodes = BTreeSet::new();
    let mut joined = BTreeSet::new();
    for side in free(soup) {
        let [a, b] = soup.ends(soup.way(side));
        nodes.extend([a, b]);
        joined.insert((a.min(b), a.max(b)));
    }
    let mut nodes: Vec<usize> = nodes.into_iter().collect();
    nodes.sort_by(|a, b| soup.at(*a).x.total_cmp(&soup.at(*b).x));
    let mut pairs = Vec::new();
    for (i, &a) in nodes.iter().enumerate() {
        for &b in nodes[i + 1..].iter().take_while(|b| soup.at(**b).x - soup.at(a).x <= reach) {
            let apart = (soup.at(a) - soup.at(b)).length();
            if apart <= reach && !joined.contains(&(a.min(b), a.max(b))) {
                pairs.push((apart, a, b));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The ends of one side stay two, also when others come between
    let mut beside: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for patch in &soup.patches {
        for way in patch.ways() {
            let [a, b] = soup.ends(way);
            if a != b {
                beside.entry(a).or_default().insert(b);
                beside.entry(b).or_default().insert(a);
            }
        }
    }
    for (_, a, b) in pairs {
        let (a, b) = (soup.root(a), soup.root(b));
        if a == b || beside.get(&a).is_some_and(|others| others.contains(&b)) || !soup.merge(a, b) {
            continue;
        }
        let (one, two) = (soup.root(a), if soup.root(a) == a { b } else { a });
        let more = beside.remove(&two).unwrap_or_default();
        for other in &more {
            let others = beside.entry(*other).or_default();
            others.remove(&two);
            others.insert(one);
        }
        beside.entry(one).or_default().extend(more);
    }
}

/// The nodes at which more than one edge ends.
fn hard(soup: &Soup) -> BTreeSet<usize> {
    let mut edges: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for patch in &soup.patches {
        for way in patch.ways() {
            for end in soup.ends(way) {
                edges.entry(end).or_default().insert(way.edge);
            }
        }
    }
    edges.into_iter().filter(|(_, edges)| edges.len() > 1).map(|(node, _)| node).collect()
}

/// Lets round sides begin at a corner of what runs beside them.
fn begin_together(soup: &mut Soup) -> Result<bool> {
    let reach = soup.limits.reach;
    let hard = hard(soup);
    let sides = free(soup);
    let mut changed = false;
    for &side in &sides {
        let way = soup.way(side).clone();
        let [node, end] = soup.ends(&way);
        if node != end || hard.contains(&node) {
            continue;
        }
        let near = |p: Vec3| {
            let t = way.curve.nearest(p);
            ((way.curve.curve.point(t) - p).length(), t)
        };
        // First a corner on it, then the beginning of another round side
        let mut best: Option<(bool, f64, usize, f64)> = None;
        for &other in sides.iter().filter(|other| **other != side) {
            let ends = soup.ends(soup.way(other));
            for end in ends {
                let corner = hard.contains(&end);
                if end == node
                    || (!corner && (ends[0] != ends[1] || soup.way(other).off(&way.curve) > reach || end > node))
                {
                    continue;
                }
                let (apart, t) = near(soup.at(end));
                let better = |known: &(bool, f64, usize, f64)| (!corner, apart) < (known.0, known.1);
                if apart <= reach && best.as_ref().is_none_or(better) {
                    best = Some((!corner, apart, end, t));
                }
            }
        }
        if let Some((_, _, end, t)) = best {
            restart(soup, way.edge, way.curve.curve.point(t), end)?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Lets a closed edge begin near another place, in an old or a new node.
pub(super) fn restart(soup: &mut Soup, edge: usize, p: Vec3, node: usize) -> Result<()> {
    for way in soup.patches.iter_mut().flat_map(|patch| patch.ways_mut()).filter(|way| way.edge == edge) {
        let t = way.curve.nearest(p);
        way.curve = way.curve.starting_at(t)?;
        way.ends = [node; 2];
    }
    Ok(())
}

/// Divides free sides where the ends of other free sides lie on them.
fn divide(soup: &mut Soup) -> Result<bool> {
    let reach = soup.limits.reach;
    let sides = free(soup);
    let mut nodes: Vec<(usize, Vec3)> = Vec::new();
    for side in &sides {
        nodes.extend(soup.ends(soup.way(*side)).map(|end| (end, soup.at(end))));
    }
    nodes.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.0.cmp(&b.0)));
    nodes.dedup_by_key(|(node, _)| *node);
    let mut stops: Vec<(usize, Vec<(Vec3, usize)>)> = Vec::new();
    for side in &sides {
        let way = soup.way(*side);
        let ends = soup.ends(way);
        let (low, high) = way.curve.bounds();
        let from = nodes.partition_point(|(_, p)| p.x < low.x - reach);
        let mut own: Vec<(f64, f64, Vec3, usize)> = Vec::new();
        for &(node, p) in nodes[from..].iter().take_while(|(_, p)| p.x <= high.x + reach) {
            let out = p.y < low.y - reach || p.y > high.y + reach || p.z < low.z - reach || p.z > high.z + reach;
            if out || ends.contains(&node) {
                continue;
            }
            let t = way.curve.nearest(p);
            let on = way.curve.curve.point(t);
            let apart = (on - p).length();
            // Beside an end the two ends would be one, had they been free to meet
            let inside = ends.iter().all(|end| (soup.at(*end) - on).length() > reach.min(way.curve.length() * 0.25));
            if apart > reach || !inside || t == way.curve.start || t == way.curve.end {
                continue;
            }
            // An end that only passes by does not count: a side has to go on from there along this one
            if !sides.iter().any(|other| other != side && along(soup, soup.way(*other), way, node)) {
                continue;
            }
            own.push((t, apart, on, node));
        }
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        own.dedup_by(|b, a| (a.2 - b.2).length() <= LEAST);
        if !own.is_empty() {
            stops.push((way.edge, own.into_iter().map(|(_, _, on, node)| (on, node)).collect()));
        }
    }
    let changed = !stops.is_empty();
    for (edge, own) in stops {
        soup.divide(edge, &own)?;
    }
    Ok(changed)
}

/// Does a side leave one of its ends along another one?
fn along(soup: &Soup, side: &Way, other: &Way, node: usize) -> bool {
    let ends = soup.ends(side);
    if !ends.contains(&node) {
        return false;
    }
    let reach = soup.limits.reach;
    // As far as it goes, or as far as the other one goes: a quarter of the shorter one is enough to tell
    let share = 0.25 * (other.curve.length() / side.curve.length().max(1e-300)).min(1.0);
    let near = |t: f64| {
        let p = side.at(t);
        (other.curve.curve.point(other.curve.nearest(p)) - p).length() <= reach
    };
    let runs = |from: f64, step: f64| near(from + step * share) && near(from + step * share * 0.5);
    (ends[0] == node && runs(0.0, 1.0)) || (ends[1] == node && runs(1.0, -1.0))
}

/// Makes one edge of each two sides that run beside each other.
fn pair(soup: &mut Soup) -> bool {
    let reach = soup.limits.reach;
    let mut groups: BTreeMap<[usize; 2], Vec<[usize; 3]>> = BTreeMap::new();
    for side in free(soup) {
        let [a, b] = soup.ends(soup.way(side));
        groups.entry([a.min(b), a.max(b)]).or_default().push(side);
    }
    let mut pairs = Vec::new();
    for sides in groups.values() {
        for (i, one) in sides.iter().enumerate() {
            for two in &sides[..i] {
                let (a, b) = (soup.way(*one), soup.way(*two));
                let apart = a.off(&b.curve).max(b.off(&a.curve));
                if apart <= reach {
                    pairs.push((apart, *two, *one));
                }
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut done = BTreeSet::new();
    for (apart, one, two) in pairs {
        // Two borders of one face meet only where its surface is closed or its outline was cut open
        if done.contains(&one) || done.contains(&two) {
            continue;
        }
        done.extend([one, two]);
        let (first, second) = (soup.way(one).clone(), soup.way(two).clone());
        let forward = first.forward != first.against(&second.curve);
        let way = &mut soup.patches[two[0]].rings[two[1]].ways[two[2]];
        (way.edge, way.forward) = (first.edge, forward);
        let face = soup.patches[two[0]].face;
        soup.log(Kind::Unsewn, Some(face), second.middle(), apart, apart);
    }
    !done.is_empty()
}

/// Whether the boxes of two faces come within a distance of each other.
pub(super) fn boxes_meet(one: &super::soup::Patch, two: &super::soup::Patch, by: f64) -> bool {
    let ((a, b), (c, d)) = (bounds(one), bounds(two));
    a.x <= d.x + by && c.x <= b.x + by && a.y <= d.y + by && c.y <= b.y + by && a.z <= d.z + by && c.z <= b.z + by
}
