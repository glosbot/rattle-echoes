// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders of a face as the parameters of its surface: polynomials close to the exact edge, and a bound of how close.

use super::bezier::Part;
use super::chart::{Around, Cell, Chart};
use super::cheb::{Cheb, ELLIPSES, NODES, between, high, lobatto};
use crate::measure::ground::Ground;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

/// A border may lie this far beside its edge, in mm: a strip that thin does not count beside the rounding of an area.
const BESIDE: f64 = 1e-9;

/// A piece of an edge is halved no more often than this; what is left beside the edge then counts as an error.
const HALVINGS: u32 = 10;

/// So many places tell how far a piece lies from its edge.
const LOOKS: usize = 13;

/// The largest value of a polynomial through values at `LOOKS` places of Chebyshev is at most this many times the largest
/// of these: 2/π ln(LOOKS) + 1, rounded up (Trefethen, "Approximation Theory and Approximation Practice", theorem 15.2).
const BETWEEN: f64 = 2.7;

/// The widest step on a circle, in radians.
const ANGLE: f64 = 1.0;

/// Where a surface moves by less than this part of its other way when a parameter changes by 1, it is at a pole or tip.
const STILL: f64 = 1e-7;

/// An edge, ready for bounds beside the real line.
pub(super) struct Rail<'a> {
    pub segment: &'a Segment,
    base: Vec3,
    /// Of a spline.
    parts: Vec<Part>,
}

/// A piece of a border.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    /// The two parameters.
    pub ways: [Cheb; 2],
}

/// A whole edge as a border of one face.
#[derive(Clone, Debug, Default)]
pub(super) struct Trail {
    pub pieces: Vec<Piece>,
    /// The area of the strip in which the true border lies: distance times length, added up.
    pub strip: f64,
}

