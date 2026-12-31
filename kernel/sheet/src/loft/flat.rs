// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lofted flange unrolled: its neutral layer laid into the plane, line by line.
//!
//! Lengths and angles on such a surface do not change when it is unrolled. The straight lines on it turn against each other,
//! in the plane as on the surface, by the angle that they turn within the surface.

use super::{LoftStyle, LoftedFlange, Part, Round};
use crate::flat::{line, up};
use crate::pattern::{BendLine, FlatPattern};
use crate::roll::fitted;
use crate::rule::Allowance;
use geom::Segment;
use num::{Error, Result, Vec2, Vec3};

/// A round part is divided into so many steps, and each is summed up at five places.
const STEPS: usize = 48;

/// The places and weights of Gauss for five points, from 0 to 1.
const GAUSS: [(f64, f64); 5] = [
    (0.046_910_077_030_668_02, 0.118_463_442_528_094_54),
    (0.230_765_344_947_158_45, 0.239_314_335_249_683_24),
    (0.5, 0.284_444_444_444_444_44),
    (0.769_234_655_052_841_5, 0.239_314_335_249_683_24),
    (0.953_089_922_969_332, 0.118_463_442_528_094_54),
];

/// Where the unrolling has come to: the place on the lower outline, and the angle by which the lines have turned.
#[derive(Clone, Copy, Debug)]
struct State {
    at: Vec2,
    turned: f64,
}

impl State {
    /// A step on the surface, given along the line and across it, in the plane.
    fn laid(&self, along: f64, across: f64) -> Vec2 {
        let (sin, cos) = self.turned.sin_cos();
        Vec2::new(-sin, cos) * along + Vec2::new(cos, sin) * across
    }
}

/// A round part of the neutral layer.
struct Rolled<'a> {
    flange: &'a LoftedFlange,
    turn: [f64; 2],
    lower: Round,
    upper: Round,
    over: f64,
    /// At the beginning of each step.
    states: Vec<State>,
}

impl Rolled<'_> {
    /// Speeds by the turn: that of the lower end along the line and across it, that of the angle, that of the upper end
    /// along and across; and the length of the line.
    fn speeds(&self, turn: f64) -> Result<([f64; 5], f64)> {
        let ruling = self.flange.ruling(turn, self.lower, self.upper, self.over)?;
        let line = ruling.ends[1] - ruling.ends[0];
        let length = line.length();
        let along = line / length;
        // Seen from the inside, the outlines run to the left
        let across = -along.cross(ruling.normal);
        let turning = -(ruling.ways[1] - ruling.ways[0]).dot(across) / length;
        let [p, q] = ruling.ways;
        Ok(([p.dot(along), p.dot(across), turning, q.dot(along), q.dot(across)], length))
    }

    /// The angle at a turn, from that at the beginning of its step.
    fn turned(&self, step: usize, turn: f64) -> Result<f64> {
        let from = self.start(step);
        let mut sum = self.states[step].turned;
        for (x, weight) in GAUSS {
            sum += self.speeds(from + (turn - from) * x)?.0[2] * weight * (turn - from);
        }
        Ok(sum)
    }

    fn start(&self, step: usize) -> f64 {
        self.turn[0] + (self.turn[1] - self.turn[0]) * step as f64 / STEPS as f64
    }

    fn state(&self, step: usize, turn: f64) -> Result<State> {
        let from = self.start(step);
        let mut at = self.states[step].at;
        for (x, weight) in GAUSS {
            let there = from + (turn - from) * x;
            let own = State { at, turned: self.turned(step, there)? };
            let [along, across, ..] = self.speeds(there)?.0;
            at = at + own.laid(along, across) * (weight * (turn - from));
        }
        Ok(State { at, turned: self.turned(step, turn)? })
    }

    fn at(&self, share: f64) -> Result<State> {
        let step = ((share * STEPS as f64) as usize).min(STEPS - 1);
        self.state(step, self.turn[0] + (self.turn[1] - self.turn[0]) * share)
    }
}

