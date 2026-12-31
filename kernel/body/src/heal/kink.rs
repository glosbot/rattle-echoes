// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Kinks inside of curves and surfaces become edges, and surfaces that are too small for their faces go on.

use super::map::{Drawn, Map};
use super::soup::{NOISE, Patch, Ring, Soup, Way};
use super::{Kind, LEAST};
use geom::{Curve, SplineSurface, Surface};
use num::{Result, Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The places along a curve at which it has a kink above a limit in radians, each with the kink.
pub(super) fn in_curve(curve: &geom::Segment, limit: f64) -> Result<Vec<(f64, f64)>> {
    let Curve::Spline(spline) = &curve.curve else { return Ok(Vec::new()) };
    if spline.degree > 1 && spline.knots.windows(spline.degree).all(|knots| knots[0] < knots[knots.len() - 1]) {
        return Ok(Vec::new());
    }
    let pieces = spline.smooth_pieces(limit)?;
    let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let mut result = Vec::new();
    for pair in pieces.windows(2) {
        let t = pair[1].domain().0;
        let way = |piece: &geom::Spline, end: bool| {
            let count = piece.points.len();
            let (mut a, mut b) = if end { (count - 2, count - 1) } else { (0, 1) };
            // Points may lie on each other at the end
            while (piece.points[b] - piece.points[a]).length() < 1e-12 && a > 0 && end {
                a -= 1;
            }
            while (piece.points[b] - piece.points[a]).length() < 1e-12 && b + 1 < count && !end {
                b += 1;
            }
            piece.points[b] - piece.points[a]
        };
        let (a, b) = (way(&pair[0], true), way(&pair[1], false));
        if t > low && t < high {
            result.push((t, a.cross(b).length().atan2(a.dot(b))));
        }
    }
    Ok(result)
}

/// Divides edges at their kinks.
pub(super) fn curves(soup: &mut Soup) -> Result<()> {
    let mut known = BTreeSet::new();
    let mut stops = Vec::new();
    for patch in &soup.patches {
        for way in patch.ways() {
            if matches!(way.curve.curve, Curve::Spline(_)) && known.insert(way.edge) {
                let found = in_curve(&way.curve, soup.limits.kink)?;
                stops.push((way.edge, found, way.curve.clone(), patch.face));
            }
        }
    }
    for (edge, found, curve, face) in stops {
        let mut at = Vec::with_capacity(found.len());
        for (t, angle) in found {
            let p = curve.curve.point(t);
            at.push((p, soup.node(p)));
            soup.log(Kind::KinkedCurve, Some(face), p, angle.to_degrees(), 0.0);
        }
        if !at.is_empty() {
            soup.divide(edge, &at)?;
        }
    }
    Ok(())
}

/// The largest kink inside of a spline surface at each knot where it is above a limit: 0 or 1 for u or v, the knot, the
/// angle, and a place.
pub(super) fn in_surface(surface: &SplineSurface, limit: f64) -> Vec<(usize, f64, f64, Vec3)> {
    let mut result = Vec::new();
    for axis in [0, 1] {
        let turned = if axis == 0 { surface.clone() } else { surface.swapped() };
        let (first, last) = turned.domain_u();
        let mut knots: Vec<(f64, usize)> = Vec::new();
        for &knot in &turned.knots_u {
            match knots.last_mut() {
                Some((known, count)) if *known == knot => *count += 1,
                _ => knots.push((knot, 1)),
            }
        }
        for (knot, _) in knots.into_iter().filter(|(t, count)| *count >= turned.degree_u && *t > first && *t < last) {
            let (one, two) = turned.split_u(knot);
            let (low, high) = turned.domain_v();
            let mut most = (0.0, Vec3::ZERO);
            for i in 0..=32 {
                let v = low + (high - low) * (f64::from(i) + 0.01) / 32.02;
                if let (Some(a), Some(b)) = (one.normal(knot, v), two.normal(knot, v)) {
                    let angle = a.cross(b).length().atan2(a.dot(b));
                    if angle > most.0 {
                        most = (angle, turned.point(knot, v));
                    }
                }
            }
            if most.0 > limit {
                result.push((axis, knot, most.0, most.1));
            }
        }
    }
    result
}

/// Divides faces along the kinks of their surfaces. A kink that runs around a closed surface, or beside the face, stays.
pub(super) fn surfaces(soup: &mut Soup) -> Result<()> {
    let mut number = 0;
    'next: while number < soup.patches.len() {
        if let Surface::Spline(spline) = &soup.patches[number].surface.clone() {
            for (axis, knot, angle, place) in in_surface(spline, soup.limits.kink) {
                let closed = if axis == 0 { spline.is_closed_u() } else { spline.is_closed_v() };
                if closed {
                    continue;
                }
                let halves = if axis == 0 { spline.split_u(knot) } else { spline.split_v(knot) };
                if let Some([one, two]) = halved(soup, number, axis, knot, [halves.0, halves.1])? {
                    let face = soup.patches[number].face;
                    soup.log(Kind::KinkedSurface, Some(face), place, angle.to_degrees(), 0.0);
                    soup.patches[number] = one;
                    soup.patches.push(two);
                    // Both halves may have more kinks
                    continue 'next;
                }
            }
        }
        number += 1;
    }
    Ok(())
}

