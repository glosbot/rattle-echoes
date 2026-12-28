// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::{apply, united};
use crate::base::class;
use crate::entity::straight;
use crate::feature::FEATURE;
use crate::outline::{Outline, outline, parts};
use crate::reach::named;
use crate::table::table;
use crate::table::{Class, call, get_set};
use crate::{
    Args, BASE, BRepBody, Base, Error, Feature, FeatureOperations, Give, Item, Object, Result, Value, ValueInput,
};
use feature::Revolve;
use std::f64::consts::TAU;

class!(RevolveFeatures: Base, REVOLVE_FEATURES);

pub static REVOLVE_FEATURES: Class = table!(
    fusion,
    "RevolveFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| RevolveFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["profile", "axis", "operation"], |o, a| {
            RevolveFeatures::of(o).create_input(&a.at::<Base>(0)?, &a.at::<Base>(1)?, a.at(2)?).give()
        }),
    ],
);

impl RevolveFeatures {
    /// The outline, its axis, and what happens with bodies that are there already.
    pub fn create_input(
        &self,
        profile: &impl Object,
        axis: &impl Object,
        operation: FeatureOperations,
    ) -> Result<RevolveFeatureInput> {
        let input: RevolveFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSolid", true)?;
        input.set_field("profile", profile.base().clone())?;
        input.set_field("axis", axis.base().clone())?;
        input.set_field("operation", operation)?;
        Ok(input)
    }

    /// Turns the outline around the axis.
    pub fn add(&self, input: &RevolveFeatureInput) -> Result<RevolveFeature> {
        let component = self.component_id()?;
        let parts = parts(&input.profile()?)?;
        let axis = straight(&input.axis()?, component)?;
        let [start, end] = input.angles()?;
        if (end - start).abs() < TAU - 1e-9 && matches!(parts[0].item(), Item::Face(..)) {
            // Nobody has seen to which side Fusion turns it.
            return Err(self.missing("revolving a face by less than a full turn", "feature"));
        }
        let (operation, solid) = (input.operation()?, input.is_solid()?);
        let participants = named(input.participant_bodies()?)?;

        let app = self.app()?;
        let (feature, tools) = app.change(|session| {
            let outlines = parts.iter().map(|part| outline(session, component, part));
            let outlines = outlines.collect::<Result<Vec<_>>>()?;
            // A positive angle leaves the first area along the normal of its sketch, on whichever side of the axis it
            // lies. For the kernel a positive angle is right-handed.
            let away = axis.direction.cross(outlines[0].centre - axis.origin);
            let way = if away.dot(outlines[0].place.z) < 0.0 { -1.0 } else { 1.0 };
            let mut tools = Vec::new();
            for Outline { place, borders, .. } in &outlines {
                let step = Revolve { place: *place, borders, axis, start: way * start, end: way * end, solid };
                tools.push(session.kernel.clone().revolve(&mut session.shapes, &step)?);
            }
            if solid {
                // Areas that share a border give one solid.
                tools = united(session, tools)?;
            }
            Ok((apply(session, component, "Revolve", &tools, operation, participants.as_deref())?, tools))
        })?;
        app.keep_tools(feature, tools);
        self.other(Item::Feature(feature))
    }
}

class!(RevolveFeatureInput: Base, REVOLVE_FEATURE_INPUT);

pub static REVOLVE_FEATURE_INPUT: Class = table!(
    fusion,
    "RevolveFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "axis",
            |o| RevolveFeatureInput::of(o).axis().give(),
            |o, a| RevolveFeatureInput::of(o).set_axis(&a.at::<Base>(0)?),
        ),
        get_set(
            "isSolid",
            |o| RevolveFeatureInput::of(o).is_solid().give(),
            |o, a| RevolveFeatureInput::of(o).set_is_solid(a.at(0)?),
        ),
        get_set(
            "operation",
            |o| RevolveFeatureInput::of(o).operation().give(),
            |o, a| RevolveFeatureInput::of(o).set_operation(a.at(0)?),
        ),
        get_set(
            "participantBodies",
            |o| RevolveFeatureInput::of(o).participant_bodies().give(),
            |o, a| RevolveFeatureInput::of(o).set_participant_bodies(&a.at::<Vec<BRepBody>>(0)?)
        ),
        get_set(
            "profile",
            |o| RevolveFeatureInput::of(o).profile().give(),
            |o, a| RevolveFeatureInput::of(o).set_profile(&a.at::<Base>(0)?),
        ),
        call("setAngleExtent", &["isSymmetric", "angle"], |o, a| {
            RevolveFeatureInput::of(o).set_angle_extent(a.at(0)?, &a.at(1)?).give()
        })
    ],
);

impl RevolveFeatureInput {
    /// `isSymmetric` turns half of the angle to each side.
    pub fn set_angle_extent(&self, is_symmetric: bool, angle: &ValueInput) -> Result<bool> {
        self.choose("setAngleExtent", vec![Value::Bool(is_symmetric), angle.as_value()])
    }

    /// Both ends, in radians from the plane of the profile.
    fn angles(&self) -> Result<[f64; 2]> {
        let Some((_, values)) = self.chosen()? else {
            return Err(Error::refused("the revolve has no extent"));
        };
        let values = Args(values.iter().map(Some).collect());
        let angle = values.at::<ValueInput>(1)?.angle(self.app()?)?;
        Ok(if values.at(0)? { [-angle / 2.0, angle / 2.0] } else { [0.0, angle] })
    }

    /// The outline that is moved.
    pub fn profile(&self) -> Result<Base> {
        self.field("profile")
    }

    /// Sets the outline that is moved.
    pub fn set_profile(&self, profile: &impl Object) -> Result<()> {
        self.set_field("profile", profile.base().clone())
    }

    /// The axis that it turns around.
    pub fn axis(&self) -> Result<Base> {
        self.field("axis")
    }

    /// Sets the axis that it turns around.
    pub fn set_axis(&self, axis: &impl Object) -> Result<()> {
        self.set_field("axis", axis.base().clone())
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }

    /// Whether the result is a solid, not a thin surface.
    pub fn is_solid(&self) -> Result<bool> {
        self.field("isSolid")
    }

    /// Sets whether the result is a solid, not a thin surface.
    pub fn set_is_solid(&self, is_solid: bool) -> Result<()> {
        self.set_field("isSolid", is_solid)
    }
}

class!(RevolveFeature: Feature, REVOLVE_FEATURE);

pub static REVOLVE_FEATURE: Class = table!(fusion, "RevolveFeature", Some(&FEATURE), &[]);
