// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user picks in a cage: loops and rings of edges, strips of faces, the border of a set of faces, ways along edges.

use crate::cage::{Cage, Edges, edge};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Points of a cage that follow each other along edges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chain {
    /// In their order. A closed chain does not name its first point again at the end.
    pub points: Vec<u32>,
    /// Whether an edge leads from the last point back to the first.
    pub closed: bool,
}

impl Chain {
    /// The edges of the chain in its order, each with the smaller number first.
    pub fn edges(&self) -> Vec<[u32; 2]> {
        let n = self.points.len();
        let count = if self.closed { n } else { n.saturating_sub(1) };
        (0..count).map(|i| edge(self.points[i], self.points[(i + 1) % n])).collect()
    }
}

/// Edges that lie opposite each other across faces with four corners, and those faces.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EdgeRing {
    /// The edges in their order. The two numbers are not sorted: all first ones lie on one side of the strip of faces.
    pub edges: Vec<[u32; 2]>,
    /// Face `i` lies between edge `i` and edge `i + 1`; in a closed ring the last one lies between the last and the first.
    /// A face stands here twice where the strip crosses itself.
    pub faces: Vec<u32>,
    /// Whether the ring runs back into itself. Else it ends at a rim or at a face without four corners.
    pub closed: bool,
}

/// The faces of an edge of a cage; refused when it is none.
pub(crate) fn beside(edges: &Edges, [a, b]: [u32; 2]) -> Result<&[u32]> {
    let found = edges.get(&edge(a, b));
    found.map(Vec::as_slice).ok_or_else(|| Error::refused(format!("the edge {a}-{b} is not in the cage")))
}

/// The numbers of faces as a set; refused when there is none or one that is not there.
pub(crate) fn chosen_faces(cage: &Cage, faces: &[u32]) -> Result<BTreeSet<u32>> {
    if faces.is_empty() {
        return Err(Error::refused("no faces are chosen"));
    }
    if let Some(f) = faces.iter().find(|f| **f as usize >= cage.faces.len()) {
        return Err(Error::refused(format!("face {f} is not in the cage")));
    }
    Ok(faces.iter().copied().collect())
}

/// The ends of the edges at each point.
fn neighbours(edges: &Edges) -> BTreeMap<u32, Vec<u32>> {
    let mut all: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &[a, b] in edges.keys() {
        all.entry(a).or_default().push(b);
        all.entry(b).or_default().push(a);
    }
    all
}

/// The point after `p` when one comes from `q` and goes straight on: along a rim the next point of the rim, else through a
/// point with four edges and four faces the one that shares no face with `q`.
fn straight(cage: &Cage, edges: &Edges, around: &BTreeMap<u32, Vec<u32>>, q: u32, p: u32) -> Option<u32> {
    let faces = edges.get(&edge(q, p))?;
    let near = around.get(&p)?;
    let rim = |n: u32| edges.get(&edge(p, n)).is_some_and(|f| f.len() == 1);
    if faces.len() == 1 {
        return near.iter().copied().find(|&n| n != q && rim(n));
    }
    if near.len() != 4 || near.iter().any(|&n| rim(n)) {
        return None;
    }
    let beside: Vec<u32> =
        faces.iter().map(|&f| if cage.after(f, q) == p { cage.after(f, p) } else { cage.before(f, p) }).collect();
    let mut left = near.iter().copied().filter(|n| *n != q && !beside.contains(n));
    let next = left.next();
    if left.next().is_some() { None } else { next }
}

/// The edges that go straight on from an edge, both ways: through points with four edges, until a point with another
/// number of them, a rim, or the start. From an edge of a rim it is the whole rim. A loop may cross itself.
pub fn edge_loop(cage: &Cage, start: [u32; 2]) -> Result<Chain> {
    cage.check()?;
    let edges = cage.edge_faces();
    beside(&edges, start)?;
    let around = neighbours(&edges);
    let [a, b] = edge(start[0], start[1]);
    // True when the walk came back to its first edge
    let walk = |points: &mut Vec<u32>| {
        for _ in 0..2 * edges.len() {
            let n = points.len();
            let (q, p) = (points[n - 2], points[n - 1]);
            let Some(next) = straight(cage, &edges, &around, q, p) else { return false };
            if p == points[0] && next == points[1] {
                points.pop();
                return true;
            }
            points.push(next);
        }
        false
    };
    let mut points = vec![a, b];
    if walk(&mut points) {
        return Ok(Chain { points, closed: true });
    }
    let mut back = vec![b, a];
    walk(&mut back);
    back.reverse();
    back.extend(points.into_iter().skip(2));
    Ok(Chain { points: back, closed: false })
}

