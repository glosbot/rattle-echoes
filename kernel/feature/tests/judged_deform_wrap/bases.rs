// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies before and the stamps of the cases of `ops/deform_wrap*.py` and `ops/deform_emboss*.py`.

use body::measure::{Patch, Tree};
use body::{Body, Shapes, cut, intersect, join, topology};
use feature::{Axis, End, Extrude, Loft, Revolve, Section, cone, cuboid, extrude, loft, moved, revolve, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Matrix, Result, Vec3};
use sketch::Area;
use std::f64::consts::TAU;
use std::sync::Arc;

use crate::judged::{Case, Ours};
use crate::ours;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn vector(p: &[f64]) -> Vec3 {
    v(p[0], p[1], p[2])
}

/// Whether the file with the cases gives this case such a parameter.
pub fn has(case: &Case, name: &str) -> bool {
    let path = format!("{}/../cases/judged/{}.txt", env!("CARGO_MANIFEST_DIR"), case.operation);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let own = text.lines().skip_while(|line| line.strip_prefix("case ") != Some(&case.name));
    let word = format!("param {name} ");
    own.take_while(|line| *line != "end").any(|line| line.starts_with(&word))
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    let curve = Curve::Line { origin: a, direction: way.unit().expect("two corners") };
    Segment { curve, start: 0.0, end: way.length() }
}

/// A cubic of four points (x, y) in the plane z = 0.
fn bezier(net: &[f64]) -> Segment {
    let points = (0..4).map(|i| v(net[2 * i], net[2 * i + 1], 0.0)).collect();
    let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0].to_vec();
    let curve = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
    Segment { curve, start: 0.0, end: 1.0 }
}

/// The same way the other way round.
fn back(segment: Segment) -> Segment {
    Segment { start: segment.end, end: segment.start, ..segment }
}

fn numbered(border: Vec<Segment>) -> Vec<(u32, Segment)> {
    border.into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()
}

/// The border of a hill or a saddle, counter-clockwise: the bottom, right, the curve on top back, left.
fn section(net: &[f64], bottom: f64) -> Vec<Segment> {
    let (first, last) = (v(net[0], net[1], 0.0), v(net[6], net[7], 0.0));
    let (low, high) = (v(first.x, bottom, 0.0), v(last.x, bottom, 0.0));
    vec![line(low, high), line(high, last), back(bezier(net)), line(first, low)]
}

