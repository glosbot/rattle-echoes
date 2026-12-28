// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A game controller: soft all around, although its outline is one free curve.

use super::{corner, edges, round, same};
use crate::draw::{at, border, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    edge::{Radius, Rounding, fillet},
    join, measure, topology,
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "controller",
    name: "Game controller",
    about: "A controller for two hands. Its outline is one free curve, and a ball that rolls along it makes the housing \
            soft: along the upper edge with a radius that grows towards the grips, along the lower one with the same \
            radius everywhere. The sticks, the buttons and the cross get round edges, too.",
    look_at: "Turn it and look along the upper edge: it is round at the grips and tighter between them. Set both radii of \
              the upper edge to the same value to see the difference. The cross has twelve corners, and at each of them \
              two roundings meet in a mitre.",
    variants: &[
        "spline edge",
        "radius that changes along the edge: two ends, several places",
        "two roundings that meet in a mitre",
        "circle: rim of a pin or hole",
    ],
    settings: &[
        Setting::length("grip", "Radius of the upper edge at the grips", 8.0, 3.0, 9.0),
        Setting::length("middle", "Radius of the upper edge between them", 4.0, 2.0, 6.0),
        Setting::length("below", "Radius of the lower edge", 6.0, 2.0, 9.0),
        Setting::length("button", "Radius of the buttons and the cross", 1.2, 0.4, 1.5),
    ],
    build,
};

/// The right half of the outline, from the middle of the back to the middle of the front.
const OUTLINE: [(f64, f64); 7] =
    [(0.0, 32.0), (37.0, 32.0), (65.0, 8.0), (75.0, -29.0), (59.0, -46.0), (37.0, -35.0), (0.0, -14.0)];
/// How thick the housing is, where the two sticks stand, and the height of the floor below them.
const THICK: f64 = 24.0;
const STICKS: [(f64, f64); 2] = [(-40.0, 9.5), (21.0, 1.0)];
const WELL: f64 = 13.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (grip, middle, below) = (values.number("grip")?, values.number("middle")?, values.number("below")?);

    stage.step("Housing with sharp edges", "One closed free curve, raised by 24 mm.");
    // From the middle of the back to the left and around, so counter-clockwise
    let left = OUTLINE[..6].iter().map(|(x, y)| at(-x, *y));
    let right = OUTLINE[1..].iter().rev().map(|(x, y)| at(*x, *y));
    let points: Vec<Vec3> = left.chain(right).collect();
    let spline = Spline::through_with(&points, true, &vec![None; points.len()])?;
    let (start, end) = spline.domain();
    let outline = border([Segment { curve: Curve::Spline(Arc::new(spline)), start, end }]);
    let sharp = raise(&mut stage.shapes, &level(0.0), &[outline], THICK)?;
    stage.before("Housing with sharp edges", sharp.clone())?;

    stage.step(
        "Upper and lower edge",
        format!(
            "The upper radius is {middle} mm in the middle of both long sides and {grip} mm at the ends of the grips. The \
             lower one is {below} mm everywhere."
        ),
    );
    let faces = topology(&stage.shapes, &sharp)?;
    let places =
        vec![(0.0, middle), (0.1, middle), (0.33, grip), (0.5, middle), (0.67, grip), (0.9, middle), (1.0, middle)];
    let upper = edges(&faces, |p| same(p.z, THICK));
    let upper = Rounding { edges: upper, radius: Radius::Along(places), smooth: false };
    let lower = Rounding { edges: edges(&faces, |p| same(p.z, 0.0)), radius: Radius::Constant(below), smooth: false };
    let body = fillet(&mut stage.shapes, &sharp, &faces, &[upper, lower], true)?;

    let wells = STICKS.map(|(x, y)| Vec3::new(x, y, WELL));
    let tools = wells.map(|p| rod(&mut stage.shapes, p, p + Vec3::Z * 40.0, 9.5));
    let [one, two] = tools;
    let body = cut(&stage.shapes, &body, &[&one?, &two?])?;
    let rim = |p: Vec3| same(p.z, THICK) && wells.iter().any(|w| (p.x - w.x).hypot(p.y - w.y) < 10.5);
    let body = round(&mut stage.shapes, &body, &[(&rim, 1.5)])?;
    stage.show("Housing", Look::Blue, body)?;

    let small = values.number("button")?;
    stage.step("Sticks and buttons", format!("Turned parts. Their rims are circles, rounded with {small} mm."));
    for (well, name) in wells.iter().zip(["Left stick", "Right stick"]) {
        let neck = rod(&mut stage.shapes, *well, *well + Vec3::Z * 17.0, 3.0)?;
        let cap = rod(&mut stage.shapes, *well + Vec3::Z * 15.0, *well + Vec3::Z * 20.0, 7.5)?;
        let stick = join(&stage.shapes, &[&neck, &cap])?;
        let stick = round(&mut stage.shapes, &stick, &[(&|p| p.z > well.z + 1.0 && p.z != well.z + 15.0, small)])?;
        stage.show(name, Look::Black, stick)?;
    }
    let looks = [Look::Red, Look::Yellow, Look::Green, Look::White];
    for (number, look) in looks.into_iter().enumerate() {
        let angle = TAU / 4.0 * number as f64;
        let place = Vec3::new(40.0 + 6.5 * angle.cos(), 12.0 + 6.5 * angle.sin(), THICK);
        let button = rod(&mut stage.shapes, place, place + Vec3::Z * 3.0, 3.2)?;
        let button = round(&mut stage.shapes, &button, &[(&|p| p.z > THICK, small)])?;
        stage.show(format!("Button {}", number + 1), look, button)?;
    }

    stage
        .step("Cross", "The upper edge runs around twelve corners, and at each of them two roundings meet in a mitre.");
    let (a, b) = (3.2, 10.0);
    let corners =
        [(a, a), (a, b), (-a, b), (-a, a), (-b, a), (-b, -a), (-a, -a), (-a, -b), (a, -b), (a, -a), (b, -a), (b, a)];
    let corners = corners.map(|(x, y)| at(x - 21.0, y));
    let cross = raise(&mut stage.shapes, &level(THICK), &[polygon(&corners)?], 4.0)?;
    let full = measure(&stage.shapes, &cross)?.volume;
    let cross = round(&mut stage.shapes, &cross, &[(&|p| same(p.z, THICK + 4.0), small)])?;
    // At each height the outline has moved inwards; each outer corner more than there are inner ones takes a square off.
    let lost = corner(small).0 * 8.0 * b - 4.0 * (5.0 / 3.0 - PI / 2.0) * small.powi(3);
    stage.proof("Material that the cross loses", full - measure(&stage.shapes, &cross)?.volume, "mm³", lost);
    stage.show("Cross", Look::Black, cross)
}
