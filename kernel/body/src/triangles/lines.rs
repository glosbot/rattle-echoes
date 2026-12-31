// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The points on the edges of a body. Every edge is divided once, so the faces beside it share its points.
//!
//! Along an edge each place says how long a step may be there. The number of steps is the length of the edge counted in
//! such steps, and the points divide that count evenly: where the edge bends more they lie closer.

use super::refine::step_by_bend;
use super::wanted::{Fineness, Limits, size};
use crate::measure::Ground;
use crate::{Shapes, Topology};
use geom::{Curve, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// So many places are looked at on a circle, and on a line where the length of the steps changes.
const PLACES: usize = 96;
/// The most places on a spline.
const MOST_PLACES: usize = 6000;
/// The most steps of one edge.
const MOST: f64 = 4e6;
/// Two pieces of a spline that meet with a larger angle than this, in radians, meet in a kink: 0.1 degrees, below which the
/// car industry sees one smooth line.
const KINK: f64 = 0.0018;

/// A place on an edge.
#[derive(Clone, Copy, Debug)]
struct Place {
    t: f64,
    /// The length of the edge up to here.
    along: f64,
    /// The longest step that is allowed here.
    step: f64,
}

/// The pieces of an edge between its kinks.
type Pieces = Vec<Vec<Place>>;

pub(super) struct Lines<'a> {
    topology: &'a Topology,
    /// First the corners of the topology, then the points on the edges. Those of an edge that was divided again stay here
    /// unused.
    pub points: Vec<Vec3>,
    /// The number of every point of each edge, from its start to its end. A closed one ends with the first again.
    pub of: Vec<Vec<u32>>,
    /// The place on the exact edge in the middle of each step.
    pub middles: Vec<Vec<Vec3>>,
    pieces: Vec<Pieces>,
    /// The fewest steps of each edge.
    pub least: Vec<usize>,
    /// So many times as many steps as the places ask for.
    pub closer: Vec<f64>,
    /// The number of steps is a multiple of this.
    multiple: usize,
    /// How far each edge lies from its pieces.
    pub off: Vec<f64>,
    limits: Limits,
    share: Vec<f64>,
}

/// Whether a surface bends in more than one direction, so that the middle of a triangle lies farther away than its sides.
pub(super) fn bends_twice(surface: &Surface) -> bool {
    matches!(surface, Surface::Sphere { .. } | Surface::Torus { .. } | Surface::Spline(_))
}

impl<'a> Lines<'a> {
    pub fn new(shapes: &Shapes, topology: &'a Topology, wanted: &Fineness, multiple: usize) -> Result<Lines<'a>> {
        let count = topology.edges.len();
        let surface = |face: &u32| &shapes.surfaces[topology.faces[*face as usize].surface as usize];
        let limits = wanted.outer();
        let share: Vec<f64> = topology
            .edges
            .iter()
            .map(|edge| if edge.faces.iter().map(surface).any(bends_twice) { 0.5 } else { 1.0 })
            .collect();
        let mut pieces = Vec::with_capacity(count);
        for (number, edge) in topology.edges.iter().enumerate() {
            let grounds: Vec<Ground> = edge.faces.iter().map(|face| Ground::new(surface(face))).collect();
            let near = |p: Vec3| wanted.near(p, &edge.faces, Some(number as u32));
            let varies = wanted.slope().is_some() || !wanted.finer.is_empty();
            // Beside a round face the rows need room for the ways across between them
            let mut own = limits;
            if wanted.slope().is_none() && grounds.iter().any(|g| !matches!(g.surface, Surface::Plane { .. })) {
                own.longest *= 0.8;
            }
            let even = wanted.slope().is_some();
            let free = edge.corners.is_none();
            pieces.push(places(&edge.curve, &grounds, &own, share[number], &near, [varies, even, free])?);
        }
        let mut pairs: Vec<([u32; 2], usize)> = Vec::new();
        let mut least = vec![1; count];
        for (number, edge) in topology.edges.iter().enumerate() {
            match edge.corners {
                Some([a, b]) if a != b => pairs.push(([a.min(b), a.max(b)], number)),
                _ => least[number] = if limits.steps.is_some() { 3 } else { 4 },
            }
        }
        pairs.sort_unstable();
        for pair in pairs.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
            for number in [pair[0].1, pair[1].1] {
                if !matches!(topology.edges[number].curve.curve, Curve::Line { .. }) {
                    least[number] = 2;
                }
            }
        }
        let mut lines = Lines {
            topology,
            points: topology.corners.clone(),
            of: vec![Vec::new(); count],
            middles: vec![Vec::new(); count],
            pieces,
            least,
            closer: vec![1.0; count],
            multiple,
            off: vec![0.0; count],
            limits,
            share,
        };
        if let Some(slope) = wanted.slope() {
            lines.grade(slope);
        }
        for number in 0..count {
            lines.divide(number)?;
        }
        Ok(lines)
    }

