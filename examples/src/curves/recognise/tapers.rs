// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three tool tapers in three spindle noses: only one of them seats with its whole wall.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, cut,
    solid::{End, cone},
    surface::Surface,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "tapers",
    name: "Tool tapers in their spindles",
    about: "A tool sits well only if the cone of its taper is the cone of the bore. The bore is described from the face \
            of the spindle downwards, the taper from its small end upwards, past the other side of the tip. The same \
            surface is found all the same; a taper with another angle or not pushed home is another one.",
    look_at: "Each spindle is cut open. The green taper lies on the wall of its bore all the way, the red ones do not. \
              Set the angle error and the gap to 0 and they turn green. More than 0.000001 mm counts.",
    variants: &["two descriptions of one surface"],
    settings: &[
        Setting::angle("error", "Angle error of the middle taper", 3.0, 0.0, 4.0),
        Setting::length("lift", "Right taper pulled out by", 9.0, 0.0, 14.0),
    ],
    build,
};

/// The bore: radius at the face, height of the face, depth, and half the angle of a 7:24 taper.
const RADIUS: f64 = 22.0;
const FACE: f64 = 70.0;
const DEPTH: f64 = 56.0;
const HALF: f64 = 0.144_812_498_238_939_2;
/// Where the spindles stand.
const PLACES: [f64; 3] = [-85.0, 0.0, 85.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (error, lift) = (values.angle("error")?, values.number("lift")?);
    let tools = [(HALF, 0.0), (HALF + error, 0.0), (HALF, lift)];

    stage.step("Spindle noses", "Three blocks of steel with a conical bore, the front half cut away.");
    let mut bores = Vec::new();
    for (number, x) in PLACES.into_iter().enumerate() {
        let outer = rod(&mut stage.shapes, Vec3::new(x, 0.0, 0.0), Vec3::new(x, 0.0, FACE), 32.0)?;
        let low = End { centre: Vec3::new(x, 0.0, FACE - DEPTH), radius: RADIUS - DEPTH * HALF.tan() };
        let high = End { centre: Vec3::new(x, 0.0, FACE + 2.0), radius: RADIUS + 2.0 * HALF.tan() };
        let bore = cone(&mut stage.shapes, low, high)?;
        let front = block(&mut stage.shapes, Vec3::new(x - 40.0, -40.0, -1.0), Vec3::new(x + 40.0, 0.0, FACE + 1.0))?;
        let spindle = cut(&stage.shapes, &outer, &[&bore, &front])?;
        stage.show(format!("Spindle {}", number + 1), Look::Steel, spindle)?;
        // The wall of the bore: from the face down, narrowing.
        let frame = Frame::new(Vec3::new(x, 0.0, FACE), -Vec3::Z, Vec3::X).ok_or_else(|| Error::argument("no axis"))?;
        bores.push(Surface::Cone { frame, radius: RADIUS, half_angle: -HALF });
    }

    stage.step("Tapers", "Each taper is described from its small end upwards: the other way than its bore.");
    let mut tapers = Vec::new();
    for (x, (half, up)) in PLACES.into_iter().zip(tools) {
        let small = FACE - DEPTH + up;
        let radius = RADIUS - DEPTH * half.tan();
        let frame = Frame { origin: Vec3::new(x, 0.0, small), ..Frame::WORLD };
        tapers.push((Surface::Cone { frame, radius, half_angle: half }, small, radius));
    }

    stage.step("Same cone or not", "Green where the two descriptions are one surface, red where not.");
    let seated: Vec<bool> = bores.iter().zip(&tapers).map(|(bore, (taper, ..))| bore.same(taper).is_some()).collect();
    for (number, (x, (&(half, up), (_, small, radius)))) in
        PLACES.into_iter().zip(tools.iter().zip(&tapers)).enumerate()
    {
        let low = End { centre: Vec3::new(x, 0.0, *small), radius: *radius };
        let high = End { centre: Vec3::new(x, 0.0, FACE + up), radius: *radius + DEPTH * half.tan() };
        let taper = cone(&mut stage.shapes, low, high)?;
        let look = if seated[number] { Look::Green } else { Look::Red };
        stage.show(format!("Taper {}", number + 1), look, taper)?;
        let top = Vec3::new(x, 0.0, FACE + up);
        let collar = rod(&mut stage.shapes, top + Vec3::Z * 0.2, top + Vec3::Z * 9.0, 27.0)?;
        stage.show(format!("Collar {}", number + 1), Look::Aluminium, collar)?;
        let cutter = rod(&mut stage.shapes, top + Vec3::Z * 9.2, top + Vec3::Z * 40.0, 8.0)?;
        stage.show(format!("Cutter {}", number + 1), Look::Brass, cutter)?;
    }

    let fitting = 1 + usize::from(error == 0.0) + usize::from(lift == 0.0);
    stage.proof(
        "Tapers that are the surface of their bore",
        seated.iter().filter(|s| **s).count() as f64,
        "",
        fitting as f64,
    );
    // How far the wall of a taper lies from the wall of its bore, at many places.
    let farthest = |number: usize| {
        let (taper, ..) = &tapers[number];
        let mut most: f64 = 0.0;
        for step in 0..=DEPTH as u32 {
            for turn in 0..12 {
                let p = taper.point(TAU * f64::from(turn) / 12.0, f64::from(step));
                most = most.max(bores[number].nearest(p).distance.abs());
            }
        }
        most
    };
    stage.proof("Left taper off its bore", farthest(0), "mm", 0.0);
    let open = DEPTH * ((HALF + error).tan() - HALF.tan()) * HALF.cos();
    stage.proof("Middle taper off its bore", farthest(1), "mm", open);
    stage.proof("Right taper off its bore", farthest(2), "mm", lift * HALF.sin());
    Ok(())
}
