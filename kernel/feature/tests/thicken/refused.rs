// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What cannot be made thick, because no such solid exists, and what comes close to it.

use crate::inputs::{Sheet, at, flat, line, sewn, whole};
use crate::measured::{Folded, near, steiner, thick};
use body::Shapes;
use feature::{Axis, Extrude, Revolve, extrude, revolve};
use geom::{Curve, Frame, Segment, Spline, SplineSurface};
use num::{Error, Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::time::{Duration, Instant};

/// The reason, which has to come within two seconds.
fn refusal((shapes, sheet): &Sheet, thickness: f64) -> Error {
    let start = Instant::now();
    let error = thick(shapes, sheet, thickness, false).err().expect("a refusal");
    let took = start.elapsed();
    println!("  after {took:.1?}: {}", error.text);
    assert!(took < Duration::from_secs(2), "{took:?}");
    error
}

/// It bends too tightly, and the words say how tightly and where.
fn bends(sheet: &Sheet, thickness: f64, radius: &str) {
    let error = refusal(sheet, thickness);
    assert!(error.fault == Fault::Refused && error.text.contains(radius), "{}", error.text);
}

fn drawn(border: Vec<Segment>, high: f64) -> Sheet {
    let border: Vec<(u32, Segment)> = (0..).zip(border).collect();
    let mut shapes = Shapes::default();
    let step =
        Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: high, taper: [0.0; 2], solid: false };
    let sheet = extrude(&mut shapes, &step).expect("a sheet");
    (shapes, sheet)
}

fn arc(radius: f64, sweep: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: sweep }
}

/// The volume to one side or to the other: which side is up is the sheet's own matter.
fn either(sheet: &Sheet, thickness: f64, volumes: [f64; 2]) {
    let got = thick(&sheet.0, &sheet.1, thickness, false).expect("a thick sheet").volume;
    let off = |wanted: &f64| (got - wanted).abs();
    near(got, *volumes.iter().min_by(|a, b| off(a).total_cmp(&off(b))).expect("two"), 1e-7);
}

#[test]
fn a_gutter_up_to_its_radius() {
    let gutter = drawn(vec![arc(5.0, PI)], 30.0);
    let ring = |a: f64, b: f64| PI / 2.0 * (b * b - a * a) * 30.0;
    for t in [4.9, -4.9] {
        either(&gutter, t, [ring(0.1, 5.0), ring(5.0, 9.9)]);
    }
    // One of both sides has room for any thickness
    let inwards = if thick(&gutter.0, &gutter.1, 5.2, false).is_err() { 5.2 } else { -5.2 };
    either(&gutter, -inwards, [ring(5.0, 10.2); 2]);
    bends(&gutter, inwards, "radius 5");
}

#[test]
fn a_cup_of_a_ball_up_to_its_radius() {
    let half = Segment { curve: arc(10.0, 1.0).curve, start: 0.3, end: 1.2 };
    let mut shapes = Shapes::default();
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let borders = [vec![(0, half)]];
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: TAU, solid: false };
    let cup = revolve(&mut shapes, &step).expect("a zone");
    let cup = (shapes, cup);
    // A cone over its zone on the ball
    let layer = |a: f64, b: f64| TAU * (1.2f64.sin() - 0.3f64.sin()) * (b.powi(3) - a.powi(3)) / 3.0;
    for t in [9.0, -9.0] {
        either(&cup, t, [layer(1.0, 10.0), layer(10.0, 19.0)]);
    }
    let inwards = if thick(&cup.0, &cup.1, 10.5, false).is_err() { 10.5 } else { -10.5 };
    bends(&cup, inwards, "radius 10");
}

