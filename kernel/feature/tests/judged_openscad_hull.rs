// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull of bodies and points against OpenCascade and OpenSCAD: the cases
//! `kernel/cases/judged/openscad_hull.txt`. What a row of `parts` means stands in `cases/judges/ops/openscad_hull.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Patch;
use body::{Body, Shapes, topology};
use feature::{Axis, End, Extrude, Hulled, cone, cuboid, extrude, hull, moved, sphere, torus, turn};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};

fn at(v: &[f64]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn block(shapes: &mut Shapes, corner: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: corner + size * 0.5, ..Frame::WORLD }, size)
}

fn prism(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let corners: Vec<Vec3> = row[3..].chunks(2).map(|c| Vec3::new(c[0], c[1], 0.0)).collect();
    let mut borders = Vec::new();
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let direction = (b - a).unit().ok_or_else(|| Error::refused("a side of no length"))?;
        borders.push((0, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }));
    }
    let place = Frame { origin: Vec3::Z * row[1], ..Frame::WORLD };
    let step = Extrude { place, borders: &[borders], start: 0.0, end: row[2] - row[1], taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}

/// The bodies and points of one row.
fn part(shapes: &mut Shapes, row: &[f64], points: &mut Vec<Vec3>) -> Result<Option<Body>> {
    Ok(Some(match row[0] as i32 {
        0 => sphere(shapes, at(&row[1..]), row[4])?,
        1 => {
            let bottom = End { centre: at(&row[1..]), radius: row[7] };
            cone(shapes, bottom, End { centre: at(&row[4..]), radius: row[8] })?
        }
        2 => {
            let (corner, size) = (at(&row[1..]), at(&row[4..]));
            let straight = block(shapes, corner, size)?;
            if row[7] == 0.0 {
                straight
            } else {
                let way = turn(&Axis { origin: corner, direction: Vec3::Z }, row[7].to_radians())?;
                moved(shapes, &straight, &way)?
            }
        }
        3 => torus(shapes, &Axis { origin: at(&row[1..]), direction: Vec3::Z }, row[4], row[5])?,
        4 => {
            points.extend(row[1..].chunks(3).map(at));
            return Ok(None);
        }
        5 => prism(shapes, row)?,
        6 => {
            let (centre, r) = (at(&row[1..]), row[4]);
            let ball = sphere(shapes, centre, r)?;
            let above = block(shapes, centre - Vec3::new(2.0 * r, 2.0 * r, 0.0), Vec3::new(4.0, 4.0, 2.0) * r)?;
            body::intersect(shapes, &ball, &above)?
        }
        7 => {
            let (corner, size, side) = (at(&row[1..]), at(&row[4..]), row[7]);
            let all = block(shapes, corner, size)?;
            let inside = corner + Vec3::new((size.x - side) / 2.0, (size.y - side) / 2.0, -1.0);
            let hole = block(shapes, inside, Vec3::new(side, side, size.z + 2.0))?;
            body::cut(shapes, &all, &[&hole])?
        }
        _ => return Err(Error::broken("a part of an unknown kind")),
    }))
}

/// What `ours::body` says, but with the box around the exact faces. That around the facets of a ball in a slanted place can
/// be 0.002 mm too small, as `body::measure` says.
fn measured(shapes: &Shapes, body: &Body) -> Result<judged::Ours> {
    let mut all = ours::body(shapes, body)?;
    let parts = topology(shapes, body)?;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for face in 0..parts.faces.len() {
        let one = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        for (axis, (min, max)) in
            [(one.min.x, one.max.x), (one.min.y, one.max.y), (one.min.z, one.max.z)].into_iter().enumerate()
        {
            (low[axis], high[axis]) = (low[axis].min(min), high[axis].max(max));
        }
    }
    if let Some((_, values)) = all.values.iter_mut().find(|(name, _)| name == "box") {
        *values = [low, high].concat();
    }
    Ok(all)
}

#[test]
fn hulls() {
    judged::compare("openscad_hull", |case| {
        let mut shapes = Shapes::default();
        let (mut bodies, mut points) = (Vec::new(), Vec::new());
        for row in case.rows("parts") {
            bodies.extend(part(&mut shapes, &row, &mut points)?);
        }
        let mut parts: Vec<Hulled> = bodies.iter().map(Hulled::Body).collect();
        if !points.is_empty() {
            parts.push(Hulled::Points(&points));
        }
        let body = hull(&mut shapes, &parts)?;
        measured(&shapes, &body)
    });
}
