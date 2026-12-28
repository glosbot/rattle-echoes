// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bicycle saddle whose curved top is pushed up or down as a whole.

use super::hull;
use crate::draw::{level, line, raise, rod};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, common,
    curve::{Curve, Segment, Spline},
    face::offset_face,
    join, measure, moved,
    solid::{Extrude, PathCorners, Pipe, PipeSection, extrude, pipe},
    surface::Surface,
    topology,
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "saddle",
    name: "Bicycle saddle with more or less padding",
    about: "The top of a saddle is one free curved face. Pushing it out gives a thicker, softer saddle of the same \
            shape; pushing it in gives a thin racing saddle. The side walls grow or shrink to meet it.",
    look_at: "Behind: the saddle before. In front: after pushing, with an orange line where the top was. Red is the \
              face that was pushed. Set the padding above or below zero and watch the side walls follow the curve.",
    variants: &["free faces"],
    settings: &[
        Setting::length("padding", "Top pushed out by", 9.0, -3.0, 16.0),
        Setting::length("middle", "Height of the dip in the middle", 38.0, 36.0, 44.0),
    ],
    build,
};

/// Where the saddle before stands: behind and to the left.
const BEFORE: Vec3 = Vec3::new(-130.0, 250.0, 0.0);
/// The underside, the nose and the tail circle of the outline seen from above.
const BASE: f64 = 30.0;
const NOSE: (f64, f64) = (16.0, 14.0);
const TAIL: (f64, f64) = (196.0, 72.0);

/// The curve of the top seen from the side: level at the nose, dipping, rising to the tail. x runs along the bike.
fn profile(middle: f64) -> Curve {
    let heights = [58.0, 58.0, middle - 8.0, middle - 20.0, 60.0, 68.0, 68.0];
    let points = (0..7).zip(heights).map(|(i, z)| Vec3::new(-30.0 + 56.0 * f64::from(i), z, 0.0)).collect();
    // One piece of degree 6: the offset of a curve in several pieces bends too sharply at the joints.
    let knots = [[0.0; 7], [1.0; 7]].concat();
    Curve::Spline(Arc::new(Spline { degree: 6, knots, points, weights: Vec::new() }))
}

/// Half the width of the saddle at this place, from the two circles and the lines that touch both.
fn half_width(x: f64) -> f64 {
    let ((a, r), (b, s)) = (NOSE, TAIL);
    let cos = (r - s) / (b - a);
    let sin = (1.0 - cos * cos).sqrt();
    let (from, to) = (a + r * cos, b + s * cos);
    if x < from {
        (r * r - (x - a) * (x - a)).max(0.0).sqrt()
    } else if x > to {
        (s * s - (x - b) * (x - b)).max(0.0).sqrt()
    } else {
        r * sin + (s - r) * sin * (x - from) / (to - from)
    }
}

/// The height of the curve after it is pushed by `by` along its normal, at a place x. The curve runs from left to right.
fn height(curve: &Curve, by: f64, x: f64) -> f64 {
    let pushed = |t: f64| {
        let [point, along, _] = curve.derivatives(t);
        let along = along.unit().unwrap_or(Vec3::X);
        point + Vec3::new(-along.y, along.x, 0.0) * by
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let half = (low + high) / 2.0;
        if pushed(half).x < x { low = half } else { high = half }
    }
    pushed(low).y
}

