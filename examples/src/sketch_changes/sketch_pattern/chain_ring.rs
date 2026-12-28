// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A chain ring of a bicycle: one tooth, one window and one bolt hole are drawn and repeated around the middle.

use super::{AROUND, dashes, largest, on_face, pieces, upright};
use crate::draw::{at, circle, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    curve::Segment,
    sketch::{Curve, CurveKind, Drawing, edit::pattern_around, solver::Entity},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "chain_ring",
    name: "Chain ring with crank and pedal",
    about: "The front sprocket of a bicycle. Only one tooth, one window and one screw hole were drawn and repeated \
            around the middle. The first draft had flat teeth and small windows; then only the drawn originals were \
            changed, and every copy around the ring followed.",
    look_at: "The orange lines are the first draft all around the ring. The yellow curves are the only ones that were \
              changed. Make the teeth higher or the windows larger.",
    variants: &[AROUND],
    settings: &[
        Setting::count("teeth", "Teeth", 24, 18, 32),
        Setting::length("tooth", "Height of a tooth", 7.0, 4.0, 8.0),
        Setting::count("windows", "Windows and screw holes", 5, 3, 6),
        Setting::length("window", "Width of a window", 9.0, 5.0, 12.0),
    ],
    build,
};

/// The radius at the bottom of the teeth, the bore, the screw circle and the thickness.
const ROOT: f64 = 48.0;
const BORE: f64 = 10.0;
const SCREWS: f64 = 17.0;
const THICK: f64 = 4.0;

fn polar(radius: f64, angle: f64) -> Vec3 {
    at(radius * angle.cos(), radius * angle.sin())
}

/// The places of the drawn tooth, over its share of the circle: from one valley to the next.
fn tooth(teeth: u32, height: f64) -> [Vec3; 7] {
    let half = PI / f64::from(teeth);
    let place = |share: f64, up: f64| polar(ROOT + up * height, PI / 2.0 + share * half);
    [
        place(1.0, 0.0),
        place(0.66, 0.12),
        place(0.42, 0.72),
        place(0.0, 1.0),
        place(-0.42, 0.72),
        place(-0.66, 0.12),
        place(-1.0, 0.0),
    ]
}

