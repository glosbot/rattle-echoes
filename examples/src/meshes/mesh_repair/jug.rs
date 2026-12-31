// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scanned two-handled jug with holes in its skin, closed flat and closed round.

use super::skin::{add, borders, heap, placed, soup, volume};
use crate::draw::wires;
use crate::meshes::mesh_boolean::facet::{ngon, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::repair::{Holes, Repair, faults, repair};
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::{Mesh, Result, Shapes, Vec3};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "jug",
    name: "Scanned jug with holes",
    about: "A two-handled jug as a scanner leaves it: every triangle stands alone, some look inwards, some are there \
            twice, the handles go through the wall and the belly has holes. The repair makes one solid of it.",
    look_at: "From left to right: the scan with the hole rims in orange and turned triangles in blue, then closed flat, \
              then closed round. The yellow patches are the new triangles: flat ones leave facets, round ones bulge on.",
    variants: &["close holes, join points, turn triangles, remove doubles and self-crossings"],
    settings: &[
        Setting::count("holes", "Holes in the belly", 3, 1, 4),
        Setting::length("size", "Radius of the holes", 8.0, 5.0, 10.0),
        Setting::count("sides", "Corners around the jug", 48, 36, 60),
        Setting::count("turned", "Every how many triangles is turned", 9, 4, 20),
    ],
    build,
};

/// Height and radius of the belly from the foot to the lip, and of the inside back down.
const OUTSIDE: [(f64, f64); 10] = [
    (0.0, 15.0),
    (6.0, 23.0),
    (14.0, 29.0),
    (22.0, 32.0),
    (30.0, 31.0),
    (38.0, 26.0),
    (46.0, 17.0),
    (54.0, 12.0),
    (62.0, 12.0),
    (68.0, 16.0),
];
const INSIDE: [(f64, f64); 9] = [
    (68.0, 13.0),
    (60.0, 9.0),
    (52.0, 9.5),
    (44.0, 16.0),
    (32.0, 27.0),
    (20.0, 28.0),
    (9.0, 22.0),
    (6.0, 18.0),
    (4.0, 14.0),
];

/// The whole section of the wall, with soft curves between the given places (Catmull and Rom).
fn profile() -> Vec<(f64, f64)> {
    let mut all = vec![(0.0, 0.0)];
    for line in [&OUTSIDE[..], &INSIDE[..]] {
        let at = |i: usize| line[i.min(line.len() - 1)];
        for i in 0..line.len() - 1 {
            let [a, b, c, d] = [at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2)];
            for k in 0..3 {
                let t = f64::from(k) / 3.0;
                let spline = |a: f64, b: f64, c: f64, d: f64| {
                    let bend = (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t;
                    b + ((c - a) * t + bend) / 2.0
                };
                all.push((spline(a.0, b.0, c.0, d.0), spline(a.1, b.1, c.1, d.1)));
            }
        }
        all.push(at(line.len() - 1));
    }
    all.push((4.0, 0.0));
    all
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Scan", "The wall of the jug and two handles that go into it, as one list of loose triangles.");
    let sides = values.count("sides")?;
    let wall = wall(&mut stage.shapes, sides)?;
    let mut parts = vec![wall.clone()];
    for turn in [1.0, -1.0] {
        parts.push(handle(&mut stage.shapes, turn)?);
    }
    let whole = heap(&parts);
    let damaged = damaged(&whole, wall.triangles.len(), values)?;
    let found = faults(&damaged)?;
    stage.note("Points in the place of another", found.points as f64, "");
    stage.note("Triangles there twice", found.doubled as f64, "");
    stage.note("Triangles that look inwards", found.turned as f64, "");
    stage.note("Holes", found.holes.len() as f64, "");
    stage.note("Pairs of triangles that cross", found.crossings as f64, "");

    // The damage gave the turned ones the surface number 1.
    let shown = placed(&damaged, Vec3::X * -92.0);
    let good = soup(&mut stage.shapes, &shown, 0.0, |i| shown.surfaces[i] == 0)?;
    stage.show("Scan", Look::Copper, good)?;
    let bad = soup(&mut stage.shapes, &shown, 0.0, |i| shown.surfaces[i] == 1)?;
    stage.show("Turned triangles", Look::Blue, bad)?;
    let rims = wires(&mut stage.shapes, &borders(&shown)?, 1.4)?;
    stage.mark("Rims of the holes", rims)?;

    for (name, holes, x) in [("flat", Holes::Flat, 0.0), ("round", Holes::Smooth, 92.0)] {
        stage.step(
            format!("Closed {name}"),
            "Points joined, doubles dropped, triangles turned, holes closed and the handles made one with the wall.",
        );
        let (made, report) = repair(&damaged, &Repair { holes, ..Repair::default() })?;
        stage.note(format!("Holes closed {name}"), report.closed.len() as f64, "");
        stage.note(format!("Volume lost, closed {name}"), joined(&parts)? - volume(&made), "mm³");
        let made = placed(&made, Vec3::X * x);
        let body = flat(&mut stage.shapes, &made, 1e-6)?;
        stage.show(format!("Jug, closed {name}"), Look::Copper, body)?;
        // The repair gives new triangles surface numbers of their own, above those of the scan.
        let patch = soup(&mut stage.shapes, &made, 0.15, |i| made.surfaces[i] > 1)?;
        stage.show(format!("New triangles, {name}"), Look::Yellow, patch)?;
    }

    // A formula to prove the closing: a hole in the flat foot comes back exactly.
    let mut footless = wall.clone();
    let foot = |t: &[u32; 3]| t.iter().all(|&i| wall.points[i as usize].z == 0.0);
    footless.triangles.retain(|t| !foot(t));
    footless.surfaces.truncate(footless.triangles.len());
    let (closed, _) = repair(&footless, &Repair::default())?;
    let profile = profile();
    let share = f64::from(sides) / 2.0 * (TAU / f64::from(sides)).sin();
    let slices =
        profile.windows(2).map(|w| (w[1].0 - w[0].0) / 3.0 * (w[0].1.powi(2) + w[1].1.powi(2) + w[0].1 * w[1].1));
    stage.proof("Wall without its foot, closed", volume(&closed), "mm³", share * slices.sum::<f64>());
    Ok(())
}

