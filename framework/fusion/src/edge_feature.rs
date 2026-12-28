// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::bevel_rule;
use crate::edge_step::{self, Group};
use crate::feature::FEATURE;
use crate::loft::assume;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    Args, BASE, Base, Collection, Error, Feature, Give, Item, Object, ObjectCollection, Result, SurfaceContinuityTypes,
    Take, Value, ValueInput,
};
use feature::{Bevel, BevelSize, Radius, Rounding};

class!(ChamferFeatures: Base, CHAMFER_FEATURES);

pub static CHAMFER_FEATURES: Class = table!(
    fusion,
    "ChamferFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ChamferFeatures::of(o).add(&a.at(0)?).give()),
        get("count", |o| ChamferFeatures::of(o).count().give()),
        call("createInput", &["edges", "isTangentChain"], |o, a| ChamferFeatures::of(o)
            .create_input(&a.at(0)?, a.at(1)?)
            .give()),
        call("createInput2", &[], |o, _| ChamferFeatures::of(o).create_input2().give()),
        call("item", &["index"], |o, a| ChamferFeatures::of(o).at(a.at(0)?).give())
    ],
);

impl ChamferFeatures {
    /// Cuts the edges off flat.
    pub fn add(&self, input: &ChamferFeatureInput) -> Result<ChamferFeature> {
        let feature = edge_step::add(self, "Chamfer", &input.groups()?, |session, body, topology, groups| {
            let bevels = groups.iter().map(|(edges, size)| Bevel { edges: edges.clone(), size: *size });
            let bevels: Vec<Bevel> = bevels.collect();
            bevel_rule::check(session, topology, &bevels)?;
            session.kernel.clone().chamfer(&mut session.shapes, body, topology, &bevels)
        })?;
        self.other(Item::Feature(feature))
    }
}

class!(ChamferFeatureInput: Base, CHAMFER_FEATURE_INPUT);

pub static CHAMFER_FEATURE_INPUT: Class = table!(
    fusion,
    "ChamferFeatureInput",
    Some(&BASE),
    &[
        get("chamferEdgeSets", |o| ChamferFeatureInput::of(o).chamfer_edge_sets().give()),
        call("setToEqualDistance", &["distance"], |o, a| ChamferFeatureInput::of(o)
            .set_to_equal_distance(&a.at(0)?)
            .give()),
        call("setToTwoDistances", &["distanceOne", "distanceTwo"], |o, a| ChamferFeatureInput::of(o)
            .set_to_two_distances(&a.at(0)?, &a.at(1)?)
            .give())
    ]
);

impl ChamferFeatureInput {
    fn groups(&self) -> Result<Vec<Group<BevelSize>>> {
        let app = self.app()?;
        let mut groups = Vec::new();
        for set in self.chamfer_edge_sets()?.list()?.borrow().iter() {
            let (function, values) = <(String, Vec<Value>)>::take(set)?;
            let a = Args(values.iter().map(Some).collect());
            let length = |i| a.at::<ValueInput>(i)?.length(app);
            let size = match function.as_str() {
                "addEqualDistanceChamferEdgeSet" => BevelSize::Equal(length(1)?),
                "addTwoDistancesChamferEdgeSet" => {
                    BevelSize::Two { first: length(1)?, second: length(2)?, flipped: a.at(3)? }
                }
                _ => {
                    BevelSize::Angle { first: length(1)?, angle: a.at::<ValueInput>(2)?.angle(app)?, flipped: a.at(3)? }
                }
            };
            groups.push(Group { edges: a.at(0)?, chain: a.at(values.len() - 1)?, size });
        }
        if groups.is_empty() && self.field::<Option<ObjectCollection>>("_edges")?.is_some() {
            return Err(Error::refused("the chamfer has no size"));
        }
        Ok(groups)
    }
}

class!(ChamferFeature: Feature, CHAMFER_FEATURE);

pub static CHAMFER_FEATURE: Class = table!(fusion, "ChamferFeature", Some(&FEATURE), &[]);

class!(FilletFeatures: Base, FILLET_FEATURES);

pub static FILLET_FEATURES: Class = table!(
    fusion,
    "FilletFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| FilletFeatures::of(o).add(&a.at(0)?).give()),
        get("count", |o| FilletFeatures::of(o).count().give()),
        call("createInput", &[], |o, _| FilletFeatures::of(o).create_input().give()),
        call("item", &["index"], |o, a| FilletFeatures::of(o).at(a.at(0)?).give())
    ],
);

