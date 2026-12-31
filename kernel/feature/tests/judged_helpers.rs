// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Helping planes, axes, points and best planes against OpenCascade and formulas (`cases/judges/ops/helpers_*.py`).
//! OpenSCAD has nothing of the kind. A plane is given by its normal and its distance from the origin, an axis by its
//! direction and the point of it nearest to the origin; the first number that is not 0 is positive.

#[path = "../../cases/judged.rs"]
mod judged;

use body::{Shapes, topology};
use feature::helpers::{
    axis_of, axis_of_curve, axis_square_to, axis_through, best_plane, centre_of, centre_of_curve, corner_near,
    middle_plane, plane_across, plane_beside, plane_of_edges, plane_of_two_lines, plane_through, plane_turned, tip_of,
    touching, touching_at_angle, where_edge_meets, where_edges_meet, where_planes_meet, where_two_planes_meet,
};
use feature::{Axis, cuboid};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::sync::Arc;

fn at(v: &[f64]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn word3(c: &Case, name: &str) -> Vec3 {
    at(&c.three(name))
}

/// A plane given as a place and a normal.
fn plane(row: &[f64]) -> Result<Frame> {
    Frame::around(at(row), at(&row[3..])).ok_or_else(|| Error::argument("a plane without a normal"))
}

/// The frame of the parameters `origin`, `z` and `x`.
fn frame(c: &Case) -> Result<Frame> {
    Frame::new(word3(c, "origin"), word3(c, "z"), word3(c, "x")).ok_or_else(|| Error::argument("no frame"))
}

/// Whether a number is the first one that decides the sign.
fn negative(numbers: &[f64]) -> bool {
    numbers.iter().find(|x| x.abs() > 1e-9).is_some_and(|x| *x < 0.0)
}

fn plane_numbers(plane: &Frame) -> Ours {
    let (n, d) = (plane.z, plane.origin.dot(plane.z));
    let sign = if negative(&[n.x, n.y, n.z, d]) { -1.0 } else { 1.0 };
    Ours::numbers(&[("nx", sign * n.x), ("ny", sign * n.y), ("nz", sign * n.z), ("d", sign * d)])
}

fn axis_numbers(axis: &Axis) -> Result<Ours> {
    let d = axis.direction.unit().ok_or_else(|| Error::broken("an axis without a direction"))?;
    let p = axis.origin - d * axis.origin.dot(d);
    let d = if negative(&[d.x, d.y, d.z]) { -d } else { d };
    Ok(Ours::numbers(&[("dx", d.x), ("dy", d.y), ("dz", d.z), ("px", p.x), ("py", p.y), ("pz", p.z)]))
}

fn point_numbers(p: Vec3) -> Ours {
    Ours::numbers(&[("x", p.x), ("y", p.y), ("z", p.z)])
}

/// Several points in their order.
fn point_list(points: &[Vec3]) -> Ours {
    let mut ours = Ours::numbers(&[("count", points.len() as f64)]);
    for (number, p) in (1..).zip(points) {
        for (letter, x) in [("x", p.x), ("y", p.y), ("z", p.z)] {
            ours.values.push((format!("{letter}{number}"), vec![x]));
        }
    }
    ours
}

/// An edge from a row of numbers: 0 a line from two points; 1 an arc (centre, z, x, radius, from, to in degrees); 2 a
/// piece of an ellipse (centre, z, x, major, minor, from, to); 3 a cubic Bezier curve from four points.
fn edge(row: &[f64]) -> Result<Segment> {
    let r = &row[1..];
    if row[0] == 0.0 {
        let (from, way) = (at(r), at(&r[3..]) - at(r));
        let direction = way.unit().ok_or_else(|| Error::argument("an edge without length"))?;
        return Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() });
    }
    if row[0] == 3.0 {
        let spline = Spline {
            degree: 3,
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            points: r.chunks(3).map(at).collect(),
            weights: Vec::new(),
        };
        return Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 });
    }
    let frame = Frame::new(at(r), at(&r[3..]), at(&r[6..])).ok_or_else(|| Error::argument("no frame"))?;
    let (curve, span) = if row[0] == 1.0 {
        (Curve::Circle { frame, radius: r[9] }, &r[10..])
    } else {
        (Curve::Ellipse { frame, major: r[9], minor: r[10] }, &r[11..])
    };
    Ok(Segment { curve, start: span[0].to_radians(), end: span[1].to_radians() })
}

fn surface(c: &Case) -> Result<Surface> {
    Ok(match c.word("surface") {
        "cylinder" => Surface::Cylinder { frame: frame(c)?, radius: c.number("radius") },
        "cone" => {
            let half_angle = c.number("half").to_radians();
            Surface::Cone { frame: frame(c)?, radius: c.number("radius"), half_angle }
        }
        "ball" => Surface::Sphere { frame: frame(c)?, radius: c.number("radius") },
        "ring" => Surface::Torus { frame: frame(c)?, major: c.number("major"), minor: c.number("minor") },
        "flat" => Surface::Plane { frame: frame(c)? },
        "spline" => {
            let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
            Surface::Spline(Arc::new(SplineSurface {
                degree_u: 3,
                degree_v: 3,
                knots_u: knots.clone(),
                knots_v: knots,
                points: c.rows("points").iter().map(|p| at(p)).collect(),
                weights: Vec::new(),
            }))
        }
        other => return Err(Error::broken(format!("a case with the surface {other}"))),
    })
}

