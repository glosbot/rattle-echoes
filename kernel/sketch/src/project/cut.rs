// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the plane of a sketch goes through: curves of bodies, points of edges, and the line of another plane.

use super::{ALONG, Model, Part, Piece, Taken, checked, stands};
use crate::plane::{REACH, TOUCH, flat, line, seen_from};
use body::{Crossings, Trimmed, together};
use geom::crossing::{Area, curve_and_surface};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// A flat face this near to the plane lies in it, in millimetres: the limit of `geom` for surfaces that touch.
const IN_IT: f64 = geom::crossing::TOUCH;

/// Where a curve only touches a plane, the place along it is known no better than this, in millimetres.
const LOOSE: f64 = 1e-3;

/// The curves in which the plane of a sketch cuts a body, a solid or a surface body, and the points in which it only
/// touches it. A solid gives closed outlines, whose areas [`areas`](crate::areas) finds. A face that lies in the plane
/// gives its border, and so does an edge that lies in it: a body that stands on the plane leaves its foot there.
///
/// Lines, circles and ellipses are exact; every other curve is a spline at most 0.000001 mm beside the true one. No
/// curves when the plane misses the body. Refused where it cannot be settled whether a face meets the plane, as when it runs
/// just about 0.000001 mm beside it; the text names the place.
pub fn cut_body(model: &Model, place: &Frame) -> Result<Taken> {
    cut_faces(model, &model.all_faces(), place)
}

/// As [`cut_body`], for some faces alone, by their numbers. Refused too for a face that the body does not have.
pub fn cut_faces(model: &Model, faces: &[u32], place: &Frame) -> Result<Taken> {
    stands(place)?;
    let (mut lying, mut others) = (Vec::new(), Vec::new());
    for &number in faces {
        let is_in = match model.surface(model.face(number)?)? {
            Surface::Plane { frame } => lies_in(place, model, frame, number)?,
            _ => false,
        };
        if is_in { lying.push(number) } else { others.push(number) }
    }
    let plane = Area::whole(Surface::Plane { frame: *place });
    let trimmed = Trimmed::new(model.shapes, model.body, model.topology, Some(&others))?;
    let (pieces, points) = trimmed.crossed(&plane)?;
    let Crossings { wires, points } = together(pieces, points);
    let mut curves = Vec::new();
    for number in model.edges_of(&lying)? {
        curves.push(Piece { shape: laid(place, model.edge(number)?)?, of: vec![Part::Edge(number)] });
    }
    for piece in wires.into_iter().flat_map(|wire| wire.pieces) {
        let of = piece.faces.iter().map(|&face| Part::Face(face)).collect();
        curves.push(Piece { shape: laid(place, &piece.curve)?, of });
    }
    let point = |p: Vec3| Piece { shape: Vec3 { z: 0.0, ..place.local(p) }, of: Vec::new() };
    let mut points: Vec<_> = points.into_iter().map(point).collect();
    points.extend(touched(model, &others, place, &curves)?);
    Ok(Taken::new(curves, points))
}

/// The corners and the places of edges with which some faces only touch the plane of the sketch: those that lie on no curve
/// of the cut.
fn touched(model: &Model, faces: &[u32], place: &Frame, curves: &[Piece<Segment>]) -> Result<Vec<Piece<Vec3>>> {
    let plane = Area::whole(Surface::Plane { frame: *place });
    let mut points = Vec::new();
    for number in model.edges_of(faces)? {
        let edge = model.edge(number)?;
        let (low, high) = seen_from(place, edge).bounds();
        if low.z > IN_IT || high.z < -IN_IT {
            continue;
        }
        let of = vec![Part::Edge(number)];
        for end in [edge.start_point(), edge.end_point()].map(|end| place.local(end)) {
            if end.z.abs() <= IN_IT {
                points.push(Piece { shape: Vec3 { z: 0.0, ..end }, of: of.clone() });
            }
        }
        for hit in curve_and_surface(edge, &plane).map_err(Error::refused)?.places {
            if hit.touches {
                points.push(Piece { shape: Vec3 { z: 0.0, ..place.local(hit.point) }, of: of.clone() });
            }
        }
    }
    let is_on = |p: Vec3, curve: &Segment| (curve.curve.point(curve.nearest(p)) - p).length() <= LOOSE;
    points.retain(|point| !curves.iter().any(|curve| is_on(point.shape, &curve.shape)));
    Ok(points)
}

