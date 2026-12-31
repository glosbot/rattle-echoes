// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids of even thickness turned into sheet metal, and back.

mod common;

use body::{Body, Shapes, measure, topology};
use common::{close, rectangle, round_hole, size};
use feature::cuboid;
use geom::{Frame, Surface};
use num::{Vec2, Vec3};
use sheet::*;
use std::f64::consts::{FRAC_PI_2, PI};

/// The largest flat face that looks this way.
fn face(shapes: &Shapes, body: &Body, way: Vec3) -> u32 {
    let own = topology(shapes, body).unwrap();
    let mut best = (f64::NEG_INFINITY, 0);
    for (i, face) in own.faces.iter().enumerate() {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        let normal = if face.reversed { -frame.z } else { frame.z };
        if normal.dot(way) > 0.999999 && face.area > best.0 {
            best = (face.area, i as u32);
        }
    }
    best.1
}

fn plate() -> Sheet {
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    Sheet::flat(&rule, &Frame::WORLD, &[rectangle(0.0, 0.0, 80.0, 60.0)]).unwrap()
}

/// Makes a body, turns it into a sheet again, and compares both states.
fn there_and_back(sheet: &Sheet, way: Vec3) -> Sheet {
    let mut shapes = Shapes::default();
    let body = sheet.body(&mut shapes).unwrap();
    let seed = face(&shapes, &body, way);
    close(wall_thickness(&shapes, &body, seed).unwrap(), sheet.rule().thickness);
    let found = Sheet::from_solid(&mut shapes, &body, seed, sheet.rule(), None).unwrap();
    let (a, b) = (measure(&shapes, &body).unwrap(), size(&mut shapes, &found));
    close(a.volume, b.volume);
    close(a.area, b.area);
    assert!((a.centre - b.centre).length() < 1e-5, "{:?} {:?}", a.centre, b.centre);
    let (a, b) = (sheet.flat_pattern().unwrap(), found.flat_pattern().unwrap());
    assert!((a.area - b.area).abs() < 1e-5 * a.area, "{} {}", a.area, b.area);
    assert_eq!(sheet.bends().len(), found.bends().len());
    found
}

#[test]
fn flanges_come_back() {
    let sheet = plate();
    let edges = sheet.edges().unwrap();
    let tray =
        sheet.flanges(&edges, &Flange::new(15.0), Some(Corner::Meet { gap: 1.0 }), CornerRelief::Round(4.0)).unwrap();
    let there = there_and_back(&tray, -Vec3::Z);
    assert!(there.bends().iter().all(|bend| (bend.angle + FRAC_PI_2).abs() < 1e-9 && (bend.radius - 3.0).abs() < 1e-6));
    let edge = sheet.edge_near(Vec3::new(80.0, 30.0, 1.0)).unwrap();
    let steep = Flange { angle: 2.0, extent: Extent::Middle(30.0), ..Flange::new(20.0) };
    there_and_back(&sheet.flange(&edge, &steep).unwrap(), -Vec3::Z);
    // Two bends one after the other, up and down
    let jog =
        Jog { panel: 0, at: Vec2::new(40.0, 0.0), along: Vec2::new(0.0, 1.0), height: 15.0, angle: 1.2, radius: None };
    there_and_back(&sheet.jog(&jog).unwrap(), Vec3::Z);
}

#[test]
fn cuts_across_a_bend_come_back() {
    let sheet = plate();
    let fold = Fold {
        panel: 0,
        at: Vec2::new(40.0, 0.0),
        along: Vec2::new(0.0, 1.0),
        angle: FRAC_PI_2,
        radius: None,
        line: FoldLine::Middle,
    };
    let bent = sheet.fold(&fold).unwrap();
    for hole in [
        round_hole(Vec2::new(41.0, 20.0), 6.0),
        round_hole(Vec2::new(40.0, 30.0), 1.5),
        rectangle(30.0, 20.0, 50.0, 40.0),
    ] {
        for way in [Vec3::Z, -Vec3::Z] {
            there_and_back(&bent.cut(&[hole.clone()]).unwrap(), way);
        }
    }
}

