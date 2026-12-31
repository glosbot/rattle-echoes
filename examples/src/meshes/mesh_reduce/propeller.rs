// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A boat propeller from a fine mesh, made light for a viewer: fewer triangles, never farther off than asked.

use super::netted::{euler, fine_net, netted};
use crate::meshes::mesh_repair::skin::{placed, volume};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::reduce::{Reduce, reduce};
use echoes_kernel::meshes::unclean::{Inside, join};
use echoes_kernel::{Error, Mesh, Result, Vec3};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "propeller",
    name: "Boat propeller made light",
    about: "A propeller with a bored hub, drawn with far more triangles than its shape needs. Flat parts of the skin \
            give up almost all of them, the curved blades keep what the tolerance asks for.",
    look_at: "Left the fine net, right the same propeller with fewer triangles. A larger tolerance makes it coarser; \
              the edges that bend more than the sharp angle stay lines.",
    variants: &["fewer triangles within a tolerance"],
    settings: &[
        Setting::length("tolerance", "Largest distance between the two skins", 0.5, 0.1, 0.6),
        Setting::angle("sharp", "Edges from this angle on stay", 40.0, 25.0, 60.0),
        Setting::count("blades", "Blades", 4, 3, 5),
        Setting::length("pitch", "Way of one turn", 80.0, 60.0, 110.0),
    ],
    build,
};

const HUB: f64 = 14.0;
const TIP: f64 = 60.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let tolerance = values.number("tolerance")?;
    stage.step("Fine propeller", "A bored hub and twisted blades of 2.2 to 4.6 mm, joined to one closed mesh.");
    let fine = propeller(values.count("blades")?, values.number("pitch")?)?;
    fine_net(stage, "Propeller, fine net", Look::Aluminium, &placed(&fine, Vec3::X * -68.0))?;

    stage.step("Fewer triangles", "Neighbouring points become one while no point of either skin moves too far.");
    let how = Reduce { sharp: values.angle("sharp")?, ..Reduce::within(tolerance) };
    let made = reduce(&fine, &how)?;
    if made.apart.most() > 1.01 * tolerance {
        return Err(Error::broken("the reduced mesh lies farther away than allowed"));
    }
    let shown = netted(&mut stage.shapes, &placed(&made.mesh, Vec3::X * 68.0))?;
    stage.show("Propeller, fewer triangles", Look::Brass, shown)?;

    stage.note("Triangles before", fine.triangles.len() as f64, "");
    stage.note("Triangles after", made.mesh.triangles.len() as f64, "");
    stage.note("Allowed distance", tolerance, "mm");
    stage.note("Largest distance, new skin from old", made.apart.there, "mm");
    stage.note("Largest distance, old skin from new", made.apart.back, "mm");
    stage.note("Volume before", volume(&fine), "mm³");
    stage.note("Volume after", volume(&made.mesh), "mm³");
    stage.proof("Points - sides + triangles stays", euler(&made.mesh), "", euler(&fine));
    Ok(())
}

fn propeller(blades: u32, pitch: f64) -> Result<Mesh> {
    let mut parts = vec![hub()];
    for blade in 0..blades {
        let turned = TAU * f64::from(blade) / f64::from(blades);
        let sections: Vec<Vec<Vec3>> = (0..=20).map(|i| section(f64::from(i) / 20.0, pitch, turned)).collect();
        parts.push(lofted(&sections));
    }
    let parts: Vec<&Mesh> = parts.iter().collect();
    join(&parts, Inside::Positive)
}

/// One section of a blade, bent round the axis at its radius: `t` runs from the hub to the tip.
fn section(t: f64, pitch: f64, turned: f64) -> Vec<Vec3> {
    let r = HUB - 3.0 + (TIP - HUB + 3.0) * t;
    let chord = 17.0 + 21.0 * (2.6 * t).sin() - 10.0 * t.powi(8);
    let lean = (pitch / (TAU * r)).atan();
    let half = 2.3 - 1.2 * t;
    let at = |s: f64, side: f64| {
        // Never thinner than 2.2 mm, also at the two edges of the blade.
        let n = side * (1.1 + (half - 1.1) * (1.0 - 4.0 * s * s)) + 0.07 * chord * (1.0 - 4.0 * s * s);
        let turn = turned + 0.35 * t * t + (s * chord * lean.cos() - n * lean.sin()) / r;
        Vec3::new(r * turn.cos(), r * turn.sin(), 11.0 + s * chord * lean.sin() + n * lean.cos())
    };
    const STEPS: u32 = 12;
    let along = |k: u32| f64::from(k) / f64::from(STEPS) - 0.5;
    let lower = (0..=STEPS).map(|k| at(along(k), -1.0));
    lower.chain((0..=STEPS).rev().map(|k| at(along(k), 1.0))).collect()
}

/// A closed skin over sections of one length that follow each other outwards. Each section runs along one side of the
/// blade and back along the other, so both ends are closed by a strip from side to side.
fn lofted(sections: &[Vec<Vec3>]) -> Mesh {
    let n = sections[0].len() as u32;
    let mut mesh = Mesh { points: sections.concat(), ..Mesh::default() };
    let at = |i: u32, k: u32| i * n + k % n;
    let last = sections.len() as u32 - 1;
    for i in 0..last {
        for k in 0..n {
            let [a, b, c, d] = [at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    for k in 0..n / 2 - 1 {
        let [a, b, c, d] = [k, k + 1, n - 2 - k, n - 1 - k];
        mesh.triangles.extend([[at(0, a), at(0, c), at(0, b)], [at(0, a), at(0, d), at(0, c)]]);
        mesh.triangles.extend([[at(last, a), at(last, b), at(last, c)], [at(last, a), at(last, c), at(last, d)]]);
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    if crate::meshes::mesh_repair::skin::volume(&mesh) < 0.0 {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    mesh
}

/// A hub with a bore of 10 mm and a rounded nose, turned from its section.
fn hub() -> Mesh {
    let profile = [
        (5.0, 0.0),
        (9.5, 0.0),
        (HUB, 0.0),
        (HUB, 7.0),
        (HUB, 15.0),
        (13.3, 20.0),
        (12.0, 23.5),
        (10.0, 26.0),
        (7.5, 27.5),
        (5.0, 28.0),
        (5.0, 14.0),
    ];
    const SIDES: usize = 64;
    let n = profile.len();
    let mut mesh = Mesh::default();
    for i in 0..SIDES {
        let turn = TAU * i as f64 / SIDES as f64;
        mesh.points.extend(profile.iter().map(|&(r, z): &(f64, f64)| Vec3::new(r * turn.cos(), r * turn.sin(), z)));
    }
    for i in 0..SIDES {
        for k in 0..n {
            let at = |i: usize, k: usize| ((i % SIDES) * n + k % n) as u32;
            let [a, b, c, d] = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
            mesh.surfaces.extend([0, 0]);
        }
    }
    if volume(&mesh) < 0.0 {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    mesh
}
