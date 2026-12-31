// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball between two groups of faces, against formulas.

use crate::full::lies_on_its_surfaces;
use crate::parts::{Part, circle, close, polygon, prism, rectangle, v};
use crate::rules::face;
use feature::{BevelSize, round_between};
use num::{Fault, Result};
use std::f64::consts::PI;

fn ball(part: &mut Part, one: &[u32], other: &[u32], radius: f64) -> Result<Part> {
    let body = round_between(&mut part.shapes, &part.body, &part.topology, one, other, radius)?;
    let made = Part::new(part.shapes.clone(), body);
    lies_on_its_surfaces(&made);
    Ok(made)
}

/// What a rounding takes off a right-angled edge, per mm.
fn taken(radius: f64) -> f64 {
    (1.0 - PI / 4.0) * radius * radius
}

/// A block of 20 x 12 x 30, lying along z, with a bevel at x = 10, y = 6.
fn bevelled(size: f64) -> Part {
    let mut part = Part::prism(&[rectangle(20.0, 12.0)], 0.0, 30.0);
    let edge = part.edges(|p| p.x > 9.9 && p.y > 5.9 && (p.z - 15.0).abs() < 1.0);
    part.try_bevel(edge, BevelSize::Equal(size)).expect("a bevel")
}

#[test]
fn over_a_bevel() {
    // Under the ball, touching it, and up to the borders that the ball touches
    for size in [0.5, 1.0, (2.0 - 2f64.sqrt()) * 5.0, 4.0, 4.999] {
        let mut part = bevelled(size);
        let groups = [face(&part, 10.0, 0.0, 15.0), face(&part, 0.0, 6.0, 15.0)];
        let made = ball(&mut part, &groups[..1], &groups[1..], 5.0).expect("a rounding");
        close(made.volume(), (240.0 - taken(5.0)) * 30.0);
        assert_eq!(made.round_faces(), [6, 1, 0, 0], "bevel {size}");
    }
}

#[test]
fn a_bevel_too_wide_for_the_ball() {
    let mut part = bevelled(5.1);
    let groups = [face(&part, 10.0, 0.0, 15.0), face(&part, 0.0, 6.0, 15.0)];
    let why = ball(&mut part, &groups[..1], &groups[1..], 5.0).err().expect("a refusal");
    assert_eq!(why.fault, Fault::Refused);
    assert!(why.text.contains("does not touch both groups"), "{}", why.text);
}

#[test]
fn over_several_small_faces() {
    // A step with a bevel in its corner, and a groove beside it
    let part = &mut Part::prism(
        &[polygon(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.5),
            (19.7, 10.8),
            (19.0, 10.8),
            (19.0, 11.0),
            (18.6, 10.6),
            (18.2, 12.0),
            (0.0, 12.0),
        ])],
        0.0,
        30.0,
    );
    let (one, other) = (face(part, 20.0, 5.0, 15.0), face(part, 9.0, 12.0, 15.0));
    let made = ball(part, &[one], &[other], 5.0).expect("a rounding");
    close(made.volume(), (240.0 - taken(5.0)) * 30.0);
    assert_eq!(made.round_faces(), [6, 1, 0, 0]);
}

#[test]
fn over_an_older_rounding() {
    let mut part = Part::prism(&[rectangle(20.0, 12.0)], 0.0, 30.0);
    let edge = part.edges(|p| p.x > 9.9 && p.y > 5.9 && (p.z - 15.0).abs() < 1.0);
    let mut part = part.round(edge, 2.0);
    let (one, other) = (face(&part, 10.0, 0.0, 15.0), face(&part, 0.0, 6.0, 15.0));
    let made = ball(&mut part, &[one], &[other], 5.0).expect("a rounding");
    close(made.volume(), (240.0 - taken(5.0)) * 30.0);
}

