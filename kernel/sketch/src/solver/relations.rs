// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the constraints and dimensions say, as terms that have to add up to a value.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::equations::{Heading, Leg, Oval, Slot, Spot, Term};
use super::sketch::{Constraint, CurveId, Entity, Shape};
use super::system::{Reason, Row, System, Terms, slot};

/// One term that has to be `value`.
pub fn single(term: Term) -> Terms {
    vec![(1.0, term)]
}

/// Two numbers of the same kind that have to be equal.
pub fn equal(one: Term, two: Term) -> Terms {
    vec![(1.0, one), (-1.0, two)]
}

/// `copy - centre` is `original - centre`, turned by an angle.
fn turned(centre: Slot, original: Slot, copy: Slot, angle: f64) -> [Terms; 2] {
    let (c, s) = (angle.cos(), angle.sin());
    let row = |own: Slot, same: f64, other: f64| {
        vec![
            (1.0, Term::Slot(copy + own)),
            (-1.0, Term::Slot(centre + own)),
            (-same, Term::Slot(original + own)),
            (same, Term::Slot(centre + own)),
            (-other, Term::Slot(original + 1 - own)),
            (other, Term::Slot(centre + 1 - own)),
        ]
    };
    [row(0, c, -s), row(1, c, s)]
}

impl System<'_> {
    pub fn constraint(&mut self, own: usize, constraint: &Constraint) -> Result<Vec<Row>, Reason> {
        let mut rows: Vec<Terms> = Vec::new();
        match constraint {
            Constraint::Coincident(point, Entity::Point(other)) => {
                rows.extend(self.coincident(self.point(*point)?, self.point(*other)?));
            }
            Constraint::Coincident(own_point, Entity::Curve(curve)) => {
                let (own_point, point) = (*own_point, self.point(*own_point)?);
                match self.shape(*curve)? {
                    Shape::Line { .. } => rows.push(single(Term::Beside(self.line(*curve)?, Spot::Point(point)))),
                    Shape::Circle { .. } | Shape::Arc { .. } => {
                        let (centre, radius) = self.round(*curve)?;
                        rows.push(equal(Term::Span(centre, point), radius.term()));
                    }
                    Shape::Ellipse { first, second, .. } => {
                        let size = first.min(*second);
                        let within = vec![(size, Term::Within(point, self.oval(*curve)?))];
                        return Ok(vec![Row { terms: within, value: size, foot: None }]);
                    }
                    _ => {
                        let seat = self.on.iter().find(|(own, other, _)| (*own, *other) == (own_point, *curve));
                        let Some(&(_, _, spot)) = seat else {
                            return Err("it finds no place on the curve".into());
                        };
                        rows.extend(self.coincident(point, spot));
                    }
                }
            }
            Constraint::Place(point, at) => {
                let point = self.point(*point)?;
                if !(at.x.is_finite() && at.y.is_finite()) {
                    return Err("its place is not a number".into());
                }
                let held = |slot: Slot, value: f64| Row { terms: single(Term::Slot(slot)), value, foot: None };
                return Ok(vec![held(point, at.x), held(point + 1, at.y)]);
            }
            Constraint::Horizontal(oval) if !self.is_line(*oval) => {
                rows.push(self.sine(self.axis(*oval)?, Heading::Fixed(0.0)));
            }
            Constraint::Vertical(oval) if !self.is_line(*oval) => {
                rows.push(self.sine(self.axis(*oval)?, Heading::Fixed(FRAC_PI_2)));
            }
            Constraint::Horizontal(line) => {
                let (a, b) = self.line(*line)?;
                rows.push(equal(Term::Slot(b + 1), Term::Slot(a + 1)));
            }
            Constraint::Vertical(line) => {
                let (a, b) = self.line(*line)?;
                rows.push(equal(Term::Slot(b), Term::Slot(a)));
            }
            Constraint::HorizontalPoints(a, b) => {
                rows.push(equal(Term::Slot(self.point(*b)? + 1), Term::Slot(self.point(*a)? + 1)));
            }
            Constraint::VerticalPoints(a, b) => {
                rows.push(equal(Term::Slot(self.point(*b)?), Term::Slot(self.point(*a)?)));
            }
            Constraint::Parallel(one, two) => rows.push(self.sine(self.axis(*one)?, self.axis(*two)?)),
            Constraint::Perpendicular(one, two) => rows.extend(self.perpendicular(*one, *two)?),
            Constraint::Collinear(one, two) => {
                let (a, b) = (self.line(*one)?, self.line(*two)?);
                if self.meeting(*one, *two)?.is_none() {
                    rows.push(single(Term::Beside(a, Spot::Middle(b.0, b.1))));
                }
                rows.push(self.parallel(a, b));
            }
            Constraint::Concentric(one, two) => rows.extend(self.coincident(self.centre(*one)?, self.centre(*two)?)),
            Constraint::MidPoint(point, curve) => rows.extend(self.middle(self.point(*point)?, *curve)?),
            Constraint::Equal(one, two) => rows.extend(self.equal(*one, *two)?),
            Constraint::SameLength(one, two) => {
                let (mut terms, other) = (self.length(*one)?, self.length(*two)?);
                terms.extend(other.iter().map(|&(factor, term)| (-factor, term)));
                rows.push(terms);
            }
            Constraint::Tangent(one, two) => rows.extend(self.tangent(*one, *two)?),
            Constraint::Smooth(one, two) => {
                rows.extend(self.tangent(*one, *two)?);
                rows.push(self.equally_bent(*one, *two)?);
            }
            Constraint::Symmetric(one, two, axis) => rows.extend(self.symmetric(*one, *two, self.line(*axis)?)?),
            Constraint::Polygon { centre, corners } => {
                if corners.len() < 3 {
                    return Err("a polygon needs three corners".into());
                }
                let centre = self.point(*centre)?;
                let corners =
                    corners.iter().map(|&corner| self.point(corner)).collect::<Result<Vec<Slot>, Reason>>()?;
                let around: Terms = (1..corners.len() - 1)
                    .map(|i| (1.0, Term::Beside((corners[0], corners[i]), Spot::Point(corners[i + 1]))))
                    .collect();
                let step = self.side(&around) * TAU / corners.len() as f64;
                for i in 1..corners.len() {
                    rows.extend(turned(centre, corners[i - 1], corners[i], step));
                }
            }
            Constraint::Offset(pairs) => {
                let Some(distance) = self.offsets[own] else {
                    return Err("it has no curves".into());
                };
                for &(one, two) in pairs {
                    if [one, two].iter().any(|&curve| !self.is_line(curve) && !self.is_round(curve)) {
                        return Err(
                            "the offset of an ellipse or a spline is no such curve: `Aside` holds points beside it"
                                .into(),
                        );
                    }
                    let beside = self.beside(one, two)?;
                    let side = self.side(&beside);
                    let mut row: Terms = beside.iter().map(|&(factor, term)| (side * factor, term)).collect();
                    row.push((-1.0, Term::Slot(distance)));
                    rows.push(row);
                    if self.is_line(one) {
                        rows.push(self.parallel(self.line(one)?, self.line(two)?));
                    } else {
                        rows.extend(self.coincident(self.centre(one)?, self.centre(two)?));
                    }
                }
            }
            Constraint::Turned { centre, angle, copies } => {
                let centre = self.point(*centre)?;
                if !angle.is_finite() {
                    return Err("its angle is not a number".into());
                }
                for &(one, two) in copies {
                    rows.extend(turned(centre, self.point(one)?, self.point(two)?, *angle));
                }
            }
            Constraint::Shifted { by, copies } => {
                if !(by.x.is_finite() && by.y.is_finite()) {
                    return Err("its shift is not a number".into());
                }
                let mut shifted = Vec::new();
                for &(one, two) in copies {
                    let (one, two) = (self.point(one)?, self.point(two)?);
                    for (own, value) in [by.x, by.y].into_iter().enumerate() {
                        let terms = equal(Term::Slot(two + own), Term::Slot(one + own));
                        shifted.push(Row { terms, value, foot: None });
                    }
                }
                return Ok(shifted);
            }
            Constraint::Aside { curve, points } => return self.aside(own, *curve, points),
            Constraint::Row { along, sets } => rows = self.row(own, *along, sets)?,
            Constraint::Ring { centre, sets } => rows = self.ring(own, *centre, sets)?,
        }
        Ok(rows.into_iter().map(Row::from).collect())
    }

    pub fn coincident(&self, a: Slot, b: Slot) -> [Terms; 2] {
        [equal(Term::Slot(b), Term::Slot(a)), equal(Term::Slot(b + 1), Term::Slot(a + 1))]
    }

    fn centre(&self, curve: CurveId) -> Result<Slot, Reason> {
        match self.shape(curve)? {
            Shape::Ellipse { centre, .. } => Ok(slot(*centre)),
            _ => Ok(self.round(curve)?.0),
        }
    }

    pub fn parallel(&self, one: Leg, two: Leg) -> Terms {
        self.sine(Heading::Leg(one.0, one.1), Heading::Leg(two.0, two.1))
    }

    /// Terms whose factor turns a sine or an angle into millimetres at the size that the sketch has.
    pub fn turned_by(&self, one: Heading, two: Heading, term: Term) -> Terms {
        let length = |heading: Heading| match heading {
            Heading::Leg(a, b) | Heading::Around(a, b) | Heading::Oval(Oval { centre: a, .. }, b) => {
                self.sum(&single(Term::Span(a, b)))
            }
            _ => 0.0,
        };
        let (one, two) = (length(one), length(two));
        let shorter = if one > 0.0 && two > 0.0 { one.min(two) } else { one.max(two) };
        vec![(if shorter > 0.0 { shorter } else { 1.0 }, term)]
    }

    pub fn sine(&self, one: Heading, two: Heading) -> Terms {
        self.turned_by(one, two, Term::Sine(one, two))
    }

    pub fn cosine(&self, one: Heading, two: Heading) -> Terms {
        self.turned_by(one, two, Term::Cosine(one, two))
    }

    /// 1 or -1: the side on which the terms are in the sketch as it is.
    pub fn side(&self, terms: &Terms) -> f64 {
        if self.sum(terms) < 0.0 { -1.0 } else { 1.0 }
    }
}
