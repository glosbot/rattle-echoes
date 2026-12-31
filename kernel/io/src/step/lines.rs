// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines with a fixed u or v across a face: where they cross its borders, and which of them suit a cut.

use super::chart::{Chart, Step, area};
use super::scene::Pieces;
use crate::exact::{Edge, Loop, Side};
use geom::Surface;
use std::f64::consts::TAU;

/// Places this close are the same one, as a part of a whole turn.
pub const SAME: f64 = 1e-9;
/// The same for the ends of a line.
const NEAR: f64 = 1e-7;
/// A corner this close to a line lies on it, in millimetres.
pub const ON: f64 = 1e-6;
/// The same on a spline surface, where files are less exact.
pub const ON_SPLINE: f64 = 1e-5;
/// No edge is cut this close to its corners, in millimetres.
const SHORT: f64 = 1e-4;
/// A border that stays on a line for more than this part of the surface runs along it.
const ALONG: f64 = 1e-3;
/// A line between corners keeps this far from the steps along the borders, as a part of a whole turn.
const CLEAR: f64 = 1e-6;
/// A border that leaves a corner less than this beside a line leaves along it, in radians.
const TURNED: f64 = 0.01;
/// So much more a line costs that begins or ends along a border: other lines come first.
const LAST: usize = 100;
/// So many lines are tried between corners.
const TRIES: usize = 100;

/// A face whose borders are laid out on its surface.
pub struct Outline<'a> {
    pub pieces: &'a Pieces,
    pub number: usize,
    pub chart: &'a Chart<'a>,
    pub traces: Vec<Vec<Step>>,
}

/// Where a border crosses a line.
#[derive(Clone, Copy)]
pub struct Crossing {
    /// The line is inside the face behind this place, not before it.
    pub begins: bool,
    /// How far it is along the line.
    along: f64,
    place: Place,
}

#[derive(Clone, Copy)]
pub enum Place {
    Corner(u32),
    /// On an edge, at this parameter of its curve.
    Edge(u32, f64),
    /// The end of the line, 0 or 1, where the surface has a pole.
    Pole(usize),
    /// Where the lines in both ways cross.
    Middle,
}

/// A line with a fixed u or v.
pub struct Line {
    pub at: f64,
    /// In no order at first, then along the line.
    pub crossings: Vec<Crossing>,
    /// How many edges it cuts, or has along it on a spline surface, with four more for each pair of crossings behind the
    /// first.
    pub cost: usize,
    /// A border runs along it or only touches it.
    pub is_touched: bool,
}

/// A part of a line that lies inside the face.
#[derive(Clone)]
pub struct Part {
    pub way: usize,
    pub at: f64,
    pub along: (f64, f64),
    pub ends: [Place; 2],
}

/// The borders of a face that are more than a corner.
pub fn borders(pieces: &Pieces, number: usize) -> Vec<&Vec<Side>> {
    let loops = pieces.faces[number].loops.iter();
    loops.filter_map(|border| if let Loop::Edges(sides) = border { Some(sides) } else { None }).collect()
}

