// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! More points and faces in a cage, without moving its surface of flat faces: new points on edges, cuts through faces,
//! loops around a ring, faces in rows and columns. New edges across a face are smooth; the pieces of a divided edge keep
//! its sharpness.

use crate::cage::{Cage, edge};
use crate::choose::{Chain, beside, chosen_faces, edge_ring};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The most parts into which one side of a face is divided.
const MOST_PARTS: u32 = 64;
/// The most faces that a division may make.
const MOST_FACES: usize = 1_000_000;

/// A cage with what was added to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    /// The new cage. Old points keep their numbers, old faces too (a cut face keeps it for one of its pieces).
    pub cage: Cage,
    /// The new points.
    pub points: Vec<u32>,
    /// The new faces, after the old ones.
    pub faces: Vec<u32>,
}

/// A cage with new loops of edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Loops {
    /// The new cage. Old points keep their numbers.
    pub cage: Cage,
    /// One chain of new points for each share, in the order of the ring.
    pub loops: Vec<Chain>,
    /// The new faces.
    pub faces: Vec<u32>,
}

/// The new points of each divided edge: the share from the smaller number, and the point.
type Split = BTreeMap<[u32; 2], Vec<(f64, u32)>>;

/// Puts points on edges, at shares (rising, from the smaller number), as further corners of the faces beside them.
fn split(cage: &Cage, plan: &BTreeMap<[u32; 2], Vec<f64>>) -> (Cage, Split) {
    let mut result = cage.clone();
    let mut new = Split::new();
    for (&[a, b], shares) in plan {
        let (from, to) = (cage.points[a as usize], cage.points[b as usize]);
        let sharp = result.creases.remove(&[a, b]);
        let mut at = a;
        let points = new.entry([a, b]).or_default();
        for &share in shares {
            let point = result.points.len() as u32;
            result.points.push(from + (to - from) * share);
            points.push((share, point));
            if let Some(s) = sharp {
                result.creases.insert(edge(at, point), s);
            }
            at = point;
        }
        if let Some(s) = sharp {
            result.creases.insert(edge(at, b), s);
        }
    }
    for (number, face) in cage.faces.iter().enumerate() {
        let mut corners = Vec::new();
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            corners.push(a);
            corners.extend(side(&new, a, b).iter().map(|p| p.1));
        }
        result.faces[number] = corners;
    }
    (result, new)
}

/// The new points between two corners, from the first to the second, with their shares from the first.
fn side(split: &Split, a: u32, b: u32) -> Vec<(f64, u32)> {
    let Some(points) = split.get(&edge(a, b)) else { return Vec::new() };
    if a < b { points.clone() } else { points.iter().rev().map(|&(s, p)| (1.0 - s, p)).collect() }
}

/// Makes rows and columns out of a face with the four corners `c` whose sides carry the points of `split`, opposite sides
/// at the same places.
fn grid(cage: &mut Cage, face: u32, c: [u32; 4], split: &Split) -> Vec<u32> {
    let full = |a: u32, b: u32| {
        let mut all = vec![(0.0, a)];
        all.extend(side(split, a, b));
        all.push((1.0, b));
        all
    };
    let (bottom, right, top, left) = (full(c[0], c[1]), full(c[1], c[2]), full(c[2], c[3]), full(c[3], c[0]));
    let (n, m) = (bottom.len() - 1, right.len() - 1);
    let at: [Vec3; 4] = c.map(|i| cage.points[i as usize]);
    let mut rows = Vec::new();
    for j in 0..=m {
        let mut row = Vec::new();
        for i in 0..=n {
            row.push(if j == 0 {
                bottom[i].1
            } else if j == m {
                top[n - i].1
            } else if i == 0 {
                left[m - j].1
            } else if i == n {
                right[j].1
            } else {
                let (u, v) = (bottom[i].0, right[j].0);
                let low = at[0] + (at[1] - at[0]) * u;
                let high = at[3] + (at[2] - at[3]) * u;
                cage.points.push(low + (high - low) * v);
                cage.points.len() as u32 - 1
            });
        }
        rows.push(row);
    }
    let mut new = Vec::new();
    for j in 0..m {
        for i in 0..n {
            let quad = vec![rows[j][i], rows[j][i + 1], rows[j + 1][i + 1], rows[j + 1][i]];
            if i == 0 && j == 0 {
                cage.faces[face as usize] = quad;
            } else {
                new.push(cage.faces.len() as u32);
                cage.faces.push(quad);
            }
        }
    }
    new
}

fn done(cage: Cage, old_points: usize, faces: Vec<u32>) -> Result<Changed> {
    cage.check()?;
    let points = (old_points as u32..cage.points.len() as u32).collect();
    Ok(Changed { cage, points, faces })
}

/// A new point on an edge, at a share (above 0, below 1) of the way from the smaller number to the larger one. The faces
/// beside the edge get it as a further corner.
pub fn insert_point(cage: &Cage, at: [u32; 2], share: f64) -> Result<Changed> {
    cage.check()?;
    beside(&cage.edge_faces(), at)?;
    if !(share > 0.0 && share < 1.0) {
        return Err(Error::refused("a new point lies at a share above 0 and below 1 of its edge"));
    }
    let (result, _) = split(cage, &BTreeMap::from([(edge(at[0], at[1]), vec![share])]));
    done(result, cage.points.len(), Vec::new())
}

