// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A neon sign: more glass tubes run beside the ones that are drawn.

use crate::draw::{at, raise, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "neon_sign",
    name: "Neon sign with a heart",
    about: "A sign with a heart of light over two waves. Only one line is drawn for each half of the heart and one for \
            the wave. Every further tube is the curve beside it, so the tubes keep the same distance through every bend.",
    look_at: "Change the distance between the tubes: the outer heart grows, the inner one shrinks, and both keep the \
              shape of the middle one at an even distance. The thin orange lines on the panel are the drawn curves.",
    variants: &["beside a curve, in a plane and in space"],
    settings: &[
        Setting::length("apart", "From tube to tube", 13.0, 10.0, 15.0),
        Setting::factor("wide", "Width of the heart", 1.0, 0.9, 1.2),
        Setting::length("tube", "Thickness of the tubes", 6.0, 4.0, 7.0),
    ],
    build,
};

/// The right half of the heart, from the notch at the top to the tip, and the wave under it.
const HEART: [(f64, f64); 7] =
    [(0.0, 48.0), (26.0, 80.0), (68.0, 82.0), (95.0, 48.0), (80.0, 4.0), (40.0, -34.0), (0.0, -72.0)];
const WAVE: [(f64, f64); 7] = [
    (-120.0, -117.0),
    (-80.0, -102.0),
    (-40.0, -117.0),
    (0.0, -102.0),
    (40.0, -117.0),
    (80.0, -102.0),
    (120.0, -117.0),
];
/// How far the tubes stand before the panel, and how much wider a cap is than its tube, all around.
const FRONT: f64 = 16.0;
const CAP: f64 = 0.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (apart, wide) = (values.number("apart")?, values.number("wide")?);
    let tube = values.number("tube")?;
    let through = |points: Vec<Vec3>| -> Result<Segment> {
        let spline = Spline::through(&points, None, None).map_err(Error::refused)?;
        let (start, end) = spline.domain();
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    };
    // A drawn curve stands upright before the panel: its y is the height.
    let upright = |piece: &Segment, front: f64| {
        let mut piece = piece.clone();
        if let Curve::Spline(spline) = &mut piece.curve {
            Arc::make_mut(spline).points.iter_mut().for_each(|p| *p = Vec3::new(p.x, -front, p.y));
        }
        piece
    };
    // A tube of a half of the heart is cut off where it would come nearer to the middle than `clear`: `way` is 1
    // for the right half and -1 for the left one. Then the two halves stay a whole tube apart, caps included.
    let clear = tube + CAP + 0.5;
    let trimmed = |piece: &Segment, way: f64| -> Result<Segment> {
        let Curve::Spline(spline) = &piece.curve else { return Err(Error::broken("a tube is a spline")) };
        let long = spline.length(piece.start, piece.end);
        let free = |length: f64| Ok::<_, Error>(way * piece.curve.point(piece.at_length(length)?).x >= clear);
        let (mut from, mut to) = (0.0, long);
        while from < long && !free(from)? {
            from += 0.25;
        }
        while to > from && !free(to)? {
            to -= 0.25;
        }
        Ok(Segment { start: piece.at_length(from)?, end: piece.at_length(to)?, ..piece.clone() })
    };

    stage.step("Panel", "A dark board in a wooden frame.");
    let face = |depth: f64| Frame { origin: Vec3::Y * depth, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outline = rounded_rectangle(at(-145.0, -135.0), at(145.0, 120.0), 22.0)?;
    let body = raise(&mut stage.shapes, &face(6.0), &[outline], 6.0)?;
    stage.show("Panel", Look::Black, body)?;
    let outline = rounded_rectangle(at(-155.0, -145.0), at(155.0, 130.0), 30.0)?;
    let body = raise(&mut stage.shapes, &face(14.0), &[outline], 8.0)?;
    stage.show("Frame", Look::Wood, body)?;

    stage.step("Drawn curves", "A smooth curve for each half of the heart, mirrored, and one wave.");
    let half = |way: f64| through(HEART.iter().map(|&(x, y)| at(way * wide * x, y)).collect());
    let halves = [half(1.0)?, half(-1.0)?];
    let wave = through(WAVE.iter().map(|&(x, y)| at(x, y)).collect())?;
    let drawn = [&halves[0], &halves[1], &wave].map(|piece| upright(piece, 1.0));
    let body = wires(&mut stage.shapes, &drawn, 2.0)?;
    stage.mark("Drawn curves", body)?;

    stage.step("Tubes", "Beside each half of the heart a tube further in and one further out; two for the wave.");
    let (mut middle, mut inner, mut outer, mut water) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, piece) in halves.iter().enumerate() {
        // The half on the right runs clockwise, so a distance above 0 lies inside; on the left it is the other way.
        let way = if k == 0 { 1.0 } else { -1.0 };
        let inside = piece.offset(Vec3::Z, way * apart, 1e-5)?;
        let outside = piece.offset(Vec3::Z, -way * apart, 1e-5)?;
        // The distance from the drawn curve at 401 places: the smallest and the largest.
        let far = |other: &Segment| {
            let step = (other.end - other.start) / 400.0;
            let places = (0..=400).map(|i| other.curve.point(other.start + step * f64::from(i)));
            places
                .map(|p| (p - piece.curve.point(piece.nearest(p))).length())
                .fold((f64::MAX, 0.0_f64), |(low, high), d| (low.min(d), high.max(d)))
        };
        let side = ["right", "left"][k];
        for (name, other) in [("Inner", &inside), ("Outer", &outside)] {
            let (low, high) = far(other);
            stage.proof(format!("{name} tube, {side}: smallest distance from the drawn curve"), low, "mm", apart);
            stage.proof(format!("{name} tube, {side}: largest distance from the drawn curve"), high, "mm", apart);
        }
        middle.push(trimmed(piece, way)?);
        inner.push(trimmed(&inside, way)?);
        outer.push(trimmed(&outside, way)?);
    }
    for way in [-0.5, 0.5] {
        water.push(wave.offset(Vec3::Z, way * apart, 1e-5)?);
    }
    let groups = [
        ("Heart", Look::Red, &middle),
        ("Inner heart", Look::White, &inner),
        ("Outer heart", Look::Yellow, &outer),
        ("Waves", Look::Blue, &water),
    ];
    let mut ends = Vec::new();
    for (name, look, list) in groups {
        let tubes: Vec<Segment> = list.iter().map(|piece| upright(piece, FRONT)).collect();
        for piece in &tubes {
            ends.extend([piece.start_point(), piece.end_point()]);
        }
        let body = wires(&mut stage.shapes, &tubes, tube)?;
        stage.show(name, look, body)?;
    }

    stage.step("Caps", "At each end the tube goes back into the panel through a black cap.");
    let mut caps = Vec::new();
    for end in ends {
        caps.push(rod(&mut stage.shapes, Vec3::new(end.x, 0.0, end.z), end, tube / 2.0 + CAP)?);
    }
    stage.show("Caps", Look::Grey, together(&caps)?)
}
