// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes: what is refused, and values worked out by hand.

mod parts;

use body::{Shapes, measure, topology};
use feature::Axis;
use feature::hole::{
    DRILL_TIP, Depth, Fit, ForScrew, Head, Hole, Mouth, at_centre, at_points, drill, for_insert, for_pipe, for_screw,
    for_thread, from_edges, hole, on_edge, on_face, seat, sizes,
};
use geom::{Curve, Frame, Surface};
use num::{Fault, Result, Vec3};
use parts::{block, face_at, upright};
use std::f64::consts::PI;

const DOWN: Vec3 = Vec3::new(0.0, 0.0, -1.0);

fn at(x: f64, y: f64, z: f64) -> Axis {
    Axis { origin: Vec3::new(x, y, z), direction: DOWN }
}

/// The volume of a block of 20 x 20 x 10 with a hole in its middle.
fn left(kind: &Hole) -> Result<f64> {
    left_at(kind, &[at(10.0, 10.0, 10.0)])
}

fn left_at(kind: &Hole, places: &[Axis]) -> Result<f64> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 20.0, 10.0], [0.0; 3])?;
    let parts = topology(&shapes, &body)?;
    let body = hole(&mut shapes, &body, &parts, places, kind)?;
    Ok(measure(&shapes, &body)?.volume)
}

#[track_caller]
fn refused(kind: &Hole, says: &str) {
    let error = left(kind).expect_err("this hole cannot be made");
    assert_eq!(error.fault, Fault::Refused, "{error}");
    assert!(error.text.contains(says), "{error}");
}

#[test]
fn sizes_that_make_no_hole() {
    let plain = Hole::new(5.0, Depth::Shoulder(6.0));
    for diameter in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        refused(&Hole { diameter, ..plain }, "a diameter");
    }
    for depth in [0.0, -1.0, f64::NAN] {
        refused(&Hole { depth: Depth::Shoulder(depth), ..plain }, "a depth");
    }
    refused(&Hole { tip: Some(0.0), ..plain }, "the point of a hole");
    refused(&Hole { tip: Some(PI), ..plain }, "the point of a hole");
    refused(&Hole { taper: -0.1, ..plain }, "lean");
    refused(&Hole { taper: 1.0, ..plain }, "meet");
    // A wall that leans by 40 degrees cannot end in a point of 60 degrees.
    let sharp =
        Hole { taper: 40f64.to_radians(), tip: Some(60f64.to_radians()), ..Hole::new(8.0, Depth::Shoulder(2.0)) };
    refused(&sharp, "sharper");
    refused(&Hole { depth: Depth::Tip(3.0), ..sharp }, "sharper");
    // The point alone is 2.5 mm high.
    refused(&Hole { tip: Some(PI / 2.0), depth: Depth::Tip(2.0), ..plain }, "higher than the hole is deep");
}

#[test]
fn mouths_that_do_not_fit() {
    let plain = Hole::new(5.0, Depth::Shoulder(6.0));
    let bore = |diameter, depth| Hole { mouth: Mouth::Bore { diameter, depth }, ..plain };
    let sink = |diameter, angle, recess| Hole { mouth: Mouth::Sink { diameter, angle, recess }, ..plain };
    refused(&bore(5.0, 2.0), "not wider");
    refused(&bore(4.0, 2.0), "not wider");
    refused(&bore(9.0, 0.0), "a counterbore with a depth");
    refused(&bore(9.0, 6.0), "above its counterbore");
    refused(&sink(5.0, 1.5, 0.0), "not wider");
    refused(&sink(9.0, 0.0, 0.0), "a countersink cannot have an angle");
    refused(&sink(9.0, PI, 0.0), "a countersink cannot have an angle");
    refused(&sink(9.0, 1.5, -1.0), "cannot begin");
    refused(&sink(19.0, PI / 2.0, 0.0), "above its counterbore or countersink");
    refused(&Hole { taper: 0.9, ..sink(9.0, 1.0, 0.0) }, "open wider");
}

