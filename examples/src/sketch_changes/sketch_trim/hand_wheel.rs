// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hand wheel drawn with whole circles and whole curves, then trimmed to its outline.

use super::{TRIM, curve_at, curves, on_face, outside};
use crate::draw::{at, circle, level, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    sketch::{self, Curve, CurveKind, Drawing, edit::trim, shapes::circle as whole},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "hand_wheel",
    name: "Hand wheel with curved spokes",
    about: "A wheel to turn a valve or a slide by hand. It was drawn with four whole circles and two smooth curves for \
            every spoke, all running through one another. Trimming takes out every piece that is not part of the \
            outline, up to the neighbours on both sides.",
    look_at: "The orange pieces above the wheel are what was trimmed away. Add spokes or bend them: each piece is cut \
              exactly where it meets its neighbours.",
    variants: &[TRIM],
    settings: &[
        Setting::count("spokes", "Spokes", 5, 3, 7),
        Setting::angle("bend", "Bend of the spokes", 22.0, 0.0, 35.0),
        Setting::angle("wide", "Angle that one spoke fills", 20.0, 14.0, 28.0),
        Setting::length("size", "Radius of the wheel", 60.0, 50.0, 70.0),
    ],
    build,
};

/// The radius of the hub and of its bore, the width of the rim, and the thickness.
const HUB: f64 = 17.0;
const BORE: f64 = 6.0;
const RIM: f64 = 10.0;
const THICK: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let spokes = values.count("spokes")?;
    let (bend, wide) = (values.angle("bend")?, values.angle("wide")?);
    let outer = values.number("size")?;
    let inner = outer - RIM;

    stage.step(
        "Draw",
        format!("Circles for the rim, the hub and the bore, and two curves for each of {spokes} spokes."),
    );
    let mut raw = Drawing::default();
    for radius in [outer, inner, HUB, BORE] {
        whole(&mut raw, Vec3::ZERO, radius)?;
    }
    // Both flanks of a spoke are the same curve, one turned against the other around the middle.
    let (from, to) = (HUB - 4.0, inner + 4.0);
    let flank = |turn: f64, part: f64| {
        let radius = from + (to - from) * part;
        let angle = turn + bend * (PI * part).sin();
        at(radius * angle.cos(), radius * angle.sin())
    };
    let turns: Vec<f64> = (0..spokes).map(|k| TAU * f64::from(k) / f64::from(spokes) + PI / 2.0).collect();
    for &turn in &turns {
        for side in [-0.5, 0.5] {
            let points = (0..=6).map(|k| raw.point(flank(turn + side * wide, f64::from(k) / 6.0))).collect();
            let kind = CurveKind::Fitted { points, closed: false, directions: [None, None] };
            raw.curves.push(Curve { kind, construction: false, reference: false });
        }
    }

    stage.step("Trim the spokes", "The ends of every spoke curve inside the hub and inside the rim are trimmed off.");
    let mut drawing = raw.clone();
    for &turn in &turns {
        for side in [-0.5, 0.5] {
            for part in [0.02, 0.98] {
                let near = flank(turn + side * wide, part);
                let curve = curve_at(&drawing, near)?;
                trim(&mut drawing, curve, near)?;
            }
        }
    }
    stage.step("Trim the circles", "Where a spoke joins the hub or the rim, the circle between its two sides goes.");
    for &turn in &turns {
        for (radius, part) in [(HUB, (HUB - from) / (to - from)), (inner, (inner - from) / (to - from))] {
            let angle = turn + bend * (PI * part).sin();
            let near = at(radius * angle.cos(), radius * angle.sin());
            let curve = curve_at(&drawing, near)?;
            trim(&mut drawing, curve, near)?;
        }
    }

    stage.step("Wheel", format!("The outline that is left, {THICK} mm thick."));
    let found = sketch::areas(&drawing)?;
    let face = found.iter().find(|area| area.borders.len() == spokes as usize + 2);
    let face = face.ok_or_else(|| Error::broken("the wheel is not one face with an opening between the spokes"))?;
    let body = raise(&mut stage.shapes, &level(0.0), &face.borders, THICK)?;
    stage.show("Wheel", Look::Aluminium, body)?;
    // A spoke whose flanks are one curve turned by an angle takes that share of the ring, however it is bent.
    let ring = PI * (inner * inner - HUB * HUB);
    let openings = ring * (1.0 - f64::from(spokes) * wide / TAU);
    let expected = PI * (outer * outer - BORE * BORE) - openings;
    stage.proof("Area of the face of the wheel", face.size, "mm²", expected);
    let disc =
        raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, outer), round_hole(Vec3::ZERO, BORE)], THICK)?;
    stage.before("Disc before trimming", disc)?;

    stage.step("Hub and grip", "A collar around the bore and a grip on the rim to turn the wheel with.");
    let collar = [circle(Vec3::ZERO, HUB - 4.0), round_hole(Vec3::ZERO, BORE)];
    let collar = raise(&mut stage.shapes, &level(THICK + 0.05), &collar, 7.0)?;
    stage.show("Collar", Look::Red, collar)?;
    let angle: f64 = turns.first().copied().unwrap_or(0.0) + PI / f64::from(spokes);
    let place = Vec3::new(angle.cos(), angle.sin(), 0.0) * (outer - RIM / 2.0);
    let pin = rod(&mut stage.shapes, place + Vec3::Z * (THICK + 0.05), place + Vec3::Z * (THICK + 8.0), 2.5)?;
    stage.show("Grip pin", Look::Steel, pin)?;
    let grip = rod(&mut stage.shapes, place + Vec3::Z * (THICK + 8.05), place + Vec3::Z * (THICK + 30.0), 5.0)?;
    stage.show("Grip", Look::Black, grip)?;

    let cut_away = outside(&curves(&raw)?, &curves(&drawing)?);
    let marks = on_face(&mut stage.shapes, &level(THICK), 0.05, &cut_away, 0.8)?;
    stage.mark("Pieces trimmed away", marks)
}
