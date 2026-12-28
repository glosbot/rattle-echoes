// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::collection::pick;
use crate::feature::FEATURE;
use crate::table::table;
use crate::table::{Class, call, get_set, number};
use crate::{
    BASE, Base, ChainedCurveOptions, Collection, Error, Feature, FeatureOperations, Features, Give, Item, Object,
    ObjectCollection, Path, Result, Take, Value, ValueInput,
};
use design::Thing;

impl Collection for Features {
    type Part = Feature;

    fn count(&self) -> Result<usize> {
        let id = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(id)?.features.len()))
    }

    fn item(&self, index: usize) -> Result<Feature> {
        let id = self.component_id()?;
        let feature = self.app()?.read(|session| pick(&session.component(id)?.features, index))?;
        Ok(Feature::of(&self.object_of(Thing::Feature(feature))?))
    }
}

impl Features {
    /// What makes surfaces longer at their free edges.
    pub fn extend_features(&self) -> Result<ExtendFeatures> {
        self.same()
    }

    /// What makes a copy of faces at a distance.
    pub fn offset_features(&self) -> Result<OffsetFeatures> {
        self.same()
    }

    /// What hollows a body out.
    pub fn shell_features(&self) -> Result<ShellFeatures> {
        self.same()
    }

    /// What makes a solid out of a surface.
    pub fn thicken_features(&self) -> Result<ThickenFeatures> {
        self.same()
    }

    /// A path along a curve. `is_chain` takes the curves that go on from it too.
    pub fn create_path(&self, curve: &impl Object, is_chain: bool) -> Result<Path> {
        let chained = ChainedCurveOptions::connectedChainedCurves;
        Path::create(curve, if is_chain { chained } else { ChainedCurveOptions::noChainedCurves })
    }
}

class!(ExtendFeatures: Base, EXTEND_FEATURES);

pub static EXTEND_FEATURES: Class = table!(
    fusion,
    "ExtendFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ExtendFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["edges", "distance", "extendType", "isChainingEnabled?"], |o, a| ExtendFeatures::of(o)
            .create_input(&a.at(0)?, &a.at(1)?, a.at(2)?, a.or(3, true)?)
            .give())
    ]
);

impl ExtendFeatures {
    /// Which free edges, how far and how.
    pub fn create_input(
        &self,
        edges: &ObjectCollection,
        distance: &ValueInput,
        extend_type: SurfaceExtendTypes,
        is_chaining_enabled: bool,
    ) -> Result<ExtendFeatureInput> {
        let input: ExtendFeatureInput = self.other(Item::no_fields())?;
        input.set_field("edges", edges.clone())?;
        input.set_field("distance", distance.clone())?;
        input.set_field("extendType", extend_type)?;
        input.set_field("isChainingEnabled", is_chaining_enabled)?;
        Ok(input)
    }

    /// Makes the surface longer. Missing here: it ends the build.
    pub fn add(&self, _input: &ExtendFeatureInput) -> Result<ExtendFeature> {
        Err(self.missing("ExtendFeatures.add", "fusion"))
    }
}

class!(ExtendFeature: Feature, EXTEND_FEATURE);

pub static EXTEND_FEATURE: Class = table!(fusion, "ExtendFeature", Some(&FEATURE), &[]);

numbers!(
    SurfaceExtendTypes, SURFACE_EXTEND_TYPES, fusion {
        NaturalSurfaceExtendType = 0,
        TangentSurfaceExtendType = 1,
        PerpendicularSurfaceExtendType = 2,
    }
);

class!(ExtendFeatureInput: Base, EXTEND_FEATURE_INPUT);

pub static EXTEND_FEATURE_INPUT: Class = table!(
    fusion,
    "ExtendFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "distance",
            |o| ExtendFeatureInput::of(o).distance().give(),
            |o, a| ExtendFeatureInput::of(o).set_distance(&a.at(0)?)
        ),
        get_set(
            "edges",
            |o| ExtendFeatureInput::of(o).edges().give(),
            |o, a| ExtendFeatureInput::of(o).set_edges(&a.at(0)?)
        ),
        get_set(
            "extendType",
            |o| ExtendFeatureInput::of(o).extend_type().give(),
            |o, a| ExtendFeatureInput::of(o).set_extend_type(a.at(0)?)
        ),
        get_set(
            "isChainingEnabled",
            |o| ExtendFeatureInput::of(o).is_chaining_enabled().give(),
            |o, a| ExtendFeatureInput::of(o).set_is_chaining_enabled(a.at(0)?)
        )
    ]
);