/// The edges opposite to an edge across faces with four corners, both ways, until a rim, a face with another number of
/// corners, or the start. The given edge is in it with the smaller number first, and that says which side is which.
pub fn edge_ring(cage: &Cage, start: [u32; 2]) -> Result<EdgeRing> {
    cage.check()?;
    let edges = cage.edge_faces();
    let first = edge(start[0], start[1]);
    let mut faces = beside(&edges, start)?.to_vec();
    // The face that walks the edge from the smaller to the larger number is walked first
    faces.sort_by_key(|&f| cage.after(f, first[0]) != first[1]);
    let walk = |from: u32| {
        let (mut at, mut face) = (first, from);
        let (mut passed, mut reached) = (Vec::new(), Vec::new());
        for _ in 0..=2 * edges.len() {
            if cage.faces[face as usize].len() != 4 {
                break;
            }
            let [a, b] = at;
            let next = if cage.after(face, a) == b {
                [cage.before(face, a), cage.after(face, b)]
            } else {
                [cage.after(face, a), cage.before(face, b)]
            };
            passed.push(face);
            if edge(next[0], next[1]) == first {
                return (passed, reached, true);
            }
            reached.push(next);
            let Some(&other) = edges[&edge(next[0], next[1])].iter().find(|f| **f != face) else { break };
            (at, face) = (next, other);
        }
        (passed, reached, false)
    };
    let (mut passed, reached, closed) = walk(faces[0]);
    let mut ring = vec![first];
    ring.extend(reached);
    if !closed && faces.len() > 1 {
        let (mut back, mut before, _) = walk(faces[1]);
        back.truncate(before.len());
        before.reverse();
        back.reverse();
        before.extend(ring);
        back.extend(passed);
        (ring, passed) = (before, back);
    }
    passed.truncate(if closed { ring.len() } else { ring.len() - 1 });
    Ok(EdgeRing { edges: ring, faces: passed, closed })
}

/// The faces of the ring of an edge, see `edge_ring`, in their order.
pub fn face_strip(cage: &Cage, start: [u32; 2]) -> Result<Vec<u32>> {
    Ok(edge_ring(cage, start)?.faces)
}

/// The border of a set of faces as closed chains, each walked with the faces on its left (seen from outside). The rim of
/// an open cage is border where a chosen face lies at it. Where two chosen faces only touch in a point, a chain stays
/// with its own face. Each chain begins with its smallest number, and the chains come in the order of these.
pub fn edges_between(cage: &Cage, faces: &[u32]) -> Result<Vec<Chain>> {
    cage.check()?;
    let chosen = chosen_faces(cage, faces)?;
    let mut owner: BTreeMap<[u32; 2], u32> = BTreeMap::new();
    for &f in &chosen {
        cage.sides(f).for_each(|side| {
            owner.insert(side, f);
        });
    }
    let mut border: BTreeMap<[u32; 2], u32> =
        owner.iter().filter(|([a, b], _)| !owner.contains_key(&[*b, *a])).map(|(s, f)| (*s, *f)).collect();
    let mut chains = Vec::new();
    while let Some((start, mut face)) = border.pop_first() {
        let mut points = vec![start[0]];
        let [_, mut at] = start;
        for _ in 0..owner.len() {
            // Around the point through the chosen faces to the next side of the border
            let mut next = cage.after(face, at);
            for _ in 0..chosen.len() {
                let Some(&other) = owner.get(&[next, at]) else { break };
                face = other;
                next = cage.after(face, at);
            }
            if [at, next] == start {
                break;
            }
            border.remove(&[at, next]);
            points.push(at);
            at = next;
        }
        chains.push(Chain { points, closed: true });
    }
    Ok(chains)
}

/// The faces whose middle (mm) passes a test, in the order of their numbers; there may be none.
pub fn faces_with(cage: &Cage, test: impl Fn(Vec3) -> bool) -> Result<Vec<u32>> {
    cage.check()?;
    Ok((0..cage.faces.len() as u32).filter(|&f| test(cage.middle(f))).collect())
}

/// The corners of a set of faces, each once, in the order of their numbers.
pub fn points_of(cage: &Cage, faces: &[u32]) -> Result<Vec<u32>> {
    cage.check()?;
    let chosen = chosen_faces(cage, faces)?;
    let points: BTreeSet<u32> = chosen.iter().flat_map(|&f| cage.faces[f as usize].iter().copied()).collect();
    Ok(points.into_iter().collect())
}

/// The shortest way along edges from one point to another, by their lengths, with both ends (Dijkstra, 1959). Refused
/// when the two lie in parts of the cage that do not hang together.
pub fn shortest_way(cage: &Cage, from: u32, to: u32) -> Result<Vec<u32>> {
    cage.check()?;
    if let Some(i) = [from, to].iter().find(|i| **i as usize >= cage.points.len()) {
        return Err(Error::refused(format!("point {i} is not in the cage")));
    }
    let around = neighbours(&cage.edge_faces());
    // The bits of numbers that are not negative have the order of the numbers
    let mut waiting = BTreeSet::from([(0u64, from)]);
    let mut best: BTreeMap<u32, (f64, u32)> = BTreeMap::from([(from, (0.0, from))]);
    while let Some((bits, at)) = waiting.pop_first() {
        if at == to {
            break;
        }
        let so_far = f64::from_bits(bits);
        for &next in around.get(&at).into_iter().flatten() {
            let length = so_far + (cage.points[next as usize] - cage.points[at as usize]).length();
            let old = best.get(&next).map(|b| b.0);
            if old.is_none_or(|old| length < old) {
                if let Some(old) = old {
                    waiting.remove(&(old.to_bits(), next));
                }
                best.insert(next, (length, at));
                waiting.insert((length.to_bits(), next));
            }
        }
    }
    let mut way = vec![to];
    let mut at = to;
    while at != from {
        let Some(&(_, before)) = best.get(&at) else {
            return Err(Error::refused(format!("no way along edges leads from point {from} to point {to}")));
        };
        at = before;
        way.push(at);
    }
    way.reverse();
    Ok(way)
}
