// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points that only help.

use super::best::heights;
use super::{MEETS, PARALLEL, mm, nearest_places, sound, straight, where_two_planes_meet};
use crate::checks::finite;
use body::Topology;
use geom::crossing::{Area, curve_and_curve, curve_and_surface};
use geom::curve_tools::{Shape, near};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// The centre of a ball or of a ring. Refused for all other surfaces.
pub fn centre_of(surface: &Surface) -> Result<Vec3> {
    match surface {
        Surface::Sphere { frame, .. } | Surface::Torus { frame, .. } => Ok(frame.origin),
        Surface::Plane { .. } => Err(Error::refused("a flat face has no centre of its own")),
        Surface::Cylinder { .. } | Surface::Cone { .. } => {
            Err(Error::refused("a cylinder or a cone has an axis, but no centre on it"))
        }
        Surface::Spline(_) => Err(Error::refused("a free surface has no centre")),
    }
}

/// The centre of a circle or an ellipse, also of a piece of one. Refused for lines and splines.
pub fn centre_of_curve(curve: &Curve) -> Result<Vec3> {
    match curve {
        Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => Ok(frame.origin),
        Curve::Line { .. } => Err(Error::refused("a line has no centre")),
        Curve::Spline(_) => Err(Error::refused("a free curve has no centre")),
    }
}

/// Where a cone comes to its tip, also when the face ends before it. Refused for all other surfaces.
pub fn tip_of(surface: &Surface) -> Result<Vec3> {
    match surface {
        Surface::Cone { frame, radius, half_angle } if half_angle.tan().abs() > PARALLEL => {
            Ok(frame.origin - frame.z * (radius / half_angle.tan()))
        }
        _ => Err(Error::refused("only a cone has a tip")),
    }
}

/// The corner of a body that is nearest to a point, the first one of several that are equally near. Refused for a body
/// without corners, such as a ball or a cylinder.
pub fn corner_near(topology: &Topology, at: Vec3) -> Result<Vec3> {
    let far = |corner: &&Vec3| (**corner - at).length();
    let nearest = topology.corners.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.copied().ok_or_else(|| Error::refused("the body has no corner"))
}

/// Where two edges meet. A straight edge goes on beyond its ends, any other one does not.
///
/// Refused, with numbers: edges that miss each other, that are parallel or run along each other, and curves that meet in
/// several places, unless only one of them lies on the pieces themselves.
pub fn where_edges_meet(one: &Segment, other: &Segment) -> Result<Vec3> {
    if let (Some((p, a)), Some((q, b))) = (straight(one), straight(other)) {
        if !(finite(p) && finite(q)) {
            return Err(Error::argument("an edge that is not finite"));
        }
        let Some([on_one, on_other]) = nearest_places([p, a], [q, b]) else {
            let way = q - p;
            let gap = (way - a * way.dot(a)).length();
            return Err(Error::refused(format!("the two edges are parallel, {} mm apart, and do not meet", mm(gap))));
        };
        return met(on_one, on_other);
    }
    let long = [longer(one, other), longer(other, one)];
    let common = curve_and_curve(&long[0], &long[1]).map_err(Error::limit)?;
    if !common.along.is_empty() {
        return Err(Error::refused("the two edges run along each other and meet in no single place"));
    }
    let mut points: Vec<Vec3> = Vec::new();
    for place in &common.places {
        if points.iter().all(|known| (*known - place.point).length() > MEETS) {
            points.push(place.point);
        }
    }
    if points.is_empty() {
        let near = near(Shape::Curve(&long[0]), Shape::Curve(&long[1]))?;
        let spot = near.nearest().ok_or_else(|| Error::broken("two edges without a distance"))?;
        return met(spot.points[0], spot.points[1]);
    }
    let on = |edge: &Segment, p: Vec3| (edge.curve.point(edge.nearest(p)) - p).length() <= MEETS;
    let both: Vec<Vec3> = points.iter().copied().filter(|p| on(one, *p) && on(other, *p)).collect();
    match (&points[..], &both[..]) {
        ([only], _) | (_, [only]) => Ok(*only),
        _ => {
            let count = points.len();
            let places: Vec<String> = points.iter().map(|p| format!("({} {} {})", p.x, p.y, p.z)).collect();
            Err(Error::refused(format!("the two edges meet in {count} places: {}", places.join(", "))))
        }
    }
}