#[test]
fn a_free_bend_up_to_its_radius() {
    // A parabola z = x² / 16 has its smallest radius, 8 mm, in its lowest line
    let points = [at(-20.0, 0.0, 25.0), at(0.0, 0.0, -25.0), at(20.0, 0.0, 25.0)].to_vec();
    let curve = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let net = SplineSurface::extruded(&curve, at(0.0, 40.0, 0.0));
    let trough = whole(&net);
    let inwards = if steiner(&net, [0.0, 1.0]) < steiner(&net, [-1.0, 0.0]) { 1.0 } else { -1.0 };
    let (shapes, sheet) = &trough;
    let deep = 7.6 * inwards;
    let made = thick(shapes, sheet, deep, false).expect("a thick trough");
    near(made.volume, steiner(&net, [deep.min(0.0), deep.max(0.0)]), 1e-6);
    near(
        thick(shapes, sheet, -12.0 * inwards, false).expect("a thick trough").volume,
        {
            let far = -12.0 * inwards;
            steiner(&net, [far.min(0.0), far.max(0.0)])
        },
        1e-6,
    );
    bends(&trough, 8.4 * inwards, "radius 8");
}

#[test]
fn a_hook_whose_end_comes_near_its_own_foot() {
    // The end stands 3 mm above the foot. Air between two parts of a sheet is no wall, whatever its width.
    let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (5.0, 20.0), (5.0, 3.0)].map(|(x, y)| at(x, y, 0.0));
    let hook = drawn(corners.windows(2).map(|pair| line(pair[0], pair[1])).collect(), 25.0);
    let long = 40.0 + 20.0 + 35.0 + 17.0;
    // At each of the three corners a layer loses a square on the inner side and wins one on the outer side
    let layer = |t: f64, turn: f64| (long * t - turn * 3.0 * t * t) * 25.0;
    for t in [2.0, -2.0] {
        either(&hook, t, [layer(2.0, 1.0), layer(2.0, -1.0)]);
    }
    let error = [4.0, -4.0].map(|t| thick(&hook.0, &hook.1, t, false).err()).into_iter().flatten().next();
    let error = error.expect("a foot that grows into the end");
    println!("  {}", error.text);
    assert!(error.text.contains("runs into") && error.text.contains("near"), "{}", error.text);
}

#[test]
fn a_quarter_of_a_ring_is_as_thick_as_its_inner_bend_allows() {
    let gutter = drawn(vec![arc(1.0, FRAC_PI_2)], 10.0);
    either(&gutter, 0.999, [PI / 4.0 * (1.0 - 1e-6) * 10.0, PI / 4.0 * (1.999f64.powi(2) - 1.0) * 10.0]);
}

#[test]
fn a_tip_of_four_sides_stays_or_becomes_a_ridge() {
    let tent = |deep: f64| {
        let base = [at(40.0, deep, 0.0), at(-40.0, deep, 0.0), at(-40.0, -deep, 0.0), at(40.0, -deep, 0.0)];
        let side = |i: usize| flat(&[base[i], base[(i + 1) % 4], at(0.0, 0.0, 30.0)]);
        (base, sewn(&(0..4).map(side).collect::<Vec<_>>()))
    };
    let (_, (shapes, sheet)) = tent(40.0);
    for t in [2.0f64, -2.0] {
        let wanted = Folded::new(&shapes, &sheet).between([t.min(0.0), t.max(0.0)]);
        near(thick(&shapes, &sheet, t, false).expect("a tent").volume, wanted, 1e-9);
    }
    // Two sides are steeper than the others, so the tip becomes a ridge: outwards between the flat sides, inwards between
    // the steep ones. Here the tip has both ends of it from the beginning, in one place.
    let (base, (shapes, sheet)) = tent(20.0);
    let corners: Vec<Vec3> = base.into_iter().chain([at(0.0, 0.0, 30.0); 2]).collect();
    let outwards = vec![vec![0, 1, 4], vec![1, 2, 5, 4], vec![2, 3, 5], vec![3, 0, 4, 5]];
    let inwards = vec![vec![0, 1, 4, 5], vec![1, 2, 4], vec![2, 3, 5, 4], vec![3, 0, 5]];
    for (t, faces) in [(2.0f64, outwards), (-2.0, inwards)] {
        let wanted = Folded { corners: corners.clone(), faces }.between([t.min(0.0), t.max(0.0)]);
        near(thick(&shapes, &sheet, t, false).expect("a tent with a ridge").volume, wanted, 1e-9);
    }
}
