// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sections, silhouettes, shadows and thrown curves against OpenCascade and OpenSCAD: the cases `sections_*` of
//! `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "judged_sections/parts.rs"]
mod parts;

use body::{Look, Shapes, Wire, crossings, crossings_with, section, shadow, silhouette, topology};
use feature::{Throw, project_on, wrap_on};
use geom::{Frame, Surface};
use judged::compare;
use num::Vec3;
use parts::{curves, made, measured, place, sheets, vector};

/// The curves of the answer lie on the surfaces that it names.
fn on_faces(shapes: &Shapes, body: &body::Topology, wires: &[Wire], second: bool) {
    for piece in wires.iter().flat_map(|wire| &wire.pieces) {
        for &face in if second { &piece.others } else { &piece.faces } {
            let surface = &shapes.surfaces[body.faces[face as usize].surface as usize];
            for i in 0..=50 {
                let t = piece.curve.start + (piece.curve.end - piece.curve.start) * f64::from(i) / 50.0;
                let far = surface.nearest(piece.curve.curve.point(t)).distance.abs();
                assert!(far < 2e-6, "a curve lies {far} mm beside its face");
            }
        }
    }
}

#[test]
fn view() {
    compare("sections_view", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        Ok::<_, num::Error>(sheets(&section(&shapes, &body, &place(case))?))
    });
}

#[test]
fn curve() {
    compare("sections_curve", |case| {
        let mut shapes = Shapes::default();
        let [one, two] = [made(&mut shapes, &case.rows("one"))?, made(&mut shapes, &case.rows("two"))?];
        let parts = [topology(&shapes, &one)?, topology(&shapes, &two)?];
        let found = crossings(&shapes, (&one, &parts[0]), (&two, &parts[1]))?;
        on_faces(&shapes, &parts[0], &found.wires, false);
        on_faces(&shapes, &parts[1], &found.wires, true);
        Ok::<_, num::Error>(measured(&found.wires))
    });
}

#[test]
fn plane_curves() {
    compare("sections_plane_curves", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        let topology = topology(&shapes, &body)?;
        let frame = Frame::around(vector(&case.three("origin")), vector(&case.three("up"))).expect("a place");
        let radius = case.number("radius");
        let surface = match case.word("surface") {
            "plane" => Surface::Plane { frame },
            "cylinder" => Surface::Cylinder { frame, radius },
            _ => Surface::Sphere { frame, radius },
        };
        let found = crossings_with(&shapes, &body, &topology, &surface)?;
        on_faces(&shapes, &topology, &found.wires, false);
        let far = |p: Vec3| surface.nearest(p).distance.abs();
        assert!(found.wires.iter().flat_map(|w| &w.pieces).all(|p| far(p.curve.start_point()) < 2e-6));
        Ok::<_, num::Error>(measured(&found.wires))
    });
}

/// The look of a case: along a direction, or from a point.
fn look(case: &judged::Case) -> Look {
    let from = case.number("from_point") != 0.0;
    if from { Look::From(vector(&case.three("eye"))) } else { Look::Along(vector(&case.three("look"))) }
}

#[test]
fn touched() {
    compare("sections_silhouette", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        let topology = topology(&shapes, &body)?;
        let found = silhouette(&shapes, &body, &topology, look(case))?;
        on_faces(&shapes, &topology, &found, false);
        Ok::<_, num::Error>(measured(&found))
    });
}

#[test]
fn shadows() {
    compare("sections_shadow", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        let topology = topology(&shapes, &body)?;
        let (place, eye) = (place(case), case.number("eye"));
        let look = if eye > 0.0 { Look::From(place.origin + place.z * eye) } else { Look::Along(-place.z) };
        Ok::<_, num::Error>(sheets(&shadow(&shapes, &body, &topology, look, &place)?))
    });
}

/// Throws the curves of a case.
fn throw(case: &judged::Case, how: Throw) -> num::Result<judged::Ours> {
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &case.rows("parts"))?;
    let topology = topology(&shapes, &body)?;
    let side = if how == Throw::Nearest { vector(&case.three("side")) } else { Vec3::ZERO };
    let one: Vec<u32> =
        (0..).zip(&topology.faces).filter(|f| (f.1.centre - side).length() < 1e-3).map(|f| f.0).collect();
    let faces = (side != Vec3::ZERO).then_some(&one[..]);
    let found = project_on(&shapes, (&body, &topology), faces, &curves(case, "curves"), how)?;
    on_faces(&shapes, &topology, &found.wires, false);
    Ok(measured(&found.wires))
}

#[test]
fn along() {
    compare("sections_along", |case| {
        let look = vector(&case.three("look"));
        throw(case, if case.number("from_point") != 0.0 { Throw::From(look) } else { Throw::Along(look) })
    });
}

#[test]
fn square() {
    compare("sections_square", |case| throw(case, Throw::Square));
}

#[test]
fn nearest() {
    compare("sections_nearest", |case| throw(case, Throw::Nearest));
}

#[test]
fn wrapped() {
    compare("sections_wrap", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &case.rows("parts"))?;
        let topology = topology(&shapes, &body)?;
        let place = place(case);
        let there = |segment: geom::Segment| {
            let put = num::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
            segment.moved(&put).expect("a place")
        };
        let curves: Vec<_> = curves(case, "curves").into_iter().map(there).collect();
        let round = |face: &body::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
        let face = topology.faces.iter().position(round).expect("a round face");
        let found = wrap_on(&shapes, (&body, &topology), face as u32, &curves, &place)?;
        on_faces(&shapes, &topology, &found, false);
        Ok::<_, num::Error>(measured(&found))
    });
}
