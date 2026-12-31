// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas pushed along the normal of their plane.

mod extrusion;
pub(crate) mod lean;
mod limit;
mod meet;
mod net;
mod ruled;
mod settle;
mod shadow;
mod sheet;
mod side;
mod thin;
mod track;
mod walk;

use crate::checks::is_left_handed;
use crate::moved::store;
use crate::outline::plain;
use crate::outline::{Outline, SAME, closed, joined};
use crate::taper::{Parts, grown, leaning, parts, widest};
use body::{Body, Border, Mesh, Shapes};
pub use extrusion::{Extrusion, Start, Until, extrusion};
use geom::{Curve, DISTANCE, Frame, Segment, SplineSurface, Surface};
use lean::{Rise, lean};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;
pub use thin::Thin;

/// Outlines pushed along the normal of their sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct Extrude<'a> {
    /// Places the plane of the outlines: its x, y and z in the coordinates of the body. Right-handed for a solid.
    pub place: Frame,
    /// The borders of one area, the outer one counter-clockwise and holes clockwise, or open outlines when `solid` is
    /// false. Gaps in a border are closed as `area2d::closed` does it, up to 0.00005 mm; larger ones are refused. Where
    /// a line and its neighbour do not meet, the corner is the end of the neighbour, and the wall of the line stays in
    /// the plane of the given line beside it. Only with a taper the line is turned to the corner.
    pub borders: &'a [sketch::Border],
    /// One end, in millimetres along the normal, z of `place`.
    pub start: f64,
    /// The other end. The two may come in any order; the plane of the outlines may lie between them or outside.
    pub end: f64,
    /// How far the sides lean outwards on the way to `start` and to `end`, as angles in radians below a quarter turn; 0
    /// is straight. The body has the size of the outlines in their plane, or at `start` when the plane lies outside.
    pub taper: [f64; 2],
    /// False leaves the ends open and gives a surface body. Its faces look to the right of the way along the outline.
    /// With a taper an open outline ends where the ways square to its ends lead.
    pub solid: bool,
}

/// The extruded body. Neighbouring pieces of a border on the same surface give one face. To end at a face, extrude past
/// it and `split` there. Refused when the ends lie less than 1e-6 mm apart, and when outlines cross themselves or each
/// other; those of a surface body may not even touch. Lines leave planes and circles cylinders, or cones with a taper;
/// behind ellipses and splines come spline surfaces from end to end.
///
/// With a taper every side moves outwards, or inwards, and goes on until it crosses its neighbours: corners stay sharp.
/// A side goes on behind its ends on its own curve. Sides that become shorter vanish on the way, their neighbours go on
/// until they cross, and where walls meet, the outline falls into parts or grows together. Refused is a taper after which
/// nothing is left before the end, one with which two neighbours do not cross any more, and one with which the walls of
/// an open outline run into each other.
pub fn extrude(shapes: &mut Shapes, step: &Extrude) -> Result<Body> {
    let (low, high) = (step.start.min(step.end), step.start.max(step.end));
    if !(high - low > SAME && (high - low).is_finite()) {
        return Err(Error::refused(format!("an extrusion from {} to {} has no height", step.start, step.end)));
    }
    crate::checks::sized("an extrusion", &[step.start, step.end])?;
    let place = &step.place;
    if step.solid && is_left_handed(place) {
        return Err(Error::argument("a solid in a left-handed frame would be turned inside out"));
    }
    let parts = parts(step, low, high)?;
    let Parts { levels, tapers, own } = &parts;
    let leans = levels.iter().any(|(_, by)| *by != 0.0);
    // Facets that fit the outline are too coarse where it has grown.
    let borders = if step.solid { closed(step.borders)? } else { joined(step.borders)? };
    if leans && (!step.solid || !borders.iter().flatten().all(|(_, piece)| plain(piece))) {
        return leaned(shapes, step, &borders, &parts);
    }
    let wider = levels.iter().map(|(_, by)| widest(&borders, *by)).fold(1.0, f64::max);
    let outline = if !step.solid {
        Outline::wall(&borders, place)?
    } else if wider > 1.0 {
        Outline::even(&borders, place, DISTANCE / wider)?
    } else {
        Outline::new(&borders, place)?
    };

    let sections = levels.iter().map(|(_, by)| grown(&outline, *by)).collect::<Result<Option<Vec<_>>>>()?;
    let Some(sections) = sections else { return leaned(shapes, step, &borders, &parts) };

    // The wall of a line lies in the plane of the given one, also when closing a gap has turned it. So two walls on one
    // line of a sketch stay one face, whatever each of them meets at its end.
    let given: Vec<&Segment> = step.borders.iter().flatten().map(|(_, piece)| piece).collect();
    let mut mesh = Mesh::default();
    let above = outline.points.len() as u32;
    let level = |height: f64| Frame { origin: place.point(Vec3::Z * height), ..*place };
    for (k, (points, triangles)) in sections.into_iter().enumerate() {
        let height = levels[k].0;
        mesh.points.extend(points.iter().map(|p| place.point(Vec3::new(p.x, p.y, height))));
        if step.solid && (k == 0 || k == tapers.len()) {
            let up = above * k as u32;
            let turned = |[a, b, c]: [u32; 3]| if k == 0 { [c, b, a] } else { [a + up, b + up, c + up] };
            mesh.triangles.extend(triangles.into_iter().map(turned));
            mesh.surfaces.resize(mesh.triangles.len(), shapes.number(Surface::Plane { frame: level(height) }));
        }
    }
    for (k, taper) in tapers.iter().enumerate() {
        let (from, to) = (levels[k].0, levels[k + 1].0);
        let mut surfaces = Vec::new();
        for side in &outline.sides {
            let surface = if *taper == 0.0 {
                let is_line = matches!(side.piece.curve, Curve::Line { .. });
                let piece = if is_line { given[side.number] } else { &side.piece };
                swept(&level(from), piece, to - from)?
            } else {
                leaning(&level(*own), &side.piece, *taper, from >= *own)?
            };
            surfaces.push(shapes.number(surface));
            for ends in side.points.windows(2) {
                let [a, b] = [ends[0], ends[1]].map(|point| point + above * k as u32);
                mesh.triangles.extend([[a, b, b + above], [a, b + above, a + above]]);
            }
            mesh.surfaces.resize(mesh.triangles.len(), surfaces[surfaces.len() - 1]);
        }
        for (i, side) in outline.sides.iter().enumerate() {
            let (a, b) = (surfaces[i], surfaces[side.next]);
            let corner = (side.points[side.points.len() - 1] + above * k as u32) as usize;
            let is_beside = |number: u32| {
                let surface = &shapes.surfaces[number as usize];
                matches!(surface, Surface::Plane { .. }) && surface.nearest(mesh.points[corner]).distance.abs() > SAME
            };
            if a != b && (side.touches(&outline.sides[side.next]) || is_beside(a) || is_beside(b)) {
                let ends = [mesh.points[corner], mesh.points[corner + above as usize]];
                store(shapes, Border { surfaces: [a.min(b), a.max(b)], curve: straight(ends)? });
            }
        }
    }
    if step.solid {
        mesh.check().map_err(|why| Error::broken(format!("extrude: {why}")))?;
    }
    Ok(Body { mesh, solid: step.solid })
}

