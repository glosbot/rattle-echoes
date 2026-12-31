// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A sketch to which rules are added one by one, each only when everything still goes together.

use super::rules::shared;
use super::{Limits, Proposal, Rule, Step};
use crate::solver::{Constraint, Dimension, Entity, Shape, Size, Sketch, State};
use num::{Result, Vec2};
use std::f64::consts::{PI, TAU};

/// Solved from the drawn places, a sketch comes to the same place again as step by step, but for this, in millimetres.
const SAME: f64 = 1e-6;
/// Numbers that are off by rounding alone still keep a limit.
const ROUNDING: f64 = 1e-9;

pub struct Trial {
    /// The sketch as it was drawn.
    drawn: Sketch,
    /// With all that was chosen so far, solved.
    pub now: Sketch,
    pub state: State,
    pub limits: Limits,
    steps: Vec<Step>,
    /// Rules that are not tried any more.
    barred: Vec<Rule>,
    /// So many rules may still be found that need a search for a place on a curve.
    contacts: usize,
    /// How far two places may lie apart that shall be one.
    near: f64,
    /// How many directions are held firmly.
    firm: usize,
    /// Whether a rule may also hold something loosely.
    is_lenient: bool,
}

impl Trial {
    pub fn new(sketch: &Sketch, limits: Limits, barred: Vec<Rule>, contacts: usize) -> Result<Trial> {
        let mut now = sketch.clone();
        let state = now.solve()?;
        let (near, firm) = (limits.place, now.firmly_held()?);
        let drawn = sketch.clone();
        Ok(Trial { drawn, now, state, limits, steps: Vec::new(), barred, contacts, near, firm, is_lenient: false })
    }

    /// From now on a rule may hold something loosely, because firm ones were not enough.
    pub fn be_lenient(&mut self) {
        self.is_lenient = true;
    }

    /// How far two places may lie apart that shall be one.
    pub fn reach(&self) -> f64 {
        self.near
    }

    /// Looks farther than at first, when what was found shows that the hand missed by more, and tells whether it does: two
    /// places may lie apart by twice the longest way that something moved so far, and by twice the limit at most. Without
    /// anything found it looks as far as the limit allows.
    pub fn look_farther(&mut self) -> bool {
        let limit = 2.0 * self.limits.place;
        let missed = 2.0 * moved(&self.drawn, &self.now);
        let near = if self.steps.is_empty() { limit } else { missed.min(limit) };
        let is_farther = near > self.near;
        self.near = self.near.max(near);
        is_farther
    }

    pub fn is_done(&self) -> bool {
        self.state.free == 0
    }

    /// Adds a constraint if everything still goes together, and tells whether it did.
    pub fn constrain(&mut self, constraint: Constraint, why: impl Into<String>) -> bool {
        self.add(Rule::Constraint(constraint), why)
    }

    /// Adds a dimension with the first of some values with which everything goes together, and tells whether one did.
    pub fn dimension(&mut self, size: Size, values: &[f64], unit: Unit) -> bool {
        let Ok(measured) = self.now.measure(&size) else { return false };
        // Whether it holds anything does not depend on its value
        let mut with = self.now.clone();
        with.dimension(size, measured);
        if !with.state().is_ok_and(|state| self.is_better(&state) && state.free < self.state.free) {
            return false;
        }
        for &value in values {
            let why = match unit {
                Unit::Length => format!("it measures {measured:.4} mm"),
                Unit::Angle => format!("it measures {:.4} degrees", measured.to_degrees()),
            };
            if self.add(Rule::Dimension(Dimension { size, value, driving: true }), why) {
                return true;
            }
        }
        false
    }

    /// Whether nothing is said twice that was not before.
    fn is_better(&self, state: &State) -> bool {
        state.free <= self.state.free && state.repeated == self.state.repeated
    }

    /// Whether a rule holds something to a place on a spline or an ellipse that no point marks.
    fn searches(&self, rule: &Rule) -> bool {
        let is_free = |curve: usize| {
            let shape = &self.now.curves[curve].shape;
            !matches!(shape, Shape::Line { .. } | Shape::Circle { .. } | Shape::Arc { .. })
        };
        match rule {
            Rule::Constraint(Constraint::Coincident(_, Entity::Curve(curve))) => is_free(*curve),
            Rule::Constraint(Constraint::Tangent(one, two)) => {
                (is_free(*one) || is_free(*two)) && shared(&self.now, *one, *two).is_none()
            }
            _ => false,
        }
    }

    fn add(&mut self, rule: Rule, why: impl Into<String>) -> bool {
        let searches = usize::from(self.searches(&rule));
        if self.barred.contains(&rule) || searches > self.contacts {
            return false;
        }
        let mut next = self.now.clone();
        put(&mut next, &rule);
        // Most rules that fail say something twice, and that shows without solving
        if !next.state().is_ok_and(|state| self.is_better(&state)) {
            return false;
        }
        let Ok(state) = next.solve() else { return false };
        if !self.is_better(&state) || !state.vanished.is_empty() || !self.keeps(&next) {
            return false;
        }
        // Close to where a rule holds, it may seem to say something that it does not say there
        let Ok(firm) = next.firmly_held() else { return false };
        if !self.is_lenient && firm < self.firm + self.state.free - state.free {
            return false;
        }
        (self.now, self.state, self.firm) = (next, state, firm);
        self.contacts -= searches;
        self.steps.push(Step { rule, why: why.into() });
        true
    }

