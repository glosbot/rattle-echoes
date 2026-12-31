// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A radius that changes along a chain of edges.
//!
//! Everything goes by the length walked on the edges. The ball at a length has its centre in the plane that stands
//! square to the edge there, and the radius that belongs to it.

use super::super::SAME;
use super::ball::{Place, Side, settle};
use super::bevelled::Size;
use super::growing::Grown;
use body::Topology;
use geom::{Curve, Frame};
use num::{Error, Result, Vec3};

/// The radius along a chain.
#[derive(Clone, Debug)]
pub(super) struct Law {
    chain: Vec<Piece>,
    /// Of all edges together, also where the chain is only a part of them.
    length: f64,
    /// The chain comes back to where it begins.
    closed: bool,
    /// The radius comes back to where it begins.
    periodic: bool,
    parts: Vec<Part>,
    /// Not a ball moves along the chain but the two ends of a bevel of this size.
    pub bevel: Option<Size>,
}

/// One edge of the chain.
#[derive(Clone, Debug)]
struct Piece {
    edge: u32,
    curve: Curve,
    /// Its parameters in walking order.
    ends: [f64; 2],
    /// The lengths walked where it begins and ends.
    lengths: [f64; 2],
    /// On a line and a circle the length grows evenly. Elsewhere this is the length walked on the edge up to each of many
    /// parameters with even distances.
    table: Vec<f64>,
}

/// A part of the chain on which the radius is one cubic, with its value and its slope at both ends.
#[derive(Clone, Copy, Debug)]
struct Part {
    from: f64,
    to: f64,
    radii: [f64; 2],
    slopes: [f64; 2],
}

/// The parts of the table of an edge.
const CELLS: usize = 512;

impl Piece {
    fn new(topology: &Topology, edge: u32, forward: bool, begin: f64) -> Result<Piece> {
        let curve = &topology.edges[edge as usize].curve;
        let ends = if forward { [curve.start, curve.end] } else { [curve.end, curve.start] };
        let mut piece = Piece { edge, curve: curve.curve.clone(), ends, lengths: [begin, begin], table: Vec::new() };
        let length = match &piece.curve {
            Curve::Line { .. } | Curve::Circle { .. } => curve.length(),
            Curve::Ellipse { .. } | Curve::Spline(_) => {
                /// The places and the weights of Gauss for three points.
                const GAUSS: [(f64, f64); 3] =
                    [(-0.774596669241483, 5.0 / 18.0), (0.0, 4.0 / 9.0), (0.774596669241483, 5.0 / 18.0)];
                let mut table = vec![0.0];
                for cell in 0..CELLS {
                    let speed = |(place, weight): (f64, f64)| piece.speed(cell as f64 + 0.5 + place / 2.0) * weight;
                    table.push(table[cell] + GAUSS.map(speed).iter().sum::<f64>());
                }
                piece.table = table;
                piece.table[CELLS]
            }
        };
        piece.lengths[1] = begin + length;
        Ok(piece)
    }

    /// The parameter after so many cells of the table.
    fn parameter(&self, cells: f64) -> f64 {
        self.ends[0] + (self.ends[1] - self.ends[0]) * (cells / CELLS as f64)
    }

    /// The length walked for one cell, at this place in the table.
    fn speed(&self, cells: f64) -> f64 {
        let whole = (self.ends[1] - self.ends[0]).abs() / CELLS as f64;
        self.curve.derivatives(self.parameter(cells))[1].length() * whole
    }

    /// The place at a length walked, and the way there. Beyond the ends a line and a circle go on as they are, and any
    /// other curve goes straight on.
    fn at(&self, length: f64) -> Option<(Vec3, Vec3)> {
        let [begin, end] = self.lengths;
        let forward = if self.ends[1] >= self.ends[0] { 1.0 } else { -1.0 };
        let on = |t: f64| Some((self.curve.point(t), self.curve.tangent(t)? * forward));
        if self.table.is_empty() {
            return on(self.ends[0] + (self.ends[1] - self.ends[0]) * ((length - begin) / (end - begin)));
        }
        let inside = length.clamp(begin, end) - begin;
        let cell = self.table.partition_point(|l| *l <= inside).clamp(1, CELLS) - 1;
        let (low, high) = (self.table[cell], self.table[cell + 1]);
        let part = (inside - low) / (high - low);
        let slopes = [cell, cell + 1].map(|cell| (high - low) / self.speed(cell as f64));
        let cells = cell as f64 + cubic(part, [0.0, 1.0], slopes);
        let (point, along) = on(self.parameter(cells))?;
        Some((point + along * (length - begin - inside), along))
    }

