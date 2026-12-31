// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids filled with bars against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/lattice_fill.txt`.

// It finds the cases by CARGO_MANIFEST_DIR, which the build hands on where a file of this folder names it.
#[path = "../../cases/judged.rs"]
mod judged;
mod refined;

use body::{Body, Shapes};
use feature::{Axis, cuboid, sphere, torus};
use geom::Frame;
use judged::{Case, Ours};
use lattice::{Bar, Lattice, Struts, bars, bars_everywhere, fill_body, repeat, struts};
use num::{Result, Vec3};
use refined::{Piece, compare, refined};

fn v(all: &[f64]) -> Vec3 {
    Vec3::new(all[0], all[1], all[2])
}

/// The body made smaller by this much all around, as functions of which the largest counts, and its box.
fn sides(case: &Case, less: f64) -> (Vec<Piece>, Vec3) {
    let same = |r: f64| Vec3::new(r, r, r);
    match case.word("body") {
        "ball" => {
            let r = case.number("r") - less;
            (vec![Box::new(move |p| p.length() - r)], same(r))
        }
        "ring" => {
            let (major, minor) = (case.number("R"), case.number("r") - less);
            let far = move |p: Vec3| (p.x.hypot(p.y) - major).hypot(p.z) - minor;
            (vec![Box::new(far)], Vec3::new(major + minor, major + minor, minor))
        }
        "block" => {
            let size = v(&case.three("size"));
            let mut all: Vec<Piece> = Vec::new();
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                all.push(Box::new(move |p| p.dot(axis) - size.dot(axis) + less));
                all.push(Box::new(move |p| less - p.dot(axis)));
            }
            (all, size)
        }
        other => panic!("no body {other}"),
    }
}

fn largest(all: &[Piece], p: Vec3) -> f64 {
    all.iter().map(|piece| piece(p)).fold(f64::NEG_INFINITY, f64::max)
}

fn solid(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.word("body") {
        "ball" => sphere(shapes, Vec3::ZERO, case.number("r")),
        "ring" => torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, case.number("R"), case.number("r")),
        _ => {
            let size = v(&case.three("size"));
            cuboid(shapes, &Frame { origin: size * 0.5, ..Frame::WORLD }, size)
        }
    }
}

fn made(case: &Case) -> Result<Ours> {
    let skin = case.number("skin");
    let (outer, far) = sides(case, 0.0);
    // The bars one by one, as far as they reach into the body.
    let given: Vec<Bar> = if case.name.contains("own_bars") {
        let bar = |row: &Vec<f64>| Bar { from: v(row), to: v(&row[3..]), radius: [row[6], row[7]] };
        case.rows("bars").iter().map(bar).collect()
    } else {
        let (cell, bars) = cell(case)?;
        let around = |far: f64, side: f64| (far / side).ceil() as u32 + 1;
        let count = [around(far.x, cell.x), around(far.y, cell.y), around(far.z, cell.z)];
        let first =
            Vec3::new(-cell.x * f64::from(count[0]), -cell.y * f64::from(count[1]), -cell.z * f64::from(count[2]));
        let all = repeat(&bars, cell, count.map(|count| 2 * count))?;
        all.iter().map(|bar| Bar { from: bar.from + first, to: bar.to + first, ..*bar }).collect()
    };
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, case)?;
    // Coarse enough to be made soon, and fine enough that the divided mesh leads to the true sizes: 0.07 is not.
    let (step, limit) = (1.0, 0.04);
    let filled = if case.name.contains("own_bars") {
        fill_body(&mut shapes, &body, &bars(&given)?, skin, step, limit)?
    } else {
        let (cell, bars) = cell(case)?;
        fill_body(&mut shapes, &body, &bars_everywhere(&bars, cell)?, skin, step, limit)?
    };
    let mut pieces = sides(case, 0.0).0;
    let inner = if skin > 0.0 { sides(case, skin).0 } else { Vec::new() };
    if skin > 0.0 {
        // Seen from the material the inner side of the skin is turned round. Each of its sides is a piece.
        pieces.extend(sides(case, skin).0.into_iter().map(|side| Box::new(move |p| -side(p)) as Piece));
    }
    for bar in &given {
        pieces.push(Box::new(bars(&[*bar])?));
    }
    let net = bars(&given)?;
    let whole = move |p: Vec3| {
        let material = if inner.is_empty() { net(p) } else { net(p).min(-largest(&inner, p)) };
        largest(&outer, p).max(material)
    };
    // What `fill_body` promises for the surfaces inside
    let promised = 1.25 * limit;
    Ok(refined(&Lattice::of(&filled)?, &pieces, whole, promised))
}

fn cell(case: &Case) -> Result<(Vec3, Vec<Bar>)> {
    let kind = match case.word("kind") {
        "cubic" => Struts::Cubic,
        "body_centred" => Struts::BodyCentred,
        "face_centred" => Struts::FaceCentred,
        "octet" => Struts::Octet,
        other => panic!("no kind {other}"),
    };
    let cell = v(&case.three("cell"));
    Ok((cell, struts(kind, cell, case.number("radius"))?))
}

#[test]
fn filled_bodies_as_the_judges_have_them() {
    compare("lattice_fill", |_| true, &[], made);
}
