// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small cooling fan whose blades are flat plates, made narrower towards the tip and then twisted.

use crate::draw::{at, circle, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    deform::{Between, taper, twist},
    join, measure, moved, turn,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "fan",
    name: "Cooling fan with twisted blades",
    about: "Each blade begins as a flat plate. A taper makes it narrower towards the tip, and a twist turns its \
            cross-sections more and more from the hub outwards, because the tip moves faster through the air than the root.",
    look_at: "The blade lies beside the fan in three stages: flat, tapered and twisted. Change the twist, the taper and \
              the number of blades.",
    variants: &["taper", "twist"],
    settings: &[
        Setting::angle("twist", "Twist from root to tip", 35.0, 15.0, 55.0),
        Setting::factor("taper", "Width of the tip beside the root", 0.65, 0.45, 1.0),
        Setting::count("blades", "Blades", 7, 5, 9),
        Setting::angle("pitch", "Angle of the blade at the root", 40.0, 30.0, 50.0),
    ],
    build,
};

/// Radius of the hub, of the tips, the width of a blade at its root and its thickness.
const HUB: f64 = 17.0;
const TIP: f64 = 55.0;
const CHORD: f64 = 22.0;
const THICK: f64 = 1.6;
const WITHIN: f64 = 2e-3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, factor) = (values.angle("twist")?, values.number("taper")?);
    let (blades, pitch) = (values.count("blades")?, values.angle("pitch")?);
    let along = Between { frame: Frame::WORLD, from: HUB, to: TIP };

    stage.step("Flat blade", format!("A plate {CHORD} mm wide and {THICK} mm thick that stands up from the axis."));
    // Thickness along x, width along y, length along z.
    let flat = {
        let place = Frame { origin: Vec3::X * (-THICK / 2.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let outline = rounded_rectangle(at(-CHORD / 2.0, HUB - 4.0), at(CHORD / 2.0, TIP), 5.0)?;
        raise(&mut stage.shapes, &place, &[outline], THICK)?
    };
    stage.step("Taper", format!("Between the hub and the tip the width goes down to {factor} of itself."));
    let narrow = taper(&mut stage.shapes, &flat, &along, [1.0, factor], WITHIN)?.body;
    stage.step(
        "Twist",
        format!("The cross-sections turn by {:.0} degrees from the hub to the tip.", angle.to_degrees()),
    );
    let blade = twist(&mut stage.shapes, &narrow, &along, angle, WITHIN)?.body;
    let (tapered, twisted) = (measure(&stage.shapes, &narrow)?.volume, measure(&stage.shapes, &blade)?.volume);
    stage.proof("A twist keeps the volume", twisted, "mm³", tapered);

    stage.step("Around the hub", format!("The blade is set at its angle and copied {blades} times around the hub."));
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    // Set at the pitch about its own length, then laid from the upright axis to the side.
    let set = turn(&up, -pitch)?.then(&turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, FRAC_PI_2)?);
    let one = moved(&mut stage.shapes, &blade, &set)?;
    let height = 20.0;
    let hub = rod(&mut stage.shapes, Vec3::Z * -(height / 2.0), Vec3::Z * (height / 2.0), HUB)?;
    let one = cut(&stage.shapes, &one, &[&hub])?;
    let cap = rod(&mut stage.shapes, Vec3::Z * (height / 2.0 - 0.5), Vec3::Z * (height / 2.0 + 2.0), 8.0)?;
    let mut all = Vec::new();
    for k in 0..blades {
        let spin = turn(&up, TAU * f64::from(k) / f64::from(blades))?;
        all.push(moved(&mut stage.shapes, &one, &spin)?);
    }
    stage.show("Hub", Look::Black, hub)?;
    stage.show("Cap", Look::Red, cap)?;
    stage.show("Blades", Look::Grey, together(&all)?)?;

    stage.step("Housing", "A square frame with four screw holes, and struts that hold the motor from below.");
    let frame = housing(&mut stage.shapes)?;
    stage.show("Housing", Look::Black, frame)?;

    // The three stages of one blade, standing in a row to the side.
    for (k, (name, body, look)) in [
        ("Blade: flat", &flat, Look::Aluminium),
        ("Blade: tapered", &narrow, Look::Yellow),
        ("Blade: twisted", &blade, Look::Blue),
    ]
    .into_iter()
    .enumerate()
    {
        let aside = Matrix { origin: Vec3::new(TIP + 35.0 + 32.0 * k as f64, 0.0, -HUB - 8.0), ..Matrix::IDENTITY };
        // Turned so that one looks at the flat side, a little from one edge.
        let place = turn(&up, -FRAC_PI_2 * 0.6)?.then(&aside);
        let copy = moved(&mut stage.shapes, body, &place)?;
        stage.show(name, look, copy)?;
    }
    Ok(())
}

fn housing(shapes: &mut Shapes) -> Result<Body> {
    let half = TIP + 8.0;
    let mut borders =
        vec![rounded_rectangle(at(-half, -half), at(half, half), 10.0)?, round_hole(at(0.0, 0.0), TIP + 2.0)];
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        borders.push(round_hole(at(x * (half - 8.0), y * (half - 8.0)), 3.0));
    }
    let frame = raise(shapes, &level(-16.0), &borders, 14.0)?;
    let motor = raise(shapes, &level(-16.0), &[circle(at(0.0, 0.0), HUB)], 4.5)?;
    let mut struts = Vec::new();
    for k in 0..4 {
        let (sin, cos) = (TAU * (f64::from(k) + 0.5) / 4.0).sin_cos();
        let out = Vec3::new(cos, sin, 0.0);
        let low = Vec3::Z * -14.0;
        struts.push(rod(shapes, out * (HUB - 3.0) + low, out * (TIP + 4.0) + low, 1.8)?);
    }
    let mut parts = vec![&motor];
    parts.extend(struts.iter());
    let inner = join(shapes, &parts)?;
    join(shapes, &[&frame, &inner])
}
