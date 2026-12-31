// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that cross themselves or another one of the same face.

use super::map::{Drawn, Map, stops};
use super::outline::follows;
use super::soup::{Patch, Ring, Soup, Way, spot};
use super::{Kind, LEAST};
use geom::Segment;
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// Outlines that cross in more places than this are no outlines.
const MOST: usize = 500;

/// Two sides of a face that cross.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    /// Ring and side of each.
    pub ways: [[usize; 2]; 2],
    /// The parameters of their curves.
    pub t: [f64; 2],
    pub point: Vec3,
}

/// All places where outlines of a face cross, away from their common corners.
pub(super) fn hits(soup: &Soup, patch: &Patch, map: &Map, drawn: &[Drawn]) -> Vec<Hit> {
    // Straight pieces on the map, sorted by where they begin
    struct Piece {
        a: Vec2,
        b: Vec2,
        way: [usize; 2],
        t: [f64; 2],
    }
    let mut pieces = Vec::new();
    for (r, ring) in drawn.iter().enumerate() {
        for i in 0..ring.at.len() {
            let (w, t) = ring.of[i];
            let next = ring.of.get(i + 1).filter(|next| next.0 == w);
            let to = next.map_or(patch.rings[r].ways[w].curve.end, |next| next.1);
            let b = ring.at.get(i + 1).copied().unwrap_or(ring.end);
            pieces.push(Piece { a: ring.at[i], b, way: [r, w], t: [t, to] });
            // The copy one turn farther, where the map repeats itself
            for (k, period) in map.period.into_iter().enumerate().filter(|(_, period)| *period > 0.0) {
                let by = if k == 0 { Vec2::new(period, 0.0) } else { Vec2::new(0.0, period) };
                pieces.push(Piece { a: ring.at[i] + by, b: b + by, way: [r, w], t: [t, to] });
            }
        }
    }
    let low = |p: &Piece| p.a.x.min(p.b.x);
    pieces.sort_by(|a, b| low(a).total_cmp(&low(b)));
    let mut found: Vec<Hit> = Vec::new();
    for (i, one) in pieces.iter().enumerate() {
        let right = one.a.x.max(one.b.x);
        for two in pieces[i + 1..].iter().take_while(|two| low(two) <= right) {
            if one.way == two.way && one.t == two.t
                || one.a.y.max(one.b.y) < two.a.y.min(two.b.y)
                || two.a.y.max(two.b.y) < one.a.y.min(one.b.y)
            {
                continue;
            }
            let (d, e) = (one.b - one.a, two.b - two.a);
            let across = d.cross(e);
            if across == 0.0 {
                continue;
            }
            let (s, t) = ((two.a - one.a).cross(e) / across, (two.a - one.a).cross(d) / across);
            // A little beyond the ends: the true curves bend beside the straight pieces
            if !(-0.1..=1.1).contains(&s) || !(-0.1..=1.1).contains(&t) {
                continue;
            }
            let [c1, c2] = [one, two].map(|p| &patch.rings[p.way[0]].ways[p.way[1]].curve);
            let start = [one.t[0] + (one.t[1] - one.t[0]) * s, two.t[0] + (two.t[1] - two.t[0]) * t];
            let Some((at, point)) = meet(c1, c2, start, soup.limits.gap.max(LEAST)) else { continue };
            if one.way == two.way && (at[0] - at[1]).abs() < 1e-9 {
                continue;
            }
            // At an end of both they simply follow each other
            let near = |way: [usize; 2]| {
                let ends = soup.ends(&patch.rings[way[0]].ways[way[1]]);
                ends.into_iter().find(|end| (soup.at(*end) - point).length() <= soup.limits.edge.max(LEAST))
            };
            if near(one.way).is_some() && near(one.way) == near(two.way) {
                continue;
            }
            if found.iter().all(|hit| (hit.point - point).length() > LEAST) {
                found.push(Hit { ways: [one.way, two.way], t: at, point });
            }
            if found.len() > MOST {
                return found;
            }
        }
    }
    found
}

/// Where two curves cross each other, searched from two parameters.
fn meet(one: &Segment, two: &Segment, start: [f64; 2], limit: f64) -> Option<([f64; 2], Vec3)> {
    let hold = |curve: &Segment, t: f64| t.clamp(curve.start.min(curve.end), curve.start.max(curve.end));
    let mut at = [hold(one, start[0]), hold(two, start[1])];
    for _ in 0..40 {
        let ([p, d, _], [q, e, _]) = (one.curve.derivatives(at[0]), two.curve.derivatives(at[1]));
        let way = q - p;
        let (dd, de, ee) = (d.dot(d), d.dot(e), e.dot(e));
        let under = dd * ee - de * de;
        if under <= 1e-10 * dd * ee {
            return None;
        }
        let step = [(way.dot(d) * ee - way.dot(e) * de) / under, (way.dot(d) * de - way.dot(e) * dd) / under];
        let next = [hold(one, at[0] + step[0]), hold(two, at[1] + step[1])];
        let still = (next[0] - at[0]).abs() + (next[1] - at[1]).abs() < 1e-13 * (1.0 + at[0].abs() + at[1].abs());
        at = next;
        if still {
            break;
        }
    }
    let (p, q) = (one.curve.point(at[0]), two.curve.point(at[1]));
    ((p - q).length() <= limit).then_some((at, (p + q) * 0.5))
}