    /// Whether a sketch keeps to the limits.
    fn keeps(&self, sketch: &Sketch) -> bool {
        moved(&self.drawn, sketch) <= self.limits.place + ROUNDING
            && turned(&self.drawn, sketch) <= self.limits.angle + ROUNDING
    }

    /// Solves all steps at once from the drawn places, as a program does that takes over the proposal. None when that
    /// leads to another sketch.
    pub fn finished(&self) -> Result<Option<Proposal>> {
        let mut sketch = self.drawn.clone();
        self.steps.iter().for_each(|step| put(&mut sketch, &step.rule));
        let Ok(state) = sketch.solve() else { return Ok(None) };
        if state.free > 0 || !self.is_better(&state) || !self.keeps(&sketch) || moved(&self.now, &sketch) > SAME {
            return Ok(None);
        }
        let moved = moved(&self.drawn, &sketch);
        Ok(Some(Proposal { steps: self.steps.clone(), state, sketch, moved }))
    }

    /// The barred rules and the first one with which the steps so far, solved at once, lead to another sketch than one by
    /// one.
    pub fn with_the_one_astray(mut self) -> Result<Vec<Rule>> {
        let mut one_by_one = self.drawn.clone();
        one_by_one.solve()?;
        let mut rules = self.drawn.clone();
        for step in &self.steps {
            put(&mut one_by_one, &step.rule);
            one_by_one.solve()?;
            put(&mut rules, &step.rule);
            let mut at_once = rules.clone();
            // While something is free the two may differ a little
            if at_once.solve().is_err()
                || !self.keeps(&at_once)
                || moved(&one_by_one, &at_once) > self.limits.place / 2.0
            {
                self.barred.push(step.rule.clone());
                return Ok(self.barred);
            }
        }
        let last = self.steps.iter().rev().find(|step| matches!(step.rule, Rule::Constraint(_)));
        self.barred.extend(last.or(self.steps.last()).map(|step| step.rule.clone()));
        Ok(self.barred)
    }
}

/// Adds a rule or a size to a sketch.
fn put(sketch: &mut Sketch, rule: &Rule) {
    match rule {
        Rule::Constraint(constraint) => sketch.constraints.push(constraint.clone()),
        Rule::Dimension(dimension) => sketch.dimensions.push(*dimension),
    }
}

/// What the number of a dimension means.
#[derive(Clone, Copy)]
pub enum Unit {
    Length,
    Angle,
}

/// The longest way of a point, or the largest change of a radius, from one sketch to another with the same curves.
fn moved(from: &Sketch, to: &Sketch) -> f64 {
    let way = |(a, b): (Vec2, Vec2)| (b - a).length();
    let points = from.points.iter().map(|p| p.at).zip(to.points.iter().map(|p| p.at)).map(way);
    let sizes = from.curves.iter().zip(&to.curves).map(|(a, b)| match (&a.shape, &b.shape) {
        (Shape::Circle { radius: a, .. }, Shape::Circle { radius: b, .. }) => (a - b).abs(),
        (Shape::Ellipse { first: a, second: b, .. }, Shape::Ellipse { first: c, second: d, .. }) => {
            (a - c).abs().max((b - d).abs())
        }
        _ => 0.0,
    });
    points.chain(sizes).fold(0.0, f64::max)
}

/// The largest turn of a line, of an ellipse or of a given direction of a spline from one sketch to another. A direction
/// that was not given is none.
fn turned(from: &Sketch, to: &Sketch) -> f64 {
    let apart = |a: f64, b: f64| (a - b - ((a - b) / TAU).round() * TAU).abs();
    let turn = |(a, b): (&Shape, &Shape)| match (a, b) {
        (Shape::Line { start, end }, Shape::Line { .. }) => {
            let way = |sketch: &Sketch| {
                let way = sketch.points[*end].at - sketch.points[*start].at;
                way.y.atan2(way.x)
            };
            apart(way(from), way(to))
        }
        (Shape::Ellipse { direction: a, .. }, Shape::Ellipse { direction: b, .. }) => {
            let turn = apart(*a, *b);
            turn.min(PI - turn)
        }
        (Shape::Fitted { start: a, end: b, .. }, Shape::Fitted { start: c, end: d, .. }) => {
            let one = |a: &Option<f64>, b: &Option<f64>| a.zip(*b).map_or(0.0, |(a, b)| apart(a, b));
            one(a, c).max(one(b, d))
        }
        _ => 0.0,
    };
    let curves = from.curves.iter().zip(&to.curves).map(|(a, b)| (&a.shape, &b.shape));
    curves.map(turn).fold(0.0, f64::max)
}
