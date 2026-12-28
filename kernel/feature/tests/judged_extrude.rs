// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The extrusions against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/extrude_*.txt`.

#[path = "judged_extrude/drawn.rs"]
mod drawn;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, topology};
use drawn::{PLAIN, areas};
use feature::{Axis, End, Extrusion, Start, Thin, Until, cone, cuboid, extrusion, sphere, torus};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};

/// Upwards from the plane of the outline, with the tapers of the case: one, or one for each piece.
fn raised(case: &Case, step: Extrusion) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let areas = areas(&case.rows("outline"))?;
    let single: Vec<(u32, [f64; 2])> =
        (0..).zip(case.list("degrees")).map(|(number, taper)| (number, [0.0, taper.to_radians()])).collect();
    let (taper, single) = if single.len() == 1 { (single[0].1, &[][..]) } else { ([0.0; 2], &single[..]) };
    let ends = [None, Some(Until::At(case.number("height")))];
    let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends, taper, single, ..step })?;
    ours::body(&shapes, &body)
}

#[test]
fn curves() {
    compare("extrude_curves", |case| raised(case, PLAIN));
}

/// Where nothing is left before the end, the judges end in a tip or an edge.
#[test]
fn events() {
    compare("extrude_events", |case| raised(case, Extrusion { closes: true, ..PLAIN }));
}

#[test]
fn several_areas() {
    compare("extrude_areas", |case| raised(case, PLAIN));
}

#[test]
fn sides() {
    compare("extrude_sides", |case| raised(case, Extrusion { closes: true, ..PLAIN }));
}

#[test]
fn open() {
    compare("extrude_open", |case| raised(case, Extrusion { solid: false, ..PLAIN }));
}

#[test]
fn thin() {
    compare("extrude_thin", |case| {
        let thin = Thin { inwards: case.number("inwards"), outwards: case.number("outwards") };
        raised(case, Extrusion { thin: Some(thin), ..PLAIN })
    });
}

/// Between the ends of the case, along a direction, from a plane beside the outline.
#[test]
fn way() {
    compare("extrude_way", |case| {
        let mut shapes = Shapes::default();
        let areas = areas(&case.rows("outline"))?;
        let (ends, taper) = (case.list("ends"), case.list("degrees"));
        let end = |i: usize| (ends[i] > 0.0).then(|| Until::At(ends[i]));
        let step = Extrusion {
            areas: &areas,
            direction: Some(vector(&case.list("way"))),
            start: Start::At(case.number("start")),
            ends: [end(0), end(1)],
            taper: [taper[0].to_radians(), taper[1].to_radians()],
            ..PLAIN
        };
        let body = extrusion(&mut shapes, &step)?;
        ours::body(&shapes, &body)
    });
}

/// Up to chosen faces, to the surface of one, or to the whole body.
#[test]
fn to() {
    compare("extrude_to", |case| up_to(case, true));
}

#[test]
fn sheet() {
    compare("extrude_sheet", |case| up_to(case, false));
}

fn up_to(case: &Case, solid: bool) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let (target, chosen) = target(&mut shapes, case)?;
    let parts = topology(&shapes, &target)?;
    let faces: Vec<u32> = (0..parts.faces.len() as u32)
        .filter(|i| {
            let surface = &shapes.surfaces[parts.faces[*i as usize].surface as usize];
            chosen.iter().any(|place| surface.nearest(*place).distance.abs() < 1e-6)
        })
        .collect();
    let beyond = case.number("beyond");
    let surface = shapes.surfaces[parts.faces[faces[0] as usize].surface as usize].clone();
    let end = match case.word("by") {
        "surface" => Until::Surface { surface: &surface, beyond },
        _ => Until::Faces { body: &target, topology: &parts, faces: &faces, beyond },
    };
    let areas = areas(&case.rows("outline"))?;
    let step = Extrusion {
        areas: &areas,
        direction: Some(vector(&case.list("way"))),
        ends: [None, Some(end)],
        taper: [0.0, case.number("degrees").to_radians()],
        solid,
        ..PLAIN
    };
    let body = extrusion(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

fn vector(n: &[f64]) -> Vec3 {
    Vec3::new(n[0], n[1], n[2])
}

/// The body of a case at which an extrusion ends, and a place on each chosen face.
fn target(shapes: &mut Shapes, case: &Case) -> Result<(Body, Vec<Vec3>)> {
    if case.word("target") == "profile" {
        // The section lies upright: its y is z
        let place = Frame { origin: Vec3::new(0.0, 40.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let section = areas(&case.rows("profile"))?;
        let step = Extrusion { place, areas: &section, ends: [None, Some(Until::At(80.0))], ..PLAIN };
        let body = extrusion(shapes, &step)?;
        let middle = |number: f64| {
            let (_, piece) = section.iter().flatten().flatten().find(|(i, _)| *i == number as u32).expect("a piece");
            place.point(piece.curve.point((piece.start + piece.end) / 2.0) + Vec3::Z * 40.0)
        };
        return Ok((body, case.list("faces").into_iter().map(middle).collect()));
    }
    let n = case.list("profile");
    Ok(match case.word("target") {
        "ball" => {
            let centre = vector(&n);
            (sphere(shapes, centre, n[3])?, vec![centre + Vec3::Z * n[3]])
        }
        "cone" => {
            let tip = Vec3::new(0.0, 0.0, n[0]);
            let end = |up: f64, radius: f64| End { centre: tip + Vec3::Z * up, radius };
            (cone(shapes, end(0.0, 0.0), end(n[2], n[1]))?, vec![tip + Vec3::new(n[1], 0.0, n[2]) * 0.5])
        }
        _ => {
            let origin = Vec3::new(0.0, 0.0, n[2]);
            let axis = Axis { origin, direction: Vec3::Z };
            (torus(shapes, &axis, n[0], n[1])?, vec![origin + Vec3::X * (n[0] + n[1])])
        }
    })
}

/// Up to the next body on the way, or through all of them.
#[test]
fn next() {
    compare("extrude_next", |case| {
        let mut shapes = Shapes::default();
        let mut bodies = Vec::new();
        for b in case.rows("blocks").iter().filter(|b| b[3] > 0.0) {
            let size = vector(&b[3..]);
            let place = Frame { origin: vector(&b) + size * 0.5, ..Frame::WORLD };
            bodies.push(cuboid(&mut shapes, &place, size)?);
        }
        let ball = case.list("ball");
        if ball[3] > 0.0 {
            bodies.push(sphere(&mut shapes, vector(&ball), ball[3])?);
        }
        let bar = case.list("bar");
        if bar[3] > 0.0 {
            let half = Vec3::new(bar[4], bar[5], 0.0) * (20.0 / bar[4].hypot(bar[5]));
            let end = |by: Vec3| End { centre: vector(&bar) + by, radius: bar[3] };
            bodies.push(cone(&mut shapes, end(-half), end(half))?);
        }
        let bodies: Vec<&Body> = bodies.iter().collect();
        let areas = areas(&case.rows("outline"))?;
        let end = |side: &str| match case.word(side) {
            "next" => Some(Until::Bodies { bodies: &bodies, beyond: case.number("beyond") }),
            "through" => Some(Until::Through { bodies: &bodies }),
            _ => None,
        };
        let step = Extrusion {
            areas: &areas,
            start: Start::At(case.number("start")),
            ends: [end("back"), end("ahead")],
            taper: [case.number("degrees").to_radians(); 2],
            ..PLAIN
        };
        let body = extrusion(&mut shapes, &step)?;
        ours::body(&shapes, &body)
    });
}
