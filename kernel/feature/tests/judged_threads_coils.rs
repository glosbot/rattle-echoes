// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Coils and springs against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Across, Beside, Coil, CoilSize, Hook, Spring, SpringEnd, Wire, coil, compression, tension, wire};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use std::f64::consts::TAU;

fn place(case: &Case) -> Frame {
    let [x, y, z] = case.three("at");
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

fn coiled(case: &Case) -> Result<Ours> {
    let size = case.number("wire");
    let kind = match case.word("kind") {
        "round" => Wire::Round(size),
        "square" => Wire::Square(size),
        "tip_out" => Wire::TipOut(size),
        "tip_in" => Wire::TipIn(size),
        other => panic!("no wire {other}"),
    };
    let (beside, middle) = match case.word("beside") {
        "inside" => (Beside::Inside, -0.5),
        "on" => (Beside::On, 0.0),
        "outside" => (Beside::Outside, 0.5),
        other => panic!("no place {other}"),
    };
    let mut borders = vec![wire(kind, beside)?];
    let hole = case.number("hole");
    if hole > 0.0 {
        // A hole runs the other way round than the outer border
        let frame = Frame { origin: Vec3::X * (middle * size), y: -Vec3::Y, z: -Vec3::Z, ..Frame::WORLD };
        borders.push(vec![(10, Segment { curve: Curve::Circle { frame, radius: hole }, start: 0.0, end: TAU })]);
    }
    let [turns, height, pitch] = [case.number("turns"), case.number("height"), case.number("pitch")];
    let step = Coil {
        axis: place(case),
        borders: &borders,
        radius: case.number("radius"),
        size: match case.word("size") {
            "turns_height" => CoilSize::TurnsHeight { turns, height },
            "turns_pitch" => CoilSize::TurnsPitch { turns, pitch },
            "height_pitch" => CoilSize::HeightPitch { height, pitch },
            "spiral" => CoilSize::Spiral { turns, pitch },
            other => panic!("no size {other}"),
        },
        taper: case.number("taper").to_radians(),
        across: if case.word("across") == "axis" { Across::Axis } else { Across::Wire },
        left: case.number("left") != 0.0,
    };
    let mut shapes = Shapes::default();
    let body = coil(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

#[test]
fn threads_coil() {
    compare("threads_coil", coiled);
}

fn hook(case: &Case, end: &str) -> Hook {
    let sizes = case.list(&format!("{end}_sizes"));
    match case.word(&format!("{end}_kind")) {
        "none" => Hook::None,
        "leg" => Hook::Leg(sizes[0]),
        "side" => Hook::Side(sizes[0].to_radians()),
        "centre" => Hook::Centre { bend: sizes[0], rise: sizes[1], angle: sizes[2].to_radians() },
        other => panic!("no hook {other}"),
    }
}

fn sprung(case: &Case) -> Result<Ours> {
    let spring = Spring {
        axis: Frame::WORLD,
        wire: case.number("wire"),
        diameter: case.number("diameter"),
        left: case.number("left") != 0.0,
    };
    let mut shapes = Shapes::default();
    let body = if case.word("kind") == "tension" {
        let hooks = [hook(case, "low"), hook(case, "high")];
        tension(&mut shapes, &spring, case.number("turns"), case.number("gap"), hooks)?
    } else {
        let end = match case.word("end") {
            "open" => SpringEnd::Open,
            "closed" => SpringEnd::Closed { turns: case.number("dead"), gap: case.number("gap") },
            other => panic!("no end {other}"),
        };
        let ground = case.number("ground") != 0.0;
        compression(&mut shapes, &spring, case.number("active"), case.number("length"), end, ground)?
    };
    ours::body(&shapes, &body)
}

#[test]
fn threads_spring() {
    compare("threads_spring", sprung);
}