    /// About the length walked where the edge is nearest to a place, and how far away it is.
    fn near(&self, p: Vec3) -> (f64, f64) {
        let [first, last] = self.ends;
        let mut t = self.curve.nearest(p);
        if let Some(period) = self.curve.period() {
            let middle = (first + last) / 2.0;
            t = middle + (t - middle + period / 2.0).rem_euclid(period) - period / 2.0;
        }
        let part = ((t - first) / (last - first)).clamp(0.0, 1.0);
        let away = (self.curve.point(first + (last - first) * part) - p).length();
        let length = if self.table.is_empty() {
            self.lengths[0] + (self.lengths[1] - self.lengths[0]) * part
        } else {
            let cells = part * CELLS as f64;
            let cell = (cells as usize).min(CELLS - 1);
            self.lengths[0] + self.table[cell] + (self.table[cell + 1] - self.table[cell]) * (cells - cell as f64)
        };
        (length, away)
    }
}

/// The cubic with these values and slopes at 0 and 1.
fn cubic(t: f64, values: [f64; 2], slopes: [f64; 2]) -> f64 {
    let (square, cube) = (t * t, t * t * t);
    values[0]
        + (3.0 * square - 2.0 * cube) * (values[1] - values[0])
        + (cube - 2.0 * square + t) * slopes[0]
        + (cube - square) * slopes[1]
}

/// Edges in the order in which they follow each other, each with "walked from its start to its end", and whether they
/// come back to where they begin.
fn ordered(topology: &Topology, edges: &[u32]) -> Result<(Vec<(u32, bool)>, bool)> {
    if let Some(twice) = (1..edges.len()).find(|place| edges[..*place].contains(&edges[*place])) {
        return Err(Error::argument(format!("edge {} is there twice", edges[twice])));
    }
    let odd = || Error::argument("the edges of a changing radius have to follow each other in one chain");
    let ends = |edge: u32| topology.edges.get(edge as usize).ok_or_else(odd).map(|edge| edge.corners);
    let whole = |[start, end]: [u32; 2]| start == end;
    let Some(first) = edges.first() else { return Err(Error::argument("a rounding needs an edge")) };
    if let [one] = edges {
        return Ok((vec![(*one, true)], ends(*one)?.is_none_or(whole)));
    }
    let [start, end] = ends(*first)?.ok_or_else(odd)?;
    let second = ends(edges[1])?.ok_or_else(odd)?;
    // Two edges that meet at both ends begin with the first one as its curve runs
    let forward = second.contains(&end);
    if whole([start, end]) || !(forward || second.contains(&start)) {
        return Err(odd());
    }
    let (begin, mut at) = if forward { (start, end) } else { (end, start) };
    let mut chain = vec![(*first, forward)];
    let mut passed = vec![begin];
    for edge in &edges[1..] {
        let [start, end] = ends(*edge)?.ok_or_else(odd)?;
        if whole([start, end]) || passed.contains(&at) || !(start == at || end == at) {
            return Err(odd());
        }
        passed.push(at);
        chain.push((*edge, start == at));
        at = if start == at { end } else { start };
    }
    if at != begin && passed.contains(&at) {
        return Err(odd());
    }
    Ok((chain, at == begin))
}

/// Is this list one that a rounding can follow?
pub(in super::super) fn check(topology: &Topology, edges: &[u32], places: &[(f64, f64)]) -> Result<()> {
    if places.len() < 2 {
        return Err(Error::argument("a changing radius needs two places or more"));
    }
    let last = places[places.len() - 1];
    if places[0].0 != 0.0 || last.0 != 1.0 || !places.windows(2).all(|pair| pair[0].0 < pair[1].0) {
        return Err(Error::argument("the places of a changing radius have to rise from 0 to 1"));
    }
    for (_, radius) in places {
        if !(*radius > SAME && radius.is_finite()) {
            return Err(Error::refused(format!("a rounding with a radius of {radius} mm")));
        }
    }
    let (_, closed) = ordered(topology, edges)?;
    if closed && places[0].1 != last.1 {
        return Err(Error::argument("on a closed chain the radius has to end as it begins"));
    }
    Ok(())
}

impl Law {
    fn on(topology: &Topology, edges: &[u32]) -> Result<Law> {
        let (edges, closed) = ordered(topology, edges)?;
        let (mut chain, mut length) = (Vec::new(), 0.0);
        for (edge, forward) in edges {
            let piece = Piece::new(topology, edge, forward, length)?;
            length = piece.lengths[1];
            chain.push(piece);
        }
        Ok(Law { chain, length, closed, periodic: closed, parts: Vec::new(), bevel: None })
    }