impl ExtendFeatureInput {
    /// The free edges that are moved outwards.
    pub fn edges(&self) -> Result<ObjectCollection> {
        self.field("edges")
    }

    /// Sets the free edges that are moved outwards.
    pub fn set_edges(&self, edges: &ObjectCollection) -> Result<()> {
        self.set_field("edges", edges.clone())
    }

    /// How far.
    pub fn distance(&self) -> Result<ValueInput> {
        self.field("distance")
    }

    /// Sets how far.
    pub fn set_distance(&self, distance: &ValueInput) -> Result<()> {
        self.set_field("distance", distance.clone())
    }

    /// How the surface goes on past its edge.
    pub fn extend_type(&self) -> Result<SurfaceExtendTypes> {
        self.field("extendType")
    }

    /// Sets how the surface goes on past its edge.
    pub fn set_extend_type(&self, extend_type: SurfaceExtendTypes) -> Result<()> {
        self.set_field("extendType", extend_type)
    }

    /// Whether edges that go on without a corner are taken too.
    pub fn is_chaining_enabled(&self) -> Result<bool> {
        self.field("isChainingEnabled")
    }

    /// Sets whether edges that go on without a corner are taken too.
    pub fn set_is_chaining_enabled(&self, is_chaining_enabled: bool) -> Result<()> {
        self.set_field("isChainingEnabled", is_chaining_enabled)
    }
}

class!(OffsetFeatures: Base, OFFSET_FEATURES);

pub static OFFSET_FEATURES: Class = table!(
    fusion,
    "OffsetFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| OffsetFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["entities", "distance", "operation", "isChainSelection?"], |o, a| OffsetFeatures::of(o)
            .create_input(&a.at(0)?, &a.at(1)?, a.at(2)?, a.or(3, true)?)
            .give())
    ]
);

impl OffsetFeatures {
    /// Which faces, how far, and what happens with bodies that are there already.
    pub fn create_input(
        &self,
        entities: &ObjectCollection,
        distance: &ValueInput,
        operation: FeatureOperations,
        is_chain_selection: bool,
    ) -> Result<OffsetFeatureInput> {
        let input: OffsetFeatureInput = self.other(Item::no_fields())?;
        input.set_field("entities", entities.clone())?;
        input.set_field("distance", distance.clone())?;
        input.set_field("operation", operation)?;
        input.set_field("isChainSelection", is_chain_selection)?;
        Ok(input)
    }

    /// Makes the copies at that distance. Missing here: it ends the build.
    pub fn add(&self, _input: &OffsetFeatureInput) -> Result<OffsetFeature> {
        Err(self.missing("OffsetFeatures.add", "fusion"))
    }
}

class!(OffsetFeature: Feature, OFFSET_FEATURE);

pub static OFFSET_FEATURE: Class = table!(fusion, "OffsetFeature", Some(&FEATURE), &[]);

class!(OffsetFeatureInput: Base, OFFSET_FEATURE_INPUT);

pub static OFFSET_FEATURE_INPUT: Class = table!(
    fusion,
    "OffsetFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "distance",
            |o| OffsetFeatureInput::of(o).distance().give(),
            |o, a| OffsetFeatureInput::of(o).set_distance(&a.at(0)?)
        ),
        get_set(
            "entities",
            |o| OffsetFeatureInput::of(o).entities().give(),
            |o, a| OffsetFeatureInput::of(o).set_entities(&a.at(0)?)
        ),
        get_set(
            "isChainSelection",
            |o| OffsetFeatureInput::of(o).is_chain_selection().give(),
            |o, a| OffsetFeatureInput::of(o).set_is_chain_selection(a.at(0)?)
        ),
        get_set(
            "operation",
            |o| OffsetFeatureInput::of(o).operation().give(),
            |o, a| OffsetFeatureInput::of(o).set_operation(a.at(0)?)
        )
    ]
);

