// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Smallest distance.

mod desk_lamp;
mod drone_cage;
mod gear_pump;

use crate::Example;
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Topology, Vec3,
    measures::{Quantity, Thing, Tree, values_between},
    topology,
};

pub(super) const ABOUT: &str = "Tells how near two things come to each other, and at which two places. Things are whole \
    bodies, single faces, edges or points. Of flat faces and straight edges it also tells the angle between them, and of any two things the largest \
    distance.";

pub(super) const EXAMPLES: &[Example] = &[gear_pump::EXAMPLE, drone_cage::EXAMPLE, desk_lamp::EXAMPLE];

/// A body with everything that is needed to measure from it.
struct Known<'a> {
    body: &'a Body,
    topology: Topology,
    tree: Tree,
}

impl<'a> Known<'a> {
    fn new(shapes: &Shapes, body: &'a Body) -> Result<Known<'a>> {
        Ok(Known { body, topology: topology(shapes, body)?, tree: Tree::new(&body.mesh)? })
    }

    fn whole<'b>(&'b self, shapes: &'b Shapes) -> Thing<'b> {
        Thing::Body { shapes, mesh: &self.body.mesh, topology: &self.topology, tree: &self.tree }
    }

    fn face<'b>(&'b self, shapes: &'b Shapes, face: usize) -> Thing<'b> {
        Thing::Face { shapes, mesh: &self.body.mesh, topology: &self.topology, face }
    }
}

/// What the operation tells about two things: a distance with its two places, or an angle.
fn asked(one: &Thing, two: &Thing, what: Quantity) -> Result<(f64, [Vec3; 2])> {
    let here = Matrix::IDENTITY;
    let values = values_between([(one, &here), (two, &here)])?;
    let value = values.into_iter().find(|value| value.quantity == what);
    let value = value.ok_or_else(|| Error::broken("the two things do not have this value"))?;
    Ok((value.amount, value.points.unwrap_or([Vec3::ZERO; 2])))
}
