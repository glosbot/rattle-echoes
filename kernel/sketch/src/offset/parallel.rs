// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve beside a smooth curve, at a distance.
//!
//! Beside a line it is a line and beside an arc an arc. Beside an ellipse or a spline it is no curve that a file could
//! name, so it is followed by a spline of degree 5: every step of it takes three places with their derivatives, which
//! are known exactly (Tiller and Hanson, Offsets of two-dimensional profiles, 1984, say where they come from).

use super::left;
use crate::plane::TOUCH;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::FRAC_PI_4;
use std::sync::Arc;

/// How far the spline beside an ellipse or a spline may lie from the true curve, in millimetres: a hundredth of what
/// counts as one point.
const LIMIT: f64 = 1e-7;

/// Where a curve bends towards its new neighbour with a radius of just the distance, the neighbour stands still and turns
/// back. It is followed to where it still goes this part as fast as the curve.
const STILL: f64 = 1e-6;

/// So often a step can be halved.
const HALVINGS: u32 = 40;

/// So many places in each step are asked how the curve bends.
const LOOKS: usize = 24;

/// A part of the curve beside another that runs the same way as that one.
pub(super) struct Stretch {
    pub segment: Segment,
    /// Whether it begins beside the start of the old curve, and ends beside its end.
    pub whole: [bool; 2],
}

/// Cuts a curve where its direction may jump. The parts come in walking order and keep their parameters.
pub(super) fn smooth_parts(segment: &Segment) -> Vec<Segment> {
    let Curve::Spline(spline) = &segment.curve else { return vec![segment.clone()] };
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let mut stops = vec![low];
    for run in spline.knots.chunk_by(|a, b| a == b) {
        if run.len() >= spline.degree && run[0] > low && run[0] < high {
            stops.push(run[0]);
        }
    }
    if stops.len() == 1 {
        return vec![segment.clone()];
    }
    stops.push(high);
    let part = |ends: &[f64]| {
        let curve = Curve::Spline(Arc::new(spline.piece(ends[0], ends[1])));
        Segment { curve, start: ends[0], end: ends[1] }
    };
    let parts = stops.windows(2).map(part);
    if segment.start < segment.end { parts.collect() } else { parts.rev().map(|part| part.reversed()).collect() }
}

/// The curve at a distance to the left of a smooth one, or to the right of it when the distance is negative. What would
/// run backwards is left out: there the old curve bends more sharply than the distance allows, and every place of the new
/// one would lie nearer to another part of the old one.
pub(super) fn parallel(segment: &Segment, distance: f64) -> Result<Vec<Stretch>> {
    let whole = |segment| Ok(vec![Stretch { segment, whole: [true; 2] }]);
    if distance == 0.0 {
        return whole(segment.clone());
    }
    let (start, end) = (segment.start, segment.end);
    match &segment.curve {
        Curve::Line { origin, direction } => {
            let way = if end < start { -*direction } else { *direction };
            let curve = Curve::Line { origin: *origin + left(way) * distance, direction: *direction };
            whole(Segment { curve, start, end })
        }
        Curve::Circle { frame, radius } => {
            let inwards = if (end > start) == (frame.z.z > 0.0) { distance } else { -distance };
            let radius = radius - inwards;
            if radius <= TOUCH {
                return Ok(Vec::new());
            }
            whole(Segment { curve: Curve::Circle { frame: *frame, radius }, start, end })
        }
        Curve::Ellipse { .. } | Curve::Spline(_) => beside(segment, distance),
    }
}

/// A piece of the old curve between two knots.
struct Span {
    curve: Curve,
    low: f64,
    high: f64,
    /// To the left of a rising parameter.
    distance: f64,
}

impl Span {
    /// The place beside the curve, its derivative, and how fast it goes there as a part of the curve's own speed.
    fn at(&self, t: f64) -> (Vec3, Vec3, f64) {
        let [point, way, bend] = self.curve.derivatives(t);
        let speed = way.length();
        let share = 1.0 - self.distance * way.cross(bend).z / (speed * speed * speed);
        (point + left(way) * (self.distance / speed), way * share, share)
    }

    fn share(&self, t: f64) -> f64 {
        self.at(t).2 - STILL
    }

    fn place(&self, i: usize) -> f64 {
        if i == LOOKS { self.high } else { self.low + (self.high - self.low) * i as f64 / LOOKS as f64 }
    }

    /// The parts of the span in which the new curve runs forwards.
    fn forwards(&self) -> Vec<[f64; 2]> {
        let mut looks: Vec<(f64, f64)> = (0..=LOOKS).map(|i| self.place(i)).map(|t| (t, self.share(t))).collect();
        // It can stand still between two of these places.
        for i in (1..LOOKS).rev() {
            let [before, here, after] = [looks[i - 1], looks[i], looks[i + 1]];
            if here.1 > 0.0 && here.1 < 0.5 && here.1 <= before.1 && here.1 <= after.1 {
                let least = self.least(before.0, after.0);
                if least.1 <= 0.0 {
                    looks.insert(if least.0 < here.0 { i } else { i + 1 }, least);
                }
            }
        }
        let mut found = Vec::new();
        let mut from = (looks[0].1 > 0.0).then_some(self.low);
        for pair in looks.windows(2) {
            let [one, other] = [pair[0], pair[1]];
            if (one.1 > 0.0) == (other.1 > 0.0) {
                continue;
            }
            let (mut inside, mut outside) = if one.1 > 0.0 { (one.0, other.0) } else { (other.0, one.0) };
            for _ in 0..200 {
                let middle = (inside + outside) / 2.0;
                if middle == inside || middle == outside {
                    break;
                }
                if self.share(middle) > 0.0 { inside = middle } else { outside = middle }
            }
            match from.take() {
                Some(from) => found.push([from, inside]),
                None => from = Some(inside),
            }
        }
        found.extend(from.map(|from| [from, self.high]));
        found.retain(|[from, to]| from < to);
        found
    }

