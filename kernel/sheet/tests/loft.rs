// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofted flanges against cones, pyramids and other ways to the same body.

mod common;

use area2d::Border;
use body::{Shapes, measure, topology};
use common::{close, rectangle};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sheet::*;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

fn ring(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: -FRAC_PI_2, end: TAU - FRAC_PI_2 })]
}

/// A square around the origin that begins in the middle of its lower side.
fn square(half: f64) -> Border {
    common::polygon(&[(0.0, -half), (half, -half), (half, half), (-half, half), (-half, -half)])
}

fn volume(flange: &LoftedFlange) -> f64 {
    let mut shapes = Shapes::default();
    let body = flange.body(&mut shapes).unwrap();
    body.mesh.check().unwrap();
    measure(&shapes, &body).unwrap().volume
}

fn frustum(a: f64, b: f64, h: f64) -> f64 {
    PI * h * (a * a + a * b + b * b) / 3.0
}

#[test]
fn a_cone() {
    let (r0, r1, h, t) = (40.0f64, 20.0, 50.0, 2.0);
    let rule = Rule::new(t);
    for (outside, side) in [(true, 1.0), (false, -1.0)] {
        let flange =
            LoftedFlange { gap: 0.0, outside, ..LoftedFlange::new(&rule, ring(0.0, 0.0, r0), ring(0.0, 0.0, r1), h) };
        // The wall is t / cos of its slope wide in a level plane
        let slant = (h * h + (r0 - r1).powi(2)).sqrt();
        let wide = t * slant / h * side;
        close(volume(&flange), (frustum(r0 + wide, r1 + wide, h) - frustum(r0, r1, h)).abs());
        // The flat pattern: a sector of a ring
        let own = |r: f64| r + if outside { 0.44 } else { -0.56 } * t * slant / h;
        let (a, b) = (own(r0), own(r1));
        let flat = flange.flat_pattern().unwrap();
        close(flat.area, PI * (a + b) * slant);
        assert_eq!(flat.lines.len(), 1);
        // The normals of a cone turn by less than the circle
        close(flat.lines[0].angle / TAU, h / slant);
    }
    // Facets: a pyramid with 12 sides, whose corners lie on the circles
    let flange = LoftedFlange {
        gap: 0.0,
        style: LoftStyle::Facets(PI / 6.0),
        ..LoftedFlange::new(&rule, ring(0.0, 0.0, r0), ring(0.0, 0.0, r1), h)
    };
    let flat = |r: f64| r * (PI / 12.0).cos();
    let slant = (h * h + (flat(r0) - flat(r1)).powi(2)).sqrt();
    let wide = t * slant / h;
    let stump = |a: f64, b: f64| 12.0 * (PI / 12.0).tan() * h * (a * a + a * b + b * b) / 3.0;
    close(volume(&flange), stump(flat(r0) + wide, flat(r1) + wide) - stump(flat(r0), flat(r1)));
    let pattern = flange.flat_pattern().unwrap();
    let own = |r: f64| (flat(r) + 0.88 * slant / h) * 2.0 * (PI / 12.0).tan();
    close(pattern.area, 12.0 * (own(r0) + own(r1)) / 2.0 * slant);
    assert_eq!(pattern.lines.len(), 11);
}

#[test]
fn a_tube_and_a_gap() {
    let rule = Rule::new(1.0);
    let flange =
        LoftedFlange { gap: 3.0, ..LoftedFlange::new(&rule, ring(5.0, 7.0, 20.0), ring(5.0, 7.0, 20.0), 30.0) };
    let share = 1.0 - 2.0 * (1.5f64 / 40.0).asin() * 2.0 / TAU;
    close(volume(&flange), PI * (441.0 - 400.0) * 30.0 * share);
    close(flange.flat_pattern().unwrap().area, TAU * 20.44 * 30.0 * share);
}

#[test]
fn pyramids() {
    let rule = Rule::new(2.0);
    let new = |style, outside| LoftedFlange {
        gap: 0.0,
        style,
        outside,
        ..LoftedFlange::new(&rule, square(30.0), square(15.0), 40.0)
    };
    let slant = (1600.0f64 + 225.0).sqrt();
    let wide = 2.0 * slant / 40.0;
    let stump = |a: f64, b: f64| 4.0 * 40.0 * (a * a + a * b + b * b) / 3.0;
    let facets = new(LoftStyle::Facets(FRAC_PI_4), true);
    close(volume(&facets), stump(30.0 + wide, 15.0 + wide) - stump(30.0, 15.0));
    close(volume(&new(LoftStyle::Facets(FRAC_PI_4), false)), stump(30.0, 15.0) - stump(30.0 - wide, 15.0 - wide));
    // Around the four edges the bent one is round on its outer side: a sector of a cylinder for each millimetre of the edge
    let bent = new(LoftStyle::Bent, true);
    let n = |x: f64, y: f64| Vec3::new(40.0 * x, 40.0 * y, 15.0) / slant;
    let turn = n(1.0, 0.0).dot(n(0.0, 1.0)).acos();
    let edge = (1600.0f64 + 450.0).sqrt();
    let missing = 4.0 * edge * ((turn / 2.0).tan() - turn / 2.0) * 4.0;
    // The two ends are cut level and not square to the edge, which moves as much there as it takes here
    let found = stump(30.0 + wide, 15.0 + wide) - stump(30.0, 15.0) - missing;
    assert!((volume(&bent) - found).abs() < 1e-6 * found, "{} {found}", volume(&bent));
}

