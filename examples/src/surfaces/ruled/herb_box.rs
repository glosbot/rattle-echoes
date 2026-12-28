// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A herb box folded from sheet metal: four strips leave the four edges of its bottom.

use crate::draw::{block, level, raise, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3, measure,
    solid::{End, cone, sphere},
    surface::{Bend, Lean, Ruled, offset, ruled, thicken},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "herb_box",
    name: "Folded herb box",
    about: "A box for herbs on a window sill, folded from sheet metal. Only the bottom is drawn. Each wall is a strip of \
            straight lines that leaves one edge of the bottom. The choice says which way the lines go, and each strip has \
            its own colour.",
    look_at: "Along the face gives the flat blank before folding. Square gives upright walls, the angle gives walls that \
              flare out, and one direction makes the whole box lean back. Then change what happens at the corners.",
    variants: &["from an edge: along its face, square to it, in a direction, at an angle"],
    settings: &[
        Setting::choice(
            "lean",
            "Where the lines go",
            &["at an angle", "along the face", "square to it", "in one direction"],
        ),
        Setting::angle("angle", "Fold angle (angle and direction)", 60.0, 30.0, 75.0),
        Setting::length("wall", "Width of the strips", 36.0, 20.0, 42.0),
        Setting::switch("round", "Round corners between the strips", false),
    ],
    build,
};

