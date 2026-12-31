// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A climbing rock for a model: lumps that go through each other in one file, with a cave cut out and holds set on.

use crate::draw::wires;
use crate::meshes::mesh_boolean::facet::{ball, block, ngon, prism};
use crate::meshes::mesh_repair::skin::{crossings, heap, placed, soup, volume};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::meshes::unclean::{Inside, common, cut, join, touches};
use echoes_kernel::{Mesh, Result, Shapes, Vec3};

pub(super) const EXAMPLE: Example = Example {
    key: "boulder",
    name: "Climbing rock with a cave",
    about: "A rock for a model, made quickly from rough lumps that simply go through each other in one file. The exact \
            operations make one skin of it, trim its foot flat, and cut a cave through it with a tool that crosses itself.",
    look_at: "Left the file as it is, each lump in a colour and the crossings in orange. Right the finished rock: one skin \
              with three cave mouths and holds that fit its face. Let the overlaps become hollows and compare.",
    variants: &["meshes from files that are not clean"],
    settings: &[
        Setting::count("lumps", "Lumps", 9, 6, 11),
        Setting::length("cave", "Width of the cave", 18.0, 12.0, 23.0),
        Setting::count("holds", "Holds on the face", 16, 8, 24),
        Setting::choice("overlap", "Where two lumps overlap", &["is rock", "is hollow"]),
    ],
    build,
};

/// Centre and radius of each lump.
const LUMPS: [([f64; 3], f64); 11] = [
    ([-17.0, 0.0, 9.0], 22.0),
    ([17.0, 2.0, 10.0], 23.0),
    ([0.0, 4.0, 24.0], 22.0),
    ([-12.0, 3.0, 36.0], 17.0),
    ([10.0, 0.0, 44.0], 17.0),
    ([2.0, 2.0, 58.0], 13.0),
    ([29.0, -5.0, 4.0], 13.0),
    ([-31.0, -3.0, 3.0], 13.0),
    ([20.0, 5.0, 28.0], 14.0),
    ([-6.0, -8.0, 50.0], 11.0),
    ([-25.0, 6.0, 22.0], 13.0),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Lumps", "Rough balls pushed into each other, all in one list of triangles, as a quick model has them.");
    let count = values.count("lumps")? as usize;
    let mut lumps = Vec::new();
    for (number, &([x, y, z], radius)) in LUMPS.iter().take(count).enumerate() {
        let seed = number as f64;
        let rough = |d: Vec3| {
            let a = (4.0 * d.x + 2.0 * d.y + seed).sin() * (3.0 * d.z - seed).cos();
            let b = (6.0 * d.y - 4.0 * d.z + 2.0 * seed).sin() * (5.0 * d.x + 1.0).sin();
            radius * (1.0 + 0.11 * a + 0.09 * b)
        };
        lumps.push(ball(&mut stage.shapes, Vec3::new(x, y, z), 2, rough)?.mesh);
    }
    let file = heap(&lumps);
    stage.note("Pairs of triangles that cross", touches(&file)?.len() as f64, "");
    let left = placed(&file, Vec3::X * -92.0);
    for (kind, look) in [Look::Wood, Look::Grey, Look::Copper, Look::Aluminium].into_iter().enumerate() {
        let sheet = soup(&mut stage.shapes, &left, 0.0, |i| left.surfaces[i] as usize % 4 == kind)?;
        stage.show(format!("Lumps, colour {}", kind + 1), look, sheet)?;
    }
    let lines = wires(&mut stage.shapes, &crossings(&left)?, 0.7)?;
    stage.mark("Where the lumps cross", lines)?;

    stage.step("One skin", "The file is joined with itself, and what it has in common with a slab gets a flat foot.");
    let rule = if values.choice("overlap")? == "is hollow" { Inside::Odd } else { Inside::Positive };
    let joined = join(&[&file], rule)?;
    let slab = block(&mut stage.shapes, Vec3::new(-60.0, -40.0, 0.0), Vec3::new(60.0, 40.0, 90.0))?.mesh;
    let trimmed = common(&[&joined, &slab], Inside::Positive)?;

    stage.step("Cave", "Two passages in one mesh, which crosses itself, are cut out in one go.");
    let cave = values.number("cave")?;
    let tool = heap(&[passage(&mut stage.shapes, cave, false)?, passage(&mut stage.shapes, cave * 0.8, true)?]);
    let shown = flat(&mut stage.shapes, &tool, 1e-6)?;
    stage.tool("Cave tool", shown)?;
    let rock = cut(&trimmed, &[&tool], Inside::Positive)?;
    let taken = common(&[&trimmed, &tool], Inside::Positive)?;
    stage.proof("Volume of the rock", volume(&rock), "mm³", volume(&trimmed) - volume(&taken));
    stage.proof("Crossings left", touches(&rock)?.len() as f64, "", 0.0);
    stage.note("Triangles of the file", file.triangles.len() as f64, "");
    stage.note("Triangles of the rock", rock.triangles.len() as f64, "");
    let right = Vec3::X * 12.0;
    let body = flat(&mut stage.shapes, &placed(&rock, right), 1e-6)?;
    stage.show("Rock", Look::Grey, body)?;

    stage.step("Holds", "Each hold is a small knob with the rock cut out of it, so it sits exactly on the face.");
    holds(stage, &rock, values.count("holds")?, right)
}