/// The middle between two places that are the same but for what the edges of a body may be off.
fn met(one: Vec3, other: Vec3) -> Result<Vec3> {
    let gap = (one - other).length();
    if gap > MEETS {
        return Err(Error::refused(format!("the two edges miss each other by {} mm", mm(gap))));
    }
    Ok((one + other) * 0.5)
}

/// A straight edge as far as it can meet another one; any other edge as it is.
fn longer(edge: &Segment, other: &Segment) -> Segment {
    if !matches!(edge.curve, Curve::Line { .. }) {
        return edge.clone();
    }
    // Nothing of the other one is farther from its start than it is long
    let (middle, reach) = (edge.curve.nearest(other.start_point()), other.length() + 1.0);
    let ends = [edge.start.min(edge.end).min(middle - reach), edge.start.max(edge.end).max(middle + reach)];
    Segment { curve: edge.curve.clone(), start: ends[0], end: ends[1] }
}

/// The point that three planes share. Refused, with numbers, when two are parallel or when all three run along one line.
pub fn where_planes_meet(planes: [&Frame; 3]) -> Result<Vec3> {
    let mut pairs = [(0, 1, 2), (0, 2, 1), (1, 2, 0)];
    for plane in planes {
        sound(plane)?;
    }
    for &(a, b, _) in &pairs {
        where_two_planes_meet(planes[a], planes[b])?;
    }
    // The line of the two that cross most steeply is the surest
    let steep = |&(a, b, _): &(usize, usize, usize)| planes[a].z.cross(planes[b].z).length();
    pairs.sort_by(|p, q| steep(q).total_cmp(&steep(p)));
    let (a, b, c) = pairs[0];
    let line = where_two_planes_meet(planes[a], planes[b])?;
    let (third, sine) = (planes[c], line.direction.dot(planes[c].z));
    let before = (third.origin - line.origin).dot(third.z);
    if sine.abs() < PARALLEL {
        let text = if before.abs() <= MEETS {
            "the three planes share a whole line, not one point".to_string()
        } else {
            format!("the line of two of the planes runs beside the third one, {} mm away from it", mm(before.abs()))
        };
        return Err(Error::refused(text));
    }
    Ok(line.origin + line.direction * (before / sine))
}

/// Where an edge goes through a plane or touches it, in walking order. A straight edge goes on beyond its ends and has one
/// such place; any other edge counts only as far as it goes.
///
/// Refused, with the distance: an edge beside the plane; and an edge that lies in it, wholly or in part.
pub fn where_edge_meets(edge: &Segment, plane: &Frame) -> Result<Vec<Vec3>> {
    sound(plane)?;
    if let Some((p, way)) = straight(edge) {
        let (before, sine) = ((plane.origin - p).dot(plane.z), way.dot(plane.z));
        if !finite(p) {
            return Err(Error::argument("an edge that is not finite"));
        }
        if sine.abs() >= PARALLEL {
            return Ok(vec![p + way * (before / sine)]);
        }
        return Err(if before.abs() <= MEETS {
            Error::refused("the edge lies in the plane and meets it in no single place")
        } else {
            Error::refused(format!("the edge runs beside the plane, {} mm away from it", mm(before.abs())))
        });
    }
    let area = Area::whole(Surface::Plane { frame: *plane });
    let mut common = curve_and_surface(edge, &area).map_err(Error::limit)?;
    if !common.along.is_empty() {
        return Err(Error::refused("the edge lies in the plane, wholly or in part, and meets it in no single place"));
    }
    if common.places.is_empty() {
        let [low, high] = heights(edge, plane).map(|(height, _)| height);
        let gap = low.abs().min(high.abs());
        return Err(Error::refused(format!("the edge stays {} mm away from the plane", mm(gap))));
    }
    let backwards = edge.end < edge.start;
    common.places.sort_by(|a, b| if backwards { b.t.total_cmp(&a.t) } else { a.t.total_cmp(&b.t) });
    let mut points: Vec<Vec3> = Vec::new();
    for place in common.places {
        if points.iter().all(|known| (*known - place.point).length() > MEETS) {
            points.push(place.point);
        }
    }
    Ok(points)
}
