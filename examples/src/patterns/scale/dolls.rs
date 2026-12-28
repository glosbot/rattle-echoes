// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A family of wooden dolls that fit into each other: one doll is drawn, the others are scaled copies of it.

use super::doll_shape::{BELLY, TOP, turned, volume_of_outline};
use crate::draw::{at, block, dots, level, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, common, cut, measure, moved, scale};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "dolls",
    name: "Nesting dolls",
    about: "A set of hollow dolls, each one inside the next larger one. Only the largest doll is drawn, with dress, \
            shawl, face and eyes; every other one is the same doll scaled down by one factor. The hollow inside is a \
            scaled copy of the doll as well. One set has a wedge cut away to show how they sit in each other.",
    look_at: "The family stands in a row. Beside it, the same dolls are nested and cut open: each one stands on the \
              floor of the hollow of the one around it. Change the factor and the number of dolls.",
    variants: &["evenly, smaller, or up to 1.25 times as large"],
    settings: &[
        Setting::factor("factor", "Size of a doll beside the next larger one", 0.72, 0.6, 0.75),
        Setting::count("dolls", "Dolls", 4, 3, 5),
        Setting::switch("nest", "A second set, nested and cut open", true),
    ],
    build,
};

/// The hollow is the doll itself, scaled by this about the middle of its height.
const INSIDE: f64 = 0.9;
/// Where the colours of the doll change: the shawl begins and ends.
const SHAWL: [f64; 2] = [29.0, 37.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (factor, dolls) = (values.number("factor")?, values.count("dolls")?);

    stage.step("The first doll", "Its outline is turned around the upright axis. All other dolls come from this one.");
    let doll = turned(&mut stage.shapes, 0.0)?;
    stage.before("First doll, plain", doll.clone())?;
    let parts = dressed(&mut stage.shapes, &doll)?;

    stage.step(
        "Family",
        format!("Each doll is the one before, scaled by {factor} about its own foot, so that all stand on the table."),
    );
    let sizes: Vec<f64> = (0..dolls).map(|k| factor.powi(k as i32)).collect();
    // From the left to the right, with 8 mm between two dolls.
    let mut places = Vec::new();
    let mut x = 0.0;
    for (k, size) in sizes.iter().enumerate() {
        if k > 0 {
            x += BELLY[1] * (sizes[k - 1] + size) + 5.0;
        }
        places.push(Vec3::X * x);
    }
    let mut copies = Vec::new();
    for (size, place) in sizes.iter().zip(&places) {
        copies.push(scale(Vec3::ZERO, *size)?.then(&Matrix { origin: *place, ..Matrix::IDENTITY }));
    }
    let whole = measure(&stage.shapes, &doll)?.volume;
    stage.proof("Volume of the largest doll", whole, "mm³", volume_of_outline());
    // Measuring a round body takes a while: the second doll stands for all of them.
    for (k, (place, size)) in copies.iter().zip(&sizes).enumerate().skip(1).take(1) {
        let copy = moved(&mut stage.shapes, &doll, place)?;
        let volume = measure(&stage.shapes, &copy)?.volume;
        stage.proof(format!("Volume of doll {}", k + 1), volume, "mm³", whole * size.powi(3));
    }
    for (name, look, part) in &parts {
        let mut all = Vec::new();
        for place in &copies {
            all.push(moved(&mut stage.shapes, part, place)?);
        }
        stage.show(format!("Family: {name}"), *look, together(&all)?)?;
    }
    if values.is_on("nest")? {
        nested(stage, &doll, &parts, &sizes)?;
    }
    Ok(())
}

