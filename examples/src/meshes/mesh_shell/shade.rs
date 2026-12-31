// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A folded lampshade: an open sheet of triangles gets a thickness and becomes a plate that can be printed.

use crate::draw::rod;
use crate::meshes::mesh_boolean::facet::{ball, halves, ngon, painted, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::{
    to_body::flat,
    wall::{Corners, Wall, wall},
};
use echoes_kernel::{Error, Frame, Matrix, Mesh, Result, Vec3, measure, moved};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "shade",
    name: "Folded lampshade from a sheet",
    about: "A lampshade is drawn as a surface without thickness: an open mesh of triangles with folds all around. A wall \
            of a given thickness inside it, outside it or on both sides makes it a plate with straight rims that can \
            be printed.",
    look_at: "The sheet on the left has no thickness, the lamp in the middle carries the plate made of it, and the half \
              on the right shows its section in red. Change the thickness, the side of the wall and the folds.",
    variants: &["wall of a given thickness inside or outside a mesh"],
    settings: &[
        Setting::length("wall", "Thickness of the wall", 1.5, 1.0, 3.0),
        Setting::choice("side", "Where the wall lies", &["on both sides", "outside", "inside"]),
        Setting::count("folds", "Folds", 10, 6, 14),
    ],
    build,
};

/// Heights and radii of the sheet's rings, from the lower rim to the upper one.
const PROFILE: [(f64, f64); 7] =
    [(70.0, 52.0), (80.0, 48.0), (90.0, 43.0), (100.0, 38.0), (110.0, 33.0), (120.0, 29.0), (130.0, 27.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thick, folds) = (values.number("wall")?, values.count("folds")?);
    stage.step("Sheet", "Rings of points with folds, joined by triangles: an open surface.");
    let sheet = sheet(folds);
    let shown = flat(&mut stage.shapes, &sheet, 1e-6)?;
    let at_left =
        moved(&mut stage.shapes, &shown, &Matrix { origin: Vec3::new(-125.0, 0.0, -70.0), ..Matrix::IDENTITY })?;
    stage.show("Sheet without thickness", Look::Grey, at_left)?;

    stage.step("Plate", "The sheet gets its wall, with straight rims at both open ends.");
    let how = match values.choice("side")? {
        "outside" => Wall::outside(thick, Corners::Round, 0.15),
        "inside" => Wall::inside(thick, 0.15),
        _ => Wall { inside: thick / 2.0, outside: thick / 2.0, corners: Corners::Round, within: 0.15 },
    };
    let made = wall(&sheet, &how)?;
    let plate = flat(&mut stage.shapes, &made.mesh, 1e-6)?;
    let sides = [made.outer, made.inner];
    for (name, far) in ["outside", "inside"].iter().zip(sides) {
        if let Some([low, high]) = far {
            stage.note(format!("Least distance of the skin {name}"), low, "mm");
            stage.note(format!("Largest distance of the skin {name}"), high, "mm");
        }
    }
    let volume = measure(&stage.shapes, &plate)?.volume;
    let area = measure(&stage.shapes, &shown)?.area;
    stage.note("Volume of the plate", volume, "mm³");
    stage.note("Area of the sheet times the thickness", area * thick, "mm³");
    plate.mesh.check().map_err(Error::broken)?;

    stage.step("Lamp", "The plate is set on a foot with a bulb and held by three spokes.");
    let shapes = &mut stage.shapes;
    let turned = |z: f64, r: f64| ngon(Vec3::Z * z, r, 32, 0.0);
    let foot = rings(shapes, &[turned(0.0, 34.0), turned(4.0, 34.0), turned(9.0, 8.0), turned(14.0, 4.0)])?;
    let stem = rod(shapes, Vec3::Z * 12.0, Vec3::Z * 122.0, 2.6)?;
    let bulb = ball(shapes, Vec3::Z * 92.0, 2, |_| 12.0)?;
    let mut spokes = Vec::new();
    // Each spoke ends in the middle of the plate.
    let middle = match values.choice("side")? {
        "outside" => thick / 2.0,
        "inside" => -thick / 2.0,
        _ => 0.0,
    };
    for i in 0..3 {
        let turn = TAU * f64::from(i) / 3.0;
        let way = Vec3::new(turn.cos(), turn.sin(), 0.0);
        let reach = radius(123.0, folds, turn) + middle;
        spokes.push(rod(shapes, way * 1.5 + Vec3::Z * 119.0, way * reach + Vec3::Z * 123.0, 1.0)?);
    }
    stage.show("Foot", Look::Black, foot)?;
    stage.show("Stem", Look::Steel, stem)?;
    stage.show("Bulb", Look::Yellow, bulb)?;
    for (i, spoke) in spokes.into_iter().enumerate() {
        stage.show(format!("Spoke {}", i + 1), Look::Steel, spoke)?;
    }
    stage.show("Lampshade", Look::White, plate.clone())?;

    stage.step("Section", "Half of the plate, beside the lamp, shows the thickness.");
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
    let [_, back] = halves(&mut stage.shapes, &plate, &plane)?;
    let to = Matrix { origin: Vec3::new(125.0, 0.0, -70.0), ..Matrix::IDENTITY };
    let back = moved(&mut stage.shapes, &back, &to)?;
    let section = |m: Vec3, n: Vec3| n.y < -0.999 && m.y.abs() < 1e-6;
    stage.show("Section of the plate", Look::Red, painted(&back, section))?;
    stage.show("Half of the plate", Look::White, painted(&back, |m, n| !section(m, n)))
}

/// The radius of a sheet's ring with its fold in a direction.
fn folded(radius: f64, folds: u32, turn: f64) -> f64 {
    radius * (1.0 + 0.07 * (f64::from(folds) * turn).cos())
}

/// The radius of the sheet at a height and in a direction.
fn radius(z: f64, folds: u32, turn: f64) -> f64 {
    let pair = PROFILE.windows(2).find(|pair| z <= pair[1].0).unwrap_or(&PROFILE[PROFILE.len() - 2..]);
    let (a, b) = (pair[0], pair[1]);
    folded(a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0), folds, turn)
}

fn sheet(folds: u32) -> Mesh {
    // Four points for each fold.
    let count = 4 * folds;
    let mut mesh = Mesh::default();
    for &(z, r) in &PROFILE {
        for i in 0..count {
            let turn = TAU * f64::from(i) / f64::from(count);
            let r = folded(r, folds, turn);
            mesh.points.push(Vec3::new(r * turn.cos(), r * turn.sin(), z));
        }
    }
    for k in 0..PROFILE.len() as u32 - 1 {
        for i in 0..count {
            let (a, b) = (k * count + i, k * count + (i + 1) % count);
            for t in [[a, b, b + count], [a, b + count, a + count]] {
                mesh.triangles.push(t);
                mesh.surfaces.push(0);
            }
        }
    }
    mesh
}