#[test]
fn places_that_miss() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 20.0, 10.0], [0.0; 3]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let mut says = |place: Axis, depth: Depth| {
        hole(&mut shapes, &body, &parts, &[at(3.0, 3.0, 10.0), place], &Hole::new(2.0, depth)).unwrap_err()
    };
    for depth in [Depth::Shoulder(4.0), Depth::Through, Depth::Next] {
        assert!(says(at(30.0, 10.0, 10.0), depth).text.starts_with("hole 2: "));
    }
    // From below the body downwards, and too short to reach it.
    assert!(says(at(10.0, 10.0, -1.0), Depth::Through).text.contains("does not meet"));
    assert!(says(at(10.0, 10.0, 15.0), Depth::Shoulder(4.0)).text.contains("does not meet"));
    assert!(says(at(10.0, 10.0, 15.0), Depth::Next).text.contains("no wall at the place"));
    assert_eq!(says(at(10.0, 10.0, f64::NAN), Depth::Through).fault, Fault::Argument);
    assert_eq!(says(Axis { direction: Vec3::ZERO, ..at(1.0, 1.0, 1.0) }, Depth::Through).fault, Fault::Argument);
    assert_eq!(says(at(10.0, 10.0, 10.0), Depth::Face(77)).fault, Fault::Argument);
    // A side face runs along the drill, the upper face through the place.
    let side = face_at(
        &shapes,
        &parts,
        |s| matches!(s, Surface::Plane { frame } if frame.z.x.abs() > 0.9 && frame.origin.x > 1.0),
    );
    let top = face_at(
        &shapes,
        &parts,
        |s| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && frame.origin.z > 1.0),
    );
    for face in [side, top] {
        let places = [at(10.0, 10.0, 10.0)];
        let error = hole(&mut shapes, &body, &parts, &places, &Hole::new(2.0, Depth::Face(face))).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
    assert_eq!(
        hole(&mut shapes, &body, &parts, &[], &Hole::new(2.0, Depth::Through)).unwrap_err().fault,
        Fault::Argument
    );
}

#[test]
fn a_bent_face_has_to_reach_across_the_hole() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 20.0, 20.0], [0.0; 3]).unwrap();
    let cross = parts::round(&mut shapes, 3.0, Vec3::new(-1.0, 10.0, 8.0), Vec3::new(21.0, 10.0, 8.0)).unwrap();
    let body = body::cut(&shapes, &body, &[&cross]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let face = face_at(&shapes, &parts, |s| matches!(s, Surface::Cylinder { .. }));
    let mut made = |diameter: f64| {
        hole(&mut shapes, &body, &parts, &[at(10.0, 10.0, 20.0)], &Hole::new(diameter, Depth::Face(face)))
    };
    assert!(made(4.0).is_ok());
    let error = made(8.0).map(|_| ()).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("reach across"), "{error}");
}

