// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dividing a face along lines on its surface.

use super::net::{Edge, Face, Net, Side};
use body::measure::Patch;
use geom::crossing::curve_and_curve;
use geom::{Curve, Segment, Surface, angle_near};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// Places this close together are the same one, in millimetres.
const SAME: f64 = 1e-6;

/// So many places along an edge say how it lies on the map of a surface.
const LOOKS: usize = 32;

/// A part of a face that was divided.
pub(crate) struct Part {
    pub face: usize,
    /// It lies where `front` is above 0.
    pub front: bool,
}

/// Divides a face along lines that lie on its surface; closed ones are whole. What of them lies outside of the face, or on
/// its border, does not count. `front` tells the two sides apart: above 0 on the one and below 0 on the other. The first part
/// keeps the number of the face. Also given are the numbers of the new edges.
pub(crate) fn divide(
    net: &mut Net,
    face: usize,
    patch: &Patch,
    lines: &[Segment],
    front: impl Fn(Vec3) -> f64,
) -> Result<(Vec<Part>, Vec<usize>)> {
    let mut new = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let others: Vec<&Segment> = lines.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, line)| line).collect();
        for (piece, closed) in inside(net, face, patch, line, &others)? {
            let ends = if closed {
                None
            } else {
                let [from, to] = [piece.start_point(), piece.end_point()].map(|p| corner(net, face, p));
                Some([from?, to?])
            };
            net.edges.push(Edge { faces: [face; 2], ends, curve: piece, there: true, young: false });
            new.push(net.edges.len() - 1);
        }
    }
    let flipped = net.faces[face].flipped;
    let outwards = |p: Vec3| {
        let foot = patch.surface().nearest(p);
        let normal = patch.surface().normal(foot.u, foot.v)?;
        Some(if flipped { -normal } else { normal })
    };
    let mut loops = walk(net, face, &new, &outwards)?;
    let mut sides = Vec::with_capacity(loops.len());
    for border in &loops {
        sides.push(value(net, patch.surface(), border, &new, &outwards, &front)? > 0.0);
    }
    let mut parts = Vec::new();
    for want in [true, false] {
        let mut own = Vec::new();
        for (border, side) in loops.iter_mut().zip(&sides) {
            if *side == want {
                own.push(std::mem::take(border));
            }
        }
        for region in regions(net, patch.surface(), flipped, own)? {
            let number = if parts.is_empty() { face } else { net.faces.len() };
            for side in region.iter().flatten() {
                net.edges[side.edge].faces[usize::from(!side.forward)] = number;
            }
            let part = Face { flipped, loops: region, there: true };
            if number == face {
                net.faces[face] = part
            } else {
                net.faces.push(part)
            }
            parts.push(Part { face: number, front: want });
        }
    }
    Ok((parts, new))
}

fn is_closed(line: &Segment) -> bool {
    match line.curve.period() {
        Some(period) => (line.end - line.start).abs() >= period - 1e-9,
        None => (line.start_point() - line.end_point()).length() < SAME && line.length() > 10.0 * SAME,
    }
}

