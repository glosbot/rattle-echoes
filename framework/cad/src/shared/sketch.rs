// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sketches and what is drawn in them (`sketch_ops.py`).
//!
//! The original keeps the last sketch as the active one and draws in it. Here one draws in the sketch itself.

use crate::Result;
use crate::calls::*;

/// Makes sketches in one component.
#[derive(Clone, Debug)]
pub struct Sketcher {
    component: Component,
    sketches: Sketches,
}

impl Sketcher {
    /// `SketchOps(component)`
    #[track_caller]
    pub fn new(component: &Component) -> Result<Sketcher> {
        Ok(Sketcher { component: component.clone(), sketches: component.sketches()? })
    }

    /// `create_on_xy(name, z_offset)`: on the plane XY or, with an offset in millimetres, on a new plane above it. An
    /// empty name leaves Fusion's.
    #[track_caller]
    pub fn on_xy(&self, name: &str, z_offset_mm: f64) -> Result<Sketch> {
        let mut plane = self.component.x_y_construction_plane()?;
        if z_offset_mm != 0.0 {
            let planes = self.component.construction_planes()?;
            let input = planes.create_input()?;
            input.set_by_offset(&plane, &real(mm(z_offset_mm))?)?;
            plane = planes.add(&input)?;
            if !name.is_empty() {
                plane.set_name(&format!("{name}_Plane"))?;
            }
        }
        self.on(&plane, name)
    }

    /// `create_on_xz(name)`
    #[track_caller]
    pub fn on_xz(&self, name: &str) -> Result<Sketch> {
        self.on(&self.component.x_z_construction_plane()?, name)
    }

    /// `create_on_yz(name)`
    #[track_caller]
    pub fn on_yz(&self, name: &str) -> Result<Sketch> {
        self.on(&self.component.y_z_construction_plane()?, name)
    }

    /// `create_on_face(face, name)`, `create_on_plane(plane, name)`
    #[track_caller]
    pub fn on(&self, plane: &dyn Pass, name: &str) -> Result<Sketch> {
        let sketch = self.sketches.add(plane)?;
        if !name.is_empty() {
            sketch.set_name(name)?;
        }
        Ok(sketch)
    }
}

/// Lengths are in centimetres, except where the name says otherwise.
impl Sketch {
    /// `circle(x, y, radius)`
    #[track_caller]
    pub fn circle(&self, x: f64, y: f64, radius: f64) -> Result<SketchCircle> {
        self.sketch_curves()?.sketch_circles()?.add_by_center_radius(&point(x, y, 0.0), radius)
    }

    /// `circle_mm(x, y, radius)`
    #[track_caller]
    pub fn circle_mm(&self, x: f64, y: f64, radius: f64) -> Result<SketchCircle> {
        self.circle(mm(x), mm(y), mm(radius))
    }

    /// `line(x1, y1, x2, y2)`
    #[track_caller]
    pub fn line(&self, from: (f64, f64), to: (f64, f64)) -> Result<SketchLine> {
        let (from, to) = (point(from.0, from.1, 0.0), point(to.0, to.1, 0.0));
        self.sketch_curves()?.sketch_lines()?.add_by_two_points(&from, &to)
    }

    /// `rectangle(x, y, width, height)`, from its lower left corner.
    #[track_caller]
    pub fn rectangle(&self, x: f64, y: f64, width: f64, height: f64) -> Result<SketchLineList> {
        let (low, high) = (point(x, y, 0.0), point(x + width, y + height, 0.0));
        self.sketch_curves()?.sketch_lines()?.add_two_point_rectangle(&low, &high)
    }

    /// `rectangle_center_mm(x, y, width, height)`, around its centre.
    #[track_caller]
    pub fn rectangle_center_mm(&self, x: f64, y: f64, width: f64, height: f64) -> Result<SketchLineList> {
        let (x, y, width, height) = (mm(x), mm(y), mm(width), mm(height));
        self.rectangle(x - width / 2.0, y - height / 2.0, width, height)
    }

    /// `arc_by_3_points(x1, y1, x2, y2, x3, y3)`: from the first through the second to the third.
    #[track_caller]
    pub fn arc_by_3_points(&self, from: (f64, f64), through: (f64, f64), to: (f64, f64)) -> Result<SketchArc> {
        let [from, through, to] = [from, through, to].map(|(x, y)| point(x, y, 0.0));
        self.sketch_curves()?.sketch_arcs()?.add_by_three_points(&from, &through, &to)
    }

    /// `get_ring_profile()`: the first area with one hole. Without one it is the first area, as in the original.
    #[track_caller]
    pub fn ring_profile(&self) -> Result<Option<Profile>> {
        for profile in self.profiles()?.items()? {
            if profile.profile_loops()?.count()? == 2 {
                return Ok(Some(profile));
            }
        }
        self.profile(0)
    }

    /// `get_profile(index)`: None when there are not so many.
    #[track_caller]
    pub fn profile(&self, index: usize) -> Result<Option<Profile>> {
        if self.profiles()?.count()? > index { self.profiles()?.item(index).map(Some) } else { Ok(None) }
    }
}