impl<'a> Outline<'a> {
    pub fn new(pieces: &'a Pieces, number: usize, chart: &'a Chart<'a>) -> Outline<'a> {
        let flipped = pieces.faces[number].flipped;
        let traces = borders(pieces, number).iter().map(|sides| chart.trace(pieces, sides, flipped)).collect();
        Outline { pieces, number, chart, traces }
    }

    fn is_flipped(&self) -> bool {
        self.pieces.faces[self.number].flipped
    }

    /// Whether a border of the face runs around in each way.
    fn runs_around(&self) -> [bool; 2] {
        [0, 1].map(|way| self.traces.iter().any(|steps| self.chart.turns(way, steps) != 0))
    }

    /// Whether the face is all of a surface that goes around both ways, but for some holes.
    pub fn is_whole(&self) -> bool {
        self.chart.closed == [true; 2]
            && self.runs_around() == [false; 2]
            && (self.traces.is_empty() || (area(&self.traces) < 0.0) != self.is_flipped())
    }

    /// The way around the two tips of a surface, or the two poles of a sphere, when both lie inside the face: its borders
    /// are those of holes.
    pub fn holds_both_tips(&self) -> Option<usize> {
        let chart = self.chart;
        let way = (0..2).find(|&way| chart.closed[way] && !chart.closed[1 - way])?;
        let holds = self.runs_around() == [false; 2]
            && (0..2).all(|end| chart.pole(way, end).is_some())
            && (area(&self.traces) < 0.0) != self.is_flipped()
            && self.traces.iter().any(|steps| !steps.is_empty());
        holds.then_some(way)
    }

    /// In which ways the face needs a seam. Otherwise it is a patch.
    pub fn needs_seam(&self) -> [bool; 2] {
        match self.holds_both_tips() {
            Some(way) => [way == 0, way == 1],
            None if self.is_whole() => [true; 2],
            None => self.runs_around(),
        }
    }

    /// How bad a line is as the beginning of the parameters. When the face needs no seam there, none should cross it.
    pub fn cost(&self, way: usize, line: &Line, needs_seam: bool) -> usize {
        if needs_seam {
            return line.cost;
        }
        line.cost + line.crossings.len() + usize::from(line.crossings.is_empty() && self.is_inside(way, line))
    }

    /// Whether a line that crosses no border lies in the face.
    fn is_inside(&self, way: usize, line: &Line) -> bool {
        let (across, turn) = (1 - way, self.chart.turn(way));
        let steps = || self.traces.iter().flatten().map(|step| step.at[across]);
        let (low, high) = (steps().fold(f64::INFINITY, f64::min), steps().fold(f64::NEG_INFINITY, f64::max));
        // The first border on the way from it says on which side of it the line is. No round fraction, for symmetric faces
        let next = (0..TRIES).map(|i| (i as f64 * 0.381_966).fract()).find_map(|part| {
            let other = self.crossed(across, low + (high - low) * part)?;
            let off = |one: &Crossing| (one.along - line.at).rem_euclid(turn);
            let next = other.crossings.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
            (!other.is_touched).then_some(!next.begins)
        });
        next.unwrap_or(false)
    }

    /// The line that cuts the fewest edges, or one beside the face when it needs no seam.
    pub fn best(&self, way: usize, needs_seam: bool) -> Option<Line> {
        self.best_of(way, needs_seam, true)
    }

    /// The same, with `corners` off only between the corners: a line through a corner can touch a border there instead of
    /// crossing it, where the border leaves along the line.
    pub fn best_of(&self, way: usize, needs_seam: bool, corners: bool) -> Option<Line> {
        let (chart, traces) = (self.chart, &self.traces);
        let mut angles = Vec::new();
        for steps in traces.iter().filter(|steps| corners && chart.turns(way, steps) != 0) {
            let begins = |i: &usize| *i == 0 || steps[*i].side != steps[i - 1].side;
            angles.extend((0..steps.len()).filter(begins).map(|i| steps[i].at[way]));
        }
        // Then in the widest gaps between everything that the borders have
        let turn = chart.turn(way);
        let mut marks: Vec<f64> = traces.iter().flatten().map(|step| step.at[way].rem_euclid(turn)).collect();
        marks.sort_by(f64::total_cmp);
        let mut gaps: Vec<(f64, f64)> = marks.windows(2).map(|m| (m[1] - m[0], (m[0] + m[1]) / 2.0)).collect();
        if let (Some(first), Some(last)) = (marks.first(), marks.last()) {
            gaps.push((first + turn - last, (first + turn + last) / 2.0));
        } else {
            angles.push(chart.range[way].0);
        }
        // Two marks in one place have no gap between them: its middle is that place, which can be a corner
        gaps.retain(|gap| corners || gap.0 > CLEAR * turn);
        gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
        angles.extend(gaps.iter().take(TRIES).map(|(_, middle)| *middle));
        self.cheapest(way, needs_seam, angles)
    }

    /// The best one of the lines at these places, the first of several.
    pub fn cheapest(&self, way: usize, needs_seam: bool, places: impl IntoIterator<Item = f64>) -> Option<Line> {
        let mut best: Option<(usize, Line)> = None;
        for at in places {
            let Some(line) = self.crossed(way, at).filter(|line| !line.is_touched) else { continue };
            let cost = self.cost(way, &line, needs_seam);
            if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, line));
            }
            if cost == 0 {
                break;
            }
        }
        best.map(|(_, line)| line)
    }

    /// `None` when an edge would be cut too near to its corner.
    pub fn crossed(&self, way: usize, at: f64) -> Option<Line> {
        let (pieces, chart) = (self.pieces, self.chart);
        let turn = chart.turn(way);
        let off = |step: &Step| (step.at[way] - at) / turn;
        // The number of the turn that a step is in, or `None` on the line
        let cell =
            |step: &Step| if (off(step) - off(step).round()).abs() < SAME { None } else { Some(off(step).floor()) };
        let on = if matches!(chart.surface, Surface::Spline(_)) { ON_SPLINE } else { ON };
        let beside = |a: &Step, b: &Step| {
            (chart.surface.point(a.at[0], a.at[1]) - chart.surface.point(b.at[0], b.at[1])).length()
        };
        let mut line = Line { at, crossings: Vec::new(), cost: 0, is_touched: false };
        for (sides, steps) in borders(pieces, self.number).into_iter().zip(&self.traces) {
            let Some(first) = steps.iter().position(|step| cell(step).is_some()) else {
                line.is_touched = true;
                continue;
            };
            let turns = [0, 1]
                .map(|way| if chart.closed[way] { f64::from(chart.turns(way, steps)) * chart.turn(way) } else { 0.0 });
            let later = |step: &Step| Step { at: [step.at[0] + turns[0], step.at[1] + turns[1]], ..*step };
            let steps: Vec<Step> = steps[first..].iter().copied().chain(steps[..=first].iter().map(later)).collect();
            let mut cells: Vec<Option<f64>> = steps.iter().map(cell).collect();
            // Where a border comes to a seam that is there, the end of its edge can be a little beside the line
            for i in 1..steps.len() {
                let (a, b) = (&steps[i - 1], &steps[i]);
                if a.side != b.side && cells[i - 1].is_some() != cells[i].is_some() && beside(a, b) <= on {
                    (cells[i - 1], cells[i]) = (None, None);
                }
            }
            let mut last = 0;
            for i in 1..steps.len() {
                let (Some(before), Some(now)) = (cells[last], cells[i]) else { continue };
                let run = &steps[last + 1..i];
                let ends = (steps[last], steps[i]);
                last = i;
                if now == before {
                    line.is_touched |= !run.is_empty();
                    continue;
                }
                if (now - before).abs() > 1.5 {
                    return None;
                }
                // The face is to the left of its border, or to the right when the surface has its other side out
                let begins = ((now > before) == (way == 0)) != self.is_flipped();
                let order = |a: &&Step, b: &&Step| a.at[1 - way].total_cmp(&b.at[1 - way]);
                // On a spline surface a reader does not know on which side of the seam a border is that runs along it
                let along = run.iter().map(|step| step.at[1 - way]);
                let (low, high) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
                line.cost += 2 * usize::from(on == ON_SPLINE && high - low > ALONG * chart.turn(1 - way));
                let on_line = if begins { run.iter().max_by(order) } else { run.iter().min_by(order) };
                let (side, t) = match on_line {
                    Some(step) => (step.side, step.t),
                    None if ends.0.side != ends.1.side
                        || ends.0.t == ends.1.t
                        || (off(&ends.0) - off(&ends.1)).abs() < 1e-7 =>
                    {
                        (ends.1.side, ends.1.t)
                    }
                    None => (ends.0.side, self.meet(sides[ends.0.side], way, at, (ends.0.t, ends.1.t))),
                };
                let edge = &pieces.edges[sides[side].edge as usize];
                let p = edge.curve.curve.point(t);
                let far = |end: f64| (edge.curve.curve.point(end) - p).length();
                let (corner, near) = if far(edge.curve.start) <= far(edge.curve.end) {
                    (edge.start, far(edge.curve.start))
                } else {
                    (edge.end, far(edge.curve.end))
                };
                let is_free = sides.len() == 1 && has_own_corner(pieces, edge);
                let (place, p) = if near < on {
                    // Of two ways out of a corner that begin alike nobody knows which one comes first
                    line.cost += if self.leaves_along(sides, corner, way) { LAST } else { 0 };
                    (Place::Corner(corner), pieces.corners[corner as usize])
                } else if near < SHORT && !is_free {
                    return None;
                } else {
                    line.cost += usize::from(!is_free);
                    (Place::Edge(sides[side].edge, t), p)
                };
                // OpenCascade takes a seam away that ends in the tip where a border turns
                line.cost += 2 * usize::from(matches!(place, Place::Corner(_)) && chart.tip_at(p).is_some());
                line.crossings.push(Crossing { begins, along: chart.place(p)[1 - way], place });
            }
        }
        // A border that turns back in its corner on the line has not crossed it
        let corners = |begins: bool| {
            let one = move |crossing: &Crossing| match crossing.place {
                Place::Corner(corner) if crossing.begins == begins => Some(corner),
                _ => None,
            };
            line.crossings.iter().filter_map(one).collect::<Vec<u32>>()
        };
        let ends = corners(false);
        line.is_touched |= corners(true).iter().any(|corner| ends.contains(corner));
        line.cost += 4 * (line.crossings.len().max(2) - 2);
        Some(line)
    }

    /// Whether a border runs into a corner along the line with a fixed u or v there.
    fn leaves_along(&self, sides: &[Side], corner: u32, way: usize) -> bool {
        let [u, v] = self.chart.place(self.pieces.corners[corner as usize]);
        let on = self.chart.surface.derivatives(u, v);
        let Some(line) = (if way == 0 { on.v } else { on.u }).unit() else { return false };
        sides.iter().any(|side| {
            let Edge { curve, start, end } = &self.pieces.edges[side.edge as usize];
            let is_along =
                |t: f64| curve.curve.derivatives(t)[1].unit().is_some_and(|d| d.cross(line).length() < TURNED);
            (*start == corner && is_along(curve.start)) || (*end == corner && is_along(curve.end))
        })
    }

    /// Where the curve of a side crosses the line, between two of its parameters.
    fn meet(&self, side: Side, way: usize, at: f64, (from, to): (f64, f64)) -> f64 {
        let curve = &self.pieces.edges[side.edge as usize].curve.curve;
        let off = |t: f64| {
            let off = (self.chart.place(curve.point(t))[way] - at) / self.chart.turn(way);
            off - off.round()
        };
        let (mut low, mut high) = (from, to);
        let rising = off(low) < off(high);
        for _ in 0..50 {
            let middle = (low + high) / 2.0;
            if (off(middle) < 0.0) == rising {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low + high) / 2.0
    }

    /// The parts of the lines inside the face. `None` when they do not go in and out by turns.
    pub fn parts(&self, mut lines: [Option<Line>; 2]) -> Option<Vec<Part>> {
        let chart = self.chart;
        let starts = [0, 1].map(|way| lines[way].as_ref().map_or(chart.range[way].0, |line| line.at));
        for way in 0..2 {
            let Some(line) = &mut lines[way] else { continue };
            if chart.closed[1 - way] {
                // From the other line on, or from anywhere when there is none
                let (start, turn) = (starts[1 - way], chart.turn(1 - way));
                for one in &mut line.crossings {
                    let off = (one.along - start).rem_euclid(turn);
                    one.along = match one.begins {
                        true if turn - off < NEAR * turn => start,
                        false if off < NEAR * turn => start + turn,
                        _ => start + off,
                    };
                }
            }
            let step = |one: &Crossing| (one.along / (SAME * TAU)).round();
            line.crossings.sort_by(|a, b| step(a).total_cmp(&step(b)).then(a.begins.cmp(&b.begins)));
            if line.crossings.windows(2).any(|two| two[0].begins == two[1].begins) {
                return None;
            }
        }
        // Whether the place where both lines cross is inside
        let first = |line: &Option<Line>| line.as_ref().and_then(|line| line.crossings.first()).map(|one| !one.begins);
        let has_middle = match (first(&lines[0]), first(&lines[1])) {
            (Some(a), Some(b)) if a != b && chart.closed == [true; 2] => return None,
            (Some(a), _) | (None, Some(a)) => a,
            (None, None) => self.is_whole(),
        };
        let mut parts = Vec::new();
        for way in 0..2 {
            let Some(line) = &lines[way] else { continue };
            let (found, other) = (&line.crossings, 1 - way);
            let mut add = |from: (f64, Place), to: (f64, Place)| {
                parts.push(Part { way, at: line.at, along: (from.0, to.0), ends: [from.1, to.1] });
            };
            let spot = |one: &Crossing| (one.along, one.place);
            let is_crossed = chart.closed[other] && lines[other].is_some();
            let (start, end) = (starts[other], starts[other] + chart.turn(other));
            let (Some(low), Some(high)) = (found.first(), found.last()) else {
                if is_crossed && has_middle {
                    add((start, Place::Middle), (end, Place::Middle));
                } else if self.holds_both_tips() == Some(way) {
                    add((chart.pole(way, 0)?, Place::Pole(0)), (chart.pole(way, 1)?, Place::Pole(1)));
                }
                continue;
            };
            for two in found.windows(2).filter(|two| two[0].begins) {
                add(spot(&two[0]), spot(&two[1]));
            }
            if chart.closed[other] {
                if low.begins == high.begins {
                    return None;
                }
                if !low.begins {
                    if is_crossed {
                        add((start, Place::Middle), spot(low));
                        add(spot(high), (end, Place::Middle));
                    } else {
                        add(spot(high), (low.along + chart.turn(other), low.place));
                    }
                }
                continue;
            }
            if !low.begins {
                add((chart.pole(way, 0)?, Place::Pole(0)), spot(low));
            }
            if high.begins {
                add(spot(high), (chart.pole(way, 1)?, Place::Pole(1)));
            }
        }
        Some(parts)
    }
}

/// Whether an edge is a whole circle whose corner no other edge has.
fn has_own_corner(pieces: &Pieces, edge: &Edge) -> bool {
    let uses = |one: &&Edge| one.start == edge.start || one.end == edge.start;
    edge.start == edge.end && edge.curve.curve.period().is_some() && pieces.edges.iter().filter(uses).count() == 1
}
