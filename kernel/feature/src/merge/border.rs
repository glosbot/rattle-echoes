// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is left of the borders of several faces when they become one.

use super::side::Chain;
use crate::checks::missing;
use body::Topology;
use geom::Segment;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

/// An edge as the group walks it, the group on its left seen from outside: its number, and whether from start to end.
pub(super) type Walk = (u32, bool);

/// The loops around the group.
pub(super) struct Border {
    pub loops: Vec<Vec<Walk>>,
}

impl Border {
    /// The edges that only one side of the group walks, put together into loops. Refused when the faces do not hang
    /// together.
    pub fn new(topology: &Topology, group: &[u32]) -> Result<Border> {
        let mut walks: BTreeMap<u32, Vec<(bool, usize)>> = BTreeMap::new();
        for (own, &face) in group.iter().enumerate() {
            for (edge, back) in topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges) {
                walks.entry(*edge).or_default().push((!back, own));
            }
        }
        check_together(group, &walks)?;
        let mut waiting: BTreeMap<u32, Vec<Walk>> = BTreeMap::new();
        let mut loops = Vec::new();
        for (&edge, own) in walks.iter().filter(|(_, own)| own.len() == 1) {
            match corners(topology, (edge, own[0].0)) {
                None => loops.push(vec![(edge, own[0].0)]),
                Some([from, _]) => waiting.entry(from).or_default().push((edge, own[0].0)),
            }
        }
        if let Some((corner, _)) = waiting.iter().find(|(_, walks)| walks.len() > 1) {
            let p = topology.corners[*corner as usize];
            return Err(missing(&format!("a group of faces whose border touches itself near {}", place(p))));
        }
        while let Some((&start, _)) = waiting.first_key_value() {
            let (mut own, mut at) = (Vec::new(), start);
            while let Some(walk) = waiting.remove(&at).and_then(|mut walks| walks.pop()) {
                own.push(walk);
                at = corners(topology, walk).map_or(at, |[_, to]| to);
            }
            if at != start {
                return Err(Error::broken("the border of the faces does not close"));
            }
            loops.push(own);
        }
        Ok(Border { loops })
    }

    /// A loop as curves in the order and the direction in which it is walked.
    pub fn chain(&self, topology: &Topology, number: usize) -> Result<Chain> {
        let run = |&(edge, forward): &Walk| -> Segment {
            let curve = &topology.edges[edge as usize].curve;
            if forward { curve.clone() } else { curve.reversed() }
        };
        Chain::new(self.loops[number].iter().map(run).collect(), true)
    }
}

fn corners(topology: &Topology, (edge, forward): Walk) -> Option<[u32; 2]> {
    let ends = topology.edges[edge as usize].corners?;
    Some(if forward { ends } else { [ends[1], ends[0]] })
}

fn check_together(group: &[u32], walks: &BTreeMap<u32, Vec<(bool, usize)>>) -> Result<()> {
    let mut reached = vec![false; group.len()];
    reached[0] = true;
    let mut open = vec![0];
    while let Some(face) = open.pop() {
        for (_, other) in walks.values().filter(|own| own.iter().any(|(_, own)| *own == face)).flatten() {
            if !reached[*other] {
                reached[*other] = true;
                open.push(*other);
            }
        }
    }
    match (0..group.len()).find(|face| !reached[*face]) {
        Some(face) => Err(Error::refused(format!(
            "faces {} and {} do not hang together over edges of the group",
            group[0], group[face]
        ))),
        None => Ok(()),
    }
}

pub(super) fn place(p: Vec3) -> String {
    format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z)
}

/// Where a loop may be divided into four sides: how it turns there, and the part of its length.
struct Corner {
    /// The angle inside of the group, a right one for a corner of a rectangle.
    angle: f64,
    share: f64,
}

/// More corners than this are not tried; those farthest from a right angle are left out.
const MOST: usize = 20;
/// So many places of a loop without enough corners are tried.
const EVEN: usize = 16;

/// How sharply a loop turns at its stops, as the angles inside of the group, and where the stops lie.
fn corners_of(chain: &Chain, front: &dyn Fn(Vec3) -> Vec3) -> Vec<Corner> {
    let stops = chain.stops();
    let mut corners = Vec::new();
    for (stop, &share) in stops[..stops.len() - 1].iter().enumerate() {
        let Some([one, two]) = chain.ways(stop) else { continue };
        let turn = one.cross(two).dot(front(chain.point(share))).atan2(one.dot(two));
        if turn.abs() > 0.1 {
            corners.push(Corner { angle: PI - turn, share });
        }
    }
    corners
}

