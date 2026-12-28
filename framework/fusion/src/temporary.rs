// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::note_rough;
use crate::base::{class, numbers};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, call_class, number};
use crate::{
    App, BASE, BRepBody, Base, Error, Give, Item, Matrix3D, Object, OrientedBoundingBox3D, Point3D, Result, Take,
    Value, Vector3D,
};
use body::Body;
use design::{BodyId, Session};
use feature::{End, Extrude};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use std::f64::consts::TAU;

class!(
    /// Makes bodies that stand in no component, without history and without a name. `BRepBodies.add` puts a copy of one
    /// into a component. No feature takes a temporary body.
    TemporaryBRepManager: Base, TEMPORARY_BREP_MANAGER
);

pub static TEMPORARY_BREP_MANAGER: Class = table!(
    fusion,
    "TemporaryBRepManager",
    Some(&BASE),
    &[
        call("booleanOperation", &["targetBody", "toolBody", "booleanType"], |o, a| {
            TemporaryBRepManager::of(o).boolean_operation(&a.at(0)?, &a.at(1)?, a.at(2)?).give()
        }),
        call("copy", &["bRepEntity"], |o, a| TemporaryBRepManager::of(o).copy(&a.at::<Base>(0)?).give()),
        call("createBox", &["box"], |o, a| TemporaryBRepManager::of(o).create_box(&a.at(0)?).give()),
        call("createCylinderOrCone", &["pointOne", "pointOneRadius", "pointTwo", "pointTwoRadius"], |o, a| {
            TemporaryBRepManager::of(o).create_cylinder_or_cone(&a.at(0)?, a.at(1)?, &a.at(2)?, a.at(3)?).give()
        }),
        call(
            "createEllipticalCylinderOrCone",
            &[
                "pointOne",
                "pointOneMajorRadius",
                "pointOneMinorRadius",
                "pointTwo",
                "pointTwoMajorRadius",
                "majorAxisDirection"
            ],
            |o, a| TemporaryBRepManager::of(o)
                .create_elliptical_cylinder_or_cone(&a.at(0)?, a.at(1)?, a.at(2)?, &a.at(3)?, a.at(4)?, &a.at(5)?)
                .give(),
        ),
        call("createSphere", &["center", "radius"], |o, a| {
            TemporaryBRepManager::of(o).create_sphere(&a.at(0)?, a.at(1)?).give()
        }),
        call_class("get", &[], |_, app, _| TemporaryBRepManager::get(app).give()),
        call("transform", &["body", "transform"], |o, a| {
            TemporaryBRepManager::of(o).transform(&a.at(0)?, &a.at(1)?).give()
        }),
    ],
);

impl TemporaryBRepManager {
    /// The temporary body with the shape that `make` gives.
    fn made(&self, make: impl FnOnce(&mut Session) -> Result<Body>) -> Result<BRepBody> {
        let body = self.app()?.change(|session| {
            let shape = make(session)?;
            Ok(session.add_temporary_body(shape))
        })?;
        self.other(Item::Body(body))
    }

    /// Only a temporary body changes without a step of the history.
    fn temporary(&self, body: &BRepBody) -> Result<BodyId> {
        let id = body.body_id()?;
        if self.app()?.read(|session| Ok(session.body(id)?.temporary))? {
            return Ok(id);
        }
        Err(Error::refused(format!("{} is not a temporary body", body.name()?)))
    }

    /// The same manager at every call.
    pub fn get(app: &App) -> Result<TemporaryBRepManager> {
        Ok(TemporaryBRepManager::of(&Base::new::<TemporaryBRepManager>(app, Item::Design)))
    }

    /// Changes the target itself, which must be a temporary body. The tool can be any body; it counts where it is seen,
    /// and stays as it is. False when nothing would be left of the target, which then stays as it was.
    pub fn boolean_operation(
        &self,
        target_body: &BRepBody,
        tool_body: &BRepBody,
        boolean_type: BooleanTypes,
    ) -> Result<bool> {
        let (target, tool) = (self.temporary(target_body)?, tool_body.body_id()?);
        self.app()?.change(|session| {
            let tool = session.shape_at(tool, &tool_body.outwards(session)?)?;
            let old = session.body(target)?.shape.clone();
            let (kernel, shapes) = (&session.kernel, &session.shapes);
            let new = match boolean_type {
                BooleanTypes::DifferenceBooleanType => kernel.cut(shapes, &old, &[&tool])?,
                BooleanTypes::IntersectionBooleanType => kernel.intersect(shapes, &old, &tool)?,
                BooleanTypes::UnionBooleanType => kernel.join(shapes, &[&old, &tool])?,
            };
            if new.mesh.triangles.is_empty() {
                return Ok(false);
            }
            note_rough(session, &[&old, &tool], &new);
            session.change_body(target, new)?;
            Ok(true)
        })
    }

