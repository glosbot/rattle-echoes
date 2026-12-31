// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that a file has twice, once for each of the two faces beside them.

use super::shape::Found;
use crate::exact::{Body, Loop};
use geom::Segment;
use num::Vec3;
use std::collections::BTreeMap;

/// Edges farther apart than this are never one, whatever the file says about itself, in millimetres.
pub const MOST: f64 = 0.01;
/// At so many places between their ends two edges are compared.
const LOOKS: usize = 7;

/// What `join` has done.
pub struct Joined {
    /// How many edges went away.
    pub count: usize,
    /// The largest distance between two that became one, in millimetres.
    pub gap: f64,
    /// The new number of every edge and corner.
    pub edges: Vec<u32>,
    pub corners: Vec<u32>,
}

/// Makes one edge of two that lie within `limit` of each other and have one face each, among the faces from `first` on.
/// Their corners become one, too.
pub fn join(body: &mut Body, first: usize, limit: f64) -> Joined {
    let mut walks: BTreeMap<u32, usize> = BTreeMap::new();
    for border in body.faces[first..].iter().flat_map(|face| &face.loops) {
        if let Loop::Edges(sides) = border {
            sides.iter().for_each(|side| *walks.entry(side.edge).or_default() += 1);
        }
    }
    let alone: Vec<u32> = walks.into_iter().filter(|(_, count)| *count == 1).map(|(edge, _)| edge).collect();
    let place = near(body, &alone, limit);
    let mut edges: Vec<u32> = (0..body.edges.len() as u32).collect();
    let mut turned = vec![false; edges.len()];
    let (mut count, mut gap) = (0, 0.0f64);
    let mut by_ends: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
    for &number in &alone {
        let edge = &body.edges[number as usize];
        let [start, end] = [edge.start, edge.end].map(|corner| place[corner as usize]);
        by_ends.entry([start.min(end), start.max(end)]).or_default().push(number);
    }
    for same in by_ends.values() {
        let mut free = same.clone();
        while let Some(one) = free.pop() {
            let beside = |other: &u32| apart(&body.edges[one as usize].curve, &body.edges[*other as usize].curve);
            let nearest = free.iter().map(|other| (beside(other), *other)).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((far, other)) = nearest.filter(|(far, _)| *far <= limit) else { continue };
            free.retain(|edge| *edge != other);
            let (keep, gone) = (one.min(other), one.max(other));
            edges[gone as usize] = keep;
            turned[gone as usize] = is_against(&body.edges[keep as usize].curve, &body.edges[gone as usize].curve);
            (count, gap) = (count + 1, gap.max(far));
        }
    }
    for border in body.faces.iter_mut().flat_map(|face| &mut face.loops) {
        match border {
            Loop::Corner(corner) => *corner = place[*corner as usize],
            Loop::Edges(sides) => {
                for side in sides {
                    side.forward ^= turned[side.edge as usize];
                    side.edge = edges[side.edge as usize];
                }
            }
        }
    }
    for edge in &mut body.edges {
        (edge.start, edge.end) = (place[edge.start as usize], place[edge.end as usize]);
        let ends = [(edge.curve.start_point(), edge.start), (edge.curve.end_point(), edge.end)];
        for (p, corner) in ends {
            body.gap = body.gap.max((p - body.corners[corner as usize]).length());
        }
    }
    let kept = compact(body);
    let edges = edges.iter().map(|edge| kept.0[*edge as usize]).collect();
    let corners = place.iter().map(|corner| kept.1[*corner as usize]).collect();
    Joined { count, gap, edges, corners }
}

/// For every corner the first one near it, among the ends of these edges.
fn near(body: &Body, edges: &[u32], limit: f64) -> Vec<u32> {
    let mut place: Vec<u32> = (0..body.corners.len() as u32).collect();
    let mut ends: Vec<u32> =
        edges.iter().flat_map(|edge| [body.edges[*edge as usize].start, body.edges[*edge as usize].end]).collect();
    ends.sort_unstable();
    ends.dedup();
    let at = |corner: u32| body.corners[corner as usize];
    ends.sort_by(|a, b| at(*a).x.total_cmp(&at(*b).x).then(a.cmp(b)));
    for (i, &corner) in ends.iter().enumerate() {
        for &other in ends[..i].iter().rev().take_while(|other| at(corner).x - at(**other).x <= limit) {
            if (at(corner) - at(other)).length() <= limit {
                let [mut a, mut b] = [corner, other];
                while place[a as usize] != a {
                    a = place[a as usize];
                }
                while place[b as usize] != b {
                    b = place[b as usize];
                }
                place[a.max(b) as usize] = a.min(b);
            }
        }
    }
    for i in 0..place.len() {
        // Always a smaller number, whose own place is known already
        place[i] = place[place[i] as usize];
    }
    place
}

