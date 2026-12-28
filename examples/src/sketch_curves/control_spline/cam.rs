// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cam and its follower: the two round parts of the cam are exact circle arcs written as NURBS curves.

use super::{draw_curve, net, shifted, thin};
use crate::draw::{at, block, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join, measure,
    sketch::{CurveKind, Drawing, areas, shapes},
    solid::{Extrude, extrude},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "cam",
    name: "Cam with roller follower",
    about: "A cam on a shaft lifts a roller as it turns. Its two round parts are circle arcs written as NURBS curves: \
            points that pull the curve, each with a weight, so that the curve is a circle exactly and not only nearly. \
            The curves go into the sketch as they are, and two straight lines join them.",
    look_at: "On the left is the outline in orange with the points that pull its arcs. The middle point of each piece \
              has a weight below 1. Turn the cam and watch the follower go up and down.",
    variants: &["an exact NURBS curve put into a sketch"],
    settings: &[
        Setting::angle("turn", "Turn of the cam", 40.0, 0.0, 360.0),
        Setting::length("lift", "Lift of the follower", 12.0, 6.0, 14.0),
        Setting::length("nose", "Radius of the nose", 9.0, 6.0, 12.0),
    ],
    build,
};

/// The radius of the round back of the cam, of the roller, and of the shaft.
const BASE: f64 = 24.0;
const ROLLER: f64 = 7.0;
const SHAFT: f64 = 5.0;
/// The cam lies in the upright plane, from y = -9 to y = -1.
const PLANE: Frame = Frame { origin: Vec3::new(0.0, -1.0, 0.0), x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

/// A piece of a circle as a NURBS curve of degree 2: a quarter turn or less takes three points, the middle one where
/// the tangents at both ends meet, with the cosine of half the angle as its weight.
fn nurbs_arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Spline {
    let pieces = ((to - from) / FRAC_PI_2 - 1e-9).ceil().max(1.0);
    let step = (to - from) / pieces;
    let on = |angle: f64, far: f64| centre + at(angle.cos(), angle.sin()) * far;
    let (mut points, mut weights, mut knots) = (vec![on(from, radius)], vec![1.0], vec![0.0; 3]);
    for piece in 0..pieces as u32 {
        let start = from + f64::from(piece) * step;
        points.push(on(start + step / 2.0, radius / (step / 2.0).cos()));
        points.push(on(start + step, radius));
        weights.extend([(step / 2.0).cos(), 1.0]);
        knots.extend([f64::from(piece) + 1.0; 2]);
    }
    knots.push(pieces);
    Spline { degree: 2, knots, points, weights }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, lift, nose) = (values.angle("turn")?, values.number("lift")?, values.number("nose")?);
    // The centre of the nose circle, so far out that it lifts by `lift`; the straight flanks touch both circles.
    let far = BASE - nose + lift;
    let side = ((BASE - nose) / far).acos();
    let centre = at(turn.cos(), turn.sin()) * far;

    stage.step("NURBS arcs", "The back and the nose of the cam, each a circle arc given by points and weights.");
    let back = nurbs_arc(Vec3::ZERO, BASE, turn + side, turn + TAU - side);
    let front = nurbs_arc(centre, nose, turn - side, turn + side);
    // A second way: every place on the curve has the radius of the circle. The one that is farthest off counts.
    for (name, arc, middle, radius) in
        [("Radius of the back arc", &back, Vec3::ZERO, BASE), ("Radius of the nose arc", &front, centre, nose)]
    {
        let end = arc.domain().1;
        let found = (0..=400)
            .map(|i| (arc.point(end * f64::from(i) / 400.0) - middle).length())
            .fold(radius, |worst, now| if (now - radius).abs() > (worst - radius).abs() { now } else { worst });
        stage.proof(name, found, "mm", radius);
    }

    stage.step("Sketch", "The two arcs go into the sketch as they are. Two lines join them, and a circle is the bore.");
    let mut sketch = Drawing::default();
    let mut ends = Vec::new();
    let mut curves = Vec::new();
    for arc in [&back, &front] {
        let (from, to) = arc.domain();
        let curve = Segment { curve: Curve::Spline(Arc::new(arc.clone())), start: from, end: to };
        let (start, end) = (sketch.point(curve.start_point()), sketch.point(curve.end_point()));
        ends.push([start, end]);
        curves.push(curve.clone());
        let kind = CurveKind::Exact { curve, start, end };
        draw_curve(&mut sketch, kind);
    }
    for (from, to) in [(ends[0][1], ends[1][0]), (ends[1][1], ends[0][0])] {
        curves.push(line(sketch.points[from as usize], sketch.points[to as usize])?);
        let kind = CurveKind::Line { start: from, end: to };
        draw_curve(&mut sketch, kind);
    }
    shapes::circle(&mut sketch, Vec3::ZERO, SHAFT)?;
    let area = areas(&sketch)?.into_iter().find(|area| area.borders.len() == 2);
    let area = area.ok_or_else(|| Error::broken("the outline of the cam is not closed"))?;
    // Two sectors of circles and two trapezoids between the radii to the points where a flank touches.
    let straight = (far * far - (BASE - nose).powi(2)).sqrt();
    let outline = BASE * BASE * (PI - side) + nose * nose * side + (BASE + nose) * straight;
    stage.proof("Area of the cam face", area.size, "mm²", outline - PI * SHAFT * SHAFT);

    // The bare outline and its points beside the cam.
    let aside = |p: Vec3| Vec3::new(p.x - 88.0, -5.0, p.y);
    let mut wired = Vec::new();
    let mut rows = Vec::new();
    for curve in &curves {
        let shown = shifted(curve, &aside)?;
        if let Curve::Spline(spline) = &shown.curve {
            rows.push(spline.points.clone());
        }
        wired.push(thin(&mut stage.shapes, &shown, 0.9)?);
    }
    stage.mark("Outline", together(&wired)?)?;
    net(stage, &rows, 0.35, 2.4)?;

    stage.step("Cam", "The face of the sketch is pushed out 8 mm.");
    let step = Extrude { place: PLANE, borders: &area.borders, start: 0.0, end: 8.0, taper: [0.0; 2], solid: true };
    let cam = extrude(&mut stage.shapes, &step)?;
    let volume = 8.0 * (outline - PI * SHAFT * SHAFT);
    stage.proof("Volume of the cam", measure(&stage.shapes, &cam)?.volume, "mm³", volume);
    stage.show("Cam", Look::Brass, cam)?;
    let shaft = rod(&mut stage.shapes, Vec3::Y * -14.0, Vec3::Y * 6.0, SHAFT)?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Follower", "The roller rides on the cam. A fork holds it, and a rod goes up through a guide.");
    let height = lifted(turn, far, side, nose);
    let middle = Vec3::Z * height;
    let pin_of = |stage: &mut Stage, radius: f64| {
        rod(&mut stage.shapes, middle + Vec3::Y * -13.0, middle + Vec3::Y * 3.0, radius)
    };
    let roller = rod(&mut stage.shapes, middle + Vec3::Y * -9.0, middle + Vec3::Y * -1.0, ROLLER)?;
    let bore = pin_of(stage, 2.5)?;
    let roller = cut(&stage.shapes, &roller, &[&bore])?;
    stage.show("Roller", Look::Steel, roller)?;
    let pin = pin_of(stage, 2.5)?;
    let fork = fork(stage, height, &pin)?;
    stage.show("Pin", Look::Black, pin)?;
    stage.show("Fork", Look::Aluminium, fork)?;
    let rod_of = |stage: &mut Stage, radius: f64| {
        let low = Vec3::new(0.0, -5.0, height + 14.0);
        rod(&mut stage.shapes, low, low + Vec3::Z * 36.0, radius)
    };
    let plunger = rod_of(stage, 3.0)?;
    stage.show("Rod", Look::Steel, plunger)?;

    stage.step("Frame", "A back plate with a foot holds the shaft and the guide.");
    // High enough for the highest place of the roller.
    let guide = BASE + ROLLER + lift + 20.0;
    let block_of = block(&mut stage.shapes, Vec3::new(-9.0, -12.0, guide), Vec3::new(9.0, 6.0, guide + 9.0))?;
    let hole = rod(&mut stage.shapes, Vec3::new(0.0, -5.0, guide - 1.0), Vec3::new(0.0, -5.0, guide + 10.0), 3.0)?;
    let guide_block = cut(&stage.shapes, &block_of, &[&hole])?;
    let plate = block(&mut stage.shapes, Vec3::new(-14.0, 6.0, -44.0), Vec3::new(14.0, 10.0, guide + 9.0))?;
    let foot = block(&mut stage.shapes, Vec3::new(-36.0, -16.0, -50.0), Vec3::new(36.0, 14.0, -44.0))?;
    let frame = join(&stage.shapes, &[&plate, &foot, &guide_block])?;
    stage.show("Frame", Look::Blue, frame)?;
    stage.note("Height of the roller above the shaft", height, "mm");
    Ok(())
}