/// From a square to a circle: the volume of the hull less that of the hull inside, by slices.
#[test]
fn a_square_to_a_circle() {
    let rule = Rule::new(1.5);
    let mut shapes = Shapes::default();
    for style in [LoftStyle::Bent, LoftStyle::Facets(FRAC_PI_2 / 6.0)] {
        for outside in [true, false] {
            let flange = LoftedFlange {
                style,
                outside,
                gap: 1.0,
                ..LoftedFlange::new(&rule, square(30.0), ring(0.0, 0.0, 20.0), 45.0)
            };
            let body = flange.body(&mut shapes);
            if !outside {
                // Inside of a sharp corner the sheet has no room to turn
                assert!(body.is_err());
                continue;
            }
            let body = body.unwrap();
            let own = measure(&shapes, &body).unwrap();
            let flat = flange.flat_pattern().unwrap();
            println!(
                "{style:?} {own:?} {} {:?} {:?} {}",
                flat.area,
                flat.low,
                flat.high,
                topology(&shapes, &body).unwrap().faces.len()
            );
            // Thickness times area of the middle layer is the volume; the flat one lies 0.06 t inside of the middle
            assert!((own.volume / 1.5 / flat.area - 1.0).abs() < 0.01);
            assert!(!flat.dxf("test").unwrap().is_empty());
        }
    }
}

#[test]
fn open_ones() {
    let rule = Rule::new(2.0);
    // Two angles without a radius, the upper one narrower
    let angle = |a: f64| -> Border { common::polygon(&[(0.0, 0.0), (a, 0.0), (a, a)])[..2].to_vec() };
    let flange =
        LoftedFlange { style: LoftStyle::Facets(1.0), ..LoftedFlange::new(&rule, angle(40.0), angle(40.0), 25.0) };
    close(volume(&flange), 2.0 * 25.0 * (40.0 + 40.0 + 2.0));
    let bent = LoftedFlange { style: LoftStyle::Bent, ..flange.clone() };
    close(volume(&bent), 25.0 * (160.0 + PI));
    close(bent.flat_pattern().unwrap().area, 25.0 * (80.0 + FRAC_PI_2 * 0.88));
    // Moved in space
    let place = Frame { origin: Vec3::new(1.0, 2.0, 3.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    close(volume(&LoftedFlange { place, ..bent.clone() }), 25.0 * (160.0 + PI));
}

#[test]
fn what_is_refused() {
    let rule = Rule::new(2.0);
    let sound = LoftedFlange::new(&rule, square(30.0), ring(0.0, 0.0, 10.0), 40.0);
    let error = |flange: LoftedFlange| flange.body(&mut Shapes::default()).unwrap_err();
    for wrong in [
        LoftedFlange { height: 0.0, ..sound.clone() },
        LoftedFlange { gap: 200.0, ..sound.clone() },
        LoftedFlange { gap: f64::NAN, ..sound.clone() },
        LoftedFlange { style: LoftStyle::Facets(0.0), ..sound.clone() },
        LoftedFlange { upper: rectangle(0.0, 0.0, 5.0, 5.0)[..3].to_vec(), ..sound.clone() },
        LoftedFlange { upper: vec![], ..sound.clone() },
        LoftedFlange { upper: ring(0.0, 0.0, 1.0), outside: false, ..sound.clone() },
    ] {
        assert_eq!(error(wrong).fault, num::Fault::Refused);
    }
    // The triangle between a side and the circle has no inner side at the upper plane
    let facets = LoftedFlange { style: LoftStyle::Facets(PI / 8.0), outside: false, ..sound.clone() };
    assert_eq!(error(facets).fault, num::Fault::Missing);
    // An outline with an inward corner
    let star = common::polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 3.0), (0.0, 10.0)]);
    assert_eq!(error(LoftedFlange { lower: star, ..sound }).fault, num::Fault::Missing);
}
