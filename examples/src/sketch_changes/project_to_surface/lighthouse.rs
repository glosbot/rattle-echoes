// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves wrapped around: stripes on a flat sheet of paper go around a tower like a label around a bottle.

use super::sheet::Sheet;
use super::{cord, curves, drawn, onto, smooth};
use crate::draw::{arc, at, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Shapes, Vec3, cut, join,
    solid::{End, cone, sphere},
    surface::Surface,
    topology,
    view::{self, wrap_on},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lighthouse",
    name: "Lighthouse with wrapped stripes",
    about: "A model lighthouse. Its red stripes, the frames of its windows and its door are drawn on a flat sheet, the \
            unrolled wall of the tower. Then the sheet is bent around the cone. The waves on the balcony are a straight \
            strip bent around a cylinder. Nothing is stretched, so every line keeps its length.",
    look_at: "Compare the sheet with the tower: the stripes leave the sheet at one side and come back at the other, and on the \
              tower they simply go on. Change how far they turn, or how many there are.",
    variants: &["wrapped around a cylinder or a cone"],
    settings: &[
        Setting::count("stripes", "Stripes", 3, 1, 4),
        Setting::factor("turns", "Turns of each stripe", 1.0, 0.25, 1.5),
        Setting::length("top", "Radius of the tower at the top", 10.0, 8.0, 12.0),
        Setting::count("waves", "Waves around the balcony", 12, 6, 16),
    ],
    build,
};

