// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull: the smallest solid without hollows and notches that holds everything given, as a sheet of rubber pulled
//! tight around it.
//!
//! - Points and bodies with flat faces: which points are corners is decided without rounding (`points`).
//! - Round bodies: a hull rests on corners, on circles and ellipses, on balls and on tubes (`carrier`). A plane is rolled
//!   around them (`roll`); where it rests on two of them it leaves a strip of straight lines, where on three a flat side,
//!   and between these lies what is left of the balls and tubes themselves (`build`).
//! - At the end nothing may stick out, and every place that the hull rests on has to lie on a given body (`solve`).

mod back;
mod build;
mod carrier;
mod envelope;
mod facet;
mod points;
mod read;
mod roll;
mod solve;
mod strip;
pub(crate) mod sum;
mod whole;

use body::exact::{self};
use body::{Body, Shapes, faces};
use geom::Frame;
use num::{Error, Fault, Matrix, Result, Vec3};
use read::Read;
use sketch::Border;
use solve::{Solved, solve};

/// Something that a hull goes around.
#[derive(Clone, Copy, Debug)]
pub enum Hulled<'a> {
    /// A solid or a surface body.
    Body(&'a Body),
    /// A flat area: the plane in which it lies, and its borders there. Holes do no harm.
    Area(&'a Frame, &'a [Border]),
    /// Points, in millimetres.
    Points(&'a [Vec3]),
}

/// The convex hull of any number of bodies, areas and points together, as a solid.
///
/// It is exact. Its faces are flat between corners; parts of the balls and rings that it touches; cylinders and cones where
/// it runs from one round body to another about the same axis; and surfaces of straight lines elsewhere. Between two circles
/// in parallel planes these are exact too, between others they lie within 0.0000001 mm.
///
/// It goes around points, lines, circles, ellipses, cylinders, cones, balls and rings, also around parts of them. Refused:
/// nothing at all, and what lies in one plane, which has no volume. Missing: free curves and spline surfaces that the hull
/// would touch, and parts of balls whose border is no circle. The error says where.
pub fn hull(shapes: &mut Shapes, parts: &[Hulled]) -> Result<Body> {
    let read = read(shapes, parts)?;
    if read.carriers.iter().all(|carrier| matches!(carrier.shape, carrier::Shape::Point(_))) && read.free.is_empty() {
        let points: Vec<Vec3> = read.carriers.iter().map(carrier::Carrier::centre).collect();
        return of_points(shapes, &points);
    }
    let made = solve(&read).and_then(|solved| Ok((solid(shapes, &solved)?, solved)));
    let (body, solved) = made.map_err(|error| match read.free.first() {
        // What is left when free curves are left out need not be a solid
        Some((_, what)) if error.fault != Fault::Missing => {
            crate::checks::missing(&format!("a hull of something with {what}, which without it fails as {error},"))
        }
        _ => error,
    })?;
    holds_all(&read, &solved, &body)?;
    Ok(body)
}

fn of_points(shapes: &mut Shapes, points: &[Vec3]) -> Result<Body> {
    if points.is_empty() {
        return Err(Error::refused("a hull of nothing"));
    }
    let [x, y, z]: [Vec<f64>; 3] = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| points.iter().map(|p| p.dot(way)).collect());
    crate::checks::sized("a hull", &[x, y, z].concat())?;
    points::real_corners(points)?.ok_or_else(flat)?.body(shapes)
}

fn flat() -> Error {
    Error::refused("a hull of things that all lie in one plane has no volume")
}

fn read(shapes: &Shapes, parts: &[Hulled]) -> Result<Read> {
    let mut read = Read::default();
    for part in parts {
        match part {
            Hulled::Body(body) => read.body(shapes, body)?,
            Hulled::Area(place, borders) => read.area(place, borders)?,
            Hulled::Points(points) => points.iter().for_each(|p| read.point(*p)),
        }
    }
    read.join();
    Ok(read)
}

/// The body of a hull at its place.
fn solid(shapes: &mut Shapes, solved: &Solved) -> Result<Body> {
    // Without any height in some direction it is flat
    let Solved { envelope, rolled, origin, .. } = solved;
    let thick = |facet: &facet::Facet| -> Result<f64> {
        Ok(envelope.winner(facet.normal)?.1 + envelope.winner(-facet.normal)?.1)
    };
    for facet in &rolled.facets {
        if thick(facet)? <= envelope::PLACE {
            return Err(flat());
        }
    }
    let around = build::build(envelope, rolled)?;
    faces::body(shapes, &placed(around, *origin)?)
}

fn placed(mut whole: exact::Body, origin: Vec3) -> Result<exact::Body> {
    let matrix = Matrix { origin, ..Matrix::IDENTITY };
    let lost = || Error::broken("a hull: a face that cannot be moved");
    whole.corners.iter_mut().for_each(|corner| *corner = *corner + origin);
    for edge in &mut whole.edges {
        edge.curve = edge.curve.moved(&matrix).ok_or_else(lost)?;
    }
    for face in &mut whole.faces {
        face.surface = face.surface.moved(&matrix).ok_or_else(lost)?;
    }
    Ok(whole)
}

/// Refuses a hull out of which a free curve or a free surface sticks.
fn holds_all(read: &Read, solved: &Solved, body: &Body) -> Result<()> {
    if read.free.is_empty() {
        return Ok(());
    }
    for t in &body.mesh.triangles {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        let Some(n) = (b - a).cross(c - a).unit() else { continue };
        let most = solved.envelope.winner(n)?.1 + solved.origin.dot(n) + envelope::PLACE;
        if let Some((p, what)) = read.free.iter().find(|(p, _)| p.dot(n) > most) {
            let what = format!("a hull that rests on {what}, at {:.3} {:.3} {:.3},", p.x, p.y, p.z);
            return Err(crate::checks::missing(&what));
        }
    }
    Ok(())
}
