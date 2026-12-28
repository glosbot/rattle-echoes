// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of curves that a border does not need, because they lie on the curves before and after them.

use crate::corners::{FAR, Near};
use crate::enclosed::TOUCH;
use crate::finder::Finder;
use crate::outlines::Run;
use geom::{Curve, Segment};
use num::Vec3;
use std::collections::VecDeque;

impl Finder<'_> {
    /// The same border without the runs that lie on curves which go on: on the one before them, when it is also the one
    /// after them, or on both when these cross there.
    pub fn without_detours(&self, runs: Vec<Run>) -> Vec<Run> {
        let mut runs = VecDeque::from(runs);
        // Of how many runs in a row it is known that no detour follows.
        let mut done = 0;
        while done < runs.len() {
            if let Some((last, run)) = self.goes_on(&runs) {
                runs.drain(1..=last);
                runs[0] = run;
                done = 0;
            } else if let Some((next, [one, other])) = self.cross(&runs) {
                runs.drain(1..next);
                (runs[0], runs[1]) = (one, other);
                done = 0;
            } else {
                runs.rotate_left(1);
                done += 1;
            }
        }
        runs.into()
    }

    /// Whether the curve of the first run goes on behind the next ones: up to which run, and both as one.
    fn goes_on(&self, runs: &VecDeque<Run>) -> Option<(usize, Run)> {
        let one = &runs[0];
        let Segment { ref curve, start, end } = self.level[one.curve as usize];
        let turn = if self.is_whole(one.curve) { end - start } else { 0.0 };
        let mut length = 0.0;
        for (i, other) in runs.iter().chain([one]).enumerate().skip(1) {
            if other.curve != one.curve {
                let other = self.piece_of(other);
                if !lies_on(&other, &[curve]) {
                    return None;
                }
                length += other.length();
                continue;
            }
            let (mut between, mut turns) = (other.start - one.end, 0.0);
            if between * one.way() < 0.0 {
                turns = turn.copysign(one.way());
                between += turns;
            }
            let behind = Segment { curve: curve.clone(), start: one.end, end: one.end + between };
            // Not when the others go the other way around a circle.
            let is_same_way = (behind.length() - length).abs() <= 10.0 * i as f64 * TOUCH;
            let goes_on = i > 1 && between * one.way() > 0.0 && other.way() * one.way() > 0.0 && is_same_way;
            return goes_on.then(|| match i {
                // Around the whole curve, back to the first run.
                _ if i == runs.len() => (i - 1, self.whole(one)),
                _ => (i, Run { start: one.start, turns: one.turns + turns + other.turns, ..*other }),
            });
        }
        None
    }

    /// Whether the curve of the first run crosses the one of a run that follows soon, where the runs between lie: which
    /// run, and both of them up to there.
    fn cross(&self, runs: &VecDeque<Run>) -> Option<(usize, [Run; 2])> {
        let one = &runs[0];
        let mut length = 0.0;
        for next in 2..runs.len() {
            length += self.piece_of(&runs[next - 1]).length();
            if length > FAR {
                return None;
            }
            let other = &runs[next];
            if other.curve == one.curve {
                continue;
            }
            let drawn = [one, other].map(|run| &self.level[run.curve as usize]);
            let curves = drawn.map(|drawn| &drawn.curve);
            let between: Vec<Segment> = runs.range(1..next).map(|run| self.piece_of(run)).collect();
            if !between.iter().all(|piece| lies_on(piece, &curves)) {
                continue;
            }
            let is_right = |near: &Near| {
                let is_drawn =
                    |t: f64, run: &Run, drawn: &Segment| self.is_whole(run.curve) || t >= drawn.start && t <= drawn.end;
                let is_drawn = is_drawn(near.t[0], one, drawn[0]) && is_drawn(near.t[1], other, drawn[1]);
                let is_kept = (near.t[0] - one.start) * one.way() > 0.0
                    && (other.end + other.turns - near.t[1]) * other.way() > 0.0;
                let at = Vec3::new(near.at[0].x, near.at[0].y, 0.0);
                let is_there = |piece: &Segment| (piece.curve.point(piece.nearest(at)) - at).length() <= 2.0 * TOUCH;
                is_drawn && is_kept && between.iter().any(is_there)
            };
            let given = Near::new(curves, [one.end + one.turns, other.start]);
            if let Some(near) = given.crossings(curves).into_iter().find(is_right) {
                let one = Run { end: near.t[0] - one.turns, ..*one };
                return Some((next, [one, Run { start: near.t[1], ..*other }]));
            }
        }
        None
    }

    fn piece_of(&self, run: &Run) -> Segment {
        Segment { curve: self.level[run.curve as usize].curve.clone(), start: run.start, end: run.end + run.turns }
    }
}

/// Whether each part of a piece lies on one of these curves, up to twice the distance at which points count as one.
fn lies_on(piece: &Segment, curves: &[&Curve]) -> bool {
    [0.25, 0.5, 0.75].into_iter().all(|part| {
        let p = piece.curve.point(piece.start + (piece.end - piece.start) * part);
        curves.iter().any(|curve| (curve.point(curve.nearest(p)) - p).length() <= 2.0 * TOUCH)
    })
}
