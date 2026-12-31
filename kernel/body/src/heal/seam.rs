// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Seams of faces that run all around their surface.

use super::map::{Drawn, Map};
use super::sew::restart;
use super::soup::{Patch, Ring, Soup, Way};
use super::{Kind, LEAST};
use geom::{Curve, Segment, Surface};
use num::{Result, Vec2, Vec3};

/// The two outlines of a face that run around its surface, the lower one first, and the direction: 0 along u, 1 along v.
pub(super) fn around(patch: &Patch, drawn: &[Drawn]) -> Option<([usize; 2], usize)> {
    let turning: Vec<usize> = (0..drawn.len()).filter(|i| drawn[*i].runs_around()).collect();
    let [a, b] = turning[..] else { return None };
    if matches!(patch.surface, Surface::Sphere { .. }) {
        return None;
    }
    let axis = usize::from(drawn[a].turns[0] == 0);
    if drawn[a].turns[axis] != -drawn[b].turns[axis] || drawn[a].turns[axis].abs() != 1 {
        return None;
    }
    // The lower one has the face above it: it runs along u, or against v
    let first = (drawn[a].turns[axis] > 0) == (axis == 0);
    Some((if first { [a, b] } else { [b, a] }, axis))
}

/// Takes out the seams of faces whose outlines have to move. `add` gives them new ones, on the surface.
pub(super) fn dissolve(soup: &mut Soup) {
    for number in 0..soup.patches.len() {
        let patch = &soup.patches[number];
        let beside = |way: &Way| {
            let ends = (0..2).any(|k| (way.at(k as f64) - soup.at(way.ends[k])).length() > LEAST);
            ends || super::settle::off(way, &patch.surface).0 > LEAST
        };
        if !patch.ways().any(beside) {
            continue;
        }
        loop {
            // A side whose partner is in the same face
            let rings = &mut soup.patches[number].rings;
            let all: Vec<[usize; 2]> =
                rings.iter().enumerate().flat_map(|(r, ring)| (0..ring.ways.len()).map(move |w| [r, w])).collect();
            let edge = |[r, w]: [usize; 2]| rings[r].ways[w].edge;
            let pair = all
                .iter()
                .enumerate()
                .find_map(|(i, one)| all[i + 1..].iter().find(|two| edge(**two) == edge(*one)).map(|two| (*one, *two)));
            let Some(([r, i], [s, j])) = pair else { break };
            let mut first = std::mem::take(&mut rings[r]);
            if r == s {
                // What lies between the two sides is one ring, and the rest another one
                let mut inner = first.ways.split_off(i);
                let rest = inner.split_off(j - i + 1);
                inner.pop();
                inner.remove(0);
                first.ways.extend(rest);
                rings.push(Ring { ways: inner, turned: first.turned });
            } else {
                let second = std::mem::take(&mut rings[s]);
                let (count, more) = (second.ways.len(), second.ways.into_iter().cycle().skip(j + 1));
                let more: Vec<Way> = more.take(count - 1).collect();
                first.ways.splice(i..=i, more);
            }
            rings.push(first);
            rings.retain(|ring| !ring.ways.is_empty());
            soup.patches[number].seam = true;
        }
    }
}

/// The point to which a surface shrinks at the end of a face that has one border around it.
fn pole(patch: &Patch, drawn: &[Drawn]) -> Option<(usize, usize, Vec3)> {
    let mut turning = (0..drawn.len()).filter(|i| drawn[*i].runs_around());
    let (ring, None) = (turning.next()?, turning.next()) else { return None };
    let axis = usize::from(drawn[ring].turns[0] == 0);
    // The face is above a ring that runs along u, and above one that runs against v
    let above = (drawn[ring].turns[axis] > 0) == (axis == 0);
    let point = match &patch.surface {
        Surface::Sphere { frame, radius } if axis == 0 => {
            frame.origin + frame.z * if above { *radius } else { -*radius }
        }
        Surface::Spline(spline) => {
            let (low, high) = if axis == 0 { spline.domain_v() } else { spline.domain_u() };
            let end = if above { high } else { low };
            let (one, two) = if axis == 0 {
                (spline.point(spline.domain_u().0, end), spline.point(spline.domain_u().1 * 0.4, end))
            } else {
                (spline.point(end, spline.domain_v().0), spline.point(end, spline.domain_v().1 * 0.4))
            };
            if (one - two).length() > LEAST {
                return None;
            }
            one
        }
        surface => crate::faces::tips(surface).first()?.point,
    };
    Some((ring, axis, point))
}

/// A place of a ring: its node when it has one there.
struct Stop {
    way: usize,
    point: Vec3,
    node: Option<usize>,
    at: Vec2,
}

