// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two vaults of a roof, made from the same two half round surfaces: the groin vault and the cloister vault.

use crate::draw::{arc, block, border};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3, measure,
    solid::{Extrude, extrude},
    split::partition::{common_sheet, cut_sheet, join_sheets},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "vaults",
    name: "Two vaulted roofs",
    about: "Two half round roofs cross each other on four pillars. What each surface has outside of the other barrel is \
            the groin vault of a church, open to all four sides. What it has inside is the cloister vault, closed all \
            around like a dome on a square. The roofs are surfaces, and the barrels that cut them are solids.",
    look_at: "Left the groin vault with its four arches, right the cloister vault: together they are the two half round \
              surfaces. Switch on the barrels to see what cuts. Switch the skylights off and change the span.",
    variants: &[
        "surface bodies with each other and with solids",
        "faces that lie on each other",
        "round faces that touch or share a surface",
        "many tools at once",
        "join, two or many bodies",
    ],
    settings: &[
        Setting::length("span", "Width of the vault", 90.0, 60.0, 120.0),
        Setting::length("pillar", "Height of the pillars", 40.0, 25.0, 60.0),
        Setting::switch("windows", "Skylights in the groin vault", true),
    ],
    build,
};

/// Side of a pillar.
const POST: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (span, height) = (values.number("span")?, values.number("pillar")?);
    let radius = span / 2.0;
    let windows = values.is_on("windows")?;

    stage.step("Two barrels", format!("Two half round surfaces of radius {radius} mm that cross at a right angle."));
    let along_x = barrel(stage, Vec3::X, Vec3::Y, radius)?;
    let along_y = barrel(stage, Vec3::Y, Vec3::X * -1.0, radius)?;
    let reach = Vec3::Z * height;
    let [surface_x, surface_y] = [along_x, along_y].map(|sheet| shifted(stage, &sheet, reach));
    let (surface_x, surface_y) = (surface_x?, surface_y?);

    stage.step(
        "Cutting solids",
        "Two barrels of one size cross in two flat ellipses that stand on the diagonals of the square. So a solid with a \
         triangle as its ground takes from each surface exactly what the other barrel would take.",
    );
    // Over each surface, the two triangles towards its open ends are what lies outside of the other barrel.
    let top = height + radius + 3.0;
    let ends_of_x = wedges(stage, Vec3::X, radius + 3.0, top)?;
    let ends_of_y = wedges(stage, Vec3::Y, radius + 3.0, top)?;
    stage.tool("Wedges towards the ends of x", ends_of_x.clone())?;
    stage.tool("Wedges towards the ends of y", ends_of_y.clone())?;

    stage.step(
        "Groin vault",
        "Cut from each surface the triangles that belong to the other one, and join what is left.",
    );
    let mut left = cut_sheet(&mut stage.shapes, &surface_x, &[&ends_of_y])?;
    left.extend(cut_sheet(&mut stage.shapes, &surface_y, &[&ends_of_x])?);
    let joined = join_sheets(&mut stage.shapes, &left.iter().collect::<Vec<_>>())?;
    let mut groin = one(stage, joined)?;
    // Each barrel surface has 2 pi r² of area over the square, and 4 r² of it lies inside the other barrel.
    let groin_area = 4.0 * PI * radius * radius - 8.0 * radius * radius;
    stage.proof("Area of the groin vault", measure(&stage.shapes, &groin)?.area, "mm²", groin_area);

    stage.step("Cloister vault", "Keep from each surface only what lies in the triangles of the other one instead.");
    let mut kept = common_sheet(&mut stage.shapes, &surface_x, &ends_of_y)?;
    kept.extend(common_sheet(&mut stage.shapes, &surface_y, &ends_of_x)?);
    let joined = join_sheets(&mut stage.shapes, &kept.iter().collect::<Vec<_>>())?;
    let cloister = one(stage, joined)?;
    stage.proof("Area of the cloister vault", measure(&stage.shapes, &cloister)?.area, "mm²", 8.0 * radius * radius);

    if windows {
        stage.step("Skylights", "Four upright square bars cut an opening into each web of the groin vault.");
        let half = radius * 0.15;
        let mut webs = Vec::new();
        for (surface, way, others) in [(&surface_x, Vec3::X, &ends_of_y), (&surface_y, Vec3::Y, &ends_of_x)] {
            let mut tools = vec![others.clone()];
            for side in [radius * 0.65, -radius * 0.65] {
                let middle = way * side + Vec3::Z * height;
                let low = middle - Vec3::new(half, half, 0.0);
                tools.push(block(&mut stage.shapes, low, middle + Vec3::new(half, half, radius + 5.0))?);
            }
            webs.extend(cut_sheet(&mut stage.shapes, surface, &tools.iter().collect::<Vec<_>>())?);
        }
        let joined = join_sheets(&mut stage.shapes, &webs.iter().collect::<Vec<_>>())?;
        groin = one(stage, joined)?;
    }

    stage.step("Pillars", "Four pillars under each vault, joined with a floor slab to one solid.");
    let gap = radius + 14.0;
    for (name, sheet, look, x) in
        [("Groin vault", groin, Look::Yellow, -gap), ("Cloister vault", cloister, Look::Red, gap)]
    {
        let mut parts = vec![block(
            &mut stage.shapes,
            Vec3::new(x - radius - POST, -radius - POST, -6.0),
            Vec3::new(x + radius + POST, radius + POST, 0.0),
        )?];
        for (a, b) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let corner = Vec3::new(x + a * radius, b * radius, 0.0);
            let low = corner - Vec3::new(POST / 2.0, POST / 2.0, 0.0);
            let high = corner + Vec3::new(POST / 2.0, POST / 2.0, height);
            parts.push(block(&mut stage.shapes, low, high)?);
        }
        let floor = echoes_kernel::join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
        stage.show(format!("Pillars under the {}", name.to_lowercase()), Look::Grey, floor)?;
        let sheet = shifted(stage, &sheet, Vec3::X * x)?;
        stage.show(name, look, sheet)?;
    }
    Ok(())
}