impl OffsetFeatureInput {
    /// The faces that are moved.
    pub fn entities(&self) -> Result<ObjectCollection> {
        self.field("entities")
    }

    /// Sets the faces that are moved.
    pub fn set_entities(&self, entities: &ObjectCollection) -> Result<()> {
        self.set_field("entities", entities.clone())
    }

    /// How far.
    pub fn distance(&self) -> Result<ValueInput> {
        self.field("distance")
    }

    /// Sets how far.
    pub fn set_distance(&self, distance: &ValueInput) -> Result<()> {
        self.set_field("distance", distance.clone())
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }

    /// Whether the neighbours of the faces are taken too.
    pub fn is_chain_selection(&self) -> Result<bool> {
        self.field("isChainSelection")
    }

    /// Sets whether the neighbours of the faces are taken too.
    pub fn set_is_chain_selection(&self, is_chain_selection: bool) -> Result<()> {
        self.set_field("isChainSelection", is_chain_selection)
    }
}

class!(ShellFeatures: Base, SHELL_FEATURES);

pub static SHELL_FEATURES: Class = table!(
    fusion,
    "ShellFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ShellFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["inputEntities", "isTangentChain?"], |o, a| ShellFeatures::of(o)
            .create_input(&a.at(0)?, a.or(1, true)?)
            .give())
    ]
);

impl ShellFeatures {
    /// The bodies, or the faces that are left open.
    pub fn create_input(&self, input_entities: &ObjectCollection, is_tangent_chain: bool) -> Result<ShellFeatureInput> {
        let input: ShellFeatureInput = self.other(Item::no_fields())?;
        input.set_field("inputEntities", input_entities.clone())?;
        input.set_field("isTangentChain", is_tangent_chain)?;
        Ok(input)
    }

    /// Hollows the body out. Missing here: it ends the build.
    pub fn add(&self, _input: &ShellFeatureInput) -> Result<ShellFeature> {
        Err(self.missing("ShellFeatures.add", "fusion"))
    }
}

class!(ShellFeature: Feature, SHELL_FEATURE);

pub static SHELL_FEATURE: Class = table!(fusion, "ShellFeature", Some(&FEATURE), &[]);

class!(ShellFeatureInput: Base, SHELL_FEATURE_INPUT);

pub static SHELL_FEATURE_INPUT: Class = table!(
    fusion,
    "ShellFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "inputEntities",
            |o| ShellFeatureInput::of(o).input_entities().give(),
            |o, a| ShellFeatureInput::of(o).set_input_entities(&a.at(0)?)
        ),
        get_set(
            "insideThickness",
            |o| ShellFeatureInput::of(o).inside_thickness().give(),
            |o, a| ShellFeatureInput::of(o).set_inside_thickness(&a.at(0)?)
        ),
        get_set(
            "isTangentChain",
            |o| ShellFeatureInput::of(o).is_tangent_chain().give(),
            |o, a| ShellFeatureInput::of(o).set_is_tangent_chain(a.at(0)?)
        )
    ]
);

impl ShellFeatureInput {
    /// How thick the wall is, measured inwards.
    pub fn inside_thickness(&self) -> Result<ValueInput> {
        self.field("insideThickness")
    }

    /// Sets how thick the wall is, measured inwards.
    pub fn set_inside_thickness(&self, inside_thickness: &ValueInput) -> Result<()> {
        self.set_field("insideThickness", inside_thickness.clone())
    }

    /// What it is done with.
    pub fn input_entities(&self) -> Result<ObjectCollection> {
        self.field("inputEntities")
    }

    /// Sets what it is done with.
    pub fn set_input_entities(&self, input_entities: &ObjectCollection) -> Result<()> {
        self.set_field("inputEntities", input_entities.clone())
    }

    /// Whether edges that go on without a corner are taken too.
    pub fn is_tangent_chain(&self) -> Result<bool> {
        self.field("isTangentChain")
    }

    /// Sets whether edges that go on without a corner are taken too.
    pub fn set_is_tangent_chain(&self, is_tangent_chain: bool) -> Result<()> {
        self.set_field("isTangentChain", is_tangent_chain)
    }
}

class!(ThickenFeatures: Base, THICKEN_FEATURES);