#[test]
fn along_a_bevel_with_a_hole_in_it() {
    // The hole goes through the bevel, but not where the ball touches
    let mut part = bevelled(3.0);
    let mut shapes = part.shapes.clone();
    let way = v(1.0, 1.0, 0.0).unit().expect("a way");
    let place = geom::Frame::around(v(8.5, 4.5, 15.0), way).expect("a frame");
    let drill = crate::parts::placed(&mut shapes, place, &[circle(0.0, 0.0, 0.8)], -3.0, 4.0);
    let body = body::cut(&shapes, &part.body, &[&drill]).expect("a hole");
    part = Part::new(shapes, body);
    let (one, other) = (face(&part, 10.0, 0.0, 15.0), face(&part, 0.0, 6.0, 15.0));
    match ball(&mut part, &[one], &[other], 5.0) {
        // The hole goes on to the new face
        Ok(made) => assert_eq!(made.round_faces()[1], 2),
        Err(why) => assert!(why.fault == Fault::Missing || why.fault == Fault::Refused, "{}", why.text),
    }
}

#[test]
fn what_is_refused() {
    let mut part = bevelled(1.0);
    let (one, other) = (face(&part, 10.0, 0.0, 15.0), face(&part, 0.0, 6.0, 15.0));
    let below = face(&part, 0.0, -6.0, 15.0);
    let mut fault = |one: &[u32], other: &[u32], radius: f64| {
        let why = ball(&mut part, one, other, radius).err().expect("a refusal");
        (why.fault, why.text)
    };
    assert_eq!(fault(&[], &[other], 5.0).0, Fault::Argument);
    assert_eq!(fault(&[one], &[one], 5.0).0, Fault::Argument);
    assert_eq!(fault(&[one], &[99], 5.0).0, Fault::Argument);
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(&[one], &[other], radius).0, Fault::Argument);
    }
    // Larger than the block is thick
    assert_eq!(fault(&[one], &[other], 13.0).0, Fault::Refused);
    let (parallel, text) = fault(&[below], &[other], 5.0);
    assert!(parallel == Fault::Refused && text.contains("full round"), "{text}");
}

#[test]
fn two_pins_do_not_meet() {
    let mut shapes = body::Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(60.0, 30.0)], 0.0, 5.0);
    let pins = [-10.0, 10.0].map(|x| prism(&mut shapes, &[circle(x, 0.0, 6.0)], 3.0, 25.0));
    let body = body::join(&shapes, &[&plate, &pins[0], &pins[1]]).expect("one body");
    let mut part = Part::new(shapes, body);
    let pin = |x: f64| {
        let all = part.topology.faces.iter();
        let is = |f: &body::Face| {
            matches!(part.shapes.surfaces[f.surface as usize], geom::Surface::Cylinder { .. }) && f.centre.x * x > 0.0
        };
        all.enumerate().find(|(_, f)| is(f)).expect("a pin").0 as u32
    };
    let (one, other) = (pin(-1.0), pin(1.0));
    let why = ball(&mut part, &[one], &[other], 5.0).err().expect("a refusal");
    assert!(matches!(why.fault, Fault::Missing | Fault::Refused), "{}", why.text);
    println!("{}", why.text);
}

#[test]
fn from_the_top_of_a_plain_pin() {
    // All corners of the triangles in the top lie on its rim: the ball touches them in the middle of their sides only
    let (r, wide) = (3.0, 10.0);
    let mut part = Part::prism(&[circle(0.0, 0.0, wide)], 0.0, 12.0);
    let groups = [face(&part, 0.0, 0.0, 12.0), face(&part, wide, 0.0, 6.0)];
    let made = ball(&mut part, &groups[..1], &groups[1..], r).expect("a rounding");
    // What is taken off turns around the axis: a square less a quarter of a disc, each with its own centre
    let square = r * r * (wide - r / 2.0);
    let quarter = PI * r * r / 4.0 * (wide - r + 4.0 * r / (3.0 * PI));
    close(made.volume(), PI * wide * wide * 12.0 - 2.0 * PI * (square - quarter));
}
