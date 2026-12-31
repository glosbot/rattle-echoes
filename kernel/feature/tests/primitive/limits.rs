// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is refused, and that the error names the number.

use body::{Body, Shapes, topology};
use feature::{
    End, Wedge, cone_slice, cuboid, elliptical_cone, half_space, pyramid, sphere_part, torus_part, torus_slice,
    twisted_wedge, wedge,
};
use geom::Frame;
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const AT: Frame = Frame::WORLD;

fn fault(what: Result<Body>) -> (Fault, String) {
    let error = what.expect_err("it has to be refused");
    (error.fault, error.text)
}

fn refused(what: Result<Body>, number: &str) {
    let (kind, text) = fault(what);
    assert!(kind == Fault::Refused && text.contains(number), "{kind:?}: {text}");
}

fn wrong(what: Result<Body>) {
    let (kind, text) = fault(what);
    assert!(kind == Fault::Argument, "{kind:?}: {text}");
}

const BLOCK: Wedge = Wedge { bottom: [8.0, 6.0], top: [4.0, 3.0], shift: [0.0; 2], height: 5.0 };

#[test]
fn sizes_of_nothing_name_their_number() {
    let s = &mut Shapes::default();
    refused(wedge(s, &AT, &Wedge { height: 1e-7, ..BLOCK }), "0.0000001 mm high");
    refused(wedge(s, &AT, &Wedge { bottom: [0.0, 6.0], ..BLOCK }), "from 0 x 6 mm");
    refused(wedge(s, &AT, &Wedge { top: [4.0, -3.0], ..BLOCK }), "to 4 x -3 mm");
    refused(wedge(s, &AT, &Wedge { top: [4.0, 1e-7], ..BLOCK }), "0.0000001");
    refused(pyramid(s, &AT, 2, [5.0, 5.0], 3.0), "2 sides");
    refused(pyramid(s, &AT, 6, [0.0, 0.0], 3.0), "0 mm and 0 mm");
    refused(pyramid(s, &AT, 9000, [0.001, 0.001], 3.0), "9000 sides");
    refused(cone_slice(s, &AT, [0.0, 0.0], 3.0, 1.0), "0 mm and 0 mm");
    refused(cone_slice(s, &AT, [5.0, 5.0], -3.0, 1.0), "-3 mm high");
    refused(sphere_part(s, &AT, 5.0, [2.0, 2.0], 1.0), "from 2 to 2 mm");
    refused(sphere_part(s, &AT, 5.0, [-5.5, 2.0], 1.0), "from -5.5");
    refused(torus_slice(s, &AT, 5.0, 5.0, 1.0), "5 mm and 5 mm");
    refused(torus_slice(s, &AT, 5.0, 0.0, 1.0), "5 mm and 0 mm");
    refused(torus_part(s, &AT, 9.0, 3.0, [0.5, 0.5], TAU), "from 0.5 to 0.5");
    refused(torus_part(s, &AT, 9.0, 3.0, [0.5, 2.5], TAU), "from 0.5 to 2.5");
}

#[test]
fn angles_of_nothing_and_beyond_a_turn() {
    for angle in [0.0, -1.0, 6.4, f64::NAN, f64::INFINITY] {
        let number = format!("{angle} radians");
        let s = &mut Shapes::default();
        refused(cone_slice(s, &AT, [5.0, 5.0], 3.0, angle), &number);
        refused(sphere_part(s, &AT, 5.0, [0.0, 2.0], angle), &number);
        refused(torus_slice(s, &AT, 9.0, 3.0, angle), &number);
        refused(torus_part(s, &AT, 9.0, 3.0, [0.0, 1.0], angle), &number);
    }
    // Less than 1e-6 mm are left of the slice, or of the gap.
    let s = &mut Shapes::default();
    refused(cone_slice(s, &AT, [5.0, 5.0], 3.0, 1e-7), "0.0000001 radians");
    refused(torus_slice(s, &AT, 9.0, 3.0, TAU - 5e-8), "a gap of only");
    // Rounding does not matter: this is the whole ring.
    let ring = torus_slice(s, &AT, 9.0, 3.0, 360f64.to_radians() + 1e-15).unwrap();
    assert_eq!(topology(s, &ring).unwrap().faces.len(), 1);
}

