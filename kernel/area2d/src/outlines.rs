// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of an area, from the steps around it to pieces of the curves that were given.

use crate::corners::{Near, closed};
use crate::enclosed::TOUCH;
use crate::finder::Finder;
use crate::flat::{Flat, Moments};
use crate::net::{Ring, Step};
use crate::{Area, Border};
use geom::{Curve, Segment};
use num::Vec2;
use std::cmp::Ordering;
use std::f64::consts::PI;

/// A gap larger than this is worth a piece of a third curve, in millimetres.
const WIDE: f64 = 1e-6;

/// Several steps along the same curve.
#[derive(Clone, Copy)]
pub struct Run {
    pub curve: u32,
    pub start: f64,
    pub end: f64,
    /// Whole turns to add to the end, after passing the place where a closed curve begins.
    pub turns: f64,
    /// Where it ends in the net.
    pub place: u32,
}

/// A border on its way out: its pieces, and what it encloses.
struct Loop {
    steps: Vec<Step>,
    area: f64,
}

impl Run {
    /// How far its parameter goes, less than 0 against that of the curve.
    pub fn way(&self) -> f64 {
        self.end + self.turns - self.start
    }
}

impl Finder<'_> {
    /// The area inside a ring and outside of these parts, with the first run of its outer border. `None` when the
    /// borders contradict each other. Nothing is left when pieces a little farther apart than `TOUCH` come together.
    pub fn area<'a>(&self, ring: &Ring, parts: impl Iterator<Item = &'a Ring>) -> Option<Option<(Run, Area)>> {
        let mut loops = self.loops(ring);
        for part in parts {
            loops.extend(self.loops(part));
        }
        let about = self.net.flat(ring.steps[0]).ends()[0];
        let mut sum = Moments::NOTHING;
        let (mut outer, mut holes) = (Vec::new(), Vec::new());
        for border in &loops {
            let runs = self.runs(&border.steps);
            // When it cannot be closed, curves come so near to each other in one place that this has to be seen finer.
            let pieces = closed(&self.pieces(&runs)).ok()?;
            around(&pieces, about, &mut sum);
            if border.area > 0.0 { outer.push((runs[0], pieces)) } else { holes.push((runs[0], pieces)) }
        }
        let [(first, _)] = outer[..] else { return None };
        holes.sort_by(|a, b| before(&a.0, &b.0));
        let borders = outer.into_iter().chain(holes).map(|(_, pieces)| pieces).collect();
        let is_left = sum.area > PI / 4.0 * TOUCH * TOUCH;
        Some(is_left.then(|| (first, Area { borders, size: sum.area, centre: about + sum.first / sum.area })))
    }

    /// The pieces of a border. The net only knows that curves meet somewhere in a place. Where three of them go through
    /// it and a border turns from the first into the last, which may cross far away, a small piece of the second lies
    /// between them.
    fn pieces(&self, runs: &[Run]) -> Border {
        let piece = |curve: u32, start: f64, end: f64| {
            let curve = curve as usize;
            (self.curves[curve].0, Segment { curve: self.level[curve].curve.clone(), start, end })
        };
        let mut pieces: Border = runs.iter().map(|run| piece(run.curve, run.start, run.end + run.turns)).collect();
        for i in (0..runs.len()).rev() {
            let next = (i + 1) % pieces.len();
            let curves = [&pieces[i].1.curve, &pieces[next].1.curve];
            let given = Near::new(curves, [pieces[i].1.end, pieces[next].1.start]);
            if given.gap <= WIDE {
                continue;
            }
            let gap = given.nearest(curves).gap;
            if gap > WIDE
                && let Some((third, first, last)) = self.third(&runs[i], curves, given)
                && first.gap.max(last.gap) < gap / 2.0
            {
                (pieces[i].1.end, pieces[next].1.start) = (first.t[0], last.t[1]);
                pieces.insert(i + 1, piece(third, first.t[1], last.t[0]));
            }
        }
        pieces
    }

    /// Of the other curves in the place where a run ends, the one that comes nearest to both curves there; and where: with
    /// the first of them, and with the last.
    fn third(&self, run: &Run, [one, other]: [&Curve; 2], given: Near) -> Option<(u32, Near, Near)> {
        let thirds = self.net.through(run.place).map(|(part, t)| (self.given[part as usize], t));
        let over = |(third, t): (u32, f64)| {
            let curve = &self.level[third as usize].curve;
            let first = Near::new([one, curve], [given.t[0], t]).nearest([one, curve]);
            let last = Near::new([curve, other], [first.t[1], given.t[1]]).nearest([curve, other]);
            (third, first, last)
        };
        let most = |(_, first, last): &(u32, Near, Near)| first.gap.max(last.gap);
        let is_other = |curve: &Curve| curve != one && curve != other;
        thirds
            .filter(|&(third, _)| is_other(&self.level[third as usize].curve))
            .map(over)
            .min_by(|a, b| most(a).total_cmp(&most(b)))
    }

    /// A ring in loops that go through no place twice.
    fn loops(&self, ring: &Ring) -> Vec<Loop> {
        let mut loops = Vec::new();
        let mut open: Vec<Step> = Vec::new();
        let mut close = |steps: Vec<Step>| {
            let area = self.net.moments(&steps, self.net.flat(steps[0]).ends()[0]).area;
            let length: f64 = steps.iter().map(|&step| self.net.flat(step).length()).sum();
            if !self.net.is_thin(&steps, area, length, TOUCH) {
                loops.push(Loop { steps, area });
            }
        };
        let mut seen = std::collections::HashMap::new();
        for &step in &ring.steps {
            let place = self.net.start_of(step);
            if let Some(&first) = seen.get(&place) {
                let steps = open.split_off(first);
                for &step in &steps {
                    seen.remove(&self.net.start_of(step));
                }
                close(steps);
            }
            seen.insert(place, open.len());
            open.push(step);
        }
        close(open);
        loops
    }

    /// Joins steps that run on along the same curve, and begins with the first curve.
    fn runs(&self, steps: &[Step]) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for &step in steps {
            let Flat { start, end, .. } = self.net.flat(step);
            let part = self.net.pieces[step as usize / 2].curve;
            let place = self.net.start_of(step ^ 1);
            let run = Run { curve: self.given[part as usize], start, end, turns: 0.0, place };
            if let Some(last) = runs.last_mut()
                && let Some(joined) = self.joined(last, &run)
            {
                *last = joined;
            } else {
                runs.push(run);
            }
        }
        if runs.len() > 1
            && let Some(joined) = self.joined(&runs[runs.len() - 1], &runs[0])
        {
            runs[0] = joined;
            runs.pop();
        }
        if let [run] = &mut runs[..]
            && self.level[run.curve as usize].curve.period().is_some()
        {
            // A whole circle starts where it was given.
            *run = self.whole(run);
        }
        if self.goes_on {
            runs = self.without_detours(runs);
        }
        let first =
            (1..runs.len()).fold(0, |best, i| if before(&runs[i], &runs[best]) == Ordering::Less { i } else { best });
        runs.rotate_left(first);
        runs
    }

    /// The whole curve of a run, the same way round, from where it was given.
    pub fn whole(&self, run: &Run) -> Run {
        let Segment { start, end, .. } = self.level[run.curve as usize];
        let (start, end) = if run.start < run.end + run.turns { (start, end) } else { (end, start) };
        Run { start, end, turns: 0.0, ..*run }
    }

    /// Whether a curve closes, so that it has no ends.
    pub fn is_whole(&self, curve: u32) -> bool {
        let Segment { curve, start, end } = &self.level[curve as usize];
        curve.period().is_some_and(|period| end - start > period * (1.0 - 1e-12))
    }

    fn joined(&self, one: &Run, other: &Run) -> Option<Run> {
        let Segment { start, end, .. } = self.level[one.curve as usize];
        let jump = one.end - other.start;
        let meets = jump == 0.0 || self.is_whole(one.curve) && jump.abs() == end - start;
        let joined = Run { start: one.start, turns: one.turns + jump + other.turns, ..*other };
        (one.curve == other.curve && meets && one.way() * other.way() > 0.0).then_some(joined)
    }
}

/// Adds what a border encloses, with places counted from `about`.
fn around(border: &Border, about: Vec2, sum: &mut Moments) {
    for (_, piece) in border {
        let is_rising = piece.start <= piece.end;
        let (start, end) = if is_rising { (piece.start, piece.end) } else { (piece.end, piece.start) };
        let rising = Segment { curve: piece.curve.clone(), start, end };
        let mut parts = Vec::new();
        Flat::all(&rising, &mut parts);
        for part in parts {
            let part = if is_rising { part } else { Flat { start: part.end, end: part.start, ..part } };
            part.moments(about, sum);
        }
    }
}

/// The order of borders and of areas of the same size: by the curve they begin with.
pub fn before(a: &Run, b: &Run) -> Ordering {
    a.curve.cmp(&b.curve).then(a.start.min(a.end).total_cmp(&b.start.min(b.end)))
}

/// With 8 digits, so that areas that should be equally large are.
pub fn rounded(size: f64) -> f64 {
    let scale = 10f64.powi(7 - size.log10().floor() as i32);
    (size * scale).round() / scale
}
