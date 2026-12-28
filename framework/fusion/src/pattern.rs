// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Copies of bodies and features around an axis and in rows.

use crate::app::Tools;
use crate::apply::{Work, apply_all};
use crate::base::{class, numbers};
use crate::entity::{lies_in, straight};
use crate::feature::FEATURE;
use crate::table::table;
use crate::table::{Class, call, get_set, number};
use crate::{
    App, BASE, Base, Collection, Error, Feature, Give, Item, Object, ObjectCollection, Result, Take, Value, ValueInput,
};
use body::Body;
use design::{BodyId, FeatureId};
use feature::Row;
use num::Matrix;
use std::f64::consts::TAU;

/// What a pattern puts in other places. All of it is of one kind.
enum Pattern {
    /// Each copy becomes a new body that looks like the first one.
    Bodies(Vec<BodyId>),
    /// Each copy does again what the feature did, with the bodies that the feature names.
    Features(Vec<Base>),
}

impl Pattern {
    fn of(features: &Base, entities: &ObjectCollection) -> Result<Pattern> {
        let home = features.component_id()?;
        let (mut bodies, mut steps) = (Vec::new(), Vec::new());
        for entity in entities.all()? {
            lies_in(&entity, home)?;
            match *entity.item() {
                Item::Body(id) => bodies.push(id),
                Item::Feature(_) => steps.push(entity),
                _ => return Err(entity.missing(&format!("a {} in a pattern", entity.class().name), "fusion")),
            }
        }
        match (bodies.is_empty(), steps.is_empty()) {
            (false, true) => Ok(Pattern::Bodies(bodies)),
            (true, false) => Ok(Pattern::Features(steps)),
            (true, true) => Err(Error::refused("the pattern has nothing to repeat")),
            (false, false) => Err(Error::refused("a pattern repeats bodies or features, not both at once")),
        }
    }

    /// Puts a copy of everything at each of these places, in millimetres, as one step of the history. First come all
    /// copies of the first entity.
    fn repeat(&self, features: &Base, word: &'static str, places: &[Matrix]) -> Result<FeatureId> {
        let (app, component) = (features.app()?, features.component_id()?);
        let (feature, tools) = match self {
            Pattern::Bodies(bodies) => app.change(|session| {
                let mut tools = Vec::new();
                let feature = session.step(component, word, |session, feature| {
                    let mut copies = Vec::new();
                    for id in bodies {
                        for place in places {
                            let shape = Body::clone(&*session.shape_at(*id, place)?);
                            let copy = session.add_body(component, shape.clone())?;
                            session.dress_like(copy, *id, true)?;
                            copies.push(copy);
                            tools.push(shape);
                        }
                    }
                    session.feature_mut(feature)?.bodies = copies;
                    Ok(())
                })?;
                Ok((feature, tools))
            })?,
            Pattern::Features(steps) => {
                let mut kept = Vec::new();
                for step in steps {
                    let id = step.feature_id()?;
                    let Some((operation, participants)) = app.way(id) else {
                        return Err(step.missing(&format!("a {} in a pattern", step.class().name), "fusion"));
                    };
                    if let Tools::Own(solids) = app.tools(id) {
                        kept.push((solids, operation, participants));
                    }
                }
                app.change(|session| {
                    let kernel = session.kernel.clone();
                    let mut works = Vec::new();
                    // Without a second place there is nothing to do.
                    for (solids, operation, participants) in kept.into_iter().filter(|_| !places.is_empty()) {
                        let mut tools = Vec::new();
                        for place in places {
                            for solid in solids.iter() {
                                tools.push(kernel.moved(&mut session.shapes, solid, place)?);
                            }
                        }
                        works.push(Work { tools, operation, participants });
                    }
                    let feature = apply_all(session, component, word, &works)?;
                    Ok((feature, works.into_iter().flat_map(|work| work.tools).collect()))
                })?
            }
        };
        app.keep_tools(feature, tools);
        Ok(feature)
    }
}

class!(CircularPatternFeatures: Base, CIRCULAR_PATTERN_FEATURES);

