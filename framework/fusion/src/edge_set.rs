// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::edge_feature::FILLET_EDGE_SET_INPUT;
use crate::table::table;
use crate::table::{Class, call, get_set, number};
use crate::{
    BASE, Base, ChamferFeature, ChamferFeatureInput, ChamferFeatures, Collection, Error, FilletEdgeSetInput,
    FilletEdgeSetInputs, FilletFeature, FilletFeatureInput, FilletFeatures, Give, Item, Object, ObjectCollection,
    Result, Take, Value, ValueInput,
};

impl Collection for ChamferFeatures {
    type Part = ChamferFeature;

    fn count(&self) -> Result<usize> {
        Ok(self.steps("Chamfer")?.len())
    }

    fn item(&self, index: usize) -> Result<ChamferFeature> {
        self.step("Chamfer", index)
    }
}

impl ChamferFeatures {
    /// The older way: the edges are given here and not with the distance.
    pub fn create_input(&self, edges: &ObjectCollection, is_tangent_chain: bool) -> Result<ChamferFeatureInput> {
        let input = self.create_input2()?;
        input.set_field("_edges", edges.clone())?;
        input.set_field("_isTangentChain", is_tangent_chain)?;
        Ok(input)
    }

    /// An empty list of edges and sizes.
    pub fn create_input2(&self) -> Result<ChamferFeatureInput> {
        let input: ChamferFeatureInput = self.other(Item::no_fields())?;
        input.set_field("chamferEdgeSets", self.other::<ChamferEdgeSets>(Item::list(Vec::new()))?)?;
        Ok(input)
    }
}

impl ChamferFeatureInput {
    /// The older functions give a size to the edges of `createInput`. It becomes the only group, as if it had been
    /// added to the list with the newer function.
    fn set_only(&self, function: &'static str, sizes: &[&ValueInput], more: &[Value]) -> Result<bool> {
        let Some(edges) = self.field::<Option<ObjectCollection>>("_edges")? else {
            return Err(Error::refused("the chamfer has no edges: `createInput2` takes them with the distance"));
        };
        let mut values = vec![edges.as_value()];
        values.extend(sizes.iter().map(|size| size.as_value()));
        values.extend_from_slice(more);
        values.push(self.field("_isTangentChain")?);
        let sets = self.chamfer_edge_sets()?;
        sets.list()?.borrow_mut().clear();
        sets.keep(function, values)
    }

    /// The groups of edges, each with its own size.
    pub fn chamfer_edge_sets(&self) -> Result<ChamferEdgeSets> {
        self.field("chamferEdgeSets")
    }

    /// The same distance on both faces, for all edges.
    pub fn set_to_equal_distance(&self, distance: &ValueInput) -> Result<bool> {
        self.set_only("addEqualDistanceChamferEdgeSet", &[distance], &[])
    }

    /// A distance for each of the two faces, for all edges.
    pub fn set_to_two_distances(&self, distance_one: &ValueInput, distance_two: &ValueInput) -> Result<bool> {
        self.set_only("addTwoDistancesChamferEdgeSet", &[distance_one, distance_two], &[Value::Bool(false)])
    }
}

class!(
    /// The groups of edges of one chamfer, each with its size.
    ChamferEdgeSets: Base, CHAMFER_EDGE_SETS
);

pub static CHAMFER_EDGE_SETS: Class = table!(
    fusion,
    "ChamferEdgeSets",
    Some(&BASE),
    &[
        call(
            "addDistanceAndAngleChamferEdgeSet",
            &["edges", "distance", "angle", "isFlipped", "isTangentChain"],
            |o, a| ChamferEdgeSets::of(o)
                .add_distance_and_angle_chamfer_edge_set(&a.at(0)?, &a.at(1)?, &a.at(2)?, a.at(3)?, a.at(4)?)
                .give()
        ),
        call("addEqualDistanceChamferEdgeSet", &["edges", "distance", "isTangentChain"], |o, a| ChamferEdgeSets::of(o)
            .add_equal_distance_chamfer_edge_set(&a.at(0)?, &a.at(1)?, a.at(2)?)
            .give())
    ]
);

impl ChamferEdgeSets {
    /// Every group in the list is a pair: the name of the function that made it, and the list of its values.
    fn keep(&self, function: &'static str, values: Vec<Value>) -> Result<bool> {
        self.list()?.borrow_mut().push((function, Value::List(values)).give()?);
        Ok(true)
    }

    /// Edges with the same distance on both faces.
    pub fn add_equal_distance_chamfer_edge_set(
        &self,
        edges: &ObjectCollection,
        distance: &ValueInput,
        is_tangent_chain: bool,
    ) -> Result<bool> {
        let chain = Value::Bool(is_tangent_chain);
        self.keep("addEqualDistanceChamferEdgeSet", vec![edges.as_value(), distance.as_value(), chain])
    }