/// New loops of edges across the whole ring of an edge (see `edge_ring`), at shares of the way (above 0, below 1,
/// rising) from the side of the smaller number of the given edge to the side of the larger one, the same way through the
/// whole ring. Where the ring ends at a face without four corners, that face gets the points as further corners.
/// Not done: a ring whose strip of faces crosses itself.
pub fn insert_loop(cage: &Cage, start: [u32; 2], shares: &[f64]) -> Result<Loops> {
    let ring = edge_ring(cage, start)?;
    if shares.is_empty() || shares.len() >= MOST_PARTS as usize {
        return Err(Error::refused(format!("between 1 and {} loops can be put in at once", MOST_PARTS - 1)));
    }
    if !(shares[0] > 0.0 && shares[shares.len() - 1] < 1.0 && shares.windows(2).all(|w| w[0] < w[1])) {
        return Err(Error::refused("the shares of new loops rise, above 0 and below 1"));
    }
    let strip: BTreeSet<u32> = ring.faces.iter().copied().collect();
    if strip.len() != ring.faces.len() {
        return Err(Error::limit("a new loop through a strip of faces that crosses itself"));
    }
    let plan = ring
        .edges
        .iter()
        .map(|&[a, b]| {
            let from_small = if a < b { shares.to_vec() } else { shares.iter().rev().map(|s| 1.0 - s).collect() };
            (edge(a, b), from_small)
        })
        .collect();
    let (mut result, new) = split(cage, &plan);
    let mut faces = Vec::new();
    for &face in &strip {
        let c = &cage.faces[face as usize];
        faces.extend(grid(&mut result, face, [c[0], c[1], c[2], c[3]], &new));
    }
    result.check()?;
    let loops = (0..shares.len())
        .map(|k| {
            let points = ring.edges.iter().map(|&[a, b]| side(&new, a, b)[k].1).collect();
            Chain { points, closed: ring.closed }
        })
        .collect();
    Ok(Loops { cage: result, loops, faces })
}

/// Cuts a face in two along a new edge between two of its corners, which are not next to each other. The face keeps its
/// number for the piece from `a` to `b`; the piece from `b` to `a` is new.
pub fn cut_face(cage: &Cage, face: u32, a: u32, b: u32) -> Result<Changed> {
    cage.check()?;
    chosen_faces(cage, &[face])?;
    let mut result = cage.clone();
    let corners = &cage.faces[face as usize];
    let n = corners.len();
    let (Some(i), Some(j)) = (corners.iter().position(|p| *p == a), corners.iter().position(|p| *p == b)) else {
        return Err(Error::refused(format!("{a} and {b} are not both corners of face {face}")));
    };
    let span = (j + n - i) % n;
    if span < 2 || span > n - 2 {
        return Err(Error::refused(format!("{a} and {b} are the same corner or next to each other")));
    }
    if cage.edge_faces().contains_key(&edge(a, b)) {
        return Err(Error::refused(format!("there is an edge {a}-{b} already")));
    }
    result.faces[face as usize] = (0..=span).map(|k| corners[(i + k) % n]).collect();
    result.faces.push((0..=n - span).map(|k| corners[(j + k) % n]).collect());
    done(result, cage.points.len(), vec![cage.faces.len() as u32])
}

/// A cut through several faces, from place to place. A place is an edge and a share of the way from its smaller number
/// to its larger one (0 and 1 are the points themselves). Each two places that follow each other lie on one face, which is
/// cut between them; with `closed` also the last and the first.
pub fn cut_faces(cage: &Cage, places: &[([u32; 2], f64)], closed: bool) -> Result<Changed> {
    cage.check()?;
    if places.len() < 2 || (closed && places.len() < 3) {
        return Err(Error::refused("a cut goes through two places or more, a closed one through three"));
    }
    let edges = cage.edge_faces();
    let mut plan: BTreeMap<[u32; 2], Vec<f64>> = BTreeMap::new();
    for &(e, share) in places {
        beside(&edges, e)?;
        if !(0.0..=1.0).contains(&share) {
            return Err(Error::refused("a place of a cut lies at a share from 0 to 1 of its edge"));
        }
        if share > 0.0 && share < 1.0 {
            plan.entry(edge(e[0], e[1])).or_default().push(share);
        }
    }
    for shares in plan.values_mut() {
        shares.sort_by(f64::total_cmp);
        shares.dedup();
    }
    let (mut result, new) = split(cage, &plan);
    let points: Vec<u32> = places
        .iter()
        .map(|&(e, share)| {
            let [a, b] = edge(e[0], e[1]);
            let found = new.get(&[a, b]).and_then(|all| all.iter().find(|p| p.0 == share));
            found.map_or(if share == 0.0 { a } else { b }, |p| p.1)
        })
        .collect();
    let mut faces = Vec::new();
    let pairs = if closed { points.len() } else { points.len() - 1 };
    for k in 0..pairs {
        let (a, b) = (points[k], points[(k + 1) % points.len()]);
        let apart = |face: &Vec<u32>| {
            let at = |p: u32| face.iter().position(|c| *c == p);
            let (Some(i), Some(j)) = (at(a), at(b)) else { return false };
            let span = (j + face.len() - i) % face.len();
            span >= 2 && span <= face.len() - 2
        };
        let Some(face) = result.faces.iter().position(apart) else {
            return Err(Error::refused(format!(
                "places {k} and {} of the cut do not lie across one face",
                (k + 1) % points.len()
            )));
        };
        let changed = cut_face(&result, face as u32, a, b)?;
        faces.extend(changed.faces);
        result = changed.cage;
    }
    done(result, cage.points.len(), faces)
}

