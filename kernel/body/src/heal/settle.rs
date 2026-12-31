// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts edges where the surfaces of their faces cross, and corners where their faces meet.

use super::Kind;
use super::lay::{laid, met};
use super::soup::{NOISE, Soup, Way};
use geom::crossing::{Area, Borders, surfaces};
use geom::{Curve, Segment, Surface};
use num::{Result, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// How far an edge may be from its true place without being renewed: what files with 15 digits have, in millimetres.
const EXACT: f64 = 1e-6;
/// How near a renewed spline runs to the true crossing.
const TRACED: f64 = 1e-6;

/// The largest distance of a curve from a surface.
pub(super) fn off(way: &Way, surface: &Surface) -> (f64, Vec3) {
    let count = way.looks().max(4);
    let mut most = (0.0, way.middle());
    for i in 0..=count {
        let p = way.at(i as f64 / count as f64);
        let away = surface.nearest(p).distance.abs();
        if away > most.0 {
            most = (away, p);
        }
    }
    most
}

/// An edge while it finds its place.
struct Edge {
    sides: Vec<[usize; 3]>,
    /// In the direction of the first side.
    way: Way,
    /// The patches beside it, each once.
    patches: Vec<usize>,
}

pub(super) fn settle(soup: &mut Soup) -> Result<()> {
    let mut edges: Vec<Edge> = Vec::new();
    for sides in soup.sides().into_values() {
        let mut patches: Vec<usize> = sides.iter().map(|side| side[0]).collect();
        patches.sort_unstable();
        patches.dedup();
        // The side that fits both surfaces best
        let fits = |side: &[usize; 3]| {
            patches.iter().map(|p| off(soup.way(*side), &soup.patches[*p].surface).0).fold(0.0, f64::max)
        };
        let mut best = (fits(&sides[0]), sides[0]);
        for side in &sides[1..] {
            // Sides that were one edge in the file have the same curve
            if soup.way(*side).curve != soup.way(sides[0]).curve && best.0 > EXACT {
                let own = fits(side);
                if own < best.0 {
                    best = (own, *side);
                }
            }
        }
        let mut way = soup.way(best.1).clone();
        let (gap, worst) = (best.0, place_of_most(soup, &way, &patches));
        let crossed = |[a, b]: [usize; 2]| renewed(soup, &way, a, b);
        let new = if gap <= EXACT { None } else { patches[..].try_into().ok().and_then(crossed) };
        let new = new.or_else(|| {
            // Where the surfaces touch, and at a free edge
            let surfaces: Vec<&Surface> = patches.iter().map(|p| &soup.patches[*p].surface).collect();
            let laid = laid(&way, &surfaces, soup.limits.reach).filter(|_| gap > NOISE && surfaces.len() < 3)?;
            let own = Way { curve: laid.clone(), ..way.clone() };
            let left = surfaces.iter().map(|surface| off(&own, surface).0).fold(0.0, f64::max);
            (left < 0.6 * gap).then_some(laid)
        });
        if let Some(curve) = new {
            let moved = way.off(&curve);
            way.curve = curve;
            if gap > NOISE {
                soup.log(Kind::Apart, Some(soup.patches[patches[0]].face), worst, gap, moved);
            }
        }
        edges.push(Edge { sides, way, patches });
    }
    let mut at: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, edge) in edges.iter().enumerate() {
        for end in soup.ends(&edge.way) {
            let list = at.entry(end).or_default();
            if list.last() != Some(&i) {
                list.push(i);
            }
        }
    }
    for (node, around) in &at {
        corner(soup, &edges, *node, around);
    }
    for edge in &mut edges {
        trim(soup, edge)?;
    }
    for edge in edges {
        let ends = soup.ends(&edge.way);
        for side in &edge.sides {
            let own = soup.way(*side).clone();
            let same = if ends[0] == ends[1] { !own.against(&edge.way.curve) } else { soup.ends(&own) == ends };
            let mut way = if same { edge.way.clone() } else { edge.way.reversed() };
            way.forward = same;
            soup.patches[side[0]].rings[side[1]].ways[side[2]] = way;
        }
    }
    Ok(())
}

fn place_of_most(soup: &Soup, way: &Way, patches: &[usize]) -> Vec3 {
    let all = patches.iter().map(|p| off(way, &soup.patches[*p].surface));
    all.fold((-1.0, Vec3::ZERO), |best, next| if next.0 > best.0 { next } else { best }).1
}

