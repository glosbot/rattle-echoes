// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sections, outlines, silhouettes, curves where bodies cross, and meshes for the eye.

use crate::{Call, NO_NUMBERS, broken, check, cube, error};
use body::{
    Body, Coarse, Look, Sections, Shapes, Trimmed, by_parameter, crossings, crossings_with, light, outline, section,
    section_of_bodies, shadow, silhouette, together, topology,
};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;

#[test]
fn broken_bodies_give_no_view() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let mut table: Vec<Call> = Vec::new();
    let coarse = Coarse { distance: 0.1, angle: 0.3, normals: 0.3 };
    for (name, bad) in broken(&mut shapes) {
        if ["foreign", "huge", "surface"].contains(&name) {
            continue;
        }
        let word = match name {
            "corner" => "not there",
            "fewer" => "surface",
            _ => "no place",
        };
        let found = section(&shapes, &bad, &Frame::WORLD);
        table.push((format!("section, {name}"), error(found), word));
        let found = section_of_bodies(&shapes, &[&good, &bad], &Frame::WORLD);
        table.push((format!("section_of_bodies, {name}"), error(found), word));
        let found = Trimmed::new(&shapes, &bad, &parts, None);
        table.push((format!("trimmed, {name}"), error(found), word));
        let found = crossings(&shapes, (&good, &parts), (&bad, &parts));
        table.push((format!("crossings, {name}"), error(found), word));
        let found = crossings_with(&shapes, &bad, &parts, &Surface::Plane { frame: Frame::WORLD });
        table.push((format!("crossings_with, {name}"), error(found), word));
        assert!(silhouette(&shapes, &bad, &parts, Look::Along(Vec3::Z)).is_err(), "silhouette, {name}");
        assert!(shadow(&shapes, &bad, &parts, Look::Along(Vec3::Z), &Frame::WORLD).is_err(), "shadow, {name}");
        assert!(outline(&shapes, &bad, &parts, &Frame::WORLD).is_err(), "outline, {name}");
        assert!(light(&shapes, &bad, &parts, &coarse).is_err(), "light, {name}");
    }
    check(&table);
}

#[test]
fn places_directions_and_sizes_that_are_none() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let cuts = Sections::new(&shapes, &good, &Frame::WORLD).unwrap();
    let mut table: Vec<Call> = Vec::new();
    let sheet = Body { solid: false, ..good.clone() };
    table.push(("section of a sheet".into(), error(section(&shapes, &sheet, &Frame::WORLD)), "open"));
    table.push(("outline of a sheet".into(), error(outline(&shapes, &sheet, &parts, &Frame::WORLD)), "open"));
    for x in NO_NUMBERS {
        let place = Frame { origin: Vec3::X * x, ..Frame::WORLD };
        table.push((format!("section at {x}"), error(section(&shapes, &good, &place)), "not a number"));
        table.push((format!("at {x}"), error(cuts.at(x)), "finite"));
        table.push((format!("stack {x}"), error(cuts.stack(&[0.0, x])), "finite"));
        let look = Look::Along(Vec3::Z * x);
        table.push((format!("silhouette {x}"), error(silhouette(&shapes, &good, &parts, look)), "direction"));
        let eye = Look::From(Vec3::Z * x);
        table.push((format!("shadow from {x}"), error(shadow(&shapes, &good, &parts, eye, &Frame::WORLD)), "number"));
        let line = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: x };
        table.push((format!("throw {x}"), error(Look::Along(Vec3::Z).throw(&Frame::WORLD, &line)), "number"));
        let ball = Surface::Sphere { frame: Frame::WORLD, radius: x };
        table.push((format!("crossings_with {x}"), error(crossings_with(&shapes, &good, &parts, &ball)), "number"));
        assert!(by_parameter(&|t| Some(Vec3::X * t), 0.0, x).is_none(), "by_parameter {x}");
        assert!(by_parameter(&|t| Some(Vec3::X * (t * x)), 0.0, 1.0).is_none(), "by_parameter, values {x}");
    }
    table.push((
        "silhouette along nothing".into(),
        error(silhouette(&shapes, &good, &parts, Look::Along(Vec3::ZERO))),
        "length",
    ));
    for radius in [0.0, -1.0] {
        let ball = Surface::Sphere { frame: Frame::WORLD, radius };
        table.push((
            format!("crossings_with {radius}"),
            error(crossings_with(&shapes, &good, &parts, &ball)),
            "radius",
        ));
    }
    // Too large to be searched in a useful time
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 1e300 };
    table.push(("a ball of 1e300".into(), error(crossings_with(&shapes, &good, &parts, &ball)), "farther"));
    let coarse = |distance, angle, normals| Coarse { distance, angle, normals };
    for bad in [coarse(-1.0, 0.3, 0.3), coarse(f64::NAN, 0.3, 0.3), coarse(0.1, -0.3, 0.3), coarse(0.1, 0.3, f64::NAN)]
    {
        table.push((format!("light {bad:?}"), error(light(&shapes, &good, &parts, &bad)), "below 0"));
    }
    for face in [6, u32::MAX] {
        table.push((
            format!("trimmed {face}"),
            error(Trimmed::new(&shapes, &good, &parts, Some(&[face]))),
            "no such face",
        ));
    }
    check(&table);
    assert!(together(Vec::new(), Vec::new()).wires.is_empty());
}
