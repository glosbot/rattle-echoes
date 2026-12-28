// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turns a sketch into numbers and equations between them.

use std::f64::consts::{FRAC_PI_2, PI};

use super::contact::{Contact, Goal, Other};
use super::equations::{Equation, Heading, Oval, Slot, Space, Term};
use super::relations::{equal, single};
use super::sketch::{Constraint, CurveId, Entity, PointId, Shape, Size, Sketch};
use super::track::{Known, View};
use super::{Link, Trouble};
use num::Fault;

/// Why a constraint or a dimension cannot be used.
#[derive(Clone, Copy)]
pub struct Reason {
    /// As in `Trouble::Unsuitable`.
    pub fault: Fault,
    /// The end of a sentence.
    pub text: &'static str,
}

/// It does not go with what it refers to.
impl From<&'static str> for Reason {
    fn from(text: &'static str) -> Reason {
        Reason { fault: Fault::Refused, text }
    }
}

/// It makes sense, but this solver cannot do it.
pub fn missing<T>(text: &'static str) -> Result<T, Reason> {
    Err(Reason { fault: Fault::Missing, text })
}

/// It refers to nothing.
pub fn broken<T>(text: &'static str) -> Result<T, Reason> {
    Err(Reason { fault: Fault::Broken, text })
}

fn unsuitable(link: Link) -> impl Fn(Reason) -> Trouble {
    move |Reason { fault, text }| Trouble::Unsuitable { link, fault, why: text }
}

pub type Terms = Vec<(f64, Term)>;

/// An equation that a constraint or a dimension asks for.
pub struct Row {
    pub terms: Terms,
    pub value: f64,
    /// As in `Equation::foot`.
    pub foot: Option<Slot>,
}

impl From<Terms> for Row {
    fn from(terms: Terms) -> Row {
        Row { terms, value: 0.0, foot: None }
    }
}

pub struct System<'a> {
    pub sketch: &'a Sketch,
    /// First x and y of all points, then the sizes of the curves, then the distances of the offsets.
    pub start: Vec<f64>,
    pub free: Vec<bool>,
    /// How far a number goes per millimetre that the geometry moves: less than 1 for angles.
    pub weights: Vec<f64>,
    /// Numbers that nobody placed. They follow the others and must not hold them back.
    pub follower: Vec<bool>,
    /// The radii.
    pub positive: Vec<Slot>,
    /// The first size of each curve, and the end of the last one.
    pub sizes: Vec<Slot>,
    /// For each constraint, the number that it holds besides the points: the distance of an offset, the step of a row (its
    /// x, y follows) or of a ring.
    pub offsets: Vec<Option<Slot>>,
    /// Points that coincide by constraint have the same number here.
    pub same: Vec<PointId>,
    pub equations: Vec<Equation>,
    /// Curves that are followed by a parameter, and for each curve of the sketch its place among them.
    pub known: Known,
    pub tracked: Vec<Option<usize>>,
    /// Places on curves that constraints look for.
    pub contacts: Vec<Contact>,
    /// Points that lie on a spline by constraint, with the curve and the place there.
    pub on: Vec<(PointId, CurveId, Slot)>,
}

pub fn slot(point: PointId) -> Slot {
    2 * point
}

