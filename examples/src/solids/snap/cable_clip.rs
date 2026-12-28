// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clip for cables: every cable sits between two hooks that face each other, on a little saddle.

use crate::draw::{arrow, at, block, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut, join, measure,
    plastic::{Beam, Hook, snap_hook},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "cable_clip",
    name: "Desk clip for cables",
    about: "A strip that is screwed to a desk and keeps cables in order. Each cable is pressed down between two hooks. \
            Their catches bend aside, spring back and hold it. The arms are half as thick at the end as at the root, \
            which lets them bend farther. The notes give their strain.",
    look_at: "Look from the front at the two catches over each cable. The cable on the right is on its way in. Make the \
              arm thicker or the catch larger and watch the strain grow.",
    variants: &["hook with its bending strain"],
    settings: &[
        Setting::length("cable", "Diameter of the cables", 6.5, 5.0, 9.0),
        Setting::count("cables", "Number of cables", 3, 2, 5),
        Setting::length("thick", "Thickness of an arm at its root", 2.0, 1.4, 2.4),
        Setting::length("undercut", "How far a catch stands out", 1.0, 0.6, 1.4),
    ],
    build,
};

/// The thickness of the strip, the height of the saddle, the width of an arm and the depth of the strip.
const BASE: f64 = 3.0;
const SADDLE: f64 = 3.5;
const WIDE: f64 = 10.0;
const DEEP: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cable, count) = (values.number("cable")?, values.count("cables")?);
    let (thick, undercut) = (values.number("thick")?, values.number("undercut")?);
    // The catch holds just above the cable.
    let length = SADDLE + cable + 0.3;
    let hook = Hook {
        beam: Beam { length, thickness: [thick, thick / 2.0], width: [WIDE; 2] },
        undercut,
        hold: FRAC_PI_2,
        lead: 40f64.to_radians(),
        land: 0.4,
        tip: 0.6,
        foot: 0.8,
    };
    // From one cable to the next, and the strip with room for a screw at each end.
    let pitch = cable + 2.0 * thick + 6.0;
    let first = -pitch * f64::from(count - 1) / 2.0;
    let half = -first + pitch / 2.0 + 10.0;

    stage.step("Strip", format!("A strip of {BASE} mm with a hole for a screw at each end."));
    let outline = rounded_rectangle(at(-half, -DEEP / 2.0), at(half, DEEP / 2.0), 5.0)?;
    let holes = [outline, round_hole(at(5.0 - half, 0.0), 2.2), round_hole(at(half - 5.0, 0.0), 2.2)];
    let strip = raise(&mut stage.shapes, &level(0.0), &holes, BASE)?;
    stage.before("Strip without hooks", strip.clone())?;

    stage.step("Saddles and hooks", format!("For each cable a saddle of {SADDLE} mm and two hooks of {length:.1} mm."));
    let mut pieces = vec![strip];
    let mut hooks = Vec::new();
    for number in 0..count {
        let middle = first + pitch * f64::from(number);
        let inner = cable / 2.0 + 0.2;
        let (low, high) = (Vec3::new(middle - inner, -WIDE / 2.0, BASE), Vec3::new(middle + inner, WIDE / 2.0, 0.0));
        let pad = block(&mut stage.shapes, low, high + Vec3::Z * (BASE + SADDLE + 0.25 * cable))?;
        let height = BASE + SADDLE + cable / 2.0;
        let groove = rod(
            &mut stage.shapes,
            Vec3::new(middle, -WIDE, height),
            Vec3::new(middle, WIDE, height),
            cable / 2.0 + 0.2,
        )?;
        pieces.push(cut(&stage.shapes, &pad, &[&groove])?);
        for side in [-1.0, 1.0] {
            let x = Vec3::X * -side;
            let origin = Vec3::new(middle + side * inner, 0.0, BASE);
            let place = Frame { origin, x, y: Vec3::Z.cross(x), z: Vec3::Z };
            let one = snap_hook(&mut stage.shapes, &place, &hook)?;
            hooks.push(one.clone());
            pieces.push(one);
        }
    }
    stage.tool("The hooks alone", together(&hooks)?)?;
    let volume = measure(&stage.shapes, &hooks[0])?.volume;
    stage.note("Volume of one hook", volume, "mm³");
    let clip = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    stage.show("Clip", Look::Grey, clip)?;

    stage.step("Strain", "Half as thick at the end, the arm bends 9 % farther than an even one with the same strain.");
    let strain = hook.beam.strain(undercut)?;
    // For half the thickness at the end the way of the end is 16 (ln 2 - 5/8) strain length² / thickness.
    let way = 16.0 * (2f64.ln() - 0.625);
    stage.proof("Strain at the root", 100.0 * strain, "", 100.0 * undercut * thick / (way * length * length));
    stage.note("Force to press one cable in, in newtons", 2.0 * hook.push(2200.0, 0.3)?, "");
    stage.note("Way of the catch with 2 % strain", hook.beam.deflection(0.02)?, "mm");

    stage.step("Cables", "Each rests in its saddle below the catches. The last one is still coming down.");
    let looks = [Look::Red, Look::Blue, Look::Yellow, Look::Green, Look::Black];
    for number in 0..count {
        let x = first + pitch * f64::from(number);
        let coming = number + 1 == count;
        let height = BASE + SADDLE + cable / 2.0 + if coming { cable + 8.0 } else { 0.0 };
        let (from, to) = (Vec3::new(x, -24.0, height), Vec3::new(x, 24.0, height));
        let one = rod(&mut stage.shapes, from, to, cable / 2.0)?;
        stage.show(format!("Cable {}", number + 1), looks[number as usize], one)?;
        if coming {
            let tip = Vec3::new(x, -24.0, height + cable / 2.0 + 11.0);
            let way = arrow(&mut stage.shapes, tip, tip - Vec3::Z * 9.0, 1.2)?;
            stage.mark("Way of the last cable", way)?;
        }
    }
    Ok(())
}
