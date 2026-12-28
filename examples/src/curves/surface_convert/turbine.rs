// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small wind turbine. Its blades are spline surfaces; one of them is taken apart into Bezier patches. Tower, house
//! and nose are a cone, a cylinder and half a ball written as splines.

use super::{area, moved, net, sheet};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::Spline,
    surface::{
        SplineSurface, Surface,
        patches::{as_spline, bezier_pieces, joined},
    },
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "turbine",
    name: "Wind turbine with twisted blades",
    about: "A model wind turbine. Each blade is a twisted surface with a front and a back. To make such a blade, a \
            workshop wants it as simple patches. The operation takes the upper blade apart into them; the other two \
            are the same patches joined again. The tower, the house and the nose are round shapes written as splines.",
    look_at: "The upper blade is pulled apart. One red patch comes forward with its net of 4 x 4 points. Turn the \
              pitch of the blades, or close the gap to see that the patches are the blade.",
    variants: &["Bezier patches and back", "cylinder, cone, ball and ring as a spline"],
    settings: &[
        Setting::angle("pitch", "Pitch of the blades", 12.0, 0.0, 35.0),
        Setting::length("gap", "Gap between the patches", 4.0, 0.0, 8.0),
        Setting::length("chord", "Widest part of a blade", 34.0, 24.0, 44.0),
    ],
    build,
};

/// The height of the hub above the ground.
const HUB: f64 = 150.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pitch, gap, chord) = (values.angle("pitch")?, values.number("gap")?, values.number("chord")?);

    stage.step("Tower, house and nose", "A cone, a cylinder and half a ball, written as spline surfaces.");
    let tower = Surface::Cone { frame: Frame::WORLD, radius: 11.0, half_angle: (-5.0 / HUB).atan() };
    let lying = |y: f64| Frame { origin: Vec3::new(0.0, y, HUB), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let house = Surface::Cylinder { frame: lying(34.0), radius: 11.0 };
    let nose = Surface::Sphere { frame: lying(-8.0), radius: 11.0 };
    let parts = [
        ("Tower", Look::White, tower, (0.0, HUB - 10.0)),
        ("House", Look::White, house, (0.0, 42.0)),
        ("Nose", Look::Red, nose, (0.0, FRAC_PI_2)),
    ];
    for (name, look, round, v) in parts {
        let body = sheet(stage, as_spline(&round, (0.0, TAU), v)?)?;
        stage.show(name, look, body)?;
    }
    let ground = rod(&mut stage.shapes, Vec3::Z * -6.0, Vec3::ZERO, 45.0)?;
    stage.show("Ground", Look::Green, ground)?;

    stage
        .step("Blades", "Seven cross sections, each turned a little more: a front and a back surface go through them.");
    let sides = [side(chord, pitch, -1.0)?, side(chord, pitch, 0.6)?];

    stage.step("Into patches", "The upper blade is cut at the knots into Bezier patches of 4 x 4 points each.");
    let up = Vec3::Z * HUB - Vec3::Y * 2.0;
    let (mut patches_area, mut blade_area, mut count) = (0.0, 0.0, 0);
    let mut shown = None;
    let mut again = Vec::new();
    for (face, (surface, name)) in sides.iter().zip(["front", "back"]).enumerate() {
        let (patches, in_row) = bezier_pieces(surface)?;
        blade_area += area(surface);
        count += patches.len();
        for (number, patch) in patches.iter().enumerate() {
            patches_area += area(patch);
            let (row, column) = (number % in_row, number / in_row);
            // Apart along the blade, across it, and front from back
            let across = (column as f64 - 0.5) * gap;
            let shift = up + Vec3::new(across, if face == 0 { -gap } else { gap }, row as f64 * gap);
            if face == 0 && column == 1 && row == 3 {
                shown = Some((patch.clone(), shift - Vec3::Y * 20.0 + Vec3::X * 44.0));
                continue;
            }
            let look = if (row + column + face) % 2 == 0 { Look::Blue } else { Look::White };
            let body = sheet(stage, moved(patch, shift))?;
            stage.show(format!("Patch {} of the {name}", number + 1), look, body)?;
        }
        again.push((name, joined(&patches, in_row)?));
    }
    stage.note("Patches of one blade", count as f64, "");
    stage.proof("Area of all patches", patches_area, "mm²", blade_area);
    if let Some((patch, shift)) = shown {
        let body = sheet(stage, moved(&patch, shift))?;
        stage.show("The red patch", Look::Red, body)?;
        net(stage, "the red patch", &patch, shift, 2.4)?;
    }

    stage.step("And back", "The patches of each side are joined into one surface again: the two lower blades.");
    let mut off = 0.0f64;
    for (number, turn) in [(2, TAU / 3.0), (3, 2.0 * TAU / 3.0)] {
        let (sin, cos) = turn.sin_cos();
        for (name, surface) in &again {
            // Turned about the axis of the hub
            let place = |p: Vec3| up + Vec3::new(p.x * cos + p.z * sin, p.y, p.z * cos - p.x * sin);
            let turned =
                SplineSurface { points: surface.points.iter().map(|&p| place(p)).collect(), ..surface.clone() };
            let body = sheet(stage, turned)?;
            stage.show(format!("Blade {number}, {name}"), Look::White, body)?;
        }
    }
    for ((_, surface), old) in again.iter().zip(&sides) {
        // The joined surface runs from 0 to 1 and gives each patch an equal share
        let (patches, in_row) = bezier_pieces(old)?;
        for (number, patch) in patches.iter().enumerate() {
            let (i, j) = ((number / in_row) as f64, (number % in_row) as f64);
            let new = surface.point((i + 0.5) / (patches.len() / in_row) as f64, (j + 0.5) / in_row as f64);
            let (u, v) = (patch.domain_u(), patch.domain_v());
            off = off.max((new - old.point((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0)).length());
        }
    }
    stage.proof("Largest distance of the joined blade from the first", off, "mm", 0.0);
    Ok(())
}

/// One side of a blade that points up from the hub: u runs from the leading edge to the trailing edge, v outwards.
/// `bulge` is below 0 for the front.
fn side(chord: f64, pitch: f64, bulge: f64) -> Result<SplineSurface> {
    // Distance from the hub, share of the widest chord, further twist in degrees, thickness
    let sections = [
        (12.0, 0.45, 30.0, 4.5),
        (26.0, 0.85, 24.0, 4.8),
        (40.0, 1.0, 18.0, 4.2),
        (58.0, 0.85, 12.0, 3.4),
        (76.0, 0.68, 7.0, 2.6),
        (94.0, 0.50, 3.0, 1.8),
        (112.0, 0.20, 0.0, 0.8),
    ];
    let mut curves = Vec::new();
    for (z, share, twist, thick) in sections {
        let (width, (sin, cos)) = (chord * share, (pitch + f64::to_radians(twist)).sin_cos());
        let outline = [(-0.35, 0.0), (-0.34, 0.9), (-0.1, 1.2), (0.3, 0.55), (0.65, 0.0)];
        let points = outline.map(|(x, y)| {
            let (x, y) = (x * width, y * thick * bulge);
            Vec3::new(x * cos - y * sin, x * sin + y * cos, z)
        });
        let knots = vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
        curves.push(Spline { degree: 3, knots, points: points.to_vec(), weights: Vec::new() });
    }
    SplineSurface::through(&curves, false, None, None).map_err(Error::refused)
}
