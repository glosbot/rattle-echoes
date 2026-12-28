// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A motor shaft with all its rims bevelled, a key with its keyway, and a nut for the thin end.

use super::bevel;
use crate::draw::{at, block, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, edge::BevelSize, join, measure, moved};
use std::f64::consts::{PI, SQRT_2};

pub(super) const EXAMPLE: Example = Example {
    key: "shaft",
    name: "Motor shaft with key and nut",
    about: "A stepped shaft as it leaves the lathe and the mill. Its outer rims are bevelled so that nobody cuts a \
            hand on them and bearings slide on, the inner corners get a slope that makes them stronger, and the keyway, \
            the key and the nut have their edges broken too.",
    look_at: "The grey shaft behind is the same one before any bevel. Follow the slope around the keyway: two straight \
              edges and two half circles in one go. Change the angle of the lead-in at both ends of the shaft.",
    variants: &[
        "same distance on both sides, straight edge",
        "circle: rim of a pin or hole",
        "distance and angle",
        "chain of edges that go on into each other",
        "two bevels that meet in a mitre",
    ],
    settings: &[
        Setting::length("rim", "Bevel of the outer rims", 0.8, 0.5, 1.0),
        Setting::angle("lead", "Angle of the lead-in at both ends", 30.0, 15.0, 45.0),
        Setting::length("keyway", "Bevel of the keyway", 0.5, 0.5, 1.0),
        Setting::length("nut", "Bevel of the nut's flat edges", 1.0, 0.5, 1.5),
    ],
    build,
};

/// Where each step of the shaft begins and its radius; the last pair is where the shaft ends.
const STEPS: [(f64, f64); 7] =
    [(0.0, 5.0), (14.0, 7.0), (24.0, 12.0), (30.0, 9.0), (62.0, 7.0), (72.0, 5.5), (92.0, 0.0)];