/// The pieces of a line in the inside of a face, each with whether it is closed. They end where one of the others crosses.
fn inside(net: &Net, face: usize, patch: &Patch, line: &Segment, others: &[&Segment]) -> Result<Vec<(Segment, bool)>> {
    let closed = is_closed(line);
    let mut line = if line.end < line.start { line.reversed() } else { line.clone() };
    if let Curve::Line { origin, direction } = line.curve {
        // It may have no end: what counts is where the borders of the face are
        let along = net.faces[face].loops.iter().flatten().flat_map(|side| {
            let curve = &net.edges[side.edge].curve;
            let (low, high) = curve.bounds();
            let corners = [low, high, Vec3::new(low.x, high.y, low.z), Vec3::new(high.x, low.y, high.z)];
            let more = [Vec3::new(high.x, low.y, low.z), Vec3::new(low.x, high.y, high.z)];
            let last = [Vec3::new(high.x, high.y, low.z), Vec3::new(low.x, low.y, high.z)];
            corners.into_iter().chain(more).chain(last)
        });
        let mut far: Vec<Vec3> = along.collect();
        if !matches!(patch.surface(), Surface::Plane { .. }) {
            // A cone can go on to its tip, where it has no border
            let [(u, wide), (low, high)] = patch.range()?;
            let turn = |i: u32| u + (wide - u) * f64::from(i) / 8.0;
            far.extend((0..=8).flat_map(|i| [low, high].map(|v| patch.surface().point(turn(i), v))));
        }
        let along = far.iter().map(|p| (*p - origin).dot(direction));
        let (low, high) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(t), b.max(t)));
        (line.start, line.end) = (line.start.max(low - 1.0), line.end.min(high + 1.0));
        if line.start >= line.end {
            return Ok(Vec::new());
        }
    }
    let mut cuts: Vec<f64> = Vec::new();
    let mut edges: Vec<usize> = net.faces[face].loops.iter().flatten().map(|side| side.edge).collect();
    edges.sort_unstable();
    edges.dedup();
    for other in edges.iter().map(|edge| &net.edges[*edge].curve).chain(others.iter().copied()) {
        let common = curve_and_curve(&line, other).map_err(Error::broken)?;
        cuts.extend(common.places.iter().map(|place| place.t));
        cuts.extend(common.along.iter().flat_map(|&(from, to)| [from, to]));
    }
    let on_border = |p: Vec3| {
        edges.iter().any(|edge| {
            let curve = &net.edges[*edge].curve;
            (curve.curve.point(curve.nearest(p)) - p).length() < SAME
        })
    };
    let holds = |p: Vec3| {
        let foot = patch.surface().nearest(p);
        patch.has(foot.u, foot.v) && !on_border(p)
    };
    let turn = line.end - line.start;
    if closed {
        for cut in &mut cuts {
            *cut = line.start + (*cut - line.start).rem_euclid(turn);
        }
    }
    cuts.sort_by(f64::total_cmp);
    let place = |t: f64| line.curve.point(t);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-3 * turn.abs() && (place(*a) - place(*b)).length() < SAME);
    if closed && cuts.len() > 1 && (place(cuts[0]) - place(cuts[cuts.len() - 1])).length() < SAME {
        cuts.pop();
    }
    if cuts.is_empty() {
        return Ok(if closed && holds(line.start_point()) { vec![(line, true)] } else { Vec::new() });
    }
    let mut ways: Vec<(f64, f64)> = cuts.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if closed {
        ways.push((cuts[cuts.len() - 1], cuts[0] + turn));
    }
    let mut result = Vec::new();
    for (from, to) in ways {
        let middle = (from + to) / 2.0;
        let wrap = |t: f64| if t > line.end && line.curve.period().is_none() { t - turn } else { t };
        if !holds(place(wrap(middle))) {
            continue;
        }
        if closed && line.curve.period().is_none() && to > line.end + 1e-9 * turn {
            // A closed spline does not go on behind its end: two pieces
            if from < line.end - 1e-9 * turn {
                result.push((Segment { curve: line.curve.clone(), start: from, end: line.end }, false));
            }
            if to - turn > line.start + 1e-9 * turn {
                result.push((Segment { curve: line.curve.clone(), start: line.start, end: to - turn }, false));
            }
            continue;
        }
        result.push((Segment { curve: line.curve.clone(), start: from, end: to }, false));
    }
    Ok(result)
}

/// The corner at a place on the border of a face, or a new one in its middle, where a closed spline begins.
fn corner(net: &mut Net, face: usize, p: Vec3) -> Result<usize> {
    let mut near: Option<(f64, usize, f64)> = None;
    let mut edges: Vec<usize> = net.faces[face].loops.iter().flatten().map(|side| side.edge).collect();
    // Also the ends of other new lines
    edges.extend((0..net.edges.len()).filter(|edge| net.edges[*edge].faces == [face; 2]));
    for edge in edges {
        for corner in net.edges[edge].ends.into_iter().flatten() {
            if (net.corners[corner] - p).length() < 2.0 * SAME {
                return Ok(corner);
            }
        }
        let curve = &net.edges[edge].curve;
        let t = curve.nearest(p);
        let far = (curve.curve.point(t) - p).length();
        if near.is_none_or(|(least, _, _)| far < least) {
            near = Some((far, edge, t));
        }
    }
    net.corners.push(p);
    let new = net.corners.len() - 1;
    if let Some((far, edge, t)) = near
        && far < 10.0 * SAME
    {
        split(net, edge, t, new);
    }
    Ok(new)
}

