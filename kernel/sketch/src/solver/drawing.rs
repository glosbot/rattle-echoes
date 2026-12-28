// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way between a drawing and the solver. Points and curves keep their numbers.

use std::f64::consts::TAU;
use std::sync::Arc;

use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};

use super::formula::Formulas;
use super::parameters::Values;
use super::part::HOLDS;
use super::sketch::{Constraint, Dimension, Entity, Point, PointId, Shape, Sketch};
use super::{State, sketch};
use crate::{CurveKind, Drawing};

/// What holds a drawing together. Its points and curves go by their numbers in the drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Links {
    /// What the user has fixed, and the origin. A curve that is a reference is fixed without being named here.
    pub fixed: Vec<Entity>,
    /// What holds points and curves together.
    pub constraints: Vec<Constraint>,
    /// Which sizes they have.
    pub dimensions: Vec<Dimension>,
}

/// Moves the points and sizes of a drawing, as little as possible, until everything holds. After an error it is as it
/// was: `Refused` for a contradiction, whose text names the constraints and dimensions by their numbers, and for what
/// does not go together, `Missing` for what this solver cannot do, `Limit` for an ellipse whose axes would change roles.
pub fn solve(drawing: &mut Drawing, links: &Links) -> Result<State> {
    solve_with(drawing, links, |sketch| Ok(sketch.solve()?))
}

/// The same for dimensions with names whose values come from formulas, as `Sketch::solve_by` does it. The dimensions in
/// `links` get their new values too.
pub fn solve_by(
    drawing: &mut Drawing,
    links: &mut Links,
    names: &[(String, usize)],
    formulas: &Formulas,
) -> Result<(State, Values)> {
    let (solved, dimensions) = solve_with(drawing, links, |sketch| {
        let solved = sketch.solve_by(names, formulas)?;
        Ok((solved, sketch.dimensions.clone()))
    })?;
    links.dimensions = dimensions;
    Ok(solved)
}

fn solve_with<T>(drawing: &mut Drawing, links: &Links, solve: impl FnOnce(&mut Sketch) -> Result<T>) -> Result<T> {
    let before = Sketch::of(drawing, links)?;
    let mut after = before.clone();
    let solved = solve(&mut after)?;
    for (id, curve) in after.curves.iter().enumerate() {
        if let Shape::Ellipse { first, second, .. } = curve.shape
            && curve != &before.curves[id]
            && first < second
        {
            return Err(Error::limit(format!("the longer axis of ellipse {id} would become the shorter one")));
        }
    }
    for (point, solved) in drawing.points.iter_mut().zip(&after.points) {
        (point.x, point.y) = (solved.at.x, solved.at.y);
    }
    for (id, curve) in drawing.curves.iter_mut().enumerate() {
        if after.curves[id] != before.curves[id] {
            take(&mut curve.kind, &after.curves[id].shape);
        }
    }
    Ok(solved)
}

/// Writes the solved sizes into a curve.
fn take(kind: &mut CurveKind, shape: &Shape) {
    let ray = |angle: f64, length: f64| Vec3::new(length * angle.cos(), length * angle.sin(), 0.0);
    match (kind, shape) {
        (CurveKind::Circle { radius, .. }, Shape::Circle { radius: solved, .. }) => *radius = *solved,
        (CurveKind::Ellipse { major, minor, .. }, Shape::Ellipse { direction, first, second, .. }) => {
            if (angle_of(*major), major.length()) != (*direction, *first) {
                *major = ray(*direction, *first);
            }
            *minor = *second;
        }
        (CurveKind::Fitted { directions, .. }, Shape::Fitted { start, end, .. }) => {
            for (direction, solved) in directions.iter_mut().zip([start, end]) {
                if let Some(angle) = *solved
                    && direction.map(angle_of) != Some(angle)
                {
                    *direction = Some(ray(angle, direction.map_or(1.0, |direction| direction.length())));
                }
            }
        }
        _ => {}
    }
}

fn angle_of(direction: Vec3) -> f64 {
    direction.y.atan2(direction.x)
}