/// The dolls inside each other, without a wedge at the front, to the left of the family.
fn nested(stage: &mut Stage, doll: &Body, parts: &[(&str, Look, Body)], sizes: &[f64]) -> Result<()> {
    stage.step(
        "Hollow",
        format!("A doll scaled by {INSIDE} about its middle is taken out of the doll: an even wall stays."),
    );
    let middle = Vec3::Z * (TOP / 2.0);
    let inside = moved(&mut stage.shapes, doll, &scale(middle, INSIDE)?)?;
    stage.tool("Hollow of the largest doll", inside.clone())?;
    // A wedge of 100 degrees towards the front, with its point on the axis.
    let (side, out) = (35.0 * 50f64.to_radians().sin(), 35.0 * 50f64.to_radians().cos());
    let corners = [at(0.0, 0.0), at(-side, -out), at(side, -out)];
    let front = raise(&mut stage.shapes, &level(-5.0), &[polygon(&corners)?], 70.0)?;
    // Face, eyes and apron lie within the wedge: only dress, shawl and hood are left in the nest.
    let parts = &parts[..3];
    let mut halves = Vec::new();
    for (_, _, part) in parts {
        let open = cut(&stage.shapes, part, &[&inside, &front])?;
        halves.push(open);
    }
    // The smallest one is solid.
    let mut solid = Vec::new();
    for (_, _, part) in parts {
        solid.push(cut(&stage.shapes, part, &[&front])?);
    }

    stage.step(
        "Nest",
        "Each doll stands on the floor of the hollow around it. All of them are scaled about one point above that floor, \
         which puts each one exactly there.",
    );
    let floor = (1.0 - INSIDE) * TOP / 2.0;
    let centre = Vec3::new(-BELLY[1] * 2.0 - 8.0, 0.0, floor / (1.0 - sizes[1]));
    let mut aside = Vec::new();
    for (k, size) in sizes.iter().enumerate() {
        let place = scale(centre, *size)?;
        // The largest doll is first moved so that its foot is at the floor, under the fixed point.
        let start = Matrix { origin: Vec3::X * centre.x, ..Matrix::IDENTITY };
        aside.push((k + 1 == sizes.len(), start.then(&place)));
    }
    let point = dots(&mut stage.shapes, &[centre], 3.0)?;
    stage.mark("Point that stays", point)?;
    for (number, (name, look, _)) in parts.iter().enumerate() {
        let mut all = Vec::new();
        for (last, place) in &aside {
            let part = if *last { &solid[number] } else { &halves[number] };
            if !part.mesh.triangles.is_empty() {
                all.push(moved(&mut stage.shapes, part, place)?);
            }
        }
        if !all.is_empty() {
            stage.show(format!("Nest: {name}"), *look, together(&all)?)?;
        }
    }
    // The second doll, where it sits, has nothing outside the hollow around it.
    let second = moved(&mut stage.shapes, doll, &aside[1].1)?;
    let hollow = moved(&mut stage.shapes, &inside, &aside[0].1)?;
    let outside = cut(&stage.shapes, &second, &[&hollow])?;
    let volume = if outside.mesh.triangles.is_empty() { 0.0 } else { measure(&stage.shapes, &outside)?.volume };
    stage.proof("Part of the second doll outside the hollow of the first", volume, "mm³", 0.0);
    Ok(())
}

/// The doll in its colours, as parts that lie beside or on each other.
fn dressed(shapes: &mut Shapes, doll: &Body) -> Result<Vec<(&'static str, Look, Body)>> {
    let slab = |shapes: &mut Shapes, from: f64, to: f64| -> Result<Body> {
        let cutter = block(shapes, Vec3::new(-30.0, -30.0, from), Vec3::new(30.0, 30.0, to))?;
        common(shapes, &[doll, &cutter])
    };
    let dress = slab(shapes, -1.0, SHAWL[0])?;
    let shawl = slab(shapes, SHAWL[0], SHAWL[1])?;
    let hood = slab(shapes, SHAWL[1], 70.0)?;
    // A patch on the front: a bar towards the front, cut to the skin around the doll.
    let patch = |shapes: &mut Shapes, height: f64, radius: f64, more: f64| -> Result<Body> {
        let grown = turned(shapes, more)?;
        // Sixteen flat sides: a round bar would cross the round doll in a loop that other programs measure badly.
        let corner = |a: f64| at(radius * a.cos(), height + radius * a.sin());
        let corners: Vec<Vec3> = (0..16).map(|k| corner(f64::from(k) * TAU / 16.0)).collect();
        let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let bar = raise(shapes, &upright, &[polygon(&corners)?], 30.0)?;
        let patch = common(shapes, &[&grown, &bar])?;
        cut(shapes, &patch, &[doll])
    };
    let face = patch(shapes, 43.5, 8.0, 0.5)?;
    let apron = patch(shapes, 16.0, 11.0, 0.5)?;
    let flower = patch(shapes, 16.0, 3.8, 1.0)?;
    let flower = cut(shapes, &flower, &[&apron])?;
    let mut features = Vec::new();
    for side in [-1.0, 1.0] {
        features.push(rod(shapes, Vec3::new(side * 3.0, -10.0, 45.0), Vec3::new(side * 3.0, -13.4, 45.0), 1.1)?);
    }
    features.push(rod(shapes, Vec3::new(0.0, -10.0, 40.0), Vec3::new(0.0, -13.7, 40.0), 1.2)?);
    let eyes = together(&features[..2])?;
    let mouth = features.remove(2);
    Ok(vec![
        ("dress", Look::Red, dress),
        ("shawl", Look::Yellow, shawl),
        ("hood", Look::Blue, hood),
        ("face", Look::Wood, face),
        ("eyes", Look::Black, eyes),
        ("mouth", Look::Red, mouth),
        ("apron", Look::White, apron),
        ("flower on the apron", Look::Green, flower),
    ])
}
