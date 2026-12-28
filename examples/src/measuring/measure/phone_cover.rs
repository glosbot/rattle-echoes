// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A soft cover for a phone: its lip and its openings are undercuts for a mould that opens upwards.

use crate::draw::{arrow, at, block, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Result, Shapes, Vec3, cut, mould::undercuts, surface::offset, topology};
use std::collections::BTreeSet;

pub(super) const EXAMPLE: Example = Example {
    key: "phone_cover",
    name: "Phone cover that is caught in its mould",
    about: "A cover for a phone has a lip all around that holds the phone, and openings in its sides for the plug and the \
            buttons. The mould opens upwards, and the operation finds every place where it would be caught: a face with \
            another one hanging over it. The hanging faces are red, and an orange arrow stands in each gap where it is \
            widest.",
    look_at: "Make the lip 0 mm wide and its red ring vanishes, only the openings are left. Rounded corners, the floor and \
              the round camera opening are never in the way.",
    variants: &["undercuts for a direction"],
    settings: &[
        Setting::length("lip", "Lip reaches inwards by", 4.0, 0.0, 6.0),
        Setting::length("deep", "Room for the phone, depth", 14.0, 10.0, 20.0),
        Setting::count("buttons", "Openings for buttons", 2, 0, 3),
        Setting::switch("plug", "Opening for the plug", true),
    ],
    build,
};

/// Half the length and half the width of the phone, the walls around it, and the lip above it.
const LONG: f64 = 75.0;
const WIDE: f64 = 37.0;
const WALL: f64 = 3.0;
const LIP: f64 = 2.0;
/// The radius of its corners.
const CORNER: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lip, deep) = (values.number("lip")?, values.number("deep")?);
    let (buttons, has_plug) = (values.count("buttons")?, values.is_on("plug")?);
    stage.step("Cover", "A shallow tray with a lip that reaches inwards over the phone, and openings in its sides.");
    let mut openings = Vec::new();
    let half = (deep - 5.0) / 2.0;
    let middle = WALL + deep / 2.0;
    if has_plug {
        let low = Vec3::new(LONG - 1.0, -9.0, middle - half);
        openings.push(block(&mut stage.shapes, low, Vec3::new(LONG + 9.0, 9.0, middle + half))?);
    }
    for number in 0..buttons {
        let x = 34.0 - 26.0 * f64::from(number);
        let low = Vec3::new(x - 9.0, -WIDE - 9.0, middle - half);
        openings.push(block(&mut stage.shapes, low, Vec3::new(x + 9.0, 1.0 - WIDE, middle + half))?);
    }
    let cover = cover(&mut stage.shapes, lip, deep, &openings)?;

    stage.step("Ask for the undercuts", "The question names the body and the direction in which the mould opens: up.");
    let faces = topology(&stage.shapes, &cover)?;
    let found = undercuts(&stage.shapes, &cover, &faces, Vec3::Z)?;
    let expected = u32::from(lip > 0.0) + buttons + u32::from(has_plug);
    stage.proof("Places that are caught", found.len() as f64, "", f64::from(expected));
    if let (Some(widest), true) = (found.first(), lip > 0.0) {
        stage.proof("Widest gap, from the floor to the lip", widest.gap, "mm", deep);
    }
    if let (Some(last), true) = (found.last(), !openings.is_empty()) {
        stage.proof("Smallest gap, the height of an opening", last.gap, "mm", 2.0 * half);
    }

    stage.step("Show it", "The faces that hang over others are red. An arrow stands in each gap.");
    let caught: BTreeSet<u32> = found.iter().map(|undercut| undercut.back).collect();
    stage.show("Cover", Look::Clear, cover.clone())?;
    // A little in front of the faces, so that their colour is seen
    let caught: Vec<u32> = caught.into_iter().collect();
    if !caught.is_empty() {
        let film = offset(&mut stage.shapes, &cover, &faces, &caught, 0.1)?;
        stage.show("Hangs over, is caught", Look::Red, film)?;
    }
    if !found.is_empty() {
        let gaps = found
            .iter()
            .map(|undercut| arrow(&mut stage.shapes, undercut.place, undercut.place + Vec3::Z * undercut.gap, 1.6));
        let gaps = gaps.collect::<Result<Vec<_>>>()?;
        stage.mark("Gaps where they are widest", together(&gaps)?)?;
    }
    Ok(())
}

fn cover(shapes: &mut Shapes, lip: f64, deep: f64, openings: &[Body]) -> Result<Body> {
    let mut tray = |more: f64, low: f64, high: f64| {
        let corner = at(LONG + more, WIDE + more);
        raise(shapes, &level(low), &[rounded_rectangle(-corner, corner, CORNER + more)?], high - low)
    };
    let whole = tray(WALL, 0.0, WALL + deep + LIP)?;
    let room = tray(0.0, WALL, WALL + deep + if lip > 0.0 { 0.0 } else { LIP + 1.0 })?;
    let above = tray(-lip, WALL + deep - 1.0, WALL + deep + LIP + 1.0)?;
    let camera = rounded_rectangle(at(-66.0, 4.0), at(-34.0, 30.0), 8.0)?;
    let camera = raise(shapes, &level(-1.0), &[camera], WALL + 2.0)?;
    let tools: Vec<&Body> = [&room, &above, &camera].into_iter().chain(openings).collect();
    cut(shapes, &whole, &tools)
}