/// The angle between two directions; near 0 the arc cosine is not exact.
fn between(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

impl LoftedFlange {
    /// Where the neutral layer lies, outside of the outlines. The rule is asked for the tightest bend.
    fn neutral(&self, tightest: [f64; 2]) -> Result<f64> {
        let t = self.rule.thickness;
        let k = match &self.rule.allowance {
            Allowance::K(k) => *k,
            _ if tightest[0] > 1e-6 => (self.rule.width(tightest[0], tightest[1])? / tightest[0] - tightest[1]) / t,
            _ => 0.5,
        };
        Ok(if self.outside { k * t } else { (k - 1.0) * t })
    }

    /// The flat pattern, seen from the inside, so that every bend goes up. The seam lies at its two sides, the lower outline
    /// below. Sides stay lines; what was round is a spline, right to 0.000001 mm.
    ///
    /// `lines` holds the creases between facets, each with a radius and a width of 0, or for a bent sheet its round parts:
    /// the lines where each begins, in its middle and where it ends, the angle between its ends, its smallest inner radius,
    /// and its width in the middle. Its lines are not parallel where the part is a cone.
    ///
    /// With another allowance than a K factor, the K factor of the tightest bend holds for the whole sheet.
    pub fn flat_pattern(&self) -> Result<FlatPattern> {
        let chain = self.chain()?;
        let t = self.rule.thickness;
        let given = self.layer(&chain, 0.0)?;
        // Of each bend its angle and its smallest inner radius
        let mut bends: Vec<[f64; 2]> = Vec::new();
        for (i, part) in chain.parts.iter().enumerate() {
            match (*part, self.style) {
                (Part::Round { turn, lower, upper }, _) => {
                    // The sum of small angles is a little short, by their squares: two sums tell how much
                    let sum = |steps: u32| -> Result<f64> {
                        let at = |k: u32| {
                            let turn = turn[0] + (turn[1] - turn[0]) * f64::from(k) / f64::from(steps);
                            Ok::<_, Error>(self.ruling(turn, lower, upper, 0.0)?.normal)
                        };
                        (0..steps).map(|k| Ok(between(at(k)?, at(k + 1)?))).sum()
                    };
                    let angle = (4.0 * sum(128)? - sum(64)?) / 3.0;
                    let radius = lower.radius.min(upper.radius);
                    bends.push([angle, if self.outside { radius } else { (radius - t).max(0.0) }]);
                }
                (_, LoftStyle::Facets(_)) if i > 0 => {
                    bends.push([between(given.normals[i - 1][1], given.normals[i][0]), 0.0]);
                }
                _ => {}
            }
        }
        let tighter = |a: &&[f64; 2], b: &&[f64; 2]| a[1].total_cmp(&b[1]).then(b[0].total_cmp(&a[0]));
        let over = self.neutral(bends.iter().min_by(tighter).copied().unwrap_or([0.0; 2]))?;
        let layer = self.layer(&chain, over)?;
        let mut state = State { at: Vec2::ZERO, turned: 0.0 };
        let (mut below, mut above): (Vec<Segment>, Vec<Segment>) = (Vec::new(), Vec::new());
        let mut lines = Vec::new();
        let mut next_bend = bends.iter();
        let upper_end = |state: State, length: f64| state.at + state.laid(length, 0.0);
        let first = [state.at, upper_end(state, (layer.lines[0][0][1] - layer.lines[0][0][0]).length())];
        let mut last = first;
        for (i, part) in chain.parts.iter().enumerate() {
            let [[p0, q0], [p1, q1]] = layer.lines[i];
            let length = (q1 - p1).length();
            if i > 0 && matches!(self.style, LoftStyle::Facets(_)) {
                let [angle, radius] = *next_bend.next().ok_or_else(|| Error::broken("a crease without an angle"))?;
                // Two facets in one plane meet without one
                if angle > 1e-9 {
                    let middle = vec![line(up(last[0]), up(last[1]))?];
                    lines.push(BendLine { middle, ends: [vec![], vec![]], angle, radius, width: 0.0 });
                }
            }
            match *part {
                Part::Flat { .. } => {
                    let along = (q0 - p0).unit().ok_or_else(|| Error::broken("a line without a length"))?;
                    let across = -along.cross(layer.normals[i][0]);
                    let (step, way) = (p1 - p0, q1 - p1);
                    let at = state.at + state.laid(step.dot(along), step.dot(across));
                    state = State { at, turned: state.turned - way.dot(across).atan2(way.dot(along)) };
                    let ends = [state.at, upper_end(state, length)];
                    for (chain, k) in [(&mut below, 0), (&mut above, 1)] {
                        if (ends[k] - last[k]).length() > 1e-9 {
                            chain.push(line(up(last[k]), up(ends[k]))?);
                        }
                    }
                    last = ends;
                }
                Part::Round { turn, lower, upper } => {
                    let mut rolled = Rolled { flange: self, turn, lower, upper, over, states: vec![state] };
                    for step in 1..STEPS {
                        let next = rolled.state(step - 1, rolled.start(step))?;
                        rolled.states.push(next);
                    }
                    // Tried once, so that the curves below cannot fail
                    state = rolled.at(1.0)?;
                    let span = turn[1] - turn[0];
                    let curves = fitted(|share| {
                        let turn = turn[0] + span * share;
                        let (Ok(own), Ok((speeds, length))) = (rolled.at(share), rolled.speeds(turn)) else {
                            return [(Vec3::ZERO, Vec3::ZERO); 2];
                        };
                        let way = |along: f64, across: f64| up(own.laid(along, across)) * span;
                        let [a, b, _, c, d] = speeds;
                        [(up(own.at), way(a, b)), (up(upper_end(own, length)), way(c, d))]
                    })?;
                    let ends = [state.at, upper_end(state, length)];
                    let middle = rolled.at(0.5)?;
                    let half = [middle.at, upper_end(middle, rolled.speeds((turn[0] + turn[1]) / 2.0)?.1)];
                    let [angle, radius] = *next_bend.next().ok_or_else(|| Error::broken("a bend without an angle"))?;
                    let ruling = |ends: [Vec2; 2]| Ok::<_, Error>(vec![line(up(ends[0]), up(ends[1]))?]);
                    let middle_of = |ends: [Vec2; 2]| (ends[0] + ends[1]) / 2.0;
                    lines.push(BendLine {
                        middle: ruling(half)?,
                        ends: [ruling(last)?, ruling(ends)?],
                        angle,
                        radius,
                        width: (middle_of(ends) - middle_of(half)).length()
                            + (middle_of(half) - middle_of(last)).length(),
                    });
                    for (chain, (k, curve)) in [&mut below, &mut above].into_iter().zip(curves.into_iter().enumerate())
                    {
                        if (ends[k] - last[k]).length() > 1e-6 {
                            chain.push(curve);
                        }
                    }
                    last = ends;
                }
            }
        }
        // From the first to the last line below, and back above: clockwise, so it is turned round
        let mut border = below;
        border.push(line(up(last[0]), up(last[1]))?);
        border.extend(above.iter().rev().map(Segment::reversed));
        border.push(line(up(first[1]), up(first[0]))?);
        let border: Vec<_> = border.iter().rev().map(|piece| (0, piece.reversed())).collect();
        FlatPattern::of(&[border], lines, Vec::new())
    }
}