/// Cuts outlines where they cross, and leaves out what lies on the wrong side.
///
/// - A loop that an outline makes on its way, when it goes past a corner, is cut off, if it is not wider than the reach.
/// - An outline in the shape of an eight becomes two outlines.
/// - A hole that reaches over the outline or into another hole becomes one border with it.
pub(super) fn cut(soup: &mut Soup) -> Result<()> {
    for number in 0..soup.patches.len() {
        let surface = soup.patches[number].surface.clone();
        let map = Map::new(&surface, &soup.patches[number].near());
        let drawn: Vec<Drawn> = soup.patches[number].rings.iter().map(|ring| map.draw(&ring.ways)).collect();
        let found = hits(soup, &soup.patches[number], &map, &drawn);
        if found.is_empty() {
            continue;
        }
        let face = soup.patches[number].face;
        if found.len() > MOST {
            return Err(Error::refused(format!("heal: the outlines of face {face} cross in more than {MOST} places")));
        }
        let mut rings = std::mem::take(&mut soup.patches[number].rings);
        let nodes = divided(soup, &mut rings, &found)?;
        // First each outline by itself, then the outlines with each other
        let mut single = Vec::new();
        for ring in rings {
            single.extend(untangled(soup, &map, ring, &nodes, face)?);
        }
        soup.patches[number].rings = together(soup, &map, single, &nodes, face)?;
    }
    Ok(())
}

/// Divides the sides of the rings where they cross. Gives the nodes there.
fn divided(soup: &mut Soup, rings: &mut [Ring], found: &[Hit]) -> Result<Vec<usize>> {
    let mut stops: BTreeMap<[usize; 2], Vec<(f64, usize)>> = BTreeMap::new();
    let mut nodes = Vec::new();
    for hit in found {
        let ends: Vec<usize> = hit.ways.iter().flat_map(|[r, w]| soup.ends(&rings[*r].ways[*w])).collect();
        // Close to a corner the corner takes its part, so that no edge without a length comes into being
        let near = |end: &&usize| (soup.at(**end) - hit.point).length() <= soup.limits.edge.max(LEAST);
        let node = ends.iter().find(near).copied();
        let node = node.unwrap_or_else(|| soup.node(hit.point));
        nodes.push(node);
        for (way, t) in hit.ways.iter().zip(hit.t) {
            if !soup.ends(&rings[way[0]].ways[way[1]]).contains(&node) {
                stops.entry(*way).or_default().push((t, node));
            }
        }
    }
    for (r, ring) in rings.iter_mut().enumerate() {
        let mut ways = Vec::new();
        for (w, way) in ring.ways.drain(..).enumerate() {
            let Some(mut at) = stops.remove(&[r, w]) else {
                ways.push(way);
                continue;
            };
            let sign = if way.curve.end < way.curve.start { -1.0 } else { 1.0 };
            at.sort_by(|a, b| (a.0 * sign).total_cmp(&(b.0 * sign)));
            at.dedup_by(|a, b| a.0 == b.0);
            let (mut from, mut node) = (way.curve.start, way.ends[0]);
            for (to, next) in at.into_iter().chain([(way.curve.end, way.ends[1])]) {
                if to != from {
                    ways.push(Way {
                        curve: way.curve.cut(from, to)?,
                        ends: [node, next],
                        edge: soup.edge(),
                        forward: true,
                    });
                }
                (from, node) = (to, next);
            }
        }
        ring.ways = ways;
    }
    Ok(nodes)
}

