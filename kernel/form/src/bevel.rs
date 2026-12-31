// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces inside faces, loops of edges that slide, and edges that become strips of faces.

use crate::cage::{Cage, edge};
use crate::choose::{Chain, chosen_faces, edges_between};
use crate::divide::Changed;
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Below this part of the longer edge at a corner the two edges of a border run back on each other.
const BACK: f64 = 1e-6;

/// How far a new border lies inside the old one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inset {
    /// By this many millimetres from the sides, where the faces at a corner of the border lie in one plane; about that
    /// where they do not.
    Distance(f64),
    /// Each point of the border goes this share (above 0, below 1) of its way to the middle of the chosen faces at it: one
    /// face becomes a copy of itself, smaller by that share.
    Share(f64),
}

/// A smaller copy of a set of faces inside it, with a ring of faces with four corners around. The chosen faces keep their
/// numbers and are the inner ones; the faces of the ring are new, as are the inner points of the border. Edges on the old
/// border keep their sharpness, and so do its points; an edge inside goes with the inner copy. New edges are smooth.
/// Refused: a set without a border, a border that touches itself in a point, and an inset so large that a face turns over
/// or a side of the border runs backwards.
pub fn inset(cage: &Cage, faces: &[u32], by: Inset) -> Result<Changed> {
    cage.check()?;
    let chosen = chosen_faces(cage, faces)?;
    let fits = match by {
        Inset::Distance(d) => d > 0.0 && d.is_finite(),
        Inset::Share(s) => s > 0.0 && s < 1.0,
    };
    if !fits {
        return Err(Error::refused("an inset is a distance above 0, or a share above 0 and below 1"));
    }
    let chains = edges_between(cage, faces)?;
    if chains.is_empty() {
        return Err(Error::refused("these faces have no border"));
    }
    let all: Vec<u32> = chains.iter().flat_map(|c| c.points.iter().copied()).collect();
    if all.iter().collect::<BTreeSet<_>>().len() != all.len() {
        return Err(Error::limit("an inset of faces whose border touches itself in a point"));
    }
    let owner: BTreeMap<[u32; 2], u32> =
        chosen.iter().flat_map(|&f| cage.sides(f).map(move |side| (side, f))).collect();
    let mut result = cage.clone();
    let mut inner: BTreeMap<u32, u32> = BTreeMap::new();
    for chain in &chains {
        let n = chain.points.len();
        for i in 0..n {
            let (before, at, after) = (chain.points[(i + n - 1) % n], chain.points[i], chain.points[(i + 1) % n]);
            let p = cage.points[at as usize];
            let place = match by {
                Inset::Distance(d) => {
                    let inwards = |a: u32, b: u32| {
                        let along = (cage.points[b as usize] - cage.points[a as usize]).unit()?;
                        cage.normal(owner[&[a, b]])?.cross(along).unit()
                    };
                    let (Some(u), Some(v)) = (inwards(before, at), inwards(at, after)) else {
                        return Err(Error::refused(format!("at point {at} the border has no direction inwards")));
                    };
                    let turn = 1.0 + u.dot(v);
                    if turn < BACK {
                        return Err(Error::refused(format!("the border runs back on itself at point {at}")));
                    }
                    p + (u + v) * (d / turn)
                }
                Inset::Share(s) => {
                    let near: Vec<Vec3> = chosen
                        .iter()
                        .filter(|&&f| cage.faces[f as usize].contains(&at))
                        .map(|&f| cage.middle(f))
                        .collect();
                    let middle = near.iter().fold(Vec3::ZERO, |sum, q| sum + *q) / near.len() as f64;
                    p + (middle - p) * s
                }
            };
            inner.insert(at, result.points.len() as u32);
            result.points.push(place);
        }
    }
    let renamed = |i: u32| inner.get(&i).copied().unwrap_or(i);
    for &f in &chosen {
        result.faces[f as usize] = cage.faces[f as usize].iter().map(|&i| renamed(i)).collect();
    }
    // Sharp edges inside go with the inner faces
    for (&[a, b], &sharp) in &cage.creases {
        if owner.contains_key(&[a, b]) && owner.contains_key(&[b, a]) {
            result.creases.remove(&[a, b]);
            result.creases.insert(edge(renamed(a), renamed(b)), sharp);
        }
    }
    let mut ring = Vec::new();
    for chain in &chains {
        let n = chain.points.len();
        for i in 0..n {
            let (a, b) = (chain.points[i], chain.points[(i + 1) % n]);
            let (old, new) =
                (cage.points[b as usize] - cage.points[a as usize], |p: u32| result.points[inner[&p] as usize]);
            if !((new(b) - new(a)).dot(old) > 0.0) {
                return Err(Error::refused("the inset is too large: a side of the border runs backwards"));
            }
            ring.push(result.faces.len() as u32);
            result.faces.push(vec![a, b, inner[&b], inner[&a]]);
        }
    }
    for &f in &chosen {
        let turned = match (cage.normal(f), result.normal(f)) {
            (Some(old), Some(new)) => !(old.dot(new) > 0.0),
            (Some(_), None) => true,
            _ => false,
        };
        if turned {
            return Err(Error::refused(format!("the inset is too large: face {f} turns over")));
        }
    }
    result.check()?;
    let points = (cage.points.len() as u32..result.points.len() as u32).collect();
    Ok(Changed { cage: result, points, faces: ring })
}

