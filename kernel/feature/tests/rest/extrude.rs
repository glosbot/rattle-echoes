// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions that begin in a plane beside the sketch or at faces of a body, on tilted sketch planes.

use crate::judged::{Case, compare};
use crate::ours;
use crate::shared::{shape, vector};
use body::{Body, Shapes, topology};
use feature::{Axis, End, Extrusion, Start, Until, cone, extrusion, sew, turn};
use geom::Frame;
use num::{Result, Vec3};

/// The sketch plane: turned by `tilt` degrees around `spin` through the origin, then moved to `origin`.
fn place(case: &Case) -> Result<Frame> {
    let spin = vector(&case.list("spin"));
    let axis = Axis { origin: Vec3::ZERO, direction: spin / spin.length() };
    let turned = turn(&axis, case.number("tilt").to_radians())?;
    Ok(Frame {
        origin: vector(&case.list("origin")),
        x: turned.vector(Vec3::X),
        y: turned.vector(Vec3::Y),
        z: turned.vector(Vec3::Z),
    })
}

fn begin<'a>(areas: &'a [Vec<sketch::Border>], place: Frame, start: Start<'a>) -> Extrusion<'a> {
    Extrusion {
        place,
        areas,
        direction: None,
        start,
        ends: [None, None],
        taper: [0.0; 2],
        single: &[],
        thin: None,
        solid: true,
        closes: false,
    }
}

#[test]
fn from_a_plane_beside_the_sketch() {
    compare("validate-rest-extrude", |case| {
        let mut shapes = Shapes::default();
        let areas = vec![vec![shape(&case.list("shape"))?]];
        let place = place(case)?;
        let body = match case.name.as_str() {
            "from_round" => from_round(&mut shapes, case, &areas, place)?,
            name if name.starts_with("from_") => from_slope(&mut shapes, case, &areas, place)?,
            _ => {
                let (ends, degrees) = (case.list("ends"), case.list("degrees"));
                let end = |i: usize| (ends[i] > 0.0).then(|| Until::At(ends[i]));
                let step = Extrusion {
                    ends: [end(0), end(1)],
                    taper: [degrees[0].to_radians(), degrees[1].to_radians()],
                    ..begin(&areas, place, Start::At(case.number("start")))
                };
                extrusion(&mut shapes, &step)?
            }
        };
        ours::body(&shapes, &body)
    });
}

/// From the slanted top of a block, z = level + slope x, that reaches beyond the outline.
fn from_slope(shapes: &mut Shapes, case: &Case, areas: &[Vec<sketch::Border>], place: Frame) -> Result<Body> {
    let (level, slope) = (case.number("level"), case.number("slope"));
    let corner = |x: f64, y: f64, z: f64| place.point(Vec3::new(x, y, z));
    let top = |x: f64, y: f64| corner(x, y, level + slope * x);
    let low = |x: f64, y: f64| corner(x, y, level - 30.0);
    let (a, b) = ((-20.0, -20.0), (20.0, 20.0));
    let t = [top(a.0, a.1), top(b.0, a.1), top(b.0, b.1), top(a.0, b.1)];
    let l = [low(a.0, a.1), low(b.0, a.1), low(b.0, b.1), low(a.0, b.1)];
    let mut faces = vec![vec![t.to_vec()], vec![vec![l[3], l[2], l[1], l[0]]]];
    faces.extend((0..4).map(|i| vec![vec![l[i], l[(i + 1) % 4], t[(i + 1) % 4], t[i]]]));
    let block = sew(shapes, &faces)?;
    behind_the_upper_face(shapes, case, areas, place, &block)
}

/// From the round underside of a bar along y.
fn from_round(shapes: &mut Shapes, case: &Case, areas: &[Vec<sketch::Border>], place: Frame) -> Result<Body> {
    let end = |y: f64| End { centre: place.point(Vec3::new(0.0, y, case.number("level"))), radius: case.number("bar") };
    let bar = cone(shapes, end(-30.0), end(30.0))?;
    behind_the_upper_face(shapes, case, areas, place, &bar)
}

/// Begins at one face of `body`, the highest one or the large round one, and ends `length` further.
fn behind_the_upper_face(
    shapes: &mut Shapes,
    case: &Case,
    areas: &[Vec<sketch::Border>],
    place: Frame,
    body: &Body,
) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let height = |i: &u32| place.local(parts.faces[*i as usize].centre).z;
    let all = 0..parts.faces.len() as u32;
    let top = if case.name == "from_round" {
        // The round face, the only one with an area that large
        all.max_by(|a, b| parts.faces[*a as usize].area.total_cmp(&parts.faces[*b as usize].area))
    } else {
        all.max_by(|a, b| height(a).total_cmp(&height(b)))
    };
    let faces = [top.expect("a face")];
    let step = Extrusion {
        ends: [None, Some(Until::At(case.number("length")))],
        ..begin(areas, place, Start::Faces { body, topology: &parts, faces: &faces })
    };
    extrusion(shapes, &step)
}
