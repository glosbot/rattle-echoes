// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A school globe that opens: crust, mantle and core of facets, cut by one plane.

use crate::meshes::mesh_boolean::facet::{ball, block, halves, ngon, painted, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, measure, moved, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "globe",
    name: "Globe opened to show its layers",
    about: "A teaching globe of the earth in facets. One plane cuts the crust, the mantle and the core; each of the two \
            halves of every layer is a closed mesh, and the halves are swung open like a book.",
    look_at: "The flat cut faces show the thickness of each layer: brown crust, red mantle, yellow core. Move the plane \
              to one side or tilt it, and see how the two halves and their cut faces change.",
    variants: &["into two closed meshes"],
    settings: &[
        Setting::length("offset", "Plane to the side of the middle", 0.0, -9.0, 9.0),
        Setting::angle("tilt", "Tilt of the plane", 0.0, -25.0, 25.0),
        Setting::angle("open", "How far the halves are swung open", 42.0, 25.0, 70.0),
    ],
    build,
};

const SEA: f64 = 30.0;
const CRUST: f64 = 26.0;
const CORE: f64 = 13.0;

/// Where there is land: a fixed wave over the directions, above zero on the continents.
fn land(d: Vec3) -> f64 {
    let one = (3.1 * d.x + 1.0).sin() * (2.7 * d.y - 0.5).sin() + (3.6 * d.z + 0.3).sin() * 0.6;
    one + 0.45 * (6.0 * d.x - 4.0 * d.z).sin() * (5.0 * d.y + 2.0).cos() - 0.12
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Three balls of facets", "An outer ball with hills where there is land, and two smaller balls inside.");
    let shapes = &mut stage.shapes;
    let outer = ball(shapes, Vec3::ZERO, 3, |d| SEA + 2.2 * land(d).clamp(0.0, 0.8))?;
    let inner = ball(shapes, Vec3::ZERO, 2, |_| CRUST)?;
    let core = ball(shapes, Vec3::ZERO, 2, |_| CORE)?;
    let crust = cut(shapes, &outer, &[&inner])?;
    let mantle = cut(shapes, &inner, &[&core])?;
    stage.before("Globe before the cut", outer)?;

    stage.step("Cut with a plane", "One plane parts each layer into two closed meshes.");
    let (offset, tilt) = (values.number("offset")?, values.angle("tilt")?);
    let normal = Vec3::new(tilt.cos(), 0.0, tilt.sin());
    let origin = Vec3::X * offset;
    let plane = Frame { origin, x: Vec3::Y, y: normal.cross(Vec3::Y), z: normal };
    let knife = block(&mut stage.shapes, Vec3::new(-0.2, -36.0, -36.0), Vec3::new(0.2, 36.0, 36.0))?;
    let swung = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, -tilt)?;
    let knife = moved(&mut stage.shapes, &knife, &swung)?;
    let knife = moved(&mut stage.shapes, &knife, &Matrix { origin, ..Matrix::IDENTITY })?;
    stage.tool("Cutting plane", knife)?;

    let mut layers = Vec::new();
    for (name, body) in [("crust", &crust), ("mantle", &mantle), ("core", &core)] {
        let parts = halves(&mut stage.shapes, body, &plane)?;
        let [whole, back, front] =
            [body, &parts[0], &parts[1]].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
        stage.proof(format!("Both halves of the {name}"), back? + front?, "mm³", whole?);
        for half in &parts {
            half.mesh.check().map_err(Error::broken)?;
        }
        layers.push(parts);
    }

    stage.step(
        "Swing open",
        "Each half turns about an upright line in the plane, so both cut faces look at the viewer.",
    );
    let open = values.angle("open")?;
    for (side, word) in [(0usize, "left"), (1, "right")] {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        for (layer, (name, look)) in
            [("Crust", Look::Wood), ("Mantle", Look::Red), ("Core", Look::Yellow)].into_iter().enumerate()
        {
            let half = &layers[layer][side];
            let placed = swing(&mut stage.shapes, half, origin, sign * open, Vec3::X * (sign * 26.0))?;
            if layer > 0 {
                stage.show(format!("{name}, {word}"), look, placed)?;
                continue;
            }
            // The crust in three colours: sea, land, and the cut face with the inside.
            let skin = |middle: Vec3| middle.length() > 28.0 && plane.local(middle).z.abs() > 1e-4;
            let pieces = [
                ("Sea", Look::Blue, painted(half, |m, _| skin(m) && land(m * (1.0 / m.length())) <= 0.04)),
                ("Land", Look::Green, painted(half, |m, _| skin(m) && land(m * (1.0 / m.length())) > 0.04)),
                ("Crust, cut", Look::Wood, painted(half, |m, _| !skin(m))),
            ];
            for (part, look, sheet) in pieces {
                let placed = swing(&mut stage.shapes, &sheet, origin, sign * open, Vec3::X * (sign * 26.0))?;
                stage.show(format!("{part}, {word}"), look, placed)?;
            }
        }
    }
    stage.note("Triangles of the crust", crust.mesh.triangles.len() as f64, "");

    stage.step("Stand", "A round foot under each half.");
    for (side, x) in [("left", -38.0), ("right", 38.0)] {
        let shapes = &mut stage.shapes;
        let ring = |z: f64, r: f64| ngon(Vec3::new(x, 0.0, z), r, 16, 0.0);
        let foot = rings(shapes, &[ring(-42.0, 20.0), ring(-38.0, 20.0), ring(-36.0, 6.0), ring(-29.0, 4.0)])?;
        stage.show(format!("Foot, {side}"), Look::Black, foot)?;
    }
    Ok(())
}

/// Turns a half about the upright line through a point, then puts that point where the half is to stand.
fn swing(shapes: &mut Shapes, body: &Body, about: Vec3, angle: f64, to: Vec3) -> Result<Body> {
    let turned = turn(&Axis { origin: about, direction: Vec3::Z }, angle)?;
    let body = moved(shapes, body, &turned)?;
    moved(shapes, &body, &Matrix { origin: to - about, ..Matrix::IDENTITY })
}
