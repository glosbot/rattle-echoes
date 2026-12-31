// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the line of an edge has corners: its kinks, and where one stored curve ends and the next begins.

use super::{BESIDE, COARSE, KINK, LOOSE, MUCH, Run};
use crate::measure::order::turn;
use crate::measure::settle::{FLAT, settle};
use crate::measure::{SAME, chain};
use geom::{Curve, Segment};
use num::{Result, Vec3};

/// How the line turns at a mesh point.
pub(super) struct Bend {
    pub angle: f64,
    /// The angle times the shorter step beside the point, in mm.
    pub size: f64,
    /// The points before and behind it.
    pub beside: [Vec3; 2],
}

impl Run<'_> {
    /// Where a line passes from one stored curve to another, as numbers of mesh points. Faces on several surfaces have a
    /// corner at such a place, but a free border and the edge between two parts of one surface can go on smoothly.
    pub(super) fn changes(&self, ring: bool, borders: &[&Curve]) -> Vec<usize> {
        let off = |curve: &Curve, p: Vec3| (curve.point(curve.nearest(p)) - p).length();
        let best = |pair: &[Vec3]| {
            let far: Vec<f64> = borders.iter().map(|curve| off(curve, pair[0]).max(off(curve, pair[1]))).collect();
            let near = far.iter().copied().fold(LOOSE, f64::min);
            // The same curve can be stored several times
            far.iter().position(|&far| far <= near + 0.1 * SAME)
        };
        let points: Vec<Vec3> = self.samples.iter().copied().step_by(self.stride).collect();
        let own: Vec<Option<usize>> = points.windows(2).map(best).collect();
        let first = if ring { 0 } else { 1 };
        (first..own.len()).filter(|&i| own[i] != own[(i + own.len() - 1) % own.len()]).collect()
    }

    /// The places at which a free border is divided, with those between lines and arcs that go on smoothly into each
    /// other. Only what no single curve explains is looked at.
    pub(super) fn chains(&self, ring: bool, kinks: Vec<usize>, borders: &[&Curve]) -> Result<Vec<usize>> {
        let steps = self.samples.len() - 1;
        if kinks.is_empty() {
            let ends = (!ring).then(|| [self.samples[0], self.samples[steps]]);
            let known = self.known(&self.samples, ends, borders, SAME)?.is_some();
            return Ok(if known { kinks } else { chain::changes(&self.samples, ring).unwrap_or_default() });
        }
        let mut row = kinks.clone();
        if ring {
            row.push(kinks[0] + steps);
        } else {
            row.insert(0, 0);
            row.push(steps);
        }
        let mut found = kinks;
        for ends in row.windows(2) {
            let part: Vec<Vec3> = (ends[0]..=ends[1]).map(|i| self.samples[if ring { i % steps } else { i }]).collect();
            if self.known(&part, Some([part[0], part[part.len() - 1]]), borders, SAME)?.is_none() {
                let changes = chain::changes(&part, false).unwrap_or_default();
                found.extend(changes.into_iter().map(|i| if ring { (ends[0] + i) % steps } else { ends[0] + i }));
            }
        }
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }

    /// Where the line turns sharply, as numbers of mesh points.
    pub(super) fn kinks(&self, ring: bool) -> Vec<usize> {
        let steps = (self.samples.len() - 1) / self.stride;
        let point = |i: usize| self.samples[i % steps * self.stride];
        let mut kinks: Vec<usize> = Vec::new();
        for i in if ring { 0 } else { 1 }..steps {
            let Some(bend) = self.bend(i, ring) else { continue };
            let here = point(i);
            let again = kinks.last().is_some_and(|&kink| (point(kink) - here).length() <= SAME);
            // Between two places of which the surfaces tell nothing
            let is_coarse = self.stride == 1 && bend.size > COARSE;
            if (is_coarse || bend.angle > KINK) && !again && !self.is_smooth(here, bend.beside) {
                kinks.push(i);
            }
        }
        // The last point of a ring can be the first one once more.
        if ring && kinks.len() > 1 && (point(kinks[0]) - point(kinks[kinks.len() - 1])).length() <= SAME {
            kinks.pop();
        }
        kinks
    }

    /// The ends of a step that are new corners: those that are none yet, but only one where the line turns much more there.
    /// The other end is then a place on the curve that comes out of this corner.
    pub(super) fn corners_of(&self, step: usize, ring: bool, kinks: &[usize]) -> Vec<usize> {
        let steps = (self.samples.len() - 1) / self.stride;
        let ends = [step, step + 1].map(|i| if ring { i % steps } else { i });
        let free = |i: &usize| (ring || (1..steps).contains(i)) && !kinks.contains(i);
        let turn = |i: &usize| self.bend(*i, ring).map_or(0.0, |bend| bend.angle);
        let new: Vec<usize> = ends.into_iter().filter(free).collect();
        let most = new.iter().map(turn).fold(0.0, f64::max);
        new.iter().copied().filter(|i| most <= MUCH * turn(i)).collect()
    }

    /// How the line turns at a mesh point, unless all points before or behind it are the same.
    pub(super) fn bend(&self, i: usize, ring: bool) -> Option<Bend> {
        let steps = (self.samples.len() - 1) / self.stride;
        let point = |i: usize| self.samples[i % steps * self.stride];
        let here = point(i);
        // The direction of a tiny step is nothing but rounding.
        let far = |p: &Vec3| (*p - here).length() > SAME;
        let (before, after) = if ring {
            ((1..steps).map(|k| point(i + steps - k)).find(far), (1..steps).map(|k| point(i + k)).find(far))
        } else {
            let last = self.samples[self.samples.len() - 1];
            ((0..i).rev().map(point).find(far), (i + 1..steps).map(point).chain([last]).find(far))
        };
        let beside = [before?, after?];
        let (a, b) = (here - beside[0], beside[1] - here);
        let angle = turn(a, b);
        Some(Bend { angle, size: angle * a.length().min(b.length()), beside })
    }

    /// Whether a stored curve goes on through a point in which the points have a kink. Points up to `LOOSE` beside it, less
    /// than that apart, tell no direction. A little farther away, the line has to lie on the curve on both sides.
    pub(super) fn goes_through(&self, at: usize, ring: bool, border: &Segment) -> bool {
        let steps = (self.samples.len() - 1) / self.stride;
        let point = |i: usize| self.samples[i % steps * self.stride];
        let last = self.samples[self.samples.len() - 1];
        let here = point(at);
        let away = |p: &Vec3| (*p - here).length() > 10.0 * LOOSE;
        if ![border.start_point(), border.end_point()].iter().all(away) {
            return false;
        }
        let (before, after) = if ring {
            ((1..steps).map(|k| point(at + steps - k)).find(away), (1..steps).map(|k| point(at + k)).find(away))
        } else {
            ((0..at).rev().map(point).find(away), (at + 1..steps).map(point).chain([last]).find(away))
        };
        let (Some(before), Some(after)) = (before, after) else { return false };
        let foot = |p: Vec3| Some(border.curve.point(border.nearest(p))).filter(|foot| (*foot - p).length() <= LOOSE);
        let [Some(a), Some(p), Some(b)] = [before, here, after].map(foot) else { return false };
        turn(p - a, b - p) < KINK
    }

    /// Whether the surfaces cross in a curve without a corner there. Then a sharp turn is a tight one of this curve.
    fn is_smooth(&self, here: Vec3, beside: [Vec3; 2]) -> bool {
        if self.stride == 1 {
            return false;
        }
        let way = |p: Vec3| {
            let near = here + (p - here) * (BESIDE / (p - here).length()).min(1.0);
            settle(self.surfaces, near, BESIDE).filter(|found| found.sine > FLAT).map(|found| found.way)
        };
        matches!(beside.map(way), [Some(a), Some(b)] if turn(a, b) < KINK)
    }
}