    /// Edges with a distance on one face, and an angle from there.
    pub fn add_distance_and_angle_chamfer_edge_set(
        &self,
        edges: &ObjectCollection,
        distance: &ValueInput,
        angle: &ValueInput,
        is_flipped: bool,
        is_tangent_chain: bool,
    ) -> Result<bool> {
        let (flipped, chain) = (Value::Bool(is_flipped), Value::Bool(is_tangent_chain));
        self.keep(
            "addDistanceAndAngleChamferEdgeSet",
            vec![edges.as_value(), distance.as_value(), angle.as_value(), flipped, chain],
        )
    }
}

impl Collection for FilletFeatures {
    type Part = FilletFeature;

    fn count(&self) -> Result<usize> {
        Ok(self.steps("Fillet")?.len())
    }

    fn item(&self, index: usize) -> Result<FilletFeature> {
        self.step("Fillet", index)
    }
}

impl FilletFeatureInput {
    /// The older way to `edgeSetInputs`. Fusion still has it, its definition files do not.
    pub fn add_constant_radius_edge_set(
        &self,
        edges: &ObjectCollection,
        radius: &ValueInput,
        is_tangent_chain: bool,
    ) -> Result<bool> {
        self.edge_set_inputs()?.add_constant_radius_edge_set(edges, radius, is_tangent_chain)?;
        Ok(true)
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

impl FilletEdgeSetInputs {
    /// Edges whose radius changes from their beginning to their end.
    pub fn add_variable_radius_edge_set(
        &self,
        tangent_edges: &ObjectCollection,
        start_radius: &ValueInput,
        end_radius: &ValueInput,
        is_tangent_chain: bool,
    ) -> Result<VariableRadiusFilletEdgeSetInput> {
        let set: VariableRadiusFilletEdgeSetInput = self.other(Item::no_fields())?;
        set.set_entities(tangent_edges)?;
        set.set_start_radius(start_radius)?;
        set.set_end_radius(end_radius)?;
        set.set_field("_isTangentChain", is_tangent_chain)?;
        self.list()?.borrow_mut().push(set.as_value());
        Ok(set)
    }
}

class!(VariableRadiusFilletEdgeSetInput: FilletEdgeSetInput, VARIABLE_RADIUS_FILLET_EDGE_SET_INPUT);

pub static VARIABLE_RADIUS_FILLET_EDGE_SET_INPUT: Class = table!(
    fusion,
    "VariableRadiusFilletEdgeSetInput",
    Some(&FILLET_EDGE_SET_INPUT),
    &[
        get_set(
            "endRadius",
            |o| VariableRadiusFilletEdgeSetInput::of(o).end_radius().give(),
            |o, a| VariableRadiusFilletEdgeSetInput::of(o).set_end_radius(&a.at(0)?)
        ),
        call("setMidRadii", &["radii", "positions"], |o, a| VariableRadiusFilletEdgeSetInput::of(o)
            .set_mid_radii(&a.at::<Vec<ValueInput>>(0)?, &a.at::<Vec<ValueInput>>(1)?)
            .give()),
        get_set(
            "startRadius",
            |o| VariableRadiusFilletEdgeSetInput::of(o).start_radius().give(),
            |o, a| VariableRadiusFilletEdgeSetInput::of(o).set_start_radius(&a.at(0)?)
        )
    ]
);

impl VariableRadiusFilletEdgeSetInput {
    /// Radii in between. A position is a part of the length, from 0 to 1.
    pub fn set_mid_radii(&self, radii: &[ValueInput], positions: &[ValueInput]) -> Result<bool> {
        self.choose("setMidRadii", vec![radii.to_vec().give()?, positions.to_vec().give()?])
    }

    /// The radius where the edge begins.
    pub fn start_radius(&self) -> Result<ValueInput> {
        self.field("startRadius")
    }

    /// Sets the radius where the edge begins.
    pub fn set_start_radius(&self, start_radius: &ValueInput) -> Result<()> {
        self.set_field("startRadius", start_radius.clone())
    }

    /// The radius where the edge ends.
    pub fn end_radius(&self) -> Result<ValueInput> {
        self.field("endRadius")
    }

    /// Sets the radius where the edge ends.
    pub fn set_end_radius(&self, end_radius: &ValueInput) -> Result<()> {
        self.set_field("endRadius", end_radius.clone())
    }
}

impl FilletEdgeSetInput {
    /// How smoothly the rounding goes over into its neighbours.
    pub fn continuity(&self) -> Result<SurfaceContinuityTypes> {
        self.field("continuity")
    }

    /// Sets how smoothly the rounding goes over into its neighbours.
    pub fn set_continuity(&self, continuity: SurfaceContinuityTypes) -> Result<()> {
        self.set_field("continuity", continuity)
    }
}

numbers!(
    SurfaceContinuityTypes, SURFACE_CONTINUITY_TYPES, fusion {
        ConnectedSurfaceContinuityType = 0,
        TangentSurfaceContinuityType = 1,
        CurvatureSurfaceContinuityType = 2,
    }
);
