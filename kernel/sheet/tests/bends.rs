// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flanges against closed formulas.

mod common;
use body::{Shapes, measure, topology};
use common::{close, flat_size, rectangle, round_hole, size};
use geom::Frame;
use num::{Vec2, Vec3};
use sheet::*;
use std::f64::consts::PI;

#[test]
fn a_flange_has_the_volume_of_its_parts() {
    let mut shapes = Shapes::default();
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(0.0, 0.0, 60.0, 40.0)]).unwrap();
    let edge = sheet.edge_near(Vec3::new(60.0, 20.0, 1.0)).unwrap();
    for angle in [30f64, 90.0, 135.0, -90.0] {
        let angle = angle.to_radians();
        let flange = Flange { angle, position: Position::Adjacent, datum: Datum::Leg, ..Flange::new(20.0) };
        let bent = sheet.flange(&edge, &flange).unwrap();
        let body = bent.body(&mut shapes).unwrap();
        let size = measure(&shapes, &body).unwrap();
        close(size.volume, 40.0 * 2.0 * (60.0 + 20.0) + 40.0 * angle.abs() / 2.0 * (25.0 - 9.0));
        let flat = flat_size(&mut shapes, &bent);
        close(flat.volume, 2.0 * 40.0 * (80.0 + angle.abs() * (3.0 + 0.88)));
        assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 10);
        let half = bent.body_at(&mut shapes, &[0.5]).unwrap();
        body.mesh.check().unwrap();
        half.mesh.check().unwrap();
    }
    // The outer face of a flange that keeps the size lies in the old edge
    let bent = sheet.flange(&edge, &Flange::new(20.0)).unwrap();
    let whole = size(&mut shapes, &bent);
    close(whole.high.x, 60.0);
    close(whole.high.z, 20.0);
}

#[test]
fn a_cut_across_a_bend_comes_back() {
    let mut shapes = Shapes::default();
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(0.0, 0.0, 60.0, 40.0)]).unwrap();
    let edge = sheet.edge_near(Vec3::new(60.0, 20.0, 1.0)).unwrap();
    let flange =
        Flange { position: Position::Adjacent, datum: Datum::Leg, extent: Extent::Middle(25.0), ..Flange::new(20.0) };
    let bent = sheet.flange(&edge, &flange).unwrap();
    let cut = bent.cut(&[round_hole(Vec2::new(63.0, 20.0), 6.0)]).unwrap();
    let body = cut.body(&mut shapes).unwrap();
    println!("{:?}", measure(&shapes, &body).unwrap());
    let small = bent.cut(&[round_hole(Vec2::new(63.0, 20.0), 2.0)]).unwrap();
    let body = small.body(&mut shapes).unwrap();
    // A hole that lies in the bend: over its thickness its width across the line is stretched evenly
    let width = PI / 2.0 * 3.88;
    let whole = size(&mut shapes, &bent).volume;
    let hole = PI * 4.0 * (PI / 2.0 / width) * (25.0 - 9.0) / 2.0;
    let found = whole - measure(&shapes, &body).unwrap().volume;
    assert!((found - hole).abs() < 1e-3, "{found} {hole}");
}

/// Several bends that begin on one line, at two fingers and beside each other at one edge.
#[test]
fn bends_side_by_side() {
    let mut shapes = Shapes::default();
    let fingers =
        [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.0, 10.0), (10.0, 20.0), (20.0, 20.0), (20.0, 30.0), (0.0, 30.0)];
    let plate = Sheet::flat(&Rule::new(2.0), &Frame::WORLD, &[common::polygon(&fingers)]).unwrap();
    let place = HemPlace { position: Position::Adjacent, ..HemPlace::default() };
    let hem = Hem::Open { radius: 2.4, length: 4.0 };
    let mut both = plate.clone();
    for y in [5.0, 25.0] {
        let edge = both.edge_near(Vec3::new(20.0, y, 1.0)).unwrap();
        both = both.hem(&edge, &hem, &place).unwrap();
    }
    let one = 10.0 * (PI / 2.0 * (4.4f64.powi(2) - 2.4f64.powi(2)) + 4.0 * 2.0);
    close(size(&mut shapes, &both).volume, 2.0 * 500.0 + 2.0 * one);
    let plate = Sheet::flat(&Rule::new(2.0), &Frame::WORLD, &[rectangle(0.0, 0.0, 60.0, 40.0)]).unwrap();
    let mut three = plate.clone();
    // Each flange divides the edge, and the next one begins behind its relief: they are 10, 8 and 8 wide
    for (y, offsets, angle) in [(20.0, [2.0, 28.0], 1.0), (30.0, [3.0, 15.0], -1.0), (35.0, [3.0, 2.0], 1.0)] {
        let edge = three.edge_near(Vec3::new(60.0, y, 1.0)).unwrap();
        let flange = Flange {
            angle,
            position: Position::Adjacent,
            datum: Datum::Leg,
            extent: Extent::Offsets(offsets[0], offsets[1]),
            relief: None,
            ..Flange::new(12.0)
        };
        three = three.flange(&edge, &flange).unwrap();
    }
    // Six reliefs of 2 x 1 go from the plate
    let flanges = 26.0 * (12.0 * 2.0 + 0.5 * (16.0 - 4.0));
    close(size(&mut shapes, &three).volume, 2.0 * (2400.0 - 6.0 * 2.0) + flanges);
}
