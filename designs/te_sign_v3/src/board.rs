// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the layers have in common: each is cut out of a board between two heights, and most of them follow the silhouette
//! of the sign.

use crate::artwork::Size;
use crate::body::{Names, combine, only_body, prism};
use crate::layer::{draw, inward, plane_at, polygon, ring_profile, sketch_on, whole_profiles};
use crate::outline::outline;
use crate::plane::{Point, point_inside};
use crate::stack::WALL_WIDTH;
use cad::shared::Extrude;
use cad::*;

/// The silhouette of a sign.
#[derive(Clone, Debug)]
pub struct Silhouette {
    /// Its corners in millimetres, anticlockwise.
    pub corners: Vec<Point>,
    /// A point well within it. Fusion takes the side of a new loop from it.
    inside: Point,
}

impl Silhouette {
    /// The silhouette of a sign, of which a band as wide as the wall can be cut off.
    pub fn of(size: Size) -> Result<Silhouette> {
        Silhouette::with_room(size, 2.0 * WALL_WIDTH)
    }

    /// The silhouette, with a point in it that is at least `room` millimetres away from the border.
    pub fn with_room(size: Size, room: f64) -> Result<Silhouette> {
        let corners = outline(size);
        let inside = point_inside(&corners, room)?;
        Ok(Silhouette { corners, inside })
    }

    /// Draws the silhouette and a loop within it, everywhere `distance` away.
    #[track_caller]
    fn draw_with_loop(&self, sketch: &Sketch, z: f64, distance: f64) -> Result<Vec<SketchLine>> {
        let lines = draw(sketch, || polygon(sketch, &self.corners, z))?;
        inward(sketch, &lines, self.inside, z, distance)?;
        Ok(lines)
    }

    /// Draws only the loop within it. The silhouette is needed to make the loop and is deleted again.
    #[track_caller]
    fn draw_loop(&self, sketch: &Sketch, z: f64, distance: f64) -> Result<()> {
        for line in self.draw_with_loop(sketch, z, distance)? {
            line.delete_me()?;
        }
        Ok(())
    }
}

/// A board of the sign: from a plane at some height on, everywhere equally thick. What is cut out of it is called like
/// its sketch, with `_extrude` behind the name.
#[derive(Clone, Debug)]
pub struct Board {
    component: Component,
    plane: ConstructionPlane,
    /// The height of its rear face, at which its drawings are made.
    pub z: f64,
    /// How thick it is.
    pub thickness: f64,
}

impl Board {
    /// Makes the plane for its rear face.
    #[track_caller]
    pub fn new(component: &Component, name: &str, z: f64, thickness: f64) -> Result<Board> {
        let plane = plane_at(component, name, z)?;
        Ok(Board { component: component.clone(), plane, z, thickness })
    }

    /// Another board from the same plane on.
    pub fn as_thick_as(&self, thickness: f64) -> Board {
        Board { thickness, ..self.clone() }
    }

    /// The same board, whose drawings are made at another height than that of its rear face.
    pub fn drawn_at(&self, z: f64) -> Board {
        Board { z, ..self.clone() }
    }

    /// A new sketch on its rear face.
    #[track_caller]
    fn sketch(&self, name: &str) -> Result<Sketch> {
        sketch_on(&self.component, &self.plane, name)
    }

    #[track_caller]
    fn cut_out(&self, sketch: &str, area: &Profile, body: &str) -> Result<BRepBody> {
        let how = format!("{sketch}_extrude");
        only_body(&self.component.extrude_mm(area, self.thickness, Extrude::body(&how))?, body)
    }

    /// Cuts out a polygon. `what` says in a message what it is.
    #[track_caller]
    pub fn piece(&self, sketch: &str, corners: &[Point], body: &str, what: &str) -> Result<BRepBody> {
        let (drawing, feature) = (self.sketch(sketch)?, format!("{sketch}_extrude"));
        let names = Names { feature: &feature, body, what };
        prism(&self.component, &drawing, corners, self.z, self.thickness, names)
    }

    /// Cuts out what lies within the silhouette, `distance` away from it. `expected` begins the message for a drawing
    /// that has another number of areas than one.
    #[track_caller]
    pub fn within(
        &self,
        sketch: &str,
        silhouette: &Silhouette,
        distance: f64,
        body: &str,
        expected: &str,
    ) -> Result<BRepBody> {
        let drawing = self.sketch(sketch)?;
        silhouette.draw_with_loop(&drawing, self.z, distance)?;
        let areas = whole_profiles(&drawing)?;
        let [area] = areas.as_slice() else {
            return Err(Stop::runtime(format!("{expected}, found {}", areas.len())));
        };
        self.cut_out(sketch, area, body)
    }

    /// Cuts out the ring from the silhouette inwards, `width` wide.
    #[track_caller]
    pub fn rim(&self, sketch: &str, silhouette: &Silhouette, width: f64, body: &str, what: &str) -> Result<BRepBody> {
        let drawing = self.sketch(sketch)?;
        silhouette.draw_with_loop(&drawing, self.z, width)?;
        self.cut_out(sketch, &ring_profile(&drawing, what)?, body)
    }

    /// Cuts out the ring between two loops, which are so far within the silhouette.
    #[track_caller]
    pub fn ring(
        &self,
        sketch: &str,
        silhouette: &Silhouette,
        within: (f64, f64),
        body: &str,
        what: &str,
    ) -> Result<BRepBody> {
        self.cut_out(sketch, &self.ring_area(sketch, silhouette, within, what)?, body)
    }

    #[track_caller]
    fn ring_area(&self, sketch: &str, silhouette: &Silhouette, within: (f64, f64), what: &str) -> Result<Profile> {
        let drawing = self.sketch(sketch)?;
        silhouette.draw_loop(&drawing, self.z, within.0)?;
        silhouette.draw_loop(&drawing, self.z, within.1)?;
        ring_profile(&drawing, what)
    }

    /// Joins bodies into one; they are used up.
    #[track_caller]
    pub fn join(&self, body: &BRepBody, others: &[BRepBody]) -> Result<()> {
        combine(&self.component, body, others, FeatureOperations::JoinFeatureOperation, false)?;
        Ok(())
    }

    /// Leaves only what a body has in common with another one, which is used up.
    #[track_caller]
    pub fn trim(&self, body: &BRepBody, to: BRepBody) -> Result<()> {
        combine(&self.component, body, &[to], FeatureOperations::IntersectFeatureOperation, false)?;
        Ok(())
    }
}

/// Whether Fusion still knows a body and it encloses a volume.
#[track_caller]
pub fn is_sound(body: &BRepBody) -> Result<bool> {
    Ok(body.is_valid()? && body.is_solid()?)
}
