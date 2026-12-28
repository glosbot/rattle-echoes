// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! More roundings whose radius changes along the edges: chains that turn from inner to outer, pockets, and what is
//! missing or refused.

use crate::changing::*;
use crate::parts::*;
use crate::rounds::{corner, takes};
use body::Shapes;
use feature::{Radius, Rounding, chosen, fillet};
use geom::{Curve, Frame};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A plate whose upper edge at x = 0 has a radius of 3, and a block that hangs over that edge.
fn hanging_block() -> Part {
    let mut plate = Part::prism(&[polygon(&[(-20.0, -15.0), (0.0, -15.0), (0.0, 15.0), (-20.0, 15.0)])], 0.0, 10.0);
    let rim = plate.edges(|p| p.z == 10.0 && p.x == 0.0);
    let mut plate = plate.round(rim, 3.0);
    let block = polygon(&[(-20.0, -8.0), (10.0, -8.0), (10.0, 0.0), (-20.0, 0.0)]);
    let block = prism(&mut plate.shapes, &[block], 1.0, 16.0);
    Part::new(plate.shapes.clone(), body::join(&plate.shapes, &[&plate.body, &block]).expect("one body"))
}

/// A line of 17, a quarter of a circle with a radius of 3 and a line of 6 get material, and a line of 10 loses some.
/// Each part ends at the third face as if the other one were not there, so the parts can be added.
#[test]
fn a_chain_that_turns_from_inner_to_outer() {
    let bend = 1.5 * PI;
    let joints = [0.0, 17.0, 17.0 + bend, 23.0 + bend, 33.0 + bend];
    let whole = joints[4];
    for places in [&[(0.0, 0.8), (1.0, 1.6)][..], &[(0.0, 1.0), (0.4, 1.5), (0.7, 0.6), (1.0, 1.0)]] {
        let mut part = hanging_block();
        let on = |x: f64, z: f64| {
            let found = part.edges(|p| (p - v(x, 0.0, z)).length() < 1e-6);
            assert_eq!(found.len(), 1, "an edge at {x} {z}");
            found[0]
        };
        let out = 3.0 * (PI / 4.0).cos();
        let chain = [on(-11.5, 10.0), on(-3.0 + out, 7.0 + out), on(0.0, 4.0), on(5.0, 1.0)];
        let radius = law(places, false);
        let marks = [shares(places), joints.map(|joint| joint / whole).to_vec()].concat();
        let added = whole
            * parted(marks, |s, middle| {
                let (size, at) = (corner(radius(s)), middle * whole);
                match joints.iter().rposition(|joint| *joint < at) {
                    // The middle of the cross-section lies outside of the bend.
                    Some(1) => size + MOMENT * radius(s).powi(3) / 3.0,
                    Some(3) => -size,
                    _ => size,
                }
            });
        let done = along(&mut part, &chain, places);
        takes(&part, &done, -added);
        let back: Vec<u32> = chain.iter().rev().copied().collect();
        let other = along(&mut part, &back, &turned(places));
        takes(&part, &other, -added);
    }
}

/// The floor of a pocket with corners of 5: there the edge runs on the outside of the ball.
#[test]
fn the_floor_of_a_pocket() {
    let places = [(0.0, 1.0), (0.3, 2.5), (0.8, 1.2), (1.0, 1.0)];
    let mut part = Part::prism(&[rectangle(40.0, 50.0)], 0.0, 10.0);
    let room = prism(&mut part.shapes, &[rounded(20.0, 30.0, 5.0)], 4.0, 12.0);
    let mut part = Part::new(part.shapes.clone(), body::cut(&part.shapes, &part.body, &[&room]).expect("a body"));
    let slant = 5.0 * (PI / 4.0).cos();
    let mut middles = Vec::new();
    for (x, y) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        // The straight edge before each bend
        middles.push(if x * y < 0.0 { v(0.0, 15.0 * y, 4.0) } else { v(10.0 * x, 0.0, 4.0) });
        middles.push(v(x * (5.0 + slant), y * (10.0 + slant), 4.0));
    }
    let chain: Vec<u32> = middles.iter().map(|at| part.edges(|p| (p - *at).length() < 1e-6)[0]).collect();
    let bend = 5.0 * FRAC_PI_2;
    let mut joints = vec![0.0];
    for length in [10.0, bend, 20.0, bend, 10.0, bend, 20.0, bend] {
        joints.push(joints[joints.len() - 1] + length);
    }
    let whole = joints[8];
    let radius = law(&places, true);
    let marks = [shares(&places), joints.iter().map(|joint| joint / whole).collect()].concat();
    let added = whole
        * parted(marks, |s, middle| {
            let piece = joints.iter().rposition(|joint| *joint < middle * whole).expect("a piece");
            let less = if piece % 2 == 1 { MOMENT * radius(s).powi(3) / 5.0 } else { 0.0 };
            corner(radius(s)) - less
        });
    let done = along(&mut part, &chain, &places);
    takes(&part, &done, -added);
}

fn fault_of(part: &mut Part, edges: &[u32], places: &[(f64, f64)]) -> num::Error {
    fillet(&mut part.shapes, &part.body, &part.topology, &[rounding(edges, places)], true).err().expect("no rounding")
}

