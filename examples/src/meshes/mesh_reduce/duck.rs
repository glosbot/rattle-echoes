// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scanned duck decoy on its way to the printer: smoothed, meshed evenly and then made light.

use super::netted::{euler, evenness, netted, noisy};
use crate::meshes::mesh_boolean::facet::ball;
use crate::meshes::mesh_repair::skin::{placed, volume};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::even::{Even, even};
use echoes_kernel::meshes::reduce::{Reduce, reduce};
use echoes_kernel::meshes::smooth::{Smooth, smooth};
use echoes_kernel::meshes::unclean::{Inside, join};
use echoes_kernel::{Error, Mesh, Result, Shapes, Vec3};

pub(super) const EXAMPLE: Example = Example {
    key: "duck",
    name: "Scanned duck decoy",
    about: "A carved duck as a hand scanner delivers it, prepared for printing in three steps: the grain goes, the net \
            becomes even, and then only as many triangles stay as the shape needs.",
    look_at: "At the back the scan and the smoothed duck, in front the even net and the light one. The volume stays \
              in the first step, the distance stays within the tolerance in the last.",
    variants: &["smoother surface", "even triangles", "fewer triangles within a tolerance"],
    settings: &[
        Setting::length("noise", "Noise of the scanner", 0.8, 0.5, 1.0),
        Setting::count("rounds", "Rounds of smoothing", 8, 4, 14),
        Setting::length("length", "Side of the even triangles", 4.0, 3.5, 5.5),
        Setting::length("tolerance", "Distance allowed to the light one", 0.4, 0.15, 0.8),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Scan", "Body, neck, head and bill in one net, each point a little off as the scanner saw it.");
    let carved = duck(&mut stage.shapes)?;
    let carved = even(&carved, &Even { finest: 1.2, ..Even::new(4.2, 0.7) })?.mesh;
    let scan = noisy(&carved, values.number("noise")?);
    show(stage, "Scan", Look::White, &scan, Vec3::new(-55.0, 55.0, 0.0))?;

    stage.step("Smoother surface", "The grain goes in a few rounds; the duck keeps its volume.");
    let rounds = values.count("rounds")? as usize;
    let calm = smooth(&scan, &Smooth { sharp: 60f64.to_radians(), ..Smooth::new(rounds) })?.mesh;
    show(stage, "Smoothed", Look::Wood, &calm, Vec3::new(55.0, 55.0, 0.0))?;

    stage.step("Even triangles", "Triangles of nearly one size, shorter only where the duck bends much.");
    let length = values.number("length")?;
    let evened = even(&calm, &Even { finest: 0.3 * length, ..Even::new(length, 0.5) })?;
    show(stage, "Even", Look::Green, &evened.mesh, Vec3::new(-55.0, -45.0, 0.0))?;

    stage.step("Fewer triangles", "For the printer: fewer triangles, none of the skin farther off than allowed.");
    let tolerance = values.number("tolerance")?;
    let light = reduce(&evened.mesh, &Reduce::within(tolerance))?;
    if light.apart.most() > 1.01 * tolerance {
        return Err(Error::broken("the light mesh lies farther away than allowed"));
    }
    show(stage, "Light", Look::Yellow, &light.mesh, Vec3::new(55.0, -45.0, 0.0))?;

    stage.proof("Volume after smoothing", volume(&calm), "mm³", volume(&scan));
    evenness(stage, "Smoothed", &calm)?;
    evenness(stage, "Even", &evened.mesh)?;
    stage.note("Triangles of the light duck", light.mesh.triangles.len() as f64, "");
    stage.note("Distance of the even net from the smoothed skin", evened.apart.most(), "mm");
    stage.note("Distance of the light net from the even one", light.apart.most(), "mm");
    stage.note("Volume of the light duck", volume(&light.mesh), "mm³");
    stage.proof("Points - sides + triangles of the light duck", euler(&light.mesh), "", 2.0);
    Ok(())
}

fn show(stage: &mut Stage, name: &str, look: Look, mesh: &Mesh, at: Vec3) -> Result<()> {
    let body = netted(&mut stage.shapes, &placed(mesh, at))?;
    stage.show(name, look, body)
}

/// Balls pressed to shape and joined: a body with a flat bottom and a raised tail, neck, head and bill.
fn duck(shapes: &mut Shapes) -> Result<Mesh> {
    let egg =
        |d: Vec3, a: f64, b: f64, c: f64| 1.0 / ((d.x / a).powi(2) + (d.y / b).powi(2) + (d.z / c).powi(2)).sqrt();
    let tail = Vec3::new(-0.85, 0.0, 0.53);
    let body = ball(shapes, Vec3::new(0.0, 0.0, 18.0), 3, |d| {
        let round = egg(d, 36.0, 23.0, 19.0) * (1.0 + 0.5 * d.dot(tail).max(0.0).powi(12));
        // Flat where it stands.
        if d.z < 0.0 { round.min(14.0 / -d.z) } else { round }
    })?;
    let neck = ball(shapes, Vec3::new(22.0, 0.0, 35.0), 2, |d| egg(d, 11.0, 10.0, 17.0))?;
    let head = ball(shapes, Vec3::new(27.0, 0.0, 50.0), 2, |d| egg(d, 14.0, 12.0, 11.5))?;
    let bill = ball(shapes, Vec3::new(41.0, 0.0, 47.0), 2, |d| egg(d, 12.0, 7.0, 3.6))?;
    join(&[&body.mesh, &neck.mesh, &head.mesh, &bill.mesh], Inside::Positive)
}
