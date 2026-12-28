// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is left of the edges and corners of a solid when some of its faces vanish.
//!
//! A rounding whose radius is no larger than the way that it moves has no room left. The two faces beside it then cross
//! each other: its two long edges become one, and its ends become corners. A ball between such roundings becomes a
//! corner as well.

use super::face::Face;
use body::{Edge, Loop, Topology};
use num::{Result, Vec3};

/// What becomes of an edge.
#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Stays,
    /// Its two ends become one corner.
    Shrinks,
    /// It becomes one with another edge, which the face beside it walks backwards or not.
    Joins(u32, bool),
}

/// What is left when faces vanish.
pub(super) struct Left {
    /// Every face keeps its number; those that vanish have no loops any more.
    pub topology: Topology,
    /// Which of its edges are smooth.
    pub smooth: Vec<bool>,
    /// For each old edge its new number; none when it has become a corner.
    pub edges: Vec<Option<u32>>,
    /// For each old corner its new number.
    pub corners: Vec<u32>,
}

/// The edges and corners without the faces that vanish. `smooth` says which of the old edges are smooth.
pub(super) fn without(topology: &Topology, faces: &[Face], smooth: &[bool]) -> Result<Left> {
    let mut fates = vec![Fate::Stays; topology.edges.len()];
    let mut edges = topology.edges.clone();
    let mut smooth = smooth.to_vec();
    let mut pairs = Vec::new();
    for (number, face) in faces.iter().enumerate().filter(|(_, face)| face.vanishes()) {
        let sides: Vec<(u32, bool)> =
            topology.faces[number].loops.iter().flat_map(|border| border.edges.iter().copied()).collect();
        // The edges along which it goes on into faces that stay
        let is_long = |edge: u32| {
            smooth[edge as usize] && other(&topology.edges[edge as usize], number).is_some_and(|f| !faces[f].vanishes())
        };
        let long: Vec<(u32, bool)> = sides.iter().copied().filter(|(edge, _)| is_long(*edge)).collect();
        for (edge, _) in sides.iter().filter(|(edge, _)| !is_long(*edge)) {
            // A closed edge does not shrink to a corner: the face would be a cap or a pipe, not a rounding
            if topology.edges[*edge as usize].corners.is_none() {
                return Err(face.gone());
            }
            let beside = other(&topology.edges[*edge as usize], number);
            if long.is_empty() && !beside.is_some_and(|beside| faces[beside].vanishes()) {
                return Err(face.gone());
            }
            fates[*edge as usize] = Fate::Shrinks;
        }
        match long[..] {
            [] if !sides.is_empty() => {}
            [(one, backwards), (two, _)] => {
                let [a, b] = [one, two].map(|edge| other(&topology.edges[edge as usize], number));
                let (Some(a), Some(b)) = (a, b) else { return Err(face.gone()) };
                if a == b {
                    return Err(face.gone());
                }
                fates[two as usize] = Fate::Joins(one, backwards);
                edges[one as usize].faces = vec![a as u32, b as u32];
                smooth[one as usize] = false;
                pairs.push((number, long[0], long[1]));
            }
            _ => return Err(face.gone()),
        }
    }
    let corners = Corners::new(topology, &fates);
    for (number, one, two) in pairs {
        let [one, two] = [one, two].map(|(edge, backwards)| corners.ends(&topology.edges[edge as usize], backwards));
        let fits = match (one, two) {
            (Some([a, b]), Some([c, d])) => a == d && b == c,
            (None, None) => true,
            _ => false,
        };
        if !fits {
            return Err(faces[number].gone());
        }
    }
    let mut result = Topology { corners: corners.places(topology), ..topology.clone() };
    result.edges.clear();
    let (mut numbers, mut left) = (Vec::with_capacity(edges.len()), Vec::new());
    for (number, edge) in edges.into_iter().enumerate() {
        if fates[number] != Fate::Stays {
            numbers.push(None);
            continue;
        }
        numbers.push(Some(result.edges.len() as u32));
        let ends = corners.ends(&edge, false);
        if let (Some([a, b]), Some([c, d])) = (edge.corners, ends) {
            // The way between two corners that are one now has no length any more
            if a != b && c == d {
                let face = edge.faces.first().map(|face| &faces[*face as usize]);
                return Err(face.map_or_else(|| num::Error::broken("an edge without a face"), Face::gone));
            }
        }
        result.edges.push(Edge { corners: ends, ..edge });
        left.push(smooth[number]);
    }
    for (number, fate) in fates.iter().enumerate() {
        if let Fate::Joins(one, _) = fate {
            numbers[number] = numbers[*one as usize];
        }
    }
    for (number, face) in result.faces.iter_mut().enumerate() {
        if faces[number].vanishes() {
            face.loops.clear();
            continue;
        }
        for border in &mut face.loops {
            border.edges = still(border, &fates, &numbers);
            if border.edges.is_empty() {
                return Err(faces[number].gone());
            }
        }
    }
    Ok(Left { topology: result, smooth: left, edges: numbers, corners: corners.new })
}

/// The face on the other side of an edge.
fn other(edge: &Edge, face: usize) -> Option<usize> {
    edge.faces.iter().map(|other| *other as usize).find(|other| *other != face)
}

/// The edges of a border that are left, with their new numbers.
fn still(border: &Loop, fates: &[Fate], numbers: &[Option<u32>]) -> Vec<(u32, bool)> {
    let left = |&(edge, backwards): &(u32, bool)| match fates[edge as usize] {
        Fate::Stays | Fate::Shrinks => Some((numbers[edge as usize]?, backwards)),
        Fate::Joins(_, backwards) => Some((numbers[edge as usize]?, backwards)),
    };
    border.edges.iter().filter_map(left).collect()
}

/// Which corners become one.
struct Corners {
    /// For each old corner its new number.
    new: Vec<u32>,
    count: usize,
}

impl Corners {
    fn new(topology: &Topology, fates: &[Fate]) -> Corners {
        let mut new: Vec<u32> = (0..topology.corners.len() as u32).collect();
        for (edge, fate) in topology.edges.iter().zip(fates) {
            let Some([a, b]) = edge.corners.filter(|_| *fate == Fate::Shrinks) else { continue };
            let (a, b) = (new[a as usize], new[b as usize]);
            for corner in &mut new {
                if *corner == a.max(b) {
                    *corner = a.min(b);
                }
            }
        }
        let mut firsts: Vec<u32> = new.clone();
        firsts.sort_unstable();
        firsts.dedup();
        for corner in &mut new {
            *corner = firsts.partition_point(|first| first < corner) as u32;
        }
        Corners { new, count: firsts.len() }
    }

    /// Where an edge begins and ends, or the other way round.
    fn ends(&self, edge: &Edge, backwards: bool) -> Option<[u32; 2]> {
        let [a, b] = edge.corners?.map(|corner| self.new[corner as usize]);
        Some(if backwards { [b, a] } else { [a, b] })
    }

    /// The middle of those that become one: near enough to begin the search for the new place there.
    fn places(&self, topology: &Topology) -> Vec<Vec3> {
        let mut sums = vec![(Vec3::ZERO, 0.0); self.count];
        for (corner, place) in self.new.iter().zip(&topology.corners) {
            let (sum, count) = &mut sums[*corner as usize];
            (*sum, *count) = (*sum + *place, *count + 1.0);
        }
        sums.into_iter().map(|(sum, count)| sum / count).collect()
    }
}