/// The body whose sides vanish, meet or lie on ellipses and splines, or that has no ends.
fn leaned(shapes: &mut Shapes, step: &Extrude, borders: &[sketch::Border], parts: &Parts) -> Result<Body> {
    let Parts { levels, tapers, own } = parts;
    let place = Frame { origin: step.place.point(Vec3::Z * *own), ..step.place };
    let outline = if step.solid { Outline::new(borders, &place)? } else { Outline::wall(borders, &place)? };
    let (mut heights, mut speeds) = ([0.0; 2], [0.0; 2]);
    for (ends, taper) in levels.windows(2).zip(tapers) {
        let up = usize::from(ends[0].0 >= *own);
        (heights[up], speeds[up]) = (ends[1].0 - ends[0].0, taper.tan());
    }
    let speeds = |_: usize| speeds;
    lean(
        shapes,
        &outline,
        &Rise { place: &place, shift: Vec2::ZERO, heights, speeds: &speeds, solid: step.solid, closes: false },
    )
}

/// The surface that a piece of an outline leaves behind on its way up. It depends on the curve alone and not on the way
/// the piece is walked, so the bodies on both sides of a curve get the same one.
pub(crate) fn swept(place: &Frame, piece: &Segment, height: f64) -> Result<Surface> {
    swept_along(place, piece, Vec3::Z * height)
}

/// The same along any way, given in the axes of `place`.
pub(crate) fn swept_along(place: &Frame, piece: &Segment, way: Vec3) -> Result<Surface> {
    let upright = way.x == 0.0 && way.y == 0.0;
    match &piece.curve {
        Curve::Line { origin, direction } => {
            let across = if upright { direction.cross(Vec3::Z) } else { direction.cross(way * way.z.signum()) };
            let frame = Frame::new(place.point(*origin), place.vector(across), place.vector(*direction));
            Ok(Surface::Plane { frame: frame.ok_or_else(|| Error::refused("a line of the outline has no direction"))? })
        }
        Curve::Circle { frame, radius } if upright => {
            Ok(Surface::Cylinder { frame: Frame { origin: place.point(frame.origin), ..*place }, radius: *radius })
        }
        curve => {
            let (start, end) = if let Curve::Spline(spline) = curve { spline.domain() } else { (0.0, TAU) };
            let whole = Segment { curve: curve.clone(), start, end }.to_spline();
            let space = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
            Ok(Surface::Spline(Arc::new(SplineSurface::extruded(&whole.moved(&space), place.vector(way)))))
        }
    }
}

pub(crate) fn straight([a, b]: [Vec3; 2]) -> Result<Segment> {
    let direction = (b - a).unit().ok_or_else(|| Error::broken("an edge without length"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}
