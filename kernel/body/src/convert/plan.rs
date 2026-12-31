// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines that cut a face, and the cells between them.

use super::chart::{Chart, Tip, Walk, turns};
use super::work::Work;
use crate::exact::{Body, Face, Loop, Side};
use crate::faces::borders;
use geom::Surface;
use num::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

/// A line of a fixed u or v.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub at: f64,
    /// The surface is only a point there.
    pub tip: Option<Tip>,
    /// Nobody asked for it.
    pub aid: bool,
}

/// The lines of a face.
pub(super) struct Plan<'a> {
    pub chart: &'a Chart<'a>,
    /// Those of a fixed u, then of a fixed v, each with rising values. Where the surface comes back to itself they lie
    /// within one period.
    pub lines: [Vec<Line>; 2],
    pub near: f64,
}

/// A piece of the border of the face in one cell, in the copy of the parameters in which the cell lies.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    pub side: Side,
    pub places: Vec<[f64; 2]>,
    /// The corners where it begins and ends.
    pub corners: [u32; 2],
    pub at_tip: [bool; 2],
}

/// A cell: for u and v its lowest and its highest value with the numbers of the lines there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cell {
    pub ends: [[f64; 2]; 2],
    pub lines: [[Option<usize>; 2]; 2],
}

impl<'a> Plan<'a> {
    pub fn new(chart: &'a Chart<'a>, body: &Body, loops: &[Vec<Walk>], cuts: &[Vec<f64>; 2], near: f64) -> Plan<'a> {
        let lines = [0, 1].map(|axis| {
            let period = chart.period[axis];
            let mut lines: Vec<Line> = chart
                .tips
                .iter()
                .filter(|tip| tip.axis == axis)
                .map(|tip| Line { at: tip.at, tip: Some(*tip), aid: false })
                .collect();
            let [first, last] = chart.ends(axis);
            let slack = 1e-9 * if (last - first).is_finite() { last - first } else { 1.0 };
            let inside = |at: &f64| *at > first + slack && *at < last - slack;
            lines.extend(cuts[axis].iter().copied().filter(inside).map(|at| Line { at, tip: None, aid: false }));
            if period > 0.0 {
                let start = if let Surface::Spline(spline) = chart.surface() {
                    // A curve on the surface can not go on over the place where the surface begins
                    let start = if axis == 0 { spline.domain_u().0 } else { spline.domain_v().0 };
                    lines.push(Line { at: start, tip: None, aid: true });
                    start
                } else if lines.is_empty() {
                    let at = quiet(chart, body, loops, axis);
                    lines.push(Line { at, tip: None, aid: true });
                    at
                } else {
                    lines[0].at
                };
                lines.iter_mut().for_each(|line| line.at = start + (line.at - start).rem_euclid(period));
                // Just below the period is the beginning itself
                let is_start = |at: f64| start + period - at < 1e-9 * period;
                lines.iter_mut().filter(|line| is_start(line.at)).for_each(|line| line.at = start);
            }
            lines.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.aid.cmp(&b.aid)));
            let width = if period > 0.0 { period } else { 1.0 };
            lines.dedup_by(|later, kept| {
                let is_same = (later.at - kept.at).abs() < 1e-9 * width && (kept.tip.is_some() || later.tip.is_none());
                kept.aid &= later.aid || !is_same;
                is_same
            });
            lines
        });
        Plan { chart, lines, near }
    }

    /// The line of a fixed u or v on which a place lies.
    pub fn on(&self, axis: usize, at: [f64; 2]) -> Option<usize> {
        let scale = self.chart.scale(at)[axis];
        self.lines[axis].iter().position(|line| {
            let off = self.chart.beside(axis, at[axis] - line.at, 0.0).abs();
            if line.tip.is_some() { off < 1e-9 || off * scale <= self.near } else { off * scale <= self.near }
        })
    }

    /// The parameters of the curve of an edge at which lines cross it between its ends.
    pub fn crossings(&self, body: &Body, walk: &Walk) -> Result<Vec<f64>> {
        let curve = &body.edges[walk.side.edge as usize].curve.curve;
        let places = &walk.places;
        let last = places.len() - 1;
        let mut found = Vec::new();
        for axis in 0..2 {
            for line in self.lines[axis].iter().filter(|line| line.tip.is_none()) {
                let off = |at: [f64; 2]| self.chart.beside(axis, at[axis] - line.at, 0.0);
                // Near a tip nothing has a place around it, but the ends of an edge there have one
                let is_on = |k: usize| {
                    let at = places[k].1;
                    off(at).abs() * self.chart.scale(at)[axis] <= self.near
                };
                let on: Vec<bool> = (0..=last).map(is_on).collect();
                let mut k = 0;
                while k < last {
                    if on[k] {
                        let end = (k..=last).take_while(|&i| on[i]).last().unwrap_or(k);
                        if k > 0 && end < last {
                            if end > k {
                                return Err(Error::missing(
                                    "dividing a face along a line that an edge follows for a part of its way",
                                    "body",
                                ));
                            }
                            found.push(places[k].0);
                        }
                        k = end + 1;
                        continue;
                    }
                    let (one, two) = (off(places[k].1), off(places[k + 1].1));
                    // A step is far less than half a turn: from half a turn before the line to half a turn behind it nothing
                    // is crossed
                    let near = self.chart.period[axis] == 0.0 || (one - two).abs() < 0.5 * self.chart.period[axis];
                    if !on[k + 1] && one * two < 0.0 && near {
                        let place = |t: f64| off(self.chart.place(curve.point(t), Some(places[k].1)));
                        found.push(root(&place, (places[k].0, one), (places[k + 1].0, two)));
                    }
                    k += 1;
                }
            }
        }
        Ok(found)
    }

    fn cell_with(&self, axis: usize, value: f64) -> usize {
        let lines = &self.lines[axis];
        let period = self.chart.period[axis];
        if period > 0.0 {
            let at = lines[0].at + (value - lines[0].at).rem_euclid(period);
            return lines.partition_point(|line| line.at <= at).max(1) - 1;
        }
        lines.partition_point(|line| line.at < value)
    }

    pub fn count(&self, axis: usize) -> usize {
        self.lines[axis].len() + usize::from(self.chart.period[axis] == 0.0)
    }

    pub fn cell(&self, number: [usize; 2]) -> Cell {
        let own = |axis: usize| {
            let (lines, i) = (&self.lines[axis], number[axis]);
            let period = self.chart.period[axis];
            if period > 0.0 {
                let next = (i + 1) % lines.len();
                let high = if next == 0 { lines[0].at + period } else { lines[next].at };
                return ([lines[i].at, high], [Some(i), Some(next)]);
            }
            let low = if i > 0 { lines[i - 1].at } else { f64::NEG_INFINITY };
            let high = lines.get(i).map_or(f64::INFINITY, |line| line.at);
            ([low, high], [i.checked_sub(1), (i < lines.len()).then_some(i)])
        };
        let [(u, on_u), (v, on_v)] = [own(0), own(1)];
        Cell { ends: [u, v], lines: [on_u, on_v] }
    }

    /// The cell that holds a walk, and the walk in the copy of the parameters in which the cell lies. An edge along a line
    /// belongs to the cell on its left.
    pub fn placed(&self, body: &Body, walk: &Walk) -> ([usize; 2], Piece) {
        let places: Vec<[f64; 2]> = walk.places.iter().map(|place| place.1).collect();
        let (first, last) = (places[0], places[places.len() - 1]);
        let middle = places[places.len() / 2];
        let mut number = [0; 2];
        let mut shift = [0.0; 2];
        for axis in 0..2 {
            let along = places[1..places.len() - 1].iter().all(|at| self.on(axis, *at).is_some());
            let line = self.on(axis, middle).filter(|&line| along && self.lines[axis][line].tip.is_none());
            let value = match line {
                Some(line) => {
                    // The face lies on the left: at lower u when v rises, at higher v when u rises
                    let rises = last[1 - axis] > first[1 - axis];
                    let is_below = rises == (axis == 0);
                    let period = self.chart.period[axis];
                    let count = self.count(axis);
                    number[axis] = match (period > 0.0, is_below) {
                        (true, true) => (line + count - 1) % count,
                        (true, false) => line,
                        (false, true) => line,
                        (false, false) => line + 1,
                    };
                    self.cell(number).ends[axis][usize::from(is_below)]
                }
                None => {
                    number[axis] = self.cell_with(axis, middle[axis]);
                    if self.chart.period[axis] > 0.0 {
                        let low = self.lines[axis][0].at;
                        low + (middle[axis] - low).rem_euclid(self.chart.period[axis])
                    } else {
                        middle[axis]
                    }
                }
            };
            if self.chart.period[axis] > 0.0 {
                shift[axis] = ((value - middle[axis]) / self.chart.period[axis]).round() * self.chart.period[axis];
            }
        }
        let places = places.iter().map(|at| [at[0] + shift[0], at[1] + shift[1]]).collect();
        let edge = &body.edges[walk.side.edge as usize];
        let corners = if walk.side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] };
        let at_tip = corners.map(|corner| self.chart.tip(body.corners[corner as usize], self.near).is_some());
        (number, Piece { side: walk.side, places, corners, at_tip })
    }

    /// The faces that take the place of one.
    pub fn faces(&self, body: &mut Body, number: usize, loops: &[Vec<Side>]) -> Result<Vec<Face>> {
        let face = body.faces[number].clone();
        let (loops, turned) = oriented(self.chart, body, &face, loops);
        let mut work = Work::new(self, body, &loops)?;
        let rings = work.rings()?;
        let mut found: Vec<Face> = Vec::with_capacity(rings.len());
        for rings in rings {
            let rings = rings.into_iter().map(|ring| if turned { back(&ring.sides) } else { ring.sides });
            found.push(Face { loops: rings.map(Loop::Edges).collect(), ..face.clone() });
        }
        let aids = std::mem::take(&mut work.aids);
        self.joined(body, found, &aids)
    }

    /// The faces without the edges that nobody asked for.
    fn joined(&self, body: &mut Body, faces: Vec<Face>, aids: &BTreeSet<u32>) -> Result<Vec<Face>> {
        let mut beside: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (number, face) in faces.iter().enumerate() {
            for side in sides(face).filter(|side| aids.contains(&side.edge)) {
                beside.entry(side.edge).or_default().push(number);
            }
        }
        let mut group: Vec<usize> = (0..faces.len()).collect();
        for pair in beside.values() {
            let [one, two] = pair[..] else {
                return Err(Error::broken("an edge inside of a face has not two sides"));
            };
            let (one, two) = (group[one], group[two]);
            group.iter_mut().filter(|own| **own == one.max(two)).for_each(|own| *own = one.min(two));
        }
        let mut result = Vec::new();
        for number in (0..faces.len()).filter(|&number| group[number] == number) {
            let own: Vec<&Face> = faces.iter().zip(&group).filter(|(_, own)| **own == number).map(|(f, _)| f).collect();
            let loops: Vec<Loop> = own.iter().flat_map(|face| face.loops.iter().cloned()).collect();
            let mut whole = Face { loops, ..own[0].clone() };
            if sides(&whole).any(|side| aids.contains(&side.edge)) {
                let ends = |sides: &mut dyn Iterator<Item = Side>, body: &Body| -> BTreeSet<u32> {
                    sides
                        .flat_map(|side| {
                            let edge = &body.edges[side.edge as usize];
                            [edge.start, edge.end]
                        })
                        .collect()
                };
                let before = ends(&mut sides(&whole), body);
                let alone = Body { faces: vec![whole.clone()], edges: body.edges.clone(), ..Body::default() };
                whole.loops = borders(&alone)?.remove(0).into_iter().map(Loop::Edges).collect();
                let after = ends(&mut sides(&whole), body);
                // A tip that lay on such an edge is now inside of the face, and its loops do not name it any more
                let is_tip = |corner: &u32| self.chart.tip(body.corners[*corner as usize], self.near).is_some();
                let is_named =
                    matches!(whole.surface, Surface::Cone { .. } | Surface::Spline(_)) && !whole.loops.is_empty();
                whole
                    .loops
                    .extend(before.difference(&after).copied().filter(|c| is_named && is_tip(c)).map(Loop::Corner));
            }
            result.push(whole);
        }
        Ok(result)
    }
}