/// Takes an outline apart where it comes back to a crossing. What is left are outlines that do not cross themselves.
fn untangled(soup: &mut Soup, map: &Map, ring: Ring, nodes: &[usize], face: u32) -> Result<Vec<Ring>> {
    let nodes: Vec<usize> = nodes.iter().map(|node| soup.root(*node)).collect();
    let mut loops: Vec<Vec<Way>> = Vec::new();
    let mut path: Vec<Way> = Vec::new();
    for way in ring.ways {
        path.push(way);
        let here = soup.root(path[path.len() - 1].ends[1]);
        if !nodes.contains(&here) {
            continue;
        }
        if let Some(i) = path.iter().position(|way| soup.root(way.ends[0]) == here) {
            loops.push(path.split_off(i));
        }
    }
    if !path.is_empty() {
        loops.push(path);
    }
    if loops.len() < 2 {
        return Ok(loops.into_iter().map(|ways| Ring { ways, turned: ring.turned }).collect());
    }
    let drawn: Vec<Drawn> = loops.iter().map(|ways| map.draw(ways)).collect();
    let size = |i: usize| if drawn[i].runs_around() { f64::INFINITY } else { drawn[i].area().abs() };
    let main = (0..loops.len()).fold(0, |best, i| if size(i) > size(best) { i } else { best });
    let mut result = Vec::new();
    for (i, ways) in loops.into_iter().enumerate() {
        if !follows(soup, &ways) {
            return Err(Error::refused(format!(
                "heal: an outline of face {face} crosses itself in a way that nothing \
                                               settles, at {}",
                spot(ways[0].at(0.0))
            )));
        }
        let place = soup.at(ways[0].ends[0]);
        let (p, width) = (drawn[i].at[drawn[i].at.len() / 2], drawn[i].width());
        // Inside of the main one with the same direction it covers a place for the second time
        let twice = i != main && drawn[main].holds(p) && (drawn[i].area() > 0.0) == (drawn[main].area() > 0.0);
        if i == main || (!twice && width > soup.limits.reach) {
            if i != main {
                soup.log(Kind::Crossing, Some(face), place, width, 0.0);
            }
            result.push(Ring { ways, turned: ring.turned });
        } else {
            let far = ways.iter().flat_map(|way| [way.at(0.0), way.middle()]).map(|q| (q - place).length());
            let moved = far.fold(0.0, f64::max).min(width);
            soup.log(Kind::Crossing, Some(face), place, width, moved);
            soup.lost.extend(ways.into_iter().map(|way| way.curve));
        }
    }
    Ok(result)
}

/// Makes one border of outlines that cross each other: the area inside the outer one and outside of all holes.
fn together(soup: &mut Soup, map: &Map, mut rings: Vec<Ring>, nodes: &[usize], face: u32) -> Result<Vec<Ring>> {
    let nodes: Vec<usize> = nodes.iter().map(|node| soup.root(*node)).collect();
    let on = |soup: &Soup, ring: &Ring| -> Vec<usize> {
        let ends = ring.ways.iter().map(|way| soup.root(way.ends[0]));
        ends.filter(|end| nodes.contains(end)).collect()
    };
    let mut drawn: Vec<Drawn> = rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    let common = |i: usize, j: usize| {
        let other = on(soup, &rings[j]);
        // In one place two outlines only touch, as the two halves of an eight do
        on(soup, &rings[i]).iter().filter(|node| other.contains(node)).count() > 1
    };
    let crossed: Vec<usize> = (0..rings.len()).filter(|&i| (0..rings.len()).any(|j| j != i && common(i, j))).collect();
    if crossed.is_empty() {
        return Ok(rings);
    }
    if crossed.iter().any(|i| drawn[*i].runs_around()) {
        return Err(Error::missing("heal: a hole that crosses an outline which runs around its surface,", "healing"));
    }
    let outer = (0..rings.len()).fold(0, |a, b| if drawn[b].area().abs() > drawn[a].area().abs() { b } else { a });
    for (i, ring) in rings.iter_mut().enumerate() {
        if (drawn[i].area() > 0.0) != (i == outer) {
            ring.turn();
            drawn[i] = map.draw(&ring.ways);
        }
    }
    let mut pool = Vec::new();
    let mut cut = (0.0, Vec3::ZERO);
    for &i in &crossed {
        for way in &rings[i].ways {
            // A piece that lies along another outline is on neither side; its middle decides
            let p = map.place(way.middle(), None);
            let stays = crossed.iter().all(|&j| j == i || drawn[j].holds(p) == (j == outer));
            if stays {
                pool.push(way.clone());
            } else {
                let stops = stops(&way.curve, false);
                for t in stops {
                    let q = way.curve.curve.point(t);
                    let far = (crossed.iter().filter(|j| **j != i))
                        .map(|j| drawn[*j].away(map.place(q, None)))
                        .fold(f64::INFINITY, f64::min);
                    if far > cut.0 {
                        cut = (far, q);
                    }
                }
            }
        }
    }
    let mut result: Vec<Ring> = Vec::new();
    while let Some(first) = pool.pop() {
        let mut ways = vec![first];
        while soup.root(ways[ways.len() - 1].ends[1]) != soup.root(ways[0].ends[0]) {
            let here = soup.root(ways[ways.len() - 1].ends[1]);
            let Some(i) = pool.iter().position(|way| soup.root(way.ends[0]) == here) else {
                return Err(Error::refused(format!(
                    "heal: outlines of face {face} cross in a way that nothing settles, at {}",
                    spot(soup.at(here))
                )));
            };
            ways.push(pool.remove(i));
        }
        result.push(Ring { ways, turned: false });
    }
    soup.log(Kind::Crossing, Some(face), cut.1, cut.0, 0.0);
    result.extend(rings.into_iter().enumerate().filter(|(i, _)| !crossed.contains(i)).map(|(_, ring)| ring));
    Ok(result)
}