/// Where a ring crosses a line of the map across it, in the copy of the map of the ring.
fn stop(soup: &Soup, map: &Map, ring: &Ring, drawn: &Drawn, axis: usize, line: f64) -> Option<Stop> {
    let of = |p: Vec2| if axis == 0 { p.x } else { p.y };
    let period = map.period[axis];
    for i in 0..drawn.at.len() {
        let (a, b) = (drawn.at[i], *drawn.at.get(i + 1).unwrap_or(&drawn.end));
        let line = line + ((of(a) - line) / period).round() * period;
        let (w, from) = drawn.of[i];
        let way = &ring.ways[w];
        if (of(a) - line).abs() <= LEAST * 0.1 {
            let node = (from == way.curve.start).then(|| soup.root(way.ends[0]));
            return Some(Stop { way: w, point: drawn.points[i], node, at: a });
        }
        for line in [line - period, line, line + period] {
            if !((of(a) < line) != (of(b) < line)) || (of(b) - line).abs() <= LEAST * 0.1 {
                continue;
            }
            let next = drawn.of.get(i + 1).filter(|next| next.0 == w);
            let (mut low, mut high) = (from, next.map_or(way.curve.end, |next| next.1));
            for _ in 0..80 {
                let middle = (low + high) * 0.5;
                let at = map.place(way.curve.curve.point(middle), Some(a));
                if (of(at) < line) == (of(a) < line) { low = middle } else { high = middle }
            }
            let point = way.curve.curve.point((low + high) * 0.5);
            return Some(Stop { way: w, point, node: None, at: map.place(point, Some(a)) });
        }
    }
    None
}

/// Gives each face that runs around its surface and has two borders a seam from one to the other.
///
/// The seam begins at a corner where there is one, and lies away from holes. A single round border begins at the seam. A
/// cone up to its tip and a part of a ball get one only when they had one before.
pub(super) fn add(soup: &mut Soup) -> Result<()> {
    for number in 0..soup.patches.len() {
        let patch = soup.patches[number].clone();
        if !soup.limits.seams && !patch.seam {
            continue;
        }
        let surface = patch.surface.clone();
        let map = Map::new(&surface, &patch.near());
        let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
        let Some(([low, high], axis)) = around(&patch, &drawn) else {
            if patch.seam
                && let Some((ring, axis, tip)) = pole(&patch, &drawn)
            {
                to_pole(soup, number, &map, &drawn[ring], (ring, axis, tip))?;
            }
            continue;
        };
        let of = |p: Vec2| if axis == 0 { p.x } else { p.y };
        // Corners first, then places spread around
        let mut lines: Vec<f64> = Vec::new();
        for ring in [low, high] {
            for (i, (_, t)) in drawn[ring].of.iter().enumerate() {
                let way = &patch.rings[ring].ways[drawn[ring].of[i].0];
                if *t == way.curve.start {
                    lines.push(of(drawn[ring].at[i]));
                }
            }
        }
        if let Surface::Spline(spline) = &surface {
            // Its own beginning is the seam that other programs expect
            lines.insert(0, if axis == 0 { spline.domain_u().0 } else { spline.domain_v().0 } * map.scale[axis]);
        }
        lines.extend((0..24).map(|i| (f64::from(i) + 0.31) / 24.0 * map.period[axis]));
        let holes: Vec<&Drawn> = drawn.iter().filter(|ring| !ring.runs_around()).collect();
        let free = |line: f64| {
            holes.iter().all(|hole| {
                hole.at.iter().all(|p| {
                    let d = of(*p) - line;
                    (d - (d / map.period[axis]).round() * map.period[axis]).abs() > 10.0 * soup.limits.near
                }) && {
                    let (a, b) = hole
                        .at
                        .iter()
                        .fold((f64::INFINITY, -f64::INFINITY), |(a, b), p| (a.min(of(*p)), b.max(of(*p))));
                    // A line between the points of the hole, in any copy
                    ((a - line) / map.period[axis]).ceil() * map.period[axis] + line > b
                }
            })
        };
        let Some((line, one, two)) = lines.into_iter().filter(|line| free(*line)).find_map(|line| {
            let one = stop(soup, &map, &patch.rings[low], &drawn[low], axis, line)?;
            let two = stop(soup, &map, &patch.rings[high], &drawn[high], axis, line)?;
            // No edge without a length between the seam and a corner beside it
            let stays = |stop: &Stop, ring: usize| {
                stop.node.is_some()
                    || beside(soup, &patch.rings[ring], stop.point).is_none_or(|n| slid(soup, n, stop.point).is_some())
            };
            (stays(&one, low) && stays(&two, high)).then_some((line, one, two))
        }) else {
            continue;
        };
        let nodes = [(low, &one), (high, &two)];
        let mut ends = [0; 2];
        for (k, (ring, stop)) in nodes.into_iter().enumerate() {
            ends[k] = match stop.node {
                Some(node) => node,
                None => 'node: {
                    if let Some(node) = beside(soup, &patch.rings[ring], stop.point) {
                        for (way, curve) in slid(soup, node, stop.point).unwrap_or_default() {
                            soup.patches[way[0]].rings[way[1]].ways[way[2]].curve = curve;
                        }
                        let root = soup.root(node);
                        soup.place[root] = stop.point;
                        break 'node node;
                    }
                    let way = &patch.rings[ring].ways[stop.way];
                    let node = soup.node(stop.point);
                    if patch.rings[ring].ways.len() == 1 && alone(soup, way) {
                        restart(soup, way.edge, stop.point, node)?;
                    } else {
                        soup.divide(way.edge, &[(stop.point, node)])?;
                    }
                    node
                }
            };
        }
        // From the lower place up to the upper one, in the next copy where the surface is closed in that direction, too
        let across = |p: Vec2| if axis == 0 { p.y } else { p.x };
        let (from, mut to) = (across(one.at), across(two.at));
        while map.period[1 - axis] > 0.0 && to < from {
            to += map.period[1 - axis];
        }
        while map.period[1 - axis] > 0.0 && to - map.period[1 - axis] > from + LEAST {
            to -= map.period[1 - axis];
        }
        let range = (from / map.scale[1 - axis], to / map.scale[1 - axis]);
        let at = line / map.scale[axis];
        let curve = if axis == 0 { Some(surface.line_at_u(at, range)) } else { surface.line_at_v(at, range) };
        let Some(curve) = curve else { continue };
        let up = Way { curve, ends, edge: soup.edge(), forward: true };
        let mut rings = std::mem::take(&mut soup.patches[number].rings);
        let turned = rings[low].turned;
        let begin = |soup: &Soup, ways: &mut Vec<Way>, node: usize| {
            let at = ways.iter().position(|way| soup.root(way.ends[0]) == soup.root(node)).unwrap_or(0);
            ways.rotate_left(at);
        };
        begin(soup, &mut rings[low].ways, ends[0]);
        begin(soup, &mut rings[high].ways, ends[1]);
        let mut ways = std::mem::take(&mut rings[low].ways);
        ways.push(up.clone());
        ways.append(&mut rings[high].ways);
        ways.push(up.reversed());
        rings.retain(|ring| !ring.ways.is_empty());
        rings.insert(0, Ring { ways, turned });
        soup.patches[number].rings = rings;
        if !patch.seam {
            soup.log(Kind::Seam, Some(patch.face), up.middle(), 0.0, 0.0);
        }
    }
    Ok(())
}

