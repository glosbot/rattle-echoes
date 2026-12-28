// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are moved, scaled and removed.

use crate::base::class;
use crate::entity::{lies_in, spot};
use crate::feature::FEATURE;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    Args, BASE, Base, Collection, Error, Feature, Give, Item, Matrix3D, Object, ObjectCollection, Result, ValueInput,
};
use design::{BodyId, ComponentId, FeatureId};
use feature::scale;
use num::Matrix;

/// Puts bodies of a component where a matrix in millimetres brings them, as one step of the history. They stay the
/// same bodies, so whoever holds one sees it in its new place; faces and edges taken from it before are stale, but the
/// faces keep their numbers and looks. Only bodies can be given, not faces or sketches, and none of another component.
fn put(
    features: &Base,
    component: ComponentId,
    word: &'static str,
    entities: &ObjectCollection,
    matrix: &Matrix,
) -> Result<FeatureId> {
    let mut bodies: Vec<BodyId> = Vec::new();
    for entity in entities.all()? {
        let Item::Body(id) = *entity.item() else {
            return Err(entity.missing(&format!("a {} in the feature {word}", entity.class().name), "fusion"));
        };
        lies_in(&entity, component)?;
        if !bodies.contains(&id) {
            bodies.push(id);
        }
    }
    if bodies.is_empty() {
        return Err(Error::refused(format!("the feature {word} has no bodies")));
    }
    features.app()?.change(|session| {
        session.step(component, word, |session, feature| {
            for id in &bodies {
                session.move_body(*id, matrix)?;
            }
            session.feature_mut(feature)?.bodies = bodies;
            Ok(())
        })
    })
}

class!(MoveFeatures: Base, MOVE_FEATURES);

pub static MOVE_FEATURES: Class = table!(
    fusion,
    "MoveFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| MoveFeatures::of(o).add(&a.at(0)?).give()),
        get("count", |o| MoveFeatures::of(o).count().give()),
        call("createInput", &["inputEntities", "transform"], |o, a| MoveFeatures::of(o)
            .create_input(&a.at(0)?, &a.at(1)?)
            .give()),
        call("createInput2", &["inputEntities"], |o, a| MoveFeatures::of(o).create_input2(&a.at(0)?).give()),
        call("item", &["index"], |o, a| MoveFeatures::of(o).at(a.at(0)?).give())
    ],
);

impl Collection for MoveFeatures {
    type Part = MoveFeature;

    fn count(&self) -> Result<usize> {
        Ok(self.steps("Move")?.len())
    }

    fn item(&self, index: usize) -> Result<MoveFeature> {
        self.step("Move", index)
    }
}

impl MoveFeatures {
    /// The older way, with the matrix at once.
    pub fn create_input(&self, input_entities: &ObjectCollection, transform: &Matrix3D) -> Result<MoveFeatureInput> {
        let input = self.create_input2(input_entities)?;
        input.define_as_free_move(transform)?;
        Ok(input)
    }

    /// The bodies that are moved. How far comes later.
    pub fn create_input2(&self, input_entities: &ObjectCollection) -> Result<MoveFeatureInput> {
        let input: MoveFeatureInput = self.other(Item::no_fields())?;
        input.set_field("inputEntities", input_entities.clone())?;
        Ok(input)
    }

    /// Moves the bodies.
    pub fn add(&self, input: &MoveFeatureInput) -> Result<MoveFeature> {
        let component = self.component_id()?;
        let Some((_, values)) = input.chosen()? else {
            return Err(Error::refused("the move is not defined"));
        };
        let matrix: Matrix3D = Args(values.iter().map(Some).collect()).at(0)?;
        let matrix = matrix.matrix_mm()?;
        if matrix.even_scale() != Some(1.0) {
            return Err(Error::refused("a move cannot scale, bend or mirror"));
        }
        let feature = put(self, component, "Move", &input.input_entities()?, &matrix)?;
        self.other(Item::Feature(feature))
    }
}

class!(MoveFeatureInput: Base, MOVE_FEATURE_INPUT);

pub static MOVE_FEATURE_INPUT: Class = table!(
    fusion,
    "MoveFeatureInput",
    Some(&BASE),
    &[
        call("defineAsFreeMove", &["transform"], |o, a| MoveFeatureInput::of(o).define_as_free_move(&a.at(0)?).give()),
        get_set(
            "inputEntities",
            |o| MoveFeatureInput::of(o).input_entities().give(),
            |o, a| MoveFeatureInput::of(o).set_input_entities(&a.at(0)?),
        ),
    ],
);