/// A passage with a pointed arch, from front to back, or from the middle out to the right.
fn passage(shapes: &mut Shapes, width: f64, sideways: bool) -> Result<Mesh> {
    let half = width / 2.0;
    let arch = [(-half, -4.0), (half, -4.0), (half, width * 0.6), (half * 0.55, width), (0.0, width * 1.2)];
    let mirrored = [(-half * 0.55, width), (-half, width * 0.6)];
    let outline: Vec<Vec3> = arch
        .iter()
        .chain(&mirrored)
        .map(|&(a, z)| if sideways { Vec3::new(-3.0, a, z) } else { Vec3::new(a, -55.0, z) })
        .collect();
    let along = if sideways { Vec3::X * 63.0 } else { Vec3::Y * 110.0 };
    // Seen from the side to which it is pushed, the outline has to run counter-clockwise.
    let mut outline = outline;
    if !sideways {
        outline.reverse();
    }
    Ok(prism(shapes, &outline, along)?.mesh)
}

/// Knobs where a ray from the front meets the rock.
fn holds(stage: &mut Stage, rock: &Mesh, count: u32, by: Vec3) -> Result<()> {
    let looks = [Look::Red, Look::Yellow, Look::Blue, Look::Green];
    let mut groups: [Vec<Mesh>; 4] = Default::default();
    for i in 0..count {
        let x = -28.0 + 56.0 * (f64::from(i) * 0.618).fract();
        let z = 7.0 + 50.0 * (f64::from(i) + 0.5) / f64::from(count);
        let Some(y) = front(rock, x, z) else { continue };
        let ring = ngon(Vec3::ZERO, 2.3, 7, f64::from(i));
        let outline: Vec<Vec3> = ring.iter().map(|p| Vec3::new(x + p.x, y + 2.0, z + p.y)).collect();
        let knob = prism(&mut stage.shapes, &outline, Vec3::Y * -4.0)?.mesh;
        let fitted = cut(&knob, &[rock], Inside::Positive)?;
        if !fitted.triangles.is_empty() {
            groups[i as usize % 4].push(placed(&fitted, by));
        }
    }
    for (number, (knobs, look)) in groups.iter().zip(looks).enumerate() {
        if !knobs.is_empty() {
            let all: Vec<&Mesh> = knobs.iter().collect();
            let body = flat(&mut stage.shapes, &join(&all, Inside::Positive)?, 1e-6)?;
            stage.show(format!("Holds, colour {}", number + 1), look, body)?;
        }
    }
    Ok(())
}

/// The smallest y at which a line along y through (x, z) meets the mesh.
fn front(mesh: &Mesh, x: f64, z: f64) -> Option<f64> {
    let hit = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let area = (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x);
        let u = ((x - a.x) * (c.z - a.z) - (z - a.z) * (c.x - a.x)) / area;
        let v = ((b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x)) / area;
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then_some(a.y + (b.y - a.y) * u + (c.y - a.y) * v)
    };
    mesh.triangles.iter().filter_map(hit).min_by(f64::total_cmp)
}