/// The seam from a corner of the only border to the pole behind it.
fn to_pole(
    soup: &mut Soup,
    number: usize,
    map: &Map,
    drawn: &Drawn,
    (ring, axis, tip): (usize, usize, Vec3),
) -> Result<()> {
    let surface = soup.patches[number].surface.clone();
    let from = drawn.at[0];
    let end = map.place(tip, Some(from));
    let scale = map.scale;
    let curve = if axis == 0 {
        Some(surface.line_at_u(from.x / scale[0], (from.y / scale[1], end.y / scale[1])))
    } else {
        surface.line_at_v(from.y / scale[1], (from.x / scale[0], end.x / scale[0]))
    };
    let Some(curve) = curve else { return Ok(()) };
    let near = |p: Vec3, q: Vec3| (p - q).length() <= LEAST;
    if !near(curve.start_point(), drawn.points[0]) || !near(curve.end_point(), tip) {
        return Ok(());
    }
    let node = soup.node(tip);
    let ways = &soup.patches[number].rings[ring].ways;
    let up = Way { curve, ends: [ways[0].ends[0], node], edge: soup.edges, forward: true };
    soup.edges += 1;
    soup.patches[number].rings[ring].ways.extend([up.clone(), up.reversed()]);
    Ok(())
}

/// A corner of an outline that is nearer to a place than an edge may be long.
fn beside(soup: &Soup, ring: &Ring, p: Vec3) -> Option<usize> {
    let ends = ring.ways.iter().map(|way| soup.root(way.ends[0]));
    ends.into_iter().find(|end| (soup.at(*end) - p).length() <= soup.limits.edge.max(LEAST))
}

/// The edges at a node when it moves along them to a place. `None` where one of them does not go there: only a corner
/// between two pieces of one curve is free.
fn slid(soup: &Soup, node: usize, p: Vec3) -> Option<Vec<([usize; 3], Segment)>> {
    if soup.moves(node, p) > soup.limits.reach {
        return None;
    }
    let mut result = Vec::new();
    for side in soup.sides().into_values().flatten() {
        let way = soup.way(side);
        let ends = soup.ends(way);
        let mut curve = way.curve.clone();
        for k in (0..2).filter(|k| ends[*k] == soup.root(node)) {
            let from = if k == 0 { curve.start } else { curve.end };
            let t = match &curve.curve {
                Curve::Spline(spline) => spline.nearest_from(p, from),
                other => {
                    let period = other.period().unwrap_or(f64::INFINITY);
                    let t = other.nearest(p);
                    if period.is_finite() { t + ((from - t) / period).round() * period } else { t }
                }
            };
            if (curve.curve.point(t) - p).length() > LEAST {
                return None;
            }
            if k == 0 { curve.start = t } else { curve.end = t }
        }
        if ends.contains(&soup.root(node)) {
            result.push((side, curve));
        }
    }
    Some(result)
}

/// Whether no other edge ends where a round one begins.
fn alone(soup: &Soup, way: &Way) -> bool {
    let node = soup.root(way.ends[0]);
    let others = soup.patches.iter().flat_map(|patch| patch.ways()).filter(|other| other.edge != way.edge);
    node == soup.root(way.ends[1]) && !others.into_iter().any(|other| soup.ends(other).contains(&node))
}