/// The volume of the undamaged jug: the handles joined to the wall.
fn joined(parts: &[Mesh]) -> Result<f64> {
    let parts: Vec<&Mesh> = parts.iter().collect();
    Ok(volume(&echoes_kernel::meshes::unclean::join(&parts, echoes_kernel::meshes::unclean::Inside::Positive)?))
}

fn wall(shapes: &mut Shapes, sides: u32) -> Result<Mesh> {
    let ring = |&(z, r): &(f64, f64)| {
        if r == 0.0 { vec![Vec3::Z * z] } else { ngon(Vec3::Z * z, r, sides, 0.0) }
    };
    Ok(rings(shapes, &profile().iter().map(ring).collect::<Vec<_>>())?.mesh)
}

/// A round bent bar from the neck to the shoulder, to the right (`turn` 1) or the left (-1).
fn handle(shapes: &mut Shapes, turn: f64) -> Result<Mesh> {
    let along: Vec<Vec3> = (0..=14)
        .map(|i| {
            let a = PI * f64::from(i) / 14.0;
            let (x, z) = (11.0 + 2.0 * f64::from(i) + 14.0 * a.sin(), 57.0 - 1.5 * f64::from(i));
            Vec3::new(x.min(11.0 + 19.0 * a.sin() + 1.2 * f64::from(i)), 0.0, z + 7.0 * a.sin())
        })
        .collect();
    let mut sections = Vec::new();
    for (i, &p) in along.iter().enumerate() {
        let way = along[(i + 1).min(14)] - along[i.saturating_sub(1)];
        let way = way * (1.0 / way.length());
        let side = Vec3::Y.cross(way);
        let up = way.cross(side);
        let corner = |k: u32| {
            let a = TAU * f64::from(k) / 10.0;
            p + side * (3.0 * a.cos()) + up * (3.0 * a.sin())
        };
        sections.push((0..10).map(corner).collect::<Vec<_>>());
    }
    let bar = rings(shapes, &sections)?.mesh;
    // The left one is the right one turned half round the axis.
    Ok(Mesh { points: bar.points.iter().map(|p| Vec3::new(p.x * turn, p.y * turn, p.z)).collect(), ..bar })
}

/// The faults of a scan: holes in the belly, turned and doubled triangles. Surface 1 marks the turned ones.
fn damaged(whole: &Mesh, wall: usize, values: &Values) -> Result<Mesh> {
    let (count, size) = (values.count("holes")?, values.number("size")?);
    let every = values.count("turned")? as usize;
    let spots: Vec<Vec3> = [(-1.25, 24.0), (-2.35, 30.0), (-0.45, 15.0), (1.9, 26.0)]
        .iter()
        .take(count as usize)
        .map(|&(a, z): &(f64, f64)| Vec3::new(31.0 * a.cos(), 31.0 * a.sin(), z))
        .collect();
    let mut made = Mesh::default();
    for (i, t) in whole.triangles.iter().enumerate() {
        let [a, b, c] = t.map(|k| whole.points[k as usize]);
        let middle = (a + b + c) / 3.0;
        // Only the outside of the wall: it is the side that looks away from the axis.
        let outer = i < wall && (b - a).cross(c - a).dot(Vec3::new(middle.x, middle.y, 0.0)) > 0.0;
        if outer && spots.iter().any(|spot| (middle - *spot).length() < size) {
            continue;
        }
        if i % every == 0 {
            add(&mut made, [a, c, b], 1);
        } else {
            add(&mut made, [a, b, c], 0);
        }
        if i % 41 == 7 {
            add(&mut made, [b, c, a], u32::from(i % every == 0));
        }
    }
    Ok(made)
}
