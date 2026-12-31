// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs share: a mesh shown with one flat face per triangle, scanner noise and notes about the triangles.

use crate::{Look, Stage};
use echoes_kernel::meshes::even::quality;
use echoes_kernel::{Body, Error, Frame, Mesh, Result, Shapes, Vec3, surface::Surface};
use std::collections::{BTreeMap, BTreeSet};

/// The mesh as a solid with one flat face for every triangle, so that one sees the net.
pub(super) fn netted(shapes: &mut Shapes, mesh: &Mesh) -> Result<Body> {
    mesh.check().map_err(Error::broken)?;
    Ok(Body { mesh: faceted(shapes, mesh)?, solid: true })
}

/// The viewer leaves the sides of a part with 3000 flat faces or more out, so a finer net is shown in open sheets of
/// fewer triangles each. One sees no difference: every side between two sheets is a side of the net.
pub(super) fn fine_net(stage: &mut Stage, name: &str, look: Look, mesh: &Mesh) -> Result<()> {
    mesh.check().map_err(Error::broken)?;
    for (number, some) in mesh.triangles.chunks(2900).enumerate() {
        let sheet = Mesh { triangles: some.to_vec(), surfaces: vec![0; some.len()], ..mesh.clone() };
        let mut body = Body { mesh: faceted(&mut stage.shapes, &sheet)?, solid: false };
        compact(&mut body.mesh);
        stage.show(format!("{name}, sheet {}", number + 1), look, body)?;
    }
    Ok(())
}

/// Drops the points that no triangle has.
fn compact(mesh: &mut Mesh) {
    let mut numbers = BTreeMap::new();
    let mut points = Vec::new();
    for corner in mesh.triangles.iter_mut().flatten() {
        *corner = *numbers.entry(*corner).or_insert_with(|| {
            points.push(mesh.points[*corner as usize]);
            points.len() as u32 - 1
        });
    }
    mesh.points = points;
}

fn faceted(shapes: &mut Shapes, mesh: &Mesh) -> Result<Mesh> {
    let mut surfaces = Vec::with_capacity(mesh.triangles.len());
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let flat = || Error::broken("a triangle without area");
        let x = (b - a).unit().ok_or_else(flat)?;
        let z = (b - a).cross(c - a).unit().ok_or_else(flat)?;
        surfaces.push(shapes.surfaces.len() as u32);
        shapes.surfaces.push(Surface::Plane { frame: Frame { origin: a, x, y: z.cross(x), z } });
    }
    Ok(Mesh { surfaces, ..mesh.clone() })
}

/// Moves every point of a closed mesh out or in by up to about `size`, as a scanner's noise does: fixed waves, much
/// shorter than the part, along the direction in which the skin looks there.
pub(super) fn noisy(mesh: &Mesh, size: f64) -> Mesh {
    let mut out = vec![Vec3::ZERO; mesh.points.len()];
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let across = (b - a).cross(c - a);
        t.iter().for_each(|&i| out[i as usize] = out[i as usize] + across);
    }
    let points = mesh.points.iter().zip(&out).map(|(p, n)| {
        let first = (2.9 * p.x + 1.7 * p.y + 0.6).sin() * (2.3 * p.y - 3.1 * p.z).cos();
        let second = (3.7 * p.z + 2.1 * p.x).sin() * (1.9 * p.x - 2.7 * p.y + 1.3).sin();
        n.unit().map_or(*p, |n| *p + n * (size * (0.7 * first + 0.5 * second)))
    });
    Mesh { points: points.collect(), ..mesh.clone() }
}

/// Points - sides + triangles of a closed mesh: 2 for a ball, 0 for a part with one hole through it.
pub(super) fn euler(mesh: &Mesh) -> f64 {
    let points: BTreeSet<u32> = mesh.triangles.iter().flatten().copied().collect();
    points.len() as f64 - 0.5 * mesh.triangles.len() as f64
}

/// Writes down how many triangles there are and how even they are.
pub(super) fn evenness(stage: &mut Stage, name: &str, mesh: &Mesh) -> Result<()> {
    let q = quality(mesh)?;
    stage.note(format!("{name}: triangles"), mesh.triangles.len() as f64, "");
    stage.note(format!("{name}: shortest side"), q.sides[0], "mm");
    stage.note(format!("{name}: longest side"), q.sides[1], "mm");
    stage.note(format!("{name}: smallest angle"), q.least.to_degrees(), "deg");
    stage.note(format!("{name}: usual smallest angle"), q.usual.to_degrees(), "deg");
    Ok(())
}
