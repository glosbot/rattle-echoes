// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::{apply, united};
use crate::base::{class, numbers};
use crate::feature::FEATURE;
use crate::loft::assume;
use crate::path::{outlines, way};
use crate::reach::named;
use crate::table::table;
use crate::table::{Class, call, get_set, number};
use crate::{
    BASE, BRepBody, Base, Error, Feature, FeatureOperations, Give, Item, Object, Path, Result, Take, Value, ValueInput,
};
use feature::Sweep;
use geom::{Curve, Frame, Segment};
use sketch::Border;
use std::f64::consts::TAU;

class!(SweepFeatures: Base, SWEEP_FEATURES);

pub static SWEEP_FEATURES: Class = table!(
    fusion,
    "SweepFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| SweepFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["profile", "path", "operation"], |o, a| {
            SweepFeatures::of(o).create_input(&a.at::<Base>(0)?, &a.at(1)?, a.at(2)?).give()
        }),
    ],
);

impl SweepFeatures {
    /// The outline, its path, and what happens with bodies that are there already.
    pub fn create_input(
        &self,
        profile: &impl Object,
        path: &Path,
        operation: FeatureOperations,
    ) -> Result<SweepFeatureInput> {
        let input: SweepFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSolid", true)?;
        input.set_field("profile", profile.base().clone())?;
        input.set_field("path", path.clone())?;
        input.set_field("operation", operation)?;
        input.set_field("orientation", SweepOrientationTypes::PerpendicularOrientationType)?;
        Ok(input)
    }

    /// Pulls the outline along the path.
    pub fn add(&self, input: &SweepFeatureInput) -> Result<SweepFeature> {
        let component = self.component_id()?;
        let app = self.app()?;
        let parts = outlines(&input.profile()?, component)?;
        let path = way(input.path()?.base(), component)?;
        let angle = |angle: Option<ValueInput>| angle.map_or(Ok(0.0), |angle| angle.angle(app));
        let (twist, taper) = (angle(input.twist_angle()?)?, angle(input.taper_angle()?)?);
        let keeps_direction = input.orientation()? == SweepOrientationTypes::ParallelOrientationType;
        let (solid, operation) = (input.is_solid()?, input.operation()?);
        let participants = named(input.participant_bodies()?)?;
        let mut steps = Vec::new();
        for (place, borders) in &parts {
            let scale = if taper == 0.0 { Some(1.0) } else { tapered(place, borders, &path, taper) };
            let scale =
                scale.ok_or_else(|| self.missing("a tapered sweep of another shape than one circle", "feature"))?;
            steps.push(Sweep { place: *place, borders, path: &path, keeps_direction, twist, scale, solid });
        }

        let (feature, tools) = app.change(|session| {
            let kernel = session.kernel.clone();
            let mut tools =
                steps.iter().map(|step| kernel.sweep(&mut session.shapes, step)).collect::<Result<Vec<_>>>()?;
            if solid {
                tools = united(session, tools)?;
            }
            let feature = apply(session, component, "Sweep", &tools, operation, participants.as_deref())?;
            if twist != 0.0 {
                assume(session, "the direction in which a sweep twists");
            }
            Ok((feature, tools))
        })?;
        app.keep_tools(feature, tools);
        self.other(Item::Feature(feature))
    }
}

/// The size at the end of a path whose sides lean outwards by an angle, compared to the start. Only a circle around
/// its path keeps its shape on the way.
fn tapered(place: &Frame, borders: &[Border], path: &[Segment], angle: f64) -> Option<f64> {
    let [border] = borders else { return None };
    let [(_, Segment { curve: Curve::Circle { frame, radius }, start, end })] = border.as_slice() else { return None };
    let centre = place.point(frame.origin);
    let on_path = [path.first()?.start_point(), path.last()?.end_point()].iter().any(|p| (*p - centre).length() < 1e-6);
    let length: f64 = path.iter().map(Segment::length).sum();
    (on_path && (end - start).abs() > TAU - 1e-9).then(|| 1.0 + length * angle.tan() / radius)
}

