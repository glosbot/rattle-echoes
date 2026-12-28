// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Everything that turns around an axis against OpenCascade, OpenSCAD and formulas: the cases `revolve_*` of
//! `kernel/cases/judged`.

mod angle;
mod aslant;
mod axis;
mod face;
#[path = "../../../cases/judged.rs"]
mod judged;
mod limit;
#[path = "../../../cases/ours.rs"]
mod ours;
mod outline;
mod sheet;
mod thin;

use body::{Body, Shapes};
use feature::{Axis, Revolve, revolve};
use geom::Frame;
use judged::Case;
use num::{Result, Vec3};
use outline::outline;

/// The cases turn about the y axis, from x towards -z.
const UP: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };

/// Whether a case has a parameter.
fn has(case: &Case, name: &str) -> bool {
    let path = format!("{}/../cases/judged/{}.txt", env!("CARGO_MANIFEST_DIR"), case.operation);
    let text = std::fs::read_to_string(path).expect("the cases are there");
    let (own, wanted) = (format!("case {}", case.name), format!("param {name} "));
    let lines = text.lines().skip_while(|line| *line != own).take_while(|line| *line != "end");
    lines.into_iter().any(|line| line.starts_with(&wanted))
}

/// The outline of a case and, if it has one, its hole, turned from `start` on by `angle`.
fn whole(shapes: &mut Shapes, case: &Case, solid: bool) -> Result<Body> {
    let mut borders = vec![outline(&case.rows("outline"))];
    if has(case, "hole") {
        borders.push(outline(&case.rows("hole")));
    }
    let start = if has(case, "start") { case.number("start").to_radians() } else { 0.0 };
    let end = start + case.number("angle").to_radians();
    revolve(shapes, &Revolve { place: Frame::WORLD, borders: &borders, axis: UP, start, end, solid })
}