pub static CIRCULAR_PATTERN_FEATURES: Class = table!(
    fusion,
    "CircularPatternFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| CircularPatternFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["inputEntities", "axis"], |o, a| {
            CircularPatternFeatures::of(o).create_input(&a.at(0)?, &a.at::<Base>(1)?).give()
        }),
    ],
);

impl CircularPatternFeatures {
    /// What is repeated, and around which axis.
    pub fn create_input(
        &self,
        input_entities: &ObjectCollection,
        axis: &impl Object,
    ) -> Result<CircularPatternFeatureInput> {
        let input: CircularPatternFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSymmetric", false)?;
        input.set_field("inputEntities", input_entities.clone())?;
        input.set_field("axis", axis.base().clone())?;
        Ok(input)
    }

    /// Without an angle it is a full turn. A number of copies has to be set: what Fusion takes otherwise is not known.
    pub fn add(&self, input: &CircularPatternFeatureInput) -> Result<CircularPatternFeature> {
        let (app, component) = (self.app()?, self.component_id()?);
        let pattern = Pattern::of(self, &input.input_entities()?)?;
        let axis = input.axis()?;
        if matches!(axis.item(), Item::Face(..)) {
            return Err(self.missing("a pattern around the axis of a face", "fusion"));
        }
        let axis = straight(&axis, component)?;
        let Some(quantity) = input.quantity()? else {
            return Err(self.missing("a circular pattern without a quantity", "fusion"));
        };
        let count = parts(&quantity, app)?;
        let total = input.total_angle()?.map_or(Ok(TAU), |angle| angle.angle(app))?;
        let symmetric = input.is_symmetric()?;
        // A full turn has no middle: the copies stand in the same places either way.
        if symmetric && (total.abs() - TAU).abs() > 1e-9 {
            has_a_middle(self, count)?;
        }
        let places = ::feature::circle(&axis, count, total, symmetric)?;
        // The first place is that of the original.
        let feature = pattern.repeat(self, "CircularPattern", &places[1..])?;
        self.other(Item::Feature(feature))
    }
}

/// Of an even number around the middle one lies on one side only. The kernel takes the side to which the direction leads;
/// which one Fusion takes nobody has looked up.
fn has_a_middle(step: &Base, count: u32) -> Result<()> {
    if count.is_multiple_of(2) {
        return Err(step.missing("a symmetric pattern with an even number of parts", "fusion"));
    }
    Ok(())
}

/// How many there are in a pattern, the original included.
fn parts(quantity: &ValueInput, app: &App) -> Result<u32> {
    let quantity = quantity.number(app)?;
    if !(1.0..=f64::from(u32::MAX)).contains(&quantity) || quantity.fract() != 0.0 {
        return Err(Error::refused(format!("a pattern cannot have {quantity} parts")));
    }
    Ok(quantity as u32)
}

class!(CircularPatternFeatureInput: Base, CIRCULAR_PATTERN_FEATURE_INPUT);

pub static CIRCULAR_PATTERN_FEATURE_INPUT: Class = table!(
    fusion,
    "CircularPatternFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "axis",
            |o| CircularPatternFeatureInput::of(o).axis().give(),
            |o, a| CircularPatternFeatureInput::of(o).set_axis(&a.at::<Base>(0)?),
        ),
        get_set(
            "inputEntities",
            |o| CircularPatternFeatureInput::of(o).input_entities().give(),
            |o, a| CircularPatternFeatureInput::of(o).set_input_entities(&a.at(0)?),
        ),
        get_set(
            "isSymmetric",
            |o| CircularPatternFeatureInput::of(o).is_symmetric().give(),
            |o, a| CircularPatternFeatureInput::of(o).set_is_symmetric(a.at(0)?),
        ),
        get_set(
            "quantity",
            |o| CircularPatternFeatureInput::of(o).quantity().give(),
            |o, a| CircularPatternFeatureInput::of(o).set_quantity(&a.at(0)?),
        ),
        get_set(
            "totalAngle",
            |o| CircularPatternFeatureInput::of(o).total_angle().give(),
            |o, a| CircularPatternFeatureInput::of(o).set_total_angle(&a.at(0)?),
        ),
    ],
);

