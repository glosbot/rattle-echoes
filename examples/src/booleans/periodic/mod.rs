// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that repeat or share their faces.

mod brick_wall;
mod composite;
mod concrete;
mod foam;
mod honeycomb;
mod trivet;

use crate::Stage;
use crate::draw::together;
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, measure, moved,
    split::partition::{Shared, common_face, with_common_faces},
};

pub(super) const ABOUT: &str = "Takes solids that touch and gives every pair of neighbours one common face with the \
                                same edges and the same net of triangles, as a simulation needs it. Or cuts one solid \
                                so that copies of it fit to each other without a gap: what sticks out on one side \
                                comes in on the other.";

pub(super) const EXAMPLES: &[crate::Example] =
    &[brick_wall::EXAMPLE, honeycomb::EXAMPLE, foam::EXAMPLE, composite::EXAMPLE, concrete::EXAMPLE, trivet::EXAMPLE];

/// How far a drawn common face stands in front of the face of the neighbour, so that it is seen.
const LIFT: f64 = 0.05;

/// Solids with common faces, and which faces those are.
struct Mesh {
    cells: Vec<Body>,
    shared: Vec<Shared>,
}

fn share(shapes: &mut Shapes, bodies: &[Body]) -> Result<Mesh> {
    let (cells, shared) = with_common_faces(shapes, &bodies.iter().collect::<Vec<_>>())?;
    Ok(Mesh { cells, shared })
}

impl Mesh {
    /// The area of all common faces, each counted once.
    fn common_area(&self, shapes: &mut Shapes) -> Result<f64> {
        let mut area = 0.0;
        for shared in &self.shared {
            let face = common_face(shapes, &self.cells[shared.bodies[0] as usize], shared)?;
            area += measure(shapes, &face)?.area;
        }
        Ok(area)
    }

    /// The faces that the neighbours of a cell have in common with it, as they stay behind when the cell is taken out.
    /// One surface body, a hair in front of the neighbours. Those for which `stays` says no are taken away too.
    fn prints(&self, shapes: &mut Shapes, cell: u32, stays: impl Fn(u32) -> bool) -> Result<Body> {
        let middle = measure(shapes, &self.cells[cell as usize])?.centre;
        let mut faces = Vec::new();
        for shared in self.shared.iter().filter(|shared| shared.bodies.contains(&cell)) {
            let other = shared.bodies[usize::from(shared.bodies[0] == cell)];
            if !stays(other) {
                continue;
            }
            let face = common_face(shapes, &self.cells[other as usize], shared)?;
            let way = middle - measure(shapes, &face)?.centre;
            let way = way.unit().unwrap_or(Vec3::Z) * LIFT;
            faces.push(moved(shapes, &face, &Matrix { origin: way, ..Matrix::IDENTITY })?);
        }
        together(&faces)
    }

    /// Notes how many common faces there are and their area, beside what counting by hand gives.
    fn prove(&self, stage: &mut Stage, faces: u32, area: f64) -> Result<()> {
        stage.proof("Common faces", self.shared.len() as f64, "", f64::from(faces));
        let found = self.common_area(&mut stage.shapes)?;
        stage.proof("Area of all common faces", found, "mm²", area);
        Ok(())
    }
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
