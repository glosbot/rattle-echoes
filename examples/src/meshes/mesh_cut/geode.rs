// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A geode from the collection: rough rock, a band of agate and crystals, sawn open with one plane.

use crate::meshes::mesh_boolean::facet::{ball, block, halves, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved, turn};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "geode",
    name: "Geode sawn open",
    about: "A stone with a hollow full of crystals, as a collector saws it open. One plane cuts the rock and the lining \
            with its crystals, and each half is a closed mesh that can be weighed or printed by itself.",
    look_at: "The two halves stand open: grey rock, white agate band, blue crystals, and flat cut faces where the saw \
              went. Move the saw to get a lid and a bowl, or add crystals.",
    variants: &["into two closed meshes"],
    settings: &[
        Setting::length("offset", "Saw to the side of the middle", 0.0, -8.0, 8.0),
        Setting::count("crystals", "Crystals", 34, 18, 48),
        Setting::length("band", "Thickness of the agate band", 3.0, 2.0, 4.5),
        Setting::angle("open", "How far the halves are swung open", 60.0, 40.0, 75.0),
    ],
    build,
};

const HOLLOW: f64 = 21.0;

/// A rough skin: a few fixed waves over the directions.
fn rough(d: Vec3) -> f64 {
    let a = (4.0 * d.x + 2.0 * d.y).sin() * (3.0 * d.z - 1.0).cos();
    let b = (7.0 * d.y - 3.0 * d.z + 1.0).sin() * (6.0 * d.x + 0.5).sin();
    1.0 + 0.09 * a + 0.06 * b
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let band = values.number("band")?;
    stage.step("Rock and lining", "A rough ball, a band inside it and a hollow, all three of flat triangles.");
    let shapes = &mut stage.shapes;
    let outside = ball(shapes, Vec3::ZERO, 2, |d| 32.0 * rough(d))?;
    let middle = ball(shapes, Vec3::ZERO, 2, |d| (HOLLOW + band) * (1.0 + 0.4 * (rough(d) - 1.0)))?;
    let hollow = ball(shapes, Vec3::ZERO, 2, |d| HOLLOW * (1.0 + 0.4 * (rough(d) - 1.0)))?;
    let rock = cut(shapes, &outside, &[&middle])?;
    let shell = cut(shapes, &middle, &[&hollow])?;

    stage.step("Crystals", "Six-sided crystals with a point grow inwards from the band and are joined with it.");
    let count = values.count("crystals")?;
    let mut all = vec![shell];
    for i in 0..count {
        // Spread evenly over the ball by the golden angle.
        let z = 1.0 - (2.0 * f64::from(i) + 1.0) / f64::from(count);
        let turned = 2.399_963 * f64::from(i);
        let flat = (1.0 - z * z).sqrt();
        let d = Vec3::new(flat * turned.cos(), flat * turned.sin(), z);
        let size = 0.8 + 0.2 * (5.3 * f64::from(i)).sin();
        all.push(crystal(&mut stage.shapes, d, HOLLOW * (1.0 + 0.4 * (rough(d) - 1.0)), size)?);
    }
    let bodies: Vec<&Body> = all.iter().collect();
    let lining = join(&stage.shapes, &bodies)?;
    stage.before("Lining with all crystals", lining.clone())?;

    stage.step("Saw", "One plane goes through rock, agate and crystals: two closed meshes each.");
    let offset = values.number("offset")?;
    let origin = Vec3::X * offset;
    let plane = Frame { origin, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let saw = block(&mut stage.shapes, Vec3::new(offset - 0.2, -38.0, -38.0), Vec3::new(offset + 0.2, 38.0, 38.0))?;
    stage.tool("Cutting plane", saw)?;
    let mut layers = Vec::new();
    for (name, body) in [("rock", &rock), ("lining", &lining)] {
        let parts = halves(&mut stage.shapes, body, &plane)?;
        let [whole, back, front] =
            [body, &parts[0], &parts[1]].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
        stage.proof(format!("Both halves of the {name}"), back? + front?, "mm³", whole?);
        for half in &parts {
            half.mesh.check().map_err(Error::broken)?;
        }
        layers.push(parts);
    }

    stage.step("Open", "The halves are swung apart so that one looks into both.");
    let open = values.angle("open")?;
    for (side, word) in [(0usize, "left"), (1, "right")] {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let round = turn(&Axis { origin, direction: Vec3::Z }, sign * open)?;
        let to = Matrix { origin: Vec3::X * (sign * 30.0 - offset), ..Matrix::IDENTITY };
        let [rock, lining] = [0, 1].map(|layer| {
            let turned = moved(&mut stage.shapes, &layers[layer][side], &round)?;
            moved(&mut stage.shapes, &turned, &to)
        });
        let (rock, lining) = (rock?, lining?);
        stage.show(format!("Rock, {word}"), Look::Grey, rock)?;
        // The agate and the crystals are one mesh; here they get two colours by their distance from the middle.
        let centre = round.point(Vec3::ZERO) + to.origin;
        let agate = |m: Vec3| (m - centre).length() > HOLLOW * 0.93;
        let white = crate::meshes::mesh_boolean::facet::painted(&lining, |m, _| agate(m));
        let blue = crate::meshes::mesh_boolean::facet::painted(&lining, |m, _| !agate(m));
        stage.show(format!("Agate, {word}"), Look::White, white)?;
        stage.show(format!("Crystals, {word}"), Look::Blue, blue)?;
    }
    stage.note("Triangles of the rock", rock.mesh.triangles.len() as f64, "");
    stage.note("Triangles of the lining", lining.mesh.triangles.len() as f64, "");
    Ok(())
}

/// A crystal that stands on the wall of the hollow and points to the middle.
fn crystal(shapes: &mut Shapes, d: Vec3, wall: f64, size: f64) -> Result<Body> {
    let ring = |along: f64, r: f64| -> Vec<Vec3> {
        (0..6)
            .map(|i| {
                let turn = TAU * f64::from(i) / 6.0;
                Vec3::new(r * size * turn.cos(), r * size * turn.sin(), along)
            })
            .collect()
    };
    let length = 9.5 * size * size;
    let upright = rings(shapes, &[ring(0.0, 4.0), ring(length, 3.3), vec![Vec3::Z * (length + 4.6 * size)]])?;
    let Some(x) = d.cross(if d.z.abs() < 0.9 { Vec3::Z } else { Vec3::X }).unit() else { return Ok(upright) };
    // Its axis points inwards, its foot sinks a little into the band.
    let matrix = Matrix { x, y: (-d).cross(x), z: -d, origin: d * (wall + 0.9) };
    moved(shapes, &upright, &matrix)
}