    /// The length of an edge as its places have it.
    fn length(&self, number: usize) -> f64 {
        self.pieces[number].iter().map(|piece| piece[piece.len() - 1].along).sum()
    }

    /// Makes the steps change slowly, also around corners: `slope` is how much longer a step may be a millimetre away.
    fn grade(&mut self, slope: f64) {
        let edges = &self.topology.edges;
        let mut corner = vec![f64::INFINITY; self.topology.corners.len()];
        for (number, edge) in edges.iter().enumerate() {
            let pieces = &mut self.pieces[number];
            for piece in pieces.iter_mut() {
                // A piece that is shorter than its step has one step, as long as itself
                let length = piece[piece.len() - 1].along;
                piece.iter_mut().for_each(|place| place.step = place.step.min(length));
            }
            soften(pieces, slope, edge.corners.is_none_or(|[a, b]| a == b));
            if let Some([a, b]) = edge.corners {
                let (first, last) = (pieces[0][0].step, last_of(pieces).step);
                corner[a as usize] = corner[a as usize].min(first);
                corner[b as usize] = corner[b as usize].min(last);
            }
        }
        let lengths: Vec<f64> = (0..edges.len()).map(|number| self.length(number)).collect();
        // Each round carries a small step over one more edge
        for _ in 0..64 {
            let mut changed = false;
            for (edge, length) in edges.iter().zip(&lengths) {
                let Some([a, b]) = edge.corners else { continue };
                for (from, to) in [(a as usize, b as usize), (b as usize, a as usize)] {
                    let most = corner[from] + slope * length;
                    if corner[to] > most * (1.0 + 1e-9) {
                        corner[to] = most;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for (number, edge) in edges.iter().enumerate() {
            let Some([a, b]) = edge.corners else { continue };
            let pieces = &mut self.pieces[number];
            let first = &mut pieces[0][0];
            first.step = first.step.min(corner[a as usize]);
            if let Some(last) = pieces.last_mut().and_then(|piece| piece.last_mut()) {
                last.step = last.step.min(corner[b as usize]);
            }
            soften(pieces, slope, a == b);
        }
    }

    /// Shorter steps near places on this edge: each as the number of a point of the edge and the longest step there. True
    /// when that changes the edge; `grade_again` then divides it.
    pub fn crowd(&mut self, number: usize, places: &[(usize, f64)], slope: f64) -> bool {
        if self.is_counted(number) {
            return false;
        }
        let count = self.of[number].len() - 1;
        let length = self.length(number);
        let mut changed = false;
        // The points divide the edge into pieces that count the same, so the place of a point is found by counting
        let along: Vec<f64> = self.counted(number, count);
        for &(point, step) in places {
            let step = step.max(self.limits.smallest).max(length * 1e-4);
            let mut from = 0.0;
            for piece in &mut self.pieces[number] {
                for place in piece.iter_mut() {
                    let most = step + slope * (from + place.along - along[point]).abs();
                    if place.step > most * 1.05 {
                        place.step = most;
                        changed = true;
                    }
                }
                from += piece[piece.len() - 1].along;
            }
        }
        changed
    }

    /// Carries shorter steps around the corners to the next edges, and divides all edges again.
    pub fn grade_again(&mut self, slope: f64) -> Result<()> {
        self.grade(slope);
        (0..self.of.len()).try_for_each(|number| self.divide(number))
    }

    /// Makes the first and the last steps of edges shorter that are more than three times as long as those of other edges at
    /// the same corner. Leaves out the edges in `fixed`; gives back those that changed.
    pub fn follow(&mut self, slope: f64, fixed: &BTreeSet<u32>) -> Result<BTreeSet<u32>> {
        let mut result = BTreeSet::new();
        for _ in 0..16 {
            let ends = |lines: &Lines, number: usize| {
                let of = &lines.of[number];
                let step = |a: usize, b: usize| size(lines.points[of[a] as usize] - lines.points[of[b] as usize]);
                [step(0, 1), step(of.len() - 2, of.len() - 1)]
            };
            let mut least = vec![f64::INFINITY; self.topology.corners.len()];
            for (number, edge) in self.topology.edges.iter().enumerate() {
                for (corner, step) in edge.corners.iter().flatten().zip(ends(self, number)) {
                    least[*corner as usize] = least[*corner as usize].min(step);
                }
            }
            let mut changed = false;
            for (number, edge) in self.topology.edges.iter().enumerate() {
                let Some(corners) = edge.corners else { continue };
                if fixed.contains(&(number as u32)) {
                    continue;
                }
                let last = self.of[number].len() - 1;
                let wanted = corners.map(|corner| 2.0 * least[corner as usize]);
                let places: Vec<(usize, f64)> = [0, last]
                    .into_iter()
                    .zip(ends(self, number).into_iter().zip(wanted))
                    .filter(|(_, (step, wanted))| *step > 1.5 * wanted)
                    .map(|(place, (_, wanted))| (place, wanted * self.closer[number]))
                    .collect();
                if !places.is_empty() && self.crowd(number, &places, slope) {
                    self.divide(number)?;
                    result.insert(number as u32);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        Ok(result)
    }

    /// The length up to each point when the edge is divided into so many steps.
    fn counted(&self, number: usize, count: usize) -> Vec<f64> {
        let edge = &self.topology.edges[number].curve;
        let at = self.spread(number, count);
        let mut along = vec![0.0; at.len()];
        let mut from = 0.0;
        let mut next = 0;
        let forward = edge.end >= edge.start;
        for piece in &self.pieces[number] {
            for pair in piece.windows(2) {
                let past = |t: f64| if forward { t <= pair[1].t } else { t >= pair[1].t };
                while next < at.len() && past(at[next]) {
                    let part = (at[next] - pair[0].t) / (pair[1].t - pair[0].t);
                    along[next] = from + pair[0].along + (pair[1].along - pair[0].along) * part.clamp(0.0, 1.0);
                    next += 1;
                }
            }
            from += piece[piece.len() - 1].along;
        }
        along[next..].iter_mut().for_each(|along| *along = from);
        along
    }

    /// Whether the number of steps of an edge was given with the wish, so that nothing else may change it.
    pub fn is_counted(&self, number: usize) -> bool {
        self.limits.steps.is_some() && matches!(self.topology.edges[number].curve.curve, Curve::Circle { .. })
    }

    /// Makes the steps of an edge a third shorter. False when they are as short as they can be. Refused where the number
    /// of steps was given.
    pub fn shorten(&mut self, number: usize) -> Result<bool> {
        if self.is_counted(number) {
            let faces: Vec<String> = self.topology.edges[number].faces.iter().map(u32::to_string).collect();
            return Err(Error::refused(format!(
                "with so few steps the borders of face {} go through each other, or its triangles fold",
                faces.join(" or ")
            )));
        }
        if self.closer[number] >= 1024.0 {
            return Ok(false);
        }
        self.closer[number] *= 1.5;
        self.least[number] = self.least[number].max((3 * (self.of[number].len() - 1)).div_ceil(2));
        self.divide(number)?;
        Ok(true)
    }

    /// Brings the steps of an edge closer until they lie within this distance of it. True when that changed them.
    pub fn within(&mut self, number: usize, distance: f64) -> Result<bool> {
        let mut changed = false;
        while self.off[number] > distance * self.share[number] && self.closer[number] < 1e4 {
            self.closer[number] *= 1.42;
            self.divide(number)?;
            changed = true;
        }
        Ok(changed)
    }

    /// Gives an edge these points, which lie on it.
    pub fn take(&mut self, number: usize, places: &[Vec3]) {
        let edge = &self.topology.edges[number];
        let first = self.points.len() as u32;
        let last = places.len() - 1;
        let numbers: Vec<u32> = match edge.corners {
            Some([a, b]) => {
                self.points.extend(&places[1..last]);
                [a].into_iter().chain(first..first + last as u32 - 1).chain([b]).collect()
            }
            None => {
                self.points.extend(&places[..last]);
                (first..first + last as u32).chain([first]).collect()
            }
        };
        self.of[number] = numbers;
        let curve = &edge.curve;
        self.middles[number] =
            places.windows(2).map(|p| curve.curve.point(curve.nearest((p[0] + p[1]) * 0.5))).collect();
        let off = places.windows(2).zip(&self.middles[number]).map(|(p, m)| size((p[0] + p[1]) * 0.5 - *m));
        self.off[number] = off.fold(0.0, f64::max);
    }

    /// Divides an edge, again if it was divided already.
    pub fn divide(&mut self, number: usize) -> Result<()> {
        let edge = &self.topology.edges[number];
        let mut wanted: f64 = 0.0;
        for piece in &self.pieces[number] {
            wanted += (steps(piece) * self.closer[number] - 1e-6).ceil().max(1.0);
        }
        if !(wanted <= MOST) {
            return Err(Error::limit(format!("an edge of {wanted:.0} steps; {MOST:.0} are the most")));
        }
        let round = |count: usize| count.div_ceil(self.multiple) * self.multiple;
        let mut count = round((wanted as usize).max(self.least[number]).max(self.pieces[number].len()));
        let mut at = self.spread(number, count);
        let allowed = self.limits.distance * self.share[number];
        let mut off = furthest(&edge.curve, &at);
        // Places between those that were looked at can bend more
        if self.limits.steps.is_none() || matches!(edge.curve.curve, Curve::Spline(_)) {
            for _ in 0..24 {
                let shortest = self.length(number) / count as f64;
                if off <= allowed * (1.0 + 1e-6) || shortest < 2.0 * self.limits.smallest {
                    break;
                }
                // Rounding alone is mended by one step more
                count = round(if off <= allowed * 1.02 { count + 1 } else { count + count.div_ceil(4) });
                at = self.spread(number, count);
                off = furthest(&edge.curve, &at);
            }
        }
        // Rounding the count up can make the steps shorter than the smallest
        for _ in 0..64 {
            let fewer = count - self.multiple;
            let short = |at: &[f64]| at.windows(2).any(|t| self.chord(number, t) < self.limits.smallest * (1.0 - 1e-9));
            if fewer < self.least[number].max(self.pieces[number].len()) || !short(&at) || self.closer[number] > 1.0 {
                break;
            }
            count = fewer;
            at = self.spread(number, count);
            off = furthest(&edge.curve, &at);
        }
        let first = self.points.len() as u32;
        let curve = &edge.curve.curve;
        self.middles[number] = at.windows(2).map(|t| curve.point((t[0] + t[1]) * 0.5)).collect();
        let inner = at.len() - 2;
        let numbers = match edge.corners {
            Some([a, b]) => {
                self.points.extend(at[1..=inner].iter().map(|t| curve.point(*t)));
                [a].into_iter().chain(first..first + inner as u32).chain([b]).collect()
            }
            None => {
                self.points.extend(at[..=inner].iter().map(|t| curve.point(*t)));
                (first..=first + inner as u32).chain([first]).collect()
            }
        };
        self.of[number] = numbers;
        self.off[number] = off;
        Ok(())
    }

    fn chord(&self, number: usize, ends: &[f64]) -> f64 {
        let curve = &self.topology.edges[number].curve.curve;
        size(curve.point(ends[1]) - curve.point(ends[0]))
    }

    /// The parameters that divide an edge into so many steps.
    fn spread(&self, number: usize, count: usize) -> Vec<f64> {
        let pieces = &self.pieces[number];
        let shares: Vec<f64> = pieces.iter().map(|piece| steps(piece)).collect();
        let mut counts = vec![1; pieces.len()];
        for _ in pieces.len()..count {
            // The piece whose steps are the longest gets one more
            let need = |i: &usize| shares[*i] / counts[*i] as f64;
            let next = if pieces.len() == 1 {
                0
            } else {
                (1..pieces.len()).fold(0, |best, i| if need(&i) > need(&best) { i } else { best })
            };
            counts[next] += 1;
        }
        let mut at = vec![pieces[0][0].t];
        for (piece, count) in pieces.iter().zip(counts) {
            divided(piece, count, &mut at);
        }
        at
    }
}

fn last_of(pieces: &Pieces) -> Place {
    let piece = &pieces[pieces.len() - 1];
    piece[piece.len() - 1]
}

/// How many steps lie between two places.
fn between(a: &Place, b: &Place) -> f64 {
    (b.along - a.along) * 0.5 * (1.0 / a.step + 1.0 / b.step)
}

/// How many steps a piece takes.
fn steps(piece: &[Place]) -> f64 {
    piece.windows(2).map(|pair| between(&pair[0], &pair[1])).sum()
}

/// Adds the ends of `count` steps that count the same, without the beginning of the first.
fn divided(piece: &[Place], count: usize, at: &mut Vec<f64>) {
    let whole = steps(piece);
    let (mut next, mut done) = (0, 0.0);
    for k in 1..count {
        let wanted = whole * k as f64 / count as f64;
        while next + 2 < piece.len() && done + between(&piece[next], &piece[next + 1]) < wanted {
            done += between(&piece[next], &piece[next + 1]);
            next += 1;
        }
        let (a, b) = (&piece[next], &piece[next + 1]);
        // The count grows between two places by a line: a x + b x² = the rest
        let (from, to) = (1.0 / a.step, 1.0 / b.step);
        let rest = (wanted - done) / (b.along - a.along).max(f64::MIN_POSITIVE);
        let root = (from * from + 2.0 * (to - from) * rest).max(0.0).sqrt();
        let part = if rest > 0.0 { 2.0 * rest / (from + root) } else { 0.0 };
        at.push(a.t + (b.t - a.t) * part.clamp(0.0, 1.0));
    }
    at.push(piece[piece.len() - 1].t);
}

/// Lets no step be longer than a neighbour with what `slope` adds on the way there.
fn soften(pieces: &mut Pieces, slope: f64, closed: bool) {
    // Kinks do not stop it: the steps on both sides are neighbours
    let mut all: Vec<&mut Place> = pieces.iter_mut().flatten().collect();
    for _ in 0..if closed { 2 } else { 1 } {
        for turn in 0..2 {
            for i in 1..all.len() {
                let (a, b) = if turn == 0 { (i - 1, i) } else { (all.len() - i, all.len() - i - 1) };
                // Between two pieces the count begins again, and the way is nothing
                let way = (all[b].along - all[a].along).abs();
                let way = if all[a].t == all[b].t { 0.0 } else { way };
                all[b].step = all[b].step.min(all[a].step + slope * way);
            }
        }
        if closed {
            let last = all.len() - 1;
            let least = all[0].step.min(all[last].step);
            (all[0].step, all[last].step) = (least, least);
        }
    }
}

/// How far the curve lies from the straight lines between these places.
fn furthest(curve: &Segment, at: &[f64]) -> f64 {
    let mut off: f64 = 0.0;
    match &curve.curve {
        Curve::Line { .. } => {}
        Curve::Circle { radius, .. } => {
            for pair in at.windows(2) {
                let sin = ((pair[1] - pair[0]) * 0.25).sin();
                off = off.max(2.0 * radius * sin * sin);
            }
        }
        other => {
            for pair in at.windows(2) {
                let place = |part: f64| other.point(pair[0] + (pair[1] - pair[0]) * part);
                let (a, b) = (place(0.0), place(1.0));
                let way = b - a;
                for part in [0.25, 0.5, 0.75] {
                    let to = place(part) - a;
                    let along = (to.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                    off = off.max(size(to - way * along));
                }
            }
        }
    }
    off
}

/// Where a spline has a kink, between these parameters.
fn kinks(spline: &Spline, low: f64, high: f64) -> Vec<f64> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < spline.knots.len() {
        let t = spline.knots[i];
        let times = spline.knots[i..].iter().take_while(|k| **k == t).count();
        if times >= spline.degree && t > low + 1e-12 && t < high - 1e-12 {
            // Beside the knot, the directions on both sides of it
            let beside = |k: usize| spline.knots.get(k).copied().unwrap_or(t);
            let before = if i > 0 { beside(i - 1) } else { t };
            let ways = [t + (before - t) * 1e-6, t + (beside(i + times) - t) * 1e-6].map(|t| spline.derivatives(t)[1]);
            let turn = size(ways[0].cross(ways[1])).atan2(ways[0].dot(ways[1]));
            if turn > KINK {
                found.push(t);
            }
        }
        i += times;
    }
    found
}

/// The places of a curve with the longest step at each. In an even net the faces beside it bend across it too. A `free` one
/// has no corner on it and may begin anywhere.
fn places(
    curve: &Segment,
    grounds: &[Ground],
    limits: &Limits,
    share: f64,
    near: &dyn Fn(Vec3) -> f64,
    [varies, even, free]: [bool; 3],
) -> Result<Pieces> {
    let (start, end) = (curve.start, curve.end);
    let turned = matches!(&curve.curve, Curve::Circle { .. } | Curve::Ellipse { .. });
    if let Curve::Circle { radius, .. } | Curve::Ellipse { major: radius, .. } = &curve.curve
        && !(*radius > 0.0 && *radius < 1e9)
    {
        return Err(Error::limit(format!("an edge with a radius of {radius} mm")));
    }
    let circle = matches!(&curve.curve, Curve::Circle { .. });
    // A whole circle without a corner begins where every circle around this axis does, so opposite ones fit together
    let start = if free && turned && (end - start).abs() >= std::f64::consts::TAU - 1e-9 && grounds.len() < 3 {
        let first = curve.facets(1.0, &[])?;
        if (first[first.len() - 1] - first[0]).abs() > std::f64::consts::TAU - 1e-9 { first[0] } else { start }
    } else {
        start
    };
    let end = start + (curve.end - curve.start);
    let regular = |from: f64, to: f64, count: usize| -> Vec<f64> {
        (0..=count).map(|i| if i == count { to } else { from + (to - from) * i as f64 / count as f64 }).collect()
    };
    let parts: Vec<Vec<f64>> = match &curve.curve {
        Curve::Line { .. } if !varies => vec![vec![start, end]],
        Curve::Circle { .. } if !varies => vec![vec![start, end]],
        Curve::Line { .. } | Curve::Circle { .. } => vec![regular(start, end, PLACES)],
        Curve::Ellipse { .. } => vec![regular(start, end, 2 * PLACES)],
        Curve::Spline(spline) => {
            let (low, high) = (start.min(end), start.max(end));
            let mut knots: Vec<f64> = vec![low];
            knots.extend(spline.knots.iter().copied().filter(|t| *t > low && *t < high));
            // Knots can lie so close that nothing is between them but rounding
            let least = 1e-9 * (high - low);
            knots.retain(|t| *t == low || high - *t > least);
            knots.dedup_by(|b, a| *b - *a <= least);
            knots.push(high);
            let each = (MOST_PLACES / knots.len()).clamp(2, 12).max(24usize.div_ceil(knots.len()));
            let stops = kinks(spline, low, high);
            let mut parts = vec![vec![low]];
            for pair in knots.windows(2).filter(|pair| pair[1] > pair[0]) {
                if let Some(part) = parts.last_mut() {
                    part.extend(&regular(pair[0], pair[1], each)[1..]);
                }
                if stops.contains(&pair[1]) {
                    parts.push(vec![pair[1]]);
                }
            }
            if start > end {
                parts.iter_mut().for_each(|part| part.reverse());
                parts.reverse();
            }
            parts
        }
    };
    let straight = matches!(&curve.curve, Curve::Line { .. });
    let mut pieces = Vec::with_capacity(parts.len());
    for part in parts {
        let mut piece: Vec<Place> = Vec::with_capacity(part.len());
        let mut before: Option<(Vec3, Vec<Option<Vec3>>)> = None;
        for &t in &part {
            let [point, mut first, mut second] = curve.curve.derivatives(t);
            if matches!(curve.curve, Curve::Spline(_)) && (t == start || t == end) {
                // Between knots that are almost the same the bend is nothing but rounding
                let inside = t + (start + end - 2.0 * t) * 1e-6;
                (first, second) = (curve.curve.derivatives(inside)[1], curve.curve.derivatives(inside)[2]);
            }
            let speed = size(first);
            let bend = if speed > 1e-12 { size(first.cross(second)) / (speed * speed * speed) } else { 0.0 };
            let mut step = limits.longest.min(near(point));
            if !straight && bend > 1e-12 {
                step = step.min(limits.turn(1.0 / bend, share, circle) / bend);
            }
            if even {
                for ground in grounds {
                    let at = || {
                        let foot = ground.nearest(point);
                        [foot.u, foot.v]
                    };
                    // Beside the tip of a cone the ring around it says more
                    let around = step_by_bend(ground.surface, limits, point, at);
                    step = step.min(if matches!(ground.surface, Surface::Cone { .. }) {
                        around.max(0.2 * step)
                    } else {
                        around
                    });
                }
            }
            // The normals beside the edge turn too
            let normal = |ground: &Ground| {
                let turns = match ground.surface {
                    Surface::Plane { .. } => false,
                    Surface::Spline(_) => true,
                    _ => !straight && !circle,
                };
                turns.then(|| ground.normal(&ground.nearest(point))).flatten()
            };
            let normals: Vec<Option<Vec3>> = grounds.iter().map(normal).collect();
            let mut along = piece.last().map_or(0.0, |place| place.along);
            if let Some((from, old)) = &before {
                let way = match &curve.curve {
                    Curve::Circle { radius, .. } => (t - piece[piece.len() - 1].t).abs() * radius,
                    _ => size(point - *from),
                };
                along += way;
                for (a, b) in old.iter().zip(&normals) {
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    let turn = size(a.cross(*b)).atan2(a.dot(*b));
                    if turn > 1e-6 && way > 0.0 {
                        step = step.min((limits.angle * way / turn).max(limits.smallest));
                    }
                }
            }
            if grounds.is_empty() && !straight && speed <= 1e-12 {
                step = step.min(limits.longest);
            }
            before = Some((point, normals));
            piece.push(Place { t, along, step });
        }
        // An edge has a length, and where nothing limits a step it is as long as the edge
        let whole = piece[piece.len() - 1].along.max(1e-9);
        piece.iter_mut().for_each(|place| place.step = place.step.min(2.0 * whole).max(1e-9));
        pieces.push(piece);
    }
    Ok(pieces)
}
