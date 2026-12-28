// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set};
use crate::{
    App, BASE, BRepBody, Base, Collection, Error, ExtentDirections, ExtrudeFeature, ExtrudeFeatureInput,
    ExtrudeFeatures, FeatureOperations, Give, Item, LoftFeatureInput, Object, Result, RevolveFeatureInput,
    SweepFeatureInput, Take, Value, ValueInput,
};

class!(
    /// How far a feature goes.
    ExtentDefinition: Base, EXTENT_DEFINITION
);

pub static EXTENT_DEFINITION: Class = table!(fusion, "ExtentDefinition", Some(&BASE), &[]);

impl ExtentDefinition {
    /// How far a feature goes with this, in millimetres.
    pub(crate) fn reach(&self, app: &App) -> Result<f64> {
        match DistanceExtentDefinition::cast(self) {
            Some(extent) => extent.distance()?.length(app),
            None => Err(Error::refused("this extent does not say how far a feature goes")),
        }
    }

    /// How far from its profile a feature starts with this, in millimetres.
    pub(crate) fn shift(&self, app: &App) -> Result<f64> {
        match OffsetStartDefinition::cast(self) {
            Some(extent) => extent.offset()?.length(app),
            None => Err(Error::refused("this extent does not say where a feature starts")),
        }
    }
}

class!(DistanceExtentDefinition: ExtentDefinition, DISTANCE_EXTENT_DEFINITION);

pub static DISTANCE_EXTENT_DEFINITION: Class = table!(
    fusion,
    "DistanceExtentDefinition",
    Some(&EXTENT_DEFINITION),
    &[call_class("create", &["distance"], |_, _, a| DistanceExtentDefinition::create(&a.at(0)?).give())]
);

impl DistanceExtentDefinition {
    /// An end at a distance.
    pub fn create(distance: &ValueInput) -> Result<DistanceExtentDefinition> {
        let extent = DistanceExtentDefinition::of(&Base::free::<DistanceExtentDefinition>(Item::no_fields()));
        extent.set_field("_distance", distance.clone())?;
        Ok(extent)
    }

    fn distance(&self) -> Result<ValueInput> {
        self.field("_distance")
    }
}

class!(OffsetStartDefinition: ExtentDefinition, OFFSET_START_DEFINITION);

pub static OFFSET_START_DEFINITION: Class = table!(
    fusion,
    "OffsetStartDefinition",
    Some(&EXTENT_DEFINITION),
    &[call_class("create", &["offset"], |_, _, a| OffsetStartDefinition::create(&a.at(0)?).give())]
);

impl OffsetStartDefinition {
    /// A beginning at a distance from the plane of the sketch.
    pub fn create(offset: &ValueInput) -> Result<OffsetStartDefinition> {
        let extent = OffsetStartDefinition::of(&Base::free::<OffsetStartDefinition>(Item::no_fields()));
        extent.set_field("_offset", offset.clone())?;
        Ok(extent)
    }

    fn offset(&self) -> Result<ValueInput> {
        self.field("_offset")
    }
}

impl ExtrudeFeatures {
    /// To one side of the sketch, without an input.
    pub fn add_simple(
        &self,
        profile: &impl Object,
        distance: &ValueInput,
        operation: FeatureOperations,
    ) -> Result<ExtrudeFeature> {
        let input = self.create_input(profile, operation)?;
        input.set_distance_extent(false, distance)?;
        self.add(&input)
    }

    /// The one with this name, if there is one.
    pub fn item_by_name(&self, name: &str) -> Result<Option<ExtrudeFeature>> {
        for feature in self.all()? {
            if feature.name()? == name {
                return Ok(Some(feature));
            }
        }
        Ok(None)
    }
}

impl ExtrudeFeatureInput {
    /// One end, on the side that the direction says.
    pub fn set_one_side_extent(
        &self,
        extent: &ExtentDefinition,
        direction: ExtentDirections,
        taper_angle: Option<&ValueInput>,
    ) -> Result<bool> {
        if let Some(angle) = taper_angle {
            self.set_taper_angle(angle)?;
        }
        self.choose("setOneSideExtent", vec![extent.as_value(), direction.give()?])
    }

    /// An end on each side of the plane.
    pub fn set_two_sides_extent(
        &self,
        side_one_extent: &ExtentDefinition,
        side_two_extent: &ExtentDefinition,
        side_one_taper_angle: Option<&ValueInput>,
        side_two_taper_angle: Option<&ValueInput>,
    ) -> Result<bool> {
        self.choose(
            "setTwoSidesExtent",
            vec![
                side_one_extent.as_value(),
                side_two_extent.as_value(),
                side_one_taper_angle.map_or(Value::None, |s| s.as_value()),
                side_two_taper_angle.map_or(Value::None, |s| s.as_value()),
            ],
        )
    }

    /// Through everything. Not in Fusion's definition files any more.
    pub fn set_all_extent(&self, direction: ExtentDirections) -> Result<bool> {
        self.choose("setAllExtent", vec![direction.give()?])
    }