/// A half round surface around an axis in the x-y plane, seen as an arch that runs along `way`.
fn barrel(stage: &mut Stage, way: Vec3, side: Vec3, radius: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::ZERO, x: side, y: Vec3::Z, z: way };
    let half = border([arc(Vec3::ZERO, radius, 0.0, PI)]);
    let step = Extrude { place, borders: &[half], start: -radius, end: radius, taper: [0.0; 2], solid: false };
    extrude(&mut stage.shapes, &step)
}

/// Two solids with a triangle as ground, that meet in the middle and open towards both ends of `way`.
fn wedges(stage: &mut Stage, way: Vec3, reach: f64, top: f64) -> Result<Body> {
    let across = Vec3::Z.cross(way);
    let mut both = Vec::new();
    for side in [1.0, -1.0] {
        let mut corners = [Vec3::ZERO, way * reach - across * reach, way * reach + across * reach];
        corners = corners.map(|p| p * side);
        let ground = crate::draw::polygon(&corners)?;
        both.push(crate::draw::raise(&mut stage.shapes, &crate::draw::level(-1.0), &[ground], top)?);
    }
    crate::draw::together(&both)
}

fn shifted(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    echoes_kernel::moved(&mut stage.shapes, body, &echoes_kernel::Matrix { origin: by, ..Matrix::IDENTITY })
}

/// The one body of a list that has to hang together. What `join_sheets` leaves of the corners where the arches start,
/// bodies of no area, is left out, see `made/faults/boolean.md`.
fn one(stage: &Stage, all: Vec<Body>) -> Result<Body> {
    let mut real = Vec::new();
    for body in all {
        // Some of them are so small that they cannot even be measured.
        if measure(&stage.shapes, &body).is_ok_and(|size| size.area > 1e-6) {
            real.push(body);
        }
    }
    let count = real.len();
    let body = real.pop().filter(|_| count == 1);
    body.ok_or_else(|| Error::broken(format!("the vault is {count} bodies and not one")))
}