/// Whether a loop has too few corners for a rectangle.
pub(super) fn is_round(chain: &Chain, front: &dyn Fn(Vec3) -> Vec3) -> bool {
    corners_of(chain, front).iter().filter(|corner| corner.angle < 0.9 * PI).count() < 3
}

/// A loop as the four sides of a rectangle, each in the direction in which the loop is walked. The best corners are those
/// with nearly right angles that make opposite sides about equally long. `front` says how the group looks near a place.
pub(super) fn sides(chain: &Chain, front: &dyn Fn(Vec3) -> Vec3) -> Result<[Chain; 4]> {
    let mut corners = corners_of(chain, front);
    corners.sort_by(|a, b| (a.angle - FRAC_PI_2).abs().total_cmp(&(b.angle - FRAC_PI_2).abs()));
    corners.truncate(MOST);
    if corners.iter().filter(|corner| corner.angle < 0.9 * PI).count() < 4 {
        corners.extend((0..EVEN).map(|k| Corner { angle: PI, share: k as f64 / EVEN as f64 }));
    }
    corners.sort_by(|a, b| a.share.total_cmp(&b.share));
    corners.dedup_by(|b, a| {
        let is_same = b.share - a.share < 1e-3;
        if is_same && (b.angle - FRAC_PI_2).abs() < (a.angle - FRAC_PI_2).abs() {
            std::mem::swap(a, b);
        }
        is_same
    });
    let bad = |corner: &Corner| ((corner.angle - FRAC_PI_2) / FRAC_PI_2).powi(2);
    let mut best = (f64::INFINITY, [0; 4]);
    let count = corners.len();
    for a in 0..count {
        for b in a + 1..count {
            for c in b + 1..count {
                for d in c + 1..count {
                    let own = [a, b, c, d];
                    let at = own.map(|k| corners[k].share);
                    let long = [at[1] - at[0], at[2] - at[1], at[3] - at[2], at[0] + 1.0 - at[3]];
                    let uneven = (long[0] / long[2]).ln().powi(2) + (long[1] / long[3]).ln().powi(2);
                    let cost = own.iter().map(|k| bad(&corners[*k])).sum::<f64>() + 0.5 * uneven;
                    if cost < best.0 {
                        best = (cost, own);
                    }
                }
            }
        }
    }
    if !best.0.is_finite() {
        return Err(missing("a group of faces whose border has no four places for the corners of a surface"));
    }
    // The places without a stop get one
    let mut whole = chain.clone();
    let shares = best.1.map(|k| corners[k].share);
    for share in shares {
        if !whole.stops().iter().any(|stop| (stop - share).abs() < 1e-9) {
            whole = whole.cut(share)?;
        }
    }
    let stops = whole.stops();
    let near = |share: f64| {
        let far = |k: &usize| (stops[*k] - share).abs();
        (0..stops.len() - 1).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
    };
    let pieces = whole.split(&shares.map(near))?;
    <[Chain; 4]>::try_from(pieces).map_err(|_| Error::broken("a border without four sides"))
}

/// The second of two loops around a ring, turned so that it runs beside the first and begins opposite its start.
pub(super) fn beside(first: &Chain, second: &Chain) -> Result<Chain> {
    const TRIES: usize = 96;
    let second = second.reversed();
    let share = |k: usize| k as f64 / TRIES as f64;
    let own: Vec<Vec3> = (0..TRIES).map(|k| first.point(share(k))).collect();
    let other: Vec<Vec3> = (0..TRIES).map(|k| second.point(share(k))).collect();
    // What the loops lie apart from each other does not count, only how they are turned
    let middle = |all: &[Vec3]| all.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / TRIES as f64;
    let apart = middle(&other) - middle(&own);
    let cost = |shift: usize| -> f64 {
        (0..TRIES).map(|k| (other[(k + shift) % TRIES] - own[k] - apart).length().powi(2)).sum()
    };
    let best = (0..TRIES).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(0);
    // Between two tries the smallest cost is that of a parabola
    let [before, here, behind] = [TRIES - 1, 0, 1].map(|step| cost((best + step) % TRIES));
    let bend = before - 2.0 * here + behind;
    let more = if bend > 0.0 { (0.5 * (before - behind) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    second.begun((best as f64 + more) / TRIES as f64, 0.75 / TRIES as f64)
}
