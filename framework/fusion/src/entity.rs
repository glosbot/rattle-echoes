// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What planes, axes and their like are made from: other planes, faces, lines, edges and corners. All answers are in
//! the coordinates of the component `home`, in millimetres.

use crate::collection::pick;
use crate::sketch_curve::place_of;
use crate::{Base, Error, Item, Object, Occurrence, Result};
use design::{ComponentId, Session, SketchId, Thing};
use feature::Axis;
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec3};
use sketch::Border;

/// A plane or a flat face. The normal of a face points out of the body. It may belong to another component that stands
/// in the same place. From another place it is refused: where it lies is clear, but nobody has looked where Fusion puts
/// the origin on it and how it turns x, and a sketch on it depends on both.
pub(crate) fn flat(entity: &Base, home: ComponentId) -> Result<Frame> {
    Ok(flat_with_borders(entity, home)?.0)
}

/// The same, and the borders of the face in the coordinates of its frame. A plane has none.
pub(crate) fn flat_with_borders(entity: &Base, home: ComponentId) -> Result<(Frame, Vec<Border>)> {
    let place = between(entity, home)?;
    let ground = ground(entity)?;
    if place != Matrix::IDENTITY {
        let kind = entity.class().name;
        return Err(
            entity.missing(&format!("the origin on a {kind} of a component that stands in another place"), "fusion")
        );
    }
    Ok(ground)
}

/// A plane or a flat face in the coordinates of its own component, with the borders of the face.
fn ground(entity: &Base) -> Result<(Frame, Vec<Border>)> {
    match *entity.item() {
        Item::Plane(id) => entity.app()?.read(|session| Ok((session.plane(id)?.place, Vec::new()))),
        Item::Face(_, _, face) => {
            let (_, _, topology) = entity.shape()?;
            entity.app()?.read(|session| {
                let surface = topology.faces.get(face as usize).map(|face| face.surface as usize);
                match surface.and_then(|number| session.shapes.surfaces.get(number)) {
                    Some(Surface::Plane { .. }) => {
                        let (place, area) = session.kernel.area_of_face(&session.shapes, &topology, face)?;
                        Ok((place, area.borders))
                    }
                    _ => Err(not_flat()),
                }
            })
        }
        _ => Err(not_flat()),
    }
}

fn not_flat() -> Error {
    Error::refused("a sketch needs a planar face or plane")
}

/// The line under an axis, a straight edge or a line of a sketch. It runs from the start to the end.
pub(crate) fn straight(entity: &Base, home: ComponentId) -> Result<Axis> {
    let place = between(entity, home)?;
    let line = if let Item::Axis(id) = *entity.item() {
        Some(entity.app()?.read(|session| Ok(session.axis(id)?.line))?)
    } else {
        curve(entity)?.filter(|segment| matches!(segment.curve, Curve::Line { .. })).and_then(|segment| {
            let direction = (segment.end_point() - segment.start_point()).unit()?;
            Some(Axis { origin: segment.start_point(), direction })
        })
    };
    let line = line.ok_or_else(|| Error::refused(format!("the {} is no straight line", entity.class().name)))?;
    if place == Matrix::IDENTITY {
        return Ok(line);
    }
    let direction = place.vector(line.direction).unit().ok_or_else(not_moved)?;
    Ok(Axis { origin: place.point(line.origin), direction })
}

fn not_moved() -> Error {
    Error::broken("a line or curve cannot be moved from one component into another one")
}

/// A point of a sketch, a corner of a body, a construction point, or any point in space.
pub(crate) fn spot(entity: &Base, home: ComponentId) -> Result<Vec3> {
    if let Item::Point(_) = *entity.item() {
        return entity.mm();
    }
    let place = between(entity, home)?;
    let point = match *entity.item() {
        Item::ConstructionPoint(id) => entity.app()?.read(|session| Ok(session.point(id)?.place)),
        Item::Corner(..) => crate::BRepVertex::of(&entity.seen_through(&[])).geometry()?.mm(),
        Item::SketchPoint(id, number) => entity.app()?.read(|session| {
            let sketch = session.sketch(id)?;
            Ok(sketch.place.point(place_of(&sketch.drawing, number)?))
        }),
        _ => Err(Error::refused(format!("the {} is no point", entity.class().name))),
    }?;
    Ok(place.point(point))
}

/// A curve of a sketch or an edge, as a path of one piece.
pub(crate) fn run(entity: &Base, home: ComponentId) -> Result<Vec<Segment>> {
    let place = between(entity, home)?;
    let Some(segment) = curve(entity)? else {
        return Err(Error::refused(format!("a {} is no path", entity.class().name)));
    };
    let moved = if place == Matrix::IDENTITY { Some(segment) } else { segment.moved(&place) };
    Ok(vec![moved.ok_or_else(not_moved)?])
}