impl MoveFeatureInput {
    /// Sets where the bodies go, and how they turn.
    pub fn define_as_free_move(&self, transform: &Matrix3D) -> Result<bool> {
        self.choose("defineAsFreeMove", vec![transform.as_value()])
    }

    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }
}

class!(MoveFeature: Feature, MOVE_FEATURE);

pub static MOVE_FEATURE: Class = table!(fusion, "MoveFeature", Some(&FEATURE), &[]);

class!(RemoveFeatures: Base, REMOVE_FEATURES);

pub static REMOVE_FEATURES: Class = table!(
    fusion,
    "RemoveFeatures",
    Some(&BASE),
    &[call("add", &["itemToRemove"], |o, a| RemoveFeatures::of(o).add(&a.at::<Base>(0)?).give())],
);

impl RemoveFeatures {
    /// The body is gone from here on. The history keeps it before this step.
    pub fn add(&self, item_to_remove: &impl Object) -> Result<RemoveFeature> {
        let (component, item) = (self.component_id()?, item_to_remove.base());
        let Item::Body(id) = *item.item() else {
            return Err(item.missing(&format!("removing a {}", item.class().name), "fusion"));
        };
        lies_in(item, component)?;
        let feature =
            self.app()?.change(|session| session.step(component, "Remove", |session, _| session.remove_body(id)))?;
        self.other(Item::Feature(feature))
    }
}

class!(RemoveFeature: Feature, REMOVE_FEATURE);

pub static REMOVE_FEATURE: Class = table!(fusion, "RemoveFeature", Some(&FEATURE), &[]);

class!(ScaleFeatures: Base, SCALE_FEATURES);

pub static SCALE_FEATURES: Class = table!(
    fusion,
    "ScaleFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ScaleFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["inputEntities", "point", "scaleFactor"], |o, a| {
            ScaleFeatures::of(o).create_input(&a.at(0)?, &a.at::<Base>(1)?, &a.at(2)?).give()
        }),
    ],
);

impl ScaleFeatures {
    /// What becomes larger, from which point, and how many times.
    pub fn create_input(
        &self,
        input_entities: &ObjectCollection,
        point: &impl Object,
        scale_factor: &ValueInput,
    ) -> Result<ScaleFeatureInput> {
        let input: ScaleFeatureInput = self.other(Item::no_fields())?;
        input.set_field("inputEntities", input_entities.clone())?;
        input.set_field("point", point.base().clone())?;
        input.set_field("scaleFactor", scale_factor.clone())?;
        Ok(input)
    }

    /// Makes the bodies larger or smaller.
    pub fn add(&self, input: &ScaleFeatureInput) -> Result<ScaleFeature> {
        let component = self.component_id()?;
        let factor = input.scale_factor()?.number(self.app()?)?;
        let matrix = scale(spot(&input.point()?, component)?, factor)?;
        let feature = put(self, component, "Scale", &input.input_entities()?, &matrix)?;
        self.other(Item::Feature(feature))
    }
}

class!(ScaleFeatureInput: Base, SCALE_FEATURE_INPUT);

pub static SCALE_FEATURE_INPUT: Class = table!(
    fusion,
    "ScaleFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "inputEntities",
            |o| ScaleFeatureInput::of(o).input_entities().give(),
            |o, a| ScaleFeatureInput::of(o).set_input_entities(&a.at(0)?),
        ),
        get_set(
            "point",
            |o| ScaleFeatureInput::of(o).point().give(),
            |o, a| ScaleFeatureInput::of(o).set_point(&a.at::<Base>(0)?),
        ),
        get_set(
            "scaleFactor",
            |o| ScaleFeatureInput::of(o).scale_factor().give(),
            |o, a| ScaleFeatureInput::of(o).set_scale_factor(&a.at(0)?),
        ),
    ],
);

impl ScaleFeatureInput {
    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }

    /// The place that stays where it is.
    pub fn point(&self) -> Result<Base> {
        self.field("point")
    }

    /// Sets the place that stays where it is.
    pub fn set_point(&self, point: &impl Object) -> Result<()> {
        self.set_field("point", point.base().clone())
    }

    /// How many times larger it becomes.
    pub fn scale_factor(&self) -> Result<ValueInput> {
        self.field("scaleFactor")
    }

    /// Sets how many times larger it becomes.
    pub fn set_scale_factor(&self, scale_factor: &ValueInput) -> Result<()> {
        self.set_field("scaleFactor", scale_factor.clone())
    }
}

class!(ScaleFeature: Feature, SCALE_FEATURE);

pub static SCALE_FEATURE: Class = table!(fusion, "ScaleFeature", Some(&FEATURE), &[]);
