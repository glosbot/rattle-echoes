// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two rules for sketches that are only partly compared with Fusion: which way the axes run on a plane that was made
//! ([`sketch::upright`]), and in which order the areas are numbered ([`sketch::areas`]).
//!
//! Most programs depend on neither. They ask where the axes are before they draw, and look at every area before they
//! take one. So a session keeps what a program has asked, and the report names a rule only where the program relied on
//! it and no file of Fusion shows the case.

use crate::{AreaId, Session, SketchId, SketchNode};
use geom::Frame;
use num::{Result, Vec3};
use sketch::{Area, in_known_order};
use std::collections::BTreeSet;

/// What a program has asked of one sketch.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asked {
    /// Set while the axes are assumed and the program has neither asked for them nor drawn anything that depends on
    /// them. So many points were in the drawing from the beginning.
    axes_open: Option<usize>,
    /// The areas of which it knows the size, the place or the borders.
    seen: BTreeSet<u32>,
    /// The areas that it has made something of.
    used: BTreeSet<u32>,
}

const AXES: &str =
    "which way the axes of a sketch run on a turned plane, on one through points, across a path or on a side of a body";

impl Session {
    /// The program has put the sketch where it lies. From now on it matters whether it asks for the axes.
    pub fn place_sketch(&mut self, id: SketchId) -> Result<()> {
        let sketch = self.sketch_mut(id)?;
        sketch.asked.axes_open = (!are_shown(&sketch.place)).then_some(sketch.drawing.points.len());
        Ok(())
    }

    /// The program was told where the axes of the sketch are. What it draws lies right whichever way they run.
    pub fn tell_axes(&mut self, id: SketchId) -> Result<()> {
        self.sketch_mut(id)?.asked.axes_open = None;
        Ok(())
    }

    /// The program puts something into the sketch that lies differently with other axes.
    pub fn rely_on_axes(&mut self, id: SketchId) -> Result<()> {
        if self.sketch_mut(id)?.asked.axes_open.take().is_some() {
            self.report.assume(AXES);
        }
        Ok(())
    }

    /// The same after something was drawn. A circle around the origin of the sketch is the same with any axes.
    pub(crate) fn look_at_points(&mut self, id: SketchId) -> Result<()> {
        let sketch = self.sketch(id)?;
        let new = sketch.asked.axes_open.and_then(|first| sketch.drawing.points.get(first..)).unwrap_or_default();
        if new.iter().any(|point| point.length() > 1e-9) { self.rely_on_axes(id) } else { Ok(()) }
    }

    /// The program was told something about this area.
    pub fn see_area(&mut self, area: AreaId) -> Result<()> {
        self.sketch_mut(area.sketch)?.asked.seen.insert(area.index);
        Ok(())
    }

    /// The program makes something of this area.
    pub fn use_area(&mut self, area: AreaId) -> Result<()> {
        self.sketch_mut(area.sketch)?.asked.used.insert(area.index);
        Ok(())
    }

    /// Writes into the report in which sketches the order of the areas has decided. A program may still look at the
    /// other areas after it has used the first, so this is only known when it is done with the sketch.
    pub fn tell_order(&mut self) {
        let sketches = self.sketches.iter().filter(|sketch| sketch.alive);
        let rules: Vec<_> = sketches.filter_map(order_in_doubt).collect();
        rules.into_iter().for_each(|rule| self.report.assume(rule));
    }

    /// The same for one sketch whose areas are about to change.
    pub(crate) fn forget_areas(&mut self, id: SketchId) -> Result<()> {
        let sketch = self.sketch_mut(id)?;
        let rule = order_in_doubt(sketch);
        sketch.areas = None;
        sketch.asked.seen.clear();
        sketch.asked.used.clear();
        rule.into_iter().for_each(|rule| self.report.assume(rule));
        Ok(())
    }
}

/// Whether these are the axes of a plane of the origin, or a file of Fusion shows them.
fn are_shown(place: &Frame) -> bool {
    let turned = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [Vec3::Z, Vec3::new(sin, -cos, 0.0)]
    };
    let origin = [[Vec3::X, Vec3::Y], [Vec3::X, -Vec3::Z], [-Vec3::Z, Vec3::Y]];
    let made = [[-Vec3::X, Vec3::Y], turned(75.0), turned(85.0)];
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-9;
    origin.iter().chain(&made).any(|[x, y]| near(place.x, *x) && near(place.y, *y))
}

/// The rule that a sketch relies on when the program used an area and never looked at another one that it could have
/// meant as well.
fn order_in_doubt(sketch: &SketchNode) -> Option<String> {
    let (areas, asked) = (sketch.areas.as_ref()?, &sketch.asked);
    let is_new = |number: u32| !asked.seen.contains(&number) && !asked.used.contains(&number);
    let others: Vec<(usize, &Area)> = areas.iter().enumerate().filter(|(number, _)| is_new(*number as u32)).collect();
    let is_open = |used: &u32| {
        let Some(area) = areas.get(*used as usize) else { return false };
        // A program that has looked at the area may have taken it as the first one with so many borders.
        let is_alike = |other: &Area| !asked.seen.contains(used) || other.borders.len() == area.borders.len();
        let mut alike = others.iter().filter(|(_, other)| is_alike(other)).peekable();
        alike.peek().is_some() && {
            let known = in_known_order(areas, *used as usize);
            alike.any(|(number, _)| !known.contains(number))
        }
    };
    let name = &sketch.name;
    let is_in_doubt = asked.used.iter().any(is_open);
    is_in_doubt.then(|| format!("the order of the areas in the sketch '{name}', of which the design takes one"))
}