#[test]
fn places_from_edges_and_faces() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [30.0, 20.0, 10.0], [0.0; 3])?;
    let pin = upright(&mut shapes, 4.0, 5.0, 16.0, [9.0, 12.0])?;
    let body = body::join(&shapes, &[&body, &pin])?;
    let parts = topology(&shapes, &body)?;
    let flat = |z: f64| move |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - z).abs() < 1e-9);
    let top = face_at(&shapes, &parts, flat(10.0));
    let middle = |e: &geom::Segment| e.curve.point((e.start + e.end) / 2.0);
    let edge = |x: f64, y: f64, z: f64| parts::edge_at(&parts, |e| (middle(e) - Vec3::new(x, y, z)).length() < 1e-9);
    let near = |place: Axis, x: f64, y: f64, z: f64| {
        assert!((place.origin - Vec3::new(x, y, z)).length() < 1e-12, "{place:?}");
        assert!((place.direction - DOWN).length() < 1e-12, "{place:?}");
    };
    let (front, right) = (edge(15.0, 0.0, 10.0), edge(30.0, 10.0, 10.0));
    near(from_edges(&shapes, &parts, top, [(front, 3.0), (right, 4.0)])?, 26.0, 3.0, 10.0);
    near(from_edges(&shapes, &parts, top, [(right, 0.0), (front, -1.0)])?, 30.0, -1.0, 10.0);
    near(on_edge(&shapes, &parts, top, front, 0.5)?, 15.0, 0.0, 10.0);
    near(on_face(&shapes, &parts, top, Vec3::new(22.0, 5.0, 40.0))?, 22.0, 5.0, 10.0);
    let ring = |z: f64| {
        parts::edge_at(&parts, |e| matches!(&e.curve, Curve::Circle { frame, .. } if (frame.origin.z - z).abs() < 1e-9))
    };
    near(at_centre(&shapes, &parts, ring(16.0))?, 9.0, 12.0, 16.0);
    near(at_points(&Frame { origin: Vec3::Z * 10.0, ..Frame::WORLD }, &[Vec3::new(1.0, 2.0, 0.0)])[0], 1.0, 2.0, 10.0);
    // What gives no place.
    let back = edge(15.0, 20.0, 10.0);
    let refused = [
        from_edges(&shapes, &parts, top, [(front, 3.0), (back, 4.0)]),
        from_edges(&shapes, &parts, top, [(front, 3.0), (edge(0.0, 10.0, 0.0), 4.0)]),
        from_edges(&shapes, &parts, top, [(front, 3.0), (ring(10.0), 4.0)]),
        at_centre(&shapes, &parts, front),
        on_edge(&shapes, &parts, top, edge(0.0, 10.0, 0.0), 0.5),
    ];
    for error in refused.map(|place| place.unwrap_err()) {
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
    assert_eq!(on_edge(&shapes, &parts, top, front, 1.5).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn screws_from_the_tables() -> Result<()> {
    // Socket head of 8 mm: 9 mm wide by ISO 273, 15 mm by DIN 974-1, the head 8 mm high.
    let eight = format!("M{}", 8);
    let socket = ForScrew { size: &eight, fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through };
    assert!((left(&for_screw(&socket)?)? - (4000.0 - PI * (7.5 * 7.5 * 8.0 + 4.5 * 4.5 * 2.0))).abs() < 1e-6);
    let flat = for_screw(&ForScrew { head: Some(Head::Flat), ..socket })?;
    assert_eq!(flat.mouth, Mouth::Sink { diameter: 17.3, angle: PI / 2.0, recess: 0.0 });
    let plain = for_screw(&ForScrew { head: None, fit: Fit::Close, ..socket })?;
    assert_eq!((plain.diameter, plain.mouth), (8.4, Mouth::Plain));
    let six = format!("M{}", 6);
    let blind = for_thread(&six, Some(4.0))?;
    assert_eq!((blind.diameter, blind.depth, blind.tip), (5.0, Depth::Shoulder(7.0), Some(DRILL_TIP)));
    assert!((left(&for_thread(&six, None)?)? - (4000.0 - PI * 62.5)).abs() < 1e-6);
    assert_eq!(for_thread(&six, Some(0.0)).unwrap_err().fault, Fault::Refused);
    // Every size of the table makes a hole.
    let all: Vec<String> = sizes().collect();
    assert!(all.len() > 45);
    for size in &all {
        let kind = for_screw(&ForScrew { size, head: None, depth: Depth::Shoulder(3.0), ..socket })?;
        let mut shapes = Shapes::default();
        let screw = drill(&mut shapes, &at(0.0, 0.0, 0.0), &Hole { tip: None, ..kind })?;
        let volume = measure(&shapes, &screw)?.volume;
        let r = kind.diameter / 2.0;
        assert!((volume / (PI * r * r * 3.0) - 1.0).abs() < 1e-9, "{size}");
    }
    assert_eq!(for_screw(&ForScrew { size: "M11", ..socket }).unwrap_err().fault, Fault::Refused);
    assert_eq!(seat(&eight, Head::Hexagon).unwrap_err().fault, Fault::Missing);
    // The wall of a tapered pipe thread leans by 1 in 32: 11.2 mm wide above, 10.95 mm in a depth of 8 mm.
    let pipe = for_pipe("Rc 1/4", Depth::Shoulder(8.0))?;
    let (a, b) = (5.6f64, 5.6 - 8.0 / 32.0);
    let cone = PI / 3.0 * 8.0 * (a * a + a * b + b * b);
    assert!((left(&Hole { tip: None, ..pipe })? - (4000.0 - cone)).abs() < 1e-6);
    assert_eq!(for_pipe("G 1/4", Depth::Through)?.taper, 0.0);
    let insert = for_insert(&format!("M{}", 3))?;
    assert!(insert.tip.is_none() && matches!(insert.depth, Depth::Shoulder(depth) if depth > 5.0));
    Ok(())
}

#[test]
fn a_hole_may_leave_nothing_or_two_parts() -> Result<()> {
    // Wider than the block: nothing is left, as with `body::cut`.
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 20.0, 10.0], [0.0; 3])?;
    let parts = topology(&shapes, &body)?;
    let gone = hole(&mut shapes, &body, &parts, &[at(10.0, 10.0, 10.0)], &Hole::new(40.0, Depth::Through))?;
    assert!(gone.mesh.triangles.is_empty());
    let bar = block(&mut shapes, [40.0, 6.0, 5.0], [0.0; 3])?;
    let parts = topology(&shapes, &bar)?;
    let two = hole(&mut shapes, &bar, &parts, &[at(20.0, 3.0, 5.0)], &Hole::new(8.0, Depth::Through))?;
    assert_eq!(body::pieces(&two)?.len(), 2);
    assert!(drill(&mut shapes, &at(0.0, 0.0, 0.0), &Hole::new(8.0, Depth::Through)).is_err());
    Ok(())
}