/// Divides an edge at a corner.
fn split(net: &mut Net, edge: usize, t: f64, corner: usize) {
    let old = net.edges[edge].clone();
    let Some([start, end]) = old.ends else {
        if let Some(period) = old.curve.curve.period() {
            let turn = if old.curve.end > old.curve.start { period } else { -period };
            net.edges[edge].curve = Segment { start: t, end: t + turn, ..old.curve };
            net.edges[edge].ends = Some([corner; 2]);
            return;
        }
        // At its start the curve has its corner already: a piece from there to there would be none
        if (old.curve.curve.point(t) - old.curve.start_point()).length() < 10.0 * SAME {
            net.edges[edge].ends = Some([corner; 2]);
            return;
        }
        net.corners.push(old.curve.start_point());
        let first = net.corners.len() - 1;
        net.edges[edge].ends = Some([first; 2]);
        split(net, edge, t, corner);
        return;
    };
    let t = match old.curve.curve.period() {
        // On the piece itself, not a turn beside it
        Some(_) => angle_near(t, (old.curve.start + old.curve.end) / 2.0),
        None => t,
    };
    net.edges[edge].curve.end = t;
    net.edges[edge].ends = Some([start, corner]);
    let rest = Segment { start: t, ..old.curve };
    net.edges.push(Edge { faces: old.faces, ends: Some([corner, end]), curve: rest, there: true, young: false });
    let rest = net.edges.len() - 1;
    for border in net.faces.iter_mut().flat_map(|face| &mut face.loops) {
        if let Some(at) = border.iter().position(|side| *side == Side { edge, forward: true }) {
            border.insert(at + 1, Side { edge: rest, forward: true });
        }
        if let Some(at) = border.iter().position(|side| *side == Side { edge, forward: false }) {
            border.insert(at, Side { edge: rest, forward: false });
        }
    }
}

/// The curve of a side from where it begins to where it ends.
fn walked(net: &Net, side: Side) -> Segment {
    let curve = &net.edges[side.edge].curve;
    if side.forward { curve.clone() } else { curve.reversed() }
}

fn at(curve: &Segment, part: f64) -> Vec3 {
    curve.curve.point(curve.start + (curve.end - curve.start) * part)
}

/// The borders of the face, now that each new edge is walked in both directions.
fn walk(net: &Net, face: usize, new: &[usize], outwards: &impl Fn(Vec3) -> Option<Vec3>) -> Result<Vec<Vec<Side>>> {
    let mut sides: Vec<Side> = net.faces[face].loops.iter().flatten().copied().collect();
    sides.extend(new.iter().flat_map(|&edge| [true, false].map(|forward| Side { edge, forward })));
    let mut done = vec![false; sides.len()];
    let mut result = Vec::new();
    for first in 0..sides.len() {
        if done[first] {
            continue;
        }
        let mut border = Vec::new();
        let mut now = first;
        while !done[now] {
            done[now] = true;
            border.push(sides[now]);
            let Some([from, to]) = net.edges[sides[now].edge].ends else { break };
            let corner = if sides[now].forward { to } else { from };
            let from_here: Vec<usize> =
                (0..sides.len()).filter(|other| net.start(sides[*other]) == Some(corner)).collect();
            now = match from_here[..] {
                [] => return Err(Error::broken("a line on a face ends inside of it")),
                [only] => only,
                _ => {
                    let p = net.corners[corner];
                    let up = outwards(p).ok_or_else(|| Error::refused("a face is divided where it has no normal"))?;
                    // Short of the corner a tangent says nothing about two lines that begin in the same direction
                    let way = |curve: Segment| {
                        let way = at(&curve, 1e-3) - p;
                        way - up * way.dot(up)
                    };
                    let back = way(walked(net, sides[now]).reversed());
                    let clockwise = |side: Side| {
                        let on = way(walked(net, side));
                        let turn = on.cross(back).dot(up).atan2(on.dot(back)).rem_euclid(TAU);
                        if side.edge == sides[now].edge && turn < 1e-9 { TAU } else { turn }
                    };
                    let next = from_here.into_iter().map(|side| (clockwise(sides[side]), side));
                    next.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(now, |(_, side)| side)
                }
            };
        }
        if now != first && net.edges[sides[first].edge].ends.is_some() {
            return Err(Error::broken("the parts of a divided face have no borders"));
        }
        result.push(border);
    }
    Ok(result)
}

