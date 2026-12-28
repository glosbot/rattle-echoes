// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Small helpers that many examples need: outlines, blocks and rods, and lines and points that one can see.

use echoes_kernel::{
    Body, Error, Frame, Mesh, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    sketch::Border,
    solid::{End, Extrude, PathCorners, Pipe, PipeSection, cone, extrude, pipe, sphere},
};
use std::f64::consts::{FRAC_PI_2, TAU};

/// A point in the plane of a sketch.
pub fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// The plane at this height, with the axes of space.
pub fn level(z: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD }
}

/// The straight piece from one point to another. Refused when both are the same.
pub fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    let way = to - from;
    let direction = way.unit().ok_or_else(|| Error::argument("a line between two points at one place"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// A piece of a circle in the plane of a sketch, from one angle to another, in radians from its x axis.
pub fn arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

/// The pieces as a border, numbered in their order.
pub fn border(pieces: impl IntoIterator<Item = Segment>) -> Border {
    (0..).zip(pieces).collect()
}

/// A closed outline with straight sides, counter-clockwise for the outside of an area and clockwise for a hole.
pub fn polygon(corners: &[Vec3]) -> Result<Border> {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(from, to)| line(*from, *to));
    Ok(border(sides.collect::<Result<Vec<_>>>()?))
}

/// A rectangle by its two opposite corners, counter-clockwise.
pub fn rectangle(low: Vec3, high: Vec3) -> Result<Border> {
    polygon(&[low, at(high.x, low.y), high, at(low.x, high.y)])
}

/// A rectangle with round corners, counter-clockwise. The radius is above 0 and leaves something of every side.
pub fn rounded_rectangle(low: Vec3, high: Vec3, radius: f64) -> Result<Border> {
    let (r, quarter) = (radius, FRAC_PI_2);
    Ok(border([
        line(at(low.x + r, low.y), at(high.x - r, low.y))?,
        arc(at(high.x - r, low.y + r), r, -quarter, 0.0),
        line(at(high.x, low.y + r), at(high.x, high.y - r))?,
        arc(at(high.x - r, high.y - r), r, 0.0, quarter),
        line(at(high.x - r, high.y), at(low.x + r, high.y))?,
        arc(at(low.x + r, high.y - r), r, quarter, 2.0 * quarter),
        line(at(low.x, high.y - r), at(low.x, low.y + r))?,
        arc(at(low.x + r, low.y + r), r, 2.0 * quarter, 3.0 * quarter),
    ]))
}

/// A whole circle, counter-clockwise: the outside of a disc.
pub fn circle(centre: Vec3, radius: f64) -> Border {
    border([arc(centre, radius, 0.0, TAU)])
}

/// A whole circle, clockwise: a hole in an area.
pub fn round_hole(centre: Vec3, radius: f64) -> Border {
    border([arc(centre, radius, TAU, 0.0)])
}

/// An area pushed up from a plane. The first border is the outer one, counter-clockwise; holes are clockwise.
pub fn raise(shapes: &mut Shapes, place: &Frame, borders: &[Border], height: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: *place, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

/// A box by its two opposite corners.
pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let outline = rectangle(at(low.x, low.y), at(high.x, high.y))?;
    raise(shapes, &level(low.z), &[outline], high.z - low.z)
}

/// A round bar between two points.
pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// Curves as thin round wires, so that one sees them. One body, also when the curves do not touch.
pub fn wires<'a>(shapes: &mut Shapes, curves: impl IntoIterator<Item = &'a Segment>, thickness: f64) -> Result<Body> {
    let mut all = Vec::new();
    for curve in curves {
        let wire = Pipe {
            path: std::slice::from_ref(curve),
            section: PipeSection::Round,
            size: thickness,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        all.push(match curve.curve {
            Curve::Line { .. } => rod(shapes, curve.start_point(), curve.end_point(), thickness / 2.0)?,
            _ => pipe(shapes, &wire)?,
        });
    }
    together(&all)
}

/// Points as small balls. One body.
pub fn dots(shapes: &mut Shapes, points: &[Vec3], thickness: f64) -> Result<Body> {
    let balls = points.iter().map(|point| sphere(shapes, *point, thickness / 2.0));
    together(&balls.collect::<Result<Vec<_>>>()?)
}

/// An arrow with its tip at the second point.
pub fn arrow(shapes: &mut Shapes, from: Vec3, to: Vec3, thickness: f64) -> Result<Body> {
    let way = to - from;
    let direction = way.unit().ok_or_else(|| Error::argument("an arrow without length"))?;
    let neck = to - direction * (thickness * 4.0).min(way.length() / 2.0);
    let shaft = rod(shapes, from, neck, thickness / 2.0)?;
    let tip = cone(shapes, End { centre: neck, radius: thickness * 1.4 }, End { centre: to, radius: 0.0 })?;
    echoes_kernel::join(shapes, &[&shaft, &tip])
}

/// Bodies that lie apart from each other as one body, so that they have one name and one look. Nothing is joined: bodies
/// that overlap or touch give a body that is not sound.
pub fn together(bodies: &[Body]) -> Result<Body> {
    let Some(first) = bodies.first() else { return Err(Error::argument("nothing to show")) };
    if bodies.iter().any(|body| body.solid != first.solid) {
        return Err(Error::argument("solids and surfaces do not go into one body"));
    }
    let mut mesh = Mesh::default();
    for body in bodies {
        let before = mesh.points.len() as u32;
        mesh.points.extend_from_slice(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|corners| corners.map(|corner| corner + before)));
        mesh.surfaces.extend_from_slice(&body.mesh.surfaces);
    }
    Ok(Body { mesh, solid: first.solid })
}