pub(super) fn sides(face: &Face) -> impl Iterator<Item = Side> + '_ {
    face.loops.iter().flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] }).copied()
}

/// The same loop walked the other way.
fn back(sides: &[Side]) -> Vec<Side> {
    sides.iter().rev().map(|side| Side { forward: !side.forward, ..*side }).collect()
}

/// The loops so that the face lies on their left on the chart, with u to the right and v up, and whether they had to be
/// turned around for that: a face lies on the right of its loops where its normal looks away.
pub(super) fn oriented(chart: &Chart, body: &Body, face: &Face, loops: &[Vec<Side>]) -> (Vec<Vec<Side>>, bool) {
    let mut turned = face.flipped;
    if let Some(side) = loops.first().and_then(|sides| sides.first()) {
        let curve = &body.edges[side.edge as usize].curve;
        let at = chart.place(curve.curve.point((curve.start + curve.end) * 0.5), None);
        turned ^= is_across(chart.surface(), chart.inside(at));
    }
    (if turned { loops.iter().map(|sides| back(sides)).collect() } else { loops.to_vec() }, turned)
}

/// Whether the normal of a surface looks away from where u turns to v counter-clockwise.
pub(super) fn is_across(surface: &Surface, [u, v]: [f64; 2]) -> bool {
    let there = surface.derivatives(u, v);
    surface.normal(u, v).is_some_and(|normal| there.u.cross(there.v).dot(normal) < 0.0)
}

