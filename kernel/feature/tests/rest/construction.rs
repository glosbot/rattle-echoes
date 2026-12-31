// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Planes and axes that are constructed: what is built on them against the judges.

use crate::judged::{Case, compare};
use crate::ours;
use crate::shared::{shape, vector};
use body::{Body, Shapes, intersect, topology};
use feature::hole::{self, Depth, Hole};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, half_space, moved, sphere, torus, turn};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3};

#[test]
fn construction() {
    compare("validate-rest-construction", |case| {
        let mut shapes = Shapes::default();
        let body = match &case.name {
            name if name.starts_with("plane_disc") => disc(&mut shapes, case)?,
            name if name.starts_with("plane_cut") => cut_block(&mut shapes, case)?,
            name if name.starts_with("axis_turn") => turned(&mut shapes, case)?,
            name if name.starts_with("axis_ring") => {
                let (a, b) = (vector(&case.list("a")), vector(&case.list("b")));
                torus(&mut shapes, &line(a, b)?, case.number("ring"), case.number("tube"))?
            }
            name if name.starts_with("meet") => bar(&mut shapes, case)?,
            _ => square(&mut shapes, case)?,
        };
        ours::body(&shapes, &body)
    });
}

/// A plane by a point and a direction.
fn plane(at: Vec3, up: Vec3) -> Result<Frame> {
    Frame::around(at, up).ok_or_else(|| Error::refused("a plane needs a direction with a length"))
}

/// An axis by a line from one point to another.
fn line(a: Vec3, b: Vec3) -> Result<Axis> {
    let direction = (b - a).unit().ok_or_else(|| Error::refused("an axis needs two different points"))?;
    Ok(Axis { origin: a, direction })
}

fn disc(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let place = plane(vector(&case.list("at")), vector(&case.list("up")))?;
    let borders = [shape(&[0.0, 0.0, case.number("r")])?];
    let end = case.number("height");
    extrude(shapes, &Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true })
}

fn cut_block(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let block = cuboid(shapes, &Frame::WORLD, vector(&case.list("size")))?;
    let plane = plane(vector(&case.list("at")), vector(&case.list("up")))?;
    let below = half_space(shapes, &plane, &[&block])?;
    intersect(shapes, &block, &below)
}

fn turned(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let axis = line(vector(&case.list("a")), vector(&case.list("b")))?;
    let (size, at) = (vector(&case.list("size")), vector(&case.list("at")));
    let body = if case.number("round") == 0.0 {
        cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, size)?
    } else {
        let end = |z: f64| End { centre: at + Vec3::Z * z, radius: size.x };
        cone(shapes, end(0.0), end(size.z))?
    };
    let matrix = turn(&axis, case.number("degrees").to_radians())?;
    moved(shapes, &body, &matrix)
}

/// The axis where two planes meet, read from the edge that a block keeps below both; a bar of the case stands along it.
fn bar(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let one = plane(vector(&case.list("at1")), vector(&case.list("up1")))?;
    let two = plane(vector(&case.list("at2")), vector(&case.list("up2")))?;
    let mut block = cuboid(shapes, &Frame::WORLD, Vec3::new(200.0, 200.0, 200.0))?;
    for side in [&one, &two] {
        let below = half_space(shapes, side, &[&block])?;
        block = intersect(shapes, &block, &below)?;
    }
    let parts = topology(shapes, &block)?;
    let on = |face: u32, plane: &Frame| match &shapes.surfaces[parts.faces[face as usize].surface as usize] {
        Surface::Plane { frame } => frame.z.cross(plane.z).length() < 1e-9 && plane.local(frame.origin).z.abs() < 1e-9,
        _ => false,
    };
    let edge = parts.edges.iter().find(|edge| match edge.faces[..] {
        [a, b] => on(a, &one) && on(b, &two) || on(a, &two) && on(b, &one),
        _ => false,
    });
    let edge = edge.ok_or_else(|| Error::broken("no edge where the two planes meet"))?;
    let Curve::Line { origin, direction } = edge.curve.curve else {
        return Err(Error::broken("two planes meet in a curve that is no line"));
    };
    let middle = origin + direction * direction.dot(vector(&case.list("middle")) - origin);
    let half = direction * (case.number("length") / 2.0);
    let end = |centre: Vec3| End { centre, radius: case.number("r") };
    cone(shapes, end(middle - half), end(middle + half))
}

/// A hole along the axis that is square to a face at a point.
fn square(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (size, point) = (case.list("size"), vector(&case.list("point")));
    let spin = vector(&case.list("spin"));
    let turning =
        turn(&Axis { origin: Vec3::ZERO, direction: spin / spin.length() }, case.number("tilt").to_radians())?;
    let (body, near) = match case.number("target") as u32 {
        1 => {
            let block = cuboid(shapes, &Frame::WORLD, vector(&size))?;
            (moved(shapes, &block, &turning)?, turning.point(point))
        }
        2 => (sphere(shapes, Vec3::ZERO, size[0])?, point * (size[0] / point.length())),
        _ => {
            let end = |y: f64| End { centre: Vec3::new(0.0, y, 0.0), radius: size[0] };
            let out = Vec3::new(point.x, 0.0, point.z);
            let near = out * (size[0] / out.length()) + Vec3::Y * point.y;
            (cone(shapes, end(-size[1] / 2.0), end(size[1] / 2.0))?, near)
        }
    };
    let parts = topology(shapes, &body)?;
    // The face on which the point lies, and among flat ones the one whose border holds it.
    let distance = |i: &u32| {
        let face = &parts.faces[*i as usize];
        let foot = shapes.surfaces[face.surface as usize].nearest(near).distance.abs();
        (foot, (face.centre - near).length())
    };
    let face = (0..parts.faces.len() as u32)
        .min_by(|a, b| {
            let (a, b) = (distance(a), distance(b));
            if (a.0 - b.0).abs() > 1e-6 { a.0.total_cmp(&b.0) } else { a.1.total_cmp(&b.1) }
        })
        .ok_or_else(|| Error::broken("a body without faces"))?;
    let axis = hole::on_face(shapes, &parts, face, near)?;
    let drill = Hole::new(2.0 * case.number("r"), Depth::Shoulder(case.number("deep")));
    hole::hole(shapes, &body, &parts, &[axis], &drill)
}
