// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pleated lamp shade: a ring of flat faces with sharp folds, thickened to a wall.

use crate::draw::{block, circle, level, line, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3, cut,
    file::faces::Piece,
    join, measure, moved,
    solid::{End, cone, sphere},
    surface::{Surface, stitch_pieces, thicken},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "pleated_shade",
    name: "Pleated lamp shade",
    about: "A table lamp with a shade folded like paper. The shade is drawn as a surface without thickness: flat faces \
            in a closed ring, with a ridge and a valley in turn. One step gives it a wall. The lower half of a second \
            shade stands beside it, so that one looks onto the cut wall.",
    look_at: "On the cut half the orange line is the thin sheet. Choose to which side the wall grows and see where the \
              orange line runs: on the inside, on the outside or in the middle of the wall.",
    variants: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
    settings: &[
        Setting::count("pleats", "Pleats", 14, 8, 22),
        Setting::length("depth", "Depth of the pleats", 10.0, 4.0, 16.0),
        Setting::length("wall", "Thickness of the wall", 2.4, 0.8, 3.5),
        Setting::choice("side", "Where the wall grows", &["outwards", "inwards", "half to each side"]),
        Setting::factor("top", "Width of the top to the bottom", 0.55, 0.4, 1.0),
    ],
    build,
};

