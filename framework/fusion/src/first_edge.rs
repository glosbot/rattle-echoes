// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! With which edge Fusion begins the list of the edges at the end of an extrusion. Models take such an edge by its number.
//!
//! Nobody has written it down. Seven meshes that came out of Fusion show it at 42 towers over squares, each bevelled at
//! the edge of one number: two lenses of one square, one of two by two squares that touch and four of three by three. The
//! edges go around counter-clockwise, seen from above. They begin
//!
//! - over the line that was drawn last, for a rectangle that stands alone. That is the one that closes it.
//! - opposite to the edge on which a rectangle that was drawn later has a line, for one that touches others. If several
//!   edges have such a line, the last line counts.
//!
//! The files show only rectangles, extruded upwards into new bodies without a taper. For everything else the list begins
//! as our kernel makes it, and that says nothing about Fusion.

use crate::entity::put;
use crate::outline::Outline;
use crate::{App, Base, Item, Result};
use design::{BodyId, ComponentId};
use geom::{Frame, Segment};
use num::Vec3;
use sketch::{Area, CurveKind, Drawing};
use std::rc::Rc;

/// Two points that are closer than this, in millimetres, are one.
const SAME: f64 = 1e-6;

/// The first edge of one flat face, in the coordinates of its body.
pub(crate) struct FirstEdge {
    /// The surface on which the face lies.
    pub surface: u32,
    /// The centre of the face.
    pub centre: Vec3,
    /// The middle of the edge.
    pub middle: Vec3,
}

/// Where the edges begin on the faces of a new body, with the version of the body for which that holds.
pub(crate) type FirstEdges = (u32, Rc<[FirstEdge]>);

impl FirstEdge {
    /// The one at the end of an area that is extruded to `end`, the plane of the area moved there. None where the files
    /// of Fusion do not show it.
    pub(crate) fn over(drawing: &Drawing, area: &Area, end: &Frame, surface: u32) -> Option<FirstEdge> {
        let middle = first_side(drawing, area)?;
        Some(FirstEdge { surface, centre: end.point(area.centre), middle: end.point(middle) })
    }

    pub(crate) fn is_of(&self, face: &body::Face) -> bool {
        self.surface == face.surface && (self.centre - face.centre).length() < SAME
    }

    pub(crate) fn is_at(&self, edge: &Segment) -> bool {
        (self.middle - middle(edge)).length() < SAME
    }
}

/// Remembers them for the new bodies that an extrusion has just made of these parts, the last ones of the component. Each
/// outline has the surface of its end, at this height above it. A part has one of its own only where it touches no other
/// part: those that touch have one together, and for it the files show no first edge.
pub(crate) fn keep_first_edges(
    app: &App,
    (component, bodies): (ComponentId, usize),
    parts: &[Base],
    outlines: &[Outline],
    ends: &[u32],
    height: f64,
) -> Result<()> {
    app.change(|session| {
        let mut edges = Vec::new();
        for part in parts {
            let Item::Area(id) = *part.item() else { continue };
            let areas = session.areas(id.sketch)?;
            let Some(area) = areas.get(id.index as usize) else { continue };
            let sketch = session.sketch(id.sketch)?;
            let seen = session.between(sketch.component, part.through(), component)?;
            let place = put(&area.place_in(&sketch.place), &seen)?;
            let centre = place.point(area.centre);
            let own = outlines.iter().zip(ends).find(|(outline, _)| (outline.centre - centre).length() < SAME);
            let Some((_, surface)) = own else { continue };
            let end = Frame { origin: place.point(Vec3::Z * height), ..place };
            edges.extend(FirstEdge::over(&sketch.drawing, area, &end, *surface));
        }
        let edges: Rc<[FirstEdge]> = edges.into();
        let made: Vec<BodyId> = session.component(component)?.bodies.iter().rev().take(bodies).copied().collect();
        for body in made {
            app.keep_first_edges(body, session.body(body)?.version, edges.clone());
        }
        Ok(())
    })
}

/// The middle of the side of a rectangle over which the first edge lies.
fn first_side(drawing: &Drawing, area: &Area) -> Option<Vec3> {
    let [border] = &area.borders[..] else { return None };
    if border.len() != 4 || area.place != Frame::WORLD {
        return None;
    }
    let middles: Vec<Vec3> = border.iter().map(|(_, side)| middle(side)).collect();
    // The lines on each side, in the order in which they were drawn.
    let lines: Vec<Vec<usize>> = middles.iter().map(|middle| lines_at(drawing, *middle)).collect();
    let own = |first: usize| first..first + 4;
    let around = |first: usize| lines.iter().all(|lines| lines.iter().any(|line| own(first).contains(line)));
    let candidates = lines[0].iter().flat_map(|&line| line.saturating_sub(3)..=line);
    let last = candidates.filter(|&first| is_ring(drawing, first) && around(first)).max()? + 3;
    let (line, side) = (0..4).filter_map(|side| Some((*lines[side].last()?, side))).max()?;
    Some(middles[if line > last { (side + 2) % 4 } else { side }])
}

/// The middle of a straight edge.
fn middle(edge: &Segment) -> Vec3 {
    (edge.start_point() + edge.end_point()) * 0.5
}

/// Whether these four lines run around from corner to corner.
fn is_ring(drawing: &Drawing, first: usize) -> bool {
    let ends = |at: usize| match drawing.curves.get(first + at % 4)?.kind {
        CurveKind::Line { start, end } => Some([start, end]),
        _ => None,
    };
    (0..4).all(|at| matches!((ends(at), ends(at + 1)), (Some([_, end]), Some([start, _])) if end == start))
}

/// The numbers of the lines that go through a point, in rising order.
fn lines_at(drawing: &Drawing, point: Vec3) -> Vec<usize> {
    let goes_through = |start: Vec3, end: Vec3| {
        let along = end - start;
        let part = (point - start).dot(along) / along.dot(along);
        part > 0.0 && part < 1.0 && (start + along * part - point).length() < SAME
    };
    let lines = drawing.curves.iter().enumerate().filter(|(_, curve)| match curve.kind {
        CurveKind::Line { start, end } if !curve.construction => {
            let ends = [start, end].map(|end| drawing.points.get(end as usize).copied());
            matches!(ends, [Some(start), Some(end)] if goes_through(start, end))
        }
        _ => false,
    });
    lines.map(|(number, _)| number).collect()
}