impl<'a> System<'a> {
    /// Checks that the sketch makes sense and writes down its numbers; the equations follow in `write`.
    pub fn new(sketch: &'a Sketch) -> Result<System<'a>, Trouble> {
        let mut system = System {
            sketch,
            start: Vec::new(),
            free: Vec::new(),
            weights: Vec::new(),
            follower: Vec::new(),
            positive: Vec::new(),
            sizes: Vec::new(),
            offsets: Vec::new(),
            same: (0..sketch.points.len()).collect(),
            equations: Vec::new(),
            known: Known::default(),
            tracked: vec![None; sketch.curves.len()],
            contacts: Vec::new(),
            on: Vec::new(),
        };
        for (id, point) in sketch.points.iter().enumerate() {
            if !(point.at.x.is_finite() && point.at.y.is_finite()) {
                return Err(Trouble::BadPoint(id));
            }
            let free = !point.fixed && !point.outside;
            system.number(point.at.x, free, 1.0, false);
            system.number(point.at.y, free, 1.0, false);
        }
        for (id, curve) in sketch.curves.iter().enumerate() {
            let points = curve.shape.points();
            if points.iter().any(|&point| point >= sketch.points.len()) {
                return Err(Trouble::BadCurve(id));
            }
            if curve.fixed || matches!(curve.shape, Shape::Exact { .. }) {
                for point in points {
                    system.free[slot(point)] = false;
                    system.free[slot(point) + 1] = false;
                }
            }
        }
        for (id, curve) in sketch.curves.iter().enumerate() {
            system.sizes.push(system.start.len());
            let free = !curve.fixed;
            match &curve.shape {
                Shape::Circle { radius, .. } => system.radius(*radius, free),
                Shape::Ellipse { direction, first, second, .. } => {
                    system.number(*direction, free, 1.0 / first.abs().max(1e-3), false);
                    system.radius(*first, free);
                    system.radius(*second, free);
                }
                Shape::Fitted { points, closed: false, start, end } if points.len() > 1 => {
                    let last = points.len() - 1;
                    system.handle([points[0], points[1], points[2.min(last)]], *start, false, free);
                    system.handle([points[last], points[last - 1], points[last - 2.min(last)]], *end, true, free);
                }
                _ => {}
            }
            let sound = match &curve.shape {
                Shape::Control { points, degree, .. } => (1..=25).contains(degree) && points.len() > *degree,
                _ => {
                    system.start[system.sizes[id]..].iter().all(|size| size.is_finite())
                        && system.has_radii(&system.start)
                }
            };
            if !sound {
                return Err(Trouble::BadCurve(id));
            }
        }
        system.sizes.push(system.start.len());
        for constraint in &sketch.constraints {
            let held = system.start.len();
            let has = match constraint {
                Constraint::Offset(pairs) => {
                    if let Some(&(one, two)) = pairs.first() {
                        let distance = system.beside(one, two).map_or(0.0, |terms| system.sum(&terms).abs());
                        system.number(distance, true, 1.0, true);
                    }
                    !pairs.is_empty()
                }
                Constraint::Aside { .. } => {
                    system.number(0.0, true, 1.0, true);
                    true
                }
                Constraint::Row { sets, .. } => {
                    let step = system.first_step(sets);
                    system.number(step.x, true, 1.0, true);
                    system.number(step.y, true, 1.0, true);
                    true
                }
                Constraint::Ring { centre, sets } => {
                    let (step, radius) = system.first_turn(*centre, sets);
                    system.number(step, true, 1.0 / radius, true);
                    true
                }
                _ => false,
            };
            system.offsets.push(has.then_some(held));
        }
        system.join_points();
        Ok(system)
    }

    pub fn number(&mut self, start: f64, free: bool, weight: f64, follower: bool) {
        self.start.push(start);
        self.free.push(free);
        self.weights.push(weight);
        self.follower.push(follower);
    }

    fn radius(&mut self, start: f64, free: bool) {
        self.positive.push(self.start.len());
        self.number(start, free, 1.0, false);
    }

    /// How large the sketch is at the start, in millimetres: the longer side of the box around its points, or the largest
    /// radius.
    pub fn spread(&self) -> f64 {
        let mut most = self.positive.iter().map(|&slot| self.start[slot]).fold(0.0, f64::max);
        for way in 0..2 {
            let along = || self.sketch.points.iter().map(|point| if way == 0 { point.at.x } else { point.at.y });
            let (low, high) = (along().fold(f64::INFINITY, f64::min), along().fold(f64::NEG_INFINITY, f64::max));
            most = most.max(high - low);
        }
        most
    }

    /// Whether no circle or ellipse has vanished or turned inside out.
    pub fn has_radii(&self, numbers: &[f64]) -> bool {
        self.positive.iter().all(|&slot| numbers[slot] > 0.0)
    }

    /// The direction in which a fitted spline passes its first or its last point. Unless it is given it is the direction
    /// there of the circle through the three points next to that end, which are given from that end inwards; it only has
    /// to tell a direction from the opposite one.
    fn handle(&mut self, ends: [PointId; 3], given: Option<f64>, last: bool, free: bool) {
        let [a, b, c] = ends.map(|point| self.sketch.points[point].at);
        let (one, two) = (b - a, c - a);
        let direction = one * two.dot(two) - two * one.dot(one);
        let along = direction.dot(one);
        let direction = if along == 0.0 { one } else { direction * along.signum() };
        let direction = if last { -direction } else { direction };
        self.number(given.unwrap_or(direction.y.atan2(direction.x)), free, 1.0 / one.length().max(1e-3), true);
    }

    fn join_points(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for constraint in &self.sketch.constraints {
                if let Constraint::Coincident(a, Entity::Point(b)) = *constraint
                    && a.max(b) < self.same.len()
                    && self.same[a] != self.same[b]
                {
                    let lower = self.same[a].min(self.same[b]);
                    (self.same[a], self.same[b]) = (lower, lower);
                    changed = true;
                }
            }
        }
    }