    /// The radius at places along all edges together, from 0 to 1. Between two places it goes straight. Between more it
    /// follows cubics whose slopes are those of Fritsch and Carlson: they never go above or below the places beside them.
    pub fn along(topology: &Topology, edges: &[u32], places: &[(f64, f64)]) -> Result<Law> {
        check(topology, edges, places)?;
        let mut law = Law::on(topology, edges)?;
        let marks: Vec<(f64, f64)> = places.iter().map(|(share, radius)| (share * law.length, *radius)).collect();
        let slopes = slopes(&marks, law.closed);
        let parts = marks.windows(2).zip(slopes.windows(2)).map(|(marks, slopes)| {
            let ([(from, one), (to, other)], [first, last]) = ([marks[0], marks[1]], [slopes[0], slopes[1]]);
            Part { from, to, radii: [one, other], slopes: [first, last] }
        });
        law.parts = parts.collect();
        Ok(law)
    }

    /// The radius grows evenly on each edge, from its first number to its second one.
    pub fn grown(topology: &Topology, grown: &Grown) -> Result<Law> {
        let mut law = Law::on(topology, &grown.edges)?;
        let parts = law.chain.iter().zip(&grown.radii).map(|(piece, radii)| {
            let [from, to] = piece.lengths;
            Part { from, to, radii: *radii, slopes: [(radii[1] - radii[0]) / (to - from); 2] }
        });
        law.parts = parts.collect();
        Ok(law)
    }

    /// The same radius everywhere.
    pub fn even(topology: &Topology, edges: &[u32], radius: f64) -> Result<Law> {
        let mut law = Law::on(topology, edges)?;
        law.parts = vec![Part { from: 0.0, to: law.length, radii: [radius; 2], slopes: [0.0; 2] }];
        Ok(law)
    }

    pub fn with_bevel(&self, size: Size) -> Law {
        Law { bevel: Some(size), ..self.clone() }
    }

    /// The law for the way back: the sides of a bevel change places.
    pub fn turned(&self) -> Law {
        Law { bevel: self.bevel.map(Size::turned), ..self.clone() }
    }

    /// The lengths walked where an edge begins and ends.
    pub fn lengths(&self, edge: u32) -> Option<[f64; 2]> {
        self.chain.iter().find(|piece| piece.edge == edge).map(|piece| piece.lengths)
    }

    /// Is the edge between these lengths a line or a circle, which go on beyond their ends as they are?
    pub fn simple(&self, [from, to]: [f64; 2]) -> bool {
        self.piece((from + to) / 2.0).table.is_empty()
    }

    /// The circle around which the edge at a length walked runs, if it is one.
    pub fn circle(&self, length: f64) -> Option<Frame> {
        match &self.piece(self.inside(length)).curve {
            Curve::Circle { frame, .. } => Some(*frame),
            _ => None,
        }
    }

    /// The same radius on some of the edges, which follow each other. Beyond their ends the way goes on from them, and
    /// not around the next edge.
    pub fn part(&self, edges: &[(u32, bool)]) -> Law {
        let own = |piece: &Piece| edges.iter().any(|(edge, _)| *edge == piece.edge);
        let count = self.chain.len();
        // A part of a closed chain may run over the place where the lengths begin
        let first = (0..count).find(|place| own(&self.chain[*place]) && !own(&self.chain[(place + count - 1) % count]));
        let Some(first) = first else { return self.clone() };
        let mut chain: Vec<Piece> = Vec::new();
        for place in first..first + count {
            let mut piece = self.chain[place % count].clone();
            if own(&piece) {
                if place >= count {
                    piece.lengths = piece.lengths.map(|length| length + self.length);
                }
                chain.push(piece);
            }
        }
        Law { chain, closed: false, ..self.clone() }
    }

    /// The smallest radius on the chain.
    pub fn smallest(&self) -> f64 {
        self.parts.iter().flat_map(|part| part.radii).fold(f64::INFINITY, f64::min)
    }

    /// The largest one.
    pub fn largest(&self) -> f64 {
        self.parts.iter().flat_map(|part| part.radii).fold(0.0, f64::max)
    }

    pub fn inside(&self, length: f64) -> f64 {
        if self.closed { length.rem_euclid(self.length) } else { length }
    }

    /// The radius at a length walked. Beyond the ends of an open chain it goes on with the slope that it has there.
    pub fn radius(&self, length: f64) -> f64 {
        let length = if self.periodic { length.rem_euclid(self.length) } else { length };
        let next = self.parts.partition_point(|part| part.to < length).min(self.parts.len() - 1);
        let Part { from, to, radii, slopes } = self.parts[next];
        let whole = to - from;
        if length < from {
            return radii[0] + slopes[0] * (length - from);
        }
        if length > to {
            return radii[1] + slopes[1] * (length - to);
        }
        cubic((length - from) / whole, radii, slopes.map(|slope| slope * whole))
    }

    /// The place on the edges and the way there.
    pub fn at(&self, length: f64) -> Option<(Vec3, Vec3)> {
        let length = self.inside(length);
        self.piece(length).at(length)
    }