/// The radius of the ridges at the bottom, the heights of the lower and upper rim, and where the cut half stands.
const WIDE: f64 = 66.0;
const LOW: f64 = 70.0;
const HIGH: f64 = 160.0;
const ASIDE: f64 = 165.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pleats, depth) = (values.count("pleats")?, values.number("depth")?);
    let (wall, top) = (values.number("wall")?, values.number("top")?);
    let corners = 2 * pleats;
    // Corner `j` of a rim: even ones are ridges, odd ones valleys. The top rim is the bottom one made smaller.
    let at = |j: u32, up: f64| {
        let far = if j.is_multiple_of(2) { WIDE } else { WIDE - depth };
        let angle = PI * f64::from(j % corners) / f64::from(pleats);
        let far = far * (1.0 + (top - 1.0) * up);
        Vec3::new(far * angle.cos(), far * angle.sin(), LOW + (HIGH - LOW) * up)
    };

    stage.step("Thin shade", format!("{corners} flat faces in a ring, with {pleats} ridges and {pleats} valleys."));
    let (mut pieces, mut normals) = (Vec::new(), Vec::new());
    let mut area = 0.0;
    for j in 0..corners {
        let c = [at(j, 0.0), at(j + 1, 0.0), at(j + 1, 1.0), at(j, 1.0)];
        let across = (c[2] - c[0]).cross(c[3] - c[1]);
        let normal = across.unit().ok_or_else(|| Error::broken("a flat face"))?;
        area += across.length() / 2.0;
        normals.push(normal);
        let frame = Frame::new(c[0], normal, c[1] - c[0]).ok_or_else(|| Error::broken("a flat face"))?;
        let sides = (0..4).map(|k| line(c[k], c[(k + 1) % 4])).collect::<Result<Vec<_>>>()?;
        pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![sides] });
    }
    let sheet = stitch_pieces(&mut stage.shapes, &pieces, 1e-6, false)?.bodies.swap_remove(0);
    stage.before("Thin shade", sheet.clone())?;

    let side = values.choice("side")?;
    stage.step("Thicken", format!("A wall of {wall} mm, {side}. The folds stay sharp inside and outside."));
    let (shade, middle) = match side {
        "outwards" => (thicken(&mut stage.shapes, &sheet, wall, false)?, wall / 2.0),
        "inwards" => (thicken(&mut stage.shapes, &sheet, -wall, false)?, -wall / 2.0),
        _ => (thicken(&mut stage.shapes, &sheet, wall / 2.0, true)?, 0.0),
    };
    // Offset outwards by d, each face grows at its ridge and shrinks at its valley by d times the tangent of half the
    // angle between the two faces there, along the whole length of the fold.
    let half = |a: Vec3, b: Vec3| (a - b).length() / (a + b).length();
    let ridge = half(normals[0], normals[corners as usize - 1]) * (at(0, 1.0) - at(0, 0.0)).length();
    let valley = half(normals[0], normals[1]) * (at(1, 1.0) - at(1, 0.0)).length();
    let grows = f64::from(corners) * (ridge - valley);
    stage.note("Area of the thin shade", area, "mm²");
    let volume = measure(&stage.shapes, &shade)?.volume;
    stage.proof("Volume of the shade, and by hand", volume, "mm³", wall * (area + middle * grows));
    stage.show("Shade", Look::White, shade.clone())?;

    stage.step("Cut in half", "The lower half of the same shade, set aside. The orange line is the thin sheet.");
    let cutter = block(&mut stage.shapes, Vec3::new(-90.0, -90.0, (LOW + HIGH) / 2.0), Vec3::new(90.0, 90.0, 200.0))?;
    let lower = cut(&stage.shapes, &shade, &[&cutter])?;
    let down = Matrix { origin: Vec3::new(ASIDE, 0.0, -LOW), ..Matrix::IDENTITY };
    let lower = moved(&mut stage.shapes, &lower, &down)?;
    stage.show("Lower half of a shade", Look::Yellow, lower)?;
    let ring = |j: u32| {
        let shift = down.origin;
        line(at(j, 0.5) + shift, at(j + 1, 0.5) + shift)
    };
    let ring = (0..corners).map(ring).collect::<Result<Vec<_>>>()?;
    let ring = wires(&mut stage.shapes, &ring, 0.8)?;
    stage.mark("The thin sheet at the cut", ring)?;

    stage.step("Lamp", "A turned foot, a stem, the holder with the bulb, three spokes to the shade and the cable.");
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = cone(&mut stage.shapes, end(0.0, 42.0), end(8.0, 38.0))?;
    let belly = sphere(&mut stage.shapes, Vec3::Z * 30.0, 26.0)?;
    let neck = cone(&mut stage.shapes, end(48.0, 9.0), end(62.0, 7.0))?;
    let foot = join(&stage.shapes, &[&foot, &belly, &neck])?;
    stage.show("Foot", Look::Green, foot)?;
    let stem = rod(&mut stage.shapes, Vec3::Z * 62.0, Vec3::Z * 104.0, 3.0)?;
    let holder = rod(&mut stage.shapes, Vec3::Z * 100.0, Vec3::Z * 116.0, 8.0)?;
    let stem = join(&stage.shapes, &[&stem, &holder])?;
    stage.show("Stem and holder", Look::Brass, stem)?;
    let glass = sphere(&mut stage.shapes, Vec3::Z * 136.0, 16.0)?;
    let socket = rod(&mut stage.shapes, Vec3::Z * 116.0, Vec3::Z * 124.0, 6.5)?;
    let bulb = join(&stage.shapes, &[&glass, &socket])?;
    stage.show("Bulb", Look::Clear, bulb)?;
    // The spokes end in the valleys, just before the inner side of the wall.
    let inner = (WIDE - depth) * (1.0 + (top - 1.0) * 0.5) - wall / (PI / f64::from(pleats)).cos() - 4.0;
    let mut spokes = Vec::new();
    for k in 0..3 {
        let angle = PI * f64::from((2 * (k * pleats / 3) + 1) % corners) / f64::from(pleats);
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let tip = way * inner + Vec3::Z * (LOW + HIGH) / 2.0;
        spokes.push(rod(&mut stage.shapes, Vec3::Z * 108.0 + way * 8.0, tip, 1.2)?);
    }
    stage.show("Spokes", Look::Steel, together(&spokes)?)?;
    let plug = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::new(62.0, -82.0, 0.0), 7.0)], 6.0)?;
    let cable = wires(&mut stage.shapes, &[line(Vec3::new(26.0, -34.0, 2.0), Vec3::new(58.0, -76.5, 2.0))?], 3.0)?;
    stage.show("Cable", Look::Black, cable)?;
    stage.show("Switch", Look::Black, plug)
}
