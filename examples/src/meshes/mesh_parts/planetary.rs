// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A planetary gear that is printed in one go: its file is one mesh, and the operation finds the wheels in it.

use super::{as_file, by_size, part};
use crate::meshes::mesh_boolean::facet::{ngon, rings};
use crate::meshes::mesh_repair::skin::volume;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::{groups, unclean::touches};
use echoes_kernel::surface::sew;
use echoes_kernel::{Mesh, Result, Shapes, Vec3};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "planetary",
    name: "Planetary gear, printed in one go",
    about: "Sun, planets and ring with slanted double teeth, as they are printed: already inside each other, because nobody \
            could put them together later. The file is one mesh without any parts. What hangs together by edges is one \
            piece, so every wheel comes out by itself, and the specks beside them are left out by their size.",
    look_at: "In grey the file as it is, with red specks of print dust around it. Beside it the same mesh in pieces, each \
              with its colour and lifted out of the ring. Change the number of planets, or make the gap between the teeth \
              smaller: the wheels stay separate pieces as long as they do not touch.",
    variants: &["separate pieces, groups of faces by angle, remove some"],
    settings: &[
        Setting::count("planets", "Planets", 3, 2, 4),
        Setting::count("specks", "Specks of dust", 9, 0, 16),
        Setting::factor("gap", "Gap between the teeth (mm)", 0.4, 0.2, 0.7),
        Setting::angle("slant", "Slant of the teeth", 25.0, 0.0, 30.0),
    ],
    build,
};

/// Millimetres of diameter for each tooth, and the teeth of sun, planet and ring.
const MODULE: f64 = 2.0;
const TEETH: [u32; 3] = [12, 18, 48];
/// The angle at which teeth press on each other.
const PRESSURE: f64 = 25.0 * PI / 180.0;
const HIGH: f64 = 16.0;

/// A closed line that turns by an angle up to half the height and back again.
struct Skin {
    line: Vec<Vec3>,
    turn: f64,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (planets, specks) = (values.count("planets")?, values.count("specks")?);
    let (gap, slant) = (values.number("gap")?, values.angle("slant")?);

    stage.step("The file", "Sun, planets, ring and some dust in one mesh. Nothing in it says what belongs together.");
    let [sun, planet, ring] = TEETH.map(f64::from);
    let turn = slant.tan() * HIGH / 2.0 / (MODULE * sun / 2.0);
    let shapes = &mut stage.shapes;
    let key = ngon(Vec3::ZERO, 5.0, 6, 0.0).into_iter().rev().collect();
    let wheel = [Skin { line: teeth(sun, 0.0, gap), turn }, Skin { line: key, turn: 0.0 }];
    let mut parts = vec![made(shapes, &wheel, Vec3::ZERO)?];
    for k in 0..planets {
        let angle = TAU * f64::from(k) / f64::from(planets);
        // A planet rolls on the sun; the first one has a gap where the sun has a tooth.
        let phase = PI / planet + angle * (1.0 + sun / planet);
        let bore = ngon(Vec3::ZERO, 6.0, 24, 0.0).into_iter().rev().collect();
        let wheel =
            [Skin { line: teeth(planet, phase + PI, gap), turn: -turn * sun / planet }, Skin { line: bore, turn: 0.0 }];
        let middle = Vec3::new(angle.cos(), angle.sin(), 0.0) * (MODULE * (sun + planet) / 2.0);
        parts.push(made(shapes, &wheel, middle)?);
    }
    let inner = Skin { line: teeth(-ring, 0.0, gap), turn: -turn * sun / ring };
    let outer = Skin { line: ngon(Vec3::ZERO, MODULE * ring / 2.0 + 8.0, 72, 0.0), turn: 0.0 };
    parts.push(made(shapes, &[outer, inner], Vec3::ZERO)?);
    let far = MODULE * ring / 2.0 + 13.0;
    for k in 0..specks {
        // Places and sizes that look like chance
        let (angle, size) = (2.4 * f64::from(k), 1.2 + 0.3 * f64::from(k * 7 % 5));
        let line = ngon(Vec3::ZERO, size, 4 + k % 3, angle);
        let place = Vec3::new(angle.cos(), angle.sin(), 0.0) * (far + f64::from(k * 5 % 4));
        let line: Vec<Vec3> = line.into_iter().map(|p| p + place).collect();
        parts.push(rings(shapes, &[line, vec![place + Vec3::Z * size]])?.mesh);
    }
    let file = as_file(&parts);
    stage.note("Triangles in the file", file.triangles.len() as f64, "");
    stage.proof("Triangles that touch another skin", touches(&file)?.len() as f64, "", 0.0);

