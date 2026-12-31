// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `body::convert` and `geom::recognise` against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::convert::{self, Division};
use body::measure::Patch;
use body::{Body, Shapes, common, cut, join, measure, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface, recognise};
use judged::{Case, Ours};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

fn point(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A body as `cases/judges/ops/convert_whole.py` writes it.
fn body(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let mut whole: Option<Body> = None;
    for row in case.rows("pieces") {
        let (at, rest) = (point(&row[2..]), &row[5..]);
        let one = match row[1] as u32 {
            0 => {
                let size = point(rest);
                cuboid(shapes, &Frame { origin: at + size * 0.5, ..Frame::WORLD }, size)?
            }
            1 => {
                let along = point(rest).unit().ok_or_else(|| Error::argument("no direction"))?;
                let (low, high) =
                    (End { centre: at, radius: rest[4] }, End { centre: at + along * rest[3], radius: rest[5] });
                cone(shapes, low, high)?
            }
            2 => sphere(shapes, at, rest[0])?,
            _ => torus(shapes, &Axis { origin: at, direction: point(rest) }, rest[3], rest[4])?,
        };
        whole = Some(match (whole, row[0] as i32) {
            (None, _) => one,
            (Some(old), 1) => join(shapes, &[&old, &one])?,
            (Some(old), -1) => cut(shapes, &old, &[&one])?,
            (Some(old), _) => common(shapes, &[&old, &one])?,
        });
    }
    whole.ok_or_else(|| Error::argument("no pieces"))
}

fn division(case: &Case) -> Division {
    let by = case.list("by");
    match case.word("way") {
        "angle" => Division::Angle(by[0].to_radians()),
        "closed" => Division::Closed(by[0] as usize),
        "area" => Division::Area(by[0]),
        _ => Division::Parts([by[0] as usize, by[1] as usize]),
    }
}

#[test]
fn convert_whole() {
    judged::compare("convert_whole", |case| {
        let mut shapes = Shapes::default();
        let first = body(&mut shapes, case)?;
        let exact = convert::exact(&shapes, &first)?;
        let new = match case.word("way") {
            "splines" => convert::splines(&exact)?,
            "back" => convert::recognised(&convert::splines(&exact)?, 1e-6)?.body,
            "united" => convert::united(&convert::recognised(&convert::beziers(&exact)?.body, 1e-6)?.body)?,
            _ => convert::united(&convert::divided(&exact, division(case))?.body)?,
        };
        let mut shapes = Shapes::default();
        let new = convert::body(&mut shapes, &new)?;
        let mut ours = ours::body(&shapes, &new)?;
        // The corners of the mesh reach up to 0.002 mm less far than the surfaces; so the exact box is compared
        let parts = topology(&shapes, &new)?;
        let mut limits =
            [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for face in 0..parts.faces.len() {
            let own = Patch::new(&shapes, &new.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
            for (k, (low, high)) in
                [(own.min.x, own.max.x), (own.min.y, own.max.y), (own.min.z, own.max.z)].into_iter().enumerate()
            {
                (limits[k], limits[k + 3]) = (limits[k].min(low), limits[k + 3].max(high));
            }
        }
        let known = ours.values.iter_mut().find(|(name, _)| name == "box");
        known.ok_or_else(|| Error::broken("no box"))?.1 = limits.to_vec();
        Ok::<_, Error>(ours)
    });
}

#[test]
fn convert_divided() {
    judged::compare("convert_divided", |case| {
        let mut shapes = Shapes::default();
        let first = body(&mut shapes, case)?;
        let exact = convert::exact(&shapes, &first)?;
        let new = match case.word("way") {
            "beziers" => convert::beziers(&exact)?.body,
            _ => convert::divided(&exact, division(case))?.body,
        };
        let mut shapes = Shapes::default();
        let built = convert::body(&mut shapes, &new)?;
        let areas: Vec<f64> = topology(&shapes, &built)?.faces.iter().map(|face| face.area).collect();
        Ok::<_, Error>(Ours::numbers(&[
            ("parts", areas.len() as f64),
            ("lines", new.edges.len() as f64),
            ("whole", measure(&shapes, &built)?.area),
            ("largest", areas.iter().copied().fold(0.0, f64::max)),
            ("smallest", areas.iter().copied().fold(f64::INFINITY, f64::min)),
        ]))
    });
}

/// The numbers of a place and, whatever its sense, of a direction.
fn named(kind: f64, at: Vec3, along: Option<Vec3>, sizes: &[(&str, f64)]) -> Ours {
    let mut all = vec![("kind", kind), ("at_x", at.x), ("at_y", at.y), ("at_z", at.z)];
    if let Some(d) = along {
        all.extend([("along_x", d.x.abs()), ("along_y", d.y.abs()), ("along_z", d.z.abs())]);
    }
    all.extend(sizes);
    Ours::numbers(&all)
}

/// The place of an axis that is nearest to the origin.
fn foot(origin: Vec3, along: Vec3) -> Vec3 {
    origin - along * origin.dot(along)
}

#[test]
fn convert_curves() {
    judged::compare("convert_curves", |case| {
        let rows = case.rows("points");
        let spline = Spline {
            degree: case.number("degree") as usize,
            knots: case.list("knots"),
            points: rows.iter().map(|row| point(row)).collect(),
            weights: rows.iter().map(|row| row[3]).collect(),
        };
        spline.check().map_err(Error::refused)?;
        let (start, end) = spline.domain();
        let segment = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
        let Some(known) = recognise::curve(&segment, case.number("within"))? else {
            return Ok::<_, Error>(Ours::numbers(&[("kind", 0.0)]));
        };
        Ok(match known.shape.curve {
            Curve::Line { origin, direction } => named(1.0, foot(origin, direction), Some(direction), &[]),
            Curve::Circle { frame, radius } => named(2.0, frame.origin, Some(frame.z), &[("radius", radius)]),
            Curve::Ellipse { frame, major, minor } => {
                named(3.0, frame.origin, Some(frame.z), &[("radius", major), ("second", minor)])
            }
            Curve::Spline(_) => return Err(Error::broken("a spline was found in a spline")),
        })
    });
}

#[test]
fn convert_surfaces() {
    judged::compare("convert_surfaces", |case| {
        let (rows, degrees) = (case.rows("points"), case.two("degrees"));
        let spline = SplineSurface {
            degree_u: degrees[0] as usize,
            degree_v: degrees[1] as usize,
            knots_u: case.list("knots_u"),
            knots_v: case.list("knots_v"),
            points: rows.iter().map(|row| point(row)).collect(),
            weights: rows.iter().map(|row| row[3]).collect(),
        };
        spline.check().map_err(Error::refused)?;
        let Some(known) = recognise::surface(&Surface::Spline(Arc::new(spline)), case.number("within"))? else {
            return Ok::<_, Error>(Ours::numbers(&[("kind", 0.0)]));
        };
        Ok(match known.shape {
            Surface::Plane { frame } => named(1.0, frame.z * frame.origin.dot(frame.z), Some(frame.z), &[]),
            Surface::Cylinder { frame, radius } => {
                named(2.0, foot(frame.origin, frame.z), Some(frame.z), &[("radius", radius)])
            }
            Surface::Cone { frame, radius, half_angle } => {
                let tip = frame.origin - frame.z * (radius / half_angle.tan());
                named(3.0, tip, Some(frame.z), &[("half", half_angle.abs())])
            }
            Surface::Sphere { frame, radius } => named(4.0, frame.origin, None, &[("radius", radius)]),
            Surface::Torus { frame, major, minor } => {
                named(5.0, frame.origin, Some(frame.z), &[("radius", major), ("second", minor)])
            }
            Surface::Spline(_) => return Err(Error::broken("a spline was found in a spline")),
        })
    });
}
