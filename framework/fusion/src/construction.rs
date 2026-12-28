// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::entity::{flat, spot, straight};
use crate::path::way;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{Args, Attributes, BASE, Base, Error, Give, Item, Object, Occurrence, Result, ValueInput};
use design::ComponentId;
use geom::Frame;

class!(
    /// The planes that a model made in a component. The three through its origin are not among them.
    ConstructionPlanes: Base, CONSTRUCTION_PLANES
);

pub static CONSTRUCTION_PLANES: Class = table!(
    fusion,
    "ConstructionPlanes",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ConstructionPlanes::of(o).add(&a.at(0)?).give()),
        call("createInput", &["occurrenceForCreation?"], |o, a| {
            ConstructionPlanes::of(o).create_input(a.option::<Occurrence>(0)?.as_ref()).give()
        }),
        call("itemByName", &["name"], |o, a| ConstructionPlanes::of(o).item_by_name(&a.at::<String>(0)?).give())
    ],
);

impl ConstructionPlanes {
    /// What a plane needs before `add` makes it.
    pub fn create_input(&self, occurrence_for_creation: Option<&Occurrence>) -> Result<ConstructionPlaneInput> {
        let input: ConstructionPlaneInput = self.other(Item::no_fields())?;
        input.set_field("creationOccurrence", occurrence_for_creation.cloned())?;
        Ok(input)
    }

    /// Makes the plane.
    pub fn add(&self, input: &ConstructionPlaneInput) -> Result<ConstructionPlane> {
        let home = self.component_id()?;
        let place = input.place(home);
        let plane = self.app()?.change(|session| session.add_plane(home, place?))?;
        self.other(Item::Plane(plane))
    }
}

class!(ConstructionPlaneInput: Base, CONSTRUCTION_PLANE_INPUT);

pub static CONSTRUCTION_PLANE_INPUT: Class = table!(
    fusion,
    "ConstructionPlaneInput",
    Some(&BASE),
    &[
        get_set(
            "creationOccurrence",
            |o| ConstructionPlaneInput::of(o).creation_occurrence().give(),
            |o, a| ConstructionPlaneInput::of(o).set_creation_occurrence(&a.at(0)?),
        ),
        call("setByAngle", &["linearEntity", "angle", "planarEntity"], |o, a| {
            ConstructionPlaneInput::of(o).set_by_angle(&a.at::<Base>(0)?, &a.at(1)?, &a.at::<Base>(2)?).give()
        }),
        call("setByDistanceOnPath", &["pathEntity", "distance"], |o, a| ConstructionPlaneInput::of(o)
            .set_by_distance_on_path(&a.at::<Base>(0)?, &a.at(1)?)
            .give()),
        call("setByOffset", &["planarEntity", "offset"], |o, a| {
            ConstructionPlaneInput::of(o).set_by_offset(&a.at::<Base>(0)?, &a.at(1)?).give()
        }),
        call("setByThreePoints", &["pointEntityOne", "pointEntityTwo", "pointEntityThree"], |o, a| {
            ConstructionPlaneInput::of(o)
                .set_by_three_points(&a.at::<Base>(0)?, &a.at::<Base>(1)?, &a.at::<Base>(2)?)
                .give()
        })
    ],
);

impl ConstructionPlaneInput {
    fn place(&self, home: ComponentId) -> Result<Frame> {
        if self.creation_occurrence()?.is_some() {
            return Err(self.missing("ConstructionPlanes.add seen from an occurrence", "fusion"));
        }
        let Some((function, values)) = self.chosen()? else {
            return Err(Error::refused("the construction plane is not defined"));
        };
        let a = Args(values.iter().map(Some).collect());
        let app = self.app()?;
        match function.as_str() {
            "setByOffset" => {
                let distance = a.at::<ValueInput>(1)?.length(app)?;
                design::offset_plane(&flat(&a.at(0)?, home)?, distance)
            }
            "setByAngle" => {
                let angle = a.at::<ValueInput>(1)?.angle(app)?;
                design::plane_at_angle(&straight(&a.at(0)?, home)?, angle, &flat(&a.at(2)?, home)?)
            }
            "setByThreePoints" => {
                design::plane_through(spot(&a.at(0)?, home)?, spot(&a.at(1)?, home)?, spot(&a.at(2)?, home)?)
            }
            "setByDistanceOnPath" => design::plane_on_path(&way(&a.at(0)?, home)?, a.at::<ValueInput>(1)?.number(app)?),
            _ => Err(self.strange()),
        }
    }

    /// Parallel to a plane or a flat face, a distance along its normal.
    pub fn set_by_offset(&self, planar_entity: &impl Object, offset: &ValueInput) -> Result<bool> {
        self.choose("setByOffset", vec![planar_entity.as_value(), offset.as_value()])
    }

    /// Through a line, turned away from a plane.
    pub fn set_by_angle(
        &self,
        linear_entity: &impl Object,
        angle: &ValueInput,
        planar_entity: &impl Object,
    ) -> Result<bool> {
        self.choose("setByAngle", vec![linear_entity.as_value(), angle.as_value(), planar_entity.as_value()])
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

class!(ConstructionPlane: Base, CONSTRUCTION_PLANE);

pub static CONSTRUCTION_PLANE: Class = table!(
    fusion,
    "ConstructionPlane",
    Some(&BASE),
    &[
        get("attributes", |o| ConstructionPlane::of(o).attributes().give()),
        get("component", |o| ConstructionPlane::of(o).component().give()),
        call("deleteMe", &[], |o, _| ConstructionPlane::of(o).delete_me().give()),
        get("errorOrWarningMessage", |o| ConstructionPlane::of(o).error_or_warning_message().give()),
        get("geometry", |o| ConstructionPlane::of(o).geometry().give()),
        get("healthState", |o| ConstructionPlane::of(o).health_state().give()),
        get_set(
            "isLightBulbOn",
            |o| ConstructionPlane::of(o).is_light_bulb_on().give(),
            |o, a| ConstructionPlane::of(o).set_is_light_bulb_on(a.at(0)?)
        ),
        get_set(
            "name",
            |o| ConstructionPlane::of(o).name().give(),
            |o, a| ConstructionPlane::of(o).set_name(&a.at::<String>(0)?),
        ),
        get_set(
            "transform",
            |o| ConstructionPlane::of(o).transform().give(),
            |o, a| ConstructionPlane::of(o).set_transform(&a.at(0)?)
        )
    ],
);

impl ConstructionPlane {
    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }
}

class!(ConstructionAxis: Base, CONSTRUCTION_AXIS);

pub static CONSTRUCTION_AXIS: Class = table!(
    fusion,
    "ConstructionAxis",
    Some(&BASE),
    &[
        call("createForAssemblyContext", &["occurrence"], |o, a| ConstructionAxis::of(o)
            .create_for_assembly_context(&a.at(0)?)
            .give()),
        get_set(
            "isLightBulbOn",
            |o| ConstructionAxis::of(o).is_light_bulb_on().give(),
            |o, a| ConstructionAxis::of(o).set_is_light_bulb_on(a.at(0)?)
        ),
        get_set(
            "name",
            |o| ConstructionAxis::of(o).name().give(),
            |o, a| ConstructionAxis::of(o).set_name(&a.at::<String>(0)?)
        )
    ]
);

class!(ConstructionPoint: Base, CONSTRUCTION_POINT);

pub static CONSTRUCTION_POINT: Class = table!(
    fusion,
    "ConstructionPoint",
    Some(&BASE),
    &[get("geometry", |o| ConstructionPoint::of(o).geometry().give())]
);