/// Places between the ends of a curve.
fn looks(curve: &Segment) -> impl Iterator<Item = Vec3> + '_ {
    let at = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / (LOOKS + 1) as f64;
    (1..=LOOKS).map(move |i| curve.curve.point(at(i)))
}

/// The largest distance between two curves, at some places.
fn apart(a: &Segment, b: &Segment) -> f64 {
    let far = |from: &Segment, to: &Segment| {
        looks(from).map(|p| (to.curve.point(to.nearest(p)) - p).length()).fold(0.0, f64::max)
    };
    far(a, b).max(far(b, a))
}

/// Whether two curves that lie beside each other run in opposite directions.
fn is_against(a: &Segment, b: &Segment) -> bool {
    let way = |curve: &Segment, t: f64| {
        let step = (curve.end - curve.start) * 1e-4;
        curve.curve.point(t + step) - curve.curve.point(t - step)
    };
    let middle = (a.start + a.end) / 2.0;
    way(a, middle).dot(way(b, b.nearest(a.curve.point(middle)))) < 0.0
}

/// Takes edges and corners without a face out of the tables. The answer holds the new number of each.
fn compact(body: &mut Body) -> (Vec<u32>, Vec<u32>) {
    let mut used = vec![false; body.edges.len()];
    let mut corners = vec![false; body.corners.len()];
    for border in body.faces.iter().flat_map(|face| &face.loops) {
        match border {
            Loop::Corner(corner) => corners[*corner as usize] = true,
            Loop::Edges(sides) => sides.iter().for_each(|side| used[side.edge as usize] = true),
        }
    }
    for (edge, _) in body.edges.iter().zip(&used).filter(|(_, used)| **used) {
        corners[edge.start as usize] = true;
        corners[edge.end as usize] = true;
    }
    let numbers = |used: &[bool]| {
        let mut next = 0;
        let mut number = |used: &bool| {
            let own = next;
            next += u32::from(*used);
            own
        };
        used.iter().map(&mut number).collect::<Vec<u32>>()
    };
    let result = (numbers(&used), numbers(&corners));
    let mut i = 0;
    body.edges.retain(|_| {
        i += 1;
        used[i - 1]
    });
    i = 0;
    body.corners.retain(|_| {
        i += 1;
        corners[i - 1]
    });
    for edge in &mut body.edges {
        (edge.start, edge.end) = (result.1[edge.start as usize], result.1[edge.end as usize]);
    }
    for border in body.faces.iter_mut().flat_map(|face| &mut face.loops) {
        match border {
            Loop::Corner(corner) => *corner = result.1[*corner as usize],
            Loop::Edges(sides) => sides.iter_mut().for_each(|side| side.edge = result.0[side.edge as usize]),
        }
    }
    result
}

/// The same for a body whose records are known.
pub fn without_unused(found: &mut Found) {
    let walked = |body: &Body| -> Vec<u32> {
        let sides = body.faces.iter().flat_map(|face| &face.loops);
        sides
            .flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] })
            .map(|s| s.edge)
            .collect()
    };
    let used = walked(&found.body);
    let ends: Vec<u32> = found
        .body
        .edges
        .iter()
        .enumerate()
        .filter(|(i, _)| used.contains(&(*i as u32)))
        .flat_map(|(_, edge)| [edge.start, edge.end])
        .collect();
    let (edges, corners) = compact(&mut found.body);
    found.edges.retain(|_, edge| used.contains(edge));
    found.edges.values_mut().for_each(|edge| *edge = edges[*edge as usize]);
    found.corners.retain(|_, corner| ends.contains(corner));
    found.corners.values_mut().for_each(|corner| *corner = corners[*corner as usize]);
    found.traces.iter_mut().for_each(|trace| trace.edge = edges[trace.edge as usize]);
}