/// A box without a lid whose walls are open at the four upright edges: sharp edges become bends.
#[test]
fn an_open_box_with_sharp_edges() {
    let mut shapes = Shapes::default();
    let t = 1.5;
    let (x, y, z) = (60.0, 40.0, 20.0);
    let at = |p: Vec3| Frame { origin: p, ..Frame::WORLD };
    // A cross: the corners of the floor are free
    let mut parts = vec![
        cuboid(&mut shapes, &at(Vec3::new(0.0, 0.0, t / 2.0)), Vec3::new(x, y - 8.0, t)).unwrap(),
        cuboid(&mut shapes, &at(Vec3::new(0.0, 0.0, t / 2.0)), Vec3::new(x - 8.0, y, t)).unwrap(),
    ];
    for side in [-1.0, 1.0] {
        let long = at(Vec3::new(0.0, side * (y - t) / 2.0, z / 2.0));
        parts.push(cuboid(&mut shapes, &long, Vec3::new(x - 8.0, t, z)).unwrap());
        let short = at(Vec3::new(side * (x - t) / 2.0, 0.0, z / 2.0));
        parts.push(cuboid(&mut shapes, &short, Vec3::new(t, y - 8.0, z)).unwrap());
    }
    let body = body::join(&shapes, &parts.iter().collect::<Vec<_>>()).unwrap();
    let seed = face(&shapes, &body, -Vec3::Z);
    let rule = Rule::new(t);
    assert!(Sheet::from_solid(&mut shapes, &body, seed, &rule, None).is_err());
    let sheet = Sheet::from_solid(&mut shapes, &body, seed, &rule, Some(1.0)).unwrap();
    assert_eq!(sheet.bends().len(), 4);
    let (a, b) = (measure(&shapes, &body).unwrap(), size(&mut shapes, &sheet));
    let section = ((PI / 4.0).tan() - PI / 4.0) * (2.5f64.powi(2) - 1.0);
    close(a.volume - b.volume, section * 2.0 * (x + y - 16.0));
    close(b.high.x - b.low.x, x);
}

/// A block that is hollow, with its four upright edges ripped open: the usual way from a shell to a sheet.
#[test]
fn a_ripped_shell() {
    let mut shapes = Shapes::default();
    let t = 1.0;
    let at = |z: f64| Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD };
    let outer = cuboid(&mut shapes, &at(10.0), Vec3::new(50.0, 40.0, 20.0)).unwrap();
    let inner = cuboid(&mut shapes, &at(11.0), Vec3::new(48.0, 38.0, 20.0)).unwrap();
    let mut body = body::cut(&shapes, &outer, &[&inner]).unwrap();
    for (x, y) in [(25.0, 20.0), (25.0, -20.0), (-25.0, 20.0), (-25.0, -20.0)] {
        let own = topology(&shapes, &body).unwrap();
        let on = |p: Vec3| (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6;
        let edge = own.edges.iter().position(|e| on(e.curve.start_point()) && on(e.curve.end_point())).unwrap();
        // The long walls go through
        let is_long = |f: &&u32| {
            let Surface::Plane { frame } = &shapes.surfaces[own.faces[**f as usize].surface as usize] else {
                return false;
            };
            frame.z.y.abs() > 0.9
        };
        let whole = *own.edges[edge].faces.iter().find(is_long).unwrap();
        body = rip_edge(&mut shapes, &body, edge as u32, whole, t, 0.5).unwrap();
    }
    for way in [-Vec3::Z, Vec3::Z] {
        let seed = face(&shapes, &body, way);
        let sheet = Sheet::from_solid(&mut shapes, &body, seed, &Rule::new(t), Some(0.5)).unwrap();
        assert_eq!((sheet.panels().len(), sheet.bends().len()), (5, 4));
        let flat = sheet.flat_pattern().unwrap();
        println!("{:?} {:?} {}", flat.low, flat.high, flat.area);
        let (a, b) = (measure(&shapes, &body).unwrap(), size(&mut shapes, &sheet));
        assert!((a.low - b.low).length() < 1e-6 && (a.high - b.high).length() < 1e-6, "{b:?}");
        // The flat length: two legs up to the tangents and the strip between
        let length = 2.0 * (20.0 - 1.5) + (40.0 - 3.0) + 2.0 * FRAC_PI_2 * (0.5 + 0.44);
        close(flat.high.y - flat.low.y, length);
    }
}

#[test]
fn what_is_refused() {
    let mut shapes = Shapes::default();
    let rule = Rule::new(2.0);
    let block = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 20.0)).unwrap();
    let seed = face(&shapes, &block, Vec3::Z);
    close(wall_thickness(&shapes, &block, seed).unwrap(), 20.0);
    assert!(Sheet::from_solid(&mut shapes, &block, seed, &rule, None).is_err());
    assert!(Sheet::from_solid(&mut shapes, &block, 99, &rule, None).is_err());
    // A closed tube
    let inner = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(16.0, 16.0, 30.0)).unwrap();
    let tube = body::cut(&shapes, &block, &[&inner]).unwrap();
    let seed = face(&shapes, &tube, Vec3::X);
    let error = Sheet::from_solid(&mut shapes, &tube, seed, &rule, Some(2.0)).unwrap_err();
    assert!(error.text.contains("ring"), "{}", error.text);
    // A plate with a step on it
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 20.0, 2.0)).unwrap();
    let step =
        cuboid(&mut shapes, &Frame { origin: Vec3::new(5.0, 0.0, 1.0), ..Frame::WORLD }, Vec3::new(4.0, 4.0, 2.0))
            .unwrap();
    let both = body::join(&shapes, &[&plate, &step]).unwrap();
    let seed = face(&shapes, &both, -Vec3::Z);
    assert!(Sheet::from_solid(&mut shapes, &both, seed, &rule, None).is_err());
}