    fn piece(&self, length: f64) -> &Piece {
        &self.chain[self.chain.partition_point(|piece| piece.lengths[1] < length).min(self.chain.len() - 1)]
    }

    /// How far it is from one length walked to another. On a closed chain it is the shorter way.
    pub fn between(&self, from: f64, to: f64) -> f64 {
        let way = to - from;
        if self.closed { way - self.length * (way / self.length).round() } else { way }
    }

    /// How far it is from one length to another in one direction: 1 with the chain, -1 against it.
    pub fn walked(&self, from: f64, to: f64, sign: f64) -> f64 {
        self.inside((to - from) * sign)
    }

    /// 1 where a direction runs with the chain, -1 against it.
    pub fn sign(&self, length: f64, along: Vec3) -> Option<f64> {
        Some(if self.at(length)?.1.dot(along) < 0.0 { -1.0 } else { 1.0 })
    }

    /// The length walked at which a place that may depend on it lies in the plane square to the edge.
    pub fn square(&self, start: f64, mut place: impl FnMut(f64) -> Option<Vec3>) -> Option<f64> {
        let mut off = |length: f64| {
            let (point, along) = self.at(length)?;
            Some((place(length)? - point).dot(along))
        };
        self.zero(start, &mut off)
    }

    /// The length near this one at which something is 0 that grows less when the length grows, by about 1 for each
    /// millimetre.
    pub fn zero(&self, start: f64, off: &mut impl FnMut(f64) -> Option<f64>) -> Option<f64> {
        /// Lengths are as exact as this, in millimetres.
        const CLOSE: f64 = 1e-12;
        let (mut last, mut before) = (start, off(start)?);
        let mut now = last + before;
        for _ in 0..60 {
            if (now - last).abs() < CLOSE.max(1e-15 * self.length) {
                return Some(now);
            }
            let next = off(now)?;
            let slope = (next - before) / (now - last);
            // Far from the place the slope says nothing
            let step = if slope < -0.05 { -next / slope } else { next };
            let most = self.length / 8.0;
            (last, before, now) = (now, next, now + step.clamp(-most, most));
        }
        (before.abs() < 1e-10).then_some(last)
    }

    /// The length walked where the edges are nearest to a place.
    pub fn near(&self, p: Vec3) -> Option<f64> {
        let near = self.chain.iter().map(|piece| piece.near(p));
        let (start, _) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        self.square(start, |_| Some(p))
    }

    /// The length walked at which a ball rests that touches this place, with the way out there. `sign` is that of its
    /// reach.
    pub fn resting(&self, touch: Vec3, out: Vec3, sign: f64) -> Option<f64> {
        let near = self.chain.iter().map(|piece| piece.near(touch));
        let (start, _) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        self.square(start, |length| Some(touch + out * (sign * self.radius(length))))
    }

    /// The ball at a length walked, near a guess. `sign` is that of its reach.
    pub fn ball(&self, sides: &mut [Side; 2], guess: Vec3, length: f64, sign: f64) -> Option<Place> {
        if let Some(size) = self.bevel {
            return size.place(self, sides, length, sign);
        }
        let (point, along) = self.at(length)?;
        let radius = self.radius(length);
        if radius <= SAME {
            return None;
        }
        let place = settle(sides, guess, point, along, radius * sign)?;
        Some(Place { at: self.inside(length), ..place })
    }
}

/// The slopes at the places of a list of values.
fn slopes(marks: &[(f64, f64)], closed: bool) -> Vec<f64> {
    let widths: Vec<f64> = marks.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
    let rises: Vec<f64> = marks.windows(2).map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0)).collect();
    let last = rises.len() - 1;
    let inner = |a: usize, b: usize| {
        if rises[a] * rises[b] <= 0.0 {
            return 0.0;
        }
        let (one, other) = (2.0 * widths[b] + widths[a], widths[b] + 2.0 * widths[a]);
        (one + other) / (one / rises[a] + other / rises[b])
    };
    let end = |a: usize, b: usize| {
        let slope = ((2.0 * widths[a] + widths[b]) * rises[a] - widths[a] * rises[b]) / (widths[a] + widths[b]);
        if slope * rises[a] <= 0.0 {
            0.0
        } else if rises[a] * rises[b] < 0.0 && slope.abs() > 3.0 * rises[a].abs() {
            3.0 * rises[a]
        } else {
            slope
        }
    };
    if last == 0 {
        return vec![rises[0]; 2];
    }
    let (first, end) = if closed { (inner(last, 0), inner(last, 0)) } else { (end(0, 1), end(last, last - 1)) };
    let between = (1..=last).map(|place| inner(place - 1, place));
    std::iter::once(first).chain(between).chain([end]).collect()
}