    /// Every number for itself: the way in which the state of a sketch is counted.
    pub fn space(&self) -> Space {
        let follows = |i: usize| {
            if self.free[i] { (Some(i), 0.0) } else { (None, self.start[i]) }
        };
        Space { follows: (0..self.start.len()).map(follows).collect(), weights: self.weights.clone() }
    }

    /// What the terms add up to in the sketch as it is.
    pub fn sum(&self, terms: &Terms) -> f64 {
        let equation = Equation { link: None, terms: terms.clone(), either_sign: false, value: 0.0, foot: None };
        equation.off(&View::of(&self.known, &self.start))
    }

    /// Whether an equation counts at the moment.
    pub fn counts(&self, equation: usize) -> bool {
        self.equations[equation].foot.is_none_or(|foot| self.free[foot])
    }

    pub fn write(&mut self) -> Result<(), Trouble> {
        let sketch = self.sketch;
        self.hold_ends();
        self.use_handles()?;
        for (i, constraint) in sketch.constraints.iter().enumerate() {
            if let Constraint::Coincident(point, Entity::Curve(curve)) = *constraint {
                self.seat_point(point, curve).map_err(unsuitable(Link::Constraint(i)))?;
            }
        }
        for (i, constraint) in sketch.constraints.iter().enumerate() {
            let link = Link::Constraint(i);
            for row in self.constraint(i, constraint).map_err(unsuitable(link))? {
                self.add(Some(link), row);
            }
        }
        for (i, dimension) in sketch.dimensions.iter().enumerate() {
            let link = Link::Dimension(i);
            if !dimension.driving {
                continue;
            }
            for row in self.dimension(&dimension.size, dimension.value).map_err(unsuitable(link))? {
                let either_sign = matches!(dimension.size, Size::Reach { .. }) && row.foot.is_none();
                let value = if either_sign { row.value.abs() } else { row.value };
                let Row { terms, foot, .. } = row;
                self.equations.push(Equation { link: Some(link), terms, either_sign, value, foot });
            }
        }
        if self.fit_handles() {
            // These curves have another shape now.
            for contact in 0..self.contacts.len() {
                self.place(contact).map_err(|_| Trouble::BadCurve(0))?;
            }
        }
        self.forget_handles();
        Ok(())
    }