/// The places of the drawn window: a shape that gets wider towards the rim.
fn window(windows: u32, wide: f64) -> [Vec3; 6] {
    let turn = PI / 2.0 + PI / f64::from(windows);
    let side = wide / 30.0;
    [
        polar(24.0, turn - 0.5 * side),
        polar(31.0, turn - 0.8 * side),
        polar(40.0, turn - side),
        polar(41.0, turn + side),
        polar(33.0, turn + 0.8 * side),
        polar(24.0, turn + 0.5 * side),
    ]
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (teeth, height) = (values.count("teeth")?, values.number("tooth")?);
    let (windows, wide) = (values.count("windows")?, values.number("window")?);

    stage.step("Draw", "One tooth from valley to valley, one window, one screw hole and the bore.");
    let mut drawing = Drawing::default();
    let middle = drawing.point(Vec3::ZERO);
    let tooth_points: Vec<u32> = tooth(teeth, 2.0).iter().map(|&p| drawing.point(p)).collect();
    let window_points: Vec<u32> = window(windows, 4.0).iter().map(|&p| drawing.point(p)).collect();
    let half = PI / f64::from(teeth);
    // The tooth runs level with the circle in both valleys, so that neighbours go on smoothly.
    let along = |angle: f64| Some(at(angle.sin(), -angle.cos()));
    let flank = CurveKind::Fitted {
        points: tooth_points.clone(),
        closed: false,
        directions: [along(PI / 2.0 + half), along(PI / 2.0 - half)],
    };
    let opening = CurveKind::Fitted { points: window_points.clone(), closed: true, directions: [None, None] };
    let screw_at = drawing.point(polar(SCREWS, PI / 2.0));
    let screw = CurveKind::Circle { centre: screw_at, radius: 2.0 };
    let bore = CurveKind::Circle { centre: middle, radius: BORE };
    for kind in [flank, opening, screw, bore] {
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }

    stage.step("Repeat around", format!("The tooth {teeth} times, window and screw hole {windows} times, linked."));
    let ring = pattern_around(&mut drawing, &[Entity::Curve(0)], middle, teeth, TAU, false, &[])?;
    let parts = pattern_around(&mut drawing, &[Entity::Curve(1), Entity::Curve(2)], middle, windows, TAU, false, &[])?;
    let all: Vec<u32> = [0, 1, 2].into_iter().chain(ring.curves()).chain(parts.curves()).collect();
    let draft = pieces(&drawing, &all)?;

    stage.step("Change the originals", "Higher teeth, wider windows and larger holes: only the drawn ones are edited.");
    for (&number, p) in tooth_points.iter().zip(tooth(teeth, height)) {
        drawing.points[number as usize] = p;
    }
    for (&number, p) in window_points.iter().zip(window(windows, wide)) {
        drawing.points[number as usize] = p;
    }
    drawing.curves[2].kind = CurveKind::Circle { centre: screw_at, radius: 3.0 };
    ring.follow(&mut drawing)?;
    parts.follow(&mut drawing)?;

    stage.step("Ring", format!("The closed outline with all openings, {THICK} mm thick."));
    let face = largest(&drawing)?;
    let flat = upright(0.0)?;
    let body = raise(&mut stage.shapes, &flat, &face.borders, THICK)?;
    stage.show("Chain ring", Look::Aluminium, body)?;
    // What the drawn originals enclose, as often as they are there.
    let gear = f64::from(teeth) * sweep(&drawing.segment(0)?);
    let holes = f64::from(windows) * (sweep(&drawing.segment(1)?).abs() + PI * 9.0) + PI * BORE * BORE;
    stage.proof("Area of the ring", face.size, "mm²", gear.abs() - holes);

    stage.step(
        "Crank and pedal",
        "A crank behind the ring with a pedal at its end, and a red cap on the axle in front.",
    );
    let back = upright(-6.05)?;
    let arm = rounded_rectangle(at(-7.0, -86.0), at(7.0, 9.0), 6.5)?;
    let arm = raise(&mut stage.shapes, &back, &[arm], 6.0)?;
    stage.show("Crank", Look::Grey, arm)?;
    let foot = Vec3::new(0.0, 6.1, -78.0);
    let axle = rod(&mut stage.shapes, foot, foot + Vec3::Y * 20.0, 3.5)?;
    stage.show("Pedal axle", Look::Steel, axle)?;
    let pad = raise(
        &mut stage.shapes,
        &upright(-26.2)?,
        &[rounded_rectangle(at(-18.0, -86.0), at(18.0, -70.0), 3.0)?],
        0.1 + 8.0,
    );
    stage.show("Pedal", Look::Black, pad?)?;
    let front = upright(THICK + 0.05)?;
    let cap = raise(&mut stage.shapes, &front, &[circle(Vec3::ZERO, BORE - 1.0)], 3.0)?;
    stage.show("Centre cap", Look::Red, cap)?;

    let old = on_face(&mut stage.shapes, &upright(THICK)?, 0.05, &dashes(&draft, 4.0)?, 0.7)?;
    stage.mark("First draft of every copy", old)?;
    let new = on_face(&mut stage.shapes, &upright(THICK)?, 0.7, &pieces(&drawing, &[0, 1, 2])?, 1.2)?;
    stage.show("The drawn originals after the change", Look::Yellow, new)
}

/// The area that a curve sweeps as seen from the middle; for a closed curve what it encloses.
fn sweep(piece: &Segment) -> f64 {
    const STEPS: u32 = 40_000;
    let at = |k: u32| piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(k) / f64::from(STEPS));
    (0..STEPS).map(|k| at(k).cross(at(k + 1)).z).sum::<f64>() / 2.0
}
