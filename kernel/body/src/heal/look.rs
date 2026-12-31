// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Looks for faults and changes nothing.

use super::map::{Drawn, Map};
use super::outline::{follows, sorted};
use super::soup::{Soup, Way};
use super::{Finding, Kind, LEAST, Limits, cross, kink, seam, small};
use crate::exact;
use geom::Surface;
use num::{Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// All faults of a body that are larger than the limits, face by face, each with its place and its measured size. A free edge
/// counts only in a body that says it is a solid.
///
/// Distances are taken at places along the edges, at least five for each and more for curves with more points; what lies
/// between them can be missed. `limits.reach` does not count here, only that it has to be a possible one.
pub fn look(exact: &exact::Body, limits: &Limits) -> Result<Vec<Finding>> {
    limits.check()?;
    // Every end stays with its corner, however far it is
    let far = Limits { reach: f64::MAX, ..*limits };
    let mut soup = Soup::new(exact, &far)?;
    soup.limits = *limits;
    let mut found = Vec::new();
    let mut add =
        |kind: Kind, face: Option<u32>, place: Vec3, size: f64| found.push(Finding { kind, face, place, size });
    let mut seen = BTreeMap::new();
    for patch in &soup.patches {
        let face = Some(patch.face);
        for way in patch.ways() {
            // A corner and the size of an edge belong to no single face, and are named once
            if seen.insert(way.edge, ()).is_none() {
                for k in 0..2 {
                    let gap = (way.at(k as f64) - soup.at(way.ends[k])).length();
                    if gap > limits.gap {
                        add(Kind::Corner, face, soup.at(way.ends[k]), gap);
                    }
                }
                let length = way.curve.length();
                if length < limits.edge {
                    add(Kind::ShortEdge, face, way.middle(), length);
                }
                for (t, angle) in kink::in_curve(&way.curve, limits.kink)? {
                    add(Kind::KinkedCurve, face, way.curve.curve.point(t), angle.to_degrees());
                }
            }
            let (away, place) = super::settle::off(way, &patch.surface);
            if away > limits.gap {
                add(Kind::Apart, face, place, away);
            }
        }
        let mut whole = true;
        for ring in &patch.rings {
            if follows(&soup, &ring.ways) {
                continue;
            }
            whole = false;
            let ways = &ring.ways;
            let step = |i: usize| (ways[i].at(1.0) - ways[(i + 1) % ways.len()].at(0.0)).length();
            let worst = (0..ways.len()).fold(0, |a, b| if step(b) > step(a) { b } else { a });
            // Every corner has two ends when only the order is wrong
            let mut ends: BTreeMap<usize, usize> = BTreeMap::new();
            ways.iter().flat_map(|way| way.ends).for_each(|end| *ends.entry(end).or_default() += 1);
            let kind = if ends.values().all(|count| count % 2 == 0) { Kind::Order } else { Kind::Open };
            add(kind, face, ways[worst].at(1.0), step(worst));
        }
        if let Surface::Spline(spline) = &patch.surface {
            for (_, _, angle, place) in kink::in_surface(spline, limits.kink) {
                add(Kind::KinkedSurface, face, place, angle.to_degrees());
            }
            let (_, most, place) = kink::beyond(spline, patch);
            if most > limits.gap {
                add(Kind::Outside, face, place, most);
            }
        }
        if !whole || patch.rings.is_empty() {
            continue;
        }
        let map = Map::new(&patch.surface, &patch.near());
        let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
        for hit in cross::hits(&soup, patch, &map, &drawn) {
            add(Kind::Crossing, face, hit.point, 0.0);
        }
        for (ring, wrong) in patch.rings.iter().zip(sorted(&map, &patch.surface, &drawn).wrong) {
            if wrong {
                add(Kind::Direction, face, ring.ways[0].middle(), 0.0);
            }
        }
        if let Some((width, place)) = small::width(patch).filter(|(width, _)| *width < limits.width) {
            add(Kind::NarrowFace, face, place, width);
        } else if let Some((apart, place)) = near_itself(&soup, patch) {
            add(Kind::Near, face, place, apart);
        }
        if limits.seams && seam::around(patch, &drawn).is_some() {
            add(Kind::Seam, face, patch.rings[0].ways[0].middle(), 0.0);
        }
    }
    for (edge, sides) in soup.sides() {
        let first = soup.way(sides[0]);
        let face = Some(soup.patches[sides[0][0]].face);
        match sides[..] {
            [_] if exact.solid => add(Kind::Free, face, first.middle(), first.curve.length()),
            [_] => {}
            [a, b] => {
                // Seen from outside, two faces go along their edge in different directions
                let way = |side: [usize; 3]| soup.way(side).forward != soup.patches[side[0]].flipped;
                if way(a) == way(b) {
                    add(Kind::Turned, Some(soup.patches[b[0]].face), first.middle(), 0.0);
                }
            }
            _ => {
                let forward = |side: &&[usize; 3]| soup.way(**side).forward != soup.patches[side[0]].flipped;
                if sides.iter().filter(forward).count() * 2 != sides.len() {
                    add(Kind::Crowded, face, exact.edges[edge].curve.start_point(), sides.len() as f64);
                }
            }
        }
    }
    doubled(&soup, &mut add);
    Ok(found)
}

/// The free edges of a surface body.
pub(super) fn free(exact: &exact::Body, before: u32) -> Vec<Finding> {
    let mut count = vec![(0, 0); exact.edges.len()];
    for (number, face) in exact.faces.iter().enumerate() {
        for border in &face.loops {
            if let exact::Loop::Edges(sides) = border {
                for side in sides {
                    let known = &mut count[side.edge as usize];
                    *known = (known.0 + 1, number as u32);
                }
            }
        }
    }
    let free = count.iter().zip(&exact.edges).filter(|((count, _), _)| *count == 1);
    free.map(|((_, face), edge)| {
        let curve = &edge.curve;
        let place = curve.curve.point((curve.start + curve.end) * 0.5);
        Finding { kind: Kind::Free, face: Some(face + before), place, size: curve.length() }
    })
    .collect()
}

/// Where two sides of a face that do not follow each other come too near.
fn near_itself(soup: &Soup, patch: &super::soup::Patch) -> Option<(f64, Vec3)> {
    let limit = soup.limits.near;
    let ways: Vec<&Way> = patch.ways().collect();
    let boxes: Vec<(Vec3, Vec3)> = ways.iter().map(|way| way.curve.bounds()).collect();
    let mut best: Option<(f64, Vec3)> = None;
    for i in 0..ways.len() {
        for j in 0..ways.len() {
            let ((a, b), (c, d)) = (boxes[i], boxes[j]);
            let apart = |low: f64, high: f64| low > high + limit;
            if i == j
                || ways[i].edge == ways[j].edge
                || soup.ends(ways[i]).iter().any(|end| soup.ends(ways[j]).contains(end))
                || apart(a.x, d.x)
                || apart(c.x, b.x)
                || apart(a.y, d.y)
                || apart(c.y, b.y)
                || apart(a.z, d.z)
                || apart(c.z, b.z)
            {
                continue;
            }
            for k in 0..=ways[i].looks() {
                let p = ways[i].at(k as f64 / ways[i].looks() as f64);
                let away = (ways[j].curve.curve.point(ways[j].curve.nearest(p)) - p).length();
                if away < limit && best.is_none_or(|(least, _)| away < least) {
                    best = Some((away, p));
                }
            }
        }
    }
    best
}

/// Faces that lie on each other: a point inside of one lies inside of the other one, too.
fn doubled(soup: &Soup, add: &mut impl FnMut(Kind, Option<u32>, Vec3, f64)) {
    let limit = soup.limits.near.max(LEAST);
    let mut order: Vec<(f64, f64, usize)> = Vec::new();
    for (i, patch) in soup.patches.iter().enumerate().filter(|(_, patch)| !patch.rings.is_empty()) {
        let (low, high) = small::bounds(patch);
        order.push((low.x, high.x, i));
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let closed = |i: usize| soup.patches[i].rings.iter().all(|ring| follows(soup, &ring.ways));
    let mut inner: BTreeMap<usize, Option<Vec3>> = BTreeMap::new();
    for (at, &(_, end, i)) in order.iter().enumerate() {
        for &(_, _, j) in order[at + 1..].iter().take_while(|(low, _, _)| *low <= end + limit) {
            if !super::sew::boxes_meet(&soup.patches[i], &soup.patches[j], limit) || !closed(i) || !closed(j) {
                continue;
            }
            for (a, b) in [(i, j), (j, i)] {
                let p = *inner.entry(a).or_insert_with(|| small::inner(&soup.patches[a]));
                let (Some(p), other) = (p, &soup.patches[b]) else { continue };
                let away = other.surface.nearest(p).distance.abs();
                if away > limit || other.unsure {
                    continue;
                }
                let map = Map::new(&other.surface, &other.near());
                let drawn: Vec<Drawn> = other.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
                let at = map.place(p, None);
                // Beside a low step the point is near the next face, but only at its border
                let inside =
                    |drawn: &[Drawn], at: Vec2| drawn.iter().map(|ring| ring.away(at)).fold(f64::INFINITY, f64::min);
                let own = &soup.patches[a];
                let own_map = Map::new(&own.surface, &own.near());
                let own_drawn: Vec<Drawn> = own.rings.iter().map(|ring| own_map.draw(&ring.ways)).collect();
                let deep = inside(&own_drawn, own_map.place(p, None));
                if small::holds(&map, &drawn, at) && inside(&drawn, at) > 0.5 * deep.min(limit) {
                    add(Kind::Doubled, Some(other.face), p, away);
                    break;
                }
            }
        }
    }
}
