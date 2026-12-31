// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An old bracket as a scanner sees it, smoothed two ways: gently, and with flat sides and crisp edges again.

use super::netted::{netted, noisy};
use crate::draw::{at, polygon, raise};
use crate::meshes::mesh_boolean::facet::{ngon, prism};
use crate::meshes::mesh_repair::skin::volume;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::even::{Even, even};
use echoes_kernel::meshes::smooth::{Smooth, Way, smooth};
use echoes_kernel::{Body, Frame, Mesh, Result, Shapes, Vec3, cut};

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Scanned angle bracket",
    about: "A bracket with two bores, scanned with a rough surface. Gentle smoothing takes the grain away and keeps the \
            form as it is; the way for flat sides also makes its faces flat and its edges crisp. Volume stays.",
    look_at: "From left to right: the scan, smoothed gently, smoothed for flat sides. Compare the flat faces, the \
              edges and the bores. More noise shows the difference more clearly.",
    variants: &["smoother surface"],
    settings: &[
        Setting::length("noise", "Noise of the scanner", 0.8, 0.5, 1.0),
        Setting::count("rounds", "Rounds of smoothing", 8, 5, 11),
        Setting::angle("sharp", "Sides differ from this angle on", 40.0, 30.0, 55.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step(
        "Bracket",
        "A flat foot and a wall, each with a bore, covered with even triangles with sides of about 4 mm.",
    );
    let clean = bracket(&mut stage.shapes)?;
    let clean = even(&clean.mesh, &Even { finest: 3.0, sharp: 20f64.to_radians(), ..Even::new(5.5, 0.6) })?.mesh;
    let shown = netted(&mut stage.shapes, &clean)?;
    stage.before("Bracket before scanning", shown)?;

    stage.step("Scan", "Every point moves in or out a little, as a scanner measures it.");
    let scan = noisy(&clean, values.number("noise")?);
    let shown = netted(&mut stage.shapes, &turned(&scan, -60.0))?;
    stage.show("Scan", Look::White, shown)?;

    let rounds = values.count("rounds")? as usize;
    let sharp = values.angle("sharp")?;
    let ways = [(Way::Gentle, "gently", Look::Blue, 0.0), (Way::Flats, "for flat sides", Look::Brass, 60.0)];
    for (way, name, look, x) in ways {
        stage.step(format!("Smoothed {name}"), "The points move, the triangles stay; every part gets its volume back.");
        let made = smooth(&scan, &Smooth { way, sharp, ..Smooth::new(rounds) })?;
        let shown = netted(&mut stage.shapes, &turned(&made.mesh, x))?;
        stage.show(format!("Smoothed {name}"), look, shown)?;
        stage.proof(format!("Volume after smoothing {name}"), volume(&made.mesh), "mm³", volume(&scan));
        stage.note(format!("Angle between triangles before, {name}"), made.rough[0].to_degrees(), "deg");
        stage.note(format!("Angle between triangles after, {name}"), made.rough[1].to_degrees(), "deg");
        stage.note(format!("Farthest a point moved, {name}"), made.moved, "mm");
    }
    Ok(())
}

/// The part turned a quarter, so that the wall with its bore faces the viewer, and shifted along x.
fn turned(mesh: &Mesh, x: f64) -> Mesh {
    let points = mesh.points.iter().map(|p| Vec3::new(p.y + x, -p.x, p.z)).collect();
    Mesh { points, ..mesh.clone() }
}

/// The side view of the angle, pushed 36 mm deep, and a bore of 11 mm through the foot and through the wall.
fn bracket(shapes: &mut Shapes) -> Result<Body> {
    let side = [at(0.0, 0.0), at(52.0, 0.0), at(52.0, 10.0), at(12.0, 10.0), at(12.0, 46.0), at(0.0, 46.0)];
    let upright = Frame { origin: Vec3::Y * 18.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let angle = raise(shapes, &upright, &[polygon(&side)?], 36.0)?;
    // Bores of sixteen flat strips, as a printer's file has them.
    let down = prism(shapes, &ngon(Vec3::new(34.0, 0.0, -2.0), 5.5, 16, 0.0), Vec3::Z * 14.0)?;
    let round = ngon(Vec3::ZERO, 5.5, 16, 0.0);
    let ring: Vec<Vec3> = round.iter().map(|p| Vec3::new(-2.0, p.x, 30.0 + p.y)).collect();
    let across = prism(shapes, &ring, Vec3::X * 16.0)?;
    cut(shapes, &angle, &[&down, &across])
}