    /// Copies a body where it is seen, with the coordinates that its bounding box has too. The copy wears what was set
    /// on the body itself and on its faces, but nothing from the component around it.
    pub fn copy(&self, b_rep_entity: &impl Object) -> Result<BRepBody> {
        let Some(body) = BRepBody::cast(b_rep_entity) else {
            let entity = b_rep_entity.base();
            let class = entity.class().name;
            return Err(match entity.item() {
                Item::Face(..) | Item::Edge(..) | Item::Loop(..) => {
                    self.missing(&format!("a temporary copy of a {class}"), "fusion")
                }
                _ => Error::argument(format!("a {class} is not a body, a face, a loop or an edge")),
            });
        };
        let id = body.body_id()?;
        let copy = self.app()?.change(|session| {
            let shape = session.shape_at(id, &body.outwards(session)?)?;
            let copy = session.add_temporary_body(shape);
            session.dress_like(copy, id, true)?;
            Ok(copy)
        })?;
        self.other(Item::Body(copy))
    }

    /// The size of `box_` is that of the whole body, half of it on each side of the centre.
    pub fn create_box(&self, box_: &OrientedBoundingBox3D) -> Result<BRepBody> {
        let (along, across) = (box_.length_direction()?.cm()?.unit(), box_.width_direction()?.cm()?.unit());
        let directions = along.zip(across).filter(|(along, across)| along.dot(*across).abs() < 1e-6);
        let Some((along, across)) = directions else {
            return Err(Error::refused("the length and the width of a box are not at right angles"));
        };
        let place = Frame::new(box_.center_point()?.mm()?, along.cross(across), along);
        let place = place.expect("two directions at right angles make a frame");
        let size = Vec3::new(box_.length()?, box_.width()?, box_.height()?) * CM;
        self.made(|session| session.kernel.clone().cuboid(&mut session.shapes, &place, size))
    }

    /// Moves, turns, mirrors or evenly scales a temporary body itself.
    pub fn transform(&self, body: &BRepBody, transform: &Matrix3D) -> Result<bool> {
        let (id, matrix) = (self.temporary(body)?, transform.matrix_mm()?);
        self.app()?.change(|session| session.move_body(id, &matrix))?;
        Ok(true)
    }

    /// A radius of 0 gives a tip.
    pub fn create_cylinder_or_cone(
        &self,
        point_one: &Point3D,
        point_one_radius: f64,
        point_two: &Point3D,
        point_two_radius: f64,
    ) -> Result<BRepBody> {
        let bottom = End { centre: point_one.mm()?, radius: point_one_radius * CM };
        let top = End { centre: point_two.mm()?, radius: point_two_radius * CM };
        self.made(|session| session.kernel.clone().cone(&mut session.shapes, bottom, top))
    }

    /// A whole ball. A radius that is not above 0 is refused.
    pub fn create_sphere(&self, center: &Point3D, radius: f64) -> Result<BRepBody> {
        let center = center.mm()?;
        self.made(|session| session.kernel.clone().sphere(&mut session.shapes, center, radius * CM))
    }

    /// The minor radius at the second end follows from the other three. The minor radius may be the longer one. A cone over
    /// an ellipse is missing in the kernel.
    pub fn create_elliptical_cylinder_or_cone(
        &self,
        point_one: &Point3D,
        point_one_major_radius: f64,
        point_one_minor_radius: f64,
        point_two: &Point3D,
        point_two_major_radius: f64,
        major_axis_direction: &Vector3D,
    ) -> Result<BRepBody> {
        let (a, b) = (point_one_major_radius, point_one_minor_radius);
        if a == b {
            return self.create_cylinder_or_cone(point_one, a, point_two, point_two_major_radius);
        }
        let (from, to, along) = (point_one.mm()?, point_two.mm()?, major_axis_direction.cm()?);
        // The kernel wants to know the longer axis.
        let (long, short, along) = if a > b { (a, b, along) } else { (b, a, (to - from).cross(along)) };
        let (major, minor) = (long * CM, short * CM);
        if a != point_two_major_radius {
            let bottom = End { centre: from, radius: major };
            let top = End { centre: to, radius: major * point_two_major_radius / a };
            return self.made(|session| {
                session.kernel.clone().elliptical_cone(&mut session.shapes, bottom, top, along, minor)
            });
        }
        let Some(place) = Frame::new(from, to - from, along).filter(|_| minor > 0.0) else {
            return Err(Error::refused(format!("an elliptical cylinder with the radii {major} mm and {minor} mm")));
        };
        let ellipse = Curve::Ellipse { frame: Frame::WORLD, major, minor };
        let borders = [vec![(0, Segment { curve: ellipse, start: 0.0, end: TAU })]];
        let end = (to - from).length();
        let step = Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true };
        self.made(|session| session.kernel.clone().extrude(&mut session.shapes, &step))
    }
}

numbers!(
    BooleanTypes, BOOLEAN_TYPES, fusion {
        DifferenceBooleanType = 0,
        IntersectionBooleanType = 1,
        UnionBooleanType = 2,
    }
);