impl CircularPatternFeatureInput {
    /// Whether it goes the same way to both sides.
    pub fn is_symmetric(&self) -> Result<bool> {
        self.field("isSymmetric")
    }

    /// Sets whether it goes the same way to both sides.
    pub fn set_is_symmetric(&self, is_symmetric: bool) -> Result<()> {
        self.set_field("isSymmetric", is_symmetric)
    }

    /// How many there are in the end, the first one included.
    pub fn quantity(&self) -> Result<Option<ValueInput>> {
        self.field("quantity")
    }

    /// Sets how many there are in the end, with the first one.
    pub fn set_quantity(&self, quantity: &ValueInput) -> Result<()> {
        self.set_field("quantity", quantity.clone())
    }

    /// From the first to the last one. At a full turn the last one is left out, because it would lie on the first.
    pub fn total_angle(&self) -> Result<Option<ValueInput>> {
        self.field("totalAngle")
    }

    /// Sets the angle from the first one to the last.
    pub fn set_total_angle(&self, total_angle: &ValueInput) -> Result<()> {
        self.set_field("totalAngle", total_angle.clone())
    }

    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }

    /// The axis that it turns around.
    pub fn axis(&self) -> Result<Base> {
        self.field("axis")
    }

    /// Sets the axis that it turns around.
    pub fn set_axis(&self, axis: &impl Object) -> Result<()> {
        self.set_field("axis", axis.base().clone())
    }
}

class!(CircularPatternFeature: Feature, CIRCULAR_PATTERN_FEATURE);

pub static CIRCULAR_PATTERN_FEATURE: Class = table!(fusion, "CircularPatternFeature", Some(&FEATURE), &[]);

class!(RectangularPatternFeatures: Base, RECTANGULAR_PATTERN_FEATURES);

pub static RECTANGULAR_PATTERN_FEATURES: Class = table!(
    fusion,
    "RectangularPatternFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| RectangularPatternFeatures::of(o).add(&a.at(0)?).give()),
        call(
            "createInput",
            &["inputEntities", "directionOneEntity", "quantityOne", "distanceOne", "patternDistanceType"],
            |o, a| {
                RectangularPatternFeatures::of(o)
                    .create_input(&a.at(0)?, &a.at::<Base>(1)?, &a.at(2)?, &a.at(3)?, a.at(4)?)
                    .give()
            },
        ),
    ],
);

impl RectangularPatternFeatures {
    /// What is repeated, along what, how many times and how far.
    pub fn create_input(
        &self,
        input_entities: &ObjectCollection,
        direction_one_entity: &impl Object,
        quantity_one: &ValueInput,
        distance_one: &ValueInput,
        pattern_distance_type: PatternDistanceType,
    ) -> Result<RectangularPatternFeatureInput> {
        let input: RectangularPatternFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSymmetricInDirectionOne", false)?;
        input.set_field("isSymmetricInDirectionTwo", false)?;
        input.set_field("inputEntities", input_entities.clone())?;
        input.set_field("directionOneEntity", direction_one_entity.base().clone())?;
        input.set_field("quantityOne", quantity_one.clone())?;
        input.set_field("distanceOne", distance_one.clone())?;
        input.set_field("patternDistanceType", pattern_distance_type)?;
        Ok(input)
    }

    /// Without anything for the second direction there is one row.
    pub fn add(&self, input: &RectangularPatternFeatureInput) -> Result<RectangularPatternFeature> {
        let pattern = Pattern::of(self, &input.input_entities()?)?;
        let one = (input.direction_one_entity()?, input.quantity_one()?, input.distance_one()?);
        let first = self.row(input, one, input.is_symmetric_in_direction_one()?)?;
        let second = match (input.direction_two_entity()?, input.quantity_two()?, input.distance_two()?) {
            (Some(entity), Some(quantity), Some(distance)) => {
                Some(self.row(input, (entity, quantity, distance), input.is_symmetric_in_direction_two()?)?)
            }
            (None, None, None) => None,
            _ => return Err(self.missing("a pattern with only a part of its second direction", "fusion")),
        };
        let places = ::feature::rows(&first, second.as_ref())?;
        // The first place is that of the original.
        let feature = pattern.repeat(self, "RectangularPattern", &places[1..])?;
        self.other(Item::Feature(feature))
    }