/// The plane x, z at the height y.
fn upright(y: f64) -> Frame {
    Frame { origin: v(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// The body before, see `ops/deform_wrap_help`.
pub fn base(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let z = case.list("size");
    let up = |h: f64| v(0.0, 0.0, h);
    let mut body = match case.word("base") {
        "block" => {
            let size = vector(&z);
            cuboid(shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)?
        }
        "pin" => rod(shapes, Vec3::ZERO, up(z[1]), z[0])?,
        "tube" => {
            let outer = rod(shapes, Vec3::ZERO, up(z[2]), z[0])?;
            let inner = rod(shapes, Vec3::ZERO, up(z[2]), z[1])?;
            cut(shapes, &outer, &[&inner])?
        }
        "cone" => cone(shapes, End { centre: Vec3::ZERO, radius: z[0] }, End { centre: up(z[2]), radius: z[1] })?,
        "ball" => sphere(shapes, Vec3::ZERO, z[0])?,
        "ring" => torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, z[0], z[1])?,
        "hill" => {
            let borders = [numbered(section(&z[..8], z[8]))];
            let (place, taper) = (upright(0.0), [0.0; 2]);
            extrude(shapes, &Extrude { place, borders: &borders, start: -z[9], end: z[9], taper, solid: true })?
        }
        "vase" => {
            let (first, last) = (v(z[0], z[1], 0.0), v(z[6], z[7], 0.0));
            let (low, high) = (v(0.0, first.y, 0.0), v(0.0, last.y, 0.0));
            let border = vec![line(low, first), bezier(&z[..8]), line(last, high), line(high, low)];
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let borders = [numbered(border)];
            let step = Revolve { place: upright(0.0), borders: &borders, axis, start: 0.0, end: TAU, solid: true };
            revolve(shapes, &step)?
        }
        "saddle" => {
            let (one, two) = ([numbered(section(&z[..8], z[16]))], [numbered(section(&z[8..16], z[16]))]);
            let sections =
                [Section { place: upright(0.0), borders: &one }, Section { place: upright(z[17]), borders: &two }];
            let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
            loft(shapes, &step)?
        }
        other => return Err(Error::argument(format!("no base called {other}"))),
    };
    if has(case, "drill") {
        for d in case.rows("drill") {
            let (at, along) = (vector(&d), vector(&d[3..]).unit().expect("an axis"));
            let hole = rod(shapes, at, at + along * d[7], d[6])?;
            body = cut(shapes, &body, &[&hole])?;
        }
    }
    let there = Matrix { origin: vector(&case.three("at")), ..Matrix::IDENTITY };
    moved(shapes, &body, &there)
}

/// The number of the face of the seat.
pub fn face_at(shapes: &Shapes, body: &Body, p: Vec3) -> Result<u32> {
    let near = Tree::new(&body.mesh)?.nearest(p).triangle;
    let parts = topology(shapes, body)?;
    Ok(parts.faces.iter().position(|face| face.triangles.contains(&near)).expect("a face") as u32)
}

/// The border of a row [kind, hole, numbers]; a hole runs clockwise.
fn border(row: &[f64]) -> Vec<Segment> {
    let hole = row[1] == 1.0;
    if row[0] == 1.0 {
        let frame = Frame { origin: v(row[2], row[3], 0.0), ..Frame::WORLD };
        let (start, end) = if hole { (TAU, 0.0) } else { (0.0, TAU) };
        return vec![Segment { curve: Curve::Circle { frame, radius: row[4] }, start, end }];
    }
    let mut corners: Vec<Vec3> = row[2..].chunks(2).map(|p| v(p[0], p[1], 0.0)).collect();
    if hole {
        corners.reverse();
    }
    (0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect()
}

/// The areas of the stamp.
pub fn areas(case: &Case) -> Vec<Area> {
    let mut found: Vec<Area> = Vec::new();
    for row in case.rows("areas") {
        let border = numbered(border(&row));
        match found.last_mut() {
            Some(area) if row[1] == 1.0 => area.borders.push(border),
            _ => found.push(Area { place: Frame::WORLD, borders: vec![border], size: 0.0, centre: Vec3::ZERO }),
        }
    }
    found
}

/// The flat body of areas between two heights.
pub fn prisms(shapes: &mut Shapes, case: &Case, from: f64, to: f64) -> Result<Body> {
    let step = |area: &Area| {
        let borders = &area.borders;
        extrude(shapes, &Extrude { place: Frame::WORLD, borders, start: from, end: to, taper: [0.0; 2], solid: true })
    };
    let found = areas(case).iter().map(step).collect::<Result<Vec<_>>>()?;
    match &found[..] {
        [one] => Ok(one.clone()),
        _ => join(shapes, &found.iter().collect::<Vec<_>>()),
    }
}

/// A relief of revolution on the side `up` (1 or -1) of the plane z = 0: a frustum or a dome.
pub fn relief(shapes: &mut Shapes, case: &Case, up: f64) -> Result<Body> {
    if has(case, "frustum") {
        let f = case.list("frustum");
        let low = End { centre: v(f[0], f[1], 0.0), radius: f[2] };
        let high = End { centre: v(f[0], f[1], up * f[4]), radius: f[3] };
        return cone(shapes, low, high);
    }
    let d = case.list("dome");
    let (radius, height) = (d[2], d[3]);
    let ball = sphere(shapes, v(d[0], d[1], -up * (radius - height)), radius)?;
    let size = v(2.0 * radius, 2.0 * radius, radius);
    let half = cuboid(shapes, &Frame { origin: v(d[0], d[1], up * radius / 2.0), ..Frame::WORLD }, size)?;
    intersect(shapes, &ball, &half)
}

/// What the judges measure on a body, with the box around its exact faces: that of `body::measure` is the box of the
/// facets, which may be 0.002 mm too small.
pub fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let mut found = ours::body(shapes, body)?;
    let parts = topology(shapes, body)?;
    let mut ends = [f64::INFINITY; 6];
    for face in 0..parts.faces.len() {
        let bounds = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        let own = [bounds.min.x, bounds.min.y, bounds.min.z, -bounds.max.x, -bounds.max.y, -bounds.max.z];
        ends.iter_mut().zip(own).for_each(|(end, own)| *end = end.min(own));
    }
    let [a, b, c, d, e, f] = ends;
    found.values.iter_mut().filter(|(name, _)| name == "box").for_each(|(_, value)| *value = vec![a, b, c, -d, -e, -f]);
    Ok(found)
}