#[test]
fn numbers_and_frames_that_nobody_can_use() {
    let left = Frame { z: -Vec3::Z, ..AT };
    let nowhere = Frame { origin: Vec3::new(f64::NAN, 0.0, 0.0), ..AT };
    let bent = Frame { x: Vec3::new(f64::NAN, 0.0, 0.0), ..AT };
    let far = Frame { origin: Vec3::X * 1e9, ..AT };
    let s = &mut Shapes::default();
    let whole = cuboid(s, &AT, Vec3::new(1.0, 1.0, 1.0)).unwrap();
    for at in [left, nowhere, bent, far] {
        wrong(wedge(s, &at, &BLOCK));
        wrong(twisted_wedge(s, &at, &BLOCK, 0.3));
        wrong(pyramid(s, &at, 5, [3.0, 2.0], 4.0));
        wrong(cone_slice(s, &at, [3.0, 2.0], 4.0, 1.0));
        wrong(sphere_part(s, &at, 3.0, [0.0, 2.0], 1.0));
        wrong(torus_slice(s, &at, 9.0, 2.0, 1.0));
        wrong(torus_part(s, &at, 9.0, 2.0, [0.0, 1.0], 1.0));
        wrong(half_space(s, &at, &[&whole]));
    }
    wrong(wedge(s, &AT, &Wedge { shift: [f64::INFINITY, 0.0], ..BLOCK }));
    wrong(cone_slice(s, &AT, [f64::NAN, 2.0], 4.0, 1.0));
}

#[test]
fn half_spaces_need_a_body() {
    refused(half_space(&mut Shapes::default(), &AT, &[]), "no body");
    refused(half_space(&mut Shapes::default(), &AT, &[&Body { mesh: body::Mesh::default(), solid: true }]), "no body");
}

#[test]
fn twists_that_run_through_themselves() {
    let s = &mut Shapes::default();
    refused(twisted_wedge(s, &AT, &BLOCK, PI), "3.14");
    refused(twisted_wedge(s, &AT, &BLOCK, f64::NAN), "NaN radians");
    // Beyond arccos(-2 sqrt(30 5 5 30) / (30 30 + 5 5)) = 108.93 degrees; below it the body is whole.
    let across = Wedge { bottom: [30.0, 5.0], top: [5.0, 30.0], shift: [0.0; 2], height: 20.0 };
    refused(twisted_wedge(s, &AT, &across, 109f64.to_radians()), "run through each other");
    let turn = 105f64.to_radians();
    let body = twisted_wedge(s, &AT, &across, turn).unwrap();
    let volume = 20.0 * (4.0 * 150.0 + 925.0 * turn.cos()) / 6.0;
    assert!((body::measure(s, &body).unwrap().volume - volume).abs() < 1e-5 * volume);
}

#[test]
fn elliptical_cones_that_are_none() {
    let up = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let s = &mut Shapes::default();
    refused(elliptical_cone(s, up(0.0, 5.0), up(0.0, 3.0), Vec3::X, 2.0), "0 mm high");
    refused(elliptical_cone(s, up(0.0, 0.0), up(4.0, 0.0), Vec3::X, 2.0), "0 mm and 0 mm");
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, 3.0), Vec3::X, 5.5), "5.5 mm");
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, 3.0), Vec3::X, 0.0), "the shorter one 0 mm");
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, -3.0), Vec3::X, 2.0), "-3 mm");
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, 3.0), Vec3::Z, 2.0), "no direction across it");
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, 3.0), Vec3::ZERO, 2.0), "no direction across it");
    // The narrow end would be thinner than what counts as one place.
    refused(elliptical_cone(s, up(0.0, 5.0), up(4.0, 1e-5), Vec3::X, 0.05), "0.00001 mm");
    wrong(elliptical_cone(s, up(0.0, 5.0), up(4.0, f64::NAN), Vec3::X, 2.0));
    wrong(elliptical_cone(s, up(0.0, 5.0), up(4.0, 3.0), Vec3::new(f64::NAN, 1.0, 0.0), 2.0));
}

/// Where an arc goes on into a flat face, `topology` finds the edge between them.
#[test]
fn smooth_neighbours_keep_their_edge() {
    let mut shapes = Shapes::default();
    let disc = torus_part(&mut shapes, &AT, 9.0, 3.0, [-FRAC_PI_2, FRAC_PI_2], TAU).unwrap();
    let parts = topology(&shapes, &disc).unwrap();
    assert_eq!((parts.faces.len(), parts.edges.len()), (3, 2));
}
