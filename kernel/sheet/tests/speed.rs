// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How long the usual calls take, and that a slanting rim leaves nothing behind.

mod common;

use body::{Shapes, measure, topology};
use common::{close, polygon, rectangle};
use feature::{Extrude, extrude};
use geom::{Frame, Surface};
use num::{Vec2, Vec3};
use sheet::*;
use std::time::Instant;

#[test]
fn a_box_with_overlapping_corners() {
    let rule = Rule { radius: 2.0, ..Rule::new(1.5) };
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(0.0, 0.0, 100.0, 70.0)]).unwrap();
    let edges = sheet.edges().unwrap();
    let corner = Corner::Overlap { gap: 1.5, share: 1.0 };
    let mut shapes = Shapes::default();
    for relief in [CornerRelief::Plain, CornerRelief::Square(4.5), CornerRelief::Round(5.0)] {
        let start = Instant::now();
        let tray = sheet.flanges(&edges, &Flange::new(30.0), Some(corner), relief).unwrap();
        let body = tray.body(&mut shapes).unwrap();
        println!("{relief:?} {:?}, {} triangles", start.elapsed(), body.mesh.triangles.len());
    }
    let louvre = FormKind::Louvre { length: 30.0, width: 6.0, height: 3.0 };
    let place = |i: i32| Vec2::new(25.0 + 45.0 * f64::from(i % 2), 10.0 + 9.0 * f64::from(i / 2));
    let along = Vec2::new(1.0, 0.0);
    let forms: Vec<Form> = (0..12).map(|i| Form { panel: 0, at: place(i), along, up: true, kind: louvre }).collect();
    let start = Instant::now();
    sheet.press(&forms).unwrap().body(&mut shapes).unwrap();
    println!("12 louvres {:?}", start.elapsed());
}

/// A duct whose ends are cut aslant to its walls.
#[test]
fn a_wall_with_slanting_ends_goes_wholly() {
    let mut shapes = Shapes::default();
    // Seen from the side a trapezium 100 below, 60 above and 40 high, 50 wide, with walls of 2 below, above, front and back
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut solid = |corners: &[(f64, f64)], half: f64| {
        let borders = [polygon(corners)];
        extrude(
            &mut shapes,
            &Extrude { place, borders: &borders, start: -half, end: half, taper: [0.0; 2], solid: true },
        )
        .unwrap()
    };
    let outer = solid(&[(-50.0, 0.0), (50.0, 0.0), (30.0, 40.0), (-30.0, 40.0)], 25.0);
    let inner = solid(&[(-60.0, 2.0), (60.0, 2.0), (60.0, 38.0), (-60.0, 38.0)], 23.0);
    let duct = body::cut(&shapes, &outer, &[&inner]).unwrap();
    let own = topology(&shapes, &duct).unwrap();
    let is_top = |face: &body::Face| {
        matches!(&shapes.surfaces[face.surface as usize], Surface::Plane { .. }) && (face.centre.z - 40.0).abs() < 1e-9
    };
    let top = own.faces.iter().position(is_top).unwrap() as u32;
    let open = rip_face(&mut shapes, &duct, top, 2.0).unwrap();
    // The wall between the two others is 46 wide and as long as the trapezium between the heights 38 and 40
    let gone = measure(&shapes, &duct).unwrap().volume - measure(&shapes, &open).unwrap().volume;
    close(gone, 46.0 * 2.0 * 61.0);
}

/// Long bends between reliefs are meshed in bands. The body does not show it: one round face on each side of a bend.
#[test]
fn long_bends_with_reliefs() {
    let mut shapes = Shapes::default();
    let sheet = Sheet::flat(&Rule::new(1.2), &Frame::WORLD, &[rectangle(0.0, 0.0, 240.0, 170.0)]).unwrap();
    let edges = sheet.edges().unwrap();
    let flange = Flange { angle: -std::f64::consts::FRAC_PI_2, ..Flange::new(24.0) };
    let tray = sheet.flanges(&edges, &flange, Some(Corner::Meet { gap: 0.5 }), CornerRelief::Square(3.6)).unwrap();
    let body = tray.body(&mut shapes).unwrap();
    assert!(body.mesh.triangles.len() < 10_000, "{} triangles", body.mesh.triangles.len());
    let own = topology(&shapes, &body).unwrap();
    let is_round = |face: &&body::Face| matches!(shapes.surfaces[face.surface as usize], Surface::Cylinder { .. });
    assert_eq!(own.faces.iter().filter(is_round).count(), 8);
}
