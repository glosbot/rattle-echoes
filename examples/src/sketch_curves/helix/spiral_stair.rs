// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spiral staircase: the handrail is a tube along a helix on a cylinder, and the steps climb with it.

use crate::draw::{arc, border, circle, level, line, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    curve::Helix,
    measure,
    sketch::Border,
    solid::{PathCorners, Pipe, PipeSection, pipe},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "spiral_stair",
    name: "Spiral staircase, model 1:50",
    about: "A model of a staircase around a column, a fiftieth of its real size. Its handrail is a brass tube \
            bent along a helix: it goes around the column and climbs evenly, with the same height gained on every \
            turn. Each step is turned and lifted by the same share of a turn, so the posts all have the same length.",
    look_at: "The orange line on the left is the bare helix with its axis. Change the winding to climb the other way, or \
              the number of turns to make the stair taller.",
    variants: &["helix on a cylinder: pitch and turns, left and right handed"],
    settings: &[
        Setting::factor("turns", "Turns of the stair", 1.25, 0.75, 2.0),
        Setting::length("pitch", "Height gained in one turn", 54.0, 48.0, 60.0),
        Setting::count("per_turn", "Steps in one turn", 14, 12, 16),
        Setting::choice("hand", "Winding", &["Right hand", "Left hand"]),
    ],
    build,
};

/// The radius of the column, of the steps and of the handrail.
const COLUMN: f64 = 1.8;
const STEPS: f64 = 19.0;
const RAIL: f64 = 18.0;
/// The thickness of the handrail, the thickness of a step and the height of the rail above a step.
const TUBE: f64 = 1.2;
const PLATE: f64 = 0.8;
const HIGH: f64 = 19.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pitch, per_turn) = (values.number("pitch")?, values.count("per_turn")?);
    let count = (values.number("turns")? * f64::from(per_turn)).round().max(1.0) as u32;
    let turns = f64::from(count) / f64::from(per_turn);
    let left = values.choice("hand")? == "Left hand";
    let (step_angle, rise) = (TAU / f64::from(per_turn), pitch / f64::from(per_turn));
    // Where the stair begins: at the front, on the side from which it climbs away from the viewer.
    let first = if left { (-50.0f64).to_radians() } else { (-130.0f64).to_radians() };
    let sign = if left { -1.0 } else { 1.0 };
    let turned = |angle: f64| first + sign * angle;

    stage.step(
        "Helix",
        format!("A helix of {RAIL} mm radius: {turns:.2} turns, {pitch} mm up in each, {HIGH} mm above the steps."),
    );
    let begin = Frame {
        origin: Vec3::Z * (rise / 2.0 + HIGH),
        x: Vec3::new(first.cos(), first.sin(), 0.0),
        y: Vec3::new(-first.sin(), first.cos(), 0.0),
        z: Vec3::Z,
    };
    let mut helix = Helix::cylinder(begin, RAIL, pitch, turns)?;
    if left {
        helix = helix.other_hand();
    }
    let path = helix.segment(1e-5)?;
    let beside = Vec3::X * -50.0;
    let beside_helix = Helix { frame: Frame { origin: begin.origin + beside, ..begin }, ..helix };
    let shown = super::bare(&mut stage.shapes, &beside_helix, 0.6)?;
    let axis = line(beside, beside + Vec3::Z * (begin.origin.z + helix.height()))?;
    let axis = wires(&mut stage.shapes, [&axis], 0.5)?;
    stage.mark("Bare helix", shown)?;
    stage.mark("Axis of the helix", axis)?;

    stage.step("Column and floor", "A round floor slab and a column in its middle.");
    let top = f64::from(count + 1) * rise;
    let floor = raise(&mut stage.shapes, &level(-1.6), &[circle(Vec3::ZERO, STEPS + 3.0)], 1.6)?;
    stage.show("Floor", Look::Grey, floor)?;
    let column = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (top + HIGH + 2.0), COLUMN)?;
    stage.show("Column", Look::Steel, column)?;

    let share = step_angle.to_degrees();
    stage.step("Steps", format!("{count} steps, each turned by {share:.1} degrees and {rise:.0} mm higher."));
    let mut steps = Vec::new();
    for number in 0..count {
        let from = f64::from(number) * step_angle;
        let outline = sector(turned(from), turned(from + step_angle))?;
        let height = f64::from(number + 1) * rise;
        steps.push(raise(&mut stage.shapes, &level(height - PLATE), &[outline], PLATE)?);
    }
    stage.show("Steps", Look::Wood, together(&steps)?)?;
    let end = f64::from(count) * step_angle;
    let landing = sector(turned(end), turned(end + 1.5 * step_angle))?;
    let landing = raise(&mut stage.shapes, &level(top - PLATE), &[landing], PLATE)?;
    stage.show("Landing", Look::Wood, landing)?;

    stage.step("Posts", "One post in the middle of each step, up to just under the helix.");
    let mut posts = Vec::new();
    for number in 0..count {
        let angle = (f64::from(number) + 0.5) * step_angle;
        let place = helix.point(angle);
        let foot = Vec3::new(place.x, place.y, f64::from(number + 1) * rise);
        posts.push(rod(&mut stage.shapes, foot, Vec3::new(place.x, place.y, place.z - TUBE / 2.0 - 0.24), 0.25)?);
    }
    stage.show("Posts", Look::Black, together(&posts)?)?;

    stage.step("Handrail", format!("A round rail of {TUBE} mm follows the helix."));
    let handrail = pipe(
        &mut stage.shapes,
        &Pipe {
            path: std::slice::from_ref(&path),
            section: PipeSection::Round,
            size: TUBE,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        },
    )?;
    // One turn unrolled is a right triangle: the way around and the height gained.
    let length = turns * (TAU * RAIL).hypot(pitch);
    stage.proof("Length of the handrail", helix.length(0.0, helix.end()), "mm", length);
    let section = PI / 4.0 * TUBE * TUBE;
    stage.proof("Volume of the handrail", measure(&stage.shapes, &handrail)?.volume, "mm³", section * length);
    stage.show("Handrail", Look::Brass, handrail)?;
    stage.note("Number of steps", f64::from(count), "");
    stage.note("Height of one step", rise, "mm");
    Ok(())
}

/// One step seen from above: the part of a ring between the column and the outer edge, from one angle to the other.
fn sector(one: f64, other: f64) -> Result<Border> {
    let (from, to) = (one.min(other), one.max(other));
    let at = |radius: f64, angle: f64| Vec3::new(radius * angle.cos(), radius * angle.sin(), 0.0);
    let inner = arc(Vec3::ZERO, COLUMN, to, from);
    Ok(border([
        line(at(COLUMN, from), at(STEPS, from))?,
        arc(Vec3::ZERO, STEPS, from, to),
        line(at(STEPS, to), at(COLUMN, to))?,
        inner,
    ]))
}