/// The two parts of a face before and behind a parameter of its surface. When all of it lies on one side, only its surface
/// gets smaller.
fn halved(
    soup: &mut Soup,
    number: usize,
    axis: usize,
    knot: f64,
    halves: [SplineSurface; 2],
) -> Result<Option<[Patch; 2]>> {
    let surface = soup.patches[number].surface.clone();
    let map = Map::new(&surface, &[]);
    let line = knot * map.scale[axis];
    let of = |p: Vec2| if axis == 0 { p.x } else { p.y };
    let mut stops: BTreeMap<usize, Vec<(Vec3, usize)>> = BTreeMap::new();
    let mut on = Vec::new();
    for r in 0..soup.patches[number].rings.len() {
        let ways = soup.patches[number].rings[r].ways.clone();
        let drawn = map.draw(&ways);
        for i in 0..drawn.at.len() {
            let (w, from) = drawn.of[i];
            let to = drawn.of.get(i + 1).filter(|next| next.0 == w).map_or(ways[w].curve.end, |next| next.1);
            let (a, b) = (of(drawn.at[i]) - line, of(*drawn.at.get(i + 1).unwrap_or(&drawn.end)) - line);
            let flat = LEAST * 0.1;
            if from == ways[w].curve.start && a.abs() <= flat {
                on.push(soup.root(ways[w].ends[0]));
            }
            if !(a < -flat && b > flat || a > flat && b < -flat) {
                continue;
            }
            // Halve the piece until it is a point
            let (mut low, mut high) = (from, to);
            for _ in 0..80 {
                let middle = (low + high) * 0.5;
                let side = of(map.place(ways[w].curve.curve.point(middle), Some(drawn.at[i]))) - line;
                if (side < 0.0) == (a < 0.0) { low = middle } else { high = middle }
            }
            let p = ways[w].curve.curve.point((low + high) * 0.5);
            let node = soup.node(p);
            on.push(node);
            stops.entry(ways[w].edge).or_default().push((p, node));
        }
    }
    for (edge, at) in stops {
        soup.divide(edge, &at)?;
    }
    let patch = soup.patches[number].clone();
    let middle = |way: &Way| of(map.place(way.middle(), None)) - line;
    let (mut low, mut high): (Vec<Way>, Vec<Way>) = patch.ways().cloned().partition(|way| middle(way) < 0.0);
    let [one, two] = halves.map(|half| Surface::Spline(Arc::new(half)).plain());
    if low.is_empty() || high.is_empty() {
        soup.patches[number].surface = if low.is_empty() { two } else { one };
        return Ok(None);
    }
    // Pieces of the kink itself, from each second place to the next
    let across = |p: Vec2| if axis == 0 { p.y } else { p.x };
    on.sort_unstable();
    on.dedup();
    let mut on: Vec<(f64, usize)> = on.iter().map(|n| (across(map.place(soup.at(*n), None)), *n)).collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rings: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    let Surface::Spline(spline) = &surface else { return Ok(None) };
    let curve = Arc::new(if axis == 0 { spline.line_at_u(knot) } else { spline.line_at_v(knot) });
    for pair in on.windows(2) {
        let height = (pair[0].0 + pair[1].0) * 0.5;
        let p = if axis == 0 { Vec2::new(line, height) } else { Vec2::new(height, line) };
        if rings.iter().filter(|ring| ring.holds(p)).count() % 2 == 0 {
            continue;
        }
        let scale = map.scale[1 - axis];
        let piece =
            geom::Segment { curve: Curve::Spline(curve.clone()), start: pair[0].0 / scale, end: pair[1].0 / scale };
        let way = Way { curve: piece, ends: [pair[0].1, pair[1].1], edge: soup.edge(), forward: true };
        // The part with the smaller u lies on the left of the way along v, that with the smaller v on the right of u
        let (left, right) = if axis == 0 { (&mut low, &mut high) } else { (&mut high, &mut low) };
        right.push(way.reversed());
        left.push(way);
    }
    let rings = |soup: &Soup, mut ways: Vec<Way>| -> Option<Vec<Ring>> {
        let mut result = Vec::new();
        while let Some(first) = ways.pop() {
            let mut ring = vec![first];
            while soup.root(ring[ring.len() - 1].ends[1]) != soup.root(ring[0].ends[0]) {
                let here = soup.root(ring[ring.len() - 1].ends[1]);
                let next = ways.iter().position(|way| soup.root(way.ends[0]) == here)?;
                ring.push(ways.remove(next));
            }
            result.push(Ring { ways: ring, turned: false });
        }
        Some(result)
    };
    let (Some(first), Some(second)) = (rings(soup, low), rings(soup, high)) else {
        return Err(num::Error::limit(format!("heal: face {} cannot be divided along a kink", patch.face)));
    };
    Ok(Some([Patch { surface: one, rings: first, ..patch.clone() }, Patch { surface: two, rings: second, ..patch }]))
}