    /// The ends of an arc are equally far from its centre, and those of a piece of an ellipse lie on it.
    fn hold_ends(&mut self) {
        let sketch = self.sketch;
        let mut held = vec![false; sketch.curves.len()];
        // The ends of a copy follow those of the first.
        for constraint in &sketch.constraints {
            if let Constraint::Row { sets, .. } | Constraint::Ring { sets, .. } = constraint {
                for copy in sets.iter().flat_map(|set| set.iter().skip(1)).flatten() {
                    if let Entity::Curve(curve) = *copy
                        && curve < held.len()
                    {
                        held[curve] = true;
                    }
                }
            }
        }
        for (id, curve) in sketch.curves.iter().enumerate().filter(|(id, _)| !held[*id]) {
            match curve.shape {
                Shape::Arc { centre, start, end } => {
                    let (centre, start, end) = (slot(centre), slot(start), slot(end));
                    if [centre, start, end].iter().any(|&point| self.free[point]) {
                        self.add(None, equal(Term::Span(centre, start), Term::Span(centre, end)).into());
                    }
                }
                Shape::Ellipse { centre, first, second, ends: Some((start, end)), .. } => {
                    let oval = Oval { centre: slot(centre), sizes: self.sizes[id] };
                    for point in [start, end] {
                        // A constraint may say it already.
                        let said = sketch.constraints.iter().any(|constraint| match *constraint {
                            Constraint::Coincident(other, Entity::Curve(curve)) => {
                                curve == id && other < self.same.len() && self.same[other] == self.same[point]
                            }
                            _ => false,
                        });
                        let free = [oval.centre, oval.sizes, slot(point)].iter().any(|&slot| self.free[slot]);
                        if free && !said {
                            let size = first.min(second);
                            let terms = vec![(size, Term::Within(slot(point), oval))];
                            self.add(None, Row { terms, value: size, foot: None });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn add(&mut self, link: Option<Link>, row: Row) {
        let Row { terms, value, foot } = row;
        self.equations.push(Equation { link, terms, either_sign: false, value, foot });
    }

    /// A point that lies on a spline by constraint gets its place there first, for others that ask for the direction of
    /// the spline in this point.
    fn seat_point(&mut self, point: PointId, curve: CurveId) -> Result<(), Reason> {
        let at = self.point(point)?;
        if let Shape::Fitted { .. } | Shape::Control { .. } | Shape::Exact { .. } = self.shape(curve)? {
            let spots = self.contact(&[curve], Goal::On, Other::Point(at))?;
            self.on.push((point, curve, spots[0].0));
        }
        Ok(())
    }

    /// Finds out which ends of curves through points have a direction of their own: those that were given one, and those
    /// that a constraint asks for one.
    fn use_handles(&mut self) -> Result<(), Trouble> {
        let sketch = self.sketch;
        for (i, constraint) in sketch.constraints.iter().enumerate() {
            let link = Link::Constraint(i);
            match constraint {
                Constraint::Tangent(one, two) | Constraint::Perpendicular(one, two) | Constraint::Smooth(one, two) => {
                    if let Some((a, b)) = self.meeting(*one, *two).map_err(unsuitable(link))? {
                        self.use_handle(*one, a).map_err(unsuitable(link))?;
                        self.use_handle(*two, b).map_err(unsuitable(link))?;
                    }
                }
                Constraint::Symmetric(Entity::Curve(one), Entity::Curve(two), _) => {
                    self.share_handles(&[*one, *two]).map_err(unsuitable(link))?;
                }
                Constraint::Row { sets, .. } | Constraint::Ring { sets, .. } => {
                    for set in sets {
                        let curves = set.iter().flatten().filter_map(|entity| match entity {
                            Entity::Curve(curve) => Some(*curve),
                            Entity::Point(_) => None,
                        });
                        self.share_handles(&curves.collect::<Vec<CurveId>>()).map_err(unsuitable(link))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn use_handle(&mut self, curve: CurveId, at: PointId) -> Result<(), Reason> {
        if let Shape::Fitted { points, closed: false, .. } = self.shape(curve)? {
            let end = if at == points[0] { 0 } else { 1 };
            if end == 0 || at == points[points.len() - 1] {
                self.lead(curve, end)?;
            }
        }
        Ok(())
    }

    /// Copies of a spline have directions at their ends when one of them has.
    fn share_handles(&mut self, curves: &[CurveId]) -> Result<(), Reason> {
        let mut given = false;
        for &curve in curves {
            if let Shape::Fitted { start, end, closed: false, .. } = self.shape(curve)? {
                given |= start.is_some() || end.is_some();
            }
        }
        for &curve in curves {
            if given && matches!(self.shape(curve)?, Shape::Fitted { points, closed: false, .. } if points.len() > 1) {
                self.lead(curve, 0)?;
                self.lead(curve, 1)?;
            }
        }
        Ok(())
    }

    /// Lets the direction at an end count.
    fn lead(&mut self, curve: CurveId, end: usize) -> Result<(), Reason> {
        let slot = self.sizes[curve] + end;
        let track = self.track(curve)?;
        self.known.lead(track, end, slot);
        Ok(())
    }

    /// Lets the handles of splines start where they fit the sketch as it is.
    /// Whether one of them changed.
    fn fit_handles(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.equations.len() {
            let [(_, term)] = self.equations[i].terms[..] else {
                continue;
            };
            let (one, two, quarter) = match term {
                Term::Sine(one, two) => (one, two, 0.0),
                Term::Cosine(one, two) => (one, two, FRAC_PI_2),
                _ => continue,
            };
            for (handle, other) in [(one, two), (two, one)] {
                if let Heading::Angle(slot) = handle
                    && self.free[slot]
                    && self.follower[slot]
                {
                    let turn = self.sum(&single(Term::Turn(other, handle, quarter)));
                    let miss = turn - (turn / PI).round() * PI;
                    if miss.is_finite() {
                        self.start[slot] -= miss;
                        changed |= miss.abs() > 1e-12;
                    }
                }
            }
        }
        changed
    }

    /// A handle that was not given and that no constraint uses does not count as something that can move.
    fn forget_handles(&mut self) {
        let everything = self.space();
        let mut used = vec![false; self.start.len()];
        {
            let view = View::new(&self.known, &everything, &self.start);
            for equation in &self.equations {
                for slot in equation.unknowns(&view) {
                    used[slot] = true;
                }
            }
        }
        for (id, curve) in self.sketch.curves.iter().enumerate() {
            if let Shape::Fitted { points, closed: false, start, end } = &curve.shape
                && points.len() > 1
            {
                for (slot, given) in [(self.sizes[id], start), (self.sizes[id] + 1, end)] {
                    self.free[slot] &= given.is_some() || used[slot];
                }
            }
        }
    }
}
