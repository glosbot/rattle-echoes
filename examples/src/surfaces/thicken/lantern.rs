// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lantern: a truncated icosahedron with faces taken out, thickened to a wall, around a bulb.

use super::layers::{Face, sheet, wall_volume};
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3, join, measure,
    solid::{End, cone, sphere},
    surface::thicken,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lantern",
    name: "Football lantern",
    about: "A table lantern shaped like a football: twelve pentagons and twenty hexagons, some of them left out as \
            windows. It is drawn as a thin surface of flat faces, and one step gives it its wall, with a sharp mitre \
            at every fold.",
    look_at: "Look into the windows: their frames show the wall. The thin surface can be switched on. Choose which \
              faces are windows and to which side the wall grows.",
    variants: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
    settings: &[
        Setting::choice("windows", "Which faces are windows", &["the pentagons", "five hexagons", "an open crown"]),
        Setting::length("edge", "Length of an edge", 30.0, 22.0, 40.0),
        Setting::length("wall", "Thickness of the wall", 3.0, 1.0, 5.0),
        Setting::choice("side", "Where the wall grows", &["inwards", "outwards", "half to each side"]),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (edge, wall) = (values.number("edge")?, values.number("wall")?);
    let windows = values.choice("windows")?;
    let all = football(edge)?;
    // The middle of each face tells which ring it belongs to; `level` is its height as a share of the whole.
    let level = |face: &Face| {
        let middle = face.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / face.len() as f64;
        middle.z / middle.length()
    };
    // Top and bottom are always open: one for the hand, one for the bulb.
    let open = |face: &Face| {
        let (up, five) = (level(face), face.len() == 5);
        if up.abs() > 0.99 {
            return true;
        }
        // The five hexagons just above the middle.
        let six = !five && up > 0.0 && up < 0.4;
        match windows {
            "the pentagons" => five,
            "five hexagons" => six,
            // The pentagons and the five hexagons around the top.
            _ => five || up > 0.6,
        }
    };
    let faces: Vec<Face> = all.iter().filter(|face| !open(face)).cloned().collect();

    stage.step("Thin lantern", format!("{} of the 32 faces, sewn to one surface with sharp folds.", faces.len()));
    let thin = sheet(&mut stage.shapes, &faces)?;
    stage.before("Thin lantern", thin.clone())?;

    let side = values.choice("side")?;
    stage.step("Thicken", format!("A wall of {wall} mm, {side}."));
    let (shade, low, high) = match side {
        "outwards" => (thicken(&mut stage.shapes, &thin, wall, false)?, 0.0, wall),
        "inwards" => (thicken(&mut stage.shapes, &thin, -wall, false)?, -wall, 0.0),
        _ => (thicken(&mut stage.shapes, &thin, wall / 2.0, true)?, -wall / 2.0, wall / 2.0),
    };
    let volume = measure(&stage.shapes, &shade)?.volume;
    stage.proof("Volume of the lantern, and layer by layer by hand", volume, "mm³", wall_volume(&faces, low, high)?);
    let under = shade.mesh.points.iter().fold(0.0f64, |least, p| least.min(p.z));
    stage.show("Lantern", Look::Brass, shade)?;

    stage.step("Lamp", "A turned wooden foot on which the lantern stands, and a holder with a bulb in the middle.");
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = cone(&mut stage.shapes, end(under - 14.0, 1.9 * edge), end(under, 1.35 * edge))?;
    stage.show("Foot", Look::Wood, foot)?;
    let stem = rod(&mut stage.shapes, Vec3::Z * under, Vec3::Z * -26.0, 4.0)?;
    let holder = rod(&mut stage.shapes, Vec3::Z * -30.0, Vec3::Z * -14.0, 9.0)?;
    let stem = join(&stage.shapes, &[&stem, &holder])?;
    stage.show("Stem and holder", Look::Black, stem)?;
    // The ball of the bulb begins where the holder ends.
    let glass = sphere(&mut stage.shapes, Vec3::Z * 3.0, 17.0)?;
    stage.show("Bulb", Look::White, glass)?;
    let mut feet = Vec::new();
    for k in 0..3 {
        let angle = TAU * f64::from(k) / 3.0 + PI / 6.0;
        let place = Vec3::new(angle.cos() * 1.5 * edge, angle.sin() * 1.5 * edge, under - 19.0);
        feet.push(sphere(&mut stage.shapes, place, 5.0)?);
    }
    stage.show("Feet", Look::Black, together(&feet)?)
}

/// The faces of a truncated icosahedron around the origin with a pentagon on top, counter-clockwise from outside.
fn football(edge: f64) -> Result<Vec<Face>> {
    let golden = (1.0 + 5f64.sqrt()) / 2.0;
    // All corners are even turns of the coordinates of three points, with every sign.
    let mut corners: Vec<Vec3> = Vec::new();
    for base in [[0.0, 1.0, 3.0 * golden], [1.0, 2.0 + golden, 2.0 * golden], [golden, 2.0, 2.0 * golden + 1.0]] {
        for signs in 0..8 {
            let [a, b, c] = [0, 1, 2].map(|i| if signs >> i & 1 == 0 { base[i] } else { -base[i] });
            for p in [Vec3::new(a, b, c), Vec3::new(b, c, a), Vec3::new(c, a, b)] {
                if corners.iter().all(|q| (*q - p).length() > 1e-6) {
                    corners.push(p);
                }
            }
        }
    }
    // Turned about x so that the pentagon around (0, 1, golden) faces up.
    let (sin, cos) = (1.0 / golden).atan().sin_cos();
    let corners: Vec<Vec3> =
        corners.iter().map(|p| Vec3::new(p.x, p.y * cos - p.z * sin, p.y * sin + p.z * cos) * (edge / 2.0)).collect();
    // A face is a set of corners that lie farthest out in one direction: from the middle of a pentagon or a hexagon.
    let near = |a: Vec3, b: Vec3| ((a - b).length() - edge).abs() < 1e-6;
    let mut faces: Vec<Face> = Vec::new();
    for &first in &corners {
        for &second in corners.iter().filter(|&&p| near(first, p)) {
            let face = walk(&corners, first, second, near)?;
            if faces.iter().all(|other| !face.iter().all(|p| other.contains(p))) {
                faces.push(face);
            }
        }
    }
    Ok(faces)
}

/// Goes from one corner to the next around the face on the left of the first edge, seen from outside.
fn walk(corners: &[Vec3], first: Vec3, second: Vec3, near: impl Fn(Vec3, Vec3) -> bool) -> Result<Face> {
    let mut face = vec![first, second];
    loop {
        let (before, here) = (face[face.len() - 2], face[face.len() - 1]);
        // Of the two other edges at this corner the one that turns most to the left.
        let turn = |p: Vec3| (here - before).cross(p - here).dot(here);
        let next = corners
            .iter()
            .copied()
            .filter(|&p| near(here, p) && (p - before).length() > 1e-6)
            .max_by(|&a, &b| turn(a).total_cmp(&turn(b)))
            .ok_or_else(|| Error::broken("a corner of the football"))?;
        if (next - first).length() < 1e-6 {
            return Ok(face);
        }
        if face.len() > 6 {
            return Err(Error::broken("a face of the football"));
        }
        face.push(next);
    }
}