impl Sketch {
    /// The sketch that the solver sees, to ask for its state, to measure in it, or to solve it without a drawing.
    pub fn of(drawing: &Drawing, links: &Links) -> Result<Sketch> {
        links.fit(drawing)?;
        let mut sketch = Sketch::default();
        for (id, p) in drawing.points.iter().enumerate() {
            if !p.z.is_finite() {
                return Err(Error::refused(format!("the position of point {id} is not a number")));
            }
            let outside = p.z.abs() > HOLDS;
            let fixed = !drawing.has(Entity::Point(id));
            sketch.points.push(Point { at: Vec2::new(p.x, p.y), fixed, outside });
        }
        for (id, curve) in drawing.curves.iter().enumerate() {
            let (mut shape, mut fixed) = sketch.shape(&curve.kind);
            let points = shape.points();
            if points.iter().any(|&point| point >= sketch.points.len()) {
                return Err(Error::broken(format!("curve {id} refers to a point that does not exist")));
            }
            let leaves = match &curve.kind {
                CurveKind::Ellipse { major, .. } => major.z != 0.0,
                CurveKind::Fitted { directions, .. } => directions.iter().flatten().any(|direction| direction.z != 0.0),
                _ => false,
            };
            if leaves || points.iter().any(|&point| point < drawing.points.len() && sketch.points[point].outside) {
                // Lines and splines follow their points; the others would lose their form.
                fixed |= !matches!(shape, Shape::Line { .. } | Shape::Fitted { .. } | Shape::Control { .. });
                shape = Shape::Unknown { points };
            }
            sketch.curves.push(sketch::Curve { shape, fixed: fixed || curve.reference });
        }
        for &entity in &links.fixed {
            let fixed = match entity {
                Entity::Point(id) if id < drawing.points.len() => &mut sketch.points[id].fixed,
                Entity::Curve(id) if id < drawing.curves.len() => &mut sketch.curves[id].fixed,
                _ => return Err(Error::broken(format!("{entity:?} is fixed but does not exist"))),
            };
            *fixed = true;
        }
        sketch.constraints = links.constraints.clone();
        sketch.dimensions = links.dimensions.clone();
        Ok(sketch)
    }

    /// The shape of a drawn curve, and whether it can only stay as it is.
    fn shape(&mut self, kind: &CurveKind) -> (Shape, bool) {
        let id = |point: &u32| *point as PointId;
        let all = |points: &[u32]| points.iter().map(id).collect();
        let shape = match kind {
            CurveKind::Line { start, end } => Shape::Line { start: id(start), end: id(end) },
            CurveKind::Circle { centre, radius } => Shape::Circle { centre: id(centre), radius: *radius },
            CurveKind::Arc { centre, start, end } => Shape::Arc { centre: id(centre), start: id(start), end: id(end) },
            CurveKind::Ellipse { centre, major, minor, ends } => Shape::Ellipse {
                centre: id(centre),
                direction: angle_of(*major),
                first: major.length(),
                second: *minor,
                ends: ends.map(|[start, end]| (id(&start), id(&end))),
            },
            CurveKind::Fitted { points, closed, directions } => Shape::Fitted {
                points: all(points),
                closed: *closed,
                start: directions[0].map(angle_of),
                end: directions[1].map(angle_of),
            },
            CurveKind::Control { points, degree, closed } => {
                Shape::Control { points: all(points), degree: *degree, closed: *closed }
            }
            CurveKind::Exact { curve, start, end } => return (self.exact(curve, id(start), id(end)), true),
            CurveKind::Gone => return (Shape::Unknown { points: Vec::new() }, true),
        };
        (shape, false)
    }

    /// An exact curve as a line, a circle, an arc or an ellipse if it is one and lies in the plane.
    fn exact(&mut self, piece: &Segment, start: PointId, end: PointId) -> Shape {
        let flat = |frame: &Frame| frame.z.x.abs().max(frame.z.y.abs()) <= 1e-12 && frame.origin.z.abs() <= HOLDS;
        let turn = piece.end - piece.start;
        let whole = turn.abs() >= TAU - 1e-9;
        let ends = |frame: &Frame| if turn * frame.z.z > 0.0 { (start, end) } else { (end, start) };
        match &piece.curve {
            Curve::Line { .. } => Shape::Line { start, end },
            Curve::Circle { frame, radius } if flat(frame) => {
                let centre = self.extra(frame.origin);
                if whole {
                    return Shape::Circle { centre, radius: *radius };
                }
                let (start, end) = ends(frame);
                Shape::Arc { centre, start, end }
            }
            Curve::Ellipse { frame, major, minor } if flat(frame) => Shape::Ellipse {
                centre: self.extra(frame.origin),
                direction: angle_of(frame.x),
                first: *major,
                second: *minor,
                ends: (!whole).then(|| ends(frame)),
            },
            Curve::Spline(spline) if spline.points.iter().all(|p| p.z.abs() <= HOLDS) => {
                Shape::Exact { piece: Arc::new(piece.clone()), start, end }
            }
            _ => Shape::Unknown { points: vec![start, end] },
        }
    }

    /// A centre that has no number in the drawing. Nothing can refer to it, like to a point off the plane.
    fn extra(&mut self, at: Vec3) -> PointId {
        self.points.push(Point { at: Vec2::new(at.x, at.y), fixed: true, outside: true });
        self.points.len() - 1
    }
}