/// The volume under the pushed curve, within the outline: 2 × half width × height above the underside, summed along x.
fn volume(curve: &Curve, by: f64) -> f64 {
    let ((a, r), (b, s)) = (NOSE, TAIL);
    let cos = (r - s) / (b - a);
    let edge = cos.acos();
    // Simpson's rule, on the two circles by their angle so that the width has no steep end
    let sum = |from: f64, to: f64, value: &dyn Fn(f64) -> f64| {
        let n = 400;
        let step = (to - from) / f64::from(n);
        let part = |i: u32| {
            let weight = if i == 0 || i == n {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * value(from + step * f64::from(i))
        };
        (0..=n).map(part).sum::<f64>() * step / 3.0
    };
    let at = |x: f64| height(curve, by, x) - BASE;
    let nose = sum(edge, PI, &|angle| 2.0 * r * r * angle.sin() * angle.sin() * at(a + r * angle.cos()));
    let flank = sum(a + r * cos, b + s * cos, &|x| 2.0 * half_width(x) * at(x));
    let tail = sum(0.0, edge, &|angle| 2.0 * s * s * angle.sin() * angle.sin() * at(b + s * angle.cos()));
    nose + flank + tail
}

fn saddle(shapes: &mut Shapes, curve: &Curve) -> Result<Body> {
    let (start, end) = (curve.point(0.0), curve.point(1.0));
    let (low_left, low_right) = (Vec3::new(start.x, 0.0, 0.0), Vec3::new(end.x, 0.0, 0.0));
    let border = vec![
        (0, line(low_left, low_right)?),
        (1, line(low_right, end)?),
        (2, Segment { curve: curve.clone(), start: 1.0, end: 0.0 }),
        (3, line(start, low_left)?),
    ];
    let side = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let slab = Extrude { place: side, borders: &[border], start: -90.0, end: 90.0, taper: [0.0; 2], solid: true };
    let slab = extrude(shapes, &slab)?;
    let outline = hull(NOSE.0, NOSE.1, TAIL.0, TAIL.1)?;
    let prism = raise(shapes, &level(BASE), &[outline], 100.0)?;
    common(shapes, &[&slab, &prism])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (padding, middle) = (values.number("padding")?, values.number("middle")?);
    let curve = profile(middle);

    stage.step("Saddle shell", "The side view under one smooth curve, cut to the outline seen from above.");
    let old = saddle(&mut stage.shapes, &curve)?;
    let own = topology(&stage.shapes, &old)?;
    let top = chosen(&stage.shapes, &own, |face| matches!(face.surface, Surface::Spline(_)))?;

    stage.step("Push the top", format!("The curved top goes out by {padding} mm; below zero it goes in."));
    let new = offset_face(&mut stage.shapes, &old, &own, &[(top[0], padding)])?;

    stage.step("Show both", "The saddle before stands behind; on the new one a line marks the old top.");
    paint(stage, "before", &old, BEFORE)?;
    paint(stage, "after", &new, Vec3::ZERO)?;
    let dots: Vec<Vec3> = (0..=60)
        .map(|i| {
            let x = 4.0 + f64::from(i) * 4.4;
            Vec3::new(x, -half_width(x) - 0.6, height(&curve, 0.0, x))
        })
        .collect();
    // One smooth curve that is pulled by these places; it stays within a hair of the old top.
    let mut knots = vec![0.0; 3];
    knots.extend((0..=57).map(f64::from));
    knots.extend([57.0; 3]);
    let smooth = Curve::Spline(Arc::new(Spline { degree: 3, knots, points: dots, weights: Vec::new() }));
    let way = [Segment { curve: smooth, start: 0.0, end: 57.0 }];
    let wire =
        Pipe { path: &way, section: PipeSection::Round, size: 2.4, wall: None, corners: PathCorners::Cut, part: 1.0 };
    let wire = pipe(&mut stage.shapes, &wire)?;
    stage.mark("Old top", wire)?;
    for (name, by) in [("before", BEFORE), ("after", Vec3::ZERO)] {
        undercarriage(stage, name, by)?;
    }

    let is = measure(&stage.shapes, &new)?.volume;
    stage.proof("Volume after pushing, against the area under the offset curve", is, "mm³", volume(&curve, padding));
    stage.note("Volume added by pushing", is - measure(&stage.shapes, &old)?.volume, "mm³");
    Ok(())
}

/// A saddle as painted faces: the pushed top red, the walls and the underside black.
fn paint(stage: &mut Stage, name: &str, body: &Body, by: Vec3) -> Result<()> {
    let own = topology(&stage.shapes, body)?;
    let top = chosen(&stage.shapes, &own, |face| matches!(face.surface, Surface::Spline(_)))?;
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !top.contains(face)).collect();
    let shift = Matrix { origin: by, ..Matrix::IDENTITY };
    for (faces, what, look) in [(&top, "top", Look::Red), (&rest, "sides", Look::Black)] {
        let sheet = only(body, &own, faces)?;
        let sheet = moved(&mut stage.shapes, &sheet, &shift)?;
        stage.show(format!("Saddle {name}: {what}"), look, sheet)?;
    }
    Ok(())
}

/// Two rails, the clamp and the seat post.
fn undercarriage(stage: &mut Stage, name: &str, by: Vec3) -> Result<()> {
    let mut parts = Vec::new();
    for side in [-1.0, 1.0] {
        let at = |x: f64, y: f64, z: f64| Vec3::new(x, side * y, z) + by;
        let points =
            [at(34.0, 7.0, BASE - 1.0), at(70.0, 20.0, 9.0), at(185.0, 24.0, 9.0), at(228.0, 42.0, BASE - 1.0)];
        let way = points.windows(2).map(|pair| line(pair[0], pair[1])).collect::<Result<Vec<_>>>()?;
        let rail = Pipe {
            path: &way,
            section: PipeSection::Round,
            size: 7.0,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        parts.push(pipe(&mut stage.shapes, &rail)?);
    }
    let rails = crate::draw::together(&parts)?;
    stage.show(format!("Rails {name}"), Look::Steel, rails)?;
    let post = Vec3::new(128.0, 0.0, -55.0) + by;
    let tube = rod(&mut stage.shapes, post, post + Vec3::Z * 62.0, 13.0)?;
    let clamp = crate::draw::block(
        &mut stage.shapes,
        post + Vec3::new(-17.0, -30.0, 58.0),
        post + Vec3::new(17.0, 30.0, 69.0),
    )?;
    let clamp = join(&stage.shapes, &[&tube, &clamp])?;
    stage.show(format!("Seat post {name}"), Look::Black, clamp)
}
