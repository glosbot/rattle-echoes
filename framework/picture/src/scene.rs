// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a picture shows.

use body::{Body, Shapes};
use material::Look;
use num::{Error, Matrix, Result};

/// Bodies at their places, with their looks.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    /// The surfaces that the triangles of the bodies name.
    pub shapes: &'a Shapes,
    /// The looks that the items name by their number.
    pub looks: Vec<Look>,
    /// What stands in the scene.
    pub items: Vec<Item<'a>>,
}

/// A body at its place.
#[derive(Clone, Debug)]
pub struct Item<'a> {
    /// In its own coordinates, in millimetres.
    pub body: &'a Body,
    /// Where it stands. A place may move, turn, mirror, and enlarge evenly.
    pub place: Matrix,
    /// The number of its look in `Scene::looks`.
    pub look: usize,
    /// When some faces have looks of their own: the number of the look for each triangle of the body. Otherwise empty.
    pub own: Vec<usize>,
    /// How much it hides of what is behind it, whatever its look: from 1 for a common body down to 0 for one that nobody
    /// sees.
    pub opacity: f64,
}

impl Scene<'_> {
    /// Everything that the drawing relies on.
    pub(crate) fn check(&self) -> Result<()> {
        for item in &self.items {
            let mesh = &item.body.mesh;
            let known = |number: u32, count: usize| (number as usize) < count;
            if mesh.triangles.len() != mesh.surfaces.len()
                || !mesh.triangles.iter().flatten().all(|&point| known(point, mesh.points.len()))
                || !mesh.surfaces.iter().all(|&surface| known(surface, self.shapes.surfaces.len()))
            {
                return Err(Error::argument("a body of the scene names points or surfaces that are not there"));
            }
            if !item.own.is_empty() && item.own.len() != mesh.triangles.len() {
                return Err(Error::argument("a body of the scene has not as many looks as triangles"));
            }
            if item.look >= self.looks.len() || item.own.iter().any(|&look| look >= self.looks.len()) {
                return Err(Error::argument("a body of the scene names a look that is not there"));
            }
            if !(0.0..=1.0).contains(&item.opacity) {
                return Err(Error::argument("an opacity lies between 0 and 1"));
            }
            if item.place.even_scale().is_none() {
                return Err(Error::refused("a body that stands distorted in the scene cannot be drawn"));
            }
        }
        Ok(())
    }

    /// The number of the look of a triangle.
    pub(crate) fn look(&self, item: u32, triangle: u32) -> usize {
        let item = &self.items[item as usize];
        item.own.get(triangle as usize).copied().unwrap_or(item.look)
    }

    /// The number of the surface on which a triangle lies.
    pub(crate) fn surface(&self, item: u32, triangle: u32) -> u32 {
        self.items[item as usize].body.mesh.surfaces[triangle as usize]
    }
}