#[test]
fn edges_that_meet_at_an_angle() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, 10.0);
    let on = |x: f64, y: f64| part.edges(|p| p == v(x, y, 10.0))[0];
    let rim = [on(0.0, -15.0), on(10.0, 0.0), on(0.0, 15.0), on(-10.0, 0.0)];
    for edges in [&rim[..2], &rim[..]] {
        let error = fault_of(&mut part, edges, &[(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)]);
        assert_eq!(error.fault, Fault::Missing, "{error}");
        assert!(error.text.contains("at an angle"), "{error}");
    }
}

#[test]
fn a_corner_with_less_room_than_the_ball() {
    let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    let first = part.edges(|p| p.z == 10.0 && p.y == -15.0);
    let bend = part.edges(|p| p.z == 10.0 && p.x > 7.0 && p.x < 10.0 && p.y < 0.0);
    let next = part.edges(|p| p.z == 10.0 && p.x == 10.0);
    let chain = [first[0], bend[0], next[0]];
    // With 3 the ball stands still in the corner, with more it goes back.
    for largest in [3.0, 4.0] {
        let error = fault_of(&mut part, &chain, &[(0.0, 2.0), (0.5, largest), (1.0, 2.0)]);
        assert_eq!(error.fault, Fault::Missing, "{error}");
    }
}

/// Beyond the end of the edge the wall leans out, and the radius goes below 0 before the ball has passed.
#[test]
fn a_radius_that_ends_before_the_face_across() {
    let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (70.0, 10.0), (0.0, 10.0)])], 0.0, 10.0);
    let edge = part.edges(|p| p.z == 10.0 && p.y == 0.0);
    let from_far = part.topology.edges[edge[0] as usize].curve.start_point().x > 10.0;
    let places = [(0.0, 4.0), (0.9, 4.0), (1.0, 0.001)];
    let places = if from_far { turned(&places) } else { places.to_vec() };
    // The ball may still leave the wall in time. If it does not, it is refused, and never gives a wrong body.
    match try_along(&mut part, &edge, &places) {
        Ok(done) => assert!(done.volume() < part.volume()),
        Err(error) => assert_ne!(error.fault, Fault::Broken, "{error}"),
    }
}

#[test]
fn what_is_chosen() {
    let part = Part::prism(&[circle(0.0, 0.0, 15.0)], 0.0, 10.0);
    let rim = part.edges(|p| p.z == 10.0);
    let rules =
        |places: &[(f64, f64)]| chosen(&part.shapes, &part.topology, &[rounding(&rim, places)]).expect("rules").len();
    assert_eq!(rules(&[(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)]), 2);
    // The same as one constant radius.
    assert_eq!(rules(&[(0.0, 1.0), (1.0, 1.0)]), 0);
}

/// The rim of a pin that is cut off aslant: an ellipse, on which lengths are no angles. Turned by half a turn about the
/// long axis of the ellipse the body looks the same, so the places read backwards give the same volume.
#[test]
fn an_ellipse_from_both_sides() {
    let slope: f64 = 0.4;
    let tilted = Frame::new(Vec3::ZERO, v(-slope.sin(), 0.0, slope.cos()), v(slope.cos(), 0.0, slope.sin()));
    let mut shapes = Shapes::default();
    let air = placed(&mut shapes, tilted.expect("a frame"), &[rectangle(40.0, 40.0)], 0.0, 30.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, 5.0)], -10.0, 5.0);
    let body = body::cut(&shapes, &pin, &[&air]).expect("a body");
    let mut part = Part::new(shapes, body);
    let ellipse = part.topology.edges.iter().position(|edge| matches!(edge.curve.curve, Curve::Ellipse { .. }));
    let edge = [ellipse.expect("an ellipse") as u32];
    let places = [(0.0, 0.3), (0.3, 0.8), (0.7, 0.4), (1.0, 0.3)];
    let [one, other] = [places.to_vec(), turned(&places)].map(|places| along(&mut part, &edge, &places).volume());
    let known = &part.topology.edges[edge[0] as usize].curve;
    let start = known.start_point();
    // Only a start on the long or the short axis leaves the mirrored body the same.
    if start.y.abs() < 1e-6 || start.x.abs() < 1e-6 {
        close(one, other);
    }
    // With small radii the rounding takes away about its cross-section at a right angle.
    let turn = known.length() / TAU;
    assert!(part.volume() - one > 0.0 && part.volume() - one < TAU * turn * corner(0.8) * 3.0);
}

#[test]
fn two_changing_radii_that_do_not_meet() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, 10.0);
    let edges = part.edges(|p| p.z == 10.0 && p.y.abs() == 15.0);
    let roundings: Vec<Rounding> = edges.iter().map(|edge| rounding(&[*edge], &[(0.0, 1.0), (1.0, 2.0)])).collect();
    let done = fillet(&mut part.shapes, &part.body, &part.topology, &roundings, true).expect("two roundings");
    let done = Part::new(part.shapes.clone(), done);
    takes(&part, &done, 2.0 * 10.014752);
    // One of them with a constant radius beside the changing one
    let mixed = [roundings[0].clone(), Rounding { radius: Radius::Constant(1.0), ..roundings[1].clone() }];
    let done = fillet(&mut part.shapes, &part.body, &part.topology, &mixed, true).expect("two roundings");
    let done = Part::new(part.shapes.clone(), done);
    takes(&part, &done, 10.014752 + 20.0 * corner(1.0));
}