numbers!(
    /// Whether the outline of a sweep turns with its path.
    SweepOrientationTypes, SWEEP_ORIENTATION_TYPES, fusion {
        ParallelOrientationType = 0,
        PerpendicularOrientationType = 1,
    }
);

class!(SweepFeatureInput: Base, SWEEP_FEATURE_INPUT);

pub static SWEEP_FEATURE_INPUT: Class = table!(
    fusion,
    "SweepFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "isSolid",
            |o| SweepFeatureInput::of(o).is_solid().give(),
            |o, a| SweepFeatureInput::of(o).set_is_solid(a.at(0)?),
        ),
        get_set(
            "operation",
            |o| SweepFeatureInput::of(o).operation().give(),
            |o, a| SweepFeatureInput::of(o).set_operation(a.at(0)?),
        ),
        get_set(
            "orientation",
            |o| SweepFeatureInput::of(o).orientation().give(),
            |o, a| SweepFeatureInput::of(o).set_orientation(a.at(0)?),
        ),
        get_set(
            "participantBodies",
            |o| SweepFeatureInput::of(o).participant_bodies().give(),
            |o, a| SweepFeatureInput::of(o).set_participant_bodies(&a.at::<Vec<BRepBody>>(0)?)
        ),
        get_set(
            "path",
            |o| SweepFeatureInput::of(o).path().give(),
            |o, a| SweepFeatureInput::of(o).set_path(&a.at(0)?),
        ),
        get_set(
            "profile",
            |o| SweepFeatureInput::of(o).profile().give(),
            |o, a| SweepFeatureInput::of(o).set_profile(&a.at::<Base>(0)?),
        ),
        get_set(
            "taperAngle",
            |o| SweepFeatureInput::of(o).taper_angle().give(),
            |o, a| SweepFeatureInput::of(o).set_taper_angle(&a.at(0)?)
        ),
        get_set(
            "twistAngle",
            |o| SweepFeatureInput::of(o).twist_angle().give(),
            |o, a| SweepFeatureInput::of(o).set_twist_angle(&a.at(0)?)
        )
    ],
);

impl SweepFeatureInput {
    /// How the outline turns while it follows the path.
    pub fn orientation(&self) -> Result<SweepOrientationTypes> {
        self.field("orientation")
    }

    /// Sets how the outline turns while it follows the path.
    pub fn set_orientation(&self, orientation: SweepOrientationTypes) -> Result<()> {
        self.set_field("orientation", orientation)
    }

    /// The bodies that can be changed. Without a list, all that it meets.
    pub fn participant_bodies(&self) -> Result<Option<Vec<BRepBody>>> {
        self.field("participantBodies")
    }

    /// Sets the bodies that can be changed.
    pub fn set_participant_bodies(&self, participant_bodies: &[BRepBody]) -> Result<()> {
        self.set_field("participantBodies", participant_bodies.to_vec())
    }

    /// How much the walls lean, as an angle.
    pub fn taper_angle(&self) -> Result<Option<ValueInput>> {
        self.field("taperAngle")
    }

    /// The sides lean outwards along the path, or inwards with a negative angle.
    pub fn set_taper_angle(&self, taper_angle: &ValueInput) -> Result<()> {
        self.set_field("taperAngle", taper_angle.clone())
    }

    /// The outline that is moved.
    pub fn profile(&self) -> Result<Base> {
        self.field("profile")
    }

    /// Sets the outline that is moved.
    pub fn set_profile(&self, profile: &impl Object) -> Result<()> {
        self.set_field("profile", profile.base().clone())
    }

    /// The curve that the outline follows.
    pub fn path(&self) -> Result<Path> {
        self.field("path")
    }

    /// Sets the curve that the outline follows.
    pub fn set_path(&self, path: &Path) -> Result<()> {
        self.set_field("path", path.clone())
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

class!(SweepFeature: Feature, SWEEP_FEATURE);

pub static SWEEP_FEATURE: Class = table!(fusion, "SweepFeature", Some(&FEATURE), &[]);