pub static THICKEN_FEATURES: Class = table!(
    fusion,
    "ThickenFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ThickenFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["inputFaces", "thickness", "isSymmetric", "operation", "isChainSelection?"], |o, a| {
            ThickenFeatures::of(o).create_input(&a.at(0)?, &a.at(1)?, a.at(2)?, a.at(3)?, a.or(4, true)?).give()
        })
    ]
);

impl ThickenFeatures {
    /// Which faces, how thick, and what happens with bodies that are there already.
    pub fn create_input(
        &self,
        input_faces: &ObjectCollection,
        thickness: &ValueInput,
        is_symmetric: bool,
        operation: FeatureOperations,
        is_chain_selection: bool,
    ) -> Result<ThickenFeatureInput> {
        let input: ThickenFeatureInput = self.other(Item::no_fields())?;
        input.set_field("inputFaces", input_faces.clone())?;
        input.set_field("thickness", thickness.clone())?;
        input.set_field("isSymmetric", is_symmetric)?;
        input.set_field("operation", operation)?;
        input.set_field("isChainSelection", is_chain_selection)?;
        Ok(input)
    }

    /// Makes the solid. Missing here: it ends the build.
    pub fn add(&self, _input: &ThickenFeatureInput) -> Result<ThickenFeature> {
        Err(self.missing("ThickenFeatures.add", "fusion"))
    }
}

class!(ThickenFeature: Feature, THICKEN_FEATURE);

pub static THICKEN_FEATURE: Class = table!(fusion, "ThickenFeature", Some(&FEATURE), &[]);

class!(ThickenFeatureInput: Base, THICKEN_FEATURE_INPUT);

pub static THICKEN_FEATURE_INPUT: Class = table!(
    fusion,
    "ThickenFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "inputFaces",
            |o| ThickenFeatureInput::of(o).input_faces().give(),
            |o, a| ThickenFeatureInput::of(o).set_input_faces(&a.at(0)?)
        ),
        get_set(
            "isChainSelection",
            |o| ThickenFeatureInput::of(o).is_chain_selection().give(),
            |o, a| ThickenFeatureInput::of(o).set_is_chain_selection(a.at(0)?)
        ),
        get_set(
            "isSymmetric",
            |o| ThickenFeatureInput::of(o).is_symmetric().give(),
            |o, a| ThickenFeatureInput::of(o).set_is_symmetric(a.at(0)?)
        ),
        get_set(
            "operation",
            |o| ThickenFeatureInput::of(o).operation().give(),
            |o, a| ThickenFeatureInput::of(o).set_operation(a.at(0)?)
        ),
        get_set(
            "thickness",
            |o| ThickenFeatureInput::of(o).thickness().give(),
            |o, a| ThickenFeatureInput::of(o).set_thickness(&a.at(0)?)
        )
    ]
);

impl ThickenFeatureInput {
    /// The faces that become thick.
    pub fn input_faces(&self) -> Result<ObjectCollection> {
        self.field("inputFaces")
    }

    /// Sets the faces that become thick.
    pub fn set_input_faces(&self, input_faces: &ObjectCollection) -> Result<()> {
        self.set_field("inputFaces", input_faces.clone())
    }

    /// How thick it becomes.
    pub fn thickness(&self) -> Result<ValueInput> {
        self.field("thickness")
    }

    /// Sets how thick it becomes.
    pub fn set_thickness(&self, thickness: &ValueInput) -> Result<()> {
        self.set_field("thickness", thickness.clone())
    }

    /// Whether it goes the same way to both sides.
    pub fn is_symmetric(&self) -> Result<bool> {
        self.field("isSymmetric")
    }

    /// Sets whether it goes the same way to both sides.
    pub fn set_is_symmetric(&self, is_symmetric: bool) -> Result<()> {
        self.set_field("isSymmetric", is_symmetric)
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }

    /// Whether the neighbours of the faces are taken too.
    pub fn is_chain_selection(&self) -> Result<bool> {
        self.field("isChainSelection")
    }

    /// Sets whether the neighbours of the faces are taken too.
    pub fn set_is_chain_selection(&self, is_chain_selection: bool) -> Result<()> {
        self.set_field("isChainSelection", is_chain_selection)
    }
}
