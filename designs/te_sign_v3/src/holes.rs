// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Round holes, which every layer has: one sketch and one cut for all holes of a kind in a body.

use crate::layer::{all_profiles, circle, draw, sketch_at};
use crate::plane::Point;
use cad::shared::Extrude;
use cad::*;

/// The holes of one kind. Lengths in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Holes<'a> {
    /// The name of their sketch. That of the cut has `_cut` behind it.
    pub name: &'a str,
    /// What they are, for a message.
    pub what: &'a str,
    /// The height at which they are drawn.
    pub z: f64,
    /// Their diameter.
    pub diameter: f64,
    /// How far they go from there to the front, below 0 to the back.
    pub depth: f64,
}

impl Holes<'_> {
    /// Cuts them into these bodies and into no other.
    #[track_caller]
    pub fn cut(&self, component: &Component, places: &[Point], bodies: &[BRepBody]) -> Result<()> {
        self.cut_from(self.name, component, places, bodies)
    }

    /// The same with another name for the sketch.
    #[track_caller]
    pub fn cut_from(&self, sketch: &str, component: &Component, places: &[Point], bodies: &[BRepBody]) -> Result<()> {
        let areas = self.draw(sketch, component, places)?;
        self.cut_drawn(component, &areas, bodies)
    }

    /// Draws them in a new sketch with this name.
    #[track_caller]
    pub fn draw(&self, sketch: &str, component: &Component, places: &[Point]) -> Result<ObjectCollection> {
        let sketch = sketch_at(component, sketch, self.z)?;
        draw(&sketch, || {
            places.iter().try_for_each(|at| circle(&sketch, *at, self.z, self.diameter / 2.0).map(|_| ()))
        })?;
        all_profiles(&sketch, self.what)
    }

    /// Cuts what was drawn into these bodies.
    #[track_caller]
    pub fn cut_drawn(&self, component: &Component, areas: &ObjectCollection, bodies: &[BRepBody]) -> Result<()> {
        component.extrude_mm(areas, self.depth, Extrude::cut(&format!("{}_cut", self.name)).within(bodies))?;
        Ok(())
    }
}