    /// The slowest place between two others, by thirds.
    fn least(&self, mut low: f64, mut high: f64) -> (f64, f64) {
        for _ in 0..60 {
            let third = (high - low) / 3.0;
            if self.share(low + third) < self.share(high - third) { high -= third } else { low += third }
        }
        let t = (low + high) / 2.0;
        (t, self.share(t))
    }

    /// The control points of the steps from a to b, with their ends.
    fn follow(&self, a: f64, b: f64, halvings: u32, steps: &mut Vec<Step>) -> Result<()> {
        let (width, middle) = (b - a, (a + b) / 2.0);
        let [first, half, last] = [a, middle, b].map(|t| self.at(t));
        let (p0, p5) = (first.0, last.0);
        let (p1, p4) = (p0 + first.1 * (width / 5.0), p5 - last.1 * (width / 5.0));
        // What the curve and its derivative in the middle say of the other two.
        let sum = (half.0 * 32.0 - (p0 + p5) - (p1 + p4) * 5.0) / 10.0;
        let difference = (half.1 * (16.0 * width / 5.0) + (p0 - p5) + (p1 - p4) * 3.0) / 2.0;
        let points = [p0, p1, (sum - difference) / 2.0, (sum + difference) / 2.0, p4, p5];
        let off = [0.1, 0.2, 0.35, 0.65, 0.8, 0.9].map(|s| (bezier(&points, s) - self.at(a + width * s).0).length());
        let off = off.into_iter().fold(0.0, f64::max);
        if off <= LIMIT {
            steps.push(Step { points, ends: [a, b] });
            return Ok(());
        }
        if halvings == 0 || off.is_nan() || middle <= a || middle >= b {
            return Err(Error::refused(format!("the curve beside another could not be followed to {LIMIT} mm")));
        }
        self.follow(a, middle, halvings - 1, steps)?;
        self.follow(middle, b, halvings - 1, steps)
    }
}

struct Step {
    points: [Vec3; 6],
    ends: [f64; 2],
}

fn bezier(points: &[Vec3; 6], s: f64) -> Vec3 {
    let mut points = *points;
    for count in (1..6).rev() {
        for i in 0..count {
            points[i] = points[i] * (1.0 - s) + points[i + 1] * s;
        }
    }
    points[0]
}

fn beside(segment: &Segment, distance: f64) -> Result<Vec<Stretch>> {
    let rising = segment.start < segment.end;
    let (low, high) = if rising { (segment.start, segment.end) } else { (segment.end, segment.start) };
    let mut stops = vec![low];
    match &segment.curve {
        Curve::Spline(spline) => stops.extend(spline.knots.iter().copied().filter(|&t| t > low && t < high)),
        _ => {
            let count = ((high - low) / FRAC_PI_4).ceil().max(1.0) as usize;
            stops.extend((1..count).map(|i| low + (high - low) * i as f64 / count as f64));
        }
    }
    stops.push(high);
    stops.dedup();
    // Steps that follow each other, one list for each stretch.
    let mut stretches: Vec<Vec<Step>> = Vec::new();
    for ends in stops.windows(2) {
        // The curve alone between two knots, because its second derivative may jump there.
        let curve = match &segment.curve {
            Curve::Spline(spline) => Curve::Spline(Arc::new(spline.piece(ends[0], ends[1]))),
            curve => curve.clone(),
        };
        let distance = if rising { distance } else { -distance };
        let span = Span { curve, low: ends[0], high: ends[1], distance };
        for [from, to] in span.forwards() {
            let mut steps = Vec::new();
            span.follow(from, to, HALVINGS, &mut steps)?;
            match stretches.last_mut() {
                Some(last) if last.last().is_some_and(|step| step.ends[1] == from) => last.extend(steps),
                _ => stretches.push(steps),
            }
        }
    }
    let mut found: Vec<Stretch> = stretches.iter().map(|steps| whole_spline(steps, [low, high])).collect();
    if !rising {
        found.reverse();
        for stretch in &mut found {
            stretch.segment = stretch.segment.reversed();
            stretch.whole.reverse();
        }
    }
    Ok(found)
}

/// One spline of all steps. `range` is that of the old curve.
fn whole_spline(steps: &[Step], range: [f64; 2]) -> Stretch {
    let (first, last) = (steps[0].ends[0], steps[steps.len() - 1].ends[1]);
    let mut knots = vec![first; 6];
    let mut points = steps[0].points.to_vec();
    for pair in steps.windows(2) {
        let [one, other] = [&pair[0], &pair[1]];
        let way = |step: &Step, i: usize| (step.points[i + 1] - step.points[i]) / (step.ends[1] - step.ends[0]);
        let (before, after) = (way(one, 4), way(other, 0));
        // Where both have the same derivative, the point between them lies on the line of its neighbours.
        let smooth = (after - before).length() <= 1e-9 * before.length().max(after.length());
        if smooth {
            points.pop();
        }
        knots.extend(vec![other.ends[0]; if smooth { 4 } else { 5 }]);
        points.extend(&other.points[1..]);
    }
    knots.extend([last; 6]);
    let curve = Curve::Spline(Arc::new(Spline { degree: 5, knots, points, weights: Vec::new() }));
    Stretch { segment: Segment { curve, start: first, end: last }, whole: [first == range[0], last == range[1]] }
}
