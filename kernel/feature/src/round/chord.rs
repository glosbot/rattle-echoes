// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that are given by the straight distance between both places that the ball touches.

use crate::chamfer::edges::Sights;
use crate::fillet::{Radius, Rounding};
use crate::ground::Ground;
use body::{Shapes, Topology};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3, solve};
use std::collections::BTreeMap;

/// So many places along an edge are looked at first, and at most so many times two of them.
const PLACES: usize = 16;
const MOST: usize = 5;
/// The radius between two places goes no farther beside the true one, in parts of the chord.
const NEAR: f64 = 1e-6;

/// Roundings with a radius in the place of a chord. Along edges on which the radius changes they follow the edges in order.
pub(crate) fn resolved(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> Result<Vec<Rounding>> {
    let mut made = Vec::new();
    for rounding in roundings {
        let Radius::Chord(chord) = rounding.radius else {
            made.push(rounding.clone());
            continue;
        };
        if !(chord.is_finite() && chord > 1e-6) {
            return Err(Error::refused(format!("a rounding with a chord of {chord} mm")));
        }
        // Edges without an angle have no chord. They are left out or refused with every other rounding
        let (smooth, edges) = parted(shapes, topology, &rounding.edges)?;
        if !smooth.is_empty() {
            made.push(Rounding { edges: smooth, radius: Radius::Constant(chord), smooth: rounding.smooth });
        }
        for run in runs(shapes, topology, &edges)? {
            let mut own = Balls::new(shapes, topology, chord);
            let radius = own.along(&run)?;
            let edges = run.iter().map(|(edge, _)| *edge).collect();
            made.push(Rounding { edges, radius, smooth: rounding.smooth });
        }
    }
    // Equal ones belong together, so that they are seen in a corner
    let mut joined: Vec<Rounding> = Vec::new();
    for rounding in made {
        let same = joined.iter_mut().find(|own| {
            own.smooth == rounding.smooth
                && matches!((&own.radius, &rounding.radius), (Radius::Constant(a), Radius::Constant(b)) if a == b)
        });
        match same {
            Some(own) => own.edges.extend(rounding.edges),
            None => joined.push(rounding),
        }
    }
    Ok(joined)
}

/// The edges at which the faces go on into each other, and the others.
fn parted(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<(Vec<u32>, Vec<u32>)> {
    let count = topology.edges.len();
    if let Some(edge) = edges.iter().find(|edge| **edge as usize >= count) {
        return Err(Error::argument(format!("the body has {count} edges and none with the number {edge}")));
    }
    let mut sights = Sights::new(shapes, topology);
    let (mut smooth, mut sharp) = (Vec::new(), Vec::new());
    for edge in edges {
        let curve = &topology.edges[*edge as usize].curve;
        let all = [0.0, 0.5, 1.0].map(|share| sights.at(*edge, curve.start + (curve.end - curve.start) * share));
        let mut is_smooth = true;
        for sight in all {
            is_smooth &= sight?.smooth();
        }
        if is_smooth { smooth.push(*edge) } else { sharp.push(*edge) }
    }
    Ok((smooth, sharp))
}

type Run = Vec<(u32, bool)>;

/// The edges in runs that go on into each other, each edge with "walked from its start to its end".
fn runs(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<Vec<Run>> {
    if let Some(twice) = (1..edges.len()).find(|place| edges[..*place].contains(&edges[*place])) {
        return Err(Error::argument(format!("edge {} is there twice", edges[twice])));
    }
    let mut left: Vec<u32> = edges.to_vec();
    let mut found = Vec::new();
    while let Some(first) = left.first().copied() {
        // In the order in which they hang together, with those between them that are not named
        let chain = crate::fillet::tangent_run(shapes, topology, first)?;
        let named: Vec<bool> = chain.iter().map(|edge| left.contains(edge)).collect();
        let count = chain.len();
        let closed = count > 2 && meet(topology, chain[count - 1], chain[0]);
        // A closed chain may have to begin behind a gap
        let shift = if closed { (0..count).find(|i| !named[(i + count - 1) % count]).unwrap_or(0) } else { 0 };
        let mut run: Vec<u32> = Vec::new();
        for i in 0..=count {
            let at = (i + shift) % count;
            if i < count && named[at] {
                run.push(chain[at]);
            } else if !run.is_empty() {
                left.retain(|edge| !run.contains(edge));
                found.push(directed(topology, &std::mem::take(&mut run)));
            }
        }
    }
    Ok(found)
}

fn meet(topology: &Topology, one: u32, other: u32) -> bool {
    let ends = |edge: u32| topology.edges[edge as usize].corners;
    matches!((ends(one), ends(other)), (Some(a), Some(b)) if a.iter().any(|corner| b.contains(corner)))
}

fn directed(topology: &Topology, run: &[u32]) -> Run {
    let ends = |edge: u32| topology.edges[edge as usize].corners;
    let mut found = Vec::new();
    let mut at = None;
    for (i, edge) in run.iter().enumerate() {
        let forward = match (ends(*edge), at, run.get(i + 1).and_then(|next| ends(*next))) {
            (Some([start, _]), Some(at), _) => start == at,
            (Some([_, end]), None, Some(next)) => next.contains(&end),
            _ => true,
        };
        at = ends(*edge).map(|[start, end]| if forward { end } else { start });
        found.push((*edge, forward));
    }
    found
}

/// The balls of one chord.
struct Balls<'a> {
    topology: &'a Topology,
    chord: f64,
    sights: Sights<'a>,
    grounds: BTreeMap<u32, Ground<'a>>,
}

impl<'a> Balls<'a> {
    fn new(shapes: &'a Shapes, topology: &'a Topology, chord: f64) -> Balls<'a> {
        let used = topology.faces.iter().map(|face| face.surface);
        let grounds = used.filter_map(|surface| Some((surface, Ground::new(shapes.surfaces.get(surface as usize)?))));
        Balls { topology, chord, sights: Sights::new(shapes, topology), grounds: grounds.collect() }
    }

    /// The radius along a run of edges: one number, or places with cubics between them that are near enough.
    fn along(&mut self, run: &Run) -> Result<Radius> {
        let topology = self.topology;
        let curves: Vec<&Segment> = run.iter().map(|(edge, _)| &topology.edges[*edge as usize].curve).collect();
        let whole: f64 = curves.iter().map(|curve| curve.length()).sum();
        let mut places: Vec<(f64, f64)> = Vec::new();
        let mut begin = 0.0;
        for ((edge, forward), curve) in run.iter().zip(curves) {
            let length = curve.length();
            let mut count = PLACES;
            let mut radii = self.radii(*edge, *forward, curve, count)?;
            for _ in 0..MOST {
                // Four neighbours tell how far the cubic between two places is off
                let bent = radii.windows(5).map(|r| (r[0] - 4.0 * r[1] + 6.0 * r[2] - 4.0 * r[3] + r[4]).abs());
                let steps = radii.windows(3).map(|r| (r[0] - 2.0 * r[1] + r[2]).abs() / 8.0);
                // At a highest or lowest place the slope is 0, which costs more
                let turn = radii.windows(3).zip(steps);
                let turn = turn.filter(|(r, _)| (r[1] - r[0]) * (r[2] - r[1]) <= 0.0).map(|(_, off)| off);
                if bent.chain(turn).fold(0.0, f64::max) <= NEAR * self.chord {
                    break;
                }
                count *= 2;
                radii = self.radii(*edge, *forward, curve, count)?;
            }
            for (i, radius) in radii.into_iter().enumerate().skip(usize::from(!places.is_empty())) {
                #[allow(clippy::cast_precision_loss)]
                let share = (begin + length * i as f64 / count as f64) / whole;
                places.push((share, radius));
            }
            begin += length;
        }
        let first = places[0].1;
        if places.iter().all(|(_, radius)| (radius - first).abs() <= 1e-9 * first) {
            return Ok(Radius::Constant(exact(first)));
        }
        if let Some(last) = places.last_mut() {
            last.0 = 1.0;
            // A closed chain ends as it begins
            if (last.1 - first).abs() <= 1e-9 * first {
                last.1 = first;
            }
        }
        Ok(Radius::Along(places))
    }

    /// The radius at even lengths along an edge.
    fn radii(&mut self, edge: u32, forward: bool, curve: &Segment, count: usize) -> Result<Vec<f64>> {
        let mut found = Vec::with_capacity(count + 1);
        for t in even(curve, count) {
            found.push(self.radius(edge, curve, t)?);
        }
        if !forward {
            found.reverse();
        }
        Ok(found)
    }

    /// The radius of the ball in the plane square to an edge whose two contacts are as far apart as the chord.
    fn radius(&mut self, edge: u32, curve: &Segment, t: f64) -> Result<f64> {
        let on = curve.curve.point(t);
        let none = |why: &str| {
            Error::refused(format!("a rounding with this chord {why} near {}", crate::faces::parts::place(on)))
        };
        let along = curve.curve.tangent(t).ok_or_else(|| Error::broken("an edge stands still"))?;
        let sight = self.sights.at(edge, t)?;
        let faces = &self.topology.edges[edge as usize].faces;
        let walls = [0, 1].map(|k| &self.topology.faces[faces[k] as usize]);
        let sign = if sight.outer() { -1.0 } else { 1.0 };
        // Between the planes that touch the faces at the edge
        let cos = sight.out[0].dot(sight.out[1]);
        let half = ((1.0 + cos) / 2.0).max(0.0).sqrt();
        let sine = ((1.0 - cos) / 2.0).max(0.0).sqrt();
        if sine < 1e-3 || half < 1e-3 {
            return Err(none("has no ball, because the faces are almost one"));
        }
        let mut radius = self.chord / (2.0 * sine);
        let middle = (sight.out[0] + sight.out[1]).unit().ok_or_else(|| Error::broken("an edge without an angle"))?;
        let grounds = &self.grounds;
        let look = |k: usize, p: Vec3| -> Option<(f64, Vec3)> {
            let ground = grounds.get(&walls[k].surface)?;
            let foot = ground.nearest(p, None);
            let normal = ground.surface.normal(foot.u, foot.v)?;
            Some(if walls[k].reversed { (-foot.distance, -normal) } else { (foot.distance, normal) })
        };
        let mut centre = on + middle * (sign * radius / half);
        // The ball with a radius that touches both faces and stands in the plane, and how far apart its contacts are
        let mut rest = |radius: f64| -> Option<f64> {
            let mut last = f64::INFINITY;
            for _ in 0..40 {
                let ((d0, n0), (d1, n1)) = (look(0, centre)?, look(1, centre)?);
                let values = [d0 - sign * radius, d1 - sign * radius, (centre - on).dot(along)];
                let step = solve([n0, n1, along].map(|n| [n.x, n.y, n.z]), values)?;
                let step = Vec3::new(step[0], step[1], step[2]);
                let size = step.length();
                // The last digits do not come to rest
                if size < 1e-13 * (1.0 + centre.length()) || (size < 1e-10 && size >= last) {
                    return Some(((centre - n0 * d0) - (centre - n1 * d1)).length());
                }
                last = size;
                centre = centre - step * (2.0 * radius / size).min(1.0);
            }
            None
        };
        // With two radii the line between them leads to the next one
        let mut before: Option<(f64, f64)> = None;
        for _ in 0..40 {
            let Some(far) = rest(radius) else { break };
            let off = far - self.chord;
            if off.abs() <= 1e-12 * self.chord {
                return Ok(radius);
            }
            let slope = match before {
                Some((old, off_old)) if (radius - old).abs() > 1e-14 * radius => (off - off_old) / (radius - old),
                _ => far / radius,
            };
            if off.abs() <= 1e-9 * self.chord && before.is_some_and(|(_, old)| off.abs() >= old.abs()) {
                return Ok(radius);
            }
            before = Some((radius, off));
            let next = if slope > 1e-6 { radius - off / slope } else { radius * self.chord / far };
            radius = next.clamp(0.5 * radius, 2.0 * radius);
        }
        Err(none("finds no ball that touches both faces"))
    }
}

/// Away from the noise of the last digits, so that equal roundings get the same number.
fn exact(radius: f64) -> f64 {
    let unit = 10f64.powi(12 - radius.log10().ceil() as i32);
    (radius * unit).round() / unit
}

/// Parameters of a curve at even lengths, from its start to its end.
fn even(curve: &Segment, count: usize) -> Vec<f64> {
    let way = curve.end - curve.start;
    #[allow(clippy::cast_precision_loss)]
    let share = |i: usize, all: usize| i as f64 / all as f64;
    if matches!(curve.curve, Curve::Line { .. } | Curve::Circle { .. }) {
        return (0..=count).map(|i| curve.start + way * share(i, count)).collect();
    }
    // The length up to many parameters, by the rule of Simpson
    const CELLS: usize = 1024;
    let speed = |part: f64| curve.curve.derivatives(curve.start + way * part)[1].length();
    let mut table = vec![0.0];
    for cell in 0..CELLS {
        let [a, b] = [cell, cell + 1].map(|cell| share(cell, CELLS));
        table.push(table[cell] + (speed(a) + 4.0 * speed((a + b) / 2.0) + speed(b)) * (b - a) / 6.0);
    }
    let whole = table[CELLS];
    let find = |i: usize| {
        let wanted = whole * share(i, count);
        let cell = table.partition_point(|length| *length <= wanted).clamp(1, CELLS) - 1;
        let begin = share(cell, CELLS);
        let mut part = begin;
        for _ in 0..4 {
            let done =
                table[cell] + (speed(begin) + 4.0 * speed((begin + part) / 2.0) + speed(part)) * (part - begin) / 6.0;
            part += (wanted - done) / speed(part).max(1e-12);
        }
        curve.start + way * part.clamp(0.0, 1.0)
    };
    (0..=count).map(find).collect()
}
