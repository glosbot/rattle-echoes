// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which bodies a feature may change: those that it names, or those that it finds in its way.

use crate::entity::not_lost;
use crate::{BRepBody, Error, FeatureOperations, Result};
use ::body::Body;
use ::body::measure::{Bounds, bounds};
use design::{BodyId, ComponentId, OccurrenceId, Session};
use geom::Frame;
use num::{Matrix, Vec3};

/// A body that the input of a feature names, and the occurrences through which it was seen there.
#[derive(Clone)]
pub(crate) struct Named {
    pub body: BodyId,
    through: Vec<OccurrenceId>,
}

impl Named {
    /// Takes the coordinates of the body to those of a component.
    pub(crate) fn place(&self, session: &Session, component: ComponentId) -> Result<Matrix> {
        session.between(session.component_of(self.body)?, &self.through, component)
    }
}

/// A body that a feature may change.
pub(crate) struct Target {
    pub body: BodyId,
    /// Takes its coordinates to those of the solids of the feature.
    pub place: Matrix,
}

impl Target {
    /// One in whose coordinates the solids already are.
    pub(crate) fn at_home(body: BodyId) -> Target {
        Target { body, place: Matrix::IDENTITY }
    }
}

/// The bodies that the input of a feature names. An empty list names none.
pub(crate) fn named(bodies: Option<Vec<BRepBody>>) -> Result<Option<Vec<Named>>> {
    let bodies = bodies.filter(|bodies| !bodies.is_empty());
    let name = |body: &BRepBody| {
        not_lost(body)?;
        Ok(Named { body: body.body_id()?, through: body.through().to_vec() })
    };
    bodies.map(|bodies| bodies.iter().map(name).collect()).transpose()
}

/// The bodies that a feature may change in any case: those that its input names, wherever they stand, or else every
/// visible solid of the component.
pub(crate) fn targets(
    session: &Session,
    component: ComponentId,
    participants: Option<&[Named]>,
) -> Result<Vec<Target>> {
    let Some(named) = participants else {
        return Ok(visible_solids(session, component)?.into_iter().map(Target::at_home).collect());
    };
    let mut once: Vec<Target> = Vec::new();
    for named in named {
        if session.body(named.body).is_err() {
            return Err(Error::refused("InternalValidationError : a participant body is no longer valid"));
        }
        let place = named.place(session, component)?;
        match once.iter().find(|target| target.body == named.body) {
            Some(known) if known.place == place => {}
            Some(_) => return Err(Error::missing("a feature that reaches one body in two places", "fusion")),
            None => once.push(Target { body: named.body, place }),
        }
    }
    Ok(once)
}

fn visible_solids(session: &Session, component: ComponentId) -> Result<Vec<BodyId>> {
    let mut all = session.component(component)?.bodies.clone();
    all.retain(|id| session.body(*id).is_ok_and(|body| body.visible && body.shape.solid));
    Ok(all)
}

/// The visible solids that a component sees beside its own: those of other components, and its own where another
/// occurrence shows them. Each comes once for every place in which it is seen, with the matrix to the coordinates of the
/// component.
pub(crate) fn others(session: &Session, component: ComponentId) -> Result<Vec<(BodyId, Matrix)>> {
    let mut others = Vec::new();
    for other in session.all_components() {
        let bodies = visible_solids(session, other)?;
        if bodies.is_empty() || !session.component(other)?.folders.bodies {
            continue;
        }
        for place in session.places_seen(other, component)? {
            if other != component || place != Matrix::IDENTITY {
                others.extend(bodies.iter().map(|id| (*id, place)));
            }
        }
    }
    Ok(others)
}

/// Whether a feature that names no bodies looks for them in other components too.
pub(crate) fn takes_others(operation: FeatureOperations) -> bool {
    matches!(operation, FeatureOperations::CutFeatureOperation | FeatureOperations::IntersectFeatureOperation)
}

/// Those of the others whose boxes meet a box around one of the solids of a feature. To move the solids to each body and
/// to try takes much longer.
pub(crate) fn met(session: &Session, component: ComponentId, tools: &[Body]) -> Result<Vec<Target>> {
    let spans = tools.iter().map(span).collect::<Result<Vec<_>>>()?;
    let mut met = Vec::new();
    for (body, place) in others(session, component)? {
        let own = span_at(&session.body(body)?.shape, &place);
        if spans.iter().any(|span| meet(span, &own)) {
            met.push(Target { body, place });
        }
    }
    Ok(met)
}

/// The tools whose boxes touch the box of the body, by their places.
pub(crate) fn near(body: &Body, tools: &[Body]) -> Result<Vec<usize>> {
    let own = span(body)?;
    let mut near = Vec::new();
    for (i, tool) in tools.iter().enumerate() {
        if meet(&own, &span(tool)?) {
            near.push(i);
        }
    }
    Ok(near)
}

pub(crate) fn meet(a: &Bounds, b: &Bounds) -> bool {
    const GAP: f64 = 1e-4;
    let along = |low: f64, high: f64, from: f64, to: f64| low <= to + GAP && from <= high + GAP;
    along(a.min.x, a.max.x, b.min.x, b.max.x)
        && along(a.min.y, a.max.y, b.min.y, b.max.y)
        && along(a.min.z, a.max.z, b.min.z, b.max.z)
}

pub(crate) fn span(body: &Body) -> Result<Bounds> {
    bounds(&body.mesh, &Frame::WORLD)
}

/// The box around a solid where a matrix puts it.
fn span_at(body: &Body, place: &Matrix) -> Bounds {
    let far = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let start = Bounds { min: far, max: -far };
    body.mesh.points.iter().map(|point| place.point(*point)).fold(start, |Bounds { min, max }, p| Bounds {
        min: Vec3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z)),
        max: Vec3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z)),
    })
}
