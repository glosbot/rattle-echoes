// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What dimensions measure, as terms, and what they say.

use std::f64::consts::{PI, TAU};

use super::contact::{Goal, Other};
use super::equations::{Heading, Slot, Spot, Term};
use super::relations::{equal, single};
use super::sketch::{Along, Constraint, CurveId, Entity, PointId, Shape, Size};
use super::system::{Reason, Row, System, Terms, missing, slot};
use super::track::way;

fn sign(far: bool) -> f64 {
    if far { 1.0 } else { -1.0 }
}

/// The far end of a curve that the solver follows by its place: a slot and the parameter there.
type Feet = Vec<(Slot, Slot)>;

impl System<'_> {
    /// How far a curve lies beside another one: parallel lines, or circles and arcs around the same centre.
    pub fn beside(&self, one: CurveId, two: CurveId) -> Result<Terms, Reason> {
        if self.is_line(one) {
            let (a, b) = (self.line(one)?, self.line(two)?);
            return Ok(single(Term::Beside(a, Spot::Middle(b.0, b.1))));
        }
        Ok(single(Term::Between(self.round(two)?.1, self.round(one)?.1)))
    }

    /// What a dimension measures, but for the sign, in the first row. More rows say that a way ends where it is
    /// shortest.
    pub fn size(&mut self, size: &Size) -> Result<Vec<Row>, Reason> {
        let terms = match *size {
            Size::Distance { from, to, along } => {
                let (from, to) = (self.point(from)?, self.point(to)?);
                match along {
                    Along::Aligned => single(Term::Span(from, to)),
                    Along::Horizontal => equal(Term::Slot(to), Term::Slot(from)),
                    Along::Vertical => equal(Term::Slot(to + 1), Term::Slot(from + 1)),
                    Along::Direction(angle) if !angle.is_finite() => return Err("its direction is not a number".into()),
                    Along::Direction(angle) => single(Term::Forward(Heading::Fixed(angle), from, to)),
                    Along::Line(line) => single(Term::Ahead(self.line(line)?, from, to)),
                }
            }
            Size::Offset { line, to } => vec![(1.0, self.away(line, to)?)],
            Size::Angle { .. } | Size::Slope(_) | Size::AngleAt { .. } => {
                let (one, two, less) = self.legs(size)?;
                single(Term::Turn(one, two, less))
            }
            Size::Sweep(curve) => {
                let (centre, start, end) = self.arc(curve)?;
                single(Term::Sweep(centre, start, end))
            }
            Size::Length(curve) => self.length(curve)?,
            Size::Radius(curve) => single(self.round(curve)?.1.term()),
            Size::Diameter(curve) => vec![(2.0, self.round(curve)?.1.term())],
            Size::FirstRadius(curve) => single(Term::Slot(self.oval(curve)?.sizes + 1)),
            Size::SecondRadius(curve) => single(Term::Slot(self.oval(curve)?.sizes + 2)),
            Size::Gap(one, two) => equal(self.round(two)?.1.term(), self.round(one)?.1.term()),
            Size::Reach { from, from_far, to, far } => return self.reach(from, from_far, to, far),
            Size::AcrossAxis { axis, to } => vec![(2.0, self.away(axis, to)?)],
            Size::OffsetOf(constraint) => match (self.sketch.constraints.get(constraint), self.offsets.get(constraint))
            {
                (Some(Constraint::Offset(_)), Some(&Some(distance))) => single(Term::Slot(distance)),
                (Some(Constraint::Aside { curve, points }), _) => {
                    let first = *points.first().ok_or("it has no points")?;
                    return self.way_to(Entity::Point(first), *curve);
                }
                _ => return Err("it refers to something that is not an offset".into()),
            },
            Size::StepOf(constraint) => vec![(1.0, self.step(constraint)?.0)],
            Size::SpanOf(constraint) => {
                let (term, count) = self.step(constraint)?;
                vec![(count as f64 - 1.0, term)]
            }
        };
        Ok(vec![terms.into()])
    }

    /// The step of a pattern, and how many copies its longest set has with the first.
    fn step(&self, constraint: usize) -> Result<(Term, usize), Reason> {
        let count = |sets: &[Vec<Option<Entity>>]| sets.iter().map(Vec::len).max().unwrap_or(0);
        match (self.sketch.constraints.get(constraint), self.offsets.get(constraint)) {
            (Some(Constraint::Row { sets, .. }), Some(&Some(step))) => Ok((Term::Long(step), count(sets))),
            (Some(Constraint::Ring { sets, .. }), Some(&Some(step))) => Ok((Term::Slot(step), count(sets))),
            _ => Err("it refers to something that is no row and no ring of copies".into()),
        }
    }

    fn arc(&self, curve: CurveId) -> Result<(Slot, Slot, Slot), Reason> {
        match *self.shape(curve)? {
            Shape::Arc { centre, start, end } => Ok((slot(centre), slot(start), slot(end))),
            _ => Err("it needs an arc here".into()),
        }
    }

    fn away(&self, line: CurveId, to: Entity) -> Result<Term, Reason> {
        let line = self.line(line)?;
        Ok(match to {
            Entity::Point(point) => Term::Beside(line, Spot::Point(self.point(point)?)),
            Entity::Curve(other) => {
                let (a, b) = self.line(other)?;
                Term::Beside(line, Spot::Middle(a, b))
            }
        })
    }

    /// The directions between which an angle lies, and by how much the second one is turned before.
    fn legs(&self, size: &Size) -> Result<(Heading, Heading, f64), Reason> {
        match *size {
            Size::Angle { one, two, turned } => Ok(match (self.axis(one)?, self.axis(two)?) {
                (one, Heading::Leg(a, b)) if turned => (one, Heading::Leg(b, a), 0.0),
                (one, two) => (one, two, if turned { PI } else { 0.0 }),
            }),
            Size::Slope(curve) => Ok((Heading::Fixed(0.0), self.axis(curve)?, 0.0)),
            Size::AngleAt { corner, from, to } => {
                let (corner, from, to) = (self.point(corner)?, self.point(from)?, self.point(to)?);
                Ok((Heading::Leg(corner, from), Heading::Leg(corner, to), 0.0))
            }
            _ => Err("it is no angle".into()),
        }
    }

    /// The shortest way from a point to a curve: its length, and that it ends in a foot. It is positive as the sketch is.
    pub fn way_to(&mut self, from: Entity, to: CurveId) -> Result<Vec<Row>, Reason> {
        if self.is_line(to) {
            let term = self.away(to, from)?;
            return Ok(vec![vec![(self.side(&single(term)), term)].into()]);
        }
        let mut rows = self.reach(from, false, to, false)?;
        let side = self.side(&rows[0].terms);
        for term in &mut rows[0].terms {
            term.0 *= side;
        }
        Ok(rows)
    }

    fn reach(&mut self, from: Entity, from_far: bool, to: CurveId, far: bool) -> Result<Vec<Row>, Reason> {
        if let Entity::Curve(one) = from {
            if one == to {
                return Err("a curve has no distance from itself".into());
            }
            // What is simpler comes first.
            let rank = |curve: CurveId| if self.is_line(curve) { 0 } else { 1 + usize::from(!self.is_round(curve)) };
            if rank(one) > rank(to) {
                return self.reach(Entity::Curve(to), far, one, from_far);
            }
        }
        if let Ok((centre, radius)) = self.round(to) {
            let mut terms = match from {
                Entity::Point(point) => single(Term::Span(self.point(point)?, centre)),
                Entity::Curve(line) if self.is_line(line) => {
                    let beside = Term::Beside(self.line(line)?, Spot::Point(centre));
                    vec![(self.side(&single(beside)), beside)]
                }
                Entity::Curve(circle) => {
                    let (other, radius) = self.round(circle)?;
                    vec![(1.0, Term::Span(other, centre)), (sign(from_far), radius.term())]
                }
            };
            terms.push((sign(far), radius.term()));
            return Ok(vec![terms.into()]);
        }
        if self.is_line(to) {
            return Ok(vec![vec![(1.0, self.away(to, from)?)].into()]);
        }
        let (terms, feet, turns): (Terms, Feet, Vec<Terms>) = match from {
            Entity::Point(point) => {
                let point = self.point(point)?;
                let feet = self.contact(&[to], Goal::Foot { far }, Other::Point(point))?;
                let spot = feet[0].0;
                (single(Term::Span(point, spot)), feet, vec![single(Term::Forward(way(spot), point, spot))])
            }
            Entity::Curve(line) if self.is_line(line) => {
                let leg = self.line(line)?;
                let feet = self.contact(&[to], Goal::Foot { far }, Other::Line(leg))?;
                let beside = Term::Beside(leg, Spot::Point(feet[0].0));
                let size = self.sum(&single(Term::Span(leg.0, leg.1))).max(1e-3);
                let along = vec![(size, Term::Sine(way(feet[0].0), Heading::Leg(leg.0, leg.1)))];
                (vec![(self.side(&single(beside)), beside)], feet, vec![along])
            }
            Entity::Curve(round) if self.is_round(round) => {
                let (centre, radius) = self.round(round)?;
                let feet = self.contact(&[to], Goal::Foot { far }, Other::Round(centre, radius))?;
                let spot = feet[0].0;
                let terms = vec![(1.0, Term::Span(centre, spot)), (sign(from_far), radius.term())];
                (terms, feet, vec![single(Term::Forward(way(spot), centre, spot))])
            }
            Entity::Curve(_) if from_far != far => {
                return missing("from the near side of an ellipse or a spline to the far side of another one");
            }
            Entity::Curve(other) => {
                let feet = self.contact(&[other, to], Goal::Foot { far }, Other::Curve)?;
                let (a, b) = (feet[0].0, feet[1].0);
                let turns = [a, b].map(|spot| single(Term::Forward(way(spot), a, b)));
                (single(Term::Span(a, b)), feet, turns.to_vec())
            }
        };
        let mut rows = vec![Row::from(terms)];
        for (terms, (_, parameter)) in turns.into_iter().zip(feet) {
            rows.push(Row { terms, value: 0.0, foot: Some(parameter) });
        }
        Ok(rows)
    }

    pub fn dimension(&mut self, size: &Size, value: f64) -> Result<Vec<Row>, Reason> {
        if !(value >= 0.0 && value.is_finite()) {
            return Err("its value is not a number of at least zero".into());
        }
        let rows = |terms: Vec<Terms>| Ok(terms.into_iter().map(Row::from).collect());
        match *size {
            Size::Radius(_) | Size::Diameter(_) | Size::FirstRadius(_) | Size::SecondRadius(_) if value == 0.0 => {
                return Err("a radius cannot be zero".into());
            }
            Size::Length(_) if value == 0.0 => return Err("a curve cannot be without length".into()),
            Size::Distance { from, to, along: Along::Aligned } if value == 0.0 => {
                return rows(self.coincident(self.point(from)?, self.point(to)?).to_vec());
            }
            // Where nothing is left between them, they touch.
            Size::Reach { from, from_far: false, to, far: false } if value == 0.0 => {
                if !self.is_line(to) && !self.is_round(to)
                    || matches!(from, Entity::Curve(one) if !self.is_line(one) && !self.is_round(one))
                {
                    return match from {
                        Entity::Point(point) => {
                            let at = self.point(point)?;
                            let spot = self.contact(&[to], Goal::On, Other::Point(at))?[0].0;
                            rows(self.coincident(at, spot).to_vec())
                        }
                        Entity::Curve(one) => rows(self.tangent(one, to)?),
                    };
                }
            }
            Size::Angle { .. } | Size::Slope(_) | Size::AngleAt { .. } => {
                if value > PI {
                    return Err("an angle between two directions is at most half a turn".into());
                }
                let (one, two, less) = self.legs(size)?;
                let side = self.side(&single(Term::Turn(one, two, less)));
                return rows(vec![self.turned_by(one, two, Term::Turn(one, two, less + side * value))]);
            }
            Size::Sweep(curve) => {
                if !(value > 0.0 && value < TAU) {
                    return Err("an arc covers more than nothing and less than a whole turn".into());
                }
                let (centre, start, end) = self.arc(curve)?;
                let (one, two) = (Heading::Around(centre, start), Heading::Around(centre, end));
                return rows(vec![self.turned_by(one, two, Term::Turn(one, two, value))]);
            }
            _ => {}
        }
        let mut rows = self.size(size)?;
        let side = self.side(&rows[0].terms);
        rows[0].value = side * value;
        if let Size::StepOf(constraint) | Size::SpanOf(constraint) = *size
            && let Some(Constraint::Ring { .. }) = self.sketch.constraints.get(constraint)
            && let Some(&Some(step)) = self.offsets.get(constraint)
        {
            // An angle counts as the way at the first copy.
            let radius = 1.0 / self.weights[step];
            rows[0].terms[0].0 *= radius;
            rows[0].value *= radius;
        }
        Ok(rows)
    }

    pub fn aside(&mut self, own: usize, curve: CurveId, points: &[PointId]) -> Result<Vec<Row>, Reason> {
        let Some(distance) = self.offsets[own] else {
            return Err("it has no distance".into());
        };
        if points.is_empty() {
            return Err("it has no points".into());
        }
        let mut all = Vec::new();
        let mut sum = 0.0;
        for &point in points {
            let mut rows = self.way_to(Entity::Point(point), curve)?;
            sum += self.sum(&rows[0].terms);
            rows[0].terms.push((-1.0, Term::Slot(distance)));
            all.extend(rows);
        }
        self.start[distance] = sum / points.len() as f64;
        Ok(all)
    }
}