impl FilletFeatures {
    /// An empty list of edges and radii.
    pub fn create_input(&self) -> Result<FilletFeatureInput> {
        let input: FilletFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isRollingBallCorner", true)?;
        input.set_field("edgeSetInputs", self.other::<FilletEdgeSetInputs>(Item::list(Vec::new()))?)?;
        Ok(input)
    }

    /// Rounds the edges.
    pub fn add(&self, input: &FilletFeatureInput) -> Result<FilletFeature> {
        let ball = input.is_rolling_ball_corner()?;
        let (app, component) = (self.app()?, self.component_id()?);
        let feature = edge_step::add(self, "Fillet", &input.groups()?, |session, body, topology, groups| {
            let radii: Vec<f64> = groups.iter().map(|(_, (radius, _))| *radius).collect();
            let mut groups = groups.to_vec();
            if let Some(known) = app.logged_rounding(&session.component(component)?.name, &radii) {
                groups[0].0 = known.answer(topology, &groups[0].0, &mut session.report)?;
            }
            let rounding = |(edges, (radius, smooth)): &(Vec<u32>, (f64, bool))| Rounding {
                edges: edges.clone(),
                radius: Radius::Constant(*radius),
                smooth: *smooth,
            };
            let roundings: Vec<Rounding> = groups.iter().map(rounding).collect();
            bevel_rule::check_roundings(session, topology, &roundings)?;
            let (round, rules) = session.kernel.clone().fillet(&mut session.shapes, body, topology, &roundings, ball);
            rules.into_iter().for_each(|rule| assume(session, rule));
            round
        })?;
        self.other(Item::Feature(feature))
    }
}

class!(FilletFeatureInput: Base, FILLET_FEATURE_INPUT);

pub static FILLET_FEATURE_INPUT: Class = table!(
    fusion,
    "FilletFeatureInput",
    Some(&BASE),
    &[
        call("addConstantRadiusEdgeSet", &["edges", "radius", "isTangentChain"], |o, a| FilletFeatureInput::of(o)
            .add_constant_radius_edge_set(&a.at(0)?, &a.at(1)?, a.at(2)?)
            .give()),
        get("edgeSetInputs", |o| FilletFeatureInput::of(o).edge_set_inputs().give()),
        get_set(
            "isRollingBallCorner",
            |o| FilletFeatureInput::of(o).is_rolling_ball_corner().give(),
            |o, a| FilletFeatureInput::of(o).set_is_rolling_ball_corner(a.at(0)?),
        ),
        get_set(
            "isTangentChain",
            |o| FilletFeatureInput::of(o).is_tangent_chain().give(),
            |o, a| FilletFeatureInput::of(o).set_is_tangent_chain(a.at(0)?)
        )
    ],
);

impl FilletFeatureInput {
    /// Whether corners are made as if a ball rolled into them.
    pub fn is_rolling_ball_corner(&self) -> Result<bool> {
        self.field("isRollingBallCorner")
    }

    /// Sets whether corners are made as if a ball rolled into them.
    pub fn set_is_rolling_ball_corner(&self, is_rolling_ball_corner: bool) -> Result<()> {
        self.set_field("isRollingBallCorner", is_rolling_ball_corner)
    }

    /// The groups of edges, each with its own radius.
    pub fn edge_set_inputs(&self) -> Result<FilletEdgeSetInputs> {
        self.field("edgeSetInputs")
    }

    /// The edges with their radius in millimetres, and whether the rounding bends as much as its neighbours.
    fn groups(&self) -> Result<Vec<Group<(f64, bool)>>> {
        if self.field::<Option<bool>>("isTangentChain")? == Some(false) {
            // Every group has a chain of its own as well, and nobody knows which of the two counts.
            return Err(self.missing("a fillet whose input is told to leave out tangent edges", "feature"));
        }
        let mut groups = Vec::new();
        for set in self.edge_set_inputs()?.list()?.borrow().iter() {
            match ConstantRadiusFilletEdgeSetInput::cast(&Base::take(set)?) {
                Some(set) => groups.push(self.group(&set)?),
                None => return Err(self.missing("a fillet whose radius changes", "feature")),
            }
        }
        Ok(groups)
    }

