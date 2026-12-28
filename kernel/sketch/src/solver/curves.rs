// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What two curves have to do with each other: touching, crossing, bending equally, being equal or mirrored.

use super::contact::{Goal, Other};
use super::equations::{Heading, Leg, Slot, Spot, Term};
use super::relations::{equal, single};
use super::sketch::{CurveId, Entity, PointId, Shape};
use super::system::{Reason, System, Terms, missing, slot};
use super::track::{At, What, way};

impl System<'_> {
    pub fn perpendicular(&mut self, one: CurveId, two: CurveId) -> Result<Vec<Terms>, Reason> {
        if self.is_line(one) && self.is_line(two) {
            let (a, b) = (self.line(one)?, self.line(two)?);
            return Ok(vec![self.cosine(Heading::Leg(a.0, a.1), Heading::Leg(b.0, b.1))]);
        }
        for (line, other) in [(one, two), (two, one)] {
            if self.is_line(line)
                && let Ok((centre, _)) = self.round(other)
            {
                return Ok(vec![single(Term::Beside(self.line(line)?, Spot::Point(centre)))]);
            }
        }
        if let Some((a, b)) = self.meeting(one, two)? {
            let (a, b) = (self.heading(one, a)?, self.heading(two, b)?);
            return Ok(vec![self.cosine(a, b)]);
        }
        if let (Ok((a, one)), Ok((b, two))) = (self.round(one), self.round(two)) {
            return Ok(vec![equal(Term::Span(a, b), Term::Hypot(one, two))]);
        }
        self.touching(one, two, Goal::Across)
    }

    pub fn tangent(&mut self, one: CurveId, two: CurveId) -> Result<Vec<Terms>, Reason> {
        if self.is_line(one) && self.is_line(two) {
            return Err("two lines cannot be tangent".into());
        }
        if one == two {
            return Err("a curve cannot be tangent to itself".into());
        }
        if let Some((a, b)) = self.meeting(one, two)? {
            let (a, b) = (self.heading(one, a)?, self.heading(two, b)?);
            return Ok(vec![self.sine(a, b)]);
        }
        for (line, other) in [(one, two), (two, one)] {
            if self.is_line(line) {
                let line = self.line(line)?;
                let (centre, reach) = match self.shape(other)? {
                    Shape::Ellipse { centre, .. } => (slot(*centre), Term::Reach(line, self.oval(other)?)),
                    Shape::Circle { .. } | Shape::Arc { .. } => {
                        let (centre, radius) = self.round(other)?;
                        (centre, radius.term())
                    }
                    _ => return self.touching(one, two, Goal::Along),
                };
                let beside = Term::Beside(line, Spot::Point(centre));
                return Ok(vec![vec![(1.0, beside), (-self.side(&single(beside)), reach)]]);
            }
        }
        let (Ok((a, first)), Ok((b, second))) = (self.round(one), self.round(two)) else {
            return self.touching(one, two, Goal::Along);
        };
        let outside = vec![(1.0, Term::Span(a, b)), (-1.0, first.term()), (-1.0, second.term())];
        let inside = equal(Term::Span(a, b), Term::Between(first, second));
        Ok(vec![if self.sum(&outside).abs() <= self.sum(&inside).abs() { outside } else { inside }])
    }

    /// Two curves, of which at least one is an ellipse or a spline, touch or cross at a right angle in a place that no
    /// point marks.
    fn touching(&mut self, one: CurveId, two: CurveId, goal: Goal) -> Result<Vec<Terms>, Reason> {
        let turn = |across: bool, size: f64, a: Heading, b: Heading| {
            vec![(size, if across { Term::Cosine(a, b) } else { Term::Sine(a, b) })]
        };
        let across = matches!(goal, Goal::Across);
        for (simple, other) in [(one, two), (two, one)] {
            if self.is_line(simple) {
                let line = self.line(simple)?;
                let spot = self.contact(&[other], goal, Other::Line(line))?[0].0;
                let size = self.sum(&single(Term::Span(line.0, line.1))).max(1e-3);
                return Ok(vec![
                    single(Term::Beside(line, Spot::Point(spot))),
                    turn(across, size, way(spot), Heading::Leg(line.0, line.1)),
                ]);
            }
            if let Ok((centre, radius)) = self.round(simple) {
                let spot = self.contact(&[other], goal, Other::Round(centre, radius))?[0].0;
                let size = self.sum(&single(radius.term())).max(1e-3);
                return Ok(vec![
                    equal(Term::Span(centre, spot), radius.term()),
                    turn(!across, size, way(spot), Heading::Leg(centre, spot)),
                ]);
            }
        }
        let spots = self.contact(&[one, two], goal, Other::Curve)?;
        let (a, b) = (spots[0].0, spots[1].0);
        let size = self.extent(one)?.min(self.extent(two)?).max(1e-3);
        let mut rows = self.coincident(a, b).to_vec();
        rows.push(turn(across, size, way(a), way(b)));
        Ok(rows)
    }

    /// The last three points of a spline that is pulled by its points, from its end inwards, and the factor by which
    /// its curvature there differs from the bend of these points.
    fn pull(&self, curve: CurveId, at: PointId) -> Option<([Slot; 3], f64)> {
        let Shape::Control { points, degree, .. } = &self.sketch.curves[curve].shape else {
            return None;
        };
        if *degree < 2 {
            return None;
        }
        let last = points.len() - 1;
        let order = if at == points[0] { [0, 1, 2] } else { [last, last - 1, last - 2] };
        let spread = if points.len() - degree > 1 { 2.0 } else { 1.0 };
        Some((order.map(|i| slot(points[i])), (degree - 1) as f64 / *degree as f64 / spread))
    }

    /// Two curves that touch in a point bend equally there. None of the terms has a side that could be mistaken: a
    /// circle has to have its centre in the centre of curvature, and two other curves the same vector of curvature.
    pub fn equally_bent(&mut self, one: CurveId, two: CurveId) -> Result<Terms, Reason> {
        let Some((a, b)) = self.meeting(one, two)? else {
            return missing("the two curves do not share a point");
        };
        let is_simple = |curve: CurveId| self.is_line(curve) || self.is_round(curve);
        if is_simple(one) && is_simple(two) {
            return Err("one of the two curves has to be a spline or an ellipse".into());
        }
        let ((one, a), (two, b)) = if is_simple(one) { ((two, b), (one, a)) } else { ((one, a), (two, b)) };
        let round = self.round(two).ok();
        let radius = round.map_or(0.0, |(_, radius)| self.sum(&single(radius.term())).max(1e-3));
        // Where a spline is pulled by its points, its last three points tell the bend, also when they are far from it.
        let pulls = (self.pull(one, a), self.pull(two, b));
        if let (Some((bent, factor)), second) = pulls
            && (is_simple(two) || second.is_some())
        {
            let leg = (bent[0], bent[1]);
            return Ok(match (round, second) {
                (Some((centre, _)), _) => vec![(radius, Term::CentreBeside(bent, factor, centre))],
                (_, Some((second, share))) => {
                    vec![(factor, Term::Bend(bent, (second[0], second[1]))), (-share, Term::BendAlong(second, leg))]
                }
                _ => vec![(factor, Term::Bend(bent, leg))],
            });
        }
        let first = self.spot_at(one, a)?;
        if let Some((centre, _)) = round {
            return Ok(vec![(radius, Term::CentreAt(first, centre))]);
        }
        let size = [one, two].into_iter().map(|curve| self.extent(curve)).collect::<Result<Vec<f64>, Reason>>()?;
        let square = size[0].min(size[1]).max(1e-3).powi(2);
        let mut terms = vec![(square, Term::Curvature(first))];
        if !self.is_line(two) {
            let second = self.spot_at(two, b)?;
            terms.push((-square, Term::CurvatureAlong(second, first)));
        }
        Ok(terms)
    }

    pub fn middle(&mut self, point: Slot, curve: CurveId) -> Result<Vec<Terms>, Reason> {
        match *self.shape(curve)? {
            Shape::Arc { centre, start, end } => {
                // The middle of a counter-clockwise arc lies to the right of the line from its start to its end.
                let (centre, chord) = (slot(centre), (slot(start), slot(end)));
                let across = vec![(1.0, Term::Ahead(chord, centre, point))];
                let mut out = vec![(-1.0, Term::Beside(chord, Spot::Point(point)))];
                out.push((1.0, Term::Beside(chord, Spot::Point(centre))));
                out.push((-1.0, Term::Span(centre, chord.0)));
                Ok(vec![across, out])
            }
            Shape::Line { start, end } => {
                let (a, b) = (slot(start), slot(end));
                let half =
                    |i: usize| vec![(1.0, Term::Slot(point + i)), (-0.5, Term::Slot(a + i)), (-0.5, Term::Slot(b + i))];
                Ok(vec![half(0), half(1)])
            }
            _ => {
                let (from, to) = self.limits(curve)?;
                if from == to {
                    return Err("a closed curve has no middle".into());
                }
                let (spot, parameter) = self.contact(&[curve], Goal::On, Other::Point(point))?[0];
                self.begin_inside(from, to)?;
                let before = self.derive(curve, What::Length(from, At::Own(parameter)))?;
                let behind = self.derive(curve, What::Length(At::Own(parameter), to))?;
                let mut rows = self.coincident(point, spot).to_vec();
                rows.push(equal(Term::Slot(before), Term::Slot(behind)));
                Ok(rows)
            }
        }
    }

    pub fn equal(&self, one: CurveId, two: CurveId) -> Result<Vec<Terms>, Reason> {
        if self.is_line(one) || self.is_line(two) {
            let (a, b) = (self.line(one)?, self.line(two)?);
            return Ok(vec![equal(Term::Span(a.0, a.1), Term::Span(b.0, b.1))]);
        }
        if let (Ok(a), Ok(b)) = (self.oval(one), self.oval(two)) {
            return Ok([1, 2].map(|i| equal(Term::Slot(a.sizes + i), Term::Slot(b.sizes + i))).to_vec());
        }
        Ok(vec![equal(self.round(one)?.1.term(), self.round(two)?.1.term())])
    }

    pub fn symmetric(&mut self, one: Entity, two: Entity, axis: Leg) -> Result<Vec<Terms>, Reason> {
        let mirrored =
            |a: Slot, b: Slot| vec![single(Term::Beside(axis, Spot::Middle(a, b))), single(Term::Ahead(axis, a, b))];
        let (one, two) = match (one, two) {
            (Entity::Point(a), Entity::Point(b)) => return Ok(mirrored(self.point(a)?, self.point(b)?)),
            (Entity::Curve(one), Entity::Curve(two)) => (one, two),
            _ => return Err("it needs two things of the same kind".into()),
        };
        if self.is_line(one) {
            let (a, b) = (self.line(one)?, self.line(two)?);
            return Ok([a.0, a.1].iter().map(|&end| single(Term::Beside(b, Spot::Mirrored(end, axis)))).collect());
        }
        if self.is_round(one) {
            let ((a, first), (b, second)) = (self.round(one)?, self.round(two)?);
            let mut rows = mirrored(a, b);
            rows.push(equal(first.term(), second.term()));
            return Ok(rows);
        }
        let turned =
            |a: Slot, b: Slot, size: f64| vec![(size, Term::Sine(Heading::Mirrored(a, axis), Heading::Angle(b)))];
        if let (Ok(a), Ok(b)) = (self.oval(one), self.oval(two)) {
            let mut rows = mirrored(a.centre, b.centre);
            rows.extend(self.equal(one, two)?);
            rows.push(turned(a.sizes, b.sizes, self.start[a.sizes + 1]));
            return Ok(rows);
        }
        let (points, others) = self.alike(one, two)?;
        let closed =
            matches!(self.shape(one)?, Shape::Fitted { closed: true, .. } | Shape::Control { closed: true, .. });
        // Which point belongs to which: the way in which they are mirrored best already.
        let count = points.len();
        let orders = (0..if closed { count } else { 1 }).flat_map(|first| [(first, false), (first, true)]);
        let partner = |(first, back): (usize, bool), i: usize| {
            slot(others[if back { (first + count - 1 - i) % count } else { (first + i) % count }])
        };
        let mut best = (f64::INFINITY, (0, false));
        for order in orders {
            let miss: f64 = (0..count)
                .flat_map(|i| mirrored(slot(points[i]), partner(order, i)))
                .map(|terms| self.sum(&terms).powi(2))
                .sum();
            if miss < best.0 {
                best = (miss, order);
            }
        }
        let order = best.1;
        // Where a closed curve through points begins, its steps begin, so another beginning gives another curve.
        if closed && matches!(self.shape(one)?, Shape::Fitted { .. }) && order.0 != if order.1 { 1 % count } else { 0 }
        {
            return Err(
                "two closed curves through points mirror each other only if they begin at mirrored points".into()
            );
        }
        let mut rows: Vec<Terms> = (0..count).flat_map(|i| mirrored(slot(points[i]), partner(order, i))).collect();
        if self.has_handles(one)? {
            let (a, b, size) = (self.sizes[one], self.sizes[two], self.extent(one)?.max(1e-3));
            for end in 0..2 {
                rows.push(turned(a + end, b + if order.1 { 1 - end } else { end }, size));
            }
        }
        Ok(rows)
    }

    /// The points of two splines of one kind.
    pub fn alike(&self, one: CurveId, two: CurveId) -> Result<(Vec<PointId>, Vec<PointId>), Reason> {
        match (self.shape(one)?, self.shape(two)?) {
            (Shape::Fitted { points: a, closed: c, .. }, Shape::Fitted { points: b, closed: d, .. })
                if c == d && a.len() == b.len() =>
            {
                Ok((a.clone(), b.clone()))
            }
            (
                Shape::Control { points: a, closed: c, degree: e },
                Shape::Control { points: b, closed: d, degree: f },
            ) if c == d && e == f && a.len() == b.len() => Ok((a.clone(), b.clone())),
            _ => Err("it needs two curves of the same kind with as many points".into()),
        }
    }

    /// Whether the directions at the ends of a curve through points count. Then both do, and those of its copies.
    pub fn has_handles(&mut self, curve: CurveId) -> Result<bool, Reason> {
        let given = matches!(self.shape(curve)?, Shape::Fitted { closed: false, .. });
        let track = self.track(curve)?;
        Ok(given && self.known.leads(track))
    }

    /// The size of a curve as it is.
    pub fn extent(&mut self, curve: CurveId) -> Result<f64, Reason> {
        let track = self.track(curve)?;
        Ok(self.size_of(track))
    }

    /// Where a curve begins and ends. Both are the same for a closed one.
    pub fn limits(&mut self, curve: CurveId) -> Result<(At, At), Reason> {
        if let Shape::Ellipse { ends, .. } = self.shape(curve)? {
            return Ok(ends.map_or((At::Fixed(0.0), At::Fixed(0.0)), |(a, b)| (At::Under(slot(a)), At::Under(slot(b)))));
        }
        let track = self.track(curve)?;
        let (from, to, closed) = self.known.tracks[track].domain(&self.known).unwrap_or((0.0, 1.0, false));
        Ok((At::Fixed(from), At::Fixed(if closed { from } else { to })))
    }

    pub fn length(&mut self, curve: CurveId) -> Result<Terms, Reason> {
        match *self.shape(curve)? {
            Shape::Line { start, end } => Ok(single(Term::Span(slot(start), slot(end)))),
            Shape::Circle { .. } => Ok(vec![(std::f64::consts::TAU, self.round(curve)?.1.term())]),
            Shape::Arc { centre, start, end } => Ok(single(Term::Bow(slot(centre), slot(start), slot(end)))),
            Shape::Ellipse { ends: Some(_), .. } => {
                let (from, to) = self.limits(curve)?;
                Ok(single(Term::Slot(self.derive(curve, What::Length(from, to))?)))
            }
            _ => {
                let track = self.track(curve)?;
                let (from, to, _) = self.known.tracks[track].domain(&self.known).unwrap_or((0.0, 1.0, false));
                Ok(single(Term::Slot(self.derive(curve, What::Length(At::Fixed(from), At::Fixed(to)))?)))
            }
        }
    }
}