/// How far the outlines of a face leave the range of its spline surface, for each of the four sides: before u, behind u,
/// before v, behind v. Then the largest of these ways, and its place.
pub(super) fn beyond(spline: &SplineSurface, patch: &Patch) -> ([f64; 4], f64, Vec3) {
    let (u, v) = (spline.domain_u(), spline.domain_v());
    let finder = spline.finder();
    let (mut sides, mut most, mut place) = ([0.0f64; 4], 0.0, Vec3::ZERO);
    for way in patch.ways() {
        for t in super::map::stops(&way.curve, false) {
            let p = way.curve.curve.point(t);
            let foot = finder.nearest(p);
            let ends = [foot.u <= u.0, foot.u >= u.1, foot.v <= v.0, foot.v >= v.1];
            if foot.distance.abs() <= LEAST || ends == [false; 4] {
                continue;
            }
            let there = spline.derivatives(foot.u, foot.v);
            let way = p - there.point;
            // Across the surface it may be off, too. Only what goes on along it counts
            for (side, along) in [(0, -there.u), (1, there.u), (2, -there.v), (3, there.v)] {
                if let Some(unit) = along.unit()
                    && ends[side]
                    && way.dot(unit) > LEAST
                {
                    sides[side] = sides[side].max(way.dot(unit) / along.length());
                    if way.dot(unit) > most {
                        (most, place) = (way.dot(unit), p);
                    }
                }
            }
        }
    }
    (sides, most, place)
}

/// Lets a spline surface go on where its face does. What goes farther beyond it than the reach stays.
pub(super) fn outside(soup: &mut Soup) -> Result<()> {
    for number in 0..soup.patches.len() {
        let mut said = false;
        for _ in 0..4 {
            let patch = &soup.patches[number];
            let Surface::Spline(spline) = &patch.surface else { break };
            let (sides, most, place) = beyond(spline, patch);
            if most <= LEAST || (most > soup.limits.reach && !said) {
                break;
            }
            let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
            // A little more, so that the border does not run along the end
            let more = |side: f64| side * 1.25;
            let longer =
                spline.longer((a - more(sides[0]), b + more(sides[1])), (c - more(sides[2]), d + more(sides[3])));
            // Where it cannot go on the outline stays outside, and `look` says so
            let Ok(longer) = longer else { break };
            let face = patch.face;
            soup.patches[number].surface = Surface::Spline(Arc::new(longer));
            if !said && most > NOISE {
                soup.log(Kind::Outside, Some(face), place, most, 0.0);
            }
            said = true;
        }
    }
    Ok(())
}
