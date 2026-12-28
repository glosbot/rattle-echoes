// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::entity::{flat, lies_in, seen_in, spot};
use crate::geometry::to_cm;
use crate::table::table;
use crate::table::{Class, call, get_set};
use crate::{
    Args, BASE, BRepFace, Base, Component, ConstructionAxis, ConstructionPlane, ConstructionPlaneInput,
    ConstructionPlanes, ConstructionPoint, Error, FeatureHealthStates, Give, Item, Matrix3D, Object, Occurrence, Plane,
    Point3D, Result, ValueInput,
};
use design::ComponentId;
use feature::Axis;
use geom::Frame;
use num::Matrix;

class!(
    /// The axes that a model made in a component. The three through its origin are not among them.
    ConstructionAxes: Base, CONSTRUCTION_AXES
);

pub static CONSTRUCTION_AXES: Class = table!(
    fusion,
    "ConstructionAxes",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ConstructionAxes::of(o).add(&a.at(0)?).give()),
        call("createInput", &["occurrenceForCreation?"], |o, a| ConstructionAxes::of(o)
            .create_input(a.option::<Occurrence>(0)?.as_ref())
            .give())
    ]
);

impl ConstructionAxes {
    /// What an axis needs before `add` makes it.
    pub fn create_input(&self, occurrence_for_creation: Option<&Occurrence>) -> Result<ConstructionAxisInput> {
        let input: ConstructionAxisInput = self.other(Item::no_fields())?;
        input.set_field("creationOccurrence", occurrence_for_creation.cloned())?;
        Ok(input)
    }

    /// Makes the axis.
    pub fn add(&self, input: &ConstructionAxisInput) -> Result<ConstructionAxis> {
        let home = self.component_id()?;
        let line = input.line(home);
        let axis = self.app()?.change(|session| session.add_axis(home, line?))?;
        self.other(Item::Axis(axis))
    }
}

class!(ConstructionAxisInput: Base, CONSTRUCTION_AXIS_INPUT);

pub static CONSTRUCTION_AXIS_INPUT: Class = table!(
    fusion,
    "ConstructionAxisInput",
    Some(&BASE),
    &[
        get_set(
            "creationOccurrence",
            |o| ConstructionAxisInput::of(o).creation_occurrence().give(),
            |o, a| ConstructionAxisInput::of(o).set_creation_occurrence(&a.at(0)?)
        ),
        call("setByNormalToFaceAtPoint", &["face", "pointEntity"], |o, a| ConstructionAxisInput::of(o)
            .set_by_normal_to_face_at_point(&a.at(0)?, &a.at::<Base>(1)?)
            .give()),
        call("setByTwoPlanes", &["planarEntityOne", "planarEntityTwo"], |o, a| ConstructionAxisInput::of(o)
            .set_by_two_planes(&a.at::<Base>(0)?, &a.at::<Base>(1)?)
            .give())
    ]
);

impl ConstructionAxisInput {
    fn line(&self, home: ComponentId) -> Result<Axis> {
        if self.creation_occurrence()?.is_some() {
            return Err(self.missing("ConstructionAxes.add seen from an occurrence", "fusion"));
        }
        let Some((function, values)) = self.chosen()? else {
            return Err(Error::refused("the construction axis is not defined"));
        };
        let a = Args(values.iter().map(Some).collect());
        match function.as_str() {
            "setByTwoPlanes" => design::axis_of_planes(&flat(&a.at(0)?, home)?, &flat(&a.at(1)?, home)?),
            "setByNormalToFaceAtPoint" => {
                let face: BRepFace = a.at(0)?;
                lies_in(&face, home)?;
                design::axis_across(face.geometry()?.exact()?, spot(&a.at(1)?, home)?)
            }
            _ => Err(self.strange()),
        }
    }

    /// The line where two planes cross.
    pub fn set_by_two_planes(&self, planar_entity_one: &impl Object, planar_entity_two: &impl Object) -> Result<bool> {
        self.choose("setByTwoPlanes", vec![planar_entity_one.as_value(), planar_entity_two.as_value()])
    }

    /// Through a point, at a right angle to a face.
    pub fn set_by_normal_to_face_at_point(&self, face: &BRepFace, point_entity: &impl Object) -> Result<bool> {
        self.choose("setByNormalToFaceAtPoint", vec![face.as_value(), point_entity.as_value()])
    }

    /// The occurrence in whose coordinates it is made, if one was named.
    pub fn creation_occurrence(&self) -> Result<Option<Occurrence>> {
        self.field("creationOccurrence")
    }

    /// Sets the occurrence in whose coordinates it is made, if one was named.
    pub fn set_creation_occurrence(&self, creation_occurrence: &Occurrence) -> Result<()> {
        self.set_field("creationOccurrence", creation_occurrence.clone())
    }
}

