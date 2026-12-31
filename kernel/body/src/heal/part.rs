// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divides flat faces that go through each other between two common corners, as the walls along an outline like an eight.

use super::Kind;
use super::map::{Drawn, Map};
use super::small::holds;
use super::soup::{Patch, Ring, Soup, Way};
use geom::{Curve, Segment, Surface};
use num::Vec3;
use std::collections::BTreeSet;

/// Two faces that cross, and the corners between which they do.
struct Cross {
    faces: [usize; 2],
    ends: [usize; 2],
}

/// After the sewing: the lids have a corner where their outline crossed itself, and the walls got one there, too. Each wall
/// becomes two. Which halves belong together the lids say: their sides follow each other in that corner. Walls for which
/// nothing says it stay as they are.
pub(super) fn part(soup: &mut Soup) {
    // Every division takes a pair away; its halves can cross other faces
    let mut done: BTreeSet<[usize; 4]> = BTreeSet::new();
    let most = 4 * soup.patches.len();
    for _ in 0..most {
        let Some(cross) = next(soup, &done) else { return };
        let ([i, j], [a, b]) = (cross.faces, cross.ends);
        done.insert([i, j, a, b]);
        let Some(pieces) = divided(soup, &cross) else { continue };
        let face = soup.patches[i].face;
        soup.log(Kind::Through, Some(face), (soup.at(a) + soup.at(b)) * 0.5, 0.0, 0.0);
        let [[one, two], [three, four]] = pieces;
        (soup.patches[i], soup.patches[j]) = (one, three);
        soup.patches.extend([two, four]);
    }
}

fn nodes(soup: &Soup, patch: &Patch) -> BTreeSet<usize> {
    patch.ways().flat_map(|way| soup.ends(way)).collect()
}

fn next(soup: &Soup, done: &BTreeSet<[usize; 4]>) -> Option<Cross> {
    let flat = |patch: &Patch| if let Surface::Plane { frame } = &patch.surface { Some(frame.z) } else { None };
    let all: Vec<(usize, Vec3, BTreeSet<usize>)> =
        soup.patches.iter().enumerate().filter_map(|(i, patch)| Some((i, flat(patch)?, nodes(soup, patch)))).collect();
    for (at, (i, one, own)) in all.iter().enumerate() {
        for (j, two, others) in &all[at + 1..] {
            let mut common: Vec<usize> = own.intersection(others).copied().collect();
            let Some(line) = one.cross(*two).unit().filter(|_| common.len() > 1) else { continue };
            common.sort_by(|a, b| soup.at(*a).dot(line).total_cmp(&soup.at(*b).dot(line)));
            for pair in common.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let middle = (soup.at(a) + soup.at(b)) * 0.5;
                let through = |i: usize| inside(soup, &soup.patches[i], middle);
                if !done.contains(&[*i, *j, a, b]) && through(*i) && through(*j) {
                    return Some(Cross { faces: [*i, *j], ends: [a, b] });
                }
            }
        }
    }
    None
}

/// Whether a place lies in a flat face and farther from its border than the reach.
fn inside(soup: &Soup, patch: &Patch, p: Vec3) -> bool {
    let map = Map::new(&patch.surface, &[]);
    let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    let at = map.place(p, None);
    holds(&map, &drawn, at) && drawn.iter().all(|ring| ring.away(at) > soup.limits.reach)
}

/// The halves of both faces, with an edge for each two that belong together.
fn divided(soup: &mut Soup, cross: &Cross) -> Option<[[Patch; 2]; 2]> {
    let [a, b] = cross.ends;
    let way = soup.at(b) - soup.at(a);
    let curve = Curve::Line { origin: soup.at(a), direction: way.unit()? };
    let curve = Segment { curve, start: 0.0, end: way.length() };
    let mut halves = Vec::new();
    // The edges with which the halves begin in the first corner
    let mut first = Vec::new();
    for i in cross.faces {
        let patch = &soup.patches[i];
        let starts = |ways: &[Way], node: usize| ways.iter().position(|way| soup.root(way.ends[0]) == node);
        let r =
            patch.rings.iter().position(|ring| starts(&ring.ways, a).is_some() && starts(&ring.ways, b).is_some())?;
        let mut ways = patch.rings[r].ways.clone();
        let begin = starts(&ways, a)?;
        ways.rotate_left(begin);
        let middle = starts(&ways, b)?;
        let back = ways.split_off(middle);
        first.push([ways[0].edge, back[back.len() - 1].edge]);
        let mut pair = [ways, back].map(|ways| {
            let ring = Ring { ways, turned: patch.rings[r].turned };
            Patch { rings: vec![ring], tips: Vec::new(), ..patch.clone() }
        });
        // The holes go with the half that they lie in
        let map = Map::new(&patch.surface, &[]);
        let outer = {
            let mut ways = pair[0].rings[0].ways.clone();
            ways.push(Way { curve: curve.reversed(), ends: [b, a], edge: 0, forward: false });
            map.draw(&ways)
        };
        for ring in patch.rings.iter().enumerate().filter(|(k, _)| *k != r).map(|(_, ring)| ring) {
            let half = usize::from(!outer.holds(map.place(ring.ways[0].middle(), None)));
            pair[half].rings.push(ring.clone());
        }
        halves.push(pair);
    }
    // A third face goes around the corner from one half to the other
    let mut together = None;
    for patch in soup.patches.iter().enumerate().filter(|(i, _)| !cross.faces.contains(i)).map(|(_, patch)| patch) {
        for ring in &patch.rings {
            for (k, way) in ring.ways.iter().enumerate() {
                let after = &ring.ways[(k + 1) % ring.ways.len()];
                if soup.root(way.ends[1]) != a {
                    continue;
                }
                for (x, y) in [(way.edge, after.edge), (after.edge, way.edge)] {
                    if let Some(pair) = first[0].iter().position(|e| *e == x).zip(first[1].iter().position(|e| *e == y))
                    {
                        together = Some(pair);
                    }
                }
            }
        }
    }
    let (x, y) = together?;
    let edges = [soup.edge(), soup.edge()];
    for (of, own) in [x, y].into_iter().enumerate() {
        for half in 0..2 {
            let edge = edges[usize::from(half != own)];
            // The first half ends in the second corner, and the way leads back
            let side = Way { curve: curve.clone(), ends: [a, b], edge, forward: true };
            halves[of][half].rings[0].ways.push(if half == 0 { side.reversed() } else { side });
        }
    }
    let two = halves.pop()?;
    Some([halves.pop()?, two])
}