/// The ends of the edges at a point in their order and the faces between them, from the edge to `from` on, counter-
/// clockwise (seen from outside) or clockwise, until the edge to `to` or the rim. `true` when `to` was reached.
fn walk(
    cage: &Cage,
    sides: &BTreeMap<[u32; 2], u32>,
    p: u32,
    from: u32,
    to: Option<u32>,
    ccw: bool,
) -> (Vec<u32>, Vec<u32>, bool) {
    let (mut ends, mut faces) = (Vec::new(), Vec::new());
    let mut at = from;
    for _ in 0..cage.faces.len() {
        let key = if ccw { [p, at] } else { [at, p] };
        let Some(&face) = sides.get(&key) else { break };
        faces.push(face);
        at = if ccw { cage.before(face, p) } else { cage.after(face, p) };
        if Some(at) == to {
            return (ends, faces, true);
        }
        // Once round a point inside the cage
        if at == from {
            break;
        }
        ends.push(at);
    }
    (ends, faces, false)
}

/// What lies at a point of a chain on its two sides: the edges that leave the chain and the faces.
struct Sides {
    /// The ends of the edges on the left and on the right of the walk along the chain.
    ends: [Vec<u32>; 2],
    faces: [Vec<u32>; 2],
}

fn sides_of(cage: &Cage, chain: &Chain) -> Result<Vec<Sides>> {
    let n = chain.points.len();
    if n < 2 || (chain.closed && n < 3) {
        return Err(Error::refused("a chain of edges has two points or more, a closed one three"));
    }
    if chain.points.iter().collect::<BTreeSet<_>>().len() != n {
        return Err(Error::refused("the chain of edges passes a point twice"));
    }
    let edges = cage.edge_faces();
    if let Some([a, b]) = chain.edges().into_iter().find(|e| !edges.contains_key(e)) {
        return Err(Error::refused(format!("the edge {a}-{b} is not in the cage")));
    }
    let sides: BTreeMap<[u32; 2], u32> =
        (0..cage.faces.len() as u32).flat_map(|f| cage.sides(f).map(move |side| (side, f))).collect();
    let mut all = Vec::new();
    for (i, &p) in chain.points.iter().enumerate() {
        let before = (i > 0 || chain.closed).then(|| chain.points[(i + n - 1) % n]);
        let after = (i + 1 < n || chain.closed).then(|| chain.points[(i + 1) % n]);
        let (left, right) = match (before, after) {
            (Some(q), Some(r)) => {
                let left = walk(cage, &sides, p, r, Some(q), true);
                let right = walk(cage, &sides, p, r, Some(q), false);
                // A side without faces is the outside of a rim along which the chain runs
                if !((left.2 || left.1.is_empty()) && (right.2 || right.1.is_empty())) {
                    return Err(Error::refused(format!("the chain passes through the rim at point {p}")));
                }
                (left, right)
            }
            // At the first point left is counter-clockwise from the chain, at the last one clockwise
            (None, Some(r)) => (walk(cage, &sides, p, r, None, true), walk(cage, &sides, p, r, None, false)),
            (Some(q), None) => (walk(cage, &sides, p, q, None, false), walk(cage, &sides, p, q, None, true)),
            (None, None) => return Err(Error::broken("a chain of one point")),
        };
        all.push(Sides { ends: [left.0, right.0], faces: [left.1, right.1] });
    }
    Ok(all)
}

/// Whether a point lies at a rim.
fn at_rim(edges: &crate::cage::Edges, p: u32) -> bool {
    edges.iter().any(|(e, faces)| faces.len() == 1 && e.contains(&p))
}

