// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies in rows and around a centre.

use std::f64::consts::TAU;

use num::Vec2;

use super::equations::{Heading, Slot, Term};
use super::relations::equal;
use super::sketch::{CurveId, Entity, PointId, Shape};
use super::system::{Reason, System, Terms};

/// A thing with its copies; `None` for one that is left out.
type Set = Vec<Option<Entity>>;

impl System<'_> {
    /// Where a thing of a pattern is, to guess the step from.
    fn mark(&self, entity: Entity) -> Option<Vec2> {
        let point = match entity {
            Entity::Point(point) => point,
            Entity::Curve(curve) => *self.sketch.curves.get(curve)?.shape.points().first()?,
        };
        self.sketch.points.get(point).map(|point| point.at)
    }

    /// The step of a row in the sketch as it is: the mean of all.
    pub fn first_step(&self, sets: &[Set]) -> Vec2 {
        let (mut sum, mut count) = (Vec2::new(0.0, 0.0), 0.0);
        for set in sets {
            let Some(first) = set.first().copied().flatten().and_then(|entity| self.mark(entity)) else { continue };
            for (i, copy) in set.iter().enumerate().skip(1) {
                if let Some(at) = copy.and_then(|entity| self.mark(entity)) {
                    sum = sum + (at - first) * (1.0 / i as f64);
                    count += 1.0;
                }
            }
        }
        if count > 0.0 { sum * (1.0 / count) } else { sum }
    }

    /// The step of a ring in the sketch as it is, and how far the first things are from the centre.
    pub fn first_turn(&self, centre: PointId, sets: &[Set]) -> (f64, f64) {
        let Some(centre) = self.sketch.points.get(centre).map(|point| point.at) else { return (0.0, 1.0) };
        let mut step: Option<f64> = None;
        let (mut sum, mut count, mut radius) = (0.0, 0.0, 0.0f64);
        for set in sets {
            let out = |entity: Option<Entity>| Some(self.mark(entity?)? - centre).filter(|out| out.length() > 0.0);
            let Some(first) = set.first().and_then(|&entity| out(entity)) else { continue };
            radius = radius.max(first.length());
            for (i, copy) in set.iter().enumerate().skip(1) {
                let Some(out) = out(*copy) else { continue };
                let turn = first.cross(out).atan2(first.dot(out));
                let times = i as f64;
                // A later copy may have gone around already.
                let near = step.map_or(0.0, |step| ((step * times - turn) / TAU).round());
                let found = (turn + near * TAU) / times;
                step = step.or(Some(found));
                sum += found;
                count += 1.0;
            }
        }
        (if count > 0.0 { sum / count } else { 0.0 }, if radius > 0.0 { radius } else { 1.0 })
    }

    /// Calls `place` for each pair of points of a thing and its copy, and adds that sizes are the same and directions
    /// turned by `times` steps.
    fn copies(
        &mut self,
        set: &Set,
        turn: Option<Slot>,
        place: &dyn Fn(Slot, Slot, f64) -> Vec<Terms>,
    ) -> Result<Vec<Terms>, Reason> {
        let Some(Some(first)) = set.first().copied() else {
            return Err("the first thing of each set cannot be left out".into());
        };
        let mut rows = Vec::new();
        for (i, copy) in set.iter().enumerate().skip(1) {
            let Some(copy) = *copy else { continue };
            let times = i as f64;
            match (first, copy) {
                (Entity::Point(a), Entity::Point(b)) => rows.extend(place(self.point(a)?, self.point(b)?, times)),
                (Entity::Curve(a), Entity::Curve(b)) => {
                    rows.extend(self.copied(a, b, turn, times)?);
                    let (points, others) = match self.shape(a)? {
                        Shape::Fitted { .. } | Shape::Control { .. } => self.alike(a, b)?,
                        shape => (shape.points(), self.shape(b)?.points()),
                    };
                    for (one, two) in points.into_iter().zip(others) {
                        // An arc is fixed by its centre and its ends; a point that is shared needs nothing.
                        if one != two || turn.is_none() {
                            rows.extend(place(self.point(one)?, self.point(two)?, times));
                        }
                    }
                }
                _ => return Err("a copy has to be of the same kind".into()),
            }
        }
        Ok(rows)
    }

    /// What a curve and its copy have in common besides their points.
    fn copied(&mut self, a: CurveId, b: CurveId, turn: Option<Slot>, times: f64) -> Result<Vec<Terms>, Reason> {
        let turned = |system: &System, from: Slot, to: Slot, size: f64| -> Terms {
            let mut terms = vec![(size, Term::Slot(to)), (-size, Term::Slot(from))];
            terms.extend(turn.map(|step| (-size * times, Term::Slot(step))));
            // Angles that differ by whole turns are the same.
            let whole = (system.sum(&terms) / size / TAU).round();
            if whole != 0.0 {
                let less = whole * TAU;
                return vec![(
                    size,
                    match turn {
                        Some(step) => Term::Swept { from, to, step, times, less },
                        None => Term::Swept { from, to, step: from, times: 0.0, less },
                    },
                )];
            }
            terms
        };
        match (self.shape(a)?, self.shape(b)?) {
            (Shape::Line { .. }, Shape::Line { .. }) | (Shape::Arc { .. }, Shape::Arc { .. }) => Ok(Vec::new()),
            (Shape::Circle { .. }, Shape::Circle { .. }) => self.equal(a, b),
            (Shape::Ellipse { ends: one, .. }, Shape::Ellipse { ends: two, .. }) if one.is_some() == two.is_some() => {
                let (from, to) = (self.sizes[a], self.sizes[b]);
                let mut rows = self.equal(a, b)?;
                rows.push(turned(self, from, to, self.start[from + 1]));
                Ok(rows)
            }
            (Shape::Fitted { .. } | Shape::Control { .. }, Shape::Fitted { .. } | Shape::Control { .. }) => {
                self.alike(a, b)?;
                if !self.has_handles(a)? {
                    return Ok(Vec::new());
                }
                let (from, to, size) = (self.sizes[a], self.sizes[b], self.extent(a)?.max(1e-3));
                Ok((0..2).map(|end| turned(self, from + end, to + end, size)).collect())
            }
            _ => Err("a copy has to be of the same kind".into()),
        }
    }

    pub fn row(&mut self, own: usize, along: Option<CurveId>, sets: &[Set]) -> Result<Vec<Terms>, Reason> {
        let Some(step) = self.offsets[own] else { return Err("it has no step".into()) };
        let place = |from: Slot, to: Slot, times: f64| -> Vec<Terms> {
            (0..2)
                .map(|i| {
                    let mut terms = equal(Term::Slot(to + i), Term::Slot(from + i));
                    terms.push((-times, Term::Slot(step + i)));
                    terms
                })
                .collect()
        };
        let mut rows = Vec::new();
        for set in sets {
            rows.extend(self.copies(set, None, &place)?);
        }
        if rows.is_empty() {
            return Err("it has no copies".into());
        }
        if let Some(line) = along {
            let line = self.line(line)?;
            rows.push(self.sine(Heading::Way(step), Heading::Leg(line.0, line.1)));
        }
        Ok(rows)
    }

    pub fn ring(&mut self, own: usize, centre: PointId, sets: &[Set]) -> Result<Vec<Terms>, Reason> {
        let Some(step) = self.offsets[own] else { return Err("it has no step".into()) };
        let centre = self.point(centre)?;
        let place = |from: Slot, to: Slot, times: f64| -> Vec<Terms> {
            (0..2).map(|own| vec![(1.0, Term::Swung { centre, from, to, step, times, own })]).collect()
        };
        let mut rows = Vec::new();
        for set in sets {
            rows.extend(self.copies(set, Some(step), &place)?);
        }
        if rows.is_empty() {
            return Err("it has no copies".into());
        }
        Ok(rows)
    }
}