fn planes(c: &Case) -> Result<Ours> {
    let found = match c.word("what") {
        "middle" => middle_plane(&plane(&c.list("one"))?, &plane(&c.list("other"))?)?,
        "edges" => {
            let line = |name: &str| -> Result<Segment> {
                let mut row = vec![0.0];
                row.extend(c.list(name));
                edge(&row)
            };
            plane_of_two_lines(&line("one")?, &line("other")?)?
        }
        "touch" => touching(&surface(c)?, word3(c, "at"))?,
        _ => touching_at_angle(&surface(c)?, word3(c, "level"), c.number("angle").to_radians())?,
    };
    Ok(plane_numbers(&found))
}

fn more(c: &Case) -> Result<Ours> {
    let found = match c.word("what") {
        "beside" => plane_beside(&plane(&c.list("plane"))?, c.number("distance"))?,
        "turned" => {
            let row = c.list("axis");
            let direction = at(&row[3..]).unit().ok_or_else(|| Error::argument("an axis without a direction"))?;
            let axis = Axis { origin: at(&row), direction };
            plane_turned(&plane(&c.list("plane"))?, &axis, c.number("angle").to_radians())?
        }
        "through" => {
            let points = c.rows("points");
            plane_through([at(&points[0]), at(&points[1]), at(&points[2])])?
        }
        _ => {
            let (first, radius) = (c.number("first"), c.number("radius"));
            let centre = Vec3::new(first, 0.0, radius);
            let frame = Frame::new(centre, -Vec3::Y, -Vec3::Z).ok_or_else(|| Error::argument("no frame"))?;
            let line =
                Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: first };
            let bend =
                Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: c.number("bend").to_radians() };
            plane_across(&[line, bend], c.number("distance"))?
        }
    };
    Ok(plane_numbers(&found))
}

fn axes(c: &Case) -> Result<Ours> {
    let found = match c.word("what") {
        "surface" => axis_of(&surface(c)?)?,
        "curve" => {
            let frame = frame(c)?;
            let curve = if c.word("curve") == "circle" {
                Curve::Circle { frame, radius: c.number("radius") }
            } else {
                Curve::Ellipse { frame, major: c.number("radius"), minor: c.number("minor") }
            };
            axis_of_curve(&curve)?
        }
        "planes" => where_two_planes_meet(&plane(&c.list("one"))?, &plane(&c.list("other"))?)?,
        "points" => axis_through(word3(c, "start"), word3(c, "to"))?,
        _ => axis_square_to(&surface(c)?, word3(c, "at"))?,
    };
    axis_numbers(&found)
}

fn points(c: &Case) -> Result<Ours> {
    let found = match c.word("what") {
        "edges" => where_edges_meet(&edge(&c.list("one"))?, &edge(&c.list("other"))?)?,
        "planes" => {
            let [one, two, three] = ["one", "two", "three"].map(|name| plane(&c.list(name)));
            where_planes_meet([&one?, &two?, &three?])?
        }
        "edge_plane" => {
            return Ok(point_list(&where_edge_meets(&edge(&c.list("edge"))?, &plane(&c.list("plane"))?)?));
        }
        "centre" => {
            let of = c.word("of");
            match of {
                "ball" | "ring" | "cylinder" => {
                    let surface = match of {
                        "ball" => Surface::Sphere { frame: frame(c)?, radius: c.number("radius") },
                        "ring" => {
                            Surface::Torus { frame: frame(c)?, major: c.number("major"), minor: c.number("minor") }
                        }
                        _ => Surface::Cylinder { frame: frame(c)?, radius: c.number("radius") },
                    };
                    centre_of(&surface)?
                }
                "circle" => centre_of_curve(&Curve::Circle { frame: frame(c)?, radius: c.number("radius") })?,
                _ => {
                    let (major, minor) = (c.number("radius"), c.number("minor"));
                    centre_of_curve(&Curve::Ellipse { frame: frame(c)?, major, minor })?
                }
            }
        }
        "tip" => {
            let (radius, half_angle) = (c.number("radius"), c.number("half").to_radians());
            let surface = if half_angle == 0.0 {
                Surface::Cylinder { frame: frame(c)?, radius }
            } else {
                Surface::Cone { frame: frame(c)?, radius, half_angle }
            };
            tip_of(&surface)?
        }
        _ => {
            let mut shapes = Shapes::default();
            let block = cuboid(&mut shapes, &frame(c)?, word3(c, "size"))?;
            corner_near(&topology(&shapes, &block)?, word3(c, "near"))?
        }
    };
    Ok(point_numbers(found))
}

fn best(c: &Case) -> Result<Ours> {
    if c.word("what") == "points" {
        let points: Vec<Vec3> = c.rows("points").iter().map(|p| at(p)).collect();
        let (plane, far) = best_plane(&points)?;
        let mut ours = plane_numbers(&plane);
        ours.values.push(("far".into(), vec![far]));
        return Ok(ours);
    }
    let edges = c.rows("edges").iter().map(|row| edge(row)).collect::<Result<Vec<_>>>()?;
    let found = plane_of_edges(&edges, c.number("limit"))?;
    // `None` is our way to say that there is no such plane
    let plane = found.ok_or_else(|| Error::refused("no plane holds all the edges"))?;
    Ok(plane_numbers(&plane))
}

#[test]
fn helpers_planes() {
    judged::compare("helpers_planes", planes);
}

#[test]
fn helpers_more() {
    judged::compare("helpers_more", more);
}

#[test]
fn helpers_axes() {
    judged::compare("helpers_axes", axes);
}

#[test]
fn helpers_points() {
    judged::compare("helpers_points", points);
}

#[test]
fn helpers_best() {
    judged::compare("helpers_best", best);
}
