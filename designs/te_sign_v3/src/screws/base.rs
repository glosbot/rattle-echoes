// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The places of the screws that hold the panels base.

use super::top::{candidates, rounded};
use super::{APART, BASE_INSET, FROM_LIGHT, FROM_SEAM, KeepOut, Site, clear_of};
use crate::plane::{Line, Point, contains, distance, foot, meeting, sides};
use crate::rings::{inset, length, longest, ring, spread};
use crate::walls::HALVES;
use cad::python::{hypot, text};
use cad::{Result, Stop};

/// How many there are in each half.
const COUNT: usize = 4;

/// A strip that ends this close to the ring still counts as one that reaches it.
const REACH: f64 = 60.0;

/// Where the strips of the panels base meet the ring of the base screws, in half A and in half B, in their order around the
/// ring. A screw under a strip has solid wood on both sides.
pub(super) fn nodes(site: &Site) -> Result<[Vec<Point>; 2]> {
    let ring = inset(site.outline, BASE_INSET)?;
    let mut nodes: Vec<Point> = Vec::new();
    for strip in site.strips.iter().filter_map(|strip| lengthened(*strip)) {
        for side in sides(&ring) {
            if let Some(meeting) = meeting(strip, side, 1e-15)
                && clear_of(meeting.at, &nodes, 1.0)
            {
                nodes.push(meeting.at);
            }
        }
    }
    let mut nodes: Vec<(f64, Point)> = nodes.into_iter().map(|node| (way_around(&ring, node), node)).collect();
    nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A node on the seam is in no half.
    let half = |this: usize| {
        let inside = |half: usize, node: Point| contains(&site.halves[half], node);
        nodes.iter().map(|(_, node)| *node).filter(|node| inside(this, *node) && !inside(1 - this, *node)).collect()
    };
    Ok([half(0), half(1)])
}

fn lengthened(strip: Line) -> Option<Line> {
    let (from, to) = strip;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = hypot(dx, dy);
    let (x, y) = (dx / long * REACH, dy / long * REACH);
    (long > 1e-9).then_some(((from.0 - x, from.1 - y), (to.0 + x, to.1 + y)))
}

/// How far around a ring the place is that is nearest to a point.
fn way_around(ring: &[Point], point: Point) -> f64 {
    let (mut passed, mut best) = (0.0, (f64::INFINITY, 0.0));
    for side in sides(ring) {
        let (foot, long) = (foot(point, side), distance(side.0, side.1));
        if foot.distance < best.0 {
            best = (foot.distance, passed + foot.part.clamp(0.0, 1.0) * long);
        }
        passed += long;
    }
    best.1
}

/// The screws of each half: first under the strips, and the rest anywhere on the ring.
pub(super) fn places(
    site: &Site,
    keep_out: &KeepOut,
    nodes: &[Vec<Point>; 2],
    top: &[Vec<Point>; 2],
) -> Result<[Vec<Point>; 2]> {
    let lines = ring(site.outline, site.seam, site.halves, BASE_INSET)?;
    let half = |half: usize| -> Result<Vec<Point>> {
        let mut places: Vec<Point> = Vec::new();
        for node in &nodes[half] {
            let free = keep_out.reason(half, *node).is_none() && clear_of(*node, &top[half], APART);
            if free && clear_of(*node, &places, APART) {
                places.push(*node);
            }
        }
        if places.len() > COUNT {
            places = farthest_apart(&places);
        }
        if places.len() < COUNT {
            fill_up(&mut places, half, &lines[half], keep_out, nodes, top)?;
        }
        Ok(rounded(&places))
    };
    Ok([half(0)?, half(1)?])
}

/// Adds screws along the ring, clear of all strips, until there are enough.
fn fill_up(
    places: &mut Vec<Point>,
    half: usize,
    lines: &[Vec<Point>],
    keep_out: &KeepOut,
    nodes: &[Vec<Point>; 2],
    top: &[Vec<Point>; 2],
) -> Result<()> {
    let name = HALVES[half];
    let line =
        longest(lines).ok_or_else(|| Stop::value(format!("place_base_fasteners: half {name} has no centerline")))?;
    let apart = f64::max(APART, length(line) / (COUNT as f64 * 2.0));
    let mut last = "ok";
    for place in spread(line, candidates(COUNT))? {
        if places.len() == COUNT {
            break;
        }
        let reason = keep_out.reason(half, place).or_else(|| {
            if !clear_of(place, &top[half], APART) {
                Some("tier1")
            } else if !nodes.iter().all(|nodes| clear_of(place, nodes, APART)) {
                Some("node")
            } else {
                None
            }
        });
        match reason {
            Some(reason) => last = reason,
            None if clear_of(place, places, apart) => places.push(place),
            None => {}
        }
    }
    if places.len() < COUNT {
        let apart = text(APART);
        return Err(Stop::value(format!(
            "place_base_fasteners: half {name} could only seat {} of {COUNT} base fasteners without violating a keep-out \
             (last blocked by: {last}; seam>={}, led>={}, dowel>={apart}, tier1>={apart}, node>={apart}, outside cavity) \
             — relax a keep-out or reduce the count",
            places.len(),
            text(FROM_SEAM),
            text(FROM_LIGHT)
        )));
    }
    Ok(())
}

/// As many of these places as there are screws, spread out: the first one, and then always the one that is farthest from
/// those taken.
fn farthest_apart(places: &[Point]) -> Vec<Point> {
    let mut left = places.to_vec();
    let mut taken = vec![left.remove(0)];
    while taken.len() < COUNT && !left.is_empty() {
        let mut best = (0, -1.0);
        for (index, place) in left.iter().enumerate() {
            let away = taken.iter().map(|other| distance(*place, *other)).fold(f64::INFINITY, f64::min);
            if away > best.1 {
                best = (index, away);
            }
        }
        taken.push(left.remove(best.0));
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::super::tests::SQUARE;
    use super::*;

    #[test]
    fn a_node_is_where_a_strip_meets_the_ring() {
        let square = SQUARE();
        let [a, b] = nodes(&square.site()).unwrap();
        // Around the ring from its lower left corner: the lower side first, then the left side.
        assert_eq!(a.len(), 2);
        assert!(distance(a[0], (400.0, 24.9)) < 1e-9 && distance(a[1], (24.9, 500.0)) < 1e-9);
        assert!(b.len() == 1 && distance(b[0], (1975.1, 500.0)) < 1e-9);
    }

    #[test]
    fn too_many_nodes_are_thinned_out() {
        let row: Vec<Point> = (0..9).map(|step| (step as f64 * 100.0, 0.0)).collect();
        assert_eq!(farthest_apart(&row), [(0.0, 0.0), (800.0, 0.0), (400.0, 0.0), (200.0, 0.0)]);
    }
}