/// Above or below 0: on which side a border has its part of the face.
fn value(
    net: &Net,
    surface: &Surface,
    border: &[Side],
    new: &[usize],
    outwards: &impl Fn(Vec3) -> Option<Vec3>,
    front: &impl Fn(Vec3) -> f64,
) -> Result<f64> {
    let line = border.iter().find(|side| new.contains(&side.edge));
    if let Some(side) = line {
        let curve = walked(net, *side);
        let (p, on) = (at(&curve, 0.5), at(&curve, 0.501));
        let up = outwards(p).ok_or_else(|| Error::refused("a face is divided where it has no normal"))?;
        let left = up.cross(on - p).unit().ok_or_else(|| Error::broken("a line without a length"))?;
        let foot = surface.nearest(p + left * (0.01 * curve.length()).min(0.1));
        return Ok(front(surface.point(foot.u, foot.v)));
    }
    let values = border.iter().flat_map(|side| {
        let curve = walked(net, *side);
        [0.25, 0.5, 0.75].map(|part| front(at(&curve, part)))
    });
    Ok(values.fold(0.0f64, |most, value| if value.abs() > most.abs() { value } else { most }))
}

/// Puts the borders of a face that has fallen apart together to connected parts.
fn regions(net: &Net, surface: &Surface, flipped: bool, loops: Vec<Vec<Side>>) -> Result<Vec<Vec<Vec<Side>>>> {
    if loops.len() < 2 {
        return Ok(if loops.is_empty() { Vec::new() } else { vec![loops] });
    }
    let period = match surface {
        Surface::Plane { .. } => [0.0; 2],
        Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => [TAU, 0.0],
        Surface::Torus { .. } => [TAU; 2],
        Surface::Spline(spline) => {
            let whole = |(from, to): (f64, f64), closed: bool| if closed { to - from } else { 0.0 };
            [whole(spline.domain_u(), spline.is_closed_u()), whole(spline.domain_v(), spline.is_closed_v())]
        }
    };
    let near =
        |x: f64, last: f64, period: f64| if period > 0.0 { x - ((x - last) / period).round() * period } else { x };
    // Every border on the map, and how far it has turned around at its end
    let maps: Vec<(Vec<Vec2>, Vec2)> = loops
        .iter()
        .map(|border| {
            let mut map: Vec<Vec2> = Vec::new();
            for side in border {
                let curve = walked(net, *side);
                for i in 0..LOOKS {
                    let foot = surface.nearest(at(&curve, i as f64 / LOOKS as f64));
                    let last = map.last().copied().unwrap_or(Vec2::new(foot.u, foot.v));
                    map.push(Vec2::new(near(foot.u, last.x, period[0]), near(foot.v, last.y, period[1])));
                }
            }
            let (first, last) = (map[0], map[map.len() - 1]);
            let end = Vec2::new(near(first.x, last.x, period[0]), near(first.y, last.y, period[1]));
            (map, end - first)
        })
        .collect();
    let area = |map: &[Vec2]| -> f64 {
        let step = |i: usize| (map[i] - map[0]).cross(map[(i + 1) % map.len()] - map[0]);
        let area: f64 = (0..map.len()).map(step).sum();
        if flipped { -area } else { area }
    };
    let around: Vec<usize> = (0..loops.len()).filter(|i| maps[*i].1.length() > 1e-6).collect();
    let outer: Vec<usize> = (0..loops.len()).filter(|i| !around.contains(i) && area(&maps[*i].0) > 0.0).collect();
    let mut parts: Vec<Vec<usize>> = outer.iter().map(|i| vec![*i]).collect();
    match around.len() {
        0 => {}
        1 | 2 => parts.push(around.clone()),
        _ => return Err(crate::checks::missing("a face that is divided into several rings")),
    }
    for hole in (0..loops.len()).filter(|i| !around.contains(i) && !outer.contains(i)) {
        let p = maps[hole].0[0];
        let holder = outer.iter().enumerate().filter(|(_, i)| {
            let map = &maps[**i].0;
            let p = Vec2::new(near(p.x, map[0].x, period[0]), near(p.y, map[0].y, period[1]));
            [-1.0, 0.0, 1.0].iter().any(|turn| holds(map, p + Vec2::new(turn * period[0], 0.0)))
        });
        let holder = holder.min_by(|a, b| area(&maps[*a.1].0).total_cmp(&area(&maps[*b.1].0))).map(|(part, _)| part);
        let part = holder.or(if around.is_empty() { None } else { Some(parts.len() - 1) });
        let part = part.ok_or_else(|| Error::broken("a hole of a divided face lies in none of its parts"))?;
        parts[part].push(hole);
    }
    let mut loops: Vec<Option<Vec<Side>>> = loops.into_iter().map(Some).collect();
    Ok(parts.into_iter().map(|part| part.into_iter().filter_map(|i| loops[i].take()).collect()).collect())
}

/// Whether a place lies inside of a border on the map.
fn holds(map: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for (i, a) in map.iter().enumerate() {
        let b = map[(i + 1) % map.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}