impl<'a> Rail<'a> {
    pub fn new(segment: &'a Segment, base: Vec3) -> Rail<'a> {
        let parts = if let Curve::Spline(spline) = &segment.curve { Part::of_curve(spline, base) } else { Vec::new() };
        Rail { segment, base, parts }
    }

    /// The parameters between which it is one smooth function and no angle is too wide, as it is walked.
    pub fn steps(&self, against: bool) -> Vec<[f64; 2]> {
        let Segment { start, end, .. } = *self.segment;
        let (low, high) = (start.min(end), start.max(end));
        let mut stops = vec![low];
        match &self.segment.curve {
            Curve::Line { .. } => {}
            Curve::Circle { .. } | Curve::Ellipse { .. } => {
                let count = ((high - low) / ANGLE).ceil().max(1.0) as u32;
                stops.extend((1..count).map(|i| low + (high - low) * f64::from(i) / f64::from(count)));
            }
            Curve::Spline(_) => {
                stops.extend(self.parts.iter().map(|part| part.u[0]).filter(|&at| low < at && at < high));
            }
        }
        stops.push(high);
        let mut steps: Vec<[f64; 2]> = stops.windows(2).map(|step| [step[0], step[1]]).collect();
        if against != (end < start) {
            steps.reverse();
            for step in &mut steps {
                step.reverse();
            }
        }
        steps
    }

    /// A place, seen from the base, in a step between two parameters.
    pub fn at(&self, step: [f64; 2], t: f64) -> Vec3 {
        match self.part(step) {
            Some(part) => part.at(t, 0.5).0,
            None => {
                let still = |p: Vec3| p - self.base;
                match &self.segment.curve {
                    Curve::Line { origin, direction } => still(*origin) + *direction * t,
                    Curve::Circle { frame, radius } => round(still(frame.origin), frame.x, frame.y, [*radius; 2], t),
                    Curve::Ellipse { frame, major, minor } => {
                        round(still(frame.origin), frame.x, frame.y, [*major, *minor], t)
                    }
                    curve => still(curve.point(t)),
                }
            }
        }
    }

    /// The part of a spline that holds a step.
    fn part(&self, step: [f64; 2]) -> Option<&Part> {
        let middle = 0.5 * (step[0] + step[1]);
        let at = self.parts.partition_point(|part| part.u[0] <= middle);
        self.parts.get(at.max(1) - 1)
    }

    /// How far it can be from its place in the middle, on an ellipse around a step, and the size of its derivative there.
    pub fn moves(&self, step: [f64; 2], radius: f64) -> [f64; 2] {
        let around = self.around(step, radius);
        let turn = |size: f64| size * (2.0 * around.side).cosh().sqrt();
        let speed = match (&self.segment.curve, self.part(step)) {
            (Curve::Line { .. }, _) => 1.0,
            (Curve::Circle { radius, .. }, _) => turn(*radius),
            (Curve::Ellipse { major, .. }, _) => turn(*major),
            (Curve::Spline(_), Some(part)) => part.extent([around.middle, around.far, around.side], [0.5, 0.5, 0.0]).u,
            (Curve::Spline(_), None) => f64::INFINITY,
        };
        [speed * around.far, speed]
    }

    /// The second derivative there.
    pub fn bends(&self, step: [f64; 2], radius: f64) -> f64 {
        let around = self.around(step, radius);
        let turn = |size: f64| size * (2.0 * around.side).cosh().sqrt();
        match (&self.segment.curve, self.part(step)) {
            (Curve::Line { .. }, _) => 0.0,
            (Curve::Circle { radius, .. }, _) => turn(*radius),
            (Curve::Ellipse { major, .. }, _) => turn(*major),
            (Curve::Spline(_), Some(part)) => part.extent([around.middle, around.far, around.side], [0.5, 0.5, 0.0]).uu,
            (Curve::Spline(_), None) => f64::INFINITY,
        }
    }

    /// The derivative at a place.
    pub fn slope(&self, step: [f64; 2], t: f64) -> Vec3 {
        match self.part(step) {
            Some(part) => part.at(t, 0.5).1,
            None => self.segment.curve.derivatives(t)[1],
        }
    }

    fn around(&self, [from, to]: [f64; 2], radius: f64) -> Around {
        let half = 0.5 * (to - from).abs();
        // The ellipse reaches farthest from its middle along the real line.
        Around { middle: 0.5 * (from + to), far: half * super::cheb::wide(radius), side: half * high(radius) }
    }
}

fn round(origin: Vec3, x: Vec3, y: Vec3, [major, minor]: [f64; 2], t: f64) -> Vec3 {
    let (sin, cos) = t.sin_cos();
    origin + x * (major * cos) + y * (minor * sin)
}

/// Finds the parameters along edges, one after the other around a loop.
pub(super) struct Walker<'a> {
    pub chart: &'a Chart,
    pub ground: Ground<'a>,
    pub base: Vec3,
    /// The parameters of the last place, so that the next ones are not a whole turn away.
    pub last: Option<[f64; 2]>,
}