/// A value of u or v for a line that cuts as few edges as can be: in the widest gap between the borders, or when they reach
/// all around, through a corner, and at 0 where there is none.
pub(super) fn quiet(chart: &Chart, body: &Body, loops: &[Vec<Walk>], axis: usize) -> f64 {
    let period = chart.period[axis];
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for walk in loops.iter().flatten() {
        let values = walk.places.iter().map(|place| place.1[axis]);
        let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        let start = low.rem_euclid(period);
        spans.push((start, start + high - low));
    }
    if loops.iter().any(|walks| turns(chart, walks)[axis] != 0) || spans.is_empty() {
        // The place at which a closed edge begins is chance: the start of the angles suits all faces around one axis
        let edges = loops.iter().flatten().map(|walk| &body.edges[walk.side.edge as usize]);
        let corner = edges.filter(|edge| edge.start != edge.end).map(|edge| edge.start).next();
        return corner.map_or(0.0, |corner| chart.place(body.corners[corner as usize], None)[axis]);
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = spans.iter().map(|span| span.1 - period).fold(f64::NEG_INFINITY, f64::max);
    let mut best = (0.0, spans[0].0);
    for (from, to) in spans {
        if from - reach > best.0 {
            best = (from - reach, (from + reach) * 0.5);
        }
        reach = reach.max(to);
    }
    best.1
}

/// Where a function is 0 between two parameters with values of different signs.
fn root(function: &dyn Fn(f64) -> f64, mut low: (f64, f64), mut high: (f64, f64)) -> f64 {
    // The rule of false position, halving the value of an end that stays (the Illinois rule)
    let mut kept = 0;
    for _ in 0..100 {
        let mut t = (low.0 * high.1 - high.0 * low.1) / (high.1 - low.1);
        if !(t > low.0.min(high.0) && t < low.0.max(high.0)) {
            t = (low.0 + high.0) * 0.5;
        }
        let value = function(t);
        if value == 0.0 || (high.0 - low.0).abs() <= 1e-15 * (high.0.abs() + low.0.abs()) {
            return t;
        }
        if value * low.1 > 0.0 {
            low = (t, value);
            high.1 *= if kept == 1 { 0.5 } else { 1.0 };
            kept = 1;
        } else {
            high = (t, value);
            low.1 *= if kept == -1 { 0.5 } else { 1.0 };
            kept = -1;
        }
        if value.abs() < 1e-14 {
            return t;
        }
    }
    (low.0 + high.0) * 0.5
}