    stage.step("Pieces", "Triangles with a common edge belong together, however large the piece is.");
    let pieces = groups::pieces(&file)?;
    stage.proof("Pieces", pieces.len() as f64, "", f64::from(planets + 2 + specks));

    stage.step("Leave out the dust", "Pieces with a skin below 300 mm² are dust. The wheels have ten times that.");
    let [wheels, dust] = by_size(&file, &pieces, 300.0)?;
    stage.proof("Wheels", wheels.len() as f64, "", f64::from(planets + 2));
    let left = Vec3::X * -(far + 6.0);
    let printed = part(&mut stage.shapes, &file, &groups::combined(&wheels), left)?;
    stage.show("The file, one mesh", Look::Grey, printed)?;
    if !dust.is_empty() {
        let body = part(&mut stage.shapes, &file, &groups::combined(&dust), left)?;
        stage.show("Dust, left out", Look::Red, body)?;
    }

    stage.step("Take apart", "Every wheel is a body of its own, lifted out of the ring.");
    let right = Vec3::X * (far + 6.0);
    let mut sum = 0.0;
    for (number, wheel) in wheels.iter().enumerate() {
        let (name, look, lift) = match number as u32 {
            0 => ("Sun".to_string(), Look::Yellow, 44.0),
            n if n <= planets => (format!("Planet {n}"), Look::Blue, 22.0),
            _ => ("Ring".to_string(), Look::Aluminium, 0.0),
        };
        sum += volume(&groups::only(&file, wheel)?);
        let body = part(&mut stage.shapes, &file, wheel, right + Vec3::Z * lift)?;
        stage.show(name, look, body)?;
    }
    let whole = volume(&groups::without(&file, &groups::combined(&dust))?);
    stage.proof("Volume of the wheels together", sum, "mm³", whole);
    Ok(())
}

/// The outline of a wheel with involute teeth, the first one along x and turned on by `phase`. A number below 0 makes the
/// inside of a ring, clockwise.
fn teeth(count: f64, phase: f64, gap: f64) -> Vec<Vec3> {
    let inside = count < 0.0;
    let count = count.abs();
    let pitch = MODULE * count / 2.0;
    let base = pitch * PRESSURE.cos();
    let bent = |radius: f64| {
        let angle = (base / radius).min(1.0).acos();
        angle.tan() - angle
    };
    let (low, high) = if inside { (0.9, 1.1) } else { (1.1, 0.9) };
    let (low, high) = (pitch - low * MODULE, pitch + high * MODULE);
    // Half of the angle that a tooth of a wheel fills, and for a ring that of the room between two teeth
    let half = |radius: f64| {
        let room = if inside { gap / 4.0 } else { -gap / 4.0 };
        PI / 2.0 / count + room / pitch + bent(pitch) - bent(radius)
    };
    let flank: Vec<(f64, f64)> =
        (0..=5).map(|k| low + (high - low) * f64::from(k) / 5.0).map(|r| (r, half(r))).collect();
    let mut line = Vec::new();
    for k in 0..count as u32 {
        let middle = phase + TAU * (f64::from(k) + if inside { 0.5 } else { 0.0 }) / count;
        let up = flank.iter().map(|(r, half)| (*r, middle - half));
        let down = flank.iter().rev().map(|(r, half)| (*r, middle + half));
        line.extend(up.chain(down).map(|(r, angle)| Vec3::new(angle.cos(), angle.sin(), 0.0) * r));
    }
    if inside {
        line.reverse();
    }
    line
}

/// The wheel between its skins, the outer one first: two halves whose teeth slant against each other.
fn made(shapes: &mut Shapes, skins: &[Skin], middle: Vec3) -> Result<Mesh> {
    let level = |skin: &Skin, part: f64| -> Vec<Vec3> {
        let (sin, cos) = (skin.turn * (1.0 - (2.0 * part - 1.0).abs())).sin_cos();
        let turned = |p: &Vec3| Vec3::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos, HIGH * part) + middle;
        skin.line.iter().map(turned).collect()
    };
    let mut faces: Vec<Vec<Vec<Vec3>>> = Vec::new();
    for skin in skins {
        let steps: &[f64] = if skin.turn == 0.0 { &[0.0, 1.0] } else { &[0.0, 0.5, 1.0] };
        for pair in steps.windows(2) {
            let (low, high) = (level(skin, pair[0]), level(skin, pair[1]));
            for i in 0..low.len() {
                let j = (i + 1) % low.len();
                faces.push(vec![vec![low[i], low[j], high[j]]]);
                faces.push(vec![vec![low[i], high[j], high[i]]]);
            }
        }
    }
    faces.push(skins.iter().map(|skin| level(skin, 0.0).into_iter().rev().collect()).collect());
    faces.push(skins.iter().map(|skin| level(skin, 1.0)).collect());
    Ok(sew(shapes, &faces)?.mesh)
}
