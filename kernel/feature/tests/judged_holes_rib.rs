// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ribs, grooves and webs against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/holes_*.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod parts;
mod scene;

use body::Shapes;
use feature::Axis;
use feature::plastic::{Rib, RoundRib, Web, rib, round_rib, round_slot, slot, web};
use geom::Frame;
use judged::compare;
use num::Vec3;
use scene::{net, open_line, scene};

#[test]
fn ribs() {
    compare("holes_rib", |case| {
        let mut shapes = Shapes::default();
        let body = scene(&mut shapes, case)?;
        let (line, [x, y], depth) = (open_line(case), case.two("towards"), case.number("depth"));
        // The plane is upright along x; its normal points against y.
        let place = Frame { origin: Vec3::Y * case.number("y"), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let own = Rib {
            place,
            line: &line,
            towards: Vec3::new(x, y, 0.0),
            sides: case.two("sides"),
            depth: (depth > 0.0).then_some(depth),
            extend: case.number("extend") > 0.0,
        };
        let make = if case.number("slot") > 0.0 { slot } else { rib };
        let made = make(&mut shapes, &body, &own)?;
        ours::body(&shapes, &made)
    });
}

#[test]
fn round_ribs() {
    compare("holes_round", |case| {
        let mut shapes = Shapes::default();
        let body = scene(&mut shapes, case)?;
        let (line, depth, angles) = (open_line(case), case.number("depth"), case.two("angles"));
        let own = RoundRib {
            place: Frame { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, ..Frame::WORLD },
            line: &line,
            axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
            inwards: case.number("inwards") > 0.0,
            depth: (depth > 0.0).then_some(depth),
            angles: (angles != [0.0, 360.0]).then(|| angles.map(f64::to_radians)),
            extend: case.number("extend") > 0.0,
        };
        let make = if case.number("slot") > 0.0 { round_slot } else { round_rib };
        let made = make(&mut shapes, &body, &own)?;
        ours::body(&shapes, &made)
    });
}

#[test]
fn webs() {
    compare("holes_web", |case| {
        let mut shapes = Shapes::default();
        let body = scene(&mut shapes, case)?;
        let (lines, depth) = (net(case), case.number("depth"));
        let own = Web {
            place: Frame { origin: Vec3::Z * case.number("top"), ..Frame::WORLD },
            lines: &lines,
            thickness: case.number("wide"),
            depth: (depth > 0.0).then_some(depth),
            draft: case.number("lean").to_radians(),
            extend: case.number("extend") > 0.0,
        };
        let made = web(&mut shapes, &body, &own)?;
        ours::body(&shapes, &made)
    });
}
