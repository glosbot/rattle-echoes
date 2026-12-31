// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Parts and face groups of a mesh.

mod bearing_block;
mod planetary;
mod scanned_duck;

use crate::Example;
use crate::draw::line;
use echoes_kernel::meshes::{groups, to_body::flat};
use echoes_kernel::{Body, Mesh, Result, Shapes, Vec3, curve::Segment};

pub(super) const ABOUT: &str = "Takes a mesh apart: into the pieces that hang together, or into groups of triangles \
                                whose directions differ by less than an angle. Any of them can be taken out or away.";

pub(super) const EXAMPLES: &[Example] = &[planetary::EXAMPLE, bearing_block::EXAMPLE, scanned_duck::EXAMPLE];

/// Bodies as a file of triangles has them: one mesh that no longer knows of parts or faces.
fn as_file<'a>(bodies: impl IntoIterator<Item = &'a Mesh>) -> Mesh {
    let mut file = Mesh::default();
    for mesh in bodies {
        let first = file.points.len() as u32;
        file.points.extend(&mesh.points);
        file.triangles.extend(mesh.triangles.iter().map(|t| t.map(|i| i + first)));
    }
    file.surfaces = vec![0; file.triangles.len()];
    file
}

/// Some triangles of a mesh as a body with flat faces, moved by a way.
fn part(shapes: &mut Shapes, mesh: &Mesh, triangles: &[u32], way: Vec3) -> Result<Body> {
    let mut own = groups::only(mesh, triangles)?;
    own.points.iter_mut().for_each(|p| *p = *p + way);
    flat(shapes, &own, 1e-6)
}

/// The lines around some triangles, moved by a way.
fn border(mesh: &Mesh, triangles: &[u32], way: Vec3) -> Result<Vec<Segment>> {
    let mut lines = Vec::new();
    for ring in groups::borders(mesh, triangles)? {
        for (k, &from) in ring.iter().enumerate() {
            let to = ring[(k + 1) % ring.len()];
            lines.push(line(mesh.points[from as usize] + way, mesh.points[to as usize] + way)?);
        }
    }
    Ok(lines)
}

/// The groups with at least this area, and all others.
fn by_size(mesh: &Mesh, all: &[Vec<u32>], least: f64) -> Result<[Vec<Vec<u32>>; 2]> {
    let areas = groups::areas(mesh, all)?;
    let sized = all.iter().cloned().zip(areas);
    let (large, small): (Vec<_>, Vec<_>) = sized.partition(|(_, area)| *area >= least);
    Ok([large, small].map(|groups| groups.into_iter().map(|(group, _)| group).collect()))
}