/// The piece of a surface around an edge, larger than the edge by a margin.
fn around(surface: &Surface, way: &Way, margin: f64) -> Area {
    let map = super::map::Map::new(surface, &[way.middle()]);
    let mut places: Vec<Vec2> = Vec::new();
    for t in super::map::stops(&way.curve, false) {
        places.push(map.place(way.curve.curve.point(t), places.last().copied()));
    }
    let far = f64::INFINITY;
    let mut window = [far, -far, far, -far];
    for p in places {
        let (u, v) = (p.x / map.scale[0], p.y / map.scale[1]);
        window = [window[0].min(u), window[1].max(u), window[2].min(v), window[3].max(v)];
    }
    for k in 0..2 {
        let more = margin / map.scale[k];
        (window[2 * k], window[2 * k + 1]) = (window[2 * k] - more, window[2 * k + 1] + more);
    }
    match surface {
        Surface::Spline(spline) => {
            let ends = [spline.domain_u(), spline.domain_v()];
            for k in 0..2 {
                let round = map.period[k] > 0.0;
                let (low, high) =
                    if round { ends[k] } else { (window[2 * k].max(ends[k].0), window[2 * k + 1].min(ends[k].1)) };
                (window[2 * k], window[2 * k + 1]) = (low, high);
            }
        }
        Surface::Sphere { .. } => return Area::whole(surface.clone()),
        Surface::Plane { .. } => {}
        _ => {
            if window[1] - window[0] > 0.9 * TAU {
                (window[0], window[1]) = (0.0, TAU);
            }
            if matches!(surface, Surface::Torus { .. }) && window[3] - window[2] > 0.9 * TAU {
                (window[2], window[3]) = (0.0, TAU);
            }
        }
    }
    Area { surface: surface.clone(), borders: Borders::Window(window) }
}

/// The line on which the surfaces of two faces cross beside an edge. `None` where they only touch, or where none runs
/// within the reach along all of it.
fn renewed(soup: &Soup, way: &Way, a: usize, b: usize) -> Option<Segment> {
    let reach = soup.limits.reach;
    let (one, two) = (&soup.patches[a].surface, &soup.patches[b].surface);
    let margin = 4.0 * reach + 0.05 * way.curve.length().min(20.0);
    let found = surfaces(&around(one, way, margin), &around(two, way, margin), TRACED).ok()?;
    let mut best: Option<(f64, Segment)> = None;
    let closed = soup.root(way.ends[0]) == soup.root(way.ends[1]);
    for line in found.lines {
        let round = line.closed || line.segment.curve.period().is_some();
        if closed && !line.closed {
            continue;
        }
        // Its ends come later, where its corners are. Until then it goes as far as the old one
        let count = way.looks().max(4);
        let apart = (0..=count)
            .map(|i| {
                let p = way.at(i as f64 / count as f64);
                let t = if round { line.segment.curve.nearest(p) } else { line.segment.nearest(p) };
                (line.segment.curve.point(t) - p).length()
            })
            .fold(0.0, f64::max);
        if apart <= reach * 1.5 && best.as_ref().is_none_or(|(least, _)| apart < *least) {
            best = Some((apart, line.segment));
        }
    }
    let line = best?.1;
    let against = way.against(&line);
    if closed {
        let line = line.starting_at(line.nearest(way.at(0.0))).ok()?;
        return Some(if against { line.reversed() } else { line });
    }
    if matches!(line.curve, Curve::Spline(_)) && (line.start_point() - line.end_point()).length() <= EXACT {
        // Begun where the edge begins, it leads to its end without going through its own beginning
        let line = line.starting_at(line.nearest(way.at(0.0))).ok()?;
        let line = if against { line.reversed() } else { line };
        let end = line.nearest(way.at(1.0));
        return (end != line.start).then_some(Segment { end, ..line });
    }
    let sign = if (line.end >= line.start) == against { -1.0 } else { 1.0 };
    let (start, mut end) = match line.curve.period() {
        Some(_) => (line.curve.nearest(way.at(0.0)), line.curve.nearest(way.at(1.0))),
        None => (line.nearest(way.at(0.0)), line.nearest(way.at(1.0))),
    };
    if let Some(period) = line.curve.period() {
        end = start + sign * ((end - start) * sign).rem_euclid(period);
    }
    if start == end {
        return None;
    }
    Some(Segment { curve: line.curve, start, end })
}

