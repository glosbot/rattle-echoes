// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cut faces of section views against OpenCascade and OpenSCAD: the cases `drawings_section` of
//! `kernel/cases/judged`.
//!
//! `judged.rs` asks for CARGO_MANIFEST_DIR, which Rattle gives only to a crate whose own folder names it.

#[path = "../../cases/judged.rs"]
mod judged;
#[allow(dead_code)]
#[path = "../../feature/tests/judged_sections/parts.rs"]
mod parts;

use body::Shapes;
use drawing::{Along, Cut, View, arc, cut_faces};
use geom::Frame;
use judged::compare;
use num::{Vec2, Vec3};
use parts::{made, sheets, vector};

fn along(k: f64) -> Along {
    if k == 0.0 { Along::X } else { Along::Y }
}

fn how(case: &judged::Case) -> Cut {
    match case.word("mode") {
        "whole" => Cut::Whole { depth: case.number("depth") },
        "half" => {
            let h = case.list("half");
            Cut::Half { along: along(h[0]), middle: h[1], depth: h[2], upper: h[3] != 0.0 }
        }
        "stepped" => {
            Cut::Stepped { along: along(case.number("along_y")), jogs: case.list("jogs"), depths: case.list("depths") }
        }
        "turned" => {
            let [axis, depth, angle] = case.three("turn");
            Cut::Turned { axis, depth, angle: angle.to_radians() }
        }
        _ => {
            let disc = case.list("disc");
            let circle = arc(Vec2::new(disc[0], disc[1]), disc[2], 0.0, std::f64::consts::TAU);
            Cut::BrokenOut { outline: vec![circle], depth: disc[3] }
        }
    }
}

#[test]
fn section() {
    compare("drawings_section", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        let [origin, up, to_right] = ["origin", "up", "along"].map(|name| vector(&case.three(name)));
        let view = View::onto(
            Frame::new(origin, up, to_right).unwrap_or_else(|| Frame { origin: Vec3::ZERO, ..Frame::WORLD }),
        );
        let found = cut_faces(&mut shapes, &[&body], &view, &how(case), &[])?;
        // All faces together, as the view shows them
        let loops: Vec<_> = found.faces.iter().flat_map(|f| f.areas.iter().flat_map(|a| a.borders.clone())).collect();
        let areas = if loops.is_empty() { Vec::new() } else { area2d::join(&loops)? };
        Ok::<_, num::Error>(sheets(&areas))
    });
}