impl Walker<'_> {
    /// The trail of an edge. It goes on where the last one ended.
    pub fn walk(&mut self, rail: &Rail, against: bool) -> Result<Trail> {
        let mut trail = Trail::default();
        for step in rail.steps(against) {
            self.piece(rail, step, 0, &mut trail)?;
        }
        Ok(trail)
    }

    fn piece(&mut self, rail: &Rail, step: [f64; 2], halvings: u32, trail: &mut Trail) -> Result<()> {
        let before = self.last;
        let ways = self.fit(rail, step)?;
        let pieces = split(self.chart, Piece { ways }, step);
        let mut strip = 0.0;
        for (piece, step) in &pieces {
            let (beside, off, long) = self.look(piece, rail, *step);
            // Halving helps only against what is wrong along the surface, not where the edge itself lies beside it.
            if !(beside <= BESIDE.max(0.1 * off)) && halvings < HALVINGS {
                strip = f64::NAN;
                break;
            }
            strip += (beside + off) * long;
        }
        if strip.is_nan() {
            self.last = before;
            let middle = 0.5 * (step[0] + step[1]);
            self.piece(rail, [step[0], middle], halvings + 1, trail)?;
            return self.piece(rail, [middle, step[1]], halvings + 1, trail);
        }
        if !strip.is_finite() {
            return Err(Error::broken("an edge does not follow the surface of its face"));
        }
        self.last = Some(ways.map(|way| way.at(1.0)));
        trail.strip += strip;
        trail.pieces.extend(pieces.into_iter().map(|(piece, _)| piece));
        Ok(())
    }

    /// Polynomials through the parameters of places on an edge.
    fn fit(&self, rail: &Rail, step: [f64; 2]) -> Result<[Cheb; 2]> {
        let periods = self.chart.periods();
        let mut last = self.last;
        let mut values = [[0.0; NODES]; 2];
        let mut sizes = [[0.0; NODES]; 2];
        for i in 0..NODES {
            let p = rail.at(step, between(step[0], step[1], Cheb::node(i))) + self.base;
            let mut foot = self.chart.foot(&self.ground, p);
            if !(foot[0].is_finite() && foot[1].is_finite()) {
                return Err(Error::broken("an edge has a place without parameters on its face"));
            }
            for way in 0..2 {
                if let (Some(period), Some(last)) = (periods[way], last) {
                    foot[way] -= ((foot[way] - last[way]) / period).round() * period;
                }
                values[way][i] = foot[way];
            }
            last = Some(foot);
            let cell = Cell([self.chart.step(0, foot[0]), self.chart.step(1, foot[1])]);
            let (_, by_a, by_b) = self.chart.at(cell, foot[0], foot[1]);
            (sizes[0][i], sizes[1][i]) = (by_a.length(), by_b.length());
        }
        // At a pole or a tip every value of one parameter leads to the same place. The one that goes on from the other
        // places along the edge is taken.
        for way in 0..2 {
            let most = sizes[way].iter().fold(0.0f64, |most, size| most.max(*size));
            let good: Vec<usize> = (0..NODES).filter(|&i| sizes[way][i] > STILL * most).collect();
            if good.len() < NODES && good.len() >= NODES / 2 {
                for i in (0..NODES).filter(|i| !good.contains(i)) {
                    let share = |k: usize| {
                        let others = good.iter().filter(|&&j| j != k);
                        others.fold(1.0, |share, &j| {
                            share * (Cheb::node(i) - Cheb::node(j)) / (Cheb::node(k) - Cheb::node(j))
                        })
                    };
                    values[way][i] = good.iter().map(|&k| share(k) * values[way][k]).sum();
                }
            }
        }
        Ok(values.map(|values| Cheb::through(&values)))
    }

    /// How far a piece lies from its edge at the most, along the surface and away from it, and how long it is.
    fn look(&self, piece: &Piece, rail: &Rail, step: [f64; 2]) -> (f64, f64, f64) {
        let cell = cell_of(self.chart, piece);
        let (mut beside, mut off, mut long) = (0.0f64, 0.0f64, 0.0);
        let mut last: Option<Vec3> = None;
        for i in 0..LOOKS {
            let t = lobatto(i, LOOKS);
            let (p, by_a, by_b) = self.chart.at(cell, piece.ways[0].at(t), piece.ways[1].at(t));
            let q = rail.at(step, between(step[0], step[1], t));
            let miss = p - q;
            let away = by_a.cross(by_b).unit().map_or(miss.length(), |up| miss.dot(up).abs());
            beside = beside.max((miss.dot(miss) - away * away).max(0.0).sqrt());
            off = off.max(away);
            long += last.map_or(0.0, |last| (q - last).length());
            last = Some(q);
        }
        // The rest between the places. An analytic function that is at most M on the ellipse of radius r is met by the
        // polynomial through n places of Chebyshev to 4 M / (r^(n-1) (r - 1)): Trefethen, theorem 8.2.
        let rest = ELLIPSES.into_iter().fold(f64::INFINITY, |least, radius| {
            let around = |way: usize| {
                let far = piece.ways[way].reach(radius);
                Around { middle: piece.ways[way].middle(), far, side: far }
            };
            let (a, b) = (around(0), around(1));
            let size = self.chart.size(cell, a, b);
            let most = size.ways[0] * a.far + size.ways[1] * b.far + rail.moves(step, radius)[0];
            least.min(4.0 * most * radius.powi(1 - LOOKS as i32) / (radius - 1.0))
        });
        (BETWEEN * beside + rest, BETWEEN * off, 1.1 * long)
    }
}