/// Length and depth of the bottom, and the thickness of the sheet.
const LONG: f64 = 150.0;
const DEEP: f64 = 70.0;
const SHEET: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, wall) = (values.angle("angle")?, values.number("wall")?);
    let (round, choice) = (values.is_on("round")?, values.choice("lean")?);
    let lean = match choice {
        "along the face" => Lean::Along,
        "square to it" => Lean::Square,
        "in one direction" => Lean::Direction(Vec3::new(0.0, angle.cos(), angle.sin())),
        _ => Lean::Angle(angle),
    };

    stage.step("Bottom", format!("A flat sheet of {LONG} by {DEEP} mm. Its top is the face that the strips leave."));
    let (low, high) = (Vec3::new(-LONG / 2.0, -DEEP / 2.0, 0.0), Vec3::new(LONG / 2.0, DEEP / 2.0, 0.0));
    let outline = rectangle(low, high)?;
    let bottom = raise(&mut stage.shapes, &level(-SHEET), std::slice::from_ref(&outline), SHEET)?;
    let parts = topology(&stage.shapes, &bottom)?;
    let is_top = |k: &u32| {
        parts.faces[*k as usize]
            .triangles
            .iter()
            .all(|t| bottom.mesh.triangles[*t as usize].iter().all(|p| bottom.mesh.points[*p as usize].z.abs() < 1e-9))
    };
    let top = (0..parts.faces.len() as u32).find(is_top).ok_or_else(|| Error::broken("no top face"))?;
    let face = offset(&mut stage.shapes, &bottom, &parts, &[top], 0.0)?;
    stage.show("Bottom", Look::Grey, bottom)?;

    stage.step("Strips from its four edges", format!("Straight lines of {wall} mm, {choice}."));
    let parts = topology(&stage.shapes, &face)?;
    let edges: Vec<u32> = (0..parts.edges.len() as u32).collect();
    let bend = if round { Bend::Round } else { Bend::Sharp };
    let what = Ruled { face: 0, edges: &edges, lean, length: wall, bend };
    let strips = ruled(&mut stage.shapes, &face, &parts, &what)?;
    let mut area = 0.0;
    for (number, strip) in strips.iter().enumerate() {
        stage.tool(format!("Strips without thickness {}", number + 1), strip.clone())?;
        area += measure(&stage.shapes, strip)?.area;
    }
    // Two long and two short strips. Where they widen or narrow, the ends add to it.
    let straight = 2.0 * wall * (LONG + DEEP);
    let expected = straight
        + match lean {
            Lean::Along if round => PI * wall * wall,
            Lean::Along => 4.0 * wall * wall,
            Lean::Angle(a) if round => PI * wall * wall * a.cos(),
            Lean::Angle(a) => 4.0 * wall * wall * a.cos(),
            // The lines of the short walls cross their edges at the fold angle, so these walls are less wide.
            Lean::Direction(_) => -2.0 * wall * DEEP * (1.0 - angle.sin()),
            Lean::Square => 0.0,
        };
    stage.proof("Area of all strips", area, "mm²", expected);

    stage.step("Sheet metal", format!("Each strip gets {SHEET} mm towards the outside of the box."));
    let looks = [Look::Blue, Look::Green, Look::Red, Look::Yellow];
    let mut corners: Vec<Body> = Vec::new();
    for strip in &strips {
        let parts = topology(&stage.shapes, strip)?;
        for k in 0..parts.faces.len() as u32 {
            let one = offset(&mut stage.shapes, strip, &parts, &[k], 0.0)?;
            let flat = measure(&stage.shapes, &one)?.area;
            let points = &one.mesh.points;
            let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len() as f64;
            // A strip reaches along the whole of its edge; a corner piece does not.
            let size = |of: &dyn Fn(&Vec3) -> f64| {
                points.iter().map(of).fold(f64::MIN, f64::max) - points.iter().map(of).fold(f64::MAX, f64::min)
            };
            let (wide, deep) = (size(&|p| p.x), size(&|p| p.y));
            if wide < 0.9 * LONG && deep < 0.9 * DEEP {
                // A corner piece is a cone with its tip in the corner. It stays a surface: the kernel cannot thicken
                // it there, see made/faults/ruled.md.
                corners.push(one);
                continue;
            }
            let plate = thicken(&mut stage.shapes, &one, -SHEET, false)?;
            if wide > LONG && deep > DEEP {
                // Strips that lie in one plane are sewn into one face: the flat blank has a single rim.
                stage.proof("Volume of the rim", measure(&stage.shapes, &plate)?.volume, "mm³", flat * SHEET);
                stage.show("Rim of the flat blank", Look::Blue, plate)?;
            } else if wide > 0.9 * LONG {
                let (side, look) = if middle.y < 0.0 { ("Front", 0) } else { ("Back", 1) };
                stage.proof(
                    format!("Volume of the {side} strip"),
                    measure(&stage.shapes, &plate)?.volume,
                    "mm³",
                    flat * SHEET,
                );
                stage.show(format!("{side} strip"), looks[look], plate)?;
            } else if deep > 0.9 * DEEP {
                let (side, look) = if middle.x < 0.0 { ("Left", 2) } else { ("Right", 3) };
                stage.proof(
                    format!("Volume of the {side} strip"),
                    measure(&stage.shapes, &plate)?.volume,
                    "mm³",
                    flat * SHEET,
                );
                stage.show(format!("{side} strip"), looks[look], plate)?;
            }
        }
    }
    if !corners.is_empty() {
        stage.show("Corner pieces without thickness", Look::Brass, together(&corners)?)?;
    }

    if choice != "along the face" {
        stage.step("Herbs", "Three pots of clay stand on the bottom.");
        let (mut pots, mut soil, mut leaves) = (Vec::new(), Vec::new(), Vec::new());
        for x in [-46.0, 0.0, 46.0] {
            let place = Vec3::new(x, -2.0, 0.1);
            let rim = place + Vec3::Z * 18.0;
            pots.push(cone(&mut stage.shapes, End { centre: place, radius: 9.0 }, End { centre: rim, radius: 13.0 })?);
            soil.push(rod(&mut stage.shapes, rim + Vec3::Z * 0.1, rim + Vec3::Z * 1.0, 12.0)?);
            for k in 0..7 {
                let turn = f64::from(k) * 2.4;
                let far = if k == 0 { 0.0 } else { 8.5 };
                let top = rim + Vec3::new(far * turn.cos(), far * turn.sin(), 14.0 - far * 0.6 + f64::from(k % 3));
                leaves.push((rim + Vec3::Z * 1.0, top));
            }
        }
        let mut herbs = Vec::new();
        for (from, to) in leaves {
            herbs.push(cone(&mut stage.shapes, End { centre: from, radius: 0.7 }, End { centre: to, radius: 0.7 })?);
            herbs.push(sphere(&mut stage.shapes, to + Vec3::Z * 3.6, 3.5)?);
        }
        stage.show("Pots", Look::Copper, together(&pots)?)?;
        stage.show("Soil", Look::Black, together(&soil)?)?;
        for (number, herb) in herbs.into_iter().enumerate() {
            stage.show(format!("Sprig {}", number + 1), Look::Green, herb)?;
        }
    }
    let board = raise(&mut stage.shapes, &level(-SHEET - 6.0), &[rectangle(low * 1.8, high * 1.8)?], 6.0)?;
    stage.show("Window sill", Look::Wood, board)?;
    stage.step("Window", "The sill lies under a window.");
    let back = DEEP * 0.9 + 0.2;
    let mut frame = Vec::new();
    for (from, to) in [(-126.0, -118.0), (-4.0, 4.0), (118.0, 126.0)] {
        frame.push(block(&mut stage.shapes, Vec3::new(from, back, -7.0), Vec3::new(to, back + 8.0, 82.0))?);
    }
    frame.push(block(&mut stage.shapes, Vec3::new(-126.0, back, 82.2), Vec3::new(126.0, back + 8.0, 90.0))?);
    stage.show("Window frame", Look::White, together(&frame)?)?;
    let glass = block(&mut stage.shapes, Vec3::new(-126.0, back + 8.2, -7.0), Vec3::new(126.0, back + 9.4, 90.0))?;
    stage.show("Window pane", Look::Clear, glass)
}
