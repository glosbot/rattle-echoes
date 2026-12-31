// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bars and lattices of bars against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/lattice_bars.txt`.
//!
//! A lattice is a mesh. It has no round faces, so the numbers of faces and edges and the single faces are not compared.
//! All the rest is, with the limits of the judges.

// It finds the cases by CARGO_MANIFEST_DIR, which the build hands on where a file of this folder names it.
#[path = "../../cases/judged.rs"]
mod judged;
mod refined;

use judged::{Case, Ours};
use lattice::{Bar, Struts, bars, common, mesh, repeat, struts};
use num::{Result, Vec3};
use refined::{Piece, compare, refined};

fn v(all: &[f64]) -> Vec3 {
    Vec3::new(all[0], all[1], all[2])
}

/// The bars of a case.
fn given(case: &Case) -> Result<Vec<Bar>> {
    // A case has either bars or the kind of a cell, after which it is named.
    if !["cubic", "centred", "octet"].iter().any(|kind| case.name.contains(kind)) {
        let bar = |row: &Vec<f64>| Bar { from: v(row), to: v(&row[3..]), radius: [row[6], row[7]] };
        return Ok(case.rows("bars").iter().map(bar).collect());
    }
    let kind = match case.word("kind") {
        "cubic" => Struts::Cubic,
        "body_centred" => Struts::BodyCentred,
        "face_centred" => Struts::FaceCentred,
        "octet" => Struts::Octet,
        other => panic!("no kind {other}"),
    };
    let (cell, count) = (v(&case.three("cell")), case.three("count").map(|count| count as u32));
    repeat(&struts(kind, cell, case.number("radius"))?, cell, count)
}

fn made(case: &Case) -> Result<Ours> {
    let all = given(case)?;
    let thin = all.iter().flat_map(|bar| bar.radius).fold(f64::INFINITY, f64::min);
    let wide = all.iter().flat_map(|bar| bar.radius).fold(0.0, f64::max);
    let mut pieces: Vec<Piece> = Vec::new();
    for bar in &all {
        pieces.push(Box::new(bars(&[*bar])?));
    }
    let ends = || all.iter().flat_map(|bar| [bar.from, bar.to]);
    let edge = |pick: fn(f64, f64) -> f64, more: f64| {
        let along = |of: fn(&Vec3) -> f64| ends().map(|p| of(&p)).reduce(pick).unwrap() + more;
        Vec3::new(along(|p| p.x), along(|p| p.y), along(|p| p.z))
    };
    let (low, high) = (edge(f64::min, -1.1 * wide), edge(f64::max, 1.1 * wide));
    let whole = bars(&all)?;
    // Where eight slanted bars meet in one ball, a coarse mesh leaves the area of the short edges between them uncertain.
    let part = match case.name.as_str() {
        "body_centred_block" => 60.0,
        name if name.ends_with("_block") => 30.0,
        "face_centred_cell" => 200.0,
        "body_centred_uneven_cell" => 50.0,
        _ => 100.0,
    };
    let (step, limit) = (thin, thin / part);
    if !case.name.contains("cut") {
        return Ok(refined(&mesh(&whole, low, high, step, limit)?, &pieces, whole, limit));
    }
    let cut = case.list("box");
    let (from, to) = (v(&cut), v(&cut[3..]));
    let sides: [fn(Vec3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    for side in sides {
        pieces.push(Box::new(move |p| side(from) - side(p)));
        pieces.push(Box::new(move |p| side(p) - side(to)));
    }
    let inside = move |p: Vec3| {
        let far = sides.iter().map(|side| (side(from) - side(p)).max(side(p) - side(to)));
        far.fold(f64::NEG_INFINITY, f64::max)
    };
    let within = common(bars(&all)?, inside);
    Ok(refined(&mesh(&whole, from, to, step, limit)?, &pieces, within, limit))
}

/// 27 cells of slanted bars each.
const LARGE: [&str; 3] = ["body_centred_block", "face_centred_block", "octet_block"];

#[test]
fn bars_as_the_judges_have_them() {
    compare("lattice_bars", |name| !LARGE.contains(&name), &[], made);
}

#[test]
#[ignore = "three large cases, 25 minutes with --release: 434 s, 299 s and 736 s"]
fn large_blocks_as_the_judges_have_them() {
    compare("lattice_bars", |name| LARGE.contains(&name), &[], made);
}