/// The curve of an edge or of a sketch.
fn curve(entity: &Base) -> Result<Option<Segment>> {
    Ok(match *entity.item() {
        Item::SketchCurve(id, curve) => Some(drawn(entity, id, curve)?),
        Item::Edge(_, _, edge) => Some(pick(&entity.shape()?.2.edges, edge as usize)?.curve),
        _ => None,
    })
}

/// A curve of a sketch, where it lies in the component.
pub(crate) fn drawn(entity: &Base, sketch: SketchId, curve: u32) -> Result<Segment> {
    entity.app()?.read(|session| {
        let node = session.sketch(sketch)?;
        let Frame { origin, x, y, z } = node.place;
        let segment = session.kernel.segment(&node.drawing, curve)?;
        let moved = segment.moved(&Matrix { x, y, z, origin });
        moved.ok_or_else(|| Error::broken("a curve cannot be moved into the component of its sketch"))
    })
}

impl Base {
    /// Takes the coordinates of its component to those in which it is seen and in which it answers: those of the component
    /// where its way through occurrences begins. That is mostly the root, but not always, and without a way its own. Two
    /// things may so have different ones: what brings them together asks `Session::between_seen`.
    pub(crate) fn outwards(&self, session: &Session) -> Result<Matrix> {
        session.path_matrix(self.through())
    }
}

/// Takes the coordinates of the component to which something belongs to those of `home`. What is seen through occurrences
/// stands where they put it, anything else where its component does.
pub(crate) fn between(entity: &Base, home: ComponentId) -> Result<Matrix> {
    let from = owner(entity)?;
    entity.app()?.read(|session| session.between(from, entity.through(), home))
}

/// An outline where a matrix puts it. Its borders lie in the coordinates of the frame and stay as they are, so the matrix
/// may only move and turn.
pub(crate) fn put(frame: &Frame, place: &Matrix) -> Result<Frame> {
    if *place == Matrix::IDENTITY {
        return Ok(*frame);
    }
    let moves = place.even_scale().is_some_and(|scale| (scale - 1.0).abs() < 1e-9);
    let put = Frame::new(place.point(frame.origin), place.vector(frame.z), place.vector(frame.x));
    put.filter(|_| moves).ok_or_else(|| {
        Error::refused(
            "the profile belongs to a component that stands scaled or mirrored beside the one of the feature",
        )
    })
}

/// The component to which something belongs.
pub(crate) fn owner(entity: &Base) -> Result<ComponentId> {
    let thing = match *entity.item() {
        Item::Face(id, ..) | Item::Edge(id, ..) | Item::Corner(id, ..) => Thing::Body(id),
        Item::SketchCurve(id, _) | Item::SketchPoint(id, _) => Thing::Sketch(id),
        _ => match entity.thing() {
            Ok(thing) => thing,
            Err(_) => return Err(Error::argument(format!("a {} cannot be used here", entity.class().name))),
        },
    };
    entity.app()?.read(|session| session.owner(thing))
}

/// For features. Only of a combine whose tools are all lost it is known what Fusion does.
pub(crate) fn not_lost(entity: &Base) -> Result<()> {
    if entity.is_lost()? {
        return Err(entity.missing("a feature with the answer of BRepBodies.add after finishEdit", "fusion"));
    }
    Ok(())
}

/// For what cannot use anything from another component or seen through an occurrence yet.
pub(crate) fn lies_in(entity: &Base, home: ComponentId) -> Result<()> {
    not_lost(entity)?;
    if owner(entity)? == home && entity.through().is_empty() {
        return Ok(());
    }
    Err(entity.missing(&format!("the place of a {} of another component", entity.class().name), "fusion"))
}

/// The same thing, seen through an occurrence of its component. Refused when it stands in another component.
pub(crate) fn seen_in(entity: &Base, occurrence: &Occurrence) -> Result<Base> {
    let (thing, path) = (entity.thing()?, [&occurrence.path()?[..], entity.through()].concat());
    entity.app()?.read(|session| {
        let last = path.last().ok_or_else(|| Error::broken("an occurrence without a path"))?;
        if session.occurrence(*last)?.component == session.owner(thing)? {
            return Ok(());
        }
        Err(Error::refused(format!("{} does not stand in {}", session.name(thing)?, session.path_name(&path)?)))
    })?;
    Ok(entity.seen_through(&path))
}