/// Divides faces with four corners into `parts[0]` by `parts[1]` faces (1 to 64 each, not both 1), flat between their
/// sides. `parts[0]` counts along the side from the first corner to the second of the chosen face with the smallest number;
/// the other chosen faces that hang on it through edges take their direction from it. Faces beside get the new points as
/// further corners, so nothing is left open. Refused: a face without four corners, and with two different numbers a set of
/// faces in which the directions do not agree (three faces around a point).
pub fn divide_faces(cage: &Cage, faces: &[u32], parts: [u32; 2]) -> Result<Changed> {
    cage.check()?;
    let chosen = chosen_faces(cage, faces)?;
    if parts.iter().any(|&n| n == 0 || n > MOST_PARTS) || parts == [1, 1] {
        return Err(Error::refused(format!("a face is divided into 1 to {MOST_PARTS} parts each way, not 1 by 1")));
    }
    if chosen.len() * parts[0] as usize * parts[1] as usize > MOST_FACES {
        return Err(Error::limit("a division into more than a million faces"));
    }
    if let Some(f) = chosen.iter().find(|&&f| cage.faces[f as usize].len() != 4) {
        return Err(Error::refused(format!("face {f} does not have four corners")));
    }
    let edges = cage.edge_faces();
    let mut count: BTreeMap<[u32; 2], u32> = BTreeMap::new();
    // Whether the first direction of a face is its side from corner 1 to 2
    let mut turned: BTreeMap<u32, bool> = BTreeMap::new();
    for &first in &chosen {
        if turned.contains_key(&first) {
            continue;
        }
        turned.insert(first, false);
        let mut waiting = vec![first];
        while let Some(face) = waiting.pop() {
            for (k, [a, b]) in cage.sides(face).enumerate() {
                let n = parts[(k + usize::from(turned[&face])) % 2];
                let e = edge(a, b);
                if count.insert(e, n).is_some_and(|old| old != n) {
                    return Err(Error::refused(format!(
                        "the rows and columns of the chosen faces do not agree at the edge {a}-{b}"
                    )));
                }
                for &other in edges[&e].iter().filter(|o| chosen.contains(o)) {
                    if turned.contains_key(&other) {
                        continue;
                    }
                    let at = cage.sides(other).position(|[c, d]| edge(c, d) == e).unwrap_or(0);
                    turned.insert(other, parts[at % 2] != n);
                    waiting.push(other);
                }
            }
        }
    }
    let plan = count
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(e, n)| (e, (1..n).map(|i| f64::from(i) / f64::from(n)).collect()))
        .collect();
    let (mut result, new) = split(cage, &plan);
    let mut added = Vec::new();
    for &face in &chosen {
        let c = &cage.faces[face as usize];
        added.extend(grid(&mut result, face, [c[0], c[1], c[2], c[3]], &new));
    }
    done(result, cage.points.len(), added)
}

/// Every face with n corners into n faces with four, from its middle to the middles of its sides. Nothing is smoothed: the
/// faces stay where they were (unlike `Cage::refined`). Old points keep their numbers, sharp points stay, the halves of
/// sharp edges are as sharp.
pub fn divide_all_flat(cage: &Cage) -> Result<Changed> {
    cage.check()?;
    if cage.faces.iter().map(Vec::len).sum::<usize>() > MOST_FACES {
        return Err(Error::limit("a division into more than a million faces"));
    }
    let plan = cage.edges().into_iter().map(|e| (e, vec![0.5])).collect();
    let (mut result, new) = split(cage, &plan);
    let mut added = Vec::new();
    for (number, face) in cage.faces.iter().enumerate() {
        let n = face.len();
        let middle = result.points.len() as u32;
        result.points.push(cage.middle(number as u32));
        let half: Vec<u32> = (0..n).map(|i| side(&new, face[i], face[(i + 1) % n])[0].1).collect();
        for i in 0..n {
            let quad = vec![face[i], half[i], middle, half[(i + n - 1) % n]];
            if i == 0 {
                result.faces[number] = quad;
            } else {
                added.push(result.faces.len() as u32);
                result.faces.push(quad);
            }
        }
    }
    done(result, cage.points.len(), added)
}
