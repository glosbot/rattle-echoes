// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The mesh of a function against OpenCascade, OpenSCAD and formulas: the cases of `kernel/cases/judged/lattice_mesh.txt`.

// It finds the cases by CARGO_MANIFEST_DIR, which the build hands on where a file of this folder names it.
#[path = "../../cases/judged.rs"]
mod judged;
mod refined;

use judged::{Case, Ours};
use lattice::mesh;
use num::{Result, Vec3};
use refined::{Piece, compare, refined};
use std::f64::consts::PI;
use std::sync::Arc;

fn v([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The pieces of a body, and which of them are joined: the body is what all of a group have in common, and all groups.
fn shape(case: &Case) -> Vec<Vec<Piece>> {
    let at = || v(case.three("at"));
    let ball = |centre: Vec3, r: f64| -> Piece { Box::new(move |p| (p - centre).length() - r) };
    let flat = |axis: Vec3, to: f64| -> Piece { Box::new(move |p| p.dot(axis) - to) };
    let round = |centre: Vec3, r: f64| -> Piece { Box::new(move |p| (p.x - centre.x).hypot(p.y - centre.y) - r) };
    let ends = |half: f64| [flat(Vec3::Z, at().z + half), flat(-Vec3::Z, half - at().z)];
    let block = |low: Vec3, high: Vec3| {
        let sides = [Vec3::X, Vec3::Y, Vec3::Z].into_iter();
        sides.flat_map(|axis| [flat(axis, high.dot(axis)), flat(-axis, -low.dot(axis))]).collect::<Vec<Piece>>()
    };
    let r = |name: &str| case.number(name);
    match case.word("shape") {
        "ball" => vec![vec![ball(at(), r("r"))]],
        "ring" => {
            let (centre, major, minor) = (at(), r("R"), r("r"));
            let far = move |p: Vec3| ((p.x - centre.x).hypot(p.y - centre.y) - major).hypot(p.z - centre.z) - minor;
            vec![vec![Box::new(far)]]
        }
        "block" => {
            let half = v(case.three("size")) * 0.5;
            vec![block(at() - half, at() + half)]
        }
        "cylinder" => vec![ends(r("h") / 2.0).into_iter().chain([round(at(), r("r"))]).collect()],
        "cone" => {
            let (centre, low, top, h) = (at(), r("r"), r("top"), r("h"));
            let side = move |p: Vec3| {
                let wide = low + (top - low) * ((p.z - centre.z) / h + 0.5);
                ((p.x - centre.x).hypot(p.y - centre.y) - wide) * h / h.hypot(low - top)
            };
            vec![ends(h / 2.0).into_iter().chain([Box::new(side) as Piece]).collect()]
        }
        "tube" => {
            let (centre, inner) = (at(), r("inner"));
            let bore = move |p: Vec3| inner - (p.x - centre.x).hypot(p.y - centre.y);
            let sides = [round(at(), r("r")), Box::new(bore) as Piece];
            vec![ends(r("h") / 2.0).into_iter().chain(sides).collect()]
        }
        "two_balls" => vec![vec![ball(at(), r("r"))], vec![ball(v(case.three("other")), r("r"))]],
        "block_less_ball" => {
            let (size, r) = (v(case.three("size")), r("r"));
            let hollow = move |p: Vec3| r - (p - size).length();
            vec![block(Vec3::ZERO, size).into_iter().chain([Box::new(hollow) as Piece]).collect()]
        }
        other => panic!("no shape {other}"),
    }
}

fn made(case: &Case) -> Result<Ours> {
    let groups = Arc::new(shape(case));
    let (low, high) = (v(case.three("low")), v(case.three("high")));
    let own = groups.clone();
    let body = move |p: Vec3| {
        let group = |all: &Vec<Piece>| all.iter().map(|piece| piece(p)).fold(f64::NEG_INFINITY, f64::max);
        own.iter().map(group).fold(f64::INFINITY, f64::min)
    };
    let (step, limit) = (1.0, 0.01);
    let mesh = mesh(&body, low, high, step, limit)?;
    // The box in which it is meshed cuts it off.
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let mut pieces: Vec<Piece> = shape(case).into_iter().flatten().collect();
    for axis in axes {
        pieces.push(Box::new(move |p| p.dot(axis) - high.dot(axis)));
        pieces.push(Box::new(move |p| low.dot(axis) - p.dot(axis)));
    }
    let whole = move |p: Vec3| {
        let beside = |axis: &Vec3| (p.dot(*axis) - high.dot(*axis)).max(low.dot(*axis) - p.dot(*axis));
        axes.iter().map(beside).fold(body(p), f64::max)
    };
    let ours = refined(&mesh, &pieces, whole, limit);
    if case.name == "balls_touch" {
        // At the distance x from the common point the gap is x² / r. It is thinner than the limit up to x² = limit r, and
        // there the neck can take away a disc from both balls: 2 π limit r of 8 π r².
        let (r, area) = (case.number("r"), ours.values.iter().find(|(name, _)| name == "area").unwrap().1[0]);
        let part = (area / (8.0 * PI * r * r) - 1.0).abs();
        assert!(part <= limit / (4.0 * r), "the neck takes {part} of the area");
    }
    Ok(ours)
}

#[test]
fn known_bodies_as_the_judges_have_them() {
    // Two balls that touch in one point: the gap around it is thinner than the limit, and such a gap counts as nothing. So
    // the mesh is one body with a neck there; its volume is right.
    let touch: &[&str] = &["bodies: we count 1, ", "area differs by "];
    compare("lattice_mesh", |_| true, &[("balls_touch", touch)], made);
}