/// The steps between knots in which a piece lies.
fn cell_of(chart: &Chart, piece: &Piece) -> Cell {
    Cell([0, 1].map(|way| chart.step(way, piece.ways[way].middle())))
}

/// Cuts a piece, and the step of its edge, where it crosses knots of the surface.
pub(super) fn split(chart: &Chart, piece: Piece, step: [f64; 2]) -> Vec<(Piece, [f64; 2])> {
    if !chart.is_spline() {
        return vec![(piece, step)];
    }
    /// So many places are looked at for a change of the side.
    const PLACES: usize = 17;
    let (mut waiting, mut done) = (vec![(piece, step)], Vec::new());
    while let Some((piece, step)) = waiting.pop() {
        let cut = [0usize, 1].into_iter().find_map(|way| {
            let own = &piece.ways[way];
            let reach = own.reach(1.0);
            let knots = chart.breaks_between(way, own.middle() - reach, own.middle() + reach);
            knots.into_iter().find_map(|knot| {
                let [low, high] = chart.edges(way, chart.step(way, knot));
                // Along a knot the last digits lie on both sides of it. There it does not matter which side counts.
                let none = 1e-9 * (high - low);
                let mut before: Option<(f64, bool)> = None;
                for i in 0..PLACES {
                    let t = lobatto(i, PLACES);
                    let off = own.at(t) - knot;
                    if off.abs() <= none {
                        continue;
                    }
                    if let Some((from, above)) = before
                        && above != (off > 0.0)
                    {
                        let (mut from, mut to) = (from, t);
                        for _ in 0..60 {
                            let middle = 0.5 * (from + to);
                            if (own.at(middle) > knot) == above { from = middle } else { to = middle }
                        }
                        return Some(0.5 * (from + to)).filter(|at| (-1.0 + 1e-9..=1.0 - 1e-9).contains(at));
                    }
                    before = Some((t, off > 0.0));
                }
                None
            })
        });
        match cut {
            // Far more knots than any piece can cross; what is left goes on in one part.
            Some(at) if done.len() + waiting.len() < 10_000 => {
                let middle = between(step[0], step[1], at);
                let part = |from: f64, to: f64| Piece { ways: piece.ways.map(|way| way.part(from, to)) };
                waiting.push((part(at, 1.0), [middle, step[1]]));
                waiting.push((part(-1.0, at), [step[0], middle]));
            }
            _ => done.push((piece, step)),
        }
    }
    done
}

/// Straight lines through the parameters, in steps that are short enough for the integrals.
pub(super) fn straight(chart: &Chart, from: [f64; 2], to: [f64; 2]) -> Vec<Piece> {
    let long = [0, 1].map(|way| if chart.periods()[way].is_some() { (to[way] - from[way]).abs() } else { 0.0 });
    let count = if chart.is_spline() { 1 } else { (long[0].max(long[1]) / ANGLE).ceil().max(1.0) as u32 };
    let at = |i: u32| [0, 1].map(|way| from[way] + (to[way] - from[way]) * f64::from(i) / f64::from(count));
    let one = |i: u32| {
        let (a, b) = (at(i), at(i + 1));
        split(chart, Piece { ways: [0, 1].map(|way| Cheb::line(a[way], b[way])) }, [0.0, 1.0])
    };
    (0..count).flat_map(one).map(|(piece, _)| piece).collect()
}