    fn group(&self, set: &ConstantRadiusFilletEdgeSetInput) -> Result<Group<(f64, bool)>> {
        let smooth = match set.field::<Option<SurfaceContinuityTypes>>("continuity")? {
            None | Some(SurfaceContinuityTypes::TangentSurfaceContinuityType) => false,
            Some(SurfaceContinuityTypes::CurvatureSurfaceContinuityType) => true,
            Some(SurfaceContinuityTypes::ConnectedSurfaceContinuityType) => {
                return Err(self.missing("a fillet that only touches its neighbours", "feature"));
            }
        };
        let size = (set.radius()?.length(self.app()?)?, smooth);
        Ok(Group { edges: set.entities()?, chain: set.field("_isTangentChain")?, size })
    }
}

class!(
    /// The groups of edges of one fillet, each with its radius.
    FilletEdgeSetInputs: Base, FILLET_EDGE_SET_INPUTS
);

pub static FILLET_EDGE_SET_INPUTS: Class = table!(
    fusion,
    "FilletEdgeSetInputs",
    Some(&BASE),
    &[
        call("addConstantRadiusEdgeSet", &["entities", "radius", "isTangentChain"], |o, a| {
            FilletEdgeSetInputs::of(o).add_constant_radius_edge_set(&a.at(0)?, &a.at(1)?, a.at(2)?).give()
        }),
        call("addVariableRadiusEdgeSet", &["tangentEdges", "startRadius", "endRadius", "isTangentChain"], |o, a| {
            FilletEdgeSetInputs::of(o).add_variable_radius_edge_set(&a.at(0)?, &a.at(1)?, &a.at(2)?, a.at(3)?).give()
        })
    ],
);

impl FilletEdgeSetInputs {
    /// `isTangentChain` also takes the edges that run on smoothly from the given ones.
    pub fn add_constant_radius_edge_set(
        &self,
        entities: &ObjectCollection,
        radius: &ValueInput,
        is_tangent_chain: bool,
    ) -> Result<ConstantRadiusFilletEdgeSetInput> {
        let set: ConstantRadiusFilletEdgeSetInput = self.other(Item::no_fields())?;
        set.set_entities(entities)?;
        set.set_radius(radius)?;
        set.set_field("_isTangentChain", is_tangent_chain)?;
        self.list()?.borrow_mut().push(set.as_value());
        Ok(set)
    }
}

class!(FilletEdgeSetInput: Base, FILLET_EDGE_SET_INPUT);

pub static FILLET_EDGE_SET_INPUT: Class = table!(
    fusion,
    "FilletEdgeSetInput",
    Some(&BASE),
    &[
        get_set(
            "continuity",
            |o| FilletEdgeSetInput::of(o).continuity().give(),
            |o, a| FilletEdgeSetInput::of(o).set_continuity(a.at(0)?)
        ),
        get_set(
            "entities",
            |o| FilletEdgeSetInput::of(o).entities().give(),
            |o, a| FilletEdgeSetInput::of(o).set_entities(&a.at(0)?),
        )
    ],
);

impl FilletEdgeSetInput {
    /// The edges that it is done with.
    pub fn entities(&self) -> Result<ObjectCollection> {
        self.field("entities")
    }

    /// Sets the edges that it is done with.
    pub fn set_entities(&self, entities: &ObjectCollection) -> Result<()> {
        self.set_field("entities", entities.clone())
    }
}

class!(ConstantRadiusFilletEdgeSetInput: FilletEdgeSetInput, CONSTANT_RADIUS_FILLET_EDGE_SET_INPUT);

pub static CONSTANT_RADIUS_FILLET_EDGE_SET_INPUT: Class = table!(
    fusion,
    "ConstantRadiusFilletEdgeSetInput",
    Some(&FILLET_EDGE_SET_INPUT),
    &[get_set(
        "radius",
        |o| ConstantRadiusFilletEdgeSetInput::of(o).radius().give(),
        |o, a| ConstantRadiusFilletEdgeSetInput::of(o).set_radius(&a.at(0)?),
    )],
);

impl ConstantRadiusFilletEdgeSetInput {
    /// The radius of the rounding.
    pub fn radius(&self) -> Result<ValueInput> {
        self.field("radius")
    }

    /// Sets the radius of the rounding.
    pub fn set_radius(&self, radius: &ValueInput) -> Result<()> {
        self.set_field("radius", radius.clone())
    }
}

class!(FilletFeature: Feature, FILLET_FEATURE);

pub static FILLET_FEATURE: Class = table!(fusion, "FilletFeature", Some(&FEATURE), &[]);