    /// Where it starts, when that is not the sketch.
    pub fn start_extent(&self) -> Result<Option<ExtentDefinition>> {
        self.field("startExtent")
    }

    /// Sets where it begins, if not in the plane of the sketch.
    pub fn set_start_extent(&self, start_extent: &ExtentDefinition) -> Result<()> {
        self.set_field("startExtent", start_extent.clone())
    }

    /// Not in Fusion's definition files. Whether Fusion heeds it is not known; here it is heeded.
    pub fn taper_angle(&self) -> Result<Option<ValueInput>> {
        self.field("taperAngle")
    }

    /// Sets how much the walls lean, as an angle.
    pub fn set_taper_angle(&self, taper_angle: &ValueInput) -> Result<()> {
        self.set_field("taperAngle", taper_angle.clone())
    }
}

impl RevolveFeatureInput {
    /// The bodies that can be changed. Without a list, all that it meets.
    pub fn participant_bodies(&self) -> Result<Option<Vec<BRepBody>>> {
        self.field("participantBodies")
    }

    /// Sets the bodies that can be changed.
    pub fn set_participant_bodies(&self, participant_bodies: &[BRepBody]) -> Result<()> {
        self.set_field("participantBodies", participant_bodies.to_vec())
    }
}

impl SweepFeatureInput {
    /// How far the outline turns on its way.
    pub fn twist_angle(&self) -> Result<Option<ValueInput>> {
        self.field("twistAngle")
    }

    /// Sets how far the outline turns on its way.
    pub fn set_twist_angle(&self, twist_angle: &ValueInput) -> Result<()> {
        self.set_field("twistAngle", twist_angle.clone())
    }
}

impl LoftFeatureInput {
    /// The curves that lead from section to section.
    pub fn center_line_or_rails(&self) -> Result<LoftCenterLineOrRails> {
        if let Some(rails) = self.field("centerLineOrRails")? {
            return Ok(rails);
        }
        let rails: LoftCenterLineOrRails = self.other(Item::list(Vec::new()))?;
        self.set_field("centerLineOrRails", rails.clone())?;
        Ok(rails)
    }
}

class!(
    /// The curves that guide a loft beside its sections.
    LoftCenterLineOrRails: Base, LOFT_CENTER_LINE_OR_RAILS
);

pub static LOFT_CENTER_LINE_OR_RAILS: Class = table!(
    fusion,
    "LoftCenterLineOrRails",
    Some(&BASE),
    &[
        call("addCenterLine", &["entity"], |o, a| {
            LoftCenterLineOrRails::of(o).add_center_line(&a.at::<Base>(0)?).give()
        }),
        call("addRail", &["entity"], |o, a| LoftCenterLineOrRails::of(o).add_rail(&a.at::<Base>(0)?).give())
    ]
);

impl LoftCenterLineOrRails {
    /// One curve in the middle. It takes the place of everything that was added before.
    pub fn add_center_line(&self, entity: &impl Object) -> Result<LoftCenterLineOrRail> {
        self.list()?.borrow_mut().clear();
        self.guide(entity, true)
    }

    /// One more curve on the skin.
    pub fn add_rail(&self, entity: &impl Object) -> Result<LoftCenterLineOrRail> {
        self.guide(entity, false)
    }

    fn guide(&self, entity: &impl Object, is_center_line: bool) -> Result<LoftCenterLineOrRail> {
        let rail: LoftCenterLineOrRail = self.other(Item::no_fields())?;
        rail.set_entity(entity)?;
        rail.set_field("isCenterLine", is_center_line)?;
        self.list()?.borrow_mut().push(rail.as_value());
        Ok(rail)
    }

    /// The centre lines and the rails.
    pub(crate) fn sorted(&self) -> Result<[Vec<Base>; 2]> {
        let mut sorted = [Vec::new(), Vec::new()];
        for value in self.list()?.borrow().iter() {
            let guide = LoftCenterLineOrRail::take(value)?;
            sorted[usize::from(!guide.is_center_line()?)].push(guide.entity()?);
        }
        Ok(sorted)
    }
}

class!(LoftCenterLineOrRail: Base, LOFT_CENTER_LINE_OR_RAIL);

pub static LOFT_CENTER_LINE_OR_RAIL: Class = table!(
    fusion,
    "LoftCenterLineOrRail",
    Some(&BASE),
    &[
        get_set(
            "entity",
            |o| LoftCenterLineOrRail::of(o).entity().give(),
            |o, a| LoftCenterLineOrRail::of(o).set_entity(&a.at::<Base>(0)?)
        ),
        get("isCenterLine", |o| LoftCenterLineOrRail::of(o).is_center_line().give())
    ]
);

impl LoftCenterLineOrRail {
    /// Whether it leads through the middle, not along the border.
    pub fn is_center_line(&self) -> Result<bool> {
        self.field("isCenterLine")
    }

    /// The curve.
    pub fn entity(&self) -> Result<Base> {
        self.field("entity")
    }

    /// Sets the curve.
    pub fn set_entity(&self, entity: &impl Object) -> Result<()> {
        self.set_field("entity", entity.base().clone())
    }
}
