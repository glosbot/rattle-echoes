// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cable tray: its slots are cut while the sheet is unfolded and run on across the bends.

use super::beside::Beside;
use crate::draw::{at, rectangle, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec2, Vec3, measure,
    sheet_metal::{Allowance, Fold, FoldLine, Rule, Sheet},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "cable_tray",
    name: "Slotted cable tray",
    about: "A cable tray with inward lips whose sheet is bent along four lines. It is unfolded, the slots and the screw \
            holes are cut into the flat sheet, and folded back the slots lie across the corners without a distorted edge.",
    look_at: "Compare the finished tray with the flat pattern beside it: every slot that crosses a bend line comes out round \
              the corner. Change the length, the walls, the radius or the K factor and both follow.",
    variants: &["bend along a line", "unfold with K factor, fold back", "flat pattern with bend lines"],
    settings: &[
        Setting::length("length", "Length of the tray", 220.0, 160.0, 300.0),
        Setting::length("wall", "Straight height of the walls", 36.0, 28.0, 50.0),
        Setting::length("radius", "Inner radius of the bends", 3.0, 1.0, 5.0),
        Setting::factor("k", "K factor", 0.45, 0.3, 0.5),
    ],
    build,
};

const T: f64 = 1.2;
/// The straight parts of floor and lips, the reach of a slot beyond its bend, and its width.
const FLOOR: f64 = 70.0;
const LIP: f64 = 9.0;
const REACH: f64 = 13.0;
const SLOT: f64 = 9.0;
const PITCH: f64 = 30.0;
const HOLE: f64 = 6.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, wall) = (values.number("length")?, values.number("wall")?);
    let (r, k) = (values.number("radius")?, values.number("k")?);
    let rule = Rule { radius: r, allowance: Allowance::K(k), ..Rule::new(T) };
    let w = rule.width(FRAC_PI_2, r)?;
    let total = FLOOR + 2.0 * (wall + LIP) + 4.0 * w;
    // Across the sheet: lip, wall, floor, wall, lip
    let left = LIP + wall + 2.0 * w;
    let right = left + FLOOR;

    stage.step(
        "Sheet",
        "A flat sheet of 1.2 mm, as long as the tray and as wide as all of its parts and bends together.",
    );
    let place = Frame { origin: Vec3::new(-total / 2.0, 0.0, 0.0), ..Frame::WORLD };
    let mut sheet = Sheet::flat(&rule, &place, &[rectangle(at(0.0, 0.0), at(total, length))?])?;

    stage.step("Four bends", "Walls and then lips are bent up along lines; the floor stands still.");
    // Right wall and lip, then left wall and lip
    for (x, along) in [(right, -1.0), (right + w + wall, -1.0), (left, 1.0), (left - w - wall, 1.0)] {
        let outer = (x - right).abs() > 1e-9 && (x - left).abs() > 1e-9;
        let panel = if !outer {
            0
        } else if along < 0.0 {
            1
        } else {
            sheet.panels().len() - 1
        };
        let fold = Fold {
            panel,
            at: Vec2::new(x, 0.0),
            along: Vec2::new(0.0, along),
            angle: FRAC_PI_2,
            radius: None,
            line: FoldLine::Start,
        };
        sheet = sheet.fold(&fold)?;
    }
    let plain = sheet.body(&mut stage.shapes)?;
    stage.before("Tray without slots", plain)?;

    stage.step(
        "Slots in the flat sheet",
        "Unfolded again, the sheet gets slots across both lines between floor and walls, and four screw holes.",
    );
    let count = ((length - 30.0) / PITCH).floor() as u32;
    let first = (length - f64::from(count - 1) * PITCH) / 2.0;
    let mut cuts = Vec::new();
    for i in 0..count {
        let y = first + f64::from(i) * PITCH;
        for (from, to) in [(left - w - REACH, left + REACH), (right - REACH, right + w + REACH)] {
            cuts.push(rounded_rectangle(at(from, y - SLOT / 2.0), at(to, y + SLOT / 2.0), SLOT / 2.0 - 0.01)?);
        }
    }
    let middle = (left + right) / 2.0;
    for (x, y) in [(-18.0, 12.0), (18.0, 12.0), (-18.0, length - 12.0), (18.0, length - 12.0)] {
        cuts.push(round_hole(at(middle + x, y), HOLE / 2.0));
    }
    let sheet = sheet.cut(&cuts)?;

    stage.step("Folded back", "The same four bends fold the cut sheet into the tray.");
    let tray = sheet.body(&mut stage.shapes)?;
    stage.show("Tray", Look::Aluminium, tray.clone())?;

    let pattern = sheet.flat_pattern()?;
    let rounded = SLOT / 2.0 - 0.01;
    // A slot and what its round ends leave of the corners of a rectangle
    let slot = (2.0 * REACH + w) * SLOT - (4.0 - PI) * rounded * rounded;
    let slots = f64::from(2 * count) * slot;
    let holes = 4.0 * PI * HOLE * HOLE / 4.0;
    stage.proof("Width of the flat pattern", pattern.high.x - pattern.low.x, "mm", total);
    stage.proof("Area of the flat pattern", pattern.area, "mm²", total * length - slots - holes);
    let straight = FLOOR + 2.0 * (wall + LIP);
    let bow = FRAC_PI_2 / 2.0 * ((r + T).powi(2) - r * r);
    // A bend keeps as much of its volume as a slot leaves of its length
    let gone_slot = (slot - w * SLOT) * T + SLOT * bow;
    let volume = length * (T * straight + 4.0 * bow) - f64::from(2 * count) * gone_slot - holes * T;
    stage.proof("Volume of the tray", measure(&stage.shapes, &tray)?.volume, "mm³", volume);

    stage.step("Cables", "Three cables lie in the tray, to show what it is for.");
    for (name, look, x, radius) in [
        ("Power cable", Look::Black, -14.0, 7.0),
        ("Data cable", Look::Blue, 5.0, 4.5),
        ("Signal cable", Look::Red, 19.0, 3.5),
    ] {
        let z = T + radius + 0.05;
        let cable = rod(&mut stage.shapes, Vec3::new(x, -25.0, z), Vec3::new(x, length + 25.0, z), radius)?;
        stage.show(name, look, cable)?;
    }

    stage.step("Flat pattern", "The cut sheet beside the tray with the middle lines of its four bends.");
    let beside = Beside::show(stage, &sheet, Vec3::X * (total / 2.0 + FLOOR / 2.0 + wall + 30.0), "Flat pattern")?;
    let lines: Vec<_> = pattern.lines.iter().flat_map(|line| line.middle.iter().cloned()).collect();
    beside.wires(stage, "Bend lines", Look::Red, &lines)
}