/// Moves a node to where its faces and its edges meet.
fn corner(soup: &mut Soup, edges: &[Edge], node: usize, around: &[usize]) {
    let start = soup.at(node);
    let mut patches: Vec<usize> = around.iter().flat_map(|i| edges[*i].patches.iter().copied()).collect();
    patches.sort_unstable();
    patches.dedup();
    // A surface that is too far away cannot be reached, and pulls at nothing
    let reach = soup.limits.reach;
    let near = |surface: &&Surface| surface.nearest(start).distance.abs() <= reach + EXACT;
    let surfaces: Vec<&Surface> = patches.iter().map(|patch| &soup.patches[*patch].surface).filter(near).collect();
    let curves: Vec<&Segment> = around.iter().map(|i| &edges[*i].way.curve).collect();
    let Some(p) = met(start, &surfaces, &curves, 4.0 * reach) else { return };
    let moved = soup.moves(node, p);
    if !(moved <= soup.limits.reach + NOISE) {
        return;
    }
    let root = soup.root(node);
    soup.place[root] = p;
    let gap = around.iter().map(|i| {
        let way = &edges[*i].way;
        let ends = soup.ends(way);
        let of = |k: usize| if ends[k] == root { (way.at(k as f64) - start).length() } else { 0.0 };
        of(0).max(of(1))
    });
    let gap = gap.fold(0.0, f64::max).max(moved);
    if gap > NOISE {
        soup.log(Kind::Corner, None, p, gap, moved);
    }
}

/// Lets an edge begin and end in its corners.
fn trim(soup: &Soup, edge: &mut Edge) -> Result<()> {
    let [a, b] = soup.ends(&edge.way);
    let ends = [soup.place[a], soup.place[b]];
    let way = &mut edge.way;
    let old = way.curve.clone();
    if a == b {
        let t = old.nearest(ends[0]);
        if (old.start_point() - old.end_point()).length() < EXACT {
            way.curve = old.starting_at(t)?;
        }
        return Ok(());
    }
    if let Curve::Line { .. } = &old.curve {
        // Straight from corner to corner, unless that leaves the surfaces
        if let Some(direction) = (ends[1] - ends[0]).unit()
            && direction.dot(old.end_point() - old.start_point()) > 0.0
        {
            let line = Curve::Line { origin: ends[0], direction };
            let line = Segment { curve: line, start: 0.0, end: (ends[1] - ends[0]).length() };
            let far = (ends[0] - old.curve.point(old.curve.nearest(ends[0]))).length();
            let far = far.max((ends[1] - old.curve.point(old.curve.nearest(ends[1]))).length());
            if far > 1e-9 {
                way.curve = line;
                return Ok(());
            }
        }
    }
    let mut curve = old.clone();
    let runs = |curve: &Segment| if curve.end < curve.start { -1.0 } else { 1.0 };
    let mut sign = runs(&curve);
    for (k, p) in ends.into_iter().enumerate() {
        let from = if k == 0 { curve.start } else { curve.end };
        let t = match (&curve.curve, curve.curve.period()) {
            (Curve::Spline(spline), _) => {
                let (low, high) = spline.domain();
                // Only beside its old end: a closed curve is at the same place twice
                let speed = spline.derivatives(from)[1].length().max(1e-300);
                let wide = (10.0 * soup.limits.reach + 0.05 * (ends[1] - ends[0]).length()) / speed;
                let t = spline.nearest_between(p, (from - wide).max(low), (from + wide).min(high));
                let away = (spline.point(t) - p).length();
                // At its last knot the curve goes on to the corner
                let last = if (k == 1) == (sign > 0.0) { high } else { low };
                if away > EXACT * 0.1 && away <= 2.0 * soup.limits.reach && t == last {
                    let whole = if k == 0 {
                        Segment { start: last, ..curve.clone() }
                    } else {
                        Segment { end: last, ..curve.clone() }
                    };
                    if let Ok(longer) = whole.extended_to(k == 1, p, 1) {
                        // It may count its parameters anew, and the other way
                        curve = longer;
                        sign = runs(&curve);
                        continue;
                    }
                }
                t
            }
            (round, Some(period)) => {
                let t = round.nearest(p);
                t + ((from - t) / period).round() * period
            }
            (line, None) => line.nearest(p),
        };
        if k == 0 { curve.start = t } else { curve.end = t }
    }
    // An edge that would turn around has lost its length. It keeps its old ends, and `look` names it
    let turned = (curve.end - curve.start) * sign <= 0.0 && !matches!(old.curve, Curve::Spline(_));
    if !turned && curve.start != curve.end {
        way.curve = curve;
    }
    Ok(())
}