impl ConstructionAxis {
    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }

    /// Whether its light bulb in the browser is on. It can still be hidden by what it is in.
    pub fn is_light_bulb_on(&self) -> Result<bool> {
        let id = self.axis_id()?;
        self.app()?.read(|session| Ok(session.axis(id)?.visible))
    }

    /// Sets whether its light bulb in the browser is on.
    pub fn set_is_light_bulb_on(&self, is_light_bulb_on: bool) -> Result<()> {
        let id = self.axis_id()?;
        self.app()?.change(|session| {
            session.axis_mut(id)?.visible = is_light_bulb_on;
            Ok(())
        })
    }

    /// The same axis, seen through an occurrence of its component.
    pub fn create_for_assembly_context(&self, occurrence: &Occurrence) -> Result<ConstructionAxis> {
        Ok(ConstructionAxis::of(&seen_in(self, occurrence)?))
    }
}

impl ConstructionPlane {
    /// In millimetres.
    fn place(&self) -> Result<Frame> {
        let id = self.plane_id()?;
        self.app()?.read(|session| Ok(session.plane(id)?.place))
    }

    /// The component that it is in.
    pub fn component(&self) -> Result<Component> {
        let id = self.plane_id()?;
        let component = self.app()?.read(|session| Ok(session.plane(id)?.component))?;
        self.other(Item::Component(component))
    }

    /// The endless plane that it stands for.
    pub fn geometry(&self) -> Result<Plane> {
        self.not_through("ConstructionPlane.geometry")?;
        Ok(Plane::on(self.place()?))
    }

    /// Where it stands and how it is turned.
    pub fn transform(&self) -> Result<Matrix3D> {
        self.not_through("ConstructionPlane.transform")?;
        let Frame { origin, x, y, z } = self.place()?;
        Ok(Matrix3D::from_cm(Matrix { x, y, z, origin: to_cm(origin) }))
    }

    /// Sets where it stands and how it is turned. Missing here: it ends the build.
    pub fn set_transform(&self, _transform: &Matrix3D) -> Result<()> {
        Err(self.missing("setting ConstructionPlane.transform", "fusion"))
    }

    /// Takes it out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }

    /// What is wrong with it, or nothing when it is fine.
    pub fn error_or_warning_message(&self) -> Result<String> {
        self.thing_name()?;
        Ok(String::new())
    }

    /// A plane that cannot be made is refused, so those that are there are healthy.
    pub fn health_state(&self) -> Result<FeatureHealthStates> {
        self.thing_name()?;
        Ok(FeatureHealthStates::HealthyFeatureHealthState)
    }

    /// Whether its light bulb in the browser is on. It can still be hidden by what it is in.
    pub fn is_light_bulb_on(&self) -> Result<bool> {
        let id = self.plane_id()?;
        self.app()?.read(|session| Ok(session.plane(id)?.visible))
    }

    /// Sets whether its light bulb in the browser is on.
    pub fn set_is_light_bulb_on(&self, is_light_bulb_on: bool) -> Result<()> {
        let id = self.plane_id()?;
        self.app()?.change(|session| {
            session.plane_mut(id)?.visible = is_light_bulb_on;
            Ok(())
        })
    }
}

impl ConstructionPlaneInput {
    /// The first point is its origin and the second lies on its x axis.
    pub fn set_by_three_points(
        &self,
        point_entity_one: &impl Object,
        point_entity_two: &impl Object,
        point_entity_three: &impl Object,
    ) -> Result<bool> {
        self.choose(
            "setByThreePoints",
            vec![point_entity_one.as_value(), point_entity_two.as_value(), point_entity_three.as_value()],
        )
    }

    /// Across a path. The distance runs from 0 at its start to 1 at its end.
    pub fn set_by_distance_on_path(&self, path_entity: &impl Object, distance: &ValueInput) -> Result<bool> {
        self.choose("setByDistanceOnPath", vec![path_entity.as_value(), distance.as_value()])
    }
}

impl ConstructionPlanes {
    /// The one with this name, if there is one.
    pub fn item_by_name(&self, name: &str) -> Result<Option<ConstructionPlane>> {
        let home = self.component_id()?;
        let found = self.app()?.read(|session| {
            let planes = &session.component(home)?.planes;
            Ok(planes.iter().copied().find(|id| session.plane(*id).is_ok_and(|plane| plane.name == name)))
        })?;
        found.map(|id| self.other(Item::Plane(id))).transpose()
    }
}

impl ConstructionPoint {
    /// Where it is.
    pub fn geometry(&self) -> Result<Point3D> {
        self.not_through("ConstructionPoint.geometry")?;
        let Item::ConstructionPoint(id) = *self.item() else {
            return Err(self.strange());
        };
        Ok(Point3D::from_mm(self.app()?.read(|session| Ok(session.point(id)?.place))?))
    }
}