/// The radius of the tower at its foot, its height, and the thickness of the stripes.
const FOOT: f64 = 16.0;
const HIGH: f64 = 80.0;
const STRIPE: f64 = 2.4;
/// The balcony.
const BALCONY: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, turns) = (values.count("stripes")?, values.number("turns")?);
    let top = values.number("top")?;

    stage.step("Tower", format!("A cone, 80 mm high, with a radius of 16 mm at the foot and {top} mm at the top."));
    let tower = cone(&mut stage.shapes, up(0.0, FOOT), up(HIGH, top))?;
    stage.before("Tower without stripes", tower.clone())?;
    let long = (HIGH * HIGH + (FOOT - top) * (FOOT - top)).sqrt();
    let sine = (FOOT - top) / long;
    let sheet = Sheet { tip: FOOT / sine, long, sine };

    stage.step("Sheet", "The wall of the tower, unrolled flat, with everything that is drawn on it.");
    let side = |around: f64| line(sheet.place(0.0, around), sheet.place(long, around));
    let turn = PI * sine;
    let ring = |radius: f64, from: f64, to: f64| arc(at(0.0, sheet.tip), radius, from - PI / 2.0, to - PI / 2.0);
    let outline = [ring(sheet.tip, -turn, turn), side(PI)?, ring(sheet.tip - long, turn, -turn), side(-PI)?.reversed()];
    let stand = Frame { origin: Vec3::new(-82.0, 0.0, 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let paper = raise(&mut stage.shapes, &stand, &[border(outline)], -1.0)?;
    stage.show("Sheet", Look::White, paper)?;
    let mut flat = Vec::new();
    let mut whole = Vec::new();
    let mut crossings = Vec::new();
    for number in 0..count {
        let begin = TAU * f64::from(number) / f64::from(count) - PI + 0.6;
        whole.push(sheet.stripe(begin, turns, [0.0, 1.0], 0.0)?);
        let front = (0..3).map(|time| (f64::from(time) * TAU - begin) / (TAU * turns));
        crossings.extend(front.filter(|part| (0.0..=1.0).contains(part)));
        // On the sheet a stripe ends at the border and comes back at the other side.
        let border = |time: f64| ((PI + TAU * time - begin) / (TAU * turns)).clamp(0.0, 1.0);
        for time in 0..3 {
            let part = [if time == 0 { 0.0 } else { border(f64::from(time) - 1.0) }, border(f64::from(time))];
            if part[1] - part[0] > 1e-3 {
                flat.push(sheet.stripe(begin, turns, part, TAU * f64::from(time))?);
            }
        }
    }
    // Windows above the door, each in the middle between two stripes.
    let mut frames = vec![sheet.door()?];
    crossings.extend([0.0, 1.0]);
    crossings.sort_by(f64::total_cmp);
    for pair in crossings.windows(2) {
        let (low, high) = (sheet.high(pair[0]), sheet.high(pair[1]));
        if high - low > 11.0 {
            frames.push(arc(sheet.place((low + high) / 2.0, 0.0), 2.6, 0.0, TAU));
        }
    }
    let ink = drawn(&mut stage.shapes, &stand, &flat, 1.6)?;
    stage.mark("Stripes on the sheet", ink)?;
    let ink = drawn(&mut stage.shapes, &stand, &frames, 0.9)?;
    stage.show("Door and windows on the sheet", Look::Black, ink)?;

    stage.step(
        "Wrap",
        "The sheet touches the tower along its front and is bent around it. Cords lie on the wall where the curves came.",
    );
    let faces = topology(&stage.shapes, &tower)?;
    let wall = round_face(&stage.shapes, &faces)?;
    let slope = Vec3::new(0.0, FOOT - top, HIGH) * (1.0 / long);
    let front = Frame { origin: Vec3::new(0.0, -FOOT, 0.0), x: Vec3::X, y: slope, z: Vec3::X.cross(slope) };
    // Away from the axis, and off the sloping wall.
    let level = |p: Vec3| Vec3::new(p.x, p.y, 0.0) * (1.0 / p.x.hypot(p.y));
    let off = |p: Vec3| level(p) * (HIGH / long) + Vec3::Z * ((FOOT - top) / long);
    let mut stripes = Vec::new();
    let (mut before, mut after) = (0.0, 0.0);
    for curve in &whole {
        let wires =
            wrap_on(&stage.shapes, (&tower, &faces), wall, &onto(&front, std::slice::from_ref(curve))?, &front)?;
        before += curve.length();
        after += wires.iter().map(view::Wire::length).sum::<f64>();
        for piece in curves(&wires) {
            stripes.push(cord(&mut stage.shapes, &piece, STRIPE, off)?);
        }
    }
    stage.proof("All stripes, length on the tower", after, "mm", before);
    let wires = wrap_on(&stage.shapes, (&tower, &faces), wall, &onto(&front, &frames)?, &front)?;
    let brass =
        curves(&wires).iter().map(|curve| cord(&mut stage.shapes, curve, 1.0, off)).collect::<Result<Vec<_>>>()?;
    stage.show("Tower", Look::White, tower)?;
    stage.show("Stripes", Look::Red, together(&stripes)?)?;
    stage.show("Door and windows", Look::Black, together(&brass)?)?;

    stage.step("Balcony", "A wave on a straight strip, as long as the balcony is around, bent around a cylinder.");
    let low = HIGH + 0.05;
    let floor = rod(&mut stage.shapes, Vec3::Z * low, Vec3::Z * (low + 7.0), BALCONY)?;
    let faces = topology(&stage.shapes, &floor)?;
    let wall = round_face(&stage.shapes, &faces)?;
    let place = Frame { origin: Vec3::new(0.0, -BALCONY, low + 3.5), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let waves = values.count("waves")?;
    let steps = waves * 8;
    // Many waves are lower, so that no bend is tighter than 1 mm and the cord can follow it.
    let tall = (BALCONY / f64::from(waves)).powi(2).min(2.2);
    let along = |step: u32| f64::from(step) / f64::from(steps);
    let wave = |step: u32| at((along(step) - 0.5) * TAU * BALCONY, tall * (along(step) * f64::from(waves) * TAU).cos());
    let wave = smooth(&(0..=steps).map(wave).collect::<Vec<_>>())?;
    let wires = wrap_on(&stage.shapes, (&floor, &faces), wall, &onto(&place, std::slice::from_ref(&wave))?, &place)?;
    stage.proof("Wave, length on the balcony", wires.iter().map(view::Wire::length).sum(), "mm", wave.length());
    let cords =
        curves(&wires).iter().map(|curve| cord(&mut stage.shapes, curve, 1.0, level)).collect::<Result<Vec<_>>>()?;
    stage.show("Balcony", Look::Grey, floor)?;
    stage.show("Wave", Look::Yellow, together(&cords)?)?;

    stage.step("Lamp and rock", "A clear lamp room with a red roof, and the rock on which the tower stands.");
    let shapes = &mut stage.shapes;
    let glass = rod(shapes, Vec3::Z * (low + 7.05), Vec3::Z * (low + 19.0), 8.0)?;
    let light = sphere(shapes, Vec3::Z * (low + 13.0), 4.0)?;
    let glass = cut(shapes, &glass, &[&light])?;
    let roof = cone(shapes, up(low + 19.05, 10.5), up(low + 28.0, 0.8))?;
    let ball = sphere(shapes, Vec3::Z * (low + 29.0), 1.8)?;
    let roof = join(shapes, &[&roof, &ball])?;
    let rock = cone(shapes, up(-12.0, 32.0), up(-0.05, 22.0))?;
    stage.show("Lamp room", Look::Clear, glass)?;
    stage.show("Lamp", Look::Yellow, light)?;
    stage.show("Roof", Look::Red, roof)?;
    stage.show("Rock", Look::Grey, rock)
}

/// One end of a cone around the axis of the tower.
fn up(z: f64, radius: f64) -> End {
    End { centre: Vec3::Z * z, radius }
}

/// The number of the round face.
fn round_face(shapes: &Shapes, faces: &echoes_kernel::Topology) -> Result<u32> {
    let is_round =
        |face: &echoes_kernel::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let found = faces.faces.iter().position(is_round).ok_or_else(|| Error::broken("a tower without a wall"))?;
    Ok(found as u32)
}