    /// The copies along this entity, in this quantity and distance.
    fn row(
        &self,
        input: &RectangularPatternFeatureInput,
        (entity, quantity, distance): (Base, ValueInput, ValueInput),
        symmetric: bool,
    ) -> Result<Row> {
        let app = self.app()?;
        // Which way an edge points in Fusion is not known.
        if matches!(entity.item(), Item::Edge(..) | Item::Face(..) | Item::Feature(_)) {
            return Err(self.missing(&format!("a pattern along a {}", entity.class().name), "fusion"));
        }
        let direction = straight(&entity, self.component_id()?)?.direction;
        let (count, distance) = (parts(&quantity, app)?, distance.length(app)?);
        if symmetric {
            has_a_middle(self, count)?;
        }
        let spacing = match input.pattern_distance_type()? {
            PatternDistanceType::SpacingPatternDistanceType => distance,
            PatternDistanceType::ExtentPatternDistanceType if symmetric => {
                return Err(self.missing("a symmetric pattern with its whole length", "fusion"));
            }
            PatternDistanceType::ExtentPatternDistanceType => distance / f64::from((count - 1).max(1)),
        };
        Ok(Row { direction, count, spacing, symmetric })
    }
}

class!(RectangularPatternFeatureInput: Base, RECTANGULAR_PATTERN_FEATURE_INPUT);

pub static RECTANGULAR_PATTERN_FEATURE_INPUT: Class = table!(
    fusion,
    "RectangularPatternFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "directionOneEntity",
            |o| RectangularPatternFeatureInput::of(o).direction_one_entity().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_direction_one_entity(&a.at::<Base>(0)?),
        ),
        get_set(
            "directionTwoEntity",
            |o| RectangularPatternFeatureInput::of(o).direction_two_entity().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_direction_two_entity(&a.at::<Base>(0)?),
        ),
        get_set(
            "distanceOne",
            |o| RectangularPatternFeatureInput::of(o).distance_one().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_distance_one(&a.at(0)?),
        ),
        get_set(
            "distanceTwo",
            |o| RectangularPatternFeatureInput::of(o).distance_two().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_distance_two(&a.at(0)?),
        ),
        get_set(
            "inputEntities",
            |o| RectangularPatternFeatureInput::of(o).input_entities().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_input_entities(&a.at(0)?),
        ),
        get_set(
            "isSymmetricInDirectionOne",
            |o| RectangularPatternFeatureInput::of(o).is_symmetric_in_direction_one().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_is_symmetric_in_direction_one(a.at(0)?),
        ),
        get_set(
            "isSymmetricInDirectionTwo",
            |o| RectangularPatternFeatureInput::of(o).is_symmetric_in_direction_two().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_is_symmetric_in_direction_two(a.at(0)?),
        ),
        get_set(
            "patternDistanceType",
            |o| RectangularPatternFeatureInput::of(o).pattern_distance_type().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_pattern_distance_type(a.at(0)?),
        ),
        get_set(
            "quantityOne",
            |o| RectangularPatternFeatureInput::of(o).quantity_one().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_quantity_one(&a.at(0)?),
        ),
        get_set(
            "quantityTwo",
            |o| RectangularPatternFeatureInput::of(o).quantity_two().give(),
            |o, a| RectangularPatternFeatureInput::of(o).set_quantity_two(&a.at(0)?),
        ),
        call("setDirectionTwo", &["directionTwoEntity", "quantityTwo", "distanceTwo"], |o, a| {
            RectangularPatternFeatureInput::of(o).set_direction_two(&a.at::<Base>(0)?, &a.at(1)?, &a.at(2)?).give()
        }),
    ],
);

impl RectangularPatternFeatureInput {
    /// A second row, across the first one.
    pub fn set_direction_two(
        &self,
        direction_two_entity: &impl Object,
        quantity_two: &ValueInput,
        distance_two: &ValueInput,
    ) -> Result<bool> {
        self.set_direction_two_entity(direction_two_entity)?;
        self.set_quantity_two(quantity_two)?;
        self.set_distance_two(distance_two)?;
        Ok(true)
    }

