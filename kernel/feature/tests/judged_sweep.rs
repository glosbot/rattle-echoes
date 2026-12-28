// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Our sweeps against OpenCascade, OpenSCAD and formulas: the cases `kernel/cases/judged/sweep*.txt`. The file
//! `judges/ops/sweeps/parts.py` says how paths and outlines are written as numbers.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "sweeps/shapes.rs"]
mod shapes;

use body::Shapes;
use feature::{Fit, PathCorners, Stand, Sweep, Ways, sweep_by};
use geom::{Frame, Surface};
use judged::{Case, Ours, compare};
use num::Result;
use shapes::{path, place, ring, surface, vector};

fn swept(case: &Case) -> Result<Ours> {
    let sheet = case.name.starts_with("sheet_");
    let borders: Vec<_> = case.rows("rings").iter().enumerate().map(|(k, r)| ring(r, k > 0 && !sheet)).collect();
    let (way, stand, fit) = (path(&case.rows("path")), case.word("stand"), case.word("fit"));
    let fit = match fit {
        "stretch" => Fit::Stretch,
        "scale" => Fit::Scale,
        _ => Fit::Turn,
    };
    let step = Sweep {
        place: place(&case.list("place")),
        borders: &borders,
        path: &way,
        keeps_direction: stand == "kept",
        twist: case.number("twist").to_radians(),
        scale: case.number("scale"),
        solid: !sheet,
    };
    let guides: Vec<_> =
        if stand.starts_with("guide") || stand == "even" { path(&case.rows("guide")) } else { Vec::new() };
    let face = if stand == "face" { surface(&case.list("face")) } else { Surface::Plane { frame: Frame::WORLD } };
    let stand = match stand {
        "upright" => Stand::Upright(vector(&case.list("toward"))),
        "bent" => Stand::Bent,
        "even" => Stand::Guide { curve: &guides, fit, even: true },
        "guide" => Stand::Guide { curve: &guides, fit, even: false },
        "guides" => Stand::Guides { curves: [&guides[..1], &guides[1..]], fit },
        "face" => Stand::Face(&face),
        _ => Stand::Across,
    };
    let corners = match case.word("corners") {
        "round" => PathCorners::Rounded,
        "carried" => PathCorners::Carried,
        _ => PathCorners::Cut,
    };
    let [behind, ahead] = case.two("part");
    let ways = Ways { corners, stand, taper: case.number("taper").to_radians(), behind, ahead };
    let mut shapes = Shapes::default();
    let body = sweep_by(&mut shapes, &step, &ways)?;
    ours::body(&shapes, &body)
}

#[test]
fn corners() {
    compare("sweep_corners", swept);
}

#[test]
fn turns() {
    compare("sweep_turns", swept);
}

#[test]
fn stands() {
    compare("sweep_stands", swept);
}

#[test]
fn faces() {
    compare("sweep_faces", swept);
}

#[test]
fn guides() {
    compare("sweep_guides", swept);
}

#[test]
fn closed() {
    compare("sweep_closed", swept);
}

#[test]
fn sheets() {
    compare("sweep_sheets", swept);
}
