// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters of real fonts on the faces of bodies, pushed straight or wrapped, beside OpenCascade and OpenSCAD.
//!
//! The cases come from `cases/judges/ops/text_faces.py` and `text_wrapped.py`. The letters are those of Liberation Sans
//! and DejaVu Sans as the font files have them, without the changes of their programs, which the judges do not run.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, topology};
use feature::{Axis, End, Ends, Relief, Seat, cone, cuboid, letters_straight, letters_wrapped, moved, sphere, turn};
use geom::{Frame, Surface};
use io::font::Face;
use judged::Case;
use num::{Error, Result, Vec2, Vec3};
use sketch::Area;
use sketch::letters::{Font, Spot, areas};

/// The letters of a case in the plane z = 0.
fn letters(case: &Case) -> Result<Vec<Area>> {
    let face = Face::read(case.file("font"), 0)?;
    let scale = case.number("em") / face.units_per_em;
    let mut found = Vec::new();
    let mut next = 0;
    for (code, x) in case.list("codes").iter().zip(case.list("xs")) {
        let character = char::from_u32(*code as u32).ok_or_else(|| Error::argument("no character"))?;
        let glyph = face.glyph(character).ok_or_else(|| Error::argument("a character that the font lacks"))?;
        let spot = Spot { origin: Vec2::new(x, 0.0), right: Vec2::new(scale, 0.0), up: Vec2::new(0.0, scale) };
        found.extend(areas(&face.plain_outline(glyph)?, spot, &mut next)?);
    }
    Ok(found)
}

fn vector(case: &Case, name: &str) -> Vec3 {
    let [x, y, z] = case.three(name);
    Vec3::new(x, y, z)
}

fn relief(case: &Case) -> Relief {
    if case.word("relief") == "raised" { Relief::Raised } else { Relief::Cut }
}

fn built(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (size, at) = (case.list("size"), vector(case, "at"));
    match case.word("body") {
        "box" => {
            let size = Vec3::new(size[0], size[1], size[2]);
            let body = cuboid(shapes, &Frame { origin: at + size * 0.5, ..Frame::WORLD }, size)?;
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };
            let turned = turn(&axis, case.number("tilt").to_radians())?;
            moved(shapes, &body, &turned)
        }
        "rod" => {
            let end = |x: f64| End { centre: at + Vec3::X * x, radius: size[0] };
            cone(shapes, end(0.0), end(size[1]))
        }
        "ball" => sphere(shapes, at, size[0]),
        other => Err(Error::argument(format!("no body {other}"))),
    }
}

#[test]
#[ignore = "needs the fonts Liberation Sans and DejaVu Sans"]
fn text_faces() {
    judged::compare("text_faces", |case| {
        let mut shapes = Shapes::default();
        let body = built(&mut shapes, case)?;
        let place = Frame::new(vector(case, "origin"), vector(case, "z"), vector(case, "x"));
        let place = place.ok_or_else(|| Error::argument("no frame"))?;
        let end = if case.word("ends") == "along" { Ends::Along } else { Ends::Flat };
        let areas = letters(case)?;
        let done = letters_straight(&mut shapes, &body, &areas, &place, case.number("h"), relief(case), end)?;
        ours::body(&shapes, &done)
    });
}

/// The number of the round face of a body on which a seat lies, inside of a bore or outside.
fn round_face(shapes: &Shapes, body: &Body, inner: bool) -> Result<u32> {
    let found = topology(shapes, body)?;
    let round = |face: &body::Face| {
        let surface = &shapes.surfaces[face.surface as usize];
        matches!(surface, Surface::Cylinder { .. } | Surface::Cone { .. }) && face.reversed == inner
    };
    let number = found.faces.iter().position(round).ok_or_else(|| Error::argument("no round face"))?;
    Ok(number as u32)
}

/// A rod, a tube or a cone along its axis.
fn round_body(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (origin, axis) = (vector(case, "origin"), vector(case, "axis"));
    let axis = axis.unit().ok_or_else(|| Error::argument("no axis"))?;
    let [bottom, top] = case.two("radii");
    let length = case.number("length");
    let end = |at: f64, radius: f64| End { centre: origin + axis * at, radius };
    if case.word("inner") != "1" {
        return cone(shapes, end(0.0, bottom), end(length, top));
    }
    let outer = bottom + case.number("wall");
    let whole = cone(shapes, end(0.0, outer), end(length, outer))?;
    let bore = cone(shapes, end(0.0, bottom), end(length, top))?;
    body::cut(shapes, &whole, &[&bore])
}

/// The body of a case of wrapped letters.
fn wrapped_body(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let body = round_body(shapes, case)?;
    let face = round_face(shapes, &body, case.word("inner") == "1")?;
    let seat = Seat { point: vector(case, "point"), direction: vector(case, "direction") };
    let areas = letters(case)?;
    letters_wrapped(shapes, &body, face, &areas, &seat, case.number("h"), relief(case))
}

#[test]
#[ignore = "needs the fonts Liberation Sans and DejaVu Sans"]
fn text_wrapped() {
    judged::compare("text_wrapped", |case| {
        let mut shapes = Shapes::default();
        let done = wrapped_body(&mut shapes, case)?;
        ours::body(&shapes, &done)
    });
}
