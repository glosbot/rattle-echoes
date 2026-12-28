// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that cross or touch themselves, in every step that takes outlines.

use crate::outlines::*;
use body::{Body, Shapes, measure};
use feature::{Axis, Extrude, Loft, Revolve, Section, Sweep, extrude, loft, revolve, sweep};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn at(z: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD }
}

/// What each step makes of the outlines, and how far their middle at x = 5 goes on its way.
fn made(borders: &[Border], solid: bool) -> Vec<(&'static str, f64, Result<f64>)> {
    let volume = |step: fn(&mut Shapes, &[Border], bool) -> Result<Body>| {
        let mut shapes = Shapes::default();
        let body = step(&mut shapes, borders, solid)?;
        assert!(!solid || body.mesh.check().is_ok());
        Ok(if solid { measure(&shapes, &body)?.volume } else { 0.0 })
    };
    let mut made = vec![
        (
            "extrude",
            5.0,
            volume(|shapes, borders, solid| {
                extrude(shapes, &Extrude { place: at(0.0), borders, start: 0.0, end: 5.0, taper: [0.0; 2], solid })
            }),
        ),
        (
            "sweep along a line",
            5.0,
            volume(|shapes, borders, solid| {
                let path = [line(Vec3::ZERO, Vec3::Z * 5.0)];
                carry(shapes, borders, &path, solid)
            }),
        ),
        (
            // It has no ends that somebody has to fill.
            "sweep around a circle",
            TAU * 65.0,
            volume(|shapes, borders, solid| {
                let frame = Frame { origin: v(-60.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
                let circle = Curve::Circle { frame, radius: 60.0 };
                carry(shapes, borders, &[Segment { curve: circle, start: 0.0, end: TAU }], solid)
            }),
        ),
        (
            "loft",
            5.0,
            volume(|shapes, borders, solid| {
                let sections = [0.0, 5.0].map(|z| Section { place: at(z), borders });
                loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid })
            }),
        ),
    ];
    if solid {
        for (name, way, end) in [("half a turn", PI * 25.0, PI), ("a whole turn", TAU * 25.0, TAU)] {
            let axis = Axis { origin: v(-20.0, 0.0), direction: Vec3::Y };
            let step = Revolve { place: at(0.0), borders, axis, start: 0.0, end, solid };
            let mut shapes = Shapes::default();
            let volume = revolve(&mut shapes, &step).and_then(|body| Ok(measure(&shapes, &body)?.volume));
            made.push((name, way, volume));
        }
    }
    made
}

fn carry(shapes: &mut Shapes, borders: &[Border], path: &[Segment], solid: bool) -> Result<Body> {
    let step = Sweep { place: at(0.0), borders, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid };
    sweep(shapes, &step)
}

fn all_refuse(borders: &[Border], solid: bool, words: &str) {
    for (step, _, result) in made(borders, solid) {
        let error = result.expect_err(step);
        assert!(error.fault == Fault::Refused && error.to_string().contains(words), "{step}, {solid}: {error}");
    }
}

#[test]
fn a_figure_of_eight_is_refused() {
    let corners = [v(0.0, 0.0), v(10.0, 10.0), v(10.0, 0.0), v(0.0, 10.0)];
    let uneven = [v(0.0, 0.0), v(10.0, 10.0), v(10.0, 0.0), v(0.0, 9.0)];
    let bent = Spline::through_closed(&corners).unwrap();
    let (start, end) = bent.domain();
    let bent = border(vec![Segment { curve: Curve::Spline(bent.into()), start, end }]);
    for solid in [true, false] {
        all_refuse(&[polygon(&corners)], solid, "itself or another one near (5, 5)");
        all_refuse(&[polygon(&uneven)], solid, "itself or another one near (4.737, 4.737)");
        all_refuse(std::slice::from_ref(&bent), solid, "itself or another one near");
    }
    // Open, and as two lines that cross.
    let open = polygon(&corners)[..3].to_vec();
    all_refuse(std::slice::from_ref(&open), false, "near (5, 5)");
    all_refuse(&[open[..1].to_vec(), open[2..].to_vec()], false, "near (5, 5)");
}

/// In an area it leaves a sound body whose parts have an edge in common. A surface body cannot be led through it.
#[test]
fn an_outline_that_touches_itself_in_a_point() {
    let corner_on_corner = [v(0.0, 0.0), v(5.0, 5.0), v(10.0, 0.0), v(10.0, 10.0), v(5.0, 5.0), v(0.0, 10.0)];
    let corner_on_side = [v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(5.0, 0.0), v(0.0, 10.0)];
    for (corners, place) in [(&corner_on_corner[..], "near (5, 5)"), (&corner_on_side[..], "near (5, 0)")] {
        let borders = [polygon(corners)];
        for (step, way, volume) in made(&borders, true) {
            let volume = volume.unwrap_or_else(|error| panic!("{step}: {error}"));
            near(volume, 50.0 * way, 1e-6 * 50.0 * way);
        }
        all_refuse(&borders, false, place);
    }
}

#[test]
fn an_outline_that_runs_back_along_itself_is_refused() {
    let spur = [v(0.0, 0.0), v(10.0, 0.0), v(15.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)];
    let hole = reversed(&rectangle(v(3.0, 0.0), v(6.0, 4.0)));
    for solid in [true, false] {
        all_refuse(&[polygon(&spur)], solid, "runs along itself or another one near (10, 0)");
        all_refuse(&[rectangle(v(0.0, 0.0), v(10.0, 10.0)), hole.clone()], solid, "near (3, 0)");
    }
}

/// Nobody fills a section between the ends, or one of a loft that leads around.
#[test]
fn a_crossing_section_in_the_middle_of_a_loft() {
    let square = [polygon(&[v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)])];
    let eight = [polygon(&[v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0), v(10.0, 10.0)])];
    let sections = [(0.0, &square), (5.0, &eight), (10.0, &square)];
    let sections = sections.map(|(z, borders)| Section { place: at(z), borders });
    for (closed, solid) in [(false, true), (true, true), (false, false)] {
        let step = Loft { sections: &sections, rails: &[], centre_line: None, closed, solid };
        let error = loft(&mut Shapes::default(), &step).unwrap_err();
        assert!(error.fault == Fault::Refused && error.to_string().ends_with("near (5, 5)"), "{error}");
    }
}