/// Where edges of a body go through the plane of a sketch or touch it, as points, and what of them lies in it, as curves.
/// By their numbers; refused for one that the body does not have.
pub fn cut_edges(model: &Model, edges: &[u32], place: &Frame) -> Result<Taken> {
    let curves = edges.iter().map(|&edge| Ok((model.edge(edge)?, Part::Edge(edge)))).collect::<Result<Vec<_>>>()?;
    cut_all(place, &curves)
}

/// As [`cut_edges`], for any curves in space.
pub fn cut_curves(curves: &[Segment], place: &Frame) -> Result<Taken> {
    let curves: Vec<_> = curves.iter().zip(0..).map(|(curve, number)| (curve, Part::Curve(number))).collect();
    cut_all(place, &curves)
}

/// The line in which another plane, z = 0 of `other`, meets the plane of a sketch, in the coordinates of the sketch. A
/// plane has no end, so the caller says how long the line shall be; its middle is the place nearest to the origin of
/// `other`.
///
/// Refused for planes beside each other and for a length that is not above 0.
pub fn cut_plane(place: &Frame, other: &Frame, length: f64) -> Result<Segment> {
    stands(place)?;
    stands(other)?;
    if !(length > 0.0 && length <= REACH) {
        return Err(Error::refused(format!("the line of a plane needs a length above 0 and not above {REACH:e} mm")));
    }
    let at = place.local(other.origin);
    let normal = Vec3::new(other.z.dot(place.x), other.z.dot(place.y), other.z.dot(place.z));
    let slope = Vec3 { z: 0.0, ..normal };
    let steep = slope.length();
    if steep <= ALONG {
        return Err(Error::refused("the plane runs beside that of the sketch and never meets it"));
    }
    // From the origin of the other plane to the nearest place on both: in the other plane, square to the line
    let middle = Vec3 { z: 0.0, ..at } + slope * (at.z * normal.z / (steep * steep));
    let way = Vec3::new(-slope.y, slope.x, 0.0) / steep;
    line(middle - way * (length / 2.0), middle + way * (length / 2.0))
}

fn cut_all(place: &Frame, curves: &[(&Segment, Part)]) -> Result<Taken> {
    stands(place)?;
    let plane = Area::whole(Surface::Plane { frame: *place });
    let (mut found, mut points) = (Vec::new(), Vec::new());
    for &(curve, part) in curves {
        checked(curve)?;
        let common = curve_and_surface(curve, &plane).map_err(Error::refused)?;
        for (from, to) in common.along {
            let (start, end) = if curve.start <= curve.end { (from, to) } else { (to, from) };
            let piece = Segment { curve: curve.curve.clone(), start, end };
            found.push(Piece { shape: laid(place, &piece)?, of: vec![part] });
        }
        points.extend(common.places.iter().map(|hit| {
            let shape = Vec3 { z: 0.0, ..place.local(hit.point) };
            Piece { shape, of: vec![part] }
        }));
    }
    Ok(Taken::new(found, points))
}

/// Whether a flat face lies in the plane of the sketch, with all of its edges.
fn lies_in(place: &Frame, model: &Model, plane: &Frame, face: u32) -> Result<bool> {
    // Quick for nearly all faces; which side it looks to does not matter
    if plane.z.cross(place.z).length() > 1e-3 {
        return Ok(false);
    }
    for edge in model.edges_of(&[face])? {
        let (low, high) = seen_from(place, model.edge(edge)?).bounds();
        if low.z.abs().max(high.z.abs()) > IN_IT {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A curve that lies in the plane of the sketch, in its coordinates.
fn laid(place: &Frame, curve: &Segment) -> Result<Segment> {
    flat(&seen_from(place, curve)).ok_or_else(|| {
        let Vec3 { x, y, z } = curve.start_point();
        Error::broken(format!(
            "a curve of the cut leaves the plane by more than {TOUCH} mm near ({x:.4}, {y:.4}, {z:.4})"
        ))
    })
}