/// Moves the points of a chain along the edges that cross it: by a share (above -1, below 1) of the way to the next point,
/// above 0 to the left of the walk along the chain, below 0 to the right. Each point needs exactly one edge that way; at the
/// end of an open chain inside the cage that is the one of a point with four edges. Faces and sharpness stay as they are.
pub fn slide_edges(cage: &Cage, chain: &Chain, share: f64) -> Result<Cage> {
    cage.check()?;
    if !(share > -1.0 && share < 1.0) {
        return Err(Error::refused("points slide by a share above -1 and below 1 of their edges"));
    }
    let all = sides_of(cage, chain)?;
    let edges = cage.edge_faces();
    let n = chain.points.len();
    let side = usize::from(share < 0.0);
    let mut result = cage.clone();
    for (i, (&p, sides)) in chain.points.iter().zip(&all).enumerate() {
        let inner_end = !chain.closed && (i == 0 || i == n - 1) && !at_rim(&edges, p);
        let to = if inner_end {
            // The three other edges, from the left over the one straight on to the right
            let [left, _, right] = sides.ends[0][..] else {
                return Err(Error::refused(format!("at point {p} there is no single edge across the chain")));
            };
            if side == 0 { left } else { right }
        } else {
            let [to] = sides.ends[side][..] else {
                return Err(Error::refused(format!("at point {p} there is no single edge across the chain")));
            };
            to
        };
        if chain.points.contains(&to) {
            return Err(Error::refused(format!("at point {p} the edge across the chain leads back to the chain")));
        }
        let from = cage.points[p as usize];
        result.points[p as usize] = from + (cage.points[to as usize] - from) * share.abs();
    }
    result.check()?;
    Ok(result)
}

/// Replaces a chain of edges inside a cage by a strip of faces. Each point of the chain goes into two, which lie by a
/// share (above 0, below 1) of the way along the one edge that crosses the chain on either side; the left one keeps the
/// number. Where an open chain ends at a rim the strip ends there with its full width; where it ends inside, its end point
/// stays and the strip ends in a triangle. The two long sides of the strip get the sharpness of the edges that they
/// replace, the edges across it are smooth; a sharp point gives its sharpness to both. Refused: edges of a rim, a chain
/// through a point without exactly one crossing edge on each side, and one edge with both ends inside.
pub fn bevel_edges(cage: &Cage, chain: &Chain, width: f64) -> Result<Changed> {
    cage.check()?;
    if !(width > 0.0 && width < 1.0) {
        return Err(Error::refused("the width of a bevel is a share above 0 and below 1 of the crossing edges"));
    }
    let all = sides_of(cage, chain)?;
    let edges = cage.edge_faces();
    if let Some([a, b]) = chain.edges().into_iter().find(|e| edges[e].len() != 2) {
        return Err(Error::refused(format!("the edge {a}-{b} lies at a rim and cannot be bevelled")));
    }
    let n = chain.points.len();
    let mut result = cage.clone();
    // The two points that each point of the chain goes into: equal where the strip ends in a triangle
    let mut pairs: Vec<[u32; 2]> = Vec::new();
    for (i, (&p, sides)) in chain.points.iter().zip(&all).enumerate() {
        if !chain.closed && (i == 0 || i == n - 1) && !at_rim(&edges, p) {
            pairs.push([p, p]);
            continue;
        }
        let ([left], [right]) = (&sides.ends[0][..], &sides.ends[1][..]) else {
            return Err(Error::refused(format!("point {p} does not have one edge on each side of the chain")));
        };
        let from = cage.points[p as usize];
        for &to in [left, right] {
            if chain.points.contains(&to) {
                return Err(Error::refused(format!("at point {p} the edge across the chain leads back to the chain")));
            }
        }
        let new = result.points.len() as u32;
        result.points[p as usize] = from + (cage.points[*left as usize] - from) * width;
        result.points.push(from + (cage.points[*right as usize] - from) * width);
        pairs.push([p, new]);
        for &f in &sides.faces[1] {
            result.faces[f as usize].iter_mut().filter(|c| **c == p).for_each(|c| *c = new);
        }
        if let Some(sharp) = cage.creases.get(&edge(p, *right)) {
            result.creases.remove(&edge(p, *right));
            result.creases.insert(edge(new, *right), *sharp);
        }
        if let Some(&sharp) = cage.corners.get(&p) {
            result.corners.insert(new, sharp);
        }
    }
    let mut strip = Vec::new();
    for (i, [a, b]) in chain.edges().into_iter().enumerate() {
        let (from, to) = (pairs[i], pairs[(i + 1) % n]);
        let face = match (from[0] == from[1], to[0] == to[1]) {
            (true, true) => return Err(Error::refused("a bevel of one edge with both ends inside the cage")),
            (true, false) => vec![from[0], to[1], to[0]],
            (false, true) => vec![from[1], to[0], from[0]],
            (false, false) => vec![from[1], to[1], to[0], from[0]],
        };
        if let Some(sharp) = result.creases.remove(&edge(a, b)) {
            result.creases.insert(edge(from[0], to[0]), sharp);
            result.creases.insert(edge(from[1], to[1]), sharp);
        }
        strip.push(result.faces.len() as u32);
        result.faces.push(face);
    }
    result.check()?;
    let points = (cage.points.len() as u32..result.points.len() as u32).collect();
    Ok(Changed { cage: result, points, faces: strip })
}