/// How high the middle of the roller stands, straight above the shaft: where its circle just touches the cam. The
/// places that far from the cam are again two circles, both larger by the radius of the roller, and two lines.
fn lifted(turn: f64, far: f64, side: f64, nose: f64) -> f64 {
    // The angle between the nose and straight up.
    let off = ((FRAC_PI_2 - turn + PI).rem_euclid(TAU) - PI).abs();
    let (base, nose) = (BASE + ROLLER, nose + ROLLER);
    let corner = (nose * side.sin()).atan2(far + nose * side.cos());
    if off < corner {
        far * off.cos() + (nose * nose - far * far * off.sin().powi(2)).sqrt()
    } else if off < side {
        base / (side - off).cos()
    } else {
        base
    }
}

/// Two cheeks beside the roller and a bridge above it, with holes for the pin.
fn fork(stage: &mut Stage, height: f64, pin: &Body) -> Result<Body> {
    let mut parts = Vec::new();
    for (near, away) in [(-12.0, -9.0), (-1.0, 2.0)] {
        let low = Vec3::new(-5.0, near, height - 4.0);
        parts.push(block(&mut stage.shapes, low, Vec3::new(5.0, away, height + 11.0))?);
    }
    let low = Vec3::new(-5.0, -12.0, height + 11.0);
    parts.push(block(&mut stage.shapes, low, Vec3::new(5.0, 2.0, height + 14.0))?);
    let fork = join(&stage.shapes, &[&parts[0], &parts[1], &parts[2]])?;
    cut(&stage.shapes, &fork, &[pin])
}