/// Bevel of the inner corners and of the rims of the thick collar, and how long the lead-in is.
const INNER: f64 = 0.8;
const COLLAR: f64 = 1.5;
const LEAD: f64 = 2.0;
/// Height of the flat that the mill makes on the thick step, and the depth of the keyway below it.
const FLAT: f64 = 7.0;
const DEPTH: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rim, lead) = (values.number("rim")?, values.angle("lead")?);
    let (keyway, nut_bevel) = (values.number("keyway")?, values.number("nut")?);

    stage.step("Turned shaft", "Six steps from 10 to 24 mm across, all edges sharp.");
    let shapes = &mut stage.shapes;
    let along = |x: f64| Vec3::new(x, 0.0, 0.0);
    let mut parts = Vec::new();
    for (step, next) in STEPS.iter().zip(&STEPS[1..]) {
        parts.push(rod(shapes, along(step.0), along(next.0), step.1)?);
    }
    let parts: Vec<&Body> = parts.iter().collect();
    let sharp = join(shapes, &parts)?;

    stage.step(
        "Rims and corners",
        format!(
            "{rim} mm at the outer rims, {COLLAR} mm at the collar, {INNER} mm in the inner corners, and {LEAD} mm at \
             {} degrees at both ends.",
            lead.to_degrees().round()
        ),
    );
    let ends = |p: Vec3| p.x < 0.1 || p.x > 91.9;
    // Every other edge is a rim between an end face and a round face.
    let radius = |p: Vec3| (p.y * p.y + p.z * p.z).sqrt();
    let outer = |p: Vec3| !ends(p) && around(p.x).is_some_and(|(_, large)| (radius(p) - large).abs() < 0.1);
    let thick = |p: Vec3| outer(p) && radius(p) > 11.0;
    let thin = |p: Vec3| outer(p) && radius(p) < 11.0;
    let inner = |p: Vec3| !ends(p) && around(p.x).is_some_and(|(small, _)| (radius(p) - small).abs() < 0.1);
    let round_face = |centre: Vec3| STEPS.iter().all(|step| (centre.x - step.0).abs() > 0.1);
    let turned = bevel(
        &mut stage.shapes,
        &sharp,
        &round_face,
        &[
            (&ends, BevelSize::Angle { first: LEAD, angle: lead, flipped: false }),
            (&thin, BevelSize::Equal(rim)),
            (&thick, BevelSize::Equal(COLLAR)),
            (&inner, BevelSize::Equal(INNER)),
        ],
    )?;
    // Each rim loses or gains a ring with a triangle as its cross-section; its middle lies a third of the way in.
    let ring =
        |radius: f64, across: f64, along: f64, inwards: f64| PI * across * along * (radius + inwards * across / 3.0);
    let back = LEAD * lead.tan();
    let mut volume = measure(&stage.shapes, &sharp)?.volume - ring(5.0, back, LEAD, -1.0) - ring(5.5, back, LEAD, -1.0);
    for (x, _) in &STEPS[1..6] {
        let (small, large) = around(*x).unwrap_or_default();
        let size = if large > 11.0 { COLLAR } else { rim };
        volume += ring(small, INNER, INNER, 1.0) - ring(large, size, size, -1.0);
    }
    stage.proof("Volume of the turned shaft", measure(&stage.shapes, &turned)?.volume, "mm³", volume);

    stage.step("Keyway", format!("A flat is milled on the thick step, and a slot with round ends sunk {DEPTH} mm."));
    let shapes = &mut stage.shapes;
    let flat = block(shapes, Vec3::new(33.0, -12.0, FLAT), Vec3::new(59.0, 12.0, 20.0))?;
    let slot = rounded_rectangle(at(36.0, -2.5), at(56.0, 2.5), 2.49)?;
    let floor = Frame { origin: Vec3::Z * (FLAT - DEPTH), ..Frame::WORLD };
    let slot = raise(shapes, &floor, &[slot], DEPTH + 2.0)?;
    let milled = cut(shapes, &turned, &[&flat, &slot])?;
    let lip = move |p: Vec3| (p.z - FLAT).abs() < 0.01 && p.y.abs() < 2.6 && p.x > 35.0 && p.x < 57.0;
    let up = |centre: Vec3| (centre.z - FLAT).abs() < 0.01;
    let milled = bevel(shapes, &milled, &up, &[(&lip, BevelSize::Equal(keyway))])?;
    stage.show("Shaft", Look::Steel, milled)?;

    stage.step("Key", "The key fills the slot; here it floats above it. All around its top and bottom it is bevelled.");
    let shapes = &mut stage.shapes;
    let key = rounded_rectangle(at(36.1, -2.4), at(55.9, 2.4), 2.39)?;
    let above = Frame { origin: Vec3::Z * 14.0, ..Frame::WORLD };
    let key = raise(shapes, &above, &[key], 5.0)?;
    let rims = |p: Vec3| (p.z - 14.0).abs() < 0.01 || (p.z - 19.0).abs() < 0.01;
    let flats = |centre: Vec3| (centre.z - 14.0).abs() < 0.01 || (centre.z - 19.0).abs() < 0.01;
    let key = bevel(shapes, &key, &flats, &[(&rims, BevelSize::Equal(0.6))])?;
    stage.show("Key", Look::Brass, key)?;

    stage.step(
        "Nut",
        format!(
            "A six-sided nut in front of the thin end: {nut_bevel} mm at its twelve flat edges, which meet in mitres, \
             and a 45 degree countersink at both mouths of the hole."
        ),
    );
    let nut = nut(&mut stage.shapes, nut_bevel)?;
    stage.show("Nut", Look::Brass, nut)?;

    stage.step("Sharp shaft behind", "The shaft as it was before the first bevel, to compare.");
    let away = Matrix { origin: Vec3::new(0.0, 52.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Sharp shaft", Look::Grey, twin)
}

/// The smaller and the larger radius of the two steps that meet at this place along the shaft.
fn around(x: f64) -> Option<(f64, f64)> {
    let next = STEPS.iter().position(|step| (step.0 - x).abs() < 0.1)?;
    let (before, after) = (STEPS[next.checked_sub(1)?].1, STEPS[next].1);
    Some((before.min(after), before.max(after)))
}

/// A nut of 17 mm across the flats and 8 mm thick, with a hole of 10 mm, on the axis of the shaft in front of its end.
fn nut(shapes: &mut Shapes, size: f64) -> Result<Body> {
    const FROM: f64 = -20.0;
    const THICK: f64 = 8.0;
    let (long, half) = (17.0 / 3.0_f64.sqrt(), 8.5);
    let corners: Vec<Vec3> = (0..6)
        .map(|corner| {
            let angle = PI / 3.0 * f64::from(corner);
            at(long * angle.cos(), long * angle.sin())
        })
        .collect();
    let place = Frame { origin: Vec3::X * FROM, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let body = raise(shapes, &place, &[polygon(&corners)?, round_hole(Vec3::ZERO, 5.0)], THICK)?;
    let at_end = |p: Vec3| (p.x - FROM).abs() < 0.01 || (p.x - FROM - THICK).abs() < 0.01;
    let flat_edge = move |p: Vec3| at_end(p) && (p.y * p.y + p.z * p.z).sqrt() > half - 0.1;
    let mouth = move |p: Vec3| at_end(p) && (p.y * p.y + p.z * p.z).sqrt() < 5.1;
    let across = size / SQRT_2;
    let ends = |centre: Vec3| at_end(centre);
    bevel(shapes, &body, &ends, &[(&flat_edge, BevelSize::Equal(across)), (&mouth, BevelSize::Equal(0.8))])
}
