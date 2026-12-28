// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::solver::{Along, Constraint, Entity, Links, Size};
use crate::{CurveKind, Drawing};
use num::{Error, Result};

impl Drawing {
    /// Whether it has this curve or point. What was erased leaves its number empty.
    pub fn has(&self, what: Entity) -> bool {
        match what {
            Entity::Point(number) => number < self.points.len() && !self.gone.contains(&(number as u32)),
            Entity::Curve(number) => self.curves.get(number).is_some_and(|curve| curve.kind != CurveKind::Gone),
        }
    }

    /// Takes out a curve with the points that hang on nothing else, or a single point. The points in `stay` stay. All
    /// others keep their places and their numbers, and nothing new gets the number of what went. Gives everything that
    /// went, the curve first: what refers to it, such as a constraint, has to go as well.
    ///
    /// Refused: a point that a curve hangs on or that is in `stay`, and what is not there. Then nothing changes.
    pub fn erase(&mut self, what: Entity, stay: &[u32]) -> Result<Vec<Entity>> {
        if !self.has(what) {
            return Err(Error::refused(format!("{what:?} cannot be erased: the drawing does not have it")));
        }
        let mut points = match what {
            Entity::Curve(number) => {
                let points = self.curves[number].kind.points();
                self.curves[number].kind = CurveKind::Gone;
                points
            }
            Entity::Point(number) => {
                if stay.contains(&(number as u32)) || self.uses(number as u32) > 0 {
                    return Err(Error::refused(format!("point {number} cannot be erased: something hangs on it")));
                }
                vec![number as u32]
            }
        };
        points.sort_unstable();
        points.dedup();
        points.retain(|&point| !stay.contains(&point) && self.uses(point) == 0);
        self.gone.extend(&points);
        let curve = matches!(what, Entity::Curve(_)).then_some(what);
        Ok(curve.into_iter().chain(points.into_iter().map(|point| Entity::Point(point as usize))).collect())
    }

    /// How often curves hang on a point.
    pub(crate) fn uses(&self, point: u32) -> usize {
        self.curves.iter().flat_map(|curve| curve.kind.points()).filter(|&own| own == point).count()
    }
}

impl Links {
    /// Refused when one of them refers to something that was erased.
    pub(crate) fn fit(&self, drawing: &Drawing) -> Result<()> {
        let named = self.constraints.iter().flat_map(Constraint::entities);
        let measured = self.dimensions.iter().flat_map(|dimension| dimension.size.entities());
        let erased = |what: &Entity| match *what {
            Entity::Point(number) => drawing.gone.contains(&(number as u32)),
            Entity::Curve(number) => drawing.curves.get(number).is_some_and(|curve| curve.kind == CurveKind::Gone),
        };
        match self.fixed.iter().copied().chain(named).chain(measured).find(erased) {
            Some(what) => Err(Error::refused(format!("a rule refers to {what:?}, which was erased"))),
            None => Ok(()),
        }
    }
}

impl Constraint {
    /// Everything that it refers to.
    pub fn entities(&self) -> Vec<Entity> {
        let points = |copies: &[(usize, usize)]| -> Vec<Entity> {
            copies.iter().flat_map(|&(one, copy)| [Entity::Point(one), Entity::Point(copy)]).collect()
        };
        match self {
            Constraint::Coincident(point, other) => vec![Entity::Point(*point), *other],
            Constraint::Place(point, _) => vec![Entity::Point(*point)],
            Constraint::Horizontal(line) | Constraint::Vertical(line) => vec![Entity::Curve(*line)],
            Constraint::HorizontalPoints(one, two) | Constraint::VerticalPoints(one, two) => points(&[(*one, *two)]),
            Constraint::Parallel(one, two)
            | Constraint::Perpendicular(one, two)
            | Constraint::Collinear(one, two)
            | Constraint::Concentric(one, two)
            | Constraint::Equal(one, two)
            | Constraint::SameLength(one, two)
            | Constraint::Tangent(one, two)
            | Constraint::Smooth(one, two) => vec![Entity::Curve(*one), Entity::Curve(*two)],
            Constraint::MidPoint(point, curve) => vec![Entity::Point(*point), Entity::Curve(*curve)],
            Constraint::Symmetric(one, two, line) => vec![*one, *two, Entity::Curve(*line)],
            Constraint::Polygon { centre, corners } => {
                [centre].into_iter().chain(corners).map(|&p| Entity::Point(p)).collect()
            }
            Constraint::Offset(pairs) => {
                pairs.iter().flat_map(|&(one, copy)| [Entity::Curve(one), Entity::Curve(copy)]).collect()
            }
            Constraint::Turned { centre, copies, .. } => {
                [Entity::Point(*centre)].into_iter().chain(points(copies)).collect()
            }
            Constraint::Shifted { copies, .. } => points(copies),
            Constraint::Aside { curve, points } => {
                [Entity::Curve(*curve)].into_iter().chain(points.iter().map(|&point| Entity::Point(point))).collect()
            }
            Constraint::Row { along, sets } => {
                along.map(Entity::Curve).into_iter().chain(sets.iter().flatten().flatten().copied()).collect()
            }
            Constraint::Ring { centre, sets } => {
                [Entity::Point(*centre)].into_iter().chain(sets.iter().flatten().flatten().copied()).collect()
            }
        }
    }
}

impl Size {
    /// Everything that it refers to, but not the constraint of an `OffsetOf`, a `StepOf` or a `SpanOf`.
    pub fn entities(&self) -> Vec<Entity> {
        match *self {
            Size::Distance { from, to, along: Along::Line(line) } => {
                vec![Entity::Point(from), Entity::Point(to), Entity::Curve(line)]
            }
            Size::Distance { from, to, .. } => vec![Entity::Point(from), Entity::Point(to)],
            Size::Offset { line, to } => vec![Entity::Curve(line), to],
            Size::Angle { one, two, .. } | Size::Gap(one, two) => vec![Entity::Curve(one), Entity::Curve(two)],
            Size::Radius(curve)
            | Size::Diameter(curve)
            | Size::FirstRadius(curve)
            | Size::SecondRadius(curve)
            | Size::Slope(curve)
            | Size::Sweep(curve)
            | Size::Length(curve) => vec![Entity::Curve(curve)],
            Size::AngleAt { corner, from, to } => [corner, from, to].map(Entity::Point).to_vec(),
            Size::Reach { from, to, .. } => vec![from, Entity::Curve(to)],
            Size::AcrossAxis { axis, to } => vec![Entity::Curve(axis), to],
            Size::OffsetOf(_) | Size::StepOf(_) | Size::SpanOf(_) => Vec::new(),
        }
    }
}