    /// The line, edge or axis along which the second row goes.
    pub fn direction_two_entity(&self) -> Result<Option<Base>> {
        self.field("directionTwoEntity")
    }

    /// Sets the line, edge or axis along which the second row goes.
    pub fn set_direction_two_entity(&self, direction_two_entity: &impl Object) -> Result<()> {
        self.set_field("directionTwoEntity", direction_two_entity.base().clone())
    }

    /// How many stand in the second row, with the first one.
    pub fn quantity_two(&self) -> Result<Option<ValueInput>> {
        self.field("quantityTwo")
    }

    /// Sets how many stand in the second row, with the first one.
    pub fn set_quantity_two(&self, quantity_two: &ValueInput) -> Result<()> {
        self.set_field("quantityTwo", quantity_two.clone())
    }

    /// The length of the second row, or from one to the next.
    pub fn distance_two(&self) -> Result<Option<ValueInput>> {
        self.field("distanceTwo")
    }

    /// Sets the length of the second row, or from one to the next.
    pub fn set_distance_two(&self, distance_two: &ValueInput) -> Result<()> {
        self.set_field("distanceTwo", distance_two.clone())
    }

    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }

    /// The line, edge or axis along which the first row goes.
    pub fn direction_one_entity(&self) -> Result<Base> {
        self.field("directionOneEntity")
    }

    /// Sets the line, edge or axis along which the first row goes.
    pub fn set_direction_one_entity(&self, direction_one_entity: &impl Object) -> Result<()> {
        self.set_field("directionOneEntity", direction_one_entity.base().clone())
    }

    /// How many stand in the first row, with the first one.
    pub fn quantity_one(&self) -> Result<ValueInput> {
        self.field("quantityOne")
    }

    /// Sets how many stand in the first row, with the first one.
    pub fn set_quantity_one(&self, quantity_one: &ValueInput) -> Result<()> {
        self.set_field("quantityOne", quantity_one.clone())
    }

    /// The length of the first row, or from one to the next.
    pub fn distance_one(&self) -> Result<ValueInput> {
        self.field("distanceOne")
    }

    /// Sets the length of the first row, or from one to the next.
    pub fn set_distance_one(&self, distance_one: &ValueInput) -> Result<()> {
        self.set_field("distanceOne", distance_one.clone())
    }

    /// Whether the distances mean the whole row or one step.
    pub fn pattern_distance_type(&self) -> Result<PatternDistanceType> {
        self.field("patternDistanceType")
    }

    /// Sets whether the distances mean the whole row or one step.
    pub fn set_pattern_distance_type(&self, pattern_distance_type: PatternDistanceType) -> Result<()> {
        self.set_field("patternDistanceType", pattern_distance_type)
    }

    /// Whether the first row goes to both sides.
    pub fn is_symmetric_in_direction_one(&self) -> Result<bool> {
        self.field("isSymmetricInDirectionOne")
    }

    /// Sets whether the first row goes to both sides.
    pub fn set_is_symmetric_in_direction_one(&self, is_symmetric_in_direction_one: bool) -> Result<()> {
        self.set_field("isSymmetricInDirectionOne", is_symmetric_in_direction_one)
    }

    /// Whether the second row goes to both sides.
    pub fn is_symmetric_in_direction_two(&self) -> Result<bool> {
        self.field("isSymmetricInDirectionTwo")
    }

    /// Sets whether the second row goes to both sides.
    pub fn set_is_symmetric_in_direction_two(&self, is_symmetric_in_direction_two: bool) -> Result<()> {
        self.set_field("isSymmetricInDirectionTwo", is_symmetric_in_direction_two)
    }
}

class!(RectangularPatternFeature: Feature, RECTANGULAR_PATTERN_FEATURE);

pub static RECTANGULAR_PATTERN_FEATURE: Class = table!(fusion, "RectangularPatternFeature", Some(&FEATURE), &[]);

numbers!(
    PatternDistanceType, PATTERN_DISTANCE_TYPE, fusion {
        ExtentPatternDistanceType = 0,
        SpacingPatternDistanceType = 1,
    }
);
