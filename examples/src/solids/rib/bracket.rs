// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast angle bracket whose two legs are held by four ribs, each drawn as one open line.

use crate::draw::{arc, at, block, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Vec3,
    curve::Segment,
    cut, join, measure,
    plastic::{Rib, rib},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Cast angle bracket",
    about: "A heavy angle for holding work on a machine table. Each rib is one open line from leg to leg, and the \
            operation fills everything between the line and the legs. The outer ribs grow to one side of their line \
            only, so that they end flush. One rib follows an arc, and one has a depth and stays open below.",
    look_at: "The ribs are yellow, the angle they stand on is grey. Change their thickness, the size of the legs, and \
              how wide the open brace is.",
    variants: &["rib from an open line to the body, thickness to one or both sides, with depth"],
    settings: &[
        Setting::length("thickness", "Thickness of a rib", 8.0, 4.0, 12.0),
        Setting::length("leg", "Length of each leg", 90.0, 70.0, 120.0),
        Setting::length("depth", "Width of the open brace", 12.0, 8.0, 18.0),
        Setting::switch("lines", "Show the lines of the ribs", true),
    ],
    build,
};

/// Width of the bracket and thickness of its legs.
const WIDE: f64 = 130.0;
const WALL: f64 = 10.0;
/// How far the ribs stop short of the ends of the legs.
const SHORT: f64 = 6.0;

/// Name, place across the bracket, line, thickness to both sides, and depth.
type Drawn<'a> = (&'a str, f64, &'a [(u32, Segment)], [f64; 2], Option<f64>);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thick, leg, depth) = (values.number("thickness")?, values.number("leg")?, values.number("depth")?);
    // From the inside corner to where a rib meets a leg.
    let span = leg - WALL - SHORT;

    stage.step("The angle", "A flat foot and an upright back, each 10 mm thick, with holes for the clamping screws.");
    let foot = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(leg, WIDE, WALL))?;
    let back = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(WALL, WIDE, leg))?;
    let mut angle = join(&stage.shapes, &[&foot, &back])?;
    for y in [WIDE * 0.2, WIDE * 0.5, WIDE * 0.8] {
        let down = rod(&mut stage.shapes, Vec3::new(leg * 0.62, y, -2.0), Vec3::new(leg * 0.62, y, WALL + 2.0), 6.0)?;
        let through =
            rod(&mut stage.shapes, Vec3::new(-2.0, y, leg * 0.62), Vec3::new(WALL + 2.0, y, leg * 0.62), 6.0)?;
        angle = cut(&stage.shapes, &angle, &[&down, &through])?;
    }
    stage.before("Angle without ribs", angle.clone())?;

    // The four lines, in the upright plane that looks to the front: x to the right, y up.
    let top = at(WALL, WALL + span);
    let end = at(WALL + span, WALL);
    let straight = vec![(0, line(top, end)?)];
    // A quarter circle that bulges towards the corner.
    let bow = vec![(0, arc(at(WALL + span, WALL + span), span, PI, PI + FRAC_PI_2))];
    let ribs: [Drawn; 4] = [
        ("Outer rib at the front", 0.0, &straight, [0.0, thick], None),
        ("Curved rib", WIDE * 0.35, &bow, [thick / 2.0; 2], None),
        ("Open brace", WIDE * 0.65, &straight, [thick / 2.0; 2], Some(depth)),
        ("Outer rib at the back", WIDE, &straight, [thick, 0.0], None),
    ];
    let mut body = angle.clone();
    let mut drawn = Vec::new();
    for (name, y, profile, sides, depth) in ribs {
        stage.step(name, "An open line from leg to leg. Material fills from it towards the corner.");
        let place = Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let step = Rib { place, line: profile, towards: Vec3::new(-1.0, -1.0, 0.0), sides, depth, extend: true };
        body = rib(&mut stage.shapes, &body, &step)?;
        for (_, piece) in profile {
            let lift = echoes_kernel::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
            drawn.extend(piece.moved(&lift));
        }
    }

    // The new material alone, so that it has a colour of its own.
    let added: Body = cut(&stage.shapes, &body, &[&angle])?;
    let flat = span * span / 2.0;
    let curved = span * span * (1.0 - PI / 4.0);
    // What lies between the line and its copy `depth` nearer to the corner.
    let inside = span - depth * 2f64.sqrt();
    let brace = flat - inside * inside / 2.0;
    let volume = measure(&stage.shapes, &added)?.volume;
    stage.proof("Volume of the four ribs", volume, "mm³", thick * (2.0 * flat + curved + brace));
    stage.step("Finished", "The angle and its ribs are one casting; here the two have their own colours.");
    stage.show("Angle", Look::Grey, angle)?;
    stage.show("Ribs", Look::Yellow, added)?;
    let bolts = bolts(stage, leg)?;
    stage.show("Clamping screws", Look::Black, bolts)?;
    if values.is_on("lines")? {
        let drawn = wires(&mut stage.shapes, &drawn, 1.6)?;
        stage.mark("Lines of the ribs", drawn)?;
    }
    Ok(())
}

/// Screws with round heads in the outer two holes of each leg.
fn bolts(stage: &mut Stage, leg: f64) -> Result<Body> {
    let mut all = Vec::new();
    for y in [WIDE * 0.2, WIDE * 0.8] {
        let x = leg * 0.62;
        all.push(rod(&mut stage.shapes, Vec3::new(x, y, WALL + 0.1), Vec3::new(x, y, WALL + 5.0), 9.0)?);
        all.push(rod(&mut stage.shapes, Vec3::new(WALL + 0.1, y, x), Vec3::new(WALL + 5.0, y, x), 9.0)?);
    }
    together(&all)
}
