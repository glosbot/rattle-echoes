// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Minkowski sums against OpenCascade and OpenSCAD: the cases `kernel/cases/judged/openscad_minkowski.txt`. What a row
//! of a body means stands in `cases/judges/ops/openscad_minkowski.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Patch;
use body::{Body, Shapes, topology};
use feature::{Axis, End, Extrude, Hulled, cone, cuboid, extrude, hull, minkowski, moved, sphere, turn};
use geom::{Curve, Frame, Segment};
use num::{Error, Fault, Matrix, Result, Vec3};

fn at(v: &[f64]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn block(shapes: &mut Shapes, corner: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: corner + size * 0.5, ..Frame::WORLD }, size)
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

fn prism(shapes: &mut Shapes, corner: Vec3, outline: &[(f64, f64)], height: f64, solid: bool) -> Result<Body> {
    let corners: Vec<Vec3> = outline.iter().map(|(x, y)| Vec3::new(*x, *y, 0.0)).collect();
    let mut borders = Vec::new();
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let direction = (b - a).unit().ok_or_else(|| Error::refused("a side of no length"))?;
        borders.push((0, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }));
    }
    let place = Frame { origin: corner, ..Frame::WORLD };
    let step = Extrude { place, borders: &[borders], start: 0.0, end: height, taper: [0.0; 2], solid };
    extrude(shapes, &step)
}

/// The body of one row.
fn solid(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    Ok(match row[0] as i32 {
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
        4 => {
            let points: Vec<Vec3> = row[1..].chunks(3).map(at).collect();
            hull(shapes, &[Hulled::Points(&points)])?
        }
        6 => {
            let (w, d, s, t) = (row[4], row[5], row[6], row[7]);
            let outline = [(0.0, 0.0), (w, 0.0), (w, s), (t, s), (t, d), (0.0, d)];
            prism(shapes, at(&row[1..]), &outline, row[8], true)?
        }
        7 => {
            let (corner, size, side) = (at(&row[1..]), at(&row[4..]), row[7]);
            let all = block(shapes, corner, size)?;
            let inside = corner + Vec3::new((size.x - side) / 2.0, (size.y - side) / 2.0, -1.0);
            let hole = block(shapes, inside, Vec3::new(side, side, size.z + 2.0))?;
            body::cut(shapes, &all, &[&hole])?
        }
        8 => {
            let (corner, size, radius) = (at(&row[1..]), at(&row[4..]), row[7]);
            let all = block(shapes, corner, size)?;
            let middle = corner + Vec3::new(size.x / 2.0, size.y / 2.0, -1.0);
            let pin = rod(shapes, middle, middle + Vec3::Z * (size.z + 2.0), radius)?;
            body::cut(shapes, &all, &[&pin])?
        }
        10 => {
            let outline = [(0.0, 0.0), (row[4], 0.0), (row[4], row[5]), (0.0, row[5])];
            prism(shapes, at(&row[1..]), &outline, 2.0, false)?
        }
        11 => {
            let cube = block(shapes, at(&row[1..]), at(&row[4..]))?;
            body::cut(shapes, &cube, &[&cube])?
        }
        _ => return Err(Error::broken("a body of an unknown kind")),
    })
}

/// What `ours::body` says, but with the box around the exact faces. That around the facets of a ball in a slanted place
/// can be 0.002 mm too small, as `body::measure` says.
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
fn sums() {
    judged::compare("openscad_minkowski", |case| {
        let mut shapes = Shapes::default();
        let one = solid(&mut shapes, &case.list("a"))?;
        let two = solid(&mut shapes, &case.list("b"))?;
        let body = minkowski(&mut shapes, &one, &two)?;
        measured(&shapes, &body)
    });
}

/// A round hole with a box has no exact answer here, and says so. It is not a case of the file, because what nobody has
/// written yet is no refusal there.
#[test]
fn a_round_hole_with_a_box_is_missing() {
    let mut shapes = Shapes::default();
    let plate = solid(&mut shapes, &[8.0, 0.0, 0.0, 0.0, 30.0, 20.0, 4.0, 5.0]).unwrap();
    let cube = block(&mut shapes, Vec3::ZERO, Vec3::new(2.0, 2.0, 2.0)).unwrap();
    assert_eq!(minkowski(&mut shapes, &plate, &cube).unwrap_err().fault, Fault::Missing);
}
